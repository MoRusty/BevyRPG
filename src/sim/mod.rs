//! Game state and rules, stepped at a fixed rate. Knows nothing about
//! rendering, cameras or input devices.
//!
//! Avian's own `Position` marks the centre of a collider. Everything outside
//! this module uses ours, which is at the feet.

mod collision;
mod combat;
mod level;
mod movement;
mod orientation;

use avian3d::{PhysicsPlugins, physics_transform::PhysicsTransformConfig};
use bevy::prelude::*;

pub use collision::{Footing, GroundRules};
pub use combat::{
    Action, AttackIntent, CombatRules, Commitment, Drive, Health, Hit, HitPause, Revives, Stamina,
    Weapon,
};
pub use level::{Level, Platform, Shape, Solid};
pub use movement::{Body, Handling, MoveIntent, MoveSpeed, Position, PreviousPosition, Velocity};
pub use orientation::{
    Agility, Facing, Footwork, LookIntent, PreviousFacing, PreviousTwist, Twist,
};

pub const SIM_HZ: f64 = 60.0;

pub struct SimPlugin;

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(PhysicsPlugins::default())
            // `Transform` belongs to the view, so physics must not touch it.
            .insert_resource(PhysicsTransformConfig {
                propagate_before_physics: false,
                transform_to_position: false,
                position_to_transform: false,
                transform_to_collider_scale: false,
            })
            .insert_resource(Time::<Fixed>::from_hz(SIM_HZ))
            .init_resource::<Platform>()
            .init_resource::<Level>()
            .init_resource::<GroundRules>()
            .init_resource::<CombatRules>()
            .add_message::<Hit>()
            .add_observer(collision::embody)
            .add_systems(Startup, level::spawn_level)
            .add_systems(
                FixedUpdate,
                (
                    movement::remember_pose,
                    watch_player,
                    combat::advance,
                    orientation::orient,
                    movement::accelerate,
                    collision::move_bodies,
                    collision::place_colliders,
                    combat::strike,
                    combat::settle_corpses,
                    combat::revive,
                )
                    .chain(),
            );
    }
}

/// Anyone with a body who can move and look around.
#[derive(Component, Default)]
#[require(
    Position,
    PreviousPosition,
    Facing,
    PreviousFacing,
    LookIntent,
    Twist,
    PreviousTwist,
    Footwork,
    Agility,
    MoveIntent,
    Velocity,
    MoveSpeed,
    Handling,
    Body,
    Footing,
    Health,
    Stamina,
    Action,
    AttackIntent,
    HitPause,
    Commitment
)]
pub struct Character;

/// The character the person at the keyboard controls.
#[derive(Component, Default)]
#[require(Character)]
pub struct Player;

/// Stands around and watches the player go by.
#[derive(Component, Clone, Copy, Debug)]
#[require(Character)]
pub struct Bystander {
    /// Metres within which the player is worth looking at.
    pub notice_range: f32,
}

impl Default for Bystander {
    fn default() -> Self {
        Self { notice_range: 7.0 }
    }
}

fn watch_player(
    player: Single<&Position, With<Player>>,
    mut bystanders: Query<(&Bystander, &Position, &mut LookIntent), Without<Player>>,
) {
    for (bystander, position, mut look) in &mut bystanders {
        let offset = (player.0 - position.0).xz();
        look.0 = (offset.length() < bystander.notice_range)
            .then(|| offset.try_normalize())
            .flatten();
    }
}
