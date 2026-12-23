//! What the simulation looks like. Reads simulation state, never changes it.

mod character;
mod cloth;
mod garb;
mod glow;
mod impact;
mod particles;
mod qi;
mod scenery;
mod swords;
mod techniques;
mod trail;
mod waves;

use bevy::{light::GlobalAmbientLight, prelude::*};

use crate::sim::{Facing, Position, PreviousFacing, PreviousPosition};

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.62, 0.74, 1.0),
            brightness: 330.0,
            ..default()
        })
        .add_plugins((
            (
                character::plugin,
                cloth::plugin,
                garb::plugin,
                scenery::plugin,
            ),
            (glow::plugin, particles::plugin, trail::plugin),
            (
                impact::plugin,
                qi::plugin,
                swords::plugin,
                techniques::plugin,
                waves::plugin,
            ),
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
            color: Color::srgb(1.0, 0.76, 0.54),
            illuminance: 5_200.0,
            ..default()
        },
        // Late in the day, so that qi has something to outshine.
        Transform::from_xyz(9.0, 8.5, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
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
