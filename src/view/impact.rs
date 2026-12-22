//! A burst of sparks where a blow lands.

use bevy::prelude::*;

use crate::sim::Hit;

const SPARKS: u32 = 9;
const LIFETIME: f32 = 0.22;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_systems(Update, (burst, fly).chain());
}

#[derive(Resource)]
struct SparkLook {
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
}

#[derive(Component)]
struct Spark {
    velocity: Vec3,
    age: f32,
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(SparkLook {
        mesh: meshes.add(Sphere::new(0.035)),
        material: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.85, 0.45),
            unlit: true,
            ..default()
        }),
    });
}

fn burst(mut hits: MessageReader<Hit>, look: Res<SparkLook>, mut commands: Commands) {
    for hit in hits.read() {
        for spark in 0..SPARKS {
            // Golden-angle steps spread any number of sparks evenly.
            let around = Vec2::from_angle(spark as f32 * 2.4);
            let rise = spark as f32 / SPARKS as f32 * 2.0 - 0.6;
            commands.spawn((
                Spark {
                    velocity: Vec3::new(around.x, rise, around.y) * 3.5,
                    age: 0.0,
                },
                Mesh3d(look.mesh.clone()),
                MeshMaterial3d(look.material.clone()),
                Transform::from_translation(hit.point),
            ));
        }
    }
}

fn fly(
    time: Res<Time>,
    mut sparks: Query<(Entity, &mut Spark, &mut Transform)>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (entity, mut spark, mut transform) in &mut sparks {
        spark.age += dt;
        if spark.age > LIFETIME {
            commands.entity(entity).despawn();
            continue;
        }
        spark.velocity.y -= 9.0 * dt;
        transform.translation += spark.velocity * dt;
        transform.scale = Vec3::splat(1.0 - spark.age / LIFETIME);
    }
}
