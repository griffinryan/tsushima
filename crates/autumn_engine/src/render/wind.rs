//! GPU representation of the shared CPU wind field.
use crate::{
    runtime::{DeterministicStep, PrimaryView},
    wind::{WindClock, WindSettings},
};
use bevy::{prelude::*, render::storage::ShaderBuffer};
#[derive(Resource)]
pub(crate) struct WindBuffer(pub Handle<ShaderBuffer>);
#[derive(Resource)]
pub(crate) struct SharedShader {
    pub _handle: Handle<Shader>,
}

pub(crate) fn setup(
    mut commands: Commands,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    assets: Res<AssetServer>,
) {
    commands.insert_resource(SharedShader {
        _handle: assets.load("shaders/wind.wgsl"),
    });
    commands.insert_resource(WindBuffer(
        buffers.add(ShaderBuffer::from(vec![Vec4::ZERO; 6])),
    ));
}
pub(crate) fn upload(
    time: Res<Time>,
    visual: Option<Res<DeterministicStep>>,
    clock: Res<WindClock>,
    settings: Res<WindSettings>,
    handle: Res<WindBuffer>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    camera: Single<&Transform, With<PrimaryView>>,
) {
    let dt = crate::runtime::wind_delta(time.delta_secs(), visual.as_deref(), clock.paused);
    let d = Vec2::new(settings.angle.cos(), settings.angle.sin());
    if let Some(mut buffer) = buffers.get_mut(&handle.0) {
        buffer.set_data(vec![
            Vec4::new(d.x, d.y, settings.speed, clock.seconds),
            Vec4::new(settings.gust, settings.turbulence, dt, settings.leaf_rate),
            camera.translation.extend(0.0),
            settings.response,
            Vec4::new(settings.flutter, 0.0, 0.0, 0.0),
            Vec4::new(
                settings.phase_correction.x,
                settings.phase_correction.y,
                0.,
                0.,
            ),
        ]);
    }
}
