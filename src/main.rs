//! Autumn game application. Engine code has no dependency on this crate.
mod app;
mod devtools;
mod game;
mod ui;
use autumn_engine::{
    environment::{lighting, lighting_profile, look, weather, wind},
    world::{foliage, streaming as world, terrain},
};
use devtools::capture;
use game::camera;
fn main() {
    app::run();
}
