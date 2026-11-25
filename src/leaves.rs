use crate::{
    camera::Explorer,
    foliage::{self, FoliageMaterial},
    terrain::Geometry,
    wind::WindBuffer,
    world::Trees,
};
use bevy::{
    camera::visibility::NoFrustumCulling,
    core_pipeline::schedule::camera_driver,
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        gpu_readback::{Readback, ReadbackComplete},
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{storage_buffer, storage_buffer_read_only},
            *,
        },
        renderer::{RenderContext, RenderDevice, RenderGraph},
        storage::{GpuShaderBuffer, ShaderBuffer},
    },
};
const COUNT: usize = 512;
#[derive(Resource, Clone, ExtractResource)]
pub struct LeafBuffers {
    pub wind: Handle<ShaderBuffer>,
    pub particles: Handle<ShaderBuffer>,
    pub emitters: Handle<ShaderBuffer>,
}
pub struct LeavesPlugin;
impl Plugin for LeavesPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ExtractResourcePlugin::<LeafBuffers>::default());
        app.sub_app_mut(RenderApp)
            .add_systems(RenderStartup, init_pipeline)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(RenderGraph, simulate.before(camera_driver));
    }
}
pub fn setup(
    mut commands: Commands,
    wind: Res<WindBuffer>,
    weather: Res<crate::weather_render::WeatherGpu>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FoliageMaterial>>,
) {
    let mut data = Vec::new();
    let mut g = Geometry::default();
    for i in 0..COUNT {
        data.extend([
            Vec4::ZERO,
            Vec4::ZERO,
            Vec4::new(i as f32 * 1.73, 0.0, 0.0, 0.0),
        ]);
        foliage::leaf(
            &mut g,
            Vec3::ZERO,
            Vec3::X * 0.13,
            Vec3::Y * 0.13,
            Vec4::new(0.65, 0.23 + (i % 4) as f32 * 0.06, 0.025, 1.0),
            0.0,
            i as f32,
        );
    }
    data.extend([Vec4::ZERO; 12]);
    let particles = buffers.add(ShaderBuffer::from(data));
    commands
        .spawn(Readback::buffer_range(
            particles.clone(),
            (COUNT * 3 * 16) as u64,
            12 * 16,
        ))
        .observe(
            |event: On<ReadbackComplete>,
             mut commands: Commands,
             mut options: ResMut<crate::camera::RunOptions>| {
                if options.gpu_verified {
                    return;
                }
                let data: Vec<Vec4> = event.to_shader_type();
                if data.len() < 12 || data[11].w != 1.0 {
                    return;
                }
                for i in 0..6 {
                    let p = Vec3::new(64.0 - i as f32 * 31.7, 8.0, -32.0 + i as f32 * 19.1);
                    let name = ["calm", "cinematic", "strong"][i % 3];
                    let mut settings = crate::wind::WindSettings::preset(name);
                    settings.angle = 0.65 + i as f32 * 0.7;
                    settings.phase_correction = Vec2::new(i as f32 * 13.7, -(i as f32) * 7.1);
                    let expected = crate::wind::sample_wind(p, 3.0 + i as f32 * 2.1, &settings);
                    assert!(
                        (data[i * 2].truncate() - expected).length() < 0.003,
                        "CPU/GPU wind mismatch at case {i}"
                    );
                    assert!(
                        (data[i * 2 + 1].x - crate::terrain::height(p.x, p.z)).abs() < 0.003,
                        "CPU/GPU terrain mismatch"
                    );
                }
                options.gpu_verified = true;
                info!("GPU wind and terrain parity verified");
                commands.entity(event.entity).despawn();
            },
        );
    let emitters = buffers.add(ShaderBuffer::from(vec![Vec4::new(0.0, 0.0, 0.0, -1.0); 32]));
    let mat = materials.add(foliage::material(
        &weather,
        wind.0.clone(),
        particles.clone(),
        3.0,
        0.0,
    ));
    commands.spawn((
        Name::new("GPU falling leaves"),
        Mesh3d(meshes.add(g.mesh())),
        MeshMaterial3d(mat),
        NoFrustumCulling,
    ));
    commands.insert_resource(LeafBuffers {
        wind: wind.0.clone(),
        particles,
        emitters,
    });
}
pub fn emitters(
    camera: Single<&Transform, With<Explorer>>,
    trees: Res<Trees>,
    handles: Res<LeafBuffers>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    let mut nearby: Vec<_> = trees
        .0
        .iter()
        .filter(|t| t.position.distance(camera.translation) < 95.0)
        .collect();
    nearby.sort_by(|a, b| {
        a.position
            .distance_squared(camera.translation)
            .total_cmp(&b.position.distance_squared(camera.translation))
    });
    let mut data = vec![Vec4::new(0.0, 0.0, 0.0, -1.0); 32];
    for (i, t) in nearby.iter().take(16).enumerate() {
        data[i * 2] = t.position.extend(t.scale);
        data[i * 2 + 1] = Vec4::new(t.rotation, t.variant as f32, 0.0, 0.0);
    }
    if let Some(mut b) = buffers.get_mut(&handles.emitters) {
        b.set_data(data);
    }
}
#[derive(Resource)]
struct Pipeline {
    layout: BindGroupLayoutDescriptor,
    pipeline: CachedComputePipelineId,
}
#[derive(Resource)]
struct Bindings(BindGroup);
fn leaf_bind_group_layout() -> BindGroupLayoutDescriptor {
    BindGroupLayoutDescriptor::new(
        "leaf simulation",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                // The boolean controls dynamic offsets, not storage access.
                storage_buffer_read_only::<Vec<Vec4>>(false),
                storage_buffer::<Vec<Vec4>>(false),
                storage_buffer_read_only::<Vec<Vec4>>(false),
            ),
        ),
    )
}
fn init_pipeline(mut commands: Commands, assets: Res<AssetServer>, cache: Res<PipelineCache>) {
    let layout = leaf_bind_group_layout();
    let pipeline = cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("leaf integration".into()),
        layout: vec![layout.clone()],
        shader: assets.load("shaders/leaves.wgsl"),
        entry_point: Some("simulate".into()),
        ..default()
    });
    commands.insert_resource(Pipeline { layout, pipeline });
}
fn prepare(
    mut commands: Commands,
    pipeline: Res<Pipeline>,
    handles: Option<Res<LeafBuffers>>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
) {
    let Some(handles) = handles else {
        return;
    };
    let (Some(wind), Some(particles), Some(emitters)) = (
        buffers.get(&handles.wind),
        buffers.get(&handles.particles),
        buffers.get(&handles.emitters),
    ) else {
        return;
    };
    commands.insert_resource(Bindings(device.create_bind_group(
        "leaf simulation",
        &cache.get_bind_group_layout(&pipeline.layout),
        &BindGroupEntries::sequential((
            wind.buffer.as_entire_binding(),
            particles.buffer.as_entire_binding(),
            emitters.buffer.as_entire_binding(),
        )),
    )));
}
fn simulate(
    profile: Res<crate::gpu_profile::GpuProfile>,
    mut context: RenderContext,
    pipeline: Res<Pipeline>,
    bindings: Option<Res<Bindings>>,
    cache: Res<PipelineCache>,
) {
    let Some(bindings) = bindings else {
        return;
    };
    let Some(compute) = cache.get_compute_pipeline(pipeline.pipeline) else {
        return;
    };
    let mut pass = context
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("leaves"),
            timestamp_writes: profile.compute("leaves"),
        });
    pass.set_pipeline(compute);
    pass.set_bind_group(0, &bindings.0, &[]);
    pass.dispatch_workgroups(COUNT as u32 / 64, 1, 1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaf_layout_matches_shader_access_without_dynamic_offsets() {
        let layout = leaf_bind_group_layout();
        assert_eq!(layout.entries.len(), 3);
        for (binding, read_only) in [true, false, true].into_iter().enumerate() {
            let entry = &layout.entries[binding];
            assert_eq!(entry.binding, binding as u32);
            assert_eq!(entry.visibility, ShaderStages::COMPUTE);
            assert_eq!(entry.count, None);
            let BindingType::Buffer {
                ty,
                has_dynamic_offset,
                ..
            } = entry.ty
            else {
                panic!("binding {binding} must be a storage buffer");
            };
            assert_eq!(
                ty,
                BufferBindingType::Storage { read_only },
                "binding {binding}"
            );
            assert!(
                !has_dynamic_offset,
                "binding {binding} receives no dynamic offsets"
            );
        }
    }
}
