mod camera;
mod capture;
mod cloud_noise;
mod foliage;
mod gpu_profile;
mod haze;
mod impostor;
mod leaves;
mod lighting;
mod look;
mod look_render;
mod probe_upload;
mod quality;
mod rain;
mod sky_relight;
mod sky_visibility;
mod terrain;
mod weather;
mod weather_render;
mod wind;
mod world;

use bevy::{
    prelude::*,
    window::{PresentMode, WindowResolution},
};
fn main() {
    let launch = std::time::Instant::now();
    let args: Vec<_> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Autumn — native wind-driven landscape\n\ncargo run --release [-- --smoke --capture | --benchmark]\n\n--smoke      Run 720 frames and require GPU parity validation\n--capture    Save captures/overview.png at frame 600\n--benchmark  Run a 15-second performance sample (--duration overrides)\n--visual-test  Deterministic PNG sequence (exclusive run mode)\n--view meadow|grove|vista|woodland  --wind-preset calm|cinematic|strong\n--output PATH  --duration SECONDS  --capture-fps FPS (divisor of 60)\n--weather clear|cloudy|foggy|rain  --weather-hold  --weather-cycle\n--weather-transition-to STATE (2s delay; 5s in benchmarks)  --cloud-quality half|quarter\n--review-matrix  Capture all views/times/weather (with --visual-test)\n--look baseline|ethereal  --exposure-ev100 EV\n--time-of-day HOUR  --day-length SECONDS  --time-hold  --time-cycle  --camera-travel (visual tests)\n--benchmark-stationary  Hold camera still to isolate transition timing\n--benchmark-path  Follow the woodland path\n--benchmark-output PATH  Write raw wall-clock CSV (new file)\n--quality balanced|cinematic  Environment preset (default balanced)\n--profile-gpu  Diagnostic GPU spans and CPU render timings\n--benchmark-skip haze,look,probes,clouds,environment  Diagnostic isolation only\n\nWASD move, RMB look, F fly, 1–4 bookmarks, arrows wind, N next weather, P hold weather, Space pause, F1 controls, T hold time, [ ] hour, , . time speed, F3 lighting diagnostics."
        );
        return;
    }
    let preset = args
        .iter()
        .position(|s| s == "--wind-preset")
        .map(|i| args.get(i + 1).expect("missing wind preset").as_str())
        .unwrap_or("cinematic");
    let benchmark_seconds: f32 = if args.iter().any(|s| s == "--benchmark") {
        let value = args
            .iter()
            .position(|s| s == "--duration")
            .map(|i| {
                args.get(i + 1)
                    .expect("missing benchmark duration")
                    .as_str()
            })
            .unwrap_or("15");
        let seconds: f32 = value.parse().expect("invalid benchmark duration");
        assert!(
            seconds.is_finite() && (5.0..=600.0).contains(&seconds),
            "benchmark duration must be 5–600 seconds"
        );
        seconds
    } else {
        0.0
    };
    let quality = quality::QualitySettings::parse(&args);
    let mut weather = weather::WeatherState::parse(&args);
    if !args.iter().any(|a| a == "--cloud-quality") {
        weather.quarter = quality.cloud_quarter;
    }
    let visual = capture::VisualTest::parse(&args);
    let mut app = App::new();
    if args.iter().any(|a| a == "--benchmark") {
        app.insert_resource(bevy::winit::WinitSettings::continuous());
    }
    if let Some(visual) = visual {
        app.insert_resource(visual);
    }
    app.insert_resource(camera::RunOptions {
        initial_view: args.iter().position(|a| a == "--view").map_or(0, |i| {
            match args.get(i + 1).map(String::as_str) {
                Some("meadow") => 0,
                Some("grove") => 1,
                Some("vista") => 2,
                Some("woodland") => 3,
                _ => panic!("unknown view"),
            }
        }),
        smoke: args.iter().any(|a| a == "--smoke"),
        benchmark: args.iter().any(|a| a == "--benchmark"),
        benchmark_seconds,
        benchmark_epoch: Some(launch),
        benchmark_skip: args
            .iter()
            .position(|a| a == "--benchmark-skip")
            .map_or_else(Default::default, |i| {
                args.get(i + 1)
                    .expect("missing isolation list")
                    .split(',')
                    .map(str::to_owned)
                    .collect()
            }),
        benchmark_path: args.iter().any(|a| a == "--benchmark-path"),
        benchmark_output: args
            .iter()
            .position(|a| a == "--benchmark-output")
            .map(|i| args.get(i + 1).expect("missing benchmark output").into()),
        benchmark_stationary: args.iter().any(|a| a == "--benchmark-stationary"),
        capture: args.iter().any(|a| a == "--capture"),
        ..default()
    })
    .insert_resource(weather)
    .insert_resource(quality)
    .insert_resource(lighting::Lighting::parse(&args))
    .insert_resource(look::LookSettings::parse(&args))
    .insert_resource(Time::<Fixed>::from_hz(60.0))
    .insert_resource(wind::WindSettings::preset(preset))
    .init_resource::<wind::WindClock>()
    .init_resource::<world::Streaming>()
    .init_resource::<camera::DebugView>()
    .add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Autumn — a shared wind".into(),
                    resolution: WindowResolution::new(1920, 1080).with_scale_factor_override(1.0),
                    present_mode: PresentMode::AutoNoVsync,
                    ..default()
                }),
                ..default()
            })
            .set(AssetPlugin {
                file_path: format!("{}/assets", env!("CARGO_MANIFEST_DIR")),
                ..default()
            }),
    )
    .add_plugins(bevy::render::extract_resource::ExtractResourcePlugin::<
        quality::QualitySettings,
    >::default())
    .add_plugins(capture::CapturePlugin)
    .add_plugins(gpu_profile::GpuProfilePlugin)
    .add_plugins((
        weather::WeatherPlugin,
        haze::HazePlugin,
        look_render::LookPlugin,
        sky_relight::SkyRelightPlugin,
        rain::RainPlugin,
        MaterialPlugin::<weather::SurfaceMaterial>::default(),
    ))
    .add_plugins((
        MaterialPlugin::<foliage::FoliageMaterial>::default(),
        leaves::LeavesPlugin,
    ))
    .add_systems(
        Startup,
        (
            wind::setup,
            camera::setup,
            weather_render::setup,
            weather::setup,
            foliage::setup,
            world::setup,
            rain::setup,
            leaves::setup,
        )
            .chain(),
    )
    .add_systems(
        Update,
        (
            camera::controls,
            camera::automation,
            capture::update,
            weather::update,
            lighting::update,
            wind::update,
            weather_render::update,
            leaves::emitters,
            world::stream,
            world::benchmark_hide,
            camera::hud,
            camera::debug_view,
        )
            .chain(),
    )
    .run();
}

#[cfg(test)]
mod scene_tests {
    use super::*;
    use bevy::{asset::AssetApp, render::storage::ShaderBuffer};
    use std::time::{Duration, Instant};

    #[test]
    fn headless_scene_streams_and_releases_tiles_after_teleport() {
        stream_check(false);
    }
    #[test]
    fn streamed_transport_survives_teleports_and_reuses_slots() {
        stream_check(true);
    }
    fn stream_check(ethereal: bool) {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            TransformPlugin,
            bevy::input::InputPlugin,
        ))
        .init_asset::<Mesh>()
        .init_asset::<Image>()
        .init_asset::<bevy::light::atmosphere::ScatteringMedium>()
        .init_asset::<Shader>()
        .init_asset_loader::<bevy::shader::ShaderLoader>()
        .init_asset::<ShaderBuffer>()
        .init_asset::<StandardMaterial>()
        .init_asset::<foliage::FoliageMaterial>()
        .init_asset::<weather::SurfaceMaterial>()
        .init_asset::<weather_render::CloudMaterial>()
        .insert_resource(weather::WeatherState::new(weather::Weather::Clear))
        .init_resource::<lighting::Lighting>()
        .insert_resource(look::LookSettings {
            ethereal,
            ..default()
        })
        .init_resource::<wind::WindSettings>()
        .init_resource::<wind::WindClock>()
        .init_resource::<world::Streaming>()
        .init_resource::<quality::QualitySettings>()
        .init_resource::<camera::RunOptions>()
        .init_resource::<camera::DebugView>()
        .add_systems(
            Startup,
            (
                wind::setup,
                camera::setup,
                weather_render::setup,
                foliage::setup,
                world::setup,
                leaves::setup,
            )
                .chain(),
        )
        .add_systems(
            Update,
            (
                camera::controls,
                camera::automation,
                wind::update,
                leaves::emitters,
                world::stream,
                world::benchmark_hide,
                camera::hud,
            )
                .chain(),
        );
        app.add_systems(PostUpdate, bevy::camera::visibility::calculate_bounds);
        // Exercise the real camera/control setup, excluding only GPU execution and gizmo drawing.
        app.finish();
        app.cleanup();
        app.update();
        let camera = app
            .world_mut()
            .query_filtered::<Entity, With<camera::Explorer>>()
            .single(app.world())
            .unwrap();
        // Interrupt active generation before convergence to exercise cancellation.
        if ethereal {
            for target in [
                Vec3::new(800., 20., 800.),
                Vec3::new(-800., 20., -800.),
                Vec3::ZERO,
            ] {
                app.world_mut()
                    .get_mut::<Transform>(camera)
                    .unwrap()
                    .translation = target;
                app.update();
            }
        }
        for target in [
            Vec3::ZERO,
            Vec3::new(900.0, 30.0, -900.0),
            Vec3::new(-900.0, 30.0, 900.0),
            Vec3::ZERO,
        ] {
            app.world_mut()
                .get_mut::<Transform>(camera)
                .unwrap()
                .translation = target;
            let deadline = Instant::now() + Duration::from_secs(45);
            loop {
                app.update();
                let state = app.world().resource::<world::Streaming>();
                let (resident, pending) = state.counts();
                assert!(resident < 600, "resident patches must remain bounded");
                assert!(pending <= 8, "generation task budget exceeded");
                assert!(state.uploads_this_frame <= 2);
                if ethereal {
                    assert_eq!(
                        state.probe_data.len(),
                        sky_visibility::HEADER + sky_visibility::SLOTS * sky_visibility::TILE_WORDS
                    );
                    let mut used = std::collections::HashSet::new();
                    for (index, directory) in state.probe_data[129..sky_visibility::HEADER]
                        .iter()
                        .enumerate()
                    {
                        let slot = directory.x as usize;
                        if slot > 0 {
                            assert!(slot <= sky_visibility::SLOTS && used.insert(slot));
                            assert_eq!(state.probe_data[slot].z, 1.);
                            assert_eq!(state.probe_data[slot].x, (index % 32) as f32 - 16.);
                            assert_eq!(state.probe_data[slot].y, (index / 32) as f32 - 16.);
                        }
                    }
                }

                let world = app.world_mut();
                let mut query = world.query::<(&Name, &bevy::camera::primitives::Aabb)>();
                for (name, bounds) in query.iter(world) {
                    if name.as_str() == "Grass patch" {
                        assert!(
                            bounds.half_extents.x >= 12.0 && bounds.half_extents.y >= 11.0,
                            "template bounds replaced shader-deformed patch bounds"
                        );
                    }
                }

                if resident > 100 && pending == 0 {
                    let world = app.world_mut();
                    let mut query =
                        world.query::<(&Name, &Transform, Option<&bevy::light::NotShadowCaster>)>();
                    for (name, transform, excluded) in query.iter(world) {
                        if name.as_str() == "Grass patch" {
                            let center =
                                transform.translation.xz() + Vec2::splat(foliage::PATCH * 0.5);
                            let distance = center.distance(target.xz()) - foliage::PATCH * 0.71;
                            assert_eq!(
                                excluded.is_none(),
                                distance <= 52.,
                                "shadow membership must follow camera movement"
                            );
                        }
                    }
                    if ethereal {
                        app.world()
                            .resource::<weather_render::WeatherGpu>()
                            .uploads
                            .assert_pending_matches(
                                &app.world().resource::<world::Streaming>().probe_data,
                            );
                    }
                    break;
                }
                assert!(Instant::now() < deadline, "streaming failed to converge");
                std::thread::yield_now();
            }
        }
        // Let automatic unused asset reclamation finish after despawning old tiles.
        for _ in 0..5 {
            app.update();
        }
        assert!(
            app.world().resource::<Assets<ShaderBuffer>>().len() < 650,
            "obsolete grass buffers leaked"
        );
    }
}
