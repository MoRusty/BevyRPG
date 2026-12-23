//! What people wear. The bare model is painted and padded by which part of the
//! body each point belongs to: a crossed collar, a sash, trousers, bracers,
//! boots and hair. `cloth` hangs the loose parts from it.

use bevy::{
    mesh::{VertexAttributeValues, skinning::SkinnedMesh},
    prelude::*,
    world_serialization::WorldInstanceReady,
};

use super::character::{ModelTree, Owners};
use crate::sim::{Player, Species, Weapon};

pub(super) fn plugin(app: &mut App) {
    app.add_observer(clothe);
}

type Paint = [f32; 3];

/// Colours, as light.
#[derive(Clone, Copy)]
pub(super) struct Garb {
    pub robe: Paint,
    pub hem: Paint,
    pub trim: Paint,
    collar: Paint,
    trousers: Paint,
    leather: Paint,
    pub hair: Paint,
}

const SKIN: Paint = [0.52, 0.31, 0.20];

impl Garb {
    /// Told apart at a glance: the player in white, others who carry a weapon
    /// in black, and villagers in the brown of what they work in.
    pub fn of(player: bool, armed: bool) -> Self {
        let hair = [0.010, 0.009, 0.010];
        match (player, armed) {
            (true, _) => Self {
                robe: [0.50, 0.53, 0.57],
                hem: [0.018, 0.045, 0.10],
                trim: [0.34, 0.012, 0.016],
                collar: [0.022, 0.05, 0.11],
                trousers: [0.035, 0.045, 0.07],
                leather: [0.05, 0.03, 0.02],
                hair,
            },
            (_, true) => Self {
                robe: [0.020, 0.018, 0.024],
                hem: [0.20, 0.008, 0.010],
                trim: [0.42, 0.24, 0.05],
                collar: [0.26, 0.012, 0.014],
                trousers: [0.022, 0.018, 0.020],
                leather: [0.07, 0.03, 0.016],
                hair,
            },
            _ => Self {
                robe: [0.17, 0.115, 0.065],
                hem: [0.10, 0.07, 0.045],
                trim: [0.05, 0.065, 0.045],
                collar: [0.30, 0.25, 0.17],
                trousers: [0.075, 0.065, 0.055],
                leather: [0.05, 0.035, 0.022],
                hair: [0.09, 0.085, 0.08],
            },
        }
    }

    /// The colour of a point on the body, and how thick the cloth is there.
    /// Places are those of the model at rest: arms out, facing +Z.
    fn at(&self, bone: &str, place: Vec3) -> (Paint, f32) {
        let part = bone.trim_start_matches("DEF-");
        let part = part.split('.').next().unwrap_or(part);
        match part {
            "head" => {
                let hair = place.z < 0.02 || place.y > 1.735 - (place.z - 0.10) * 0.3;
                if hair {
                    (self.hair, 0.012)
                } else {
                    (SKIN, 0.0)
                }
            }
            "neck" => (SKIN, 0.0),
            "spine" | "shoulder" | "hips" if place.y > 0.98 => {
                // Laps left over right, from the neck down to the sash.
                let down = (1.50 - place.y) / 0.42;
                let lap = 0.075 - 0.16 * down;
                let front = place.z > 0.0 && down < 1.0;
                let other = front && (place.x + lap).abs() < 0.022 && down < 0.45;
                if place.y < 1.10 {
                    (self.trim, 0.024)
                } else if front && (place.x - lap).abs() < 0.026 || other {
                    (self.collar, 0.022)
                } else {
                    (self.robe, 0.016)
                }
            }
            "upper_arm" => (self.robe, 0.018),
            "forearm" => {
                let along = place.x.abs();
                if along > 0.64 {
                    (self.leather, 0.008)
                } else {
                    (self.robe, 0.016)
                }
            }
            "hips" | "thigh" => (self.trousers, 0.014),
            "shin" if place.y > 0.36 => (self.trousers, 0.014),
            "shin" | "foot" | "toe" => (self.leather, 0.010),
            _ => (SKIN, 0.0),
        }
    }
}

fn clothe(
    ready: On<WorldInstanceReady>,
    owners: Owners,
    wearers: Query<(Has<Player>, Has<Weapon>)>,
    tree: ModelTree,
    mut parts: Query<(
        &mut Mesh3d,
        &mut MeshMaterial3d<StandardMaterial>,
        &SkinnedMesh,
    )>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let model = ready.event().entity;
    let Some((who, Species::Human)) = owners.of(model) else {
        return;
    };
    let Ok((player, armed)) = wearers.get(who) else {
        return;
    };
    let garb = Garb::of(player, armed);
    let fabric = materials.add(StandardMaterial {
        perceptual_roughness: 0.8,
        reflectance: 0.25,
        ..default()
    });
    for part in tree.children.iter_descendants(model) {
        let Ok((mut mesh, mut material, skin)) = parts.get_mut(part) else {
            continue;
        };
        let bones: Vec<_> = skin
            .joints
            .iter()
            .map(|&joint| tree.names.get(joint).map_or("", Name::as_str))
            .collect();
        let Some(dressed) = meshes
            .get(&mesh.0)
            .and_then(|bare| dress(bare, &bones, garb))
        else {
            continue;
        };
        mesh.0 = meshes.add(dressed);
        material.0 = fabric.clone();
    }
}

fn dress(bare: &Mesh, bones: &[&str], garb: Garb) -> Option<Mesh> {
    let positions = bare.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let normals = bare.attribute(Mesh::ATTRIBUTE_NORMAL)?.as_float3()?;
    let Some(VertexAttributeValues::Uint16x4(joints)) = bare.attribute(Mesh::ATTRIBUTE_JOINT_INDEX)
    else {
        return None;
    };
    let Some(VertexAttributeValues::Float32x4(weights)) =
        bare.attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT)
    else {
        return None;
    };
    let mut places = Vec::with_capacity(positions.len());
    let mut colours = Vec::with_capacity(positions.len());
    for (((place, normal), joints), weights) in
        positions.iter().zip(normals).zip(joints).zip(weights)
    {
        let heaviest = (0..4).max_by(|&a, &b| weights[a].total_cmp(&weights[b]))?;
        let bone = bones.get(joints[heaviest] as usize).copied().unwrap_or("");
        let place = Vec3::from(*place);
        let ([red, green, blue], thick) = garb.at(bone, place);
        places.push((place + Vec3::from(*normal) * thick).to_array());
        colours.push([red, green, blue, 1.0]);
    }
    Some(
        bare.clone()
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours),
    )
}
