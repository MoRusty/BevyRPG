//! Game state and rules, stepped at a fixed rate. Knows nothing about
//! rendering, cameras or input devices.
//!
//! Avian's own `Position` marks the centre of a collider. Everything outside
//! this module uses ours, which is at the feet.

mod collision;
mod combat;
mod contact;
mod hunting;
mod level;
mod motion;
mod movement;
mod orientation;
mod poses;
mod qi;
mod recoil;
mod sparring;
mod species;
mod stance;
mod swords;
mod waves;
mod weapon;

use avian3d::{PhysicsPlugins, physics_transform::PhysicsTransformConfig};
use bevy::prelude::*;

pub use collision::{Footing, GroundRules};
pub use combat::{
    Action, ActionIntent, CombatRules, Commitment, Dodge, Drive, DuckIntent, Evaded, Flow, Health,
    Hit, HitPause, Loaded, Move, Parried, Realm, Revives, Stagger, Stamina, Step, Tempo,
};
pub use contact::Part;
pub use hunting::{Habit, Hunter, bat, bull, dragon, spider, wolf};
pub use level::{Level, Prop, PropKind, Shape, Solid};
pub use motion::{
    Crouch, GAITS, GaitSettings, LAYERS, Motion, Play, Pose, PreviousMotion, bent_knee,
};
pub use movement::{
    Body, Handling, MoveIntent, MoveSpeed, Position, PreviousPosition, Trunk, Velocity,
};
pub use orientation::{
    Agility, Facing, Footwork, LookIntent, PreviousFacing, PreviousTwist, Twist,
};
pub use poses::{Clip, Joint, Library, Moves};
pub use qi::{Broken, Evasion, Opening, Posture, Qi, Slipped};
pub use recoil::Recoil;
pub use sparring::{Phrase, Sparring};
pub use species::{Anatomy, Limb, Species};
pub use stance::{Stance, Tread};
pub use swords::{FlyingSword, Stage, Volley};
pub use waves::{Flying, Wave, WaveKind};
pub use weapon::{Attack, Cut, Edge, Force, Parry, Weapon};

pub const SIM_HZ: f64 = 60.0;

pub struct SimPlugin;

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        // Part of the program, so it can only be wrong if the build is.
        let library = Library::baked().expect("baked poses are readable");
        app.insert_resource(library);
        app.add_plugins(PhysicsPlugins::default())
            // `Transform` belongs to the view, so physics must not touch it.
            .insert_resource(PhysicsTransformConfig {
                propagate_before_physics: false,
                transform_to_position: false,
                position_to_transform: false,
                transform_to_collider_scale: false,
            })
            .insert_resource(Time::<Fixed>::from_hz(SIM_HZ))
            .init_resource::<Level>()
            .init_resource::<GroundRules>()
            .init_resource::<CombatRules>()
            .init_resource::<Tread>()
            .init_resource::<combat::Blows>()
            .add_message::<Hit>()
            .add_message::<Parried>()
            .add_message::<Broken>()
            .add_message::<Slipped>()
            .add_message::<Evaded>()
            .add_observer(collision::embody)
            .add_systems(Startup, level::spawn_level)
            .add_systems(
                FixedUpdate,
                (
                    movement::remember_pose,
                    (
                        watch_player,
                        sparring::take_offence,
                        sparring::spar,
                        hunting::turn_on_attacker,
                        hunting::hunt,
                    )
                        .chain(),
                    (qi::settle, qi::seek_openings, combat::advance).chain(),
                    orientation::orient,
                    motion::duck,
                    movement::accelerate,
                    collision::move_bodies,
                    collision::place_colliders,
                    recoil::swing_back,
                    motion::animate,
                    motion::pose,
                    (
                        (waves::throw, swords::call),
                        combat::strike,
                        waves::sweep,
                        swords::fly,
                        combat::land,
                        qi::slip,
                        qi::reward_slips,
                    )
                        .chain(),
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
    Species,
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
    Realm,
    Stamina,
    Action,
    ActionIntent,
    DuckIntent,
    Crouch,
    Motion,
    PreviousMotion,
    Pose,
    Stance,
    Recoil,
    Tempo,
    Dodge,
    Flow,
    HitPause,
    Loaded,
    Commitment,
    Qi,
    Posture,
    Opening,
    Evasion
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
