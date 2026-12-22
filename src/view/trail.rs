//! The streak a blade, or a beast's qi, leaves in the air while it is
//! dangerous. Drawn from the same path that decides what it hits.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::f32::consts::PI;

use crate::sim::{Action, Cut, HitPause, Library, Species, Weapon};

/// Places along the streak.
const STEPS: usize = 20;
/// Seconds of the swing that stay visible behind the blade.
const LENGTH: f32 = 0.075;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_systems(Update, (attach, draw).chain().after(super::place_bodies));
}

#[derive(Component)]
struct Trail {
    owner: Entity,
    /// Which edge of the attack it follows.
    edge: usize,
}

#[derive(Resource)]
struct TrailMaterial(Handle<StandardMaterial>);

fn prepare(mut commands: Commands, mut materials: ResMut<Assets<StandardMaterial>>) {
    commands.insert_resource(TrailMaterial(materials.add(StandardMaterial {
        base_color: Color::WHITE,
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        ..default()
    })));
}

fn attach(
    armed: Query<(Entity, &Weapon), Added<Weapon>>,
    material: Res<TrailMaterial>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    let edges = armed.iter().flat_map(|(owner, weapon)| {
        let most = weapon.attacks.iter().map(|attack| attack.edges.len()).max();
        (0..most.unwrap_or_default()).map(move |edge| Trail { owner, edge })
    });
    for trail in edges {
        let sides = (0..STEPS as u32 - 1).flat_map(|step| {
            let from = step * 2;
            [from, from + 1, from + 2, from + 2, from + 1, from + 3]
        });
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0; 3]; STEPS * 2])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; STEPS * 2])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0; 4]; STEPS * 2])
        .with_inserted_indices(Indices::U32(sides.collect()));
        commands.spawn((
            Name::new("Blade trail"),
            trail,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.0.clone()),
            Visibility::Hidden,
            // Its shape changes every frame.
            NoFrustumCulling,
            NotShadowCaster,
        ));
    }
}

type Swinger = (
    &'static Species,
    &'static Action,
    &'static Weapon,
    &'static HitPause,
    &'static Transform,
);

fn draw(
    fixed: Res<Time<Fixed>>,
    library: Res<Library>,
    swingers: Query<Swinger, Without<Trail>>,
    mut trails: Query<(&Trail, &Mesh3d, &mut Transform, &mut Visibility)>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    for (trail, mesh, mut place, mut visibility) in &mut trails {
        let streak =
            swingers
                .get(trail.owner)
                .ok()
                .and_then(|(species, action, weapon, pause, body)| {
                    let Action::Swinging {
                        attack,
                        elapsed,
                        before,
                        ..
                    } = action
                    else {
                        return None;
                    };
                    let part = if pause.frozen() {
                        1.0
                    } else {
                        fixed.overstep_fraction()
                    };
                    let attack = weapon.attack(*attack);
                    let now = before.lerp(*elapsed, part);
                    let cut = attack
                        .cuts
                        .iter()
                        .find(|cut| (cut.from..cut.to + LENGTH).contains(&now))?;
                    let &(from, to, _) = attack.edges.get(trail.edge)?;
                    Some((*species, attack.clip, (from, to), cut, now, body))
                });
        let Some((species, clip, (from, to), cut, now, body)) = streak else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let Some(mut mesh) = meshes.get_mut(&mesh.0) else {
            continue;
        };
        visibility.set_if_neq(Visibility::Visible);
        *place = *body;
        // The model faces the other way from its body.
        place.rotate_local_y(PI);

        let moves = library.of(species);
        // How far up a blade the streak starts, and its colour.
        let (start, [red, green, blue]) = match species {
            Species::Human => (0.35, [0.95, 0.98, 1.0]),
            Species::Wolf => (0.0, [0.35, 0.75, 1.0]),
            Species::Bull => (0.0, [1.0, 0.25, 0.12]),
            Species::Bat => (0.0, [0.75, 0.40, 1.0]),
            Species::Spider => (0.0, [0.45, 1.0, 0.25]),
            Species::Dragon => (0.0, [1.0, 0.72, 0.25]),
        };
        // A blade is brightest at its tip, which moves fastest.
        let faint = if species == Species::Human { 0.0 } else { 1.0 };
        let mut positions = Vec::with_capacity(STEPS * 2);
        let mut colours = Vec::with_capacity(STEPS * 2);
        for step in 0..STEPS {
            let age = step as f32 / (STEPS - 1) as f32;
            let at = (now - age * LENGTH).clamp(cut.from - 0.01, cut.to);
            let joints = moves.joints(clip, at);
            let (hilt, tip) = (joints[from as usize], joints[to as usize]);
            let alpha = strength(cut) * (1.0 - age).powi(2);
            // What came before was left behind by however far the body went.
            let behind = Vec3::Z * (moves.travel(clip, now) - moves.travel(clip, at));
            let (hilt, tip) = (hilt - behind, tip - behind);
            positions.extend([hilt.lerp(tip, start).to_array(), tip.to_array()]);
            colours.extend([[red, green, blue, alpha * faint], [red, green, blue, alpha]]);
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    }
}

fn strength(cut: &Cut) -> f32 {
    0.55 + 0.35 * cut.force.weight
}
