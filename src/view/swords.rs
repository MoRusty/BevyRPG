//! Swords of qi in flight, and the light they trail.

use bevy::{light::NotShadowCaster, prelude::*};

use super::{
    glow::{Hue, Kind, Painter, QiMaterial, Shapes},
    particles::Particles,
    trail::{Ribbon, RibbonLook},
};
use crate::sim::{FlyingSword, Stage};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_observer(show)
        .add_systems(Update, carry);
}

#[derive(Resource)]
struct SwordLook(Handle<QiMaterial>);

/// The light behind a sword, and whether it was seen hovering and flying.
#[derive(Component)]
struct Wake {
    ribbon: Entity,
    was: Stage,
}

fn prepare(mut commands: Commands, mut materials: ResMut<Assets<QiMaterial>>) {
    // Already grown: how far through its life says so.
    let material = QiMaterial::new(Kind::Body, Hue::JADE).with(0.5, 0.0, 0.8);
    commands.insert_resource(SwordLook(materials.add(material)));
}

fn show(
    added: On<Add<FlyingSword>>,
    swords: Query<&FlyingSword>,
    look: Res<SwordLook>,
    shapes: Res<Shapes>,
    ribbons: Res<RibbonLook>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let entity = added.event().entity;
    let Ok(sword) = swords.get(entity) else {
        return;
    };
    let ribbon = ribbons.spawn(
        Kind::Streak,
        Ribbon::new(Hue::JADE.glow, 0.30),
        &mut meshes,
        &mut commands,
    );
    commands.entity(entity).insert((
        Wake {
            ribbon,
            was: sword.stage,
        },
        Mesh3d(shapes.sword.clone()),
        MeshMaterial3d(look.0.clone()),
        Transform::from_translation(sword.middle).with_scale(Vec3::ZERO),
        NotShadowCaster,
    ));
}

fn carry(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    mut swords: Query<(&FlyingSword, &mut Wake, &mut Transform), Without<Camera3d>>,
    mut gone: RemovedComponents<FlyingSword>,
    mut ribbons: Query<(Entity, &mut Ribbon)>,
    mut painter: Painter,
    mut particles: Particles,
) {
    /// Seconds in which one takes shape.
    const FORMING: f32 = 0.35;
    let part = fixed.overstep_fraction();
    for (sword, mut wake, mut place) in &mut swords {
        let middle = sword.before.0.lerp(sword.middle, part);
        let way = sword.before.1.lerp(sword.way, part).normalize_or(Vec3::Y);
        let formed = ((sword.age - sword.index as f32 * 0.02) / FORMING).clamp(0.0, 1.0);
        let left = match sword.stage {
            Stage::Spent(seconds) => 1.0 - (seconds / FlyingSword::LINGER).powi(3),
            _ => 1.0,
        };
        // A little larger than life while it forms.
        let swell = formed * (1.0 + 0.5 * (1.0 - formed)) * left;
        *place = Transform::from_translation(middle)
            .with_rotation(Quat::from_rotation_arc(Vec3::Z, way))
            .with_scale(Vec3::new(1.25, 1.25, FlyingSword::LENGTH) * swell);
        if sword.stage == Stage::Flying
            && time.delta_secs() > 0.0
            && let Ok((_, mut ribbon)) = ribbons.get_mut(wake.ribbon)
        {
            let side = way.cross(Vec3::Y).normalize_or(Vec3::X) * 0.09;
            ribbon.add(middle - side, middle + side, 0.0, 0.8);
        }
        if wake.was != sword.stage {
            match sword.stage {
                Stage::Flying => painter.shock(middle, Hue::JADE, 0.9, 0.5),
                Stage::Spent(_) if !matches!(wake.was, Stage::Spent(_)) => {
                    particles.sparks(middle, -way, 5.0, 14.0, Hue::JADE);
                    painter.flare(middle, Hue::JADE, 0.9, 0.18);
                }
                _ => {}
            }
            wake.was = sword.stage;
        }
    }
    // Whatever is left of a wake fades by itself.
    if gone.read().count() > 0 {
        let wanted: Vec<_> = swords.iter().map(|(_, wake, _)| wake.ribbon).collect();
        for (entity, mut ribbon) in &mut ribbons {
            if ribbon.is_wake() && !wanted.contains(&entity) {
                ribbon.done = true;
            }
        }
    }
}
