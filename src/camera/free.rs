use bevy::prelude::*;

use crate::input::Actions;

#[derive(Resource, Clone, Debug)]
pub struct FreeSettings {
    /// Metres per second.
    pub speed: f32,
    pub boost_multiplier: f32,
    /// Radians per pixel of mouse movement.
    pub look_sensitivity: f32,
    /// Stops the camera just short of straight up or down, in radians.
    pub max_pitch: f32,
}

impl Default for FreeSettings {
    fn default() -> Self {
        Self {
            speed: 10.0,
            boost_multiplier: 3.0,
            look_sensitivity: 0.003,
            max_pitch: 89_f32.to_radians(),
        }
    }
}

#[derive(Component, Clone, Debug, Default)]
pub struct FreeRig {
    pub yaw: f32,
    /// Positive looks up.
    pub pitch: f32,
}

/// Takes off from wherever the camera already is, so switching doesn't jump.
pub(super) fn start_from_current_view(camera: Single<(&Transform, &mut FreeRig)>) {
    let (transform, mut rig) = camera.into_inner();
    let (yaw, pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
    rig.yaw = yaw;
    rig.pitch = pitch;
}

pub(super) fn update(
    time: Res<Time>,
    actions: Res<Actions>,
    settings: Res<FreeSettings>,
    camera: Single<(&mut FreeRig, &mut Transform)>,
) {
    let (mut rig, mut transform) = camera.into_inner();

    if actions.look {
        let turn = actions.pointer_delta * settings.look_sensitivity;
        rig.yaw -= turn.x;
        rig.pitch = (rig.pitch - turn.y).clamp(-settings.max_pitch, settings.max_pitch);
    }
    transform.rotation = Quat::from_euler(EulerRot::YXZ, rig.yaw, rig.pitch, 0.0);

    // Forward follows the view; up and down stay vertical in the world.
    let direction = transform.rotation * Vec3::new(actions.movement.x, 0.0, -actions.movement.y)
        + Vec3::Y * actions.vertical;
    let speed = settings.speed
        * if actions.boost {
            settings.boost_multiplier
        } else {
            1.0
        };
    transform.translation += direction.clamp_length_max(1.0) * speed * time.delta_secs();
}
