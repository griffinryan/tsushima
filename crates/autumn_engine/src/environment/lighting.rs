//! Shared celestial clock. All irradiances are scene-linear; exposure is applied once.
use crate::{runtime::PrimaryView, weather::WeatherState, wind::WindClock};
use bevy::{camera::Exposure, prelude::*};
#[derive(Resource, Clone)]
pub struct Lighting {
    pub debug: u32,
    pub hour: f32,
    pub day_length: f32,
    pub held: bool,
    pub speed: f32,
    pub direction: Vec3,
    pub color: Vec3,
    pub illuminance: f32,
    pub sky_scale: f32,
    pub ev100: f32,
}
impl Default for Lighting {
    fn default() -> Self {
        let mut s = Self {
            debug: 0,
            hour: 15.,
            day_length: 1440.,
            held: false,
            speed: 1.,
            direction: Vec3::Y,
            color: Vec3::ONE,
            illuminance: 65000.,
            sky_scale: 1.,
            ev100: 12.5,
        };
        s.evaluate(65000.);
        s
    }
}
impl Lighting {
    pub fn evaluate(&mut self, weather_sun: f32) {
        let phase = (self.hour - 6.) * std::f32::consts::TAU / 24.;
        let sun = Vec3::new(phase.cos(), phase.sin() * 0.8, -phase.sin() * 0.6).normalize();
        // One shadowed celestial source; both contributions go to zero at the horizon.
        // This avoids allocating a second four-cascade atlas for an invisible source.
        let day = sun.y.max(0.);
        self.direction = if sun.y >= 0. { sun } else { -sun };
        let visibility = (self.direction.y / 0.12).clamp(0., 1.);
        let visibility = visibility * visibility * (3. - 2. * visibility);
        self.illuminance = if sun.y >= 0. {
            65000. * visibility
        } else {
            2.5 * visibility
        };
        let warmth = 1. - (day / 0.5).clamp(0., 1.);
        self.color = if sun.y >= 0. {
            Vec3::ONE.lerp(Vec3::new(1., 0.48, 0.19), warmth)
        } else {
            Vec3::new(0.48, 0.65, 1.)
        };
        self.sky_scale = (0.00012 + (day / 0.35).clamp(0., 1.)) * (weather_sun / 65000.).sqrt();
    }
    pub fn target_exposure(&self) -> f32 {
        (12.5 + self.sky_scale.log2()).clamp(-1., 12.5)
    }
    pub fn exposure(&self) -> f32 {
        1. / (1.2 * 2f32.powf(self.ev100))
    }
}
pub(crate) fn update(
    options: Res<crate::runtime::RuntimeSettings>,
    mut lighting: ResMut<Lighting>,
    mut look: ResMut<crate::look::LookSettings>,
    authoring: Option<Res<crate::lighting_profile::Authoring>>,
    gpu: Res<crate::weather_render::WeatherGpu>,
    mut looks: Query<
        (
            &mut bevy::core_pipeline::tonemapping::Tonemapping,
            &mut bevy::post_process::bloom::Bloom,
        ),
        With<PrimaryView>,
    >,
    time: Res<Time>,
    clock: Res<WindClock>,
    weather: Res<WeatherState>,
    visual: Option<Res<crate::runtime::DeterministicStep>>,
    mut lights: Query<(&mut DirectionalLight, &mut Transform)>,
    mut cameras: Query<&mut Exposure, With<PrimaryView>>,
) {
    let dt = crate::runtime::frame_delta(time.delta_secs(), visual.as_deref());
    if !lighting.held && !clock.paused && !(options.hold_environment) {
        lighting.hour =
            (lighting.hour + dt * 24. / lighting.day_length * lighting.speed).rem_euclid(24.);
    }
    lighting.evaluate(weather.frame.sun);
    look.evaluate(lighting.hour);
    if look.ethereal
        && let Some(authoring) = authoring
    {
        authoring.apply(&mut look, lighting.hour, weather.weights);
    }
    // Preserve adaptation relative to the celestial clock during accelerated reviews.
    let adaptation_rate = if look.ethereal && !lighting.held {
        (1440. / lighting.day_length * lighting.speed).max(1.)
    } else {
        1.
    };
    lighting.ev100 = look.fixed_ev.unwrap_or_else(|| {
        lighting.ev100
            + (lighting.target_exposure() - look.compensation - lighting.ev100)
                * (1. - (-dt * 1.5 * adaptation_rate).exp())
    });
    for (mut mapping, mut bloom) in &mut looks {
        *mapping = if look.ethereal && gpu.look_ready.load(std::sync::atomic::Ordering::Acquire) {
            bevy::core_pipeline::tonemapping::Tonemapping::None
        } else {
            bevy::core_pipeline::tonemapping::Tonemapping::AcesFitted
        };
        bloom.intensity = look.bloom;
    }
    for (mut light, mut transform) in &mut lights {
        light.illuminance = lighting.illuminance;
        light.color = Color::linear_rgb(lighting.color.x, lighting.color.y, lighting.color.z);
        *transform =
            Transform::from_translation(lighting.direction).looking_at(Vec3::ZERO, Vec3::Y);
    }
    for mut exposure in &mut cameras {
        exposure.ev100 = lighting.ev100;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_cycle_is_finite_and_periodic() {
        let mut s = Lighting::default();
        for i in 0..2401 {
            s.hour = i as f32 * 0.01;
            s.evaluate(42000.);
            assert!(s.direction.is_finite() && s.color.is_finite());
            assert!((s.direction.length() - 1.).abs() < 1e-5);
            assert!(s.illuminance >= 0. && s.target_exposure().is_finite());
        }
        s.hour = 0.;
        s.evaluate(65000.);
        let first = s.direction;
        s.hour = 24.;
        s.evaluate(65000.);
        assert!(first.distance(s.direction) < 1e-5);
    }
    #[test]
    fn horizon_has_no_direct_light_jump() {
        let mut s = Lighting::default();
        for h in [5.9999, 6., 6.0001, 17.9999, 18., 18.0001] {
            s.hour = h;
            s.evaluate(65000.);
            assert!(s.illuminance < 0.01);
        }
    }
}
