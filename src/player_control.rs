//! Turns the player's actions into simulation intent, relative to the camera.

use bevy::{app::RunFixedMainLoopSystems, prelude::*};

use crate::{
    camera::{CameraMode, TacticalRig},
    input::Actions,
    sim::{MoveIntent, Player},
};

pub struct PlayerControlPlugin;

impl Plugin for PlayerControlPlugin {
    fn build(&self, app: &mut App) {
        // Just ahead of the fixed ticks, so they act on this frame's input.
        app.add_systems(
            RunFixedMainLoop,
            steer_player.in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
        );
    }
}

fn steer_player(
    actions: Res<Actions>,
    mode: Res<State<CameraMode>>,
    rig: Single<&TacticalRig>,
    mut intent: Single<&mut MoveIntent, With<Player>>,
) {
    // In the free camera the same keys fly the camera. The intent still has to
    // be written, or the player would keep walking after a switch.
    intent.0 = match mode.get() {
        CameraMode::Tactical => camera_relative(actions.movement, rig.yaw),
        CameraMode::Free => Vec2::ZERO,
    };
}

/// Converts right/forward input to world X/Z for a camera turned by `yaw`.
fn camera_relative(movement: Vec2, yaw: f32) -> Vec2 {
    let local = Vec3::new(movement.x, 0.0, -movement.y);
    (Quat::from_rotation_y(yaw) * local)
        .xz()
        .clamp_length_max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn forward_follows_the_camera() {
        let ahead = camera_relative(Vec2::Y, 0.0);
        assert!(ahead.abs_diff_eq(Vec2::new(0.0, -1.0), 1e-5), "{ahead}");

        let turned = camera_relative(Vec2::Y, FRAC_PI_2);
        assert!(turned.abs_diff_eq(Vec2::new(-1.0, 0.0), 1e-5), "{turned}");
    }

    #[test]
    fn diagonals_are_not_faster() {
        assert!(camera_relative(Vec2::ONE, 0.7).length() <= 1.0 + 1e-5);
    }
}
