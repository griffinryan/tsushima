use crate::camera::Explorer;
use bevy::{prelude::*, render::storage::ShaderBuffer};

#[derive(Resource, Clone)]
pub struct WindSettings {
    pub angle: f32,
    pub speed: f32,
    pub gust: f32,
    pub turbulence: f32,
    pub leaf_rate: f32,
}
impl Default for WindSettings {
    fn default() -> Self {
        Self {
            angle: 0.65,
            speed: 3.2,
            gust: 0.7,
            turbulence: 0.3,
            leaf_rate: 1.0,
        }
    }
}
#[derive(Resource, Default)]
pub struct WindClock {
    pub seconds: f32,
    pub paused: bool,
}
#[derive(Resource)]
pub struct WindBuffer(pub Handle<ShaderBuffer>);
#[derive(Resource)]
pub struct SharedShader {
    pub _handle: Handle<Shader>,
}

pub fn sample_wind(p: Vec3, t: f32, w: &WindSettings) -> Vec3 {
    let d = Vec2::new(w.angle.cos(), w.angle.sin());
    let q = Vec2::new(p.x, p.z) - d * t * w.speed;
    let wave =
        (q.x * 0.047 + q.y * 0.031).sin() * 0.6 + (q.x * 0.019 - q.y * 0.061 + 1.7).sin() * 0.4;
    let gust = 1.0 + w.gust * wave;
    let fine = (q.x * 0.71 + q.y * 0.43 + t * 1.8).sin() * w.turbulence;
    let v = (d * gust + Vec2::new(-d.y, d.x) * fine) * w.speed;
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
        buffers.add(ShaderBuffer::from(vec![Vec4::ZERO; 4])),
    ));
}
pub fn update(
    time: Res<Time>,
    mut clock: ResMut<WindClock>,
    settings: Res<WindSettings>,
    handle: Res<WindBuffer>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    camera: Single<&Transform, With<Explorer>>,
) {
    let dt = if clock.paused {
        0.0
    } else {
        time.delta_secs().min(0.1)
    };
    clock.seconds += dt;
    let d = Vec2::new(settings.angle.cos(), settings.angle.sin());
    if let Some(mut buffer) = buffers.get_mut(&handle.0) {
        buffer.set_data(vec![
            Vec4::new(d.x, d.y, settings.speed, clock.seconds),
            Vec4::new(settings.gust, settings.turbulence, dt, settings.leaf_rate),
            camera.translation.extend(0.0),
            Vec4::ZERO,
        ]);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
}
