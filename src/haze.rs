//! Two-pass froxel haze: 128×64×64 cells, stored in a 2D atlas.
use crate::weather_render::WeatherGpu;
use bevy::shader::ShaderDefVal;
use bevy::{
    core_pipeline::{
        core_3d::{main_opaque_pass_3d, main_transparent_pass_3d},
        schedule::Core3d,
    },
    pbr::{MeshPipelineViewLayoutKey, MeshPipelineViewLayouts, MeshViewBindGroup, ViewKeyCache},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        render_asset::RenderAssets,
        render_resource::{binding_types::*, *},
        renderer::{RenderContext, RenderDevice, ViewQuery},
        storage::GpuShaderBuffer,
        texture::GpuImage,
        view::{ExtractedView, ViewDepthTexture, ViewTarget},
    },
};
pub struct HazePlugin;
impl Plugin for HazePlugin {
    fn build(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(
                Core3d,
                render_haze
                    .after(main_opaque_pass_3d)
                    .before(main_transparent_pass_3d),
            );
    }
}
#[derive(Component)]
struct HazeView {
    viewport: UVec4,
    visibility_id: BufferId,
    scatter: CachedRenderPipelineId,
    composite: CachedRenderPipelineId,
    integrate: CachedRenderPipelineId,
    scatter_bind: BindGroup,
    composite_bind: BindGroup,
    integrate_bind: BindGroup,
    atlas: TextureView,
    integrated: TextureView,
}
fn prepare(
    mut commands: Commands,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
    layouts: Res<MeshPipelineViewLayouts>,
    keys: Res<ViewKeyCache>,
    assets: Res<AssetServer>,
    gpu: Option<Res<WeatherGpu>>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    images: Res<RenderAssets<GpuImage>>,
    views: Query<(Entity, &ExtractedView, &ViewDepthTexture, Option<&HazeView>)>,
) {
    let Some(gpu) = gpu else {
        return;
    };
    let (Some(weather), Some(visibility), Some(shadows), Some(sky), Some(irradiance)) = (
        buffers.get(&gpu.buffer),
        buffers.get(&gpu.visibility),
        images.get(&gpu.shadows),
        images.get(&gpu.diffuse),
        buffers.get(&gpu.irradiance),
    ) else {
        return;
    };
    for (entity, view, depth, old) in &views {
        if old.is_some_and(|h| {
            h.viewport == view.viewport && h.visibility_id == visibility.buffer.id()
        }) {
            continue;
        }
        let Some(key) = keys.get(&view.retained_view_entity) else {
            continue;
        };
        let key: MeshPipelineViewLayoutKey = (*key).into();
        let multisampled = key.contains(MeshPipelineViewLayoutKey::MULTISAMPLED);
        let layout = BindGroupLayoutDescriptor::new(
            "haze inputs",
            &BindGroupLayoutEntries::with_indices(
                ShaderStages::FRAGMENT,
                (
                    (0, texture_2d(TextureSampleType::Float { filterable: true })),
                    (2, texture_2d(TextureSampleType::Float { filterable: true })),
                    (
                        1,
                        if multisampled {
                            texture_depth_2d_multisampled()
                        } else {
                            texture_depth_2d()
                        },
                    ),
                    (106, storage_buffer_read_only::<Vec<Vec4>>(false)),
                    (
                        107,
                        texture_2d(TextureSampleType::Float { filterable: true }),
                    ),
                    (108, sampler(SamplerBindingType::Filtering)),
                    (109, storage_buffer_read_only::<Vec<Vec4>>(false)),
                    (112, storage_buffer_read_only::<Vec<Vec4>>(false)),
                    (
                        110,
                        texture_cube(TextureSampleType::Float { filterable: true }),
                    ),
                ),
            ),
        );
        let make_atlas = || {
            device
                .create_texture(&TextureDescriptor {
                    label: Some("haze froxels"),
                    size: Extent3d {
                        width: 128,
                        height: 64 * 64,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format: TextureFormat::Rgba16Float,
                    usage: TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                })
                .create_view(&TextureViewDescriptor::default())
        };
        let atlas = make_atlas();
        let integrated = make_atlas();
        let bind = |input: &TextureView, prefix: &TextureView| {
            device.create_bind_group(
                "haze inputs",
                &cache.get_bind_group_layout(&layout),
                &BindGroupEntries::with_indices((
                    (0, input),
                    (2, prefix),
                    (1, depth.view()),
                    (106, weather.buffer.as_entire_binding()),
                    (107, &shadows.texture_view),
                    (108, &shadows.sampler),
                    (109, visibility.buffer.as_entire_binding()),
                    (112, irradiance.buffer.as_entire_binding()),
                    (110, &sky.texture_view),
                )),
            )
        };
        let scatter_bind = bind(&shadows.texture_view, &shadows.texture_view);
        let integrate_bind = bind(&atlas, &shadows.texture_view);
        let composite_bind = bind(&atlas, &integrated);
        let shader = assets.load("shaders/haze.wgsl");
        let mut defs = vec![ShaderDefVal::UInt("MATERIAL_BIND_GROUP".into(), 1)];
        if multisampled {
            defs.push("MULTISAMPLED".into());
        }
        let pipeline = |entry: &str, format, blend| {
            cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some(format!("haze {entry}").into()),
                layout: vec![layouts.get_view_layout(key).main_layout, layout.clone()],
                vertex: VertexState {
                    shader: shader.clone(),
                    shader_defs: defs.clone(),
                    entry_point: Some("vertex".into()),
                    ..default()
                },
                fragment: Some(FragmentState {
                    shader: shader.clone(),
                    shader_defs: defs.clone(),
                    entry_point: Some(entry.to_string().into()),
                    targets: vec![Some(ColorTargetState {
                        format,
                        blend,
                        write_mask: ColorWrites::ALL,
                    })],
                }),
                multisample: MultisampleState {
                    count: if entry == "composite" && multisampled {
                        4
                    } else {
                        1
                    },
                    ..default()
                },
                ..default()
            })
        };
        commands.entity(entity).insert(HazeView {
            viewport: view.viewport,
            visibility_id: visibility.buffer.id(),
            scatter: pipeline("scatter", TextureFormat::Rgba16Float, None),
            integrate: pipeline("integrate", TextureFormat::Rgba16Float, None),
            composite: pipeline(
                "composite",
                view.target_format,
                Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ),
            scatter_bind,
            composite_bind,
            integrate_bind,
            atlas,
            integrated,
        });
    }
}
fn render_haze(
    profile: Res<crate::gpu_profile::GpuProfile>,
    gpu: Res<WeatherGpu>,
    view: ViewQuery<(&ViewTarget, &MeshViewBindGroup, &HazeView)>,
    cache: Res<PipelineCache>,
    mut ctx: RenderContext,
) {
    let (target, bindings, haze) = view.into_inner();
    if profile.skip("haze") {
        gpu.haze_ready
            .store(true, std::sync::atomic::Ordering::Release);
        return;
    }
    let (Some(scatter), Some(integrate), Some(composite)) = (
        cache.get_render_pipeline(haze.scatter),
        cache.get_render_pipeline(haze.integrate),
        cache.get_render_pipeline(haze.composite),
    ) else {
        return;
    };
    gpu.haze_ready
        .store(true, std::sync::atomic::Ordering::Release);
    for (i, (pipeline, bind, attachment)) in [
        (
            scatter,
            &haze.scatter_bind,
            RenderPassColorAttachment {
                view: &haze.atlas,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(LinearRgba::BLACK.into()),
                    store: StoreOp::Store,
                },
            },
        ),
        (
            integrate,
            &haze.integrate_bind,
            RenderPassColorAttachment {
                view: &haze.integrated,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(default()),
                    store: StoreOp::Store,
                },
            },
        ),
        (
            composite,
            &haze.composite_bind,
            target.get_color_attachment(),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mut pass = ctx
            .command_encoder()
            .begin_render_pass(&RenderPassDescriptor {
                timestamp_writes: profile
                    .render(["haze_scatter", "haze_integrate", "haze_composite"][i]),
                label: Some("haze"),
                color_attachments: &[Some(attachment)],
                ..default()
            });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bindings.main, &bindings.main_offsets);
        pass.set_bind_group(1, bind, &[]);
        pass.draw(0..3, 0..1);
    }
}
