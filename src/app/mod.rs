pub mod config;
use crate::{camera, capture, wind, world};
use autumn_engine::runtime::{EngineSet, StartupSet};
use bevy::{
    prelude::*,
    window::{PresentMode, WindowResolution},
};
pub fn run() {
    let launch = std::time::Instant::now();
    let args: Vec<_> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Autumn — native wind-driven landscape\n\ncargo run --release [-- --smoke --capture | --benchmark]\n\n--smoke      Run 720 frames and require GPU parity validation\n--capture    Save captures/overview.png at frame 600\n--benchmark  Run a 15-second performance sample (--duration overrides)\n--visual-test  Deterministic PNG sequence (exclusive run mode)\n--view meadow|grove|vista|woodland  --wind-preset calm|cinematic|strong\n--output PATH  --duration SECONDS  --capture-fps FPS (divisor of 60)\n--weather clear|cloudy|foggy|rain  --weather-hold  --weather-cycle\n--weather-transition-to STATE (2s delay; 5s in benchmarks)  --cloud-quality half|quarter\n--review-matrix  Capture all views/times/weather (with --visual-test)\n--look baseline|ethereal  --exposure-ev100 EV\n--lighting-profile PATH  --lighting-panel (F4 toggles live controls)\n--time-of-day HOUR  --day-length SECONDS  --time-hold  --time-cycle  --camera-travel (visual tests)\n--benchmark-stationary  Hold camera still to isolate transition timing\n--benchmark-path  Follow the woodland path\n--benchmark-output PATH  Write raw wall-clock CSV (new file)\n--profile-gpu  Diagnostic GPU spans and CPU render timings\n--benchmark-skip haze,look,probes,clouds,environment  Diagnostic isolation only\n\nWASD move, RMB look, F fly, 1–4 bookmarks, arrows wind, N next weather, P hold weather, Space pause, F1 controls, T hold time, [ ] hour, , . time speed, F3 lighting diagnostics."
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
    let visual = capture::VisualTest::parse(&args);
    let mut app = App::new();
    let (authoring, panel) = config::lighting_profile(&args);
    app.insert_resource(authoring)
        .insert_resource(panel)
        .insert_resource(crate::devtools::automation::RunState {
            benchmark_epoch: Some(launch),
            ..default()
        })
        .insert_resource(config::runtime_settings(&args));
    if args.iter().any(|a| a == "--benchmark") {
        app.insert_resource(bevy::winit::WinitSettings::continuous());
    }
    if let Some(visual) = visual {
        app.insert_resource(visual);
    }
    app.insert_resource(config::RunOptions {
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
        benchmark_path: args.iter().any(|a| a == "--benchmark-path"),
        benchmark_output: args
            .iter()
            .position(|a| a == "--benchmark-output")
            .map(|i| args.get(i + 1).expect("missing benchmark output").into()),
        benchmark_stationary: args.iter().any(|a| a == "--benchmark-stationary"),
        capture: args.iter().any(|a| a == "--capture"),
    })
    .insert_resource(config::weather(&args))
    .insert_resource(config::lighting(&args))
    .insert_resource(config::look(&args))
    .insert_resource(Time::<Fixed>::from_hz(60.0))
    .insert_resource(wind::WindSettings::preset(preset))
    .init_resource::<wind::WindClock>()
    .init_resource::<world::Streaming>()
    .init_resource::<crate::devtools::debug::DebugView>()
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
    .add_plugins(autumn_engine::AutumnEnginePlugin)
    .add_plugins(capture::CapturePlugin {
        live_noise: args.iter().any(|a| a == "--live-lighting-noise"),
    })
    .add_plugins(crate::devtools::lighting_panel::AuthoringPlugin)
    .add_systems(
        Startup,
        (crate::game::scene::setup, crate::ui::setup)
            .chain()
            .in_set(StartupSet::Scene),
    )
    .add_systems(
        Update,
        (camera::controls, crate::devtools::controls::shortcuts)
            .chain()
            .in_set(EngineSet::Input),
    )
    .add_systems(
        Update,
        crate::devtools::automation::automation.in_set(EngineSet::Automation),
    )
    .add_systems(Update, capture::update.in_set(EngineSet::Capture))
    .add_systems(Update, bridge_timing.in_set(EngineSet::Timing))
    .add_systems(
        Update,
        crate::devtools::controls::weather_controls.in_set(EngineSet::WeatherInput),
    )
    .add_systems(
        Update,
        crate::devtools::controls::lighting_controls.in_set(EngineSet::LightingInput),
    )
    .add_systems(
        Update,
        (crate::ui::hud, crate::devtools::debug::debug_view)
            .chain()
            .in_set(EngineSet::Overlay),
    )
    .run();
}

fn bridge_timing(
    mut commands: Commands,
    visual: Option<Res<capture::VisualTest>>,
    options: Res<config::RunOptions>,
    state: Res<crate::devtools::automation::RunState>,
    mut settings: ResMut<autumn_engine::runtime::RuntimeSettings>,
) {
    settings.hold_environment = options.benchmark && state.benchmark_start.is_none();
    if let Some(visual) = visual {
        commands.insert_resource(autumn_engine::runtime::DeterministicStep {
            dt: visual.dt,
            started: visual.started,
        });
    } else {
        commands.remove_resource::<autumn_engine::runtime::DeterministicStep>();
    }
}
