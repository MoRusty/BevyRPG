//! Turns the player's actions into simulation intent, relative to the camera.

use bevy::{app::RunFixedMainLoopSystems, prelude::*};

use crate::{
    camera::{CameraMode, TacticalRig},
    input::Actions,
    sim::{
        Action, ActionIntent, DuckIntent, Loaded, LookIntent, Move, MoveIntent, Player, Position,
        Weapon,
    },
};

pub struct PlayerControlPlugin;

impl Plugin for PlayerControlPlugin {
    fn build(&self, app: &mut App) {
        // Just ahead of the fixed ticks, so they act on this frame's input.
        app.init_resource::<ControlSettings>().add_systems(
            RunFixedMainLoop,
            (steer_player, aim_look, queue_move)
                .in_set(RunFixedMainLoopSystems::BeforeFixedMainLoop),
        );
    }
}

#[derive(Resource, Clone, Debug)]
pub struct ControlSettings {
    /// Fraction of full speed while the walk key is held.
    pub walk_speed: f32,
    /// Metres around the player where the cursor is too close to aim with.
    pub look_dead_zone: f32,
    /// Seconds a move pressed too early is remembered for.
    pub move_buffer: f32,
    /// The same for getting out of the way, which must never go missing.
    pub defence_buffer: f32,
}

impl Default for ControlSettings {
    fn default() -> Self {
        Self {
            walk_speed: 0.3,
            look_dead_zone: 0.5,
            move_buffer: 0.3,
            defence_buffer: 0.6,
        }
    }
}

fn steer_player(
    settings: Res<ControlSettings>,
    actions: Res<Actions>,
    mode: Res<State<CameraMode>>,
    rig: Single<&TacticalRig>,
    mut intent: Single<&mut MoveIntent, With<Player>>,
) {
    // In the free camera the same keys fly the camera. The intent still has to
    // be written, or the player would keep walking after a switch.
    intent.0 = match mode.get() {
        CameraMode::Tactical => {
            let pace = if actions.walk {
                settings.walk_speed
            } else {
                1.0
            };
            camera_relative(actions.movement, rig.yaw) * pace
        }
        CameraMode::Free => Vec2::ZERO,
    };
}

/// Looks at the spot on the ground under the cursor. The last direction is
/// kept while the cursor is outside the window or on top of the player.
fn aim_look(
    settings: Res<ControlSettings>,
    actions: Res<Actions>,
    mode: Res<State<CameraMode>>,
    camera: Single<(&Camera, &GlobalTransform), With<TacticalRig>>,
    player: Single<(&Position, &mut LookIntent), With<Player>>,
) {
    let (position, mut look) = player.into_inner();
    if *mode.get() == CameraMode::Free {
        look.0 = None;
        return;
    }
    let (camera, camera_transform) = *camera;
    let Some(ray) = actions
        .cursor
        .and_then(|cursor| camera.viewport_to_world(camera_transform, cursor).ok())
    else {
        return;
    };
    let Some(distance) = ray.intersect_plane(position.0, InfinitePlane3d::new(Vec3::Y)) else {
        return;
    };
    let offset = (ray.get_point(distance) - position.0).xz();
    if offset.length() > settings.look_dead_zone {
        look.0 = Some(offset.normalize());
    }
}

fn queue_move(
    settings: Res<ControlSettings>,
    actions: Res<Actions>,
    mode: Res<State<CameraMode>>,
    player: Single<(&mut ActionIntent, &mut Loaded, &mut DuckIntent, &Action), With<Player>>,
) {
    let (mut intent, mut loaded, mut duck, action) = player.into_inner();
    duck.0 = actions.duck && *mode.get() == CameraMode::Tactical;
    if *mode.get() == CameraMode::Free {
        return;
    }
    // Staying alive comes first when several are pressed at once.
    let pending = intent.wanted();
    // One press steps aside. Another, or one while ducking, goes all the way.
    let dodge = if duck.0
        || matches!(action, Action::Stepping { .. })
        || matches!(pending, Some(Move::Step | Move::Dodge))
    {
        Move::Dodge
    } else {
        Move::Step
    };
    let pressed = [
        (actions.dodge, dodge),
        (actions.jump, Move::Jump),
        (actions.parry, Move::Parry),
        (actions.techniques[0], Move::Slash(Weapon::TIDE)),
        (actions.techniques[1], Move::Slash(Weapon::LOTUS)),
        (actions.techniques[2], Move::Slash(Weapon::HEAVEN)),
        (actions.techniques[3], Move::Slash(Weapon::MYRIAD)),
        (actions.stab, Move::Slash(Weapon::STAB)),
        (actions.leap, Move::Slash(Weapon::LEAP)),
        (actions.wave, Move::Slash(Weapon::WAVE)),
    ];
    if let Some((_, wanted)) = pressed.into_iter().find(|(pressed, _)| *pressed) {
        if wanted.is_defence() {
            // Getting out of the way comes before anything that was lined up.
            loaded.clear();
            *intent = ActionIntent::new(wanted, settings.defence_buffer);
        } else if !pending.is_some_and(Move::is_defence) {
            *intent = ActionIntent::new(wanted, settings.move_buffer);
        }
    }
    // Cuts are lined up rather than begun: each follows when the body is ready.
    if actions.attack {
        loaded.push(Move::Attack);
    }
    if actions.heavy {
        loaded.push(Move::Heavy);
    }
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
