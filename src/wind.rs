use crate::camera::Explorer;
use bevy::{prelude::*, render::storage::ShaderBuffer};

#[derive(Resource, Clone)]
pub struct WindSettings {
    pub phase_correction: Vec2,
    pub angle: f32,
    pub speed: f32,
    pub gust: f32,
    pub turbulence: f32,
    pub leaf_rate: f32,
    /// x grass bend, y blade sway, z trunk sway, w branch sway.
    pub response: Vec4,
    pub flutter: f32,
}
impl Default for WindSettings {
    fn default() -> Self {
        Self {
            angle: 0.65,
            phase_correction: Vec2::ZERO,
            speed: 5.5,
            gust: 1.1,
            turbulence: 0.35,
            leaf_rate: 1.8,
            response: Vec4::new(1.0, 1.0, 1.0, 1.0),
            flutter: 1.0,
        }
    }
}
#[derive(Resource, Default)]
pub struct WindClock {
    pub seconds: f32,
    pub paused: bool,
    pub displacement: Vec2,
}
#[derive(Resource)]
pub struct WindBuffer(pub Handle<ShaderBuffer>);
#[derive(Resource)]
pub struct SharedShader {
    pub _handle: Handle<Shader>,
}

impl WindSettings {
    pub fn preset(name: &str) -> Self {
        match name {
            "cinematic" => Self::default(),
            "calm" => Self {
                speed: 0.0,
                ..Self::default()
            },
            "strong" => Self {
                speed: 8.0,
                gust: 1.3,
                turbulence: 0.45,
                response: Vec4::new(1.15, 1.2, 1.15, 1.2),
                flutter: 1.25,
                ..Self::default()
            },
            _ => panic!("unknown wind preset: {name}"),
        }
    }
}
// Integer hashed gradients avoid platform-dependent sin-based noise hashes.
fn gradient(x: i32, y: i32) -> Vec2 {
    let h =
        crate::terrain::hash((x as u32).wrapping_mul(73856093) ^ (y as u32).wrapping_mul(19349663));
    match h & 3 {
        0 => Vec2::new(1.0, 1.0),
        1 => Vec2::new(-1.0, 1.0),
        2 => Vec2::new(1.0, -1.0),
        _ => Vec2::new(-1.0, -1.0),
    }
}
pub fn noise(p: Vec2) -> f32 {
    let cell = p.floor().as_ivec2();
    let f = p - p.floor();
    let u = f * f * f * (f * (f * 6.0 - Vec2::splat(15.0)) + Vec2::splat(10.0));
    let a = gradient(cell.x, cell.y).dot(f);
    let b = gradient(cell.x + 1, cell.y).dot(f - Vec2::X);
    let c = gradient(cell.x, cell.y + 1).dot(f - Vec2::Y);
    let d = gradient(cell.x + 1, cell.y + 1).dot(f - Vec2::ONE);
    (a + (b - a) * u.x) + ((c + (d - c) * u.x) - (a + (b - a) * u.x)) * u.y
}
pub fn sample_wind(p: Vec3, t: f32, w: &WindSettings) -> Vec3 {
    let d = Vec2::new(w.angle.cos(), w.angle.sin());
    let q = Vec2::new(p.x, p.z) - d * t * w.speed - w.phase_correction;
    let broad = noise(q * 0.045) * 1.5;
    let fine = noise(q * 0.23 + Vec2::splat(19.7)) * w.turbulence;
    let strength = (1.0 + w.gust * broad).max(0.15);
    let v = (d * strength + Vec2::new(-d.y, d.x) * fine) * w.speed;
    Vec3::new(v.x, 0.0, v.y)
}
pub fn setup(
    mut commands: Commands,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    assets: Res<AssetServer>,
) {
    commands.insert_resource(SharedShader {
        _handle: assets.load("shaders/wind.wgsl"),
    });
    commands.insert_resource(WindBuffer(
        buffers.add(ShaderBuffer::from(vec![Vec4::ZERO; 6])),
    ));
}
pub fn update(
    time: Res<Time>,
    visual: Option<Res<crate::capture::VisualTest>>,
    mut clock: ResMut<WindClock>,
    mut settings: ResMut<WindSettings>,
    handle: Res<WindBuffer>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    camera: Single<&Transform, With<Explorer>>,
) {
    let dt = if let Some(visual) = visual {
        visual.dt
    } else if clock.paused {
        0.0
    } else {
        time.delta_secs().min(0.1)
    };
    clock.seconds += dt;
    let d = Vec2::new(settings.angle.cos(), settings.angle.sin());
    clock.displacement += d * settings.speed * dt;
    settings.phase_correction = clock.displacement - d * clock.seconds * settings.speed;
    if let Some(mut buffer) = buffers.get_mut(&handle.0) {
        buffer.set_data(vec![
            Vec4::new(d.x, d.y, settings.speed, clock.seconds),
            Vec4::new(settings.gust, settings.turbulence, dt, settings.leaf_rate),
            camera.translation.extend(0.0),
            settings.response,
            Vec4::new(settings.flutter, 0.0, 0.0, 0.0),
            Vec4::new(
                settings.phase_correction.x,
                settings.phase_correction.y,
                0.,
                0.,
            ),
        ]);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn integrated_phase_does_not_jump_when_speed_changes() {
        let mut w = WindSettings::default();
        let t = 93.0;
        let d = Vec2::new(w.angle.cos(), w.angle.sin());
        let displacement = d * t * w.speed;
        let p = Vec3::new(24.0, 8.0, -15.0);
        let before = sample_wind(p, t, &w) / w.speed;
        w.speed = 8.0;
        w.phase_correction = displacement - d * t * w.speed;
        let after = sample_wind(p, t, &w) / w.speed;
        assert!((before - after).length() < 0.00001);
    }
    #[test]
    fn calm_is_zero() {
        let w = WindSettings {
            speed: 0.0,
            ..default()
        };
        assert_eq!(
            sample_wind(Vec3::new(45.0, 8.0, -21.0), 32.0, &w),
            Vec3::ZERO
        );
    }
    #[test]
    fn field_is_continuous() {
        let w = WindSettings::default();
        let a = sample_wind(Vec3::new(64.0, 0.0, 64.0), 3.0, &w);
        let b = sample_wind(Vec3::new(64.0001, 0.0, 64.0), 3.0, &w);
        assert!((a - b).length() < 0.001);
    }
    #[test]
    fn presets_remain_finite_and_noise_continuous_across_cells() {
        for name in ["calm", "cinematic", "strong"] {
            let w = WindSettings::preset(name);
            for t in [0.0, 0.1, 8.0, 1000.0] {
                for x in [-1000.0, -1.0, 0.0, 1.0, 1000.0] {
                    let v = sample_wind(Vec3::new(x, 0.0, -x), t, &w);
                    assert!(v.is_finite() && v.length() < 30.0);
                }
            }
        }
        for x in -10..10 {
            let a = noise(Vec2::new(x as f32 - 0.00001, 0.37));
            let b = noise(Vec2::new(x as f32 + 0.00001, 0.37));
            assert!((a - b).abs() < 0.0001);
        }
    }
}
