use bevy::prelude::*;

use super::Platform;

/// Where the character's feet are. This is the authoritative position.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Position(pub Vec3);

impl Position {
    /// The position to display between two ticks. `alpha` is the fraction of
    /// a tick that has elapsed since the last one.
    pub fn interpolated(self, previous: PreviousPosition, alpha: f32) -> Vec3 {
        previous.0.lerp(self.0, alpha)
    }
}

/// `Position` as it was one tick earlier.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct PreviousPosition(pub Vec3);

/// Desired movement on the ground as world X and Z. Lengths above 1 are
/// treated as 1; shorter lengths move proportionally slower.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct MoveIntent(pub Vec2);

/// Top speed in metres per second.
#[derive(Component, Clone, Copy, Debug)]
pub struct MoveSpeed(pub f32);

impl Default for MoveSpeed {
    fn default() -> Self {
        Self(5.0)
    }
}

/// The character's upright capsule, in metres.
#[derive(Component, Clone, Copy, Debug)]
pub struct Body {
    pub radius: f32,
    /// Full height, including the rounded ends.
    pub height: f32,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            radius: 0.4,
            height: 1.8,
        }
    }
}

pub(super) fn remember_position(mut bodies: Query<(&Position, &mut PreviousPosition)>) {
    for (position, mut previous) in &mut bodies {
        previous.0 = position.0;
    }
}

pub(super) fn apply_movement(
    time: Res<Time>,
    platform: Res<Platform>,
    mut movers: Query<(&mut Position, &MoveIntent, &MoveSpeed, &Body)>,
) {
    for (mut position, intent, speed, body) in &mut movers {
        let step = intent.0.clamp_length_max(1.0) * speed.0 * time.delta_secs();
        // Keep the whole capsule on the platform, not just its centre.
        let limit = (platform.half_extents - body.radius).max(Vec2::ZERO);
        let ground = (position.0.xz() + step).clamp(-limit, limit);
        position.0.x = ground.x;
        position.0.z = ground.y;
    }
}
