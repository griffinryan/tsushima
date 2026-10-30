//! Existing demo overlays; game menus are the next milestone.
use crate::{
    game::camera::Explorer,
    wind::{WindClock, WindSettings},
    world::Streaming,
};
use bevy::prelude::*;
#[derive(Component)]
pub struct Hud;
pub fn setup(mut commands: Commands) {
    commands.spawn((
        Text::new("AUTUMN / 01\nThe wind remembers"),
        TextFont {
            font_size: 25.0.into(),
            ..default()
        },
        TextColor(Color::srgb(0.95, 0.91, 0.78)),
        Node {
            position_type: PositionType::Absolute,
            left: px(30),
            top: px(24),
            ..default()
        },
    ));
    commands.spawn((
        Hud,
        Text::new(""),
        TextFont {
            font_size: 14.0.into(),
            ..default()
        },
        TextColor(Color::srgb(0.93, 0.91, 0.82)),
        BackgroundColor(Color::srgba(0.025, 0.04, 0.035, 0.72)),
        Node {
            position_type: PositionType::Absolute,
            left: px(24),
            bottom: px(22),
            padding: UiRect::all(px(14)),
            ..default()
        },
    ));
}
pub fn hud(
    lighting: Res<crate::lighting::Lighting>,
    weather: Res<crate::weather::WeatherState>,
    time: Res<Time>,
    wind: Res<WindSettings>,
    clock: Res<WindClock>,
    streaming: Res<Streaming>,
    camera: Single<&Explorer>,
    mut text: Single<&mut Text, With<Hud>>,
    mut average: Local<f32>,
) {
    *average = *average * 0.95 + time.delta_secs() * 0.05;
    let (resident, pending) = streaming.counts();
    text.0 = format!(
        "{}  ·  {:.0} FPS  ·  WIND {:.1} m/s {}\n{} patches / {} loading  ·  {} detail\n\nWASD move  ·  RMB look  ·  Shift faster  ·  F fly/walk\n1–4 viewpoints  ·  Arrows wind  ·  Space pause\nG gusts  ·  L leaves  ·  V debug  ·  F2 quality\nF1 hide controls  ·  F12 photograph  ·  Esc exit",
        if camera.flying { "FLY" } else { "WALK" },
        1.0 / average.max(0.0001),
        wind.speed,
        if clock.paused { "PAUSED" } else { "" },
        resident,
        pending,
        if streaming.quality == 0 {
            "Full"
        } else {
            "Reduced"
        }
    );
    text.0.push_str(&format!(
        "\nTime {:.2}h · {:.3}× · T hold · [ ] hour · , . speed",
        lighting.hour, lighting.speed
    ));
    text.0.push_str(&format!(
        "\nWeather: {} · {} · blend {:.1}/5s\nN next weather · P hold/resume cycle · F4 lighting",
        weather.target.name(),
        if weather.automatic { "AUTO" } else { "HELD" },
        weather.blend
    ));
}
