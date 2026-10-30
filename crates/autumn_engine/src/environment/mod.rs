pub mod lighting;
pub mod lighting_profile;
pub mod look;
pub mod weather;
pub mod wind;

use crate::runtime::{EngineSet, StartupSet};
use bevy::prelude::*;
/// Environment progression and evaluated art direction.
pub struct EnvironmentPlugin;
impl Plugin for EnvironmentPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, weather::setup.in_set(StartupSet::Weather))
            .add_systems(Update, weather::update.in_set(EngineSet::Weather))
            .add_systems(Update, lighting::update.in_set(EngineSet::Lighting))
            .add_systems(Update, wind::update.in_set(EngineSet::Wind));
    }
}
