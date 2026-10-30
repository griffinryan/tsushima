//! Headless integration coverage for the real landscape streaming systems.
use crate::render::leaves;
use crate::world::streaming as world;
use crate::*;
use bevy::prelude::*;
use bevy::{asset::AssetApp, render::storage::ShaderBuffer};
use std::time::{Duration, Instant};

use bevy::{
    camera::{Exposure, Hdr},
    core_pipeline::tonemapping::Tonemapping,
    light::{
        Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder,
        atmosphere::ScatteringMedium,
    },
    pbr::{AtmosphereSettings, ContactShadows, DistanceFog, FogFalloff},
    post_process::bloom::Bloom,
};

fn setup_view(
    mut commands: Commands,
    mut mediums: ResMut<Assets<ScatteringMedium>>,
    settings: Res<runtime::RuntimeSettings>,
) {
    commands.spawn(Atmosphere::earth(
        mediums.add(ScatteringMedium::earth(128, 128)),
    ));
    let transform = Transform::from_xyz(-12., terrain::height(-12., 24.) + 2.6, 24.);
    commands.spawn((
        Name::new("Explorer"),
        Camera3d::default(),
        runtime::PrimaryView,
        transform,
        Projection::Perspective(PerspectiveProjection {
            far: 3500.0,
            fov: 58.0_f32.to_radians(),
            ..default()
        }),
        Msaa::Sample4,
        bevy::light::ShadowFilteringMethod::Gaussian,
        Hdr,
        ContactShadows {
            linear_steps: 8,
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
            shadow_maps_enabled: !settings.skip.contains("shadows"),
            contact_shadows_enabled: !settings.skip.contains("contact"),
            ..default()
        },
        Transform::from_xyz(-0.65, 0.42, -0.55).looking_at(Vec3::ZERO, Vec3::Y),
        CascadeShadowConfigBuilder {
            num_cascades: 4,
            maximum_distance: 320.0,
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
}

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
        AssetPlugin {
            file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into(),
            ..default()
        },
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
    .init_asset::<render::materials::FoliageMaterial>()
    .init_asset::<render::materials::SurfaceMaterial>()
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
    .add_plugins(runtime::RuntimePlugin)
    .add_systems(
        Startup,
        (
            render::wind::setup,
            setup_view,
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
            wind::update,
            render::wind::upload,
            leaves::emitters,
            world::stream,
            world::benchmark_hide,
        )
            .chain(),
    );
    app.add_systems(PostUpdate, bevy::camera::visibility::calculate_bounds);
    // Exercise actual engine generation, material setup, bounds, and cancellation without GPU execution.
    app.finish();
    app.cleanup();
    app.update();
    let camera = app
        .world_mut()
        .query_filtered::<Entity, With<runtime::PrimaryView>>()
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
                        let center = transform.translation.xz() + Vec2::splat(foliage::PATCH * 0.5);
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
