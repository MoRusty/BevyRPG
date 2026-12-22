//! Which way a character stands and looks. The feet follow movement; the
//! upper body twists away from them towards whatever is being looked at.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;

use super::{Commitment, MoveIntent};

/// The way the feet and hips point, as a turn in radians about +Y. Zero is
/// along -Z, matching Bevy's forward.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Facing(pub f32);

impl Facing {
    /// Points along a non-zero world X/Z direction.
    pub fn towards(direction: Vec2) -> Self {
        Self((-direction.x).atan2(-direction.y))
    }

    /// The world X/Z direction being faced.
    pub fn direction(self) -> Vec2 {
        -Vec2::new(self.0.sin(), self.0.cos())
    }

    /// The facing to display between two ticks, going the short way round.
    pub fn interpolated(self, previous: PreviousFacing, alpha: f32) -> Quat {
        Quat::from_rotation_y(previous.0 + self.turned_since(previous) * alpha)
    }

    /// Radians turned during the last tick.
    pub fn turned_since(self, previous: PreviousFacing) -> f32 {
        short_turn(previous.0, self.0)
    }

    pub(super) fn turned_towards(self, target: f32, max_turn: f32) -> Self {
        Self(self.0 + short_turn(self.0, target).clamp(-max_turn, max_turn))
    }
}

/// `Facing` as it was one tick earlier.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct PreviousFacing(pub f32);

/// The world X/Z direction the character wants to look in, if any.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct LookIntent(pub Option<Vec2>);

/// How far the head is turned from `Facing`, in radians.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Twist(pub f32);

impl Twist {
    pub fn interpolated(self, previous: PreviousTwist, alpha: f32) -> f32 {
        previous.0.lerp(self.0, alpha)
    }
}

/// `Twist` as it was one tick earlier.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct PreviousTwist(pub f32);

/// What the feet are doing.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Footwork {
    #[default]
    Standing,
    /// Turning on the spot to catch up with the look direction.
    Pivoting,
    Forward,
    /// Walking one way while looking roughly the other.
    Backward,
}

/// How a character turns and looks. Angles are in radians.
#[derive(Component, Clone, Copy, Debug)]
pub struct Agility {
    /// Radians the body turns per second.
    pub turn_speed: f32,
    /// Higher values bring the head round sooner.
    pub look_smoothing: f32,
    pub max_twist: f32,
    /// Twist at which someone standing still starts to move their feet.
    pub pivot_at: f32,
    /// Twist at which they stop again.
    pub pivot_until: f32,
    /// Angle between travel and look at which walking turns to backing up.
    pub backward_at: f32,
    /// Angle at which backing up turns to walking again. Smaller than
    /// `backward_at` so the feet don't flicker between the two.
    pub forward_at: f32,
}

impl Default for Agility {
    fn default() -> Self {
        Self {
            turn_speed: 12.0,
            look_smoothing: 14.0,
            max_twist: 85_f32.to_radians(),
            pivot_at: 60_f32.to_radians(),
            pivot_until: 5_f32.to_radians(),
            backward_at: 105_f32.to_radians(),
            forward_at: 80_f32.to_radians(),
        }
    }
}

pub(super) fn orient(
    time: Res<Time>,
    mut characters: Query<(
        &mut Facing,
        &mut Twist,
        &mut Footwork,
        &MoveIntent,
        &LookIntent,
        &Agility,
        &Commitment,
    )>,
) {
    let dt = time.delta_secs();
    for (mut facing, mut twist, mut footwork, movement, look, agility, commitment) in
        &mut characters
    {
        let look = look
            .0
            .filter(|direction| *direction != Vec2::ZERO)
            .map(|direction| Facing::towards(direction).0);

        // A committed body squares up to its action and looks where it is going.
        let look = commitment.0.map_or(look, |drive| Some(drive.facing));

        let target = if let Some(drive) = commitment.0 {
            *footwork = Footwork::Standing;
            Some(drive.facing)
        } else if movement.0 != Vec2::ZERO {
            let travel = Facing::towards(movement.0).0;
            let limit = if *footwork == Footwork::Backward {
                agility.forward_at
            } else {
                agility.backward_at
            };
            if look.is_some_and(|look| short_turn(travel, look).abs() > limit) {
                *footwork = Footwork::Backward;
                Some(travel + PI)
            } else {
                *footwork = Footwork::Forward;
                Some(travel)
            }
        } else {
            let offset = look.map_or(0.0, |look| short_turn(facing.0, look).abs());
            let limit = if *footwork == Footwork::Pivoting {
                agility.pivot_until
            } else {
                agility.pivot_at
            };
            *footwork = if offset > limit {
                Footwork::Pivoting
            } else {
                Footwork::Standing
            };
            look.filter(|_| *footwork == Footwork::Pivoting)
        };

        let before = facing.0;
        if let Some(target) = target {
            let haste = commitment.0.map_or(1.0, |drive| drive.haste);
            *facing = facing.turned_towards(target, agility.turn_speed * haste * dt);
        }

        // Turning the feet doesn't move the head, so take that turn back out.
        let mut head = twist.0 - (facing.0 - before);
        let wanted = look.map_or(0.0, |look| short_turn(facing.0, look));
        head.smooth_nudge(
            &wanted.clamp(-agility.max_twist, agility.max_twist),
            agility.look_smoothing,
            dt,
        );
        twist.0 = head.clamp(-agility.max_twist, agility.max_twist);
    }
}

/// The signed turn from one angle to another, at most half a circle.
fn short_turn(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(TAU) - PI
}
