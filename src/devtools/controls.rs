use super::debug::DebugView;
use crate::{
    ui::Hud,
    wind::{WindClock, WindSettings},
    world::Streaming,
};
use autumn_engine::environment::{lighting::Lighting, weather::WeatherState};
use bevy::{
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
};
pub fn shortcuts(
    visual: Option<Res<crate::capture::VisualTest>>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut wind: ResMut<WindSettings>,
    mut clock: ResMut<WindClock>,
    mut debug: ResMut<DebugView>,
    mut streaming: ResMut<Streaming>,
    mut commands: Commands,
    mut hud: Single<&mut Visibility, With<Hud>>,
) {
    if visual.is_some() {
        return;
    }
    if keys.just_pressed(KeyCode::Space) {
        clock.paused = !clock.paused;
    }
    if keys.pressed(KeyCode::ArrowLeft) {
        wind.angle -= time.delta_secs();
    }
    if keys.pressed(KeyCode::ArrowRight) {
        wind.angle += time.delta_secs();
    }
    if keys.pressed(KeyCode::ArrowUp) {
        wind.speed = (wind.speed + time.delta_secs() * 1.5).min(10.0);
    }
    if keys.pressed(KeyCode::ArrowDown) {
        wind.speed = (wind.speed - time.delta_secs() * 1.5).max(0.0);
    }
    if keys.just_pressed(KeyCode::KeyG) {
        wind.gust = if wind.gust > 0.1 {
            0.0
        } else {
            WindSettings::default().gust
        };
    }
    if keys.just_pressed(KeyCode::KeyL) {
        wind.leaf_rate = if wind.leaf_rate > 0.0 {
            0.0
        } else {
            WindSettings::default().leaf_rate
        };
    }
    if keys.just_pressed(KeyCode::KeyV) {
        debug.0 = (debug.0 + 1) % 3;
    }
    if keys.just_pressed(KeyCode::F1) {
        **hud = if **hud == Visibility::Hidden {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if keys.just_pressed(KeyCode::F2) {
        streaming.quality = 1 - streaming.quality;
    }
    if keys.just_pressed(KeyCode::F12) {
        let _ = std::fs::create_dir_all("captures");
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!(
                "captures/autumn-{}.png",
                time.elapsed_secs() as u64
            )));
    }
}
pub fn weather_controls(
    visual: Option<Res<crate::capture::VisualTest>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<WeatherState>,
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
}

pub fn lighting_controls(
    visual: Option<Res<crate::capture::VisualTest>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut lighting: ResMut<Lighting>,
) {
    if visual.is_none() {
        if keys.just_pressed(KeyCode::F3) {
            lighting.debug = (lighting.debug + 1) % 5;
        }
        if keys.just_pressed(KeyCode::KeyT) {
            lighting.held = !lighting.held;
        }
        if keys.just_pressed(KeyCode::BracketLeft) {
            lighting.hour = (lighting.hour - 1.).rem_euclid(24.);
        }
        if keys.just_pressed(KeyCode::BracketRight) {
            lighting.hour = (lighting.hour + 1.).rem_euclid(24.);
        }
        if keys.just_pressed(KeyCode::Comma) {
            lighting.speed = (lighting.speed / 2.).max(0.125);
        }
        if keys.just_pressed(KeyCode::Period) {
            lighting.speed = (lighting.speed * 2.).min(64.);
        }
    }
}
