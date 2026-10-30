//! Material layouts shared by color, depth, and shadow passes.
use bevy::prelude::*;

use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    render::{render_resource::AsBindGroup, storage::ShaderBuffer},
    shader::ShaderRef,
};
pub type SurfaceMaterial = ExtendedMaterial<StandardMaterial, Surface>;
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Surface {
    #[storage(106, read_only)]
    pub weather: Handle<ShaderBuffer>,
    #[texture(107)]
    #[sampler(108)]
    pub cloud_shadows: Handle<Image>,
    #[storage(109, read_only)]
    pub sky_visibility: Handle<ShaderBuffer>,
    #[storage(112, read_only)]
    pub sky_irradiance: Handle<ShaderBuffer>,
}
impl MaterialExtension for Surface {
    fn fragment_shader() -> ShaderRef {
        "shaders/weather_surface.wgsl".into()
    }
}

pub type FoliageMaterial = ExtendedMaterial<StandardMaterial, Vegetation>;
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct Vegetation {
    #[storage(100, read_only)]
    pub wind: Handle<ShaderBuffer>,
    #[storage(101, read_only)]
    pub instances: Handle<ShaderBuffer>,
    // x: kind (grass, canopy, wood, detached leaf); y: LOD; z: reserved; w: reserved
    #[uniform(102)]
    pub settings: Vec4,
    #[uniform(103)]
    pub counts: Vec4,
    #[uniform(104)]
    pub fades: Vec4,
    #[uniform(105)]
    pub range: Vec4,
    #[storage(106, read_only)]
    pub weather: Handle<ShaderBuffer>,
    #[texture(107)]
    #[sampler(108)]
    pub cloud_shadows: Handle<Image>,
    #[storage(109, read_only)]
    pub sky_visibility: Handle<ShaderBuffer>,
    #[storage(112, read_only)]
    pub sky_irradiance: Handle<ShaderBuffer>,
}
impl MaterialExtension for Vegetation {
    fn specialize(
        _pipeline: &bevy::pbr::MaterialExtensionPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _layout: &bevy::mesh::MeshVertexBufferLayoutRef,
        key: bevy::pbr::MaterialExtensionKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        if key
            .mesh_key
            .contains(bevy::pbr::MeshPipelineKey::UNCLIPPED_DEPTH_ORTHO)
        {
            descriptor
                .vertex
                .shader_defs
                .push("FOLIAGE_SHADOW_PASS".into());
        }
        Ok(())
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/weather_surface.wgsl".into()
    }
    fn vertex_shader() -> ShaderRef {
        "shaders/vegetation.wgsl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        "shaders/vegetation.wgsl".into()
    }
}
