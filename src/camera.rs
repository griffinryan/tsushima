use crate::{
    terrain,
    wind::{WindClock, WindSettings, sample_wind},
    world::Streaming,
};
use bevy::{
    camera::{Exposure, Hdr},
    core_pipeline::tonemapping::Tonemapping,
    input::mouse::AccumulatedMouseMotion,
    light::{
        Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder,
        atmosphere::ScatteringMedium,
    },
    pbr::{AtmosphereSettings, ContactShadows, DistanceFog, FogFalloff},
    post_process::bloom::Bloom,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
#[derive(Component)]
pub struct Explorer {
    pub yaw: f32,
    pub pitch: f32,
    pub flying: bool,
}
#[derive(Component)]
pub struct Hud;
#[derive(Resource, Default)]
pub struct DebugView(pub u8);
#[derive(Resource, Default)]
pub struct RunOptions {
    pub initial_view: usize,
    pub smoke: bool,
    pub gpu_verified: bool,
    pub cloud_verified: bool,
    pub benchmark: bool,
    pub benchmark_skip: std::collections::HashSet<String>,
    pub benchmark_seconds: f32,
    pub benchmark_stationary: bool,
    pub benchmark_path: bool,
    pub benchmark_start: Option<std::time::Instant>,
    pub benchmark_wall: Option<std::time::Instant>,
    pub benchmark_epoch: Option<std::time::Instant>,
    pub benchmark_stable: u32,
    pub benchmark_output: Option<std::path::PathBuf>,
    pub benchmark_rows: Vec<BenchmarkRow>,
    pub last_probe_bytes: u64,
    pub phase_samples: [Vec<f32>; 3],
    pub capture: bool,
    pub frames: u32,
    pub samples: Vec<f32>,
}
pub struct BenchmarkRow {
    elapsed: f64,
    frame_ms: f32,
    resident: usize,
    pending: usize,
    probe_bytes: u64,
    stream_ms: f32,
    phase: usize,
    uploads: usize,
    upload_bytes: usize,
    visible_grass: usize,
    selected_blades: usize,
}
pub fn bookmark(index: usize) -> Transform {
    let (x, z, y, target) = match index {
        1 => (
            35.0,
            -9.0,
            2.2,
            Vec3::new(18.0, terrain::height(18.0, -22.0) + 6.0, -22.0),
        ),
        3 => (
            300.,
            -222.,
            2.2,
            Vec3::new(300., terrain::height(300., -270.) + 8., -270.),
        ),
        2 => (-140.0, 160.0, 48.0, Vec3::new(0.0, 4.0, -100.0)),
        _ => (
            -12.0,
            24.0,
            2.6,
            Vec3::new(15.0, terrain::height(15.0, -25.0) + 3.0, -25.0),
        ),
    };
    Transform::from_xyz(x, terrain::height(x, z) + y, z).looking_at(target, Vec3::Y)
}
pub fn setup(
    mut commands: Commands,
    mut mediums: ResMut<Assets<ScatteringMedium>>,
    options: Res<RunOptions>,
    quality: Res<crate::quality::QualitySettings>,
) {
    commands.spawn(Atmosphere::earth(
        mediums.add(ScatteringMedium::earth(128, 128)),
    ));
    let transform = bookmark(options.initial_view);
    let (yaw, pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
    commands.spawn((
        Name::new("Explorer"),
        Camera3d::default(),
        transform,
        Explorer {
            yaw,
            pitch,
            flying: false,
        },
        Projection::Perspective(PerspectiveProjection {
            far: 3500.0,
            fov: 58.0_f32.to_radians(),
            ..default()
        }),
        Msaa::Sample4,
        bevy::light::ShadowFilteringMethod::Gaussian,
        Hdr,
        ContactShadows {
            linear_steps: quality.contact_steps,
            thickness: 0.08,
            length: 0.4,
        },
        Exposure { ev100: 12.5 },
        Tonemapping::AcesFitted,
        Bloom {
            intensity: 0.035,
            ..Bloom::NATURAL
        },
        AtmosphereSettings::default(),
        AtmosphereEnvironmentMapLight::default(),
        DistanceFog {
            color: Color::srgb(0.65, 0.71, 0.73),
            falloff: FogFalloff::Exponential { density: 0.0 },
            ..default()
        },
    ));
    commands.spawn((
        Name::new("Sun / moon"),
        bevy::camera::visibility::RenderLayers::from_layers(&[0, 1]),
        DirectionalLight {
            illuminance: 65000.0,
            color: Color::srgb(1.0, 0.85, 0.66),
            shadow_maps_enabled: !options.benchmark_skip.contains("shadows"),
            contact_shadows_enabled: !options.benchmark_skip.contains("contact"),
            ..default()
        },
        Transform::from_xyz(-0.65, 0.42, -0.55).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 4,
            maximum_distance: quality.shadow_distance,
            first_cascade_far_bound: 16.0,
            ..default()
        }
        .build(),
    ));
    commands.insert_resource(bevy::light::DirectionalLightShadowMap { size: 2048 });
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.68, 0.78, 1.0),
        brightness: 0.0,
        ..default()
    });
    commands.spawn((
        Text::new("AUTUMN / 01\nThe wind remembers"),
        TextFont {
            font_size: 25.0.into(),
            ..default()
        },
        TextColor(Color::srgb(0.95, 0.91, 0.78)),
        Node {
            position_type: PositionType::Absolute,
            left: px(30),
            top: px(24),
            ..default()
        },
    ));
    commands.spawn((
        Hud,
        Text::new(""),
        TextFont {
            font_size: 14.0.into(),
            ..default()
        },
        TextColor(Color::srgb(0.93, 0.91, 0.82)),
        BackgroundColor(Color::srgba(0.025, 0.04, 0.035, 0.72)),
        Node {
            position_type: PositionType::Absolute,
            left: px(24),
            bottom: px(22),
            padding: UiRect::all(px(14)),
            ..default()
        },
    ));
}
pub fn controls(
    visual: Option<Res<crate::capture::VisualTest>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
    mut camera: Single<(&mut Transform, &mut Explorer)>,
    mut wind: ResMut<WindSettings>,
    mut clock: ResMut<WindClock>,
    mut debug: ResMut<DebugView>,
    mut streaming: ResMut<Streaming>,
    mut commands: Commands,
    mut hud: Single<&mut Visibility, With<Hud>>,
    mut exit: MessageWriter<AppExit>,
) {
    if visual.is_some() {
        return;
    }
    let (transform, explorer) = &mut *camera;
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    if buttons.pressed(MouseButton::Right) {
        explorer.yaw -= mouse.delta.x * 0.003;
        explorer.pitch = (explorer.pitch - mouse.delta.y * 0.003).clamp(-1.45, 1.45);
    }
    transform.rotation = Quat::from_euler(EulerRot::YXZ, explorer.yaw, explorer.pitch, 0.0);
    if keys.just_pressed(KeyCode::KeyF) {
        explorer.flying = !explorer.flying;
    }
    let mut axis = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        axis.z -= 1.0;
    }
    if keys.pressed(KeyCode::KeyS) {
        axis.z += 1.0;
    }
    if keys.pressed(KeyCode::KeyA) {
        axis.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) {
        axis.x += 1.0;
    }
    if explorer.flying {
        if keys.pressed(KeyCode::KeyE) {
            axis.y += 1.0;
        }
        if keys.pressed(KeyCode::KeyQ) {
            axis.y -= 1.0;
        }
    }
    let speed = if keys.pressed(KeyCode::ShiftLeft) {
        if explorer.flying { 65.0 } else { 13.0 }
    } else if explorer.flying {
        18.0
    } else {
        5.5
    };
    let rotation = if explorer.flying {
        transform.rotation
    } else {
        Quat::from_rotation_y(explorer.yaw)
    };
    transform.translation +=
        rotation * axis.normalize_or_zero() * speed * time.delta_secs().min(0.1);
    transform.translation.x = transform.translation.x.clamp(-995.0, 995.0);
    transform.translation.z = transform.translation.z.clamp(-995.0, 995.0);
    let ground = terrain::height(transform.translation.x, transform.translation.z) + 1.8;
    if !explorer.flying {
        transform.translation.y = ground;
    } else {
        transform.translation.y = transform.translation.y.clamp(ground, 450.0);
    }
    for (i, key) in [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ]
    .iter()
    .enumerate()
    {
        if keys.just_pressed(*key) {
            **transform = bookmark(i);
            let (y, p, _) = transform.rotation.to_euler(EulerRot::YXZ);
            explorer.yaw = y;
            explorer.pitch = p;
            explorer.flying = i == 2;
        }
    }
    if keys.just_pressed(KeyCode::Space) {
        clock.paused = !clock.paused;
    }
    if keys.pressed(KeyCode::ArrowLeft) {
        wind.angle -= time.delta_secs();
    }
    if keys.pressed(KeyCode::ArrowRight) {
        wind.angle += time.delta_secs();
    }
    if keys.pressed(KeyCode::ArrowUp) {
        wind.speed = (wind.speed + time.delta_secs() * 1.5).min(10.0);
    }
    if keys.pressed(KeyCode::ArrowDown) {
        wind.speed = (wind.speed - time.delta_secs() * 1.5).max(0.0);
    }
    if keys.just_pressed(KeyCode::KeyG) {
        wind.gust = if wind.gust > 0.1 {
            0.0
        } else {
            WindSettings::default().gust
        };
    }
    if keys.just_pressed(KeyCode::KeyL) {
        wind.leaf_rate = if wind.leaf_rate > 0.0 {
            0.0
        } else {
            WindSettings::default().leaf_rate
        };
    }
    if keys.just_pressed(KeyCode::KeyV) {
        debug.0 = (debug.0 + 1) % 3;
    }
    if keys.just_pressed(KeyCode::F1) {
        **hud = if **hud == Visibility::Hidden {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if keys.just_pressed(KeyCode::F2) {
        streaming.quality = 1 - streaming.quality;
    }
    if keys.just_pressed(KeyCode::F12) {
        let _ = std::fs::create_dir_all("captures");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!(
                "captures/autumn-{}.png",
                time.elapsed_secs() as u64
            )));
    }
}
pub fn hud(
    lighting: Res<crate::lighting::Lighting>,
    weather: Res<crate::weather::WeatherState>,
    time: Res<Time>,
    wind: Res<WindSettings>,
    clock: Res<WindClock>,
    streaming: Res<Streaming>,
    camera: Single<&Explorer>,
    mut text: Single<&mut Text, With<Hud>>,
    mut average: Local<f32>,
) {
    *average = *average * 0.95 + time.delta_secs() * 0.05;
    let (resident, pending) = streaming.counts();
    text.0 = format!(
        "{}  ·  {:.0} FPS  ·  WIND {:.1} m/s {}\n{} patches / {} loading  ·  {} detail\n\nWASD move  ·  RMB look  ·  Shift faster  ·  F fly/walk\n1–4 viewpoints  ·  Arrows wind  ·  Space pause\nG gusts  ·  L leaves  ·  V debug  ·  F2 quality\nF1 hide controls  ·  F12 photograph  ·  Esc exit",
        if camera.flying { "FLY" } else { "WALK" },
        1.0 / average.max(0.0001),
        wind.speed,
        if clock.paused { "PAUSED" } else { "" },
        resident,
        pending,
        if streaming.quality == 0 {
            "Full"
        } else {
            "Reduced"
        }
    );
    text.0.push_str(&format!(
        "\nTime {:.2}h · {:.3}× · T hold · [ ] hour · , . speed",
        lighting.hour, lighting.speed
    ));
    text.0.push_str(&format!(
        "\nWeather: {} · {} · blend {:.1}/5s\nN next weather · P hold/resume cycle",
        weather.target.name(),
        if weather.automatic { "AUTO" } else { "HELD" },
        weather.blend
    ));
}
pub fn debug_view(
    mut gizmos: Gizmos,
    debug: Res<DebugView>,
    camera: Single<&Transform, With<Explorer>>,
    wind: Res<WindSettings>,
    clock: Res<WindClock>,
) {
    if debug.0 == 0 {
        return;
    }
    let origin = (Vec2::new(camera.translation.x, camera.translation.z) / 16.0).floor() * 16.0;
    for z in -4..=4 {
        for x in -4..=4 {
            let p = origin + Vec2::new(x as f32, z as f32) * 16.0;
            let root = Vec3::new(p.x, terrain::height(p.x, p.y) + 1.4, p.y);
            if debug.0 == 1 {
                gizmos.arrow(
                    root,
                    root + sample_wind(root, clock.seconds, &wind),
                    Color::srgb(0.7, 0.93, 1.0),
                );
            } else {
                gizmos.rect(
                    Isometry3d::new(root, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
                    Vec2::splat(16.0),
                    Color::srgb(1.0, 0.65, 0.2),
                );
            }
        }
    }
}
pub fn automation(
    look: Res<crate::look::LookSettings>,
    weather_gpu: Res<crate::weather_render::WeatherGpu>,
    weather: Res<crate::weather::WeatherState>,
    mut options: ResMut<RunOptions>,
    time: Res<Time>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut camera: Single<(&mut Transform, &mut Explorer)>,
    streaming: Res<Streaming>,
    quality: Res<crate::quality::QualitySettings>,
    windows: Query<&Window>,
    adapter: Option<Res<bevy::render::renderer::RenderAdapterInfo>>,
    grass: Query<(&Name, &ViewVisibility, &Mesh3d)>,
    foliage: Res<crate::foliage::FoliageAssets>,
) {
    options.frames += 1;
    if options.benchmark {
        let now = std::time::Instant::now();
        let epoch = *options.benchmark_epoch.get_or_insert(now);
        let dt = options
            .benchmark_wall
            .replace(now)
            .map_or(0., |last| now.duration_since(last).as_secs_f32() * 1000.);
        let ready = weather_gpu
            .pipelines_ready
            .load(std::sync::atomic::Ordering::Acquire)
            && streaming.counts().0 > 100
            && streaming.probes_ready()
            && options.gpu_verified
            && options.cloud_verified
            && weather_gpu
                .haze_ready
                .load(std::sync::atomic::Ordering::Acquire)
            && (!look.ethereal
                || (weather_gpu
                    .look_ready
                    .load(std::sync::atomic::Ordering::Acquire)
                    && weather_gpu
                        .probes_ready
                        .load(std::sync::atomic::Ordering::Acquire)
                        == streaming.probe_generation));
        if options.benchmark_start.is_none() {
            options.benchmark_stable = if ready {
                options.benchmark_stable + 1
            } else {
                0
            };
            assert!(
                epoch.elapsed().as_secs_f32() < 180.,
                "benchmark readiness timed out"
            );
            if options.benchmark_stable >= 60 && epoch.elapsed().as_secs_f32() >= 30. {
                options.benchmark_start = Some(now);
                options.last_probe_bytes = weather_gpu
                    .uploads
                    .bytes
                    .load(std::sync::atomic::Ordering::Relaxed);
                if let (Some(adapter), Some(window)) = (adapter.as_ref(), windows.iter().next()) {
                    info!(
                        "BENCHMARK_CONTEXT {{\"adapter\":{:?},\"backend\":\"{:?}\",\"resolution\":[{},{}],\"quality\":{:?},\"cloud_quality\":\"{}\",\"present_mode\":\"{:?}\",\"grass_counts\":{:?},\"grass_segments\":{:?},\"grass_range\":{:?},\"haze\":{:?},\"shadow_distance\":{},\"contact_steps\":{},\"msaa_samples\":4}}",
                        adapter.name,
                        adapter.backend,
                        window.physical_width(),
                        window.physical_height(),
                        quality.name,
                        if weather.quarter { "quarter" } else { "half" },
                        window.present_mode,
                        quality.grass_counts,
                        quality.grass_segments,
                        quality.grass_range,
                        quality.haze.to_array(),
                        quality.shadow_distance,
                        quality.contact_steps
                    );
                }
                info!("BENCHMARK ready startup_seconds={:.3}", time.elapsed_secs());
            }
        } else {
            let elapsed = now
                .duration_since(options.benchmark_start.unwrap())
                .as_secs_f64();
            options.samples.push(dt);
            options.phase_samples[weather.benchmark_phase()].push(dt);
            let total_bytes = weather_gpu
                .uploads
                .bytes
                .load(std::sync::atomic::Ordering::Relaxed);
            let probe_bytes = total_bytes.saturating_sub(options.last_probe_bytes);
            options.last_probe_bytes = total_bytes;
            let mut visible_grass = 0;
            let mut selected_blades = 0;
            for (name, visible, mesh) in &grass {
                if name.as_str() == "Grass patch" && visible.get() {
                    visible_grass += 1;
                    if let Some(lod) = foliage
                        .grass_meshes
                        .iter()
                        .position(|handle| *handle == mesh.0)
                    {
                        selected_blades += quality.grass_counts[lod];
                    }
                }
            }
            options.benchmark_rows.push(BenchmarkRow {
                elapsed,
                frame_ms: dt,
                resident: streaming.counts().0,
                pending: streaming.counts().1,
                probe_bytes,
                stream_ms: streaming.stream_ms,
                phase: weather.benchmark_phase(),
                uploads: streaming.uploads_this_frame,
                upload_bytes: streaming.upload_bytes_this_frame,
                visible_grass,
                selected_blades,
            });
        }
        if options.benchmark_path {
            let seconds = options
                .benchmark_start
                .map_or(0., |start| start.elapsed().as_secs_f32());
            *camera.0 = bookmark(3);
            camera.0.translation.z -= seconds * 4.;
            let path = crate::foliage::woodland_path(camera.0.translation.z);
            camera.0.translation.x +=
                (path - camera.0.translation.x) * (seconds / 2.).clamp(0., 1.);
            camera.0.translation.y =
                terrain::height(camera.0.translation.x, camera.0.translation.z) + 2.2;
            camera.1.flying = true;
        } else if !options.benchmark_stationary {
            let t = options
                .benchmark_start
                .map_or(0., |start| start.elapsed().as_secs_f32())
                * 0.035;
            let p = Vec3::new(
                t.sin() * 700.0,
                terrain::height(t.sin() * 700.0, t.cos() * 700.0) + 12.0,
                t.cos() * 700.0,
            );
            camera.0.translation = p;
            camera.0.look_at(Vec3::new(0.0, 12.0, 0.0), Vec3::Y);
            let (y, p, _) = camera.0.rotation.to_euler(EulerRot::YXZ);
            camera.1.yaw = y;
            camera.1.pitch = p;
            camera.1.flying = true;
        }
    }
    if options.capture && options.frames == 600 {
        let _ = std::fs::create_dir_all("captures");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("captures/overview.png"));
    }
    if (options.smoke && options.frames >= 720)
        || (options.benchmark
            && options
                .benchmark_start
                .is_some_and(|start| start.elapsed().as_secs_f32() >= options.benchmark_seconds))
    {
        if !options.samples.is_empty() {
            options.samples.sort_by(f32::total_cmp);
            let n = options.samples.len();
            info!(
                "BENCHMARK median={:.2}ms p95={:.2}ms max={:.2}ms peak_patches={}",
                options.samples[n / 2],
                options.samples[n * 95 / 100],
                options.samples[n - 1],
                streaming.peak_resident
            );
        }
        if let Some(path) = &options.benchmark_output {
            use std::io::Write;
            let mut file = std::io::BufWriter::new(
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(path)
                    .expect("new benchmark output file"),
            );
            writeln!(
                file,
                "elapsed_s,frame_ms,resident,pending,probe_upload_bytes,stream_ms,phase,uploads,estimated_upload_bytes,visible_grass_any_view,selected_blades"
            )
            .unwrap();
            for row in &options.benchmark_rows {
                writeln!(
                    file,
                    "{:.6},{:.6},{},{},{},{:.6},{},{},{},{},{}",
                    row.elapsed,
                    row.frame_ms,
                    row.resident,
                    row.pending,
                    row.probe_bytes,
                    row.stream_ms,
                    row.phase,
                    row.uploads,
                    row.upload_bytes,
                    row.visible_grass,
                    row.selected_blades
                )
                .unwrap();
            }
        }
        if !options.samples.is_empty() {
            let s = &options.samples;
            info!(
                "BENCHMARK p99={:.2}ms over16_67={} over33_33={} over50={} samples={}",
                s[s.len() * 99 / 100],
                s.iter().filter(|v| **v > 16.666667).count(),
                s.iter().filter(|v| **v > 33.333334).count(),
                s.iter().filter(|v| **v > 50.).count(),
                s.len()
            );
        }
        for (label, samples) in ["initial", "transition", "settled"]
            .into_iter()
            .zip(&mut options.phase_samples)
        {
            if samples.is_empty() {
                continue;
            }
            samples.sort_by(f32::total_cmp);
            let n = samples.len();
            info!(
                "BENCHMARK phase={} samples={} median={:.2}ms p95={:.2}ms max={:.2}ms over50ms={}",
                label,
                n,
                samples[n / 2],
                samples[n * 95 / 100],
                samples[n - 1],
                samples.iter().filter(|v| **v > 50.).count()
            );
        }
        info!(
            "TRANSPORT generation={} visibility_bytes={} queued={} uploads_this_frame={}",
            streaming.probe_generation,
            streaming.probe_data.len() * 16,
            streaming.counts().1,
            streaming.uploads_this_frame
        );
        assert!(
            !options.smoke
                || ((!look.ethereal
                    || (streaming.probes_ready()
                        && weather_gpu
                            .look_ready
                            .load(std::sync::atomic::Ordering::Acquire)
                        && weather_gpu
                            .probes_ready
                            .load(std::sync::atomic::Ordering::Acquire)
                            == streaming.probe_generation))
                    && options.gpu_verified
                    && options.cloud_verified
                    && weather_gpu
                        .haze_ready
                        .load(std::sync::atomic::Ordering::Acquire)),
            "GPU wind/terrain parity or cloud checks were not verified"
        );
        info!(
            "SMOKE completed: {} frames, {} generated patches",
            options.frames, streaming.completed
        );
        exit.write(AppExit::Success);
    }
}
