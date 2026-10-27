//! Scene-linear art direction. These controls never modify baked transport.
use bevy::prelude::*;
#[derive(Resource, Clone, Debug)]
pub struct LookSettings {
    pub ethereal: bool,
    pub fixed_ev: Option<f32>,
    pub compensation: f32,
    pub contrast: f32,
    pub detail: f32,
    pub white: Vec3,
    pub bloom: f32,
    pub haze_height: f32,
    pub haze_g: f32,
    pub haze_scale: f32,
    pub bounce: f32,
    pub night: f32,
}
impl Default for LookSettings {
    fn default() -> Self {
        Self {
            ethereal: true,
            fixed_ev: None,
            compensation: 0.,
            contrast: 1.,
            detail: 1.,
            white: Vec3::ONE,
            bloom: 0.035,
            haze_height: 32.,
            haze_g: 0.55,
            haze_scale: 1.,
            bounce: 1.,
            night: 0.,
        }
    }
}
impl LookSettings {
    pub fn parse(args: &[String]) -> Self {
        let mut s = Self::default();
        if let Some(i) = args.iter().position(|x| x == "--look") {
            s.ethereal = match args.get(i + 1).map(String::as_str) {
                Some("ethereal") => true,
                Some("baseline") => false,
                _ => panic!("--look expects baseline or ethereal"),
            };
        }
        if let Some(i) = args.iter().position(|x| x == "--exposure-ev100") {
            let ev: f32 = args
                .get(i + 1)
                .expect("missing EV100")
                .parse()
                .expect("invalid EV100");
            assert!(ev.is_finite() && (-10. ..=25.).contains(&ev));
            s.fixed_ev = Some(ev);
        }
        s
    }
    pub fn evaluate(&mut self, hour: f32, storm: f32) {
        if !self.ethereal {
            return;
        }
        let elevation = ((hour - 6.) * std::f32::consts::TAU / 24.).sin();
        let daylight = smooth(-0.15, 0.2, elevation);
        let golden = (1. - smooth(0.05, 0.55, elevation)) * daylight;
        self.compensation = 0.15 * daylight - 2.0 * (1. - daylight);
        self.contrast = 0.82 + 0.18 * (1. - daylight);
        self.detail = 1.;
        self.white = Vec3::ONE.lerp(Vec3::new(1.025, 1., 0.96), golden);
        self.bloom = 0.035 + 0.02 * daylight + 0.02 * golden;
        self.haze_height = 42.;
        self.haze_g = 0.48;
        self.haze_scale = 1.08 + 0.08 * storm;
        self.bounce = 1.;
        self.night = 1. - daylight;
    }
    pub fn cone_matrix() -> Mat3 {
        // Hunt-Pointer-Estevez cone approximation. The rod fit is documented separately.
        let xyz = Mat3::from_cols(
            Vec3::new(0.4124564, 0.2126729, 0.0193339),
            Vec3::new(0.3575761, 0.7151522, 0.119192),
            Vec3::new(0.1804375, 0.072175, 0.9503041),
        );
        let hpe = Mat3::from_cols(
            Vec3::new(0.38971, -0.22981, 0.),
            Vec3::new(0.68898, 1.1834, 0.),
            Vec3::new(-0.07868, 0.04641, 1.),
        );
        hpe * xyz
    }
    pub fn rod_opponent_matrix() -> Mat3 {
        let p = 0.6189;
        let k3 = 0.6;
        let rw = 0.139;
        let opponent = Mat3::from_cols(
            Vec3::new(-1., -1., 1.),
            Vec3::new(1., -1., 1.),
            Vec3::new(0., 1., 0.),
        );
        let response = Mat3::from_cols(
            Vec3::new(-(k3 + rw), p * k3, p * 10.),
            Vec3::new(1. + k3 * rw, (1. - p) * k3, (1. - p) * 10.),
            Vec3::new(0., 1., 0.),
        );
        Self::cone_matrix().inverse() * opponent.inverse() * response * (45. / 10.)
    }
    pub fn working_matrix() -> Mat3 {
        // AP1 primaries with Patry's red x=0.75; D65 white matches our scene space.
        let primaries = Mat3::from_cols(
            Vec3::new(0.75 / 0.293, 1., (1. - 0.75 - 0.293) / 0.293),
            Vec3::new(0.165 / 0.830, 1., (1. - 0.165 - 0.830) / 0.830),
            Vec3::new(0.128 / 0.044, 1., (1. - 0.128 - 0.044) / 0.044),
        );
        let white = Vec3::new(0.95047, 1., 1.08883);
        let work_xyz = primaries * Mat3::from_diagonal(primaries.inverse() * white);
        let rgb_xyz = Mat3::from_cols(
            Vec3::new(0.4124564, 0.2126729, 0.0193339),
            Vec3::new(0.3575761, 0.7151522, 0.119192),
            Vec3::new(0.1804375, 0.072175, 0.9503041),
        );
        work_xyz.inverse() * rgb_xyz
    }
    pub fn white_matrix(&self) -> Mat3 {
        // Bradford cone response, linear Rec.709 -> XYZ (D65).
        let rgb_xyz = Mat3::from_cols(
            Vec3::new(0.4124564, 0.2126729, 0.0193339),
            Vec3::new(0.3575761, 0.7151522, 0.119192),
            Vec3::new(0.1804375, 0.072175, 0.9503041),
        );
        let bradford = Mat3::from_cols(
            Vec3::new(0.8951, -0.7502, 0.0389),
            Vec3::new(0.2664, 1.7135, -0.0685),
            Vec3::new(-0.1614, 0.0367, 1.0296),
        );
        let cone = bradford * rgb_xyz;
        cone.inverse() * Mat3::from_diagonal((cone * self.white) / (cone * Vec3::ONE)) * cone
    }
}
fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn white_adaptation_maps_white_to_destination() {
        let mut s = LookSettings::default();
        assert!((s.white_matrix() * Vec3::ONE - Vec3::ONE).length() < 1e-5);
        s.white = Vec3::new(1.05, 1., 0.9);
        assert!((s.white_matrix() * Vec3::ONE - s.white).length() < 1e-5);
    }
    #[test]
    fn periodic_finite_look() {
        let mut s = LookSettings {
            ethereal: true,
            ..default()
        };
        s.evaluate(0., 0.);
        let white = s.white;
        let night = s.night;
        for i in 0..=2400 {
            s.evaluate(i as f32 / 100., 1.);
            assert!(s.white.is_finite() && s.contrast > 0. && s.night >= 0. && s.night <= 1.);
        }
        assert!(s.white.distance(white) < 1e-5 && (s.night - night).abs() < 1e-5);
    }
}
