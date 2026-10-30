use crate::{
    app::config::RunOptions,
    game::camera::{Explorer, bookmark},
    terrain,
    world::Streaming,
};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
#[derive(Resource, Default)]
pub struct RunState {
    pub benchmark_start: Option<std::time::Instant>,
    pub benchmark_wall: Option<std::time::Instant>,
    pub benchmark_epoch: Option<std::time::Instant>,
    pub benchmark_stable: u32,
    pub benchmark_rows: Vec<(f64, f32, usize, usize, u64, f32, usize)>,
    pub phase_samples: [Vec<f32>; 3],
    pub frames: u32,
    pub samples: Vec<f32>,
}
pub fn automation(
    look: Res<crate::look::LookSettings>,
    weather_gpu: Res<autumn_engine::diagnostics::RenderStatus>,
    weather: Res<crate::weather::WeatherState>,
    options: Res<RunOptions>,
    mut state: ResMut<RunState>,
    parity: Res<autumn_engine::diagnostics::ParityStatus>,
    time: Res<Time>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
    mut camera: Single<(&mut Transform, &mut Explorer)>,
    streaming: Res<Streaming>,
) {
    state.frames += 1;
    if options.benchmark {
        let now = std::time::Instant::now();
        let epoch = *state.benchmark_epoch.get_or_insert(now);
        let dt = state
            .benchmark_wall
            .replace(now)
            .map_or(0., |last| now.duration_since(last).as_secs_f32() * 1000.);
        let ready = weather_gpu.pipelines_ready()
            && streaming.counts().0 > 100
            && streaming.probes_ready()
            && parity.gpu_verified()
            && parity.cloud_verified()
            && weather_gpu.haze_ready()
            && (!look.ethereal
                || (weather_gpu.look_ready()
                    && weather_gpu.probe_generation() == streaming.probe_generation));
        if state.benchmark_start.is_none() {
            state.benchmark_stable = if ready { state.benchmark_stable + 1 } else { 0 };
            assert!(
                epoch.elapsed().as_secs_f32() < 180.,
                "benchmark readiness timed out"
            );
            if state.benchmark_stable >= 60 && epoch.elapsed().as_secs_f32() >= 30. {
                state.benchmark_start = Some(now);
                info!("BENCHMARK ready startup_seconds={:.3}", time.elapsed_secs());
            }
        } else {
            let elapsed = now
                .duration_since(state.benchmark_start.unwrap())
                .as_secs_f64();
            state.samples.push(dt);
            state.phase_samples[weather.benchmark_phase()].push(dt);
            state.benchmark_rows.push((
                elapsed,
                dt,
                streaming.counts().0,
                streaming.counts().1,
                weather_gpu.uploaded_bytes(),
                streaming.stream_ms,
                weather.benchmark_phase(),
            ));
        }
        if options.benchmark_path {
            let seconds = state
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
            let t = state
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
    if options.capture && state.frames == 600 {
        let _ = std::fs::create_dir_all("captures");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk("captures/overview.png"));
    }
    if (options.smoke && state.frames >= 720)
        || (options.benchmark
            && state
                .benchmark_start
                .is_some_and(|start| start.elapsed().as_secs_f32() >= options.benchmark_seconds))
    {
        if !state.samples.is_empty() {
            state.samples.sort_by(f32::total_cmp);
            let n = state.samples.len();
            info!(
                "BENCHMARK median={:.2}ms p95={:.2}ms max={:.2}ms peak_patches={}",
                state.samples[n / 2],
                state.samples[n * 95 / 100],
                state.samples[n - 1],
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
                "elapsed_s,frame_ms,resident,pending,probe_upload_bytes,stream_ms,phase"
            )
            .unwrap();
            for (elapsed, ms, resident, pending, bytes, stream_ms, phase) in &state.benchmark_rows {
                writeln!(
                    file,
                    "{elapsed:.6},{ms:.6},{resident},{pending},{bytes},{stream_ms:.6},{phase}"
                )
                .unwrap();
            }
        }
        if !state.samples.is_empty() {
            let s = &state.samples;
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
            .zip(&mut state.phase_samples)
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
            streaming.visibility_bytes(),
            streaming.counts().1,
            streaming.uploads_this_frame
        );
        assert!(
            !options.smoke
                || ((!look.ethereal
                    || (streaming.probes_ready()
                        && weather_gpu.look_ready()
                        && weather_gpu.probe_generation() == streaming.probe_generation))
                    && parity.gpu_verified()
                    && parity.cloud_verified()
                    && weather_gpu.haze_ready()),
            "GPU wind/terrain parity or cloud checks were not verified"
        );
        info!(
            "SMOKE completed: {} frames, {} generated patches",
            state.frames, streaming.completed
        );
        exit.write(AppExit::Success);
    }
}
