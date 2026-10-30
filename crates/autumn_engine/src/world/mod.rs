pub mod foliage;
pub(crate) mod impostor;
pub(crate) mod sky_visibility;
pub mod streaming;
pub mod terrain;

use crate::runtime::{EngineSet, StartupSet};
use bevy::prelude::*;
/// The current deterministic landscape, vegetation, and bounded streaming implementation.
pub struct LandscapeWorldPlugin;
impl Plugin for LandscapeWorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, foliage::setup.in_set(StartupSet::Vegetation))
            .add_systems(Startup, streaming::setup.in_set(StartupSet::World))
            .add_systems(Update, streaming::stream.in_set(EngineSet::Streaming))
            .add_systems(
                Update,
                streaming::benchmark_hide.in_set(EngineSet::Isolation),
            );
    }
}
