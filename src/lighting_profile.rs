//! Persistent art direction is separate from evaluated frame lighting.
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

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
const LIMITS: [(f32, f32); 12] = [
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
    pub path: PathBuf,
    pub visible: bool,
    pub status: String,
}
impl Default for Authoring {
    fn default() -> Self {
        Self {
            profile: LightingProfile::default(),
            overrides: default(),
            path: "lighting-profile.json".into(),
            visible: false,
            status: String::new(),
        }
    }
}
impl Authoring {
    pub fn parse(args: &[String]) -> Self {
        let mut a = Self {
            visible: args.iter().any(|a| a == "--lighting-panel"),
            ..default()
        };
        if let Some(i) = args.iter().position(|x| x == "--lighting-profile") {
            a.path = args
                .get(i + 1)
                .expect("--lighting-profile requires a path")
                .into();
            match LightingProfile::load(&a.path) {
                Ok(p) => a.profile = p,
                Err(e) => {
                    eprintln!("Lighting profile rejected: {e}; retaining defaults");
                    a.status = e;
                }
            }
        }
        a
    }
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
#[derive(Component)]
struct Panel;
#[derive(Component)]
struct Readout;
#[derive(Component, Clone, Copy)]
enum Action {
    Adjust(usize, f32),
    Save,
    Load,
    Reset,
}
pub struct AuthoringPlugin;
impl Plugin for AuthoringPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup)
            .add_systems(Update, ui.before(crate::lighting::update));
    }
}
fn setup(mut commands: Commands, authoring: Res<Authoring>) {
    info!(
        "LIGHTING_PROFILE {} overrides={:?}",
        serde_json::to_string(&authoring.profile).expect("serialize validated profile"),
        authoring.overrides.0
    );
    commands
        .spawn((
            Panel,
            Node {
                position_type: PositionType::Absolute,
                right: px(12),
                top: px(12),
                width: px(340),
                padding: UiRect::all(px(12)),
                flex_direction: FlexDirection::Column,
                display: Display::None,
                ..default()
            },
            BackgroundColor(Color::srgba(0.025, 0.035, 0.045, 0.96)),
            GlobalZIndex(100),
        ))
        .with_children(|p| {
            p.spawn((
                Text::new("LIGHTING / F4"),
                TextFont {
                    font_size: FontSize::Px(18.),
                    ..default()
                },
            ));
            for (i, label) in LABELS.iter().enumerate() {
                p.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|r| {
                    r.spawn((
                        Text::new(*label),
                        TextFont {
                            font_size: FontSize::Px(14.),
                            ..default()
                        },
                    ));
                    for (caption, step) in [("−", -1.), ("+", 1.)] {
                        r.spawn((
                            Button,
                            Action::Adjust(i, step),
                            Node {
                                padding: UiRect::axes(px(10), px(3)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.15, 0.2, 0.25)),
                        ))
                        .with_child((
                            Text::new(caption),
                            TextFont {
                                font_size: FontSize::Px(14.),
                                ..default()
                            },
                        ));
                    }
                });
            }
            p.spawn(Node {
                flex_direction: FlexDirection::Row,
                column_gap: px(12),
                ..default()
            })
            .with_children(|r| {
                for (caption, action) in [
                    ("Save", Action::Save),
                    ("Load", Action::Load),
                    ("Reset", Action::Reset),
                ] {
                    r.spawn((
                        Button,
                        action,
                        Node {
                            padding: UiRect::all(px(8)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.15, 0.2, 0.25)),
                    ))
                    .with_child((
                        Text::new(caption),
                        TextFont {
                            font_size: FontSize::Px(14.),
                            ..default()
                        },
                    ));
                }
            });
            p.spawn((
                Readout,
                Text::new(""),
                TextFont {
                    font_size: FontSize::Px(12.),
                    ..default()
                },
            ));
        });
}
fn ui(
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<Authoring>,
    mut panel: Single<&mut Node, With<Panel>>,
    actions: Query<(&Interaction, &Action), Changed<Interaction>>,
    mut text: Single<&mut Text, With<Readout>>,
) {
    if keys.just_pressed(KeyCode::F4) {
        state.visible = !state.visible;
    }
    panel.display = if state.visible {
        Display::Flex
    } else {
        Display::None
    };
    if !state.visible {
        return;
    }
    for (interaction, action) in &actions {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *action {
            Action::Adjust(i, d) => {
                let step = if i == 8 { 0.02 } else { 0.05 };
                state.profile.controls[i] =
                    (state.profile.controls[i] + d * step).clamp(LIMITS[i].0, LIMITS[i].1);
                state.status = "Unsaved changes".into();
            }
            Action::Save => {
                state.status = state
                    .profile
                    .save(&state.path)
                    .map_or_else(|e| e, |_| "Saved".into())
            }
            Action::Load => match LightingProfile::load(&state.path) {
                Ok(p) => {
                    state.profile = p;
                    state.status = "Loaded".into();
                }
                Err(e) => state.status = e,
            },
            Action::Reset => {
                state.profile = LightingProfile::default();
                state.overrides = default();
                state.status = "Reset (unsaved)".into();
            }
        }
    }
    text.0 = format!(
        "{}\n{}\n{}",
        state.path.display(),
        state
            .profile
            .controls
            .iter()
            .enumerate()
            .map(|(i, x)| format!("{}: {x:.2}", LABELS[i]))
            .collect::<Vec<_>>()
            .join("\n"),
        state.status
    );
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
