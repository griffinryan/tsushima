//! Bounded analytic GPU rain pool: stable identities, terrain impacts and splash quads.
use bevy::{
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    prelude::*,
    render::{render_resource::AsBindGroup, storage::ShaderBuffer},
    shader::ShaderRef,
};
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct RainMaterial {
    #[storage(0, read_only)]
    pub weather: Handle<ShaderBuffer>,
}
impl Material for RainMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/rain.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/rain.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}
pub struct RainPlugin;
impl Plugin for RainPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<RainMaterial>::default());
    }
}
pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<RainMaterial>>,
    weather: Res<crate::weather_render::WeatherGpu>,
) {
    let mut mesh = crate::terrain::Geometry::default();
    for i in 0..8192 {
        for splash in [false, true] {
            let start = mesh.positions.len() as u32;
            for (x, y) in [(-1., 0.), (1., 0.), (-1., 1.), (1., 1.)] {
                mesh.vertex(
                    Vec3::new(x, y, 0.),
                    Vec3::Y,
                    Vec4::ONE,
                    Vec2::new((x + 1.) * 0.5, y),
                    Vec2::new(i as f32, if splash { 1. } else { 0. }),
                );
            }
            mesh.triangle(start, start + 2, start + 1);
            mesh.triangle(start + 1, start + 2, start + 3);
        }
    }
    // Twelve jagged segments form the distant bolt, using the same seeded flash.
    for i in 0..12 {
        let start = mesh.positions.len() as u32;
        for (x, y) in [(-1., 0.), (1., 0.), (-1., 1.), (1., 1.)] {
            mesh.vertex(
                Vec3::new(x, y, 0.),
                Vec3::Y,
                Vec4::ONE,
                Vec2::new((x + 1.) * 0.5, y),
                Vec2::new(i as f32, 2.),
            );
        }
        mesh.triangle(start, start + 2, start + 1);
        mesh.triangle(start + 1, start + 2, start + 3);
    }
    commands.spawn((
        Name::new("Rain, terrain splashes and lightning"),
        Mesh3d(meshes.add(mesh.mesh())),
        MeshMaterial3d(materials.add(RainMaterial {
            weather: weather.buffer.clone(),
        })),
        NoFrustumCulling,
        NotShadowCaster,
    ));
}
