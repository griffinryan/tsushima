//! Deterministic simulation with one screenshot in flight; disk completion is the fence.
use crate::{
    camera::{Explorer, RunOptions, bookmark},
    wind::WindClock,
    world::Streaming,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, ScreenshotCaptured},
};
use std::{path::PathBuf, time::Instant};

#[derive(Resource)]
pub struct VisualTest {
    pub view: usize,
    matrix: bool,
    applied_case: Option<u32>,
    pub travel: bool,
    pub output: PathBuf,
    pub fps: u32,
    pub total: u32,
    pub dt: f32,
    frame: u32,
    step: u32,
    stable: u32,
    last_completed: u64,
    waiting: bool,
    pub started: bool,
    deadline: Instant,
}
impl VisualTest {
    pub fn parse(args: &[String]) -> Option<Self> {
        if !args.iter().any(|s| s == "--visual-test") {
            return None;
        }
        let value = |key: &str, default: &str| -> String {
            args.iter()
                .position(|s| s == key)
                .map(|i| args.get(i + 1).expect("missing argument").clone())
                .unwrap_or(default.into())
        };
        assert!(
            !args
                .iter()
                .any(|s| s == "--benchmark" || s == "--smoke" || s == "--capture"),
            "visual-test is a separate run mode"
        );
        let view = match value("--view", "meadow").as_str() {
            "meadow" => 0,
            "grove" => 1,
            "vista" => 2,
            "woodland" => 3,
            _ => panic!("unknown view"),
        };
        let fps: u32 = value("--capture-fps", "30")
            .parse()
            .expect("invalid capture fps");
        assert!(
            fps > 0 && fps <= 60 && 60 % fps == 0,
            "capture fps must divide 60"
        );
        let duration: f32 = value("--duration", "8").parse().expect("invalid duration");
        assert!(duration.is_finite() && duration > 0.0 && duration <= 120.0);
        let output = PathBuf::from(value("--output", "captures/visual"));
        std::fs::create_dir_all(&output).expect("create capture directory");
        assert!(
            std::fs::read_dir(&output)
                .expect("read capture directory")
                .next()
                .is_none(),
            "capture output directory must be empty"
        );
        let matrix = args.iter().any(|a| a == "--review-matrix");
        Some(Self {
            matrix,
            applied_case: None,
            travel: args.iter().any(|a| a == "--camera-travel"),
            view,
            output,
            fps: if matrix { 60 } else { fps },
            total: if matrix {
                4 * 4 * crate::weather::Weather::ALL.len() as u32
            } else {
                (duration * fps as f32).round().max(1.0) as u32
            },
            dt: 0.0,
            frame: 0,
            step: 0,
            stable: 0,
            last_completed: 0,
            waiting: false,
            started: false,
            deadline: Instant::now(),
        })
    }
}
pub fn update(
    mut lighting: ResMut<crate::lighting::Lighting>,
    mut weather: ResMut<crate::weather::WeatherState>,
    mut look: ResMut<crate::look::LookSettings>,
    authoring: Option<Res<crate::lighting_profile::Authoring>>,
    gpu: Res<crate::weather_render::WeatherGpu>,
    test: Option<ResMut<VisualTest>>,
    options: Res<RunOptions>,
    streaming: Res<Streaming>,
    mut clock: ResMut<WindClock>,
    mut camera: Single<(&mut Transform, &mut Explorer)>,
    mut ui: Query<&mut Visibility, With<Node>>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let Some(mut test) = test else { return };
    test.dt = 0.0;
    if test.matrix && test.frame < test.total && test.applied_case != Some(test.frame) {
        test.applied_case = Some(test.frame);
        let weather_count = crate::weather::Weather::ALL.len() as u32;
        test.view = (test.frame / (4 * weather_count)) as usize;
        lighting.hour = [6.5, 12., 17., 0.][((test.frame / weather_count) % 4) as usize];
        lighting.held = true;
        let quarter = weather.quarter;
        let locked = weather.wind_locked;
        *weather = crate::weather::WeatherState::new(
            crate::weather::Weather::ALL[(test.frame % weather_count) as usize],
        );
        weather.automatic = false;
        weather.quarter = quarter;
        weather.wind_locked = locked;
        lighting.evaluate(weather.frame.sun);
        look.evaluate(lighting.hour);
        if let Some(a) = &authoring
            && look.ethereal
        {
            a.apply(&mut look, lighting.hour, weather.weights);
        }
        lighting.ev100 = look
            .fixed_ev
            .unwrap_or(lighting.target_exposure() - look.compensation);
        test.started = false;
        test.stable = 0;
    }
    *camera.0 = bookmark(test.view);
    if test.travel {
        camera.0.translation.z -= clock.seconds * 4.;
        if test.view == 3 {
            // Follow the authored procedural path rather than entering the rock receivers.
            let path = crate::foliage::woodland_path(camera.0.translation.z);
            camera.0.translation.x +=
                (path - camera.0.translation.x) * (clock.seconds / 2.).clamp(0., 1.);
        } else {
            camera.0.translation.x += (clock.seconds * 0.15).sin() * 12.;
        }
        camera.0.translation.y =
            crate::terrain::height(camera.0.translation.x, camera.0.translation.z) + 2.2;
    }
    camera.1.flying = true;
    for mut visibility in &mut ui {
        *visibility = Visibility::Hidden;
    }
    assert!(
        test.deadline.elapsed().as_secs() < 180,
        "visual capture stalled"
    );
    if !test.started {
        clock.seconds = 0.0;
        clock.displacement = Vec2::ZERO;
        if gpu
            .pipelines_ready
            .load(std::sync::atomic::Ordering::Acquire)
            && streaming.counts().1 == 0
            && streaming.counts().0 > 100
            && streaming.completed == test.last_completed
            && (!look.ethereal
                || (streaming.probes_ready()
                    && gpu.look_ready.load(std::sync::atomic::Ordering::Acquire)
                    && gpu.probes_ready.load(std::sync::atomic::Ordering::Acquire)
                        == streaming.probe_generation))
            && options.gpu_verified
            && options.cloud_verified
            && gpu.haze_ready.load(std::sync::atomic::Ordering::Acquire)
        {
            test.stable += 1;
        } else {
            test.stable = 0;
        }
        test.last_completed = streaming.completed;
        if test.stable < if test.matrix { 12 } else { 90 } {
            return;
        }
        test.started = true;
        if let Some(a) = &authoring {
            let metadata = serde_json::json!({"profile": a.profile, "overrides": a.overrides.0, "weather_weights":weather.weights});
            std::fs::write(
                test.output.join("lighting-profile.json"),
                serde_json::to_vec_pretty(&metadata).expect("serialize lighting profile"),
            )
            .expect("write lighting profile");
        }
        if test.matrix {
            std::fs::write(test.output.join(format!("{:06}.txt",test.frame)),format!("view={}\nhour={}\nweather={}\nexposure_ev100={}\n{look:#?}\nprobe_generation={}\n",test.view,lighting.hour,weather.target.name(),lighting.ev100,streaming.probe_generation)).expect("write matrix case");
        }
        std::fs::write(test.output.join("lighting.txt"),format!("seed={}\ntime_of_day={}\nday_length={}\ntime_held={}\nweather={}\nexposure_ev100={}\nshadow_cascades=4\nshadow_size=2048\nhaze=128x64x64\nsky_visibility=see-look-metadata\ngpu_ready=true\n",crate::terrain::SEED,lighting.hour,lighting.day_length,lighting.held,weather.target.name(),lighting.ev100)).expect("write lighting metadata");
        std::fs::write(
            test.output.join("look.txt"),
            format!(
                "{look:#?}\nprobe_generation={}\n",
                streaming.probe_generation
            ),
        )
        .expect("write look metadata");
        info!(
            "VISUAL ready: view={} camera={:?} frames={} fps={}",
            test.view, camera.0.translation, test.total, test.fps
        );
    }
    if test.waiting {
        return;
    }
    if test.frame == test.total {
        info!("VISUAL complete: {} frames", test.frame);
        exit.write(AppExit::Success);
        return;
    }
    test.dt = 1.0 / 60.0;
    test.step += 1;
    if test.step < 60 / test.fps {
        return;
    }
    test.step = 0;
    test.waiting = true;
    let path = test.output.join(format!("{:06}.png", test.frame));
    commands.spawn(Screenshot::primary_window()).observe(
        move |event: On<ScreenshotCaptured>, mut state: ResMut<VisualTest>| {
            event
                .image
                .clone()
                .try_into_dynamic()
                .expect("screenshot conversion")
                .to_rgb8()
                .save(&path)
                .expect("screenshot write failed");
            state.frame += 1;
            state.waiting = false;
            state.deadline = Instant::now();
        },
    );
}

/// Freeze stochastic lighting only in visual-test runs. Keep the engine's frame
/// counter intact: GPU culling and extraction use it for change tracking.
pub struct CapturePlugin;
impl Plugin for CapturePlugin {
    fn build(&self, app: &mut App) {
        use bevy::render::{Render, RenderApp, RenderSystems};
        if !app.world().contains_resource::<VisualTest>()
            || std::env::args().any(|a| a == "--live-lighting-noise")
        {
            return;
        }
        app.sub_app_mut(RenderApp).add_systems(
            Render,
            freeze_lighting_noise
                .after(RenderSystems::PrepareResources)
                .before(RenderSystems::PrepareBindGroups),
        );
    }
}
fn freeze_lighting_noise(
    globals: Res<bevy::render::globals::GlobalsBuffer>,
    queue: Res<bevy::render::renderer::RenderQueue>,
) {
    if let Some(buffer) = globals.buffer.buffer() {
        // Pinned Bevy 0.19.1 GlobalsUniform: time:f32, delta:f32, frame_count:u32.
        // The layout regression below guards this offset against dependency updates.
        queue.write_buffer(buffer, 8, &0u32.to_le_bytes());
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn capture_seed_offset_matches_bevy_globals_layout() {
        use bevy::{
            reflect::structs::Struct,
            render::{globals::GlobalsUniform, render_resource::encase},
        };
        let mut globals = GlobalsUniform::default();
        *globals
            .field_mut("frame_count")
            .unwrap()
            .try_downcast_mut::<u32>()
            .unwrap() = 0x12345678;
        let mut encoded = encase::UniformBuffer::new(Vec::<u8>::new());
        encoded.write(&globals).unwrap();
        assert_eq!(&encoded.into_inner()[8..12], &0x12345678u32.to_le_bytes());
    }
}
