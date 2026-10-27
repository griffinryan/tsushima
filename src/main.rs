mod camera;
mod foliage;
mod impostor;
mod leaves;
mod terrain;
mod wind;
mod world;

use bevy::{
    prelude::*,
    window::{PresentMode, WindowResolution},
};
fn main() {
    let args: Vec<_> = std::env::args().collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        println!(
            "Autumn — native wind-driven landscape\n\ncargo run --release [-- --smoke --capture | --benchmark]\n\n--smoke      Run 720 frames and require GPU parity validation\n--capture    Save captures/overview.png at frame 600\n--benchmark  Run a ten-minute traversal and report frame-time percentiles\n\nWASD move, RMB look, F fly, 1–3 bookmarks, arrows wind, F1 controls."
        );
        return;
    }
    App::new()
        .insert_resource(camera::RunOptions {
            smoke: args.iter().any(|a| a == "--smoke"),
            benchmark: args.iter().any(|a| a == "--benchmark"),
            capture: args.iter().any(|a| a == "--capture"),
            ..default()
        })
        .insert_resource(Time::<Fixed>::from_hz(60.0))
        .init_resource::<wind::WindSettings>()
        .init_resource::<wind::WindClock>()
        .init_resource::<world::Streaming>()
        .init_resource::<camera::DebugView>()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Autumn — a shared wind".into(),
                        resolution: WindowResolution::new(1920, 1080)
                            .with_scale_factor_override(1.0),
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
        .add_plugins((
            MaterialPlugin::<foliage::FoliageMaterial>::default(),
            leaves::LeavesPlugin,
        ))
        .add_systems(
            Startup,
            (
                wind::setup,
                foliage::setup,
                world::setup,
                camera::setup,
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
        .init_resource::<wind::WindSettings>()
        .init_resource::<wind::WindClock>()
        .init_resource::<world::Streaming>()
        .init_resource::<camera::RunOptions>()
        .init_resource::<camera::DebugView>()
        .add_systems(
            Startup,
            (
                wind::setup,
                foliage::setup,
                world::setup,
                camera::setup,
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
                camera::hud,
            )
                .chain(),
        );
        // Exercise the real camera/control setup, excluding only GPU execution and gizmo drawing.
        app.finish();
        app.cleanup();
        app.update();
        let camera = app
            .world_mut()
            .query_filtered::<Entity, With<camera::Explorer>>()
            .single(app.world())
            .unwrap();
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
            let deadline = Instant::now() + Duration::from_secs(10);
            loop {
                app.update();
                let state = app.world().resource::<world::Streaming>();
                let (resident, pending) = state.counts();
                assert!(resident < 600, "resident patches must remain bounded");
                assert!(pending <= 8, "generation task budget exceeded");
                if resident > 100 && pending == 0 {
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
