use autumn_engine::environment::lighting_profile::{Authoring, LABELS, LIMITS, LightingProfile};
use bevy::prelude::*;

#[derive(Resource)]
pub struct AuthoringUi {
    pub path: std::path::PathBuf,
    pub visible: bool,
    pub status: String,
}
impl Default for AuthoringUi {
    fn default() -> Self {
        Self {
            path: "lighting-profile.json".into(),
            visible: false,
            status: String::new(),
        }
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
        app.add_systems(Startup, setup).add_systems(
            Update,
            ui.before(autumn_engine::runtime::EngineSet::Lighting),
        );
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
    mut state: ResMut<AuthoringUi>,
    mut authoring: ResMut<Authoring>,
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
                authoring.profile.controls[i] =
                    (authoring.profile.controls[i] + d * step).clamp(LIMITS[i].0, LIMITS[i].1);
                state.status = "Unsaved changes".into();
            }
            Action::Save => {
                state.status = authoring
                    .profile
                    .save(&state.path)
                    .map_or_else(|e| e, |_| "Saved".into())
            }
            Action::Load => match LightingProfile::load(&state.path) {
                Ok(p) => {
                    authoring.profile = p;
                    state.status = "Loaded".into();
                }
                Err(e) => state.status = e,
            },
            Action::Reset => {
                authoring.profile = LightingProfile::default();
                authoring.overrides = default();
                state.status = "Reset (unsaved)".into();
            }
        }
    }
    text.0 = format!(
        "{}\n{}\n{}",
        state.path.display(),
        authoring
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
