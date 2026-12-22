//! The ground, the buildings and the trees. Whatever comes between the camera
//! and the player turns see-through.

use std::collections::HashMap;

use bevy::{
    asset::RenderAssetUsages,
    mesh::{Indices, PrimitiveTopology},
    pbr::{DistanceFog, FogFalloff},
    prelude::*,
    world_serialization::WorldInstanceReady,
};

use crate::sim::{Level, Player, Prop, PropKind, Shape, Solid};

const SKY: Color = Color::srgb(0.44, 0.53, 0.58);

pub(super) fn plugin(app: &mut App) {
    app.insert_resource(ClearColor(SKY))
        .init_resource::<Faded>()
        .add_observer(add_fog)
        .add_observer(draw_solid)
        .add_observer(draw_prop)
        .add_observer(collect_parts)
        .add_systems(Startup, lay_ground)
        .add_systems(Update, clear_view.after(super::place_bodies));
}

fn add_fog(added: On<Add<Camera3d>>, mut commands: Commands) {
    commands.entity(added.event().entity).insert(DistanceFog {
        color: SKY,
        falloff: FogFalloff::Linear {
            start: 34.0,
            end: 85.0,
        },
        ..default()
    });
}

/// A grid coloured by what is underfoot: grass, trodden earth, or ground
/// scorched by a dragon.
fn lay_ground(
    mut commands: Commands,
    level: Res<Level>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    /// Metres between corners, at most.
    const STEP: f32 = 0.5;
    let half = level.half_extents;
    let cells = (half * 2.0 / STEP).ceil().as_uvec2();
    let lair = level
        .lairs
        .iter()
        .find(|(species, _)| *species == crate::sim::Species::Dragon)
        .map(|(_, place)| place.xz());

    let mut positions = Vec::new();
    let mut colours = Vec::new();
    for row in 0..=cells.y {
        for column in 0..=cells.x {
            let share = UVec2::new(column, row).as_vec2() / cells.as_vec2();
            let place = (share * 2.0 - 1.0) * half;
            positions.push([place.x, 0.0, place.y]);
            colours.push(underfoot(&level, lair, place).to_f32_array());
        }
    }
    let width = cells.x + 1;
    let corners = (0..cells.y).flat_map(|row| {
        (0..cells.x).flat_map(move |column| {
            let from = row * width + column;
            let below = from + width;
            [from, below, from + 1, from + 1, below, below + 1]
        })
    });
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    let mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(corners.collect()));
    commands.spawn((
        Name::new("Ground"),
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(StandardMaterial {
            perceptual_roughness: 0.95,
            reflectance: 0.1,
            ..default()
        })),
    ));
}

fn underfoot(level: &Level, lair: Option<Vec2>, place: Vec2) -> LinearRgba {
    let noise = patches(place * 0.22) * 0.6 + patches(place * 0.9 + 31.0) * 0.4;
    let speck = patches(place * 2.0 + 7.0);
    let grass =
        LinearRgba::rgb(0.075, 0.125, 0.045).mix(&LinearRgba::rgb(0.125, 0.155, 0.060), noise);
    let earth =
        LinearRgba::rgb(0.200, 0.135, 0.075).mix(&LinearRgba::rgb(0.270, 0.195, 0.115), noise);
    let ash =
        LinearRgba::rgb(0.045, 0.038, 0.035).mix(&LinearRgba::rgb(0.095, 0.075, 0.062), noise);
    let within = |distance: f32, from: f32, to: f32| {
        1.0 - ((distance + (noise - 0.5) * 2.0 - from) / (to - from)).clamp(0.0, 1.0)
    };
    let mut trodden = within(level.off_road(place), 1.2, 2.6);
    if level.is_haven(Vec3::new(place.x, 0.0, place.y)) {
        trodden = trodden.max(0.55 * noise.powf(0.7) + 0.15);
    }
    let burnt = lair.map_or(0.0, |lair| within(lair.distance(place), 12.0, 18.0));
    let ground = grass.mix(&earth, trodden).mix(&ash, burnt);
    (ground * (0.85 + 0.3 * speck)).with_alpha(1.0)
}

/// Smooth random patches about a metre across, from 0 to 1.
fn patches(place: Vec2) -> f32 {
    let corner = place.floor();
    let within = place - corner;
    let eased = within * within * (3.0 - 2.0 * within);
    let at = |x: f32, y: f32| {
        let mixed = (corner + Vec2::new(x, y)).dot(Vec2::new(127.1, 311.7));
        (mixed.sin() * 43758.55).rem_euclid(1.0)
    };
    let near = at(0.0, 0.0).lerp(at(1.0, 0.0), eased.x);
    let far = at(0.0, 1.0).lerp(at(1.0, 1.0), eased.x);
    near.lerp(far, eased.y)
}

fn draw_solid(
    added: On<Add<Solid>>,
    solids: Query<&Solid>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let entity = added.event().entity;
    let Ok(solid) = solids.get(entity) else {
        return;
    };
    let half = solid.size / 2.0;
    let mesh = match solid.shape {
        Shape::Block => meshes.add(Cuboid::from_size(solid.size)),
        Shape::Pillar => meshes.add(Cylinder::new(half.x, solid.size.y)),
        Shape::Boulder => meshes.add(hull(&solid.boulder().collect::<Vec<_>>())),
        Shape::Ramp => meshes.add(Extrusion::new(
            Triangle2d::new(
                Vec2::new(-half.x, -half.y),
                Vec2::new(half.x, -half.y),
                Vec2::new(half.x, half.y),
            ),
            solid.size.z,
        )),
    };
    commands.entity(entity).insert((
        Mesh3d(mesh),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.36, 0.37, 0.38),
            perceptual_roughness: 0.95,
            ..default()
        })),
        Transform::from_translation(solid.centre).with_rotation(solid.rotation()),
    ));
}

/// Flat faces around a handful of points.
fn hull(points: &[Vec3]) -> Mesh {
    let mut corners = Vec::new();
    for (index, &a) in points.iter().enumerate() {
        for (offset, &b) in points[index + 1..].iter().enumerate() {
            for &c in &points[index + offset + 2..] {
                let out = (b - a).cross(c - a).normalize_or_zero();
                if out == Vec3::ZERO {
                    continue;
                }
                // A face has everything else on one side of it.
                let beyond = |way: Vec3| points.iter().all(|&p| (p - a).dot(way) < 1e-4);
                if beyond(out) {
                    corners.extend([a, b, c]);
                } else if beyond(-out) {
                    corners.extend([a, c, b]);
                }
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
    .with_computed_flat_normals()
}

/// The model for each thing. To use your own, change the file named here.
fn model(kind: PropKind) -> String {
    let name = match kind {
        PropKind::Gate => "gate",
        PropKind::Wall => "wall",
        PropKind::House => "house",
        PropKind::Hut => "hut",
        PropKind::Shelter => "shelter",
        PropKind::Pine(variety) => return format!("village/pine_{}.glb", variety % 4),
    };
    format!("village/{name}.glb")
}

/// Everything that is drawn of a prop, once it has loaded.
#[derive(Component, Default)]
struct Parts {
    /// Each part, with what it is usually made of.
    all: Vec<(Entity, Handle<StandardMaterial>)>,
    faded: bool,
}

fn draw_prop(
    added: On<Add<Prop>>,
    props: Query<&Prop>,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let entity = added.event().entity;
    let Ok(prop) = props.get(entity) else {
        return;
    };
    commands.entity(entity).insert((
        WorldAssetRoot(assets.load(format!("{}#Scene0", model(prop.kind)))),
        Transform::from_xyz(prop.place.x, 0.0, prop.place.y)
            .with_rotation(Quat::from_rotation_y(prop.yaw)),
        Parts::default(),
    ));
    if prop.kind == PropKind::Gate {
        // The ward that keeps beasts out.
        commands.entity(entity).with_child((
            Mesh3d(meshes.add(Cuboid::new(2.9, 2.5, 0.04))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::linear_rgba(0.35, 0.80, 1.0, 0.10),
                alpha_mode: AlphaMode::Add,
                unlit: true,
                ..default()
            })),
            Transform::from_xyz(0.0, 1.25, 0.08),
            bevy::light::NotShadowCaster,
        ));
    }
}

fn collect_parts(
    ready: On<WorldInstanceReady>,
    mut props: Query<&mut Parts>,
    children: Query<&Children>,
    materials: Query<&MeshMaterial3d<StandardMaterial>>,
    names: Query<(), With<bevy::gltf::GltfMaterialName>>,
) {
    let prop = ready.event().entity;
    let Ok(mut parts) = props.get_mut(prop) else {
        return;
    };
    parts.all = children
        .iter_descendants(prop)
        .filter(|&part| names.contains(part))
        .filter_map(|part| Some((part, materials.get(part).ok()?.0.clone())))
        .collect();
}

/// The see-through version of each material that has needed one.
#[derive(Resource, Default)]
struct Faded(HashMap<AssetId<StandardMaterial>, Handle<StandardMaterial>>);

fn clear_view(
    camera: Single<&Transform, (With<Camera3d>, Without<Player>)>,
    player: Single<&Transform, With<Player>>,
    mut props: Query<(&Prop, &mut Parts)>,
    mut faded: ResMut<Faded>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    /// How much of something in the way can still be seen.
    const LEFT: f32 = 0.07;
    let eye = camera.translation;
    let chest = player.translation + Vec3::Y;
    for (prop, mut parts) in &mut props {
        let hidden = in_the_way(prop, eye, chest);
        if hidden == parts.faded || parts.all.is_empty() {
            continue;
        }
        parts.faded = hidden;
        for (part, usual) in &parts.all {
            let material = if hidden {
                faded
                    .0
                    .entry(usual.id())
                    .or_insert_with(|| {
                        let mut thin = materials.get(usual).cloned().unwrap_or_default();
                        thin.alpha_mode = AlphaMode::Blend;
                        thin.base_color.set_alpha(LEFT);
                        materials.add(thin)
                    })
                    .clone()
            } else {
                usual.clone()
            };
            commands.entity(*part).insert(MeshMaterial3d(material));
        }
    }
}

/// Whether the line from the eye to the player goes through a prop's bulk.
fn in_the_way(prop: &Prop, eye: Vec3, player: Vec3) -> bool {
    let size = prop.kind.bulk();
    let half = Vec3::new(size.x / 2.0, size.y, size.z / 2.0);
    let turn = Quat::from_rotation_y(-prop.yaw);
    let ground = Vec3::new(prop.place.x, 0.0, prop.place.y);
    let from = turn * (eye - ground);
    let along = turn * (player - ground) - from;
    // Clip the line to the box along each axis in turn.
    let least = Vec3::new(-half.x, 0.0, -half.z);
    let (mut start, mut end) = (0.0_f32, 1.0_f32);
    for axis in 0..3 {
        if along[axis].abs() < 1e-6 {
            if from[axis] < least[axis] || from[axis] > half[axis] {
                return false;
            }
            continue;
        }
        let a = (least[axis] - from[axis]) / along[axis];
        let b = (half[axis] - from[axis]) / along[axis];
        start = start.max(a.min(b));
        end = end.min(a.max(b));
    }
    start < end
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_between_camera_and_player_is_in_the_way() {
        let eye = Vec3::new(0.0, 12.0, 10.0);
        let pine = |x, z| Prop {
            kind: PropKind::Pine(0),
            place: Vec2::new(x, z),
            yaw: 0.7,
        };
        assert!(in_the_way(&pine(0.0, 3.0), eye, Vec3::Y));
        assert!(!in_the_way(&pine(0.0, -4.0), eye, Vec3::Y));
        assert!(!in_the_way(&pine(5.0, 3.0), eye, Vec3::Y));
    }
}
