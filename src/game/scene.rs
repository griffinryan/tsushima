use super::camera::{Explorer, bookmark};
use bevy::{
    camera::{Exposure, Hdr},
    core_pipeline::tonemapping::Tonemapping,
    light::{
        Atmosphere, AtmosphereEnvironmentMapLight, CascadeShadowConfigBuilder,
        atmosphere::ScatteringMedium,
    },
    pbr::{AtmosphereSettings, ContactShadows, DistanceFog, FogFalloff},
    post_process::bloom::Bloom,
    prelude::*,
};
pub fn setup(
    mut commands: Commands,
    mut mediums: ResMut<Assets<ScatteringMedium>>,
    options: Res<crate::app::config::RunOptions>,
    settings: Res<autumn_engine::runtime::RuntimeSettings>,
) {
    commands.spawn(Atmosphere::earth(
        mediums.add(ScatteringMedium::earth(128, 128)),
    ));
    let transform = bookmark(options.initial_view);
    let (yaw, pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
    commands.spawn((
        Name::new("Explorer"),
        (Camera3d::default(), autumn_engine::runtime::PrimaryView),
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
