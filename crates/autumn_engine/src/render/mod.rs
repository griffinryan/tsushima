pub(crate) mod cloud_noise;
pub(crate) mod haze;
pub(crate) mod leaves;
pub(crate) mod look_render;
pub(crate) mod materials;
pub(crate) mod probe_upload;
pub(crate) mod rain;
pub(crate) mod sky_relight;
pub(crate) mod weather_render;
pub(crate) mod wind;

use crate::runtime::{EngineSet, StartupSet};
use bevy::prelude::*;
/// GPU resources, render passes, and visual particle simulation.
pub struct LandscapeRenderPlugin;
impl Plugin for LandscapeRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, wind::setup.in_set(StartupSet::Wind))
            .add_systems(
                Update,
                wind::upload
                    .in_set(EngineSet::Wind)
                    .after(crate::wind::update),
            );
        app.add_plugins((
            weather_render::WeatherRenderPlugin,
            haze::HazePlugin,
            look_render::LookPlugin,
            sky_relight::SkyRelightPlugin,
            rain::RainPlugin,
            leaves::LeavesPlugin,
            MaterialPlugin::<materials::SurfaceMaterial>::default(),
            MaterialPlugin::<materials::FoliageMaterial>::default(),
        ))
        .add_systems(
            Startup,
            weather_render::setup.in_set(StartupSet::WeatherRender),
        )
        .add_systems(Startup, rain::setup.in_set(StartupSet::Rain))
        .add_systems(Startup, leaves::setup.in_set(StartupSet::Leaves))
        .add_systems(
            Update,
            weather_render::update.in_set(EngineSet::RenderUpload),
        )
        .add_systems(Update, leaves::emitters.in_set(EngineSet::Emitters));
    }
}
