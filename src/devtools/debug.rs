use crate::{
    game::camera::Explorer,
    terrain,
    wind::{WindClock, WindSettings, sample_wind},
};
use bevy::prelude::*;
#[derive(Resource, Default)]
pub struct DebugView(pub u8);
pub fn debug_view(
    mut gizmos: Gizmos,
    debug: Res<DebugView>,
    camera: Single<&Transform, With<Explorer>>,
    wind: Res<WindSettings>,
    clock: Res<WindClock>,
) {
    if debug.0 == 0 {
        return;
    }
    let origin = (Vec2::new(camera.translation.x, camera.translation.z) / 16.0).floor() * 16.0;
    for z in -4..=4 {
        for x in -4..=4 {
            let p = origin + Vec2::new(x as f32, z as f32) * 16.0;
            let root = Vec3::new(p.x, terrain::height(p.x, p.y) + 1.4, p.y);
            if debug.0 == 1 {
                gizmos.arrow(
                    root,
                    root + sample_wind(root, clock.seconds, &wind),
                    Color::srgb(0.7, 0.93, 1.0),
                );
            } else {
                gizmos.rect(
                    Isometry3d::new(root, Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
                    Vec2::splat(16.0),
                    Color::srgb(1.0, 0.65, 0.2),
                );
            }
        }
    }
}
