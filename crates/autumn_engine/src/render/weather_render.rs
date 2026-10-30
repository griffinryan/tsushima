//! GPU cloud field, environment maps and cloud-shadow transmittance.
use crate::{runtime::PrimaryView, weather::WeatherState};
use bevy::{
    asset::RenderAssetUsages,
    core_pipeline::schedule::camera_driver,
    prelude::*,
    render::{
        Render, RenderApp, RenderStartup, RenderSystems,
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        gpu_readback::{Readback, ReadbackComplete},
        render_asset::RenderAssets,
        render_resource::{binding_types::*, *},
        renderer::{RenderContext, RenderDevice, RenderGraph},
        storage::{GpuShaderBuffer, ShaderBuffer},
        texture::GpuImage,
    },
};
#[derive(Resource, Clone, ExtractResource)]
pub struct WeatherGpu {
    pub streamed: bool,
    pub pipelines_ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub uploads: std::sync::Arc<crate::probe_upload::ProbeUploads>,
    pub generation: u32,
    pub probes_ready: std::sync::Arc<std::sync::atomic::AtomicU32>,
    pub look_ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub haze_ready: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub visibility: Handle<ShaderBuffer>,
    pub irradiance: Handle<ShaderBuffer>,
    pub noise: Handle<Image>,
    pub checks: Handle<ShaderBuffer>,
    pub buffer: Handle<ShaderBuffer>,
    pub clouds: Handle<Image>,
    pub shadows: Handle<Image>,
    pub specular: Handle<Image>,
    pub diffuse: Handle<Image>,
    pub environment: Handle<Image>,
    pub _shaders: Vec<Handle<Shader>>,
}
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WeatherCompute;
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
            .add_systems(
                Render,
                crate::probe_upload::upload
                    .in_set(RenderSystems::PrepareBindGroups)
                    .before(prepare),
            )
            .add_systems(Render, pipeline_readiness.in_set(RenderSystems::Cleanup))
            .add_systems(Render, prepare.in_set(RenderSystems::PrepareBindGroups))
            .add_systems(
                RenderGraph,
                compute.in_set(WeatherCompute).before(camera_driver),
            );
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
    camera: Single<Entity, With<PrimaryView>>,
    state: Res<WeatherState>,
    look: Res<crate::look::LookSettings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<CloudMaterial>>,
) {
    let divisor = if state.quarter { 4 } else { 2 };
    let noise = crate::cloud_noise::image();
    let checks = buffers.add(ShaderBuffer::from(vec![Vec4::ZERO; 40]));
    commands.spawn(Readback::buffer(checks.clone())).observe(
        |event: On<ReadbackComplete>,
         mut commands: Commands,
         mut options: ResMut<crate::diagnostics::ParityStatus>| {
            if options.cloud_verified {
                return;
            }
            let data: Vec<Vec4> = event.to_shader_type();
            if data.len() != 40 || data.iter().any(|v| v.w != 1.) {
                return;
            }
            let expected = [
                Vec2::new(420., 1070.),
                Vec2::new(0., 370.),
                Vec2::new(130., 780.),
                Vec2::new(0., -130.),
                Vec2::ZERO,
                Vec2::new(0., 18000.),
                Vec2::new(0., 280.),
                Vec2::ZERO,
            ];
            for (actual, expected) in data.iter().zip(expected) {
                assert!(
                    actual.truncate().truncate().distance(expected) < 0.01,
                    "cloud slab interval mismatch: {actual:?}"
                );
            }
            for (i, value) in data.iter().enumerate().skip(8) {
                assert!(value.is_finite(), "non-finite cloud GPU result at {i}");
                assert!(
                    (0. ..=0.022).contains(&value.x),
                    "cloud density out of bounds"
                );
                assert!(
                    (0. ..=1.).contains(&value.y),
                    "cloud transmittance out of bounds"
                );
                assert!(value.z > 0. && value.z < 7., "cloud phase out of bounds");
            }
            options.cloud_verified = true;
            info!("GPU cloud density, transmittance, phase and slab checks verified (40 cases)");
            commands.entity(event.entity).despawn();
        },
    );
    let gpu = WeatherGpu {
        streamed: look.ethereal,
        pipelines_ready: Default::default(),
        uploads: Default::default(),
        generation: 0,
        haze_ready: Default::default(),
        look_ready: Default::default(),
        probes_ready: Default::default(),
        irradiance: buffers.add(ShaderBuffer::from(vec![
            Vec4::ZERO;
            if look.ethereal {
                crate::sky_visibility::SLOTS * crate::sky_visibility::PROBES * 9
            } else {
                31 * 31 * 3 * 9
            }
        ])),
        visibility: buffers.add(ShaderBuffer::from(if look.ethereal {
            crate::sky_visibility::empty_tiles()
        } else {
            crate::sky_visibility::bake()
        })),
        checks,
        noise: images.add(noise),
        buffer: buffers.add(ShaderBuffer::from(vec![Vec4::ZERO; 29])),
        clouds: texture(&mut images, 1920 / divisor, 1080 / divisor, 1, 1),
        shadows: texture(&mut images, 128, 128, 1, 1),
        specular: texture(&mut images, 32, 32, 6, 6),
        diffuse: texture(&mut images, 8, 8, 6, 1),
        environment: texture(&mut images, 32, 32, 6, 1),
        _shaders: vec![
            assets.load("shaders/weather_material.wgsl"),
            assets.load("shaders/sky_visibility.wgsl"),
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
    commands.insert_resource(crate::diagnostics::RenderStatus::from_gpu(&gpu));
    commands.insert_resource(gpu);
}
pub fn update(
    options: Res<crate::runtime::RuntimeSettings>,
    lighting: Res<crate::lighting::Lighting>,
    look: Res<crate::look::LookSettings>,
    streaming: Res<crate::world::streaming::Streaming>,
    state: Res<WeatherState>,
    wind: Res<crate::wind::WindSettings>,
    clock: Res<crate::wind::WindClock>,
    mut gpu: ResMut<WeatherGpu>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<(&Transform, &Projection, &Camera), With<PrimaryView>>,
) {
    gpu.generation = streaming.probe_generation;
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
            Vec4::new(f.cover, f.density, state.wetness, 0.),
            Vec4::new(lighting.illuminance, f.rain, 0., lighting.exposure()),
            Vec4::new(
                clock.displacement.x,
                clock.displacement.y,
                wind.angle.cos() * wind.speed,
                wind.angle.sin() * wind.speed,
            ),
            Vec4::new(size.x as f32, size.y as f32, 0., 0.),
            Vec4::new(f.fog, lighting.debug as f32, 0., 0.),
            lighting.direction.extend(lighting.sky_scale),
            lighting.color.extend(lighting.ev100),
            Vec4::new(
                if look.ethereal { 1. } else { 0. },
                look.contrast,
                look.detail,
                look.night,
            ),
            Vec4::new(look.haze_height, look.haze_g, look.haze_scale, look.bounce),
            look.white_matrix().x_axis.extend(0.),
            look.white_matrix().y_axis.extend(0.),
            look.white_matrix().z_axis.extend(0.),
            Vec4::new(
                streaming.probe_clock,
                streaming.probe_generation as f32,
                if options.skip.contains("probes") {
                    1.
                } else {
                    0.
                },
                0.,
            ),
            crate::look::LookSettings::working_matrix()
                .x_axis
                .extend(0.),
            crate::look::LookSettings::working_matrix()
                .y_axis
                .extend(0.),
            crate::look::LookSettings::working_matrix()
                .z_axis
                .extend(0.),
            crate::look::LookSettings::working_matrix()
                .inverse()
                .x_axis
                .extend(0.),
            crate::look::LookSettings::working_matrix()
                .inverse()
                .y_axis
                .extend(0.),
            crate::look::LookSettings::working_matrix()
                .inverse()
                .z_axis
                .extend(0.),
            crate::look::LookSettings::cone_matrix().x_axis.extend(0.),
            crate::look::LookSettings::cone_matrix().y_axis.extend(0.),
            crate::look::LookSettings::cone_matrix().z_axis.extend(0.),
            crate::look::LookSettings::rod_opponent_matrix()
                .x_axis
                .extend(0.),
            crate::look::LookSettings::rod_opponent_matrix()
                .y_axis
                .extend(0.),
            crate::look::LookSettings::rod_opponent_matrix()
                .z_axis
                .extend(0.),
        ]);
    }
}
#[derive(Resource)]
struct Pipelines {
    layout: BindGroupLayoutDescriptor,
    clouds: CachedComputePipelineId,
    validate: CachedComputePipelineId,
    shadows: CachedComputePipelineId,
    specular: CachedComputePipelineId,
    diffuse: CachedComputePipelineId,
    environment: CachedComputePipelineId,
}
#[derive(Resource)]
struct Bindings {
    resources: (BufferId, BufferId, [TextureId; 7], TextureViewId),
    clouds: BindGroup,
    shadows: BindGroup,
    specular: Vec<BindGroup>,
    diffuse: BindGroup,
    environment: BindGroup,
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
                storage_buffer::<Vec<Vec4>>(false),
                texture_2d(TextureSampleType::Float { filterable: true }),
                texture_cube(TextureSampleType::Float { filterable: true }),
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
        validate: pipeline("validate_clouds"),
        shadows: pipeline("shadows"),
        specular: pipeline("specular"),
        diffuse: pipeline("diffuse"),
        environment: pipeline("environment"),
        layout,
    });
}
fn prepare(
    mut commands: Commands,
    pipelines: Res<Pipelines>,
    skies: Query<&bevy::pbr::resources::AtmosphereTextures>,
    old: Option<Res<Bindings>>,
    gpu: Option<Res<WeatherGpu>>,
    buffers: Res<RenderAssets<GpuShaderBuffer>>,
    images: Res<RenderAssets<GpuImage>>,
    device: Res<RenderDevice>,
    cache: Res<PipelineCache>,
) {
    let Some(sky) = skies.iter().next() else {
        return;
    };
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
    let Some(environment) = images.get(&gpu.environment) else {
        return;
    };
    let Some(checks) = buffers.get(&gpu.checks) else {
        return;
    };
    let resources = (
        buffer.buffer.id(),
        checks.buffer.id(),
        [
            clouds.texture.id(),
            shadows.texture.id(),
            specular.texture.id(),
            diffuse.texture.id(),
            noise.texture.id(),
            environment.texture.id(),
            sky.sky_view_lut.texture.id(),
        ],
        sky.sky_view_lut.default_view.id(),
    );
    if old.is_some_and(|b| b.resources == resources) {
        return;
    }
    let binding = |image: &GpuImage, mip, input: &GpuImage| {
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
                checks.buffer.as_entire_binding(),
                &sky.sky_view_lut.default_view,
                &input.texture_view,
            )),
        )
    };
    commands.insert_resource(Bindings {
        resources,
        clouds: binding(clouds, 0, environment),
        shadows: binding(shadows, 0, environment),
        specular: (0..6).map(|m| binding(specular, m, environment)).collect(),
        diffuse: binding(diffuse, 0, environment),
        environment: binding(environment, 0, specular),
        size: UVec2::new(
            clouds.texture_descriptor.size.width,
            clouds.texture_descriptor.size.height,
        ),
    });
}
fn compute(
    profile: Res<crate::gpu_profile::GpuProfile>,
    mut ctx: RenderContext,
    pipelines: Res<Pipelines>,
    bindings: Option<Res<Bindings>>,
    cache: Res<PipelineCache>,
    mut validated: Local<bool>,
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
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("clouds"),
            timestamp_writes: profile.compute("clouds"),
        });
    if !*validated && let Some(validate) = cache.get_compute_pipeline(pipelines.validate) {
        pass.set_pipeline(validate);
        pass.set_bind_group(0, &b.clouds, &[]);
        pass.dispatch_workgroups(5, 1, 1);
        *validated = true;
    }
    pass.set_pipeline(clouds);
    pass.set_bind_group(0, &b.clouds, &[]);
    if !profile.skip("clouds") {
        pass.dispatch_workgroups(b.size.x.div_ceil(8), b.size.y.div_ceil(8), 1);
    }
    drop(pass);
    let mut pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("weather_shadows"),
            timestamp_writes: profile.compute("weather_shadows"),
        });
    pass.set_pipeline(shadows);
    pass.set_bind_group(0, &b.shadows, &[]);
    pass.dispatch_workgroups(16, 16, 1);
    drop(pass);
    let Some(environment) = cache.get_compute_pipeline(pipelines.environment) else {
        return;
    };
    let mut pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("environment radiance"),
            timestamp_writes: profile.compute("environment_radiance"),
        });
    if !profile.skip("environment") {
        pass.set_pipeline(environment);
        pass.set_bind_group(0, &b.environment, &[]);
        pass.dispatch_workgroups(4, 4, 6);
    }
    drop(pass);
    let mut pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("weather_specular"),
            timestamp_writes: profile.compute("weather_specular"),
        });
    pass.set_pipeline(specular);
    for (i, bind) in b.specular.iter().enumerate() {
        pass.set_bind_group(0, bind, &[]);
        let n = (32u32 >> i).div_ceil(8);
        if !profile.skip("environment") {
            pass.dispatch_workgroups(n, n, 6);
        }
    }
    drop(pass);
    let mut pass = ctx
        .command_encoder()
        .begin_compute_pass(&ComputePassDescriptor {
            label: Some("weather_diffuse"),
            timestamp_writes: profile.compute("weather_diffuse"),
        });
    pass.set_pipeline(diffuse);
    pass.set_bind_group(0, &b.diffuse, &[]);
    if !profile.skip("environment") {
        pass.dispatch_workgroups(1, 1, 6);
    }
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

fn pipeline_readiness(gpu: Option<Res<WeatherGpu>>, cache: Res<PipelineCache>) {
    if let Some(gpu) = gpu {
        gpu.pipelines_ready.store(
            cache.waiting_pipelines().next().is_none(),
            std::sync::atomic::Ordering::Release,
        );
    }
}
