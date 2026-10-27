//! Coordinated, deterministic atmosphere and material state.
use crate::{
    camera::Explorer,
    wind::{WindClock, WindSettings},
};
use bevy::{
    light::{FogVolume, VolumetricFog, VolumetricLight},
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    Clear,
    Cloudy,
    Foggy,
    Rain,
    Thunderstorm,
}
impl Weather {
    pub const ALL: [Self; 5] = [
        Self::Clear,
        Self::Cloudy,
        Self::Foggy,
        Self::Rain,
        Self::Thunderstorm,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Clear => "clear",
            Self::Cloudy => "cloudy",
            Self::Foggy => "foggy",
            Self::Rain => "rain",
            Self::Thunderstorm => "thunderstorm",
        }
    }
    pub fn parse(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|w| w.name() == s)
            .unwrap_or_else(|| panic!("unknown weather: {s}"))
    }
    fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % 5]
    }
    pub fn frame(self) -> Frame {
        let (cover, density, sun, fog, rain, wind, storm) = match self {
            Self::Clear => (0.25, 0.55, 65000., 0.0011, 0., 5.5, 0.),
            Self::Cloudy => (0.64, 0.85, 42000., 0.0017, 0., 6.5, 0.),
            Self::Foggy => (0.76, 0.65, 16000., 0.006, 0., 2.5, 0.),
            Self::Rain => (0.90, 1.15, 28000., 0.0018, 0.55, 6., 0.),
            Self::Thunderstorm => (0.98, 1.7, 18000., 0.0025, 1., 8., 1.),
        };
        Frame {
            cover,
            density,
            sun,
            fog,
            rain,
            wind,
            storm,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub cover: f32,
    pub density: f32,
    pub sun: f32,
    pub fog: f32,
    pub rain: f32,
    pub wind: f32,
    pub storm: f32,
}
impl Frame {
    fn mix(self, b: Self, t: f32) -> Self {
        let l = |a: f32, b: f32| a + (b - a) * t;
        Self {
            cover: l(self.cover, b.cover),
            density: l(self.density, b.density),
            sun: l(self.sun, b.sun),
            fog: l(self.fog, b.fog),
            rain: l(self.rain, b.rain),
            wind: l(self.wind, b.wind),
            storm: l(self.storm, b.storm),
        }
    }
}
#[derive(Resource)]
pub struct WeatherState {
    pub target: Weather,
    pub frame: Frame,
    from: Frame,
    pub blend: f32,
    pub automatic: bool,
    hold: f32,
    pub seconds: f32,
    pub wetness: f32,
    pub flash: f32,
    pub wind_locked: bool,
    manual_wind: bool,
    pub quarter: bool,
    scheduled_target: Option<Weather>,
    scheduled_started: bool,
    scheduled_delay: f32,
}
impl WeatherState {
    pub fn parse(args: &[String]) -> Self {
        let value = |key: &str| {
            args.iter()
                .position(|a| a == key)
                .map(|i| args.get(i + 1).unwrap_or_else(|| panic!("missing {key}")))
        };
        let initial = value("--weather").map_or(Weather::Clear, |s| Weather::parse(s));
        let capture = args.iter().any(|a| a == "--visual-test");
        let mut state = Self::new(initial);
        state.automatic = (!capture || args.iter().any(|a| a == "--weather-cycle"))
            && !args.iter().any(|a| a == "--weather-hold");
        state.wind_locked = value("--wind-preset").is_some();
        state.quarter = match value("--cloud-quality")
            .map(String::as_str)
            .unwrap_or("half")
        {
            "half" => false,
            "quarter" => true,
            _ => panic!("cloud quality must be half or quarter"),
        };
        state.scheduled_target = value("--weather-transition-to").map(|s| Weather::parse(s));
        state.scheduled_delay = if args.iter().any(|a| a == "--benchmark") {
            5.
        } else {
            2.
        };
        if state.scheduled_target.is_some() {
            state.automatic = false;
        }
        state
    }
    pub fn new(initial: Weather) -> Self {
        Self {
            target: initial,
            frame: initial.frame(),
            from: initial.frame(),
            blend: 5.,
            automatic: true,
            hold: 0.,
            seconds: 0.,
            wetness: if initial.frame().rain > 0. { 1. } else { 0. },
            flash: 0.,
            wind_locked: false,
            manual_wind: false,
            quarter: false,
            scheduled_target: None,
            scheduled_started: false,
            scheduled_delay: 2.,
        }
    }
    pub fn select(&mut self, target: Weather) {
        self.from = self.frame;
        self.target = target;
        self.blend = 0.;
        self.hold = 0.;
        self.manual_wind = false;
    }
    pub fn benchmark_phase(&self) -> usize {
        if self.blend < 5. {
            1
        } else if self.scheduled_started {
            2
        } else {
            0
        }
    }
    pub fn tick(&mut self, dt: f32) {
        if dt <= 0. {
            return;
        }
        self.seconds += dt;
        if !self.scheduled_started
            && self.seconds >= self.scheduled_delay
            && let Some(target) = self.scheduled_target
        {
            self.select(target);
            self.scheduled_started = true;
        }
        if self.blend < 5. {
            self.blend = (self.blend + dt).min(5.);
            let t = self.blend / 5.;
            self.frame = self.from.mix(self.target.frame(), t * t * (3. - 2. * t));
        } else if self.automatic {
            self.hold += dt;
            if self.hold >= 120. {
                self.select(self.target.next());
            }
        }
        let wet = if self.frame.rain > 0.01 { 1. } else { 0. };
        let step = dt / if wet > self.wetness { 5. } else { 30. };
        self.wetness += (wet - self.wetness).clamp(-step, step);
        // Repeatable irregular intervals, independent of frame rate and readback delays.
        let cycle = (self.seconds / 19.).floor() as u32;
        let delay = 4. + crate::terrain::random(591, cycle) * 8.;
        let phase = self.seconds % 19. - delay;
        self.flash = if (0.0..0.36).contains(&phase) {
            (1. - phase / 0.36) * ((phase * 72.).sin().abs() * 0.65 + 0.35) * self.frame.storm
        } else {
            0.
        };
    }
}
pub struct WeatherPlugin;
impl Plugin for WeatherPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(crate::weather_render::WeatherRenderPlugin);
    }
}
#[derive(Component)]
pub struct WeatherSun;
#[derive(Component)]
pub struct WeatherMist;
pub fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    camera: Single<Entity, With<Explorer>>,
    sun: Single<Entity, With<DirectionalLight>>,
) {
    use bevy::{
        asset::RenderAssetUsages,
        render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    };
    let size = 32u32;
    let mut data = Vec::new();
    for z in 0..size {
        for y in 0..size {
            for x in 0..size {
                let height = y as f32 / (size - 1) as f32;
                let n = crate::wind::noise(Vec2::new(x as f32, z as f32) * 0.18) * 0.5 + 0.5;
                let edge = (height * 8.).min(1.) * ((1. - height) * 4.).min(1.);
                data.push((255. * edge * (1. - height).powi(2) * (0.35 + 0.65 * n)) as u8);
            }
        }
    }
    let mut density_image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: size,
        },
        TextureDimension::D3,
        data,
        TextureFormat::R8Unorm,
        RenderAssetUsages::default(),
    );
    density_image.sampler =
        bevy::image::ImageSampler::Descriptor(bevy::image::ImageSamplerDescriptor {
            address_mode_u: bevy::image::ImageAddressMode::Repeat,
            address_mode_w: bevy::image::ImageAddressMode::Repeat,
            mag_filter: bevy::image::ImageFilterMode::Linear,
            min_filter: bevy::image::ImageFilterMode::Linear,
            ..default()
        });
    let texture = images.add(density_image);
    commands.entity(*camera).insert(VolumetricFog {
        step_count: 24,
        jitter: 0.,
        ambient_intensity: 0.3,
        ..default()
    });
    commands.entity(*sun).insert((WeatherSun, VolumetricLight));
    commands.spawn((
        WeatherMist,
        FogVolume {
            density_texture: Some(texture),
            density_factor: 0.,
            ..default()
        },
        Transform::from_xyz(0., 25., 0.).with_scale(Vec3::new(2300., 110., 2300.)),
    ));
}
pub fn update(
    time: Res<Time>,
    visual: Option<Res<crate::capture::VisualTest>>,
    clock: Res<WindClock>,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<WeatherState>,
    mut wind: ResMut<WindSettings>,
    mut sun: Query<&mut DirectionalLight, With<WeatherSun>>,
    mut cameras: Query<(&mut DistanceFog, &mut VolumetricFog), With<Explorer>>,
    mut mist: Query<&mut FogVolume, With<WeatherMist>>,
    mut ambient: ResMut<GlobalAmbientLight>,
) {
    if visual.is_none() {
        if keys.just_pressed(KeyCode::KeyN) {
            let next = state.target.next();
            state.select(next);
        }
        if keys.just_pressed(KeyCode::KeyP) {
            state.automatic = !state.automatic;
        }
        if [
            KeyCode::ArrowUp,
            KeyCode::ArrowDown,
            KeyCode::ArrowLeft,
            KeyCode::ArrowRight,
            KeyCode::KeyG,
            KeyCode::KeyL,
        ]
        .into_iter()
        .any(|k| keys.pressed(k))
        {
            state.manual_wind = true;
        }
    }
    let dt = visual.as_ref().map_or_else(
        || {
            if clock.paused {
                0.
            } else {
                time.delta_secs().min(0.1)
            }
        },
        |v| v.dt,
    );
    state.tick(dt);
    let f = state.frame;
    if !state.wind_locked && !state.manual_wind {
        wind.speed = f.wind;
        wind.gust = 1.1 + f.storm * 0.2;
        wind.turbulence = 0.35 + f.storm * 0.1;
        wind.leaf_rate = 1.8 + f.storm * 0.7;
    }
    let cool = (f.cover - 0.25).max(0.) / 0.75;
    let sun_color = LinearRgba::from(Color::srgb(1., 0.85, 0.66))
        .to_vec4()
        .lerp(
            LinearRgba::from(Color::srgb(0.78, 0.85, 1.)).to_vec4(),
            cool,
        );
    for mut light in &mut sun {
        light.illuminance = f.sun + state.flash * 100000.;
        light.color = Color::linear_rgba(sun_color.x, sun_color.y, sun_color.z, 1.);
    }
    let fog = Color::linear_rgb(0.38 - cool * 0.18, 0.46 - cool * 0.20, 0.52 - cool * 0.20);
    for (mut distance, mut volume) in &mut cameras {
        distance.color = fog;
        distance.falloff = FogFalloff::Exponential { density: f.fog };
        volume.ambient_color = fog;
        volume.ambient_intensity = 0.3 + state.flash * 2.;
    }
    for mut volume in &mut mist {
        volume.density_factor = (f.fog - 0.0011) * 0.4;
        volume.density_texture_offset = Vec3::new(
            clock.displacement.x / 2300.,
            0.,
            clock.displacement.y / 2300.,
        );
        volume.light_intensity = 0.6;
        volume.fog_color = fog;
    }
    ambient.brightness = 25. + state.flash * 150.;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blend_endpoints_and_interrupt() {
        let mut s = WeatherState::new(Weather::Clear);
        s.select(Weather::Rain);
        s.tick(2.5);
        assert!((s.frame.rain - 0.275).abs() < 1e-5);
        let before = s.frame.rain;
        s.select(Weather::Thunderstorm);
        assert_eq!(s.frame.rain, before);
        s.tick(5.);
        assert_eq!(s.frame.rain, 1.);
        assert_eq!(s.blend, 5.);
    }
    #[test]
    fn hold_wrap_pause_and_dry() {
        let mut s = WeatherState::new(Weather::Thunderstorm);
        s.tick(120.);
        assert_eq!(s.target, Weather::Clear);
        s.tick(5.);
        s.automatic = false;
        s.tick(30.);
        assert_eq!(s.wetness, 0.);
        let t = s.seconds;
        s.tick(0.);
        assert_eq!(s.seconds, t);
        s.tick(200.);
        assert_eq!(s.target, Weather::Clear);
    }
    #[test]
    fn deterministic() {
        let mut a = WeatherState::new(Weather::Rain);
        let mut b = WeatherState::new(Weather::Rain);
        a.select(Weather::Thunderstorm);
        b.select(Weather::Thunderstorm);
        for _ in 0..1200 {
            a.tick(1. / 60.);
            b.tick(0.);
            b.tick(1. / 60.);
        }
        assert_eq!(a.flash, b.flash);
        assert_eq!(a.frame.cover, b.frame.cover);
        assert_eq!(a.wetness, b.wetness);
    }
}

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
}
impl MaterialExtension for Surface {
    fn fragment_shader() -> ShaderRef {
        "shaders/weather_surface.wgsl".into()
    }
}
