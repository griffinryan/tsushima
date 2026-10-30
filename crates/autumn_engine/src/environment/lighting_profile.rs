//! Persistent art direction is separate from evaluated frame lighting.
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const LABELS: [&str; 12] = [
    "Exposure (stops)",
    "Broad contrast",
    "Detail contrast",
    "White red",
    "White green",
    "White blue",
    "Bloom",
    "Haze height",
    "Haze phase",
    "Haze density",
    "Diffuse bounce",
    "Night response",
];
// Additive stop/phase offsets; all other controls multiply the evaluated look.
pub const NEUTRAL: [f32; 12] = [0., 1., 1., 1., 1., 1., 1., 1., 0., 1., 1., 1.];
pub const LIMITS: [(f32, f32); 12] = [
    (-4., 4.),
    (0.25, 2.),
    (0.25, 2.),
    (0.5, 1.5),
    (0.5, 1.5),
    (0.5, 1.5),
    (0., 4.),
    (0.25, 8.),
    (-0.4, 0.4),
    (0., 4.),
    (0., 3.),
    (0., 2.),
];
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightingKey {
    pub hour: f32,
    pub controls: [f32; 12],
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightingProfile {
    pub version: u32,
    pub name: String,
    pub controls: [f32; 12],
    pub time_keys: Vec<LightingKey>,
    pub weather_controls: [[f32; 12]; 4],
}
impl Default for LightingProfile {
    fn default() -> Self {
        Self {
            version: 1,
            name: "Cinematic".into(),
            controls: NEUTRAL,
            time_keys: vec![],
            weather_controls: [NEUTRAL; 4],
        }
    }
}
impl LightingProfile {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 {
            return Err("unsupported lighting profile version".into());
        }
        let valid = |c: &[f32; 12]| {
            c.iter()
                .zip(LIMITS)
                .all(|(x, (lo, hi))| x.is_finite() && *x >= lo && *x <= hi)
        };
        if !valid(&self.controls)
            || self.weather_controls.iter().any(|c| !valid(c))
            || self.time_keys.iter().any(|k| {
                !k.hour.is_finite() || !(0. ..24.).contains(&k.hour) || !valid(&k.controls)
            })
        {
            return Err("lighting profile values outside supported ranges".into());
        }
        if self.time_keys.windows(2).any(|w| w[0].hour >= w[1].hour) {
            return Err("time keys must have unique ascending hours".into());
        }
        Ok(())
    }
    pub fn load(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let profile: Self = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        profile.validate()?;
        Ok(profile)
    }
    pub fn save(&self, path: &Path) -> Result<(), String> {
        self.validate()?;
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        // Publish a complete document; failed writes leave the active file intact.
        let temporary = path.with_extension("json.tmp");
        std::fs::write(&temporary, data).map_err(|e| e.to_string())?;
        std::fs::rename(temporary, path).map_err(|e| e.to_string())
    }
    pub fn at(&self, hour: f32) -> [f32; 12] {
        if self.time_keys.is_empty() {
            return self.controls;
        }
        let h = hour.rem_euclid(24.);
        let next = self.time_keys.partition_point(|k| k.hour <= h) % self.time_keys.len();
        let prev = (next + self.time_keys.len() - 1) % self.time_keys.len();
        let a = &self.time_keys[prev];
        let b = &self.time_keys[next];
        let span = (b.hour - a.hour).rem_euclid(24.);
        let t = if span == 0. {
            0.
        } else {
            (h - a.hour).rem_euclid(24.) / span
        };
        let t = t * t * (3. - 2. * t);
        std::array::from_fn(|i| {
            let value = a.controls[i] + (b.controls[i] - a.controls[i]) * t;
            if i == 0 || i == 8 {
                self.controls[i] + value
            } else {
                self.controls[i] * value
            }
        })
    }
}
#[derive(Clone, Debug)]
pub struct LightingOverrides(pub [f32; 12]);
impl Default for LightingOverrides {
    fn default() -> Self {
        Self(NEUTRAL)
    }
}
#[derive(Resource, Clone, Debug)]
pub struct Authoring {
    pub profile: LightingProfile,
    pub overrides: LightingOverrides,
}
impl Default for Authoring {
    fn default() -> Self {
        Self {
            profile: LightingProfile::default(),
            overrides: default(),
        }
    }
}
impl Authoring {
    pub fn apply(&self, look: &mut crate::look::LookSettings, hour: f32, weights: [f32; 4]) {
        let mut c = self.profile.at(hour);
        for (i, x) in c.iter_mut().enumerate() {
            let weather: f32 = (0..4)
                .map(|j| weights[j] * self.profile.weather_controls[j][i])
                .sum();
            if i == 0 || i == 8 {
                *x += weather;
            } else {
                *x *= weather;
            }
            if i == 0 || i == 8 {
                *x += self.overrides.0[i]
            } else {
                *x *= self.overrides.0[i]
            }
        }
        look.compensation += c[0];
        look.contrast *= c[1];
        look.detail *= c[2];
        look.white *= Vec3::new(c[3], c[4], c[5]);
        look.bloom *= c[6];
        look.haze_height *= c[7];
        look.haze_g = (look.haze_g + c[8]).clamp(-0.9, 0.9);
        look.haze_scale *= c[9];
        look.bounce *= c[10];
        look.night *= c[11];
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cyclic_keys_and_profile_roundtrip() {
        let mut p = LightingProfile::default();
        let mut warm = NEUTRAL;
        warm[0] = 1.;
        p.time_keys = vec![
            LightingKey {
                hour: 6.,
                controls: NEUTRAL,
            },
            LightingKey {
                hour: 18.,
                controls: warm,
            },
        ];
        p.validate().unwrap();
        assert_eq!(p.at(0.), p.at(24.));
        assert!((p.at(0.)[0] - 0.5).abs() < 1e-6);
        let q: LightingProfile = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(p.at(12.), q.at(12.));
        p.time_keys[1].hour = 6.;
        assert!(p.validate().is_err());
    }
    #[test]
    fn authoring_survives_evaluation() {
        let mut a = Authoring::default();
        a.profile.controls[9] = 2.;
        let mut look = crate::look::LookSettings::default();
        for _ in 0..3 {
            look.evaluate(16.);
            a.apply(&mut look, 16., [1., 0., 0., 0.]);
            assert!((look.haze_scale - 2.16).abs() < 1e-6);
        }
        a.profile.controls[9] = f32::NAN;
        assert!(a.profile.validate().is_err());
    }
}
