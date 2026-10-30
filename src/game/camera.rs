use crate::terrain;
use bevy::{input::mouse::AccumulatedMouseMotion, prelude::*};
#[derive(Component)]
pub struct Explorer {
    pub yaw: f32,
    pub pitch: f32,
    pub flying: bool,
}
pub fn bookmark(index: usize) -> Transform {
    let (x, z, y, target) = match index {
        1 => (
            35.0,
            -9.0,
            2.2,
            Vec3::new(18.0, terrain::height(18.0, -22.0) + 6.0, -22.0),
        ),
        3 => (
            300.,
            -222.,
            2.2,
            Vec3::new(300., terrain::height(300., -270.) + 8., -270.),
        ),
        2 => (-140.0, 160.0, 48.0, Vec3::new(0.0, 4.0, -100.0)),
        _ => (
            -12.0,
            24.0,
            2.6,
            Vec3::new(15.0, terrain::height(15.0, -25.0) + 3.0, -25.0),
        ),
    };
    Transform::from_xyz(x, terrain::height(x, z) + y, z).looking_at(target, Vec3::Y)
}
pub fn controls(
    visual: Option<Res<crate::capture::VisualTest>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mouse: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
    mut camera: Single<(&mut Transform, &mut Explorer)>,
    mut exit: MessageWriter<AppExit>,
) {
    if visual.is_some() {
        return;
    }
    let (transform, explorer) = &mut *camera;
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    if buttons.pressed(MouseButton::Right) {
        explorer.yaw -= mouse.delta.x * 0.003;
        explorer.pitch = (explorer.pitch - mouse.delta.y * 0.003).clamp(-1.45, 1.45);
    }
    transform.rotation = Quat::from_euler(EulerRot::YXZ, explorer.yaw, explorer.pitch, 0.0);
    if keys.just_pressed(KeyCode::KeyF) {
        explorer.flying = !explorer.flying;
    }
    let mut axis = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        axis.z -= 1.0;
    }
    if keys.pressed(KeyCode::KeyS) {
        axis.z += 1.0;
    }
    if keys.pressed(KeyCode::KeyA) {
        axis.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) {
        axis.x += 1.0;
    }
    if explorer.flying {
        if keys.pressed(KeyCode::KeyE) {
            axis.y += 1.0;
        }
        if keys.pressed(KeyCode::KeyQ) {
            axis.y -= 1.0;
        }
    }
    let speed = if keys.pressed(KeyCode::ShiftLeft) {
        if explorer.flying { 65.0 } else { 13.0 }
    } else if explorer.flying {
        18.0
    } else {
        5.5
    };
    let rotation = if explorer.flying {
        transform.rotation
    } else {
        Quat::from_rotation_y(explorer.yaw)
    };
    transform.translation +=
        rotation * axis.normalize_or_zero() * speed * time.delta_secs().min(0.1);
    transform.translation.x = transform.translation.x.clamp(-995.0, 995.0);
    transform.translation.z = transform.translation.z.clamp(-995.0, 995.0);
    let ground = terrain::height(transform.translation.x, transform.translation.z) + 1.8;
    if !explorer.flying {
        transform.translation.y = ground;
    } else {
        transform.translation.y = transform.translation.y.clamp(ground, 450.0);
    }
    for (i, key) in [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ]
    .iter()
    .enumerate()
    {
        if keys.just_pressed(*key) {
            **transform = bookmark(i);
            let (y, p, _) = transform.rotation.to_euler(EulerRot::YXZ);
            explorer.yaw = y;
            explorer.pitch = p;
            explorer.flying = i == 2;
        }
    }
}
