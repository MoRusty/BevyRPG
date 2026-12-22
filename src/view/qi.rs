//! How a beast shows that qi has got into it: burning eyes, and wisps that
//! rise off its body and thicken while it gathers itself to strike.

use bevy::{
    gltf::GltfMaterialName, light::NotShadowCaster, prelude::*,
    world_serialization::WorldInstanceReady,
};

use super::character::Owners;
use crate::sim::{Action, Joint, Pose, Species, Weapon};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_observer(possess)
        .add_systems(Update, (breathe, drift).chain());
}

#[derive(Resource)]
struct QiLook {
    mesh: Handle<Mesh>,
    wolf: Colours,
    bull: Colours,
}

struct Colours {
    eyes: Handle<StandardMaterial>,
    wisp: Handle<StandardMaterial>,
    light: Color,
    /// What the hide is darkened towards.
    hide: Color,
}

impl QiLook {
    fn of(&self, species: Species) -> Option<&Colours> {
        match species {
            Species::Human => None,
            Species::Wolf => Some(&self.wolf),
            Species::Bull => Some(&self.bull),
        }
    }
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut colours = |qi: LinearRgba, hide| Colours {
        eyes: materials.add(StandardMaterial {
            base_color: (qi * 1.7).with_alpha(1.0).into(),
            unlit: true,
            ..default()
        }),
        wisp: materials.add(StandardMaterial {
            base_color: qi.with_alpha(0.30).into(),
            unlit: true,
            alpha_mode: AlphaMode::Add,
            ..default()
        }),
        light: qi.into(),
        hide,
    };
    let wolf = colours(
        LinearRgba::rgb(0.25, 0.65, 1.0),
        Color::srgb(0.10, 0.14, 0.22),
    );
    let bull = colours(
        LinearRgba::rgb(1.0, 0.12, 0.05),
        Color::srgb(0.16, 0.05, 0.05),
    );
    commands.insert_resource(QiLook {
        mesh: meshes.add(Sphere::new(1.0).mesh().uv(10, 6)),
        wolf,
        bull,
    });
}

/// Seconds until the next wisp, and how many there have been.
#[derive(Component, Default)]
struct Breath {
    wait: f32,
    count: u32,
}

#[derive(Component)]
struct Glow;

fn possess(
    ready: On<WorldInstanceReady>,
    owners: Owners,
    children: Query<&Children>,
    look: Res<QiLook>,
    mut parts: Query<(&GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let model = ready.event().entity;
    let Some((beast, species)) = owners.of(model) else {
        return;
    };
    let Some(colours) = look.of(species) else {
        return;
    };
    for part in children.iter_descendants(model) {
        let Ok((name, mut material)) = parts.get_mut(part) else {
            continue;
        };
        if name.0.starts_with("Eye") {
            material.0 = colours.eyes.clone();
        } else if let Some(mut dark) = materials.get(&material.0).cloned() {
            dark.base_color = dark.base_color.mix(&colours.hide, 0.75);
            dark.perceptual_roughness = 0.85;
            material.0 = materials.add(dark);
        }
    }
    commands
        .entity(beast)
        .insert(Breath::default())
        .with_child((
            Name::new("Qi glow"),
            Glow,
            PointLight {
                color: colours.light,
                range: 5.0,
                ..default()
            },
            Transform::from_xyz(0.0, 1.5, -1.2),
        ));
}

/// Rises and fades.
#[derive(Component)]
struct Wisp {
    age: f32,
    size: f32,
    velocity: Vec3,
}

const LIFETIME: f32 = 0.9;

type Beast = (
    &'static Species,
    &'static Pose,
    &'static Action,
    Option<&'static Weapon>,
    &'static mut Breath,
    &'static Children,
);

fn breathe(
    time: Res<Time>,
    look: Res<QiLook>,
    mut beasts: Query<Beast>,
    mut glows: Query<&mut PointLight, With<Glow>>,
    mut commands: Commands,
) {
    /// Wisps each second: at rest, and while gathering for an attack.
    const CALM: f32 = 9.0;
    const GATHERING: f32 = 70.0;
    /// Where they come from.
    const SOURCES: [Joint; 7] = [
        Joint::Head,
        Joint::Hips,
        Joint::Neck,
        Joint::Chest,
        Joint::ShoulderL,
        Joint::Nose,
        Joint::ShoulderR,
    ];
    for (species, pose, action, weapon, mut breath, children) in &mut beasts {
        let Some(colours) = look.of(*species) else {
            continue;
        };
        let gathering = match (action, weapon) {
            (
                Action::Swinging {
                    attack, elapsed, ..
                },
                Some(weapon),
            ) => *elapsed < weapon.attack(*attack).strikes_at(),
            _ => false,
        };
        let dead = matches!(action, Action::Dead { .. });
        let brightness = match (dead, gathering) {
            (true, _) => 0.0,
            (_, true) => 260_000.0,
            _ => 45_000.0,
        };
        for &child in children {
            if let Ok(mut light) = glows.get_mut(child) {
                light
                    .intensity
                    .smooth_nudge(&brightness, 14.0, time.delta_secs());
            }
        }
        if dead {
            continue;
        }
        breath.wait -= time.delta_secs();
        while breath.wait <= 0.0 {
            breath.wait += 1.0 / if gathering { GATHERING } else { CALM };
            breath.count = breath.count.wrapping_add(1);
            let count = breath.count;
            // Golden-angle steps look random without needing to be.
            let around = Vec2::from_angle(count as f32 * 2.4);
            let from = pose.at(SOURCES[count as usize % SOURCES.len()], 1.0);
            let spread = if *species == Species::Bull {
                0.34
            } else {
                0.17
            };
            commands.spawn((
                Wisp {
                    age: 0.0,
                    size: 0.022 + 0.012 * around.x,
                    velocity: Vec3::new(around.y * 0.15, 0.75 + 0.25 * around.x, around.x * 0.15),
                },
                Mesh3d(look.mesh.clone()),
                MeshMaterial3d(colours.wisp.clone()),
                Transform::from_translation(from + Vec3::new(around.x, 0.3, around.y) * spread)
                    .with_scale(Vec3::ZERO),
                NotShadowCaster,
            ));
        }
    }
}

fn drift(
    time: Res<Time>,
    mut wisps: Query<(Entity, &mut Wisp, &mut Transform)>,
    mut commands: Commands,
) {
    for (entity, mut wisp, mut transform) in &mut wisps {
        wisp.age += time.delta_secs();
        if wisp.age > LIFETIME {
            commands.entity(entity).despawn();
            continue;
        }
        let through = wisp.age / LIFETIME;
        let size = wisp.size * (through * 6.0).min(1.0) * (1.0 - through);
        transform.scale = Vec3::new(size, size * 2.6, size);
        transform.translation += wisp.velocity * time.delta_secs();
    }
}
