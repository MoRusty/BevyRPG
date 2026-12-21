//! Game state and rules, stepped at a fixed rate. Knows nothing about
//! rendering, cameras or input devices.

mod movement;

use bevy::prelude::*;

pub use movement::{Body, MoveIntent, MoveSpeed, Position, PreviousPosition};

pub const SIM_HZ: f64 = 60.0;

pub struct SimPlugin;

impl Plugin for SimPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Time::<Fixed>::from_hz(SIM_HZ))
            .init_resource::<Platform>()
            .add_systems(Startup, spawn_player)
            .add_systems(
                FixedUpdate,
                (movement::remember_position, movement::apply_movement).chain(),
            );
    }
}

/// The walkable floor: a rectangle centred on the origin with its surface at `y = 0`.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Platform {
    /// Half the size along X and Z.
    pub half_extents: Vec2,
}

impl Default for Platform {
    fn default() -> Self {
        Self {
            half_extents: Vec2::splat(12.0),
        }
    }
}

#[derive(Component, Default)]
#[require(Position, PreviousPosition, MoveIntent, MoveSpeed, Body)]
pub struct Player;

fn spawn_player(mut commands: Commands) {
    commands.spawn((Player, Name::new("Player")));
}
