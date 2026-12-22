//! What the simulation looks like. Reads simulation state, never changes it.

mod character;
mod impact;
mod qi;
mod scenery;
mod trail;
mod waves;

use bevy::{light::GlobalAmbientLight, prelude::*};

use crate::sim::{Facing, Position, PreviousFacing, PreviousPosition};

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GlobalAmbientLight {
            brightness: 420.0,
            ..default()
        })
        .add_plugins((
            character::plugin,
            impact::plugin,
            qi::plugin,
            scenery::plugin,
            trail::plugin,
            waves::plugin,
        ))
        .add_systems(Startup, spawn_light)
        .add_systems(Update, (place_bodies, impact::shudder).chain());
    }
}

fn spawn_light(mut commands: Commands) {
    commands.spawn((
        Name::new("Sun"),
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(6.0, 12.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn place_bodies(
    fixed: Res<Time<Fixed>>,
    mut bodies: Query<(
        &Position,
        &PreviousPosition,
        &Facing,
        &PreviousFacing,
        &mut Transform,
    )>,
) {
    let alpha = fixed.overstep_fraction();
    for (position, previous_position, facing, previous_facing, mut transform) in &mut bodies {
        transform.translation = position.interpolated(*previous_position, alpha);
        transform.rotation = facing.interpolated(*previous_facing, alpha);
    }
}
