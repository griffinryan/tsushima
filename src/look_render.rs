//! HDR local contrast and display mapping; UI is composited afterward.
use crate::weather_render::WeatherGpu;
use bevy::{
    core_pipeline::{
        schedule::{Core3d, Core3dSystems},
        tonemapping::tonemapping,
    },
    post_process::bloom::bloom,
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{binding_types::*, *},
        renderer::{RenderContext, RenderDevice, ViewQuery},
        storage::GpuShaderBuffer,
        view::ViewTarget,
    },
};
use std::sync::Mutex;
pub struct LookPlugin;
impl Plugin for LookPlugin {
    fn build(&self, app: &mut App) {
        let Some(r) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        r.add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(
                Core3d,
                render
                    .after(bloom)
                    .before(tonemapping)
                    .in_set(Core3dSystems::PostProcess),
            );
    }
}
#[derive(Component)]
struct LookView {
    layout: BindGroupLayoutDescriptor,
    pipelines: Vec<CachedRenderPipelineId>,
    textures: Vec<TextureView>,
    sampler: Sampler,
    bindings: Mutex<Vec<((TextureViewId, BufferId), Vec<BindGroup>)>>,
}
fn prepare(
    gpu: Res<WeatherGpu>,
    mut commands: Commands,
    views: Query<
        (
            Entity,
            &ViewTarget,
            &bevy::core_pipeline::tonemapping::Tonemapping,
        ),
        Without<LookView>,
    >,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
    assets: Res<AssetServer>,
) {
    if !gpu.streamed {
        return;
    }
    for (entity, target, _) in &views {
        let layout = BindGroupLayoutDescriptor::new(
            "look",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    texture_2d(TextureSampleType::Float { filterable: true }),
                    sampler(SamplerBindingType::Filtering),
                    storage_buffer_read_only::<Vec<Vec4>>(false),
                ),
            ),
        );
        let shader = assets.load("shaders/look.wgsl");
        let pipelines = [
            "grid", "grid_x", "grid_y", "wide", "wide_x", "wide_y", "finish",
        ]
        .iter()
        .map(|entry| {
            cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some(format!("look {entry}").into()),
                layout: vec![layout.clone()],
                vertex: VertexState {
                    shader: shader.clone(),
                    entry_point: Some("vertex".into()),
                    ..default()
                },
                fragment: Some(FragmentState {
                    shader: shader.clone(),
                    entry_point: Some((*entry).into()),
                    shader_defs: vec![],
                    targets: vec![Some(ColorTargetState {
                        format: if *entry == "finish" {
                            target.main_texture_format()
                        } else {
                            TextureFormat::Rgba16Float
                        },
                        blend: None,
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                ..default()
            })
        })
        .collect();
        let textures = (0..6)
            .map(|i| {
                device
                    .create_texture(&TextureDescriptor {
                        label: Some("local contrast"),
                        size: Extent3d {
                            width: if i < 3 { 128 } else { 64 },
                            height: if i < 3 { 64 * 16 } else { 32 },
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: TextureDimension::D2,
                        format: TextureFormat::Rgba16Float,
                        usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                        view_formats: &[],
                    })
                    .create_view(&default())
            })
            .collect();
        commands.entity(entity).insert(LookView {
            bindings: Mutex::new(Vec::new()),
            layout,
            pipelines,
            textures,
            sampler: device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                ..default()
            }),
        });
    }
}
fn render(
    profile: Res<crate::gpu_profile::GpuProfile>,
    view: ViewQuery<(
        &ViewTarget,
        &LookView,
        &bevy::core_pipeline::tonemapping::Tonemapping,
    )>,
    gpu: Res<WeatherGpu>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (target, look, mapping) = view.into_inner();
    if profile.skip("look") {
        gpu.look_ready
            .store(true, std::sync::atomic::Ordering::Release);
        return;
    }
    let Some(params) = buffers.get(&gpu.buffer) else {
        return;
    };
    let pipelines: Option<Vec<_>> = look
        .pipelines
        .iter()
        .map(|id| cache.get_render_pipeline(*id))
        .collect();
    let Some(pipelines) = pipelines else {
        return;
    };
    gpu.look_ready
        .store(true, std::sync::atomic::Ordering::Release);
    // Keep Bevy ACES until every custom stage is compiled; never expose raw HDR at startup.
    if *mapping != bevy::core_pipeline::tonemapping::Tonemapping::None {
        return;
    }
    let post = target.post_process_write();
    // The HDR source alternates between two persistent textures. Cache both sets;
    // resource replacement (resize/buffer growth) invalidates by identity.
    let key = (post.source.id(), params.buffer.id());
    let mut bindings = look.bindings.lock().unwrap();
    let index = if let Some(index) = bindings.iter().position(|(k, _)| *k == key) {
        index
    } else {
        if bindings.len() >= 2 {
            bindings.clear();
        }
        let groups = (0..7)
            .map(|i| {
                let source = match i {
                    1 => &look.textures[0],
                    2 => &look.textures[1],
                    4 => &look.textures[3],
                    5 => &look.textures[4],
                    _ => post.source,
                };
                // Do not bind a texture as both attachment and sampled input, even if the entry point ignores it.
                let grid = if i == 6 {
                    &look.textures[2]
                } else {
                    post.source
                };
                let wide = if i == 6 {
                    &look.textures[5]
                } else {
                    post.source
                };
                ctx.render_device().create_bind_group(
                    "look",
                    &cache.get_bind_group_layout(&look.layout),
                    &BindGroupEntries::sequential((
                        source,
                        grid,
                        wide,
                        &look.sampler,
                        params.buffer.as_entire_binding(),
                    )),
                )
            })
            .collect();
        bindings.push((key, groups));
        bindings.len() - 1
    };
    for (i, pipeline) in pipelines.iter().enumerate() {
        let bind = &bindings[index].1[i];
        let output = if i == 6 {
            post.destination
        } else {
            &look.textures[i]
        };
        let mut pass = ctx
            .command_encoder()
            .begin_render_pass(&RenderPassDescriptor {
                label: Some("look"),
                timestamp_writes: profile.render(
                    [
                        "look_grid",
                        "look_grid_x",
                        "look_grid_y",
                        "look_wide",
                        "look_wide_x",
                        "look_wide_y",
                        "look_finish",
                    ][i],
                ),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: output,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(default()),
                        store: StoreOp::Store,
                    },
                })],
                ..default()
            });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind, &[]);
        pass.draw(0..3, 0..1);
    }
    gpu.look_ready
        .store(true, std::sync::atomic::Ordering::Release);
}
