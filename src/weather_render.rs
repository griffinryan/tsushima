//! GPU cloud field, environment maps and cloud-shadow transmittance.
use crate::{camera::Explorer, weather::WeatherState};
use bevy::{
    asset::RenderAssetUsages,
    core_pipeline::schedule::camera_driver,
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_asset::RenderAssets,
        render_resource::{binding_types::*, *},
        renderer::{RenderContext, RenderDevice, RenderGraph},
        storage::{GpuShaderBuffer, ShaderBuffer},
        texture::GpuImage,
    },
};
#[derive(Resource, Clone, ExtractResource)]
pub struct WeatherGpu {
    pub noise: Handle<Image>,
    pub buffer: Handle<ShaderBuffer>,
    pub clouds: Handle<Image>,
    pub shadows: Handle<Image>,
    pub specular: Handle<Image>,
    pub diffuse: Handle<Image>,
    pub _shaders: Vec<Handle<Shader>>,
}
pub struct WeatherRenderPlugin;
impl Plugin for WeatherRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            ExtractResourcePlugin::<WeatherGpu>::default(),
            MaterialPlugin::<CloudMaterial>::default(),
        ));
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            .add_systems(RenderStartup, init)
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(RenderGraph, compute.before(camera_driver));
    }
}
fn texture(images: &mut Assets<Image>, w: u32, h: u32, layers: u32, mips: u32) -> Handle<Image> {
    let mut image = Image::new_uninit(
        Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: layers,
        },
        TextureDimension::D2,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING | TextureUsages::COPY_DST;
    image.texture_descriptor.mip_level_count = mips;
    if layers == 6 {
        image.texture_view_descriptor = Some(TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            ..default()
        });
    }
    images.add(image)
}
pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    assets: Res<AssetServer>,
    camera: Single<Entity, With<Explorer>>,
    state: Res<WeatherState>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CloudMaterial>>,
) {
    let divisor = if state.quarter { 4 } else { 2 };
    let bytes: Vec<u8> = (0..64u32.pow(3))
        .map(|i| (crate::terrain::hash(i) >> 24) as u8)
        .collect();
    let mut noise = Image::new(
        Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 64,
        },
        TextureDimension::D3,
        bytes,
        TextureFormat::R8Unorm,
        RenderAssetUsages::default(),
    );
    noise.sampler = bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
        address_mode_u: bevy::image::ImageAddressMode::Repeat,
        address_mode_v: bevy::image::ImageAddressMode::Repeat,
        address_mode_w: bevy::image::ImageAddressMode::Repeat,
        mag_filter: bevy::image::ImageFilterMode::Linear,
        min_filter: bevy::image::ImageFilterMode::Linear,
        ..default()
    });
    let gpu = WeatherGpu {
        noise: images.add(noise),
        buffer: buffers.add(ShaderBuffer::from(vec![Vec4::ZERO; 9])),
        clouds: texture(&mut images, 1920 / divisor, 1080 / divisor, 1, 1),
        shadows: texture(&mut images, 128, 128, 1, 1),
        specular: texture(&mut images, 32, 32, 6, 6),
        diffuse: texture(&mut images, 8, 8, 6, 1),
        _shaders: vec![
            assets.load("shaders/weather_material.wgsl"),
            assets.load("shaders/weather_common.wgsl"),
            assets.load("shaders/weather_lighting.wgsl"),
        ],
    };
    commands
        .entity(*camera)
        .remove::<bevy::light::AtmosphereEnvironmentMapLight>()
        .insert(EnvironmentMapLight {
            diffuse_map: gpu.diffuse.clone(),
            specular_map: gpu.specular.clone(),
            intensity: 1.,
            ..default()
        });
    commands.spawn((
        Name::new("Volumetric cloud composite"),
        Mesh3d(meshes.add(Rectangle::new(2., 2.))),
        MeshMaterial3d(materials.add(CloudMaterial {
            clouds: gpu.clouds.clone(),
        })),
        bevy::camera::visibility::NoFrustumCulling,
        bevy::light::NotShadowCaster,
    ));
    commands.insert_resource(gpu);
}
pub fn update(
    state: Res<WeatherState>,
    wind: Res<crate::wind::WindSettings>,
    clock: Res<crate::wind::WindClock>,
    gpu: Res<WeatherGpu>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<(&Transform, &Projection, &Camera), With<Explorer>>,
) {
    let (transform, projection, camera) = *camera;
    let size = camera
        .physical_viewport_size()
        .unwrap_or(UVec2::new(1920, 1080));
    let div = if state.quarter { 4 } else { 2 };
    let extent = Extent3d {
        width: (size.x / div).max(1),
        height: (size.y / div).max(1),
        depth_or_array_layers: 1,
    };
    if let Some(mut image) = images.get_mut(&gpu.clouds)
        && image.texture_descriptor.size != extent
    {
        image.resize(extent);
    }
    let fov = match projection {
        Projection::Perspective(p) => p.fov,
        _ => 1.,
    };
    let tangent = (fov * 0.5).tan();
    let right = transform.right().as_vec3() * tangent * size.x as f32 / size.y.max(1) as f32;
    let up = transform.up().as_vec3() * tangent;
    let f = state.frame;
    if let Some(mut buffer) = buffers.get_mut(&gpu.buffer) {
        buffer.set_data(vec![
            transform.translation.extend(state.seconds),
            right.extend(0.),
            up.extend(0.),
            transform.forward().as_vec3().extend(0.),
            Vec4::new(f.cover, f.density, state.wetness, state.flash),
            Vec4::new(f.sun, f.rain, f.storm, 1. / (1.2 * 2f32.powf(12.5))),
            Vec4::new(
                clock.displacement.x,
                clock.displacement.y,
                wind.angle.cos() * wind.speed,
                wind.angle.sin() * wind.speed,
            ),
            Vec4::new(size.x as f32, size.y as f32, 0., 0.),
            Vec4::ZERO,
        ]);
    }
}
#[derive(Resource)]
struct Pipelines {
    layout: BindGroupLayoutDescriptor,
    clouds: CachedComputePipelineId,
    shadows: CachedComputePipelineId,
    specular: CachedComputePipelineId,
    diffuse: CachedComputePipelineId,
}
#[derive(Resource)]
struct Bindings {
    clouds: BindGroup,
    shadows: BindGroup,
    specular: Vec<BindGroup>,
    diffuse: BindGroup,
    size: UVec2,
}
fn init(mut commands: Commands, assets: Res<AssetServer>, cache: Res<PipelineCache>) {
    let layout = BindGroupLayoutDescriptor::new(
        "weather compute",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                storage_buffer_read_only::<Vec<Vec4>>(false),
                texture_storage_2d_array(
                    TextureFormat::Rgba16Float,
                    StorageTextureAccess::WriteOnly,
                ),
                texture_3d(TextureSampleType::Float { filterable: true }),
                sampler(SamplerBindingType::Filtering),
            ),
        ),
    );
    let shader = assets.load("shaders/weather_compute.wgsl");
    let pipeline = |entry: &'static str| {
        cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(entry.into()),
            layout: vec![layout.clone()],
            shader: shader.clone(),
            entry_point: Some(entry.into()),
            ..default()
        })
    };
    commands.insert_resource(Pipelines {
        clouds: pipeline("clouds"),
        shadows: pipeline("shadows"),
        specular: pipeline("specular"),
        diffuse: pipeline("diffuse"),
        layout,
    });
}
fn prepare(
    mut commands: Commands,
    pipelines: Res<Pipelines>,
    gpu: Option<Res<WeatherGpu>>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    images: Res<RenderAssets<GpuImage>>,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
) {
    let Some(gpu) = gpu else {
        return;
    };
    let (Some(buffer), Some(clouds), Some(shadows), Some(specular), Some(diffuse), Some(noise)) = (
        buffers.get(&gpu.buffer),
        images.get(&gpu.clouds),
        images.get(&gpu.shadows),
        images.get(&gpu.specular),
        images.get(&gpu.diffuse),
        images.get(&gpu.noise),
    ) else {
        return;
    };
    let binding = |image: &GpuImage, mip| {
        let view = image.texture.create_view(&TextureViewDescriptor {
            dimension: Some(TextureViewDimension::D2Array),
            base_mip_level: mip,
            mip_level_count: Some(1),
            ..default()
        });
        device.create_bind_group(
            "weather compute",
            &cache.get_bind_group_layout(&pipelines.layout),
            &BindGroupEntries::sequential((
                buffer.buffer.as_entire_binding(),
                &view,
                &noise.texture_view,
                &noise.sampler,
            )),
        )
    };
    commands.insert_resource(Bindings {
        clouds: binding(clouds, 0),
        shadows: binding(shadows, 0),
        specular: (0..6).map(|m| binding(specular, m)).collect(),
        diffuse: binding(diffuse, 0),
        size: UVec2::new(
            clouds.texture_descriptor.size.width,
            clouds.texture_descriptor.size.height,
        ),
    });
}
fn compute(
    mut ctx: RenderContext,
    pipelines: Res<Pipelines>,
    bindings: Option<Res<Bindings>>,
    cache: Res<PipelineCache>,
) {
    let Some(b) = bindings else {
        return;
    };
    let (Some(clouds), Some(shadows), Some(specular), Some(diffuse)) = (
        cache.get_compute_pipeline(pipelines.clouds),
        cache.get_compute_pipeline(pipelines.shadows),
        cache.get_compute_pipeline(pipelines.specular),
        cache.get_compute_pipeline(pipelines.diffuse),
    ) else {
        return;
    };
    let mut pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor::default());
    pass.set_pipeline(clouds);
    pass.set_bind_group(0, &b.clouds, &[]);
    pass.dispatch_workgroups(b.size.x.div_ceil(8), b.size.y.div_ceil(8), 1);
    pass.set_pipeline(shadows);
    pass.set_bind_group(0, &b.shadows, &[]);
    pass.dispatch_workgroups(16, 16, 1);
    pass.set_pipeline(specular);
    for (i, bind) in b.specular.iter().enumerate() {
        pass.set_bind_group(0, bind, &[]);
        let n = (32u32 >> i).div_ceil(8);
        pass.dispatch_workgroups(n, n, 6);
    }
    pass.set_pipeline(diffuse);
    pass.set_bind_group(0, &b.diffuse, &[]);
    pass.dispatch_workgroups(1, 1, 6);
}
/// Composite clouds at reverse-Z far depth in the transparent phase. This runs
/// after Bevy's atmosphere and before rain, with per-sample depth tests at foliage edges.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct CloudMaterial {
    #[texture(0)]
    #[sampler(1)]
    pub clouds: Handle<Image>,
}
impl Material for CloudMaterial {
    fn vertex_shader() -> bevy::shader::ShaderRef {
        "shaders/weather_composite.wgsl".into()
    }
    fn fragment_shader() -> bevy::shader::ShaderRef {
        "shaders/weather_composite.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn depth_bias(&self) -> f32 {
        100000.
    }
}
