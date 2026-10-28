//! Reprojects sky radiance × static visibility into RGB irradiance SH each frame.
use crate::weather_render::WeatherGpu;
use bevy::{
    core_pipeline::schedule::camera_driver,
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{binding_types::*, *},
        renderer::{RenderContext, RenderDevice, RenderGraph},
        storage::GpuShaderBuffer,
        texture::GpuImage,
    },
};
pub struct SkyRelightPlugin;
impl Plugin for SkyRelightPlugin {
    fn build(&self, app: &mut App) {
        if let Some(r) = app.get_sub_app_mut(RenderApp) {
            r.add_systems(RenderStartup, init)
                .add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups))
                .add_systems(
                    RenderGraph,
                    compute
                        .after(crate::weather_render::WeatherCompute)
                        .before(camera_driver),
                );
        }
    }
}
#[derive(Resource)]
struct Pipeline {
    layout: BindGroupLayoutDescriptor,
    id: CachedComputePipelineId,
}
#[derive(Resource)]
struct Binding {
    bind: BindGroup,
    resources: (BufferId, BufferId, TextureViewId, BufferId, TextureViewId),
}
fn init(mut commands: Commands, assets: Res<AssetServer>, cache: Res<PipelineCache>) {
    let layout = BindGroupLayoutDescriptor::new(
        "sky relighting",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                storage_buffer_read_only::<Vec<Vec4>>(false),
                storage_buffer::<Vec<Vec4>>(false),
                texture_cube(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
                storage_buffer_read_only::<Vec<Vec4>>(false),
                texture_2d(TextureSampleType::Float { filterable: true }),
            ),
        ),
    );
    let id = cache.queue_compute_pipeline(ComputePipelineDescriptor {
        label: Some("sky relighting".into()),
        layout: vec![layout.clone()],
        shader: assets.load("shaders/sky_relight.wgsl"),
        entry_point: Some("main".into()),
        ..default()
    });
    commands.insert_resource(Pipeline { layout, id });
}
fn prepare(
    mut commands: Commands,
    gpu: Option<Res<WeatherGpu>>,
    pipeline: Res<Pipeline>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    old: Option<Res<Binding>>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    images: Res<RenderAssets<GpuImage>>,
) {
    let Some(gpu) = gpu else {
        return;
    };
    let (Some(visibility), Some(irradiance), Some(sky), Some(weather), Some(shadows)) = (
        buffers.get(&gpu.visibility),
        buffers.get(&gpu.irradiance),
        images.get(&gpu.specular),
        buffers.get(&gpu.buffer),
        images.get(&gpu.shadows),
    ) else {
        return;
    };
    let resources = (
        visibility.buffer.id(),
        irradiance.buffer.id(),
        sky.texture_view.id(),
        weather.buffer.id(),
        shadows.texture_view.id(),
    );
    if old.is_some_and(|old| old.resources == resources) {
        return;
    }
    commands.insert_resource(Binding {
        resources,
        bind: device.create_bind_group(
            "sky relighting",
            &cache.get_bind_group_layout(&pipeline.layout),
            &BindGroupEntries::sequential((
                visibility.buffer.as_entire_binding(),
                irradiance.buffer.as_entire_binding(),
                &sky.texture_view,
                &sky.sampler,
                weather.buffer.as_entire_binding(),
                &shadows.texture_view,
            )),
        ),
    });
}
fn compute(
    profile: Res<crate::gpu_profile::GpuProfile>,
    gpu: Res<WeatherGpu>,
    mut ctx: RenderContext,
    pipeline: Res<Pipeline>,
    cache: Res<PipelineCache>,
    binding: Option<Res<Binding>>,
) {
    if profile.skip("probes") {
        gpu.probes_ready.store(
            gpu.uploads
                .uploaded_generation
                .load(std::sync::atomic::Ordering::Acquire),
            std::sync::atomic::Ordering::Release,
        );
        return;
    }
    let (Some(pipeline), Some(binding)) = (cache.get_compute_pipeline(pipeline.id), binding) else {
        return;
    };
    let mut pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("probe_relight"),
            timestamp_writes: profile.compute("probe_relight"),
        });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, &binding.bind, &[]);
    let count = if gpu.streamed {
        gpu.uploads
            .active_probes
            .load(std::sync::atomic::Ordering::Acquire)
    } else {
        31 * 31 * 3
    };
    pass.dispatch_workgroups(count.div_ceil(64), 1, 1);
    gpu.probes_ready.store(
        gpu.uploads
            .uploaded_generation
            .load(std::sync::atomic::Ordering::Acquire),
        std::sync::atomic::Ordering::Release,
    );
}
