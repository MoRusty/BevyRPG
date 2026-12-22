//! What a blow looks like where it lands: sparks thrown along the cut, dust
//! under a heavy one, and a victim shuddering while the blow hangs.

use bevy::{light::NotShadowCaster, prelude::*};

use crate::sim::{Action, Hit, HitPause, Parried, Position};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_systems(Update, (burst, fly).chain());
}

#[derive(Resource)]
struct SparkLook {
    mesh: Handle<Mesh>,
    hit: Handle<StandardMaterial>,
    parry: Handle<StandardMaterial>,
    dust: Handle<StandardMaterial>,
}

/// A flying speck: stretched along its flight if it is a spark, a swelling
/// puff if it is dust.
#[derive(Component)]
struct Speck {
    velocity: Vec3,
    age: f32,
    lifetime: f32,
    size: f32,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Spark,
    Dust,
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut glow = |base_color| {
        materials.add(StandardMaterial {
            base_color,
            unlit: true,
            ..default()
        })
    };
    let (hit, parry) = (
        glow(Color::linear_rgb(9.0, 4.0, 1.0)),
        glow(Color::linear_rgb(4.0, 6.5, 9.0)),
    );
    commands.insert_resource(SparkLook {
        mesh: meshes.add(Sphere::new(1.0)),
        hit,
        parry,
        dust: materials.add(StandardMaterial {
            base_color: Color::srgba(0.75, 0.75, 0.70, 0.16),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
    });
}

fn burst(
    mut hits: MessageReader<Hit>,
    mut parries: MessageReader<Parried>,
    positions: Query<&Position>,
    look: Res<SparkLook>,
    mut commands: Commands,
) {
    /// The weight from which a blow raises dust.
    const HEAVY: f32 = 0.9;
    let mut throw = |point: Vec3,
                     count: usize,
                     material: &Handle<StandardMaterial>,
                     speck: &dyn Fn(Vec3) -> Speck| {
        for index in 0..count {
            // Golden-angle steps spread any number of specks evenly.
            let up = 1.0 - (index as f32 + 0.5) / count as f32 * 2.0;
            let around = Vec2::from_angle(index as f32 * 2.4) * (1.0 - up * up).sqrt();
            commands.spawn((
                speck(Vec3::new(around.x, up, around.y)),
                Mesh3d(look.mesh.clone()),
                MeshMaterial3d(material.clone()),
                Transform::from_translation(point).with_scale(Vec3::ZERO),
                NotShadowCaster,
            ));
        }
    };
    for hit in hits.read() {
        let weight = hit.weight;
        let sparks = (10.0 + 22.0 * weight) as usize;
        throw(hit.point, sparks, &look.hit, &|way| Speck {
            // Mostly onwards, the way the blade was going.
            velocity: (hit.direction * 1.6 + way) * (2.5 + 4.0 * weight),
            age: 0.0,
            lifetime: 0.16 + 0.14 * weight,
            size: 0.005 + 0.004 * weight,
            kind: Kind::Spark,
        });
        if weight > HEAVY
            && let Ok(feet) = positions.get(hit.target)
        {
            throw(feet.0 + Vec3::Y * 0.05, 16, &look.dust, &|way| Speck {
                velocity: Vec3::new(way.x, 0.12, way.z).normalize_or(Vec3::Y) * 3.0,
                age: 0.0,
                lifetime: 0.55,
                size: 0.16,
                kind: Kind::Dust,
            });
        }
    }
    for parry in parries.read() {
        throw(parry.point, 34, &look.parry, &|way| Speck {
            velocity: (way + Vec3::Y * 0.3) * 6.5,
            age: 0.0,
            lifetime: 0.26,
            size: 0.008,
            kind: Kind::Spark,
        });
    }
}

fn fly(
    time: Res<Time>,
    mut specks: Query<(Entity, &mut Speck, &mut Transform)>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (entity, mut speck, mut transform) in &mut specks {
        speck.age += dt;
        if speck.age > speck.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        let left = 1.0 - speck.age / speck.lifetime;
        match speck.kind {
            Kind::Spark => {
                speck.velocity.y -= 9.0 * dt;
                // Skips off the floor.
                if transform.translation.y < 0.02 {
                    speck.velocity.y = speck.velocity.y.abs() * 0.5;
                }
                let speed = speck.velocity.length();
                let long = speck.size + speed * 0.016 * left;
                transform.scale = Vec3::new(speck.size * left, speck.size * left, long);
                if let Ok(way) = Dir3::new(speck.velocity) {
                    transform.rotation = Quat::from_rotation_arc(Vec3::Z, *way);
                }
            }
            Kind::Dust => {
                // The air stops it.
                speck.velocity *= (-6.0 * dt).exp();
                // Swells, then thins out.
                let size = speck.size * (1.5 - left * 0.8) * (left * 3.0).min(1.0);
                transform.scale = Vec3::new(size, size * 0.6, size);
            }
        }
        transform.translation += speck.velocity * dt;
    }
}

/// Shakes a victim in place for as long as the blow hangs. Runs after bodies
/// have been placed.
pub(super) fn shudder(time: Res<Time>, mut victims: Query<(&HitPause, &Action, &mut Transform)>) {
    /// Metres either way, and radians per second.
    const REACH: f32 = 0.022;
    const RATE: f32 = 190.0;
    for (pause, action, mut transform) in &mut victims {
        if let Action::Staggered { push, .. } | Action::Dead { push, .. } = action
            && pause.frozen()
        {
            let way = push.normalize_or_zero();
            let shift = REACH * (time.elapsed_secs() * RATE).sin();
            transform.translation += Vec3::new(way.x, 0.0, way.y) * shift;
        }
    }
}
