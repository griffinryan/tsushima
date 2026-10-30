//! Landscape simulation and rendering for Bevy applications.
//! See the repository architecture guide for composition and asset requirements.
pub mod diagnostics;
pub mod environment;
pub mod render;
pub mod runtime;
pub mod world;
use diagnostics::gpu_profile;
use environment::{lighting, lighting_profile, look, weather, wind};
use render::{cloud_noise, probe_upload, weather_render};
pub use runtime::AutumnEnginePlugin;
use world::{foliage, impostor, sky_visibility, terrain};

#[cfg(test)]
mod scene_tests;
