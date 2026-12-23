use bevy::prelude::*;

use super::{Commitment, Crouch, Facing, Footwork, PreviousFacing, PreviousTwist, Twist};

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

/// Actual movement on the ground, as world X and Z in metres per second.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Velocity(pub Vec2);

/// Top speed in metres per second.
#[derive(Component, Clone, Copy, Debug)]
pub struct MoveSpeed(pub f32);

impl Default for MoveSpeed {
    fn default() -> Self {
        Self(5.0)
    }
}

/// How heavy the character feels to move.
#[derive(Component, Clone, Copy, Debug)]
pub struct Handling {
    /// Metres per second gained each second.
    pub acceleration: f32,
    /// Metres per second lost each second when stopping or reversing.
    pub braking: f32,
    /// Fraction of top speed when walking backwards.
    pub backward_speed: f32,
    /// Fraction of top speed when fully ducked.
    pub crouched_speed: f32,
    /// Metres per second gained or lost each second when an action such as a
    /// lunge takes over.
    pub commitment: f32,
}

impl Default for Handling {
    fn default() -> Self {
        Self {
            acceleration: 25.0,
            braking: 35.0,
            backward_speed: 0.6,
            crouched_speed: 0.32,
            commitment: 80.0,
        }
    }
}

/// The character's upright capsule, in metres.
#[derive(Component, Clone, Copy, Debug)]
pub struct Body {
    pub radius: f32,
    /// Full height, including the rounded ends.
    pub height: f32,
    /// What a four-legged body has besides.
    pub trunk: Option<Trunk>,
}

/// A capsule lying along a body, in metres.
#[derive(Clone, Copy, Debug)]
pub struct Trunk {
    pub radius: f32,
    /// How high its middle is above the feet.
    pub height: f32,
    /// How far it reaches in front of the feet and behind them.
    pub front: f32,
    pub back: f32,
}

impl Body {
    /// The middle of a body whose feet are at `position`.
    pub fn centre(&self, position: Position) -> Vec3 {
        position.0 + Vec3::Y * self.height / 2.0
    }
}

impl Default for Body {
    fn default() -> Self {
        Self {
            radius: 0.4,
            height: 1.8,
            trunk: None,
        }
    }
}

pub(super) fn remember_pose(
    mut bodies: Query<(
        &Position,
        &Facing,
        &Twist,
        &mut PreviousPosition,
        &mut PreviousFacing,
        &mut PreviousTwist,
    )>,
) {
    for (position, facing, twist, mut previous_position, mut previous_facing, mut previous_twist) in
        &mut bodies
    {
        previous_position.0 = position.0;
        previous_facing.0 = facing.0;
        previous_twist.0 = twist.0;
    }
}

pub(super) fn accelerate(
    time: Res<Time>,
    mut movers: Query<(
        &mut Velocity,
        &MoveIntent,
        &MoveSpeed,
        &Handling,
        &Footwork,
        &Commitment,
        &Crouch,
    )>,
) {
    for (mut velocity, intent, speed, handling, footwork, commitment, crouch) in &mut movers {
        if let Some(drive) = commitment.0 {
            velocity.0 = velocity.0.move_towards(
                drive.velocity,
                handling.commitment * drive.haste * time.delta_secs(),
            );
            continue;
        }
        let top_speed = match footwork {
            Footwork::Backward => speed.0 * handling.backward_speed,
            _ => speed.0,
        } * 1.0_f32.lerp(handling.crouched_speed, crouch.0);
        let wanted = intent.0.clamp_length_max(1.0) * top_speed;
        let slowing = wanted == Vec2::ZERO || wanted.dot(velocity.0) < 0.0;
        let rate = if slowing {
            handling.braking
        } else {
            handling.acceleration
        };
        velocity.0 = velocity.0.move_towards(wanted, rate * time.delta_secs());
    }
}
