//! The ribbon a blade, or a beast's qi, leaves in the air while it is
//! dangerous. Drawn from the same path that decides what it hits, and left
//! hanging where it was drawn.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::{collections::VecDeque, f32::consts::PI};

use super::glow::{Hue, Kind, QiMaterial};
use crate::sim::{Action, Attack, Edge, HitPause, Library, Species, Weapon};

/// Places along a ribbon.
const STEPS: usize = 64;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_systems(Update, (draw, weave).chain().after(super::place_bodies));
}

/// A strip of light through places that something passed.
#[derive(Component)]
pub(super) struct Ribbon {
    /// Newest first.
    places: VecDeque<Place>,
    colour: LinearRgba,
    /// Seconds that each place stays visible.
    life: f32,
    /// Left by something that flies, not by a cut.
    wake: bool,
    /// Nothing will be added: goes once it has faded.
    pub done: bool,
}

struct Place {
    from: Vec3,
    to: Vec3,
    age: f32,
    strength: f32,
}

impl Ribbon {
    pub fn new(colour: LinearRgba, life: f32) -> Self {
        Self {
            places: VecDeque::with_capacity(STEPS),
            colour,
            life,
            wake: false,
            done: false,
        }
    }

    pub fn is_wake(&self) -> bool {
        self.wake
    }

    pub fn add(&mut self, from: Vec3, to: Vec3, age: f32, strength: f32) {
        self.places.truncate(STEPS - 1);
        self.places.push_front(Place {
            from,
            to,
            age,
            strength,
        });
    }
}

#[derive(Resource)]
pub(super) struct RibbonLook {
    slash: Handle<QiMaterial>,
    streak: Handle<QiMaterial>,
}

fn prepare(mut commands: Commands, mut materials: ResMut<Assets<QiMaterial>>) {
    // Each ribbon brings its own colour.
    let hue = Hue {
        hot: LinearRgba::rgb(3.4, 3.8, 4.2),
        glow: LinearRgba::WHITE,
    };
    commands.insert_resource(RibbonLook {
        slash: materials.add(QiMaterial::new(Kind::Slash, hue)),
        streak: materials.add(QiMaterial::new(Kind::Streak, hue)),
    });
}

impl RibbonLook {
    fn of(&self, kind: Kind) -> Handle<QiMaterial> {
        match kind {
            Kind::Streak => self.streak.clone(),
            _ => self.slash.clone(),
        }
    }

    pub fn spawn(
        &self,
        kind: Kind,
        mut ribbon: Ribbon,
        meshes: &mut Assets<Mesh>,
        commands: &mut Commands,
    ) -> Entity {
        ribbon.wake = kind == Kind::Streak;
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
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0; 2]; STEPS * 2])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0; 4]; STEPS * 2])
        .with_inserted_indices(Indices::U32(sides.collect()));
        commands
            .spawn((
                Name::new("Ribbon"),
                ribbon,
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(self.of(kind)),
                Transform::default(),
                // Its shape changes every frame.
                NoFrustumCulling,
                NotShadowCaster,
            ))
            .id()
    }
}

/// The edges thin enough to leave a line in the air.
fn thin(swing: &Attack) -> impl Iterator<Item = &Edge> {
    swing.edges.iter().filter(|(.., girth)| *girth < 0.5)
}

/// The cut someone is drawing.
#[derive(Component)]
struct Drawing {
    attack: usize,
    cut: usize,
    /// Seconds into the clip that have been drawn.
    until: f32,
    ribbons: Vec<Entity>,
}

type Swinger = (
    Entity,
    &'static Species,
    &'static Action,
    &'static Weapon,
    &'static HitPause,
    &'static Transform,
    Option<&'static mut Drawing>,
);

fn draw(
    fixed: Res<Time<Fixed>>,
    library: Res<Library>,
    look: Res<RibbonLook>,
    mut swingers: Query<Swinger, Without<Ribbon>>,
    mut ribbons: Query<&mut Ribbon>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    /// Seconds of the clip between two places.
    const FINE: f32 = 1.0 / 240.0;
    for (entity, species, action, weapon, pause, body, drawing) in &mut swingers {
        let cutting = if let Action::Swinging {
            attack,
            elapsed,
            before,
            ..
        } = action
        {
            let part = if pause.frozen() {
                1.0
            } else {
                fixed.overstep_fraction()
            };
            let now = before.lerp(*elapsed, part);
            let swing = weapon.attack(*attack);
            swing
                .cuts
                .iter()
                .position(|cut| (cut.from..=cut.to + 0.02).contains(&now))
                .map(|cut| (*attack, swing, cut, now))
        } else {
            None
        };
        let same = |drawing: &Drawing| {
            cutting.as_ref().is_some_and(|(attack, _, cut, now)| {
                (drawing.attack, drawing.cut) == (*attack, *cut) && *now >= drawing.until
            })
        };
        let Some((attack, swing, cut, now)) = cutting else {
            if let Some(drawing) = drawing {
                finish(&drawing, &mut ribbons);
                commands.entity(entity).remove::<Drawing>();
            }
            continue;
        };
        let Some(mut drawing) = drawing.filter(|drawing| same(drawing)) else {
            // Starts next frame, once there are ribbons to draw on. Whatever
            // was missed until then is caught up on.
            let hue = Hue::of(*species, swing.clip);
            let long = 0.17 + 0.11 * swing.cuts[cut].force.weight + 0.03 * swing.reach;
            let ribbons = thin(swing)
                .map(|_| {
                    let ribbon = Ribbon::new(hue.glow, long);
                    look.spawn(Kind::Slash, ribbon, &mut meshes, &mut commands)
                })
                .collect();
            commands.entity(entity).insert(Drawing {
                attack,
                cut,
                until: swing.cuts[cut].from - FINE,
                ribbons,
            });
            continue;
        };

        let moves = library.of(*species);
        let mut place = *body;
        // The model faces the other way from its body.
        place.rotate_local_y(PI);
        let end = now.min(swing.cuts[cut].to);
        let strength = 0.55 + 0.45 * swing.cuts[cut].force.weight;
        // How far up a blade the streak starts.
        let start = if *species == Species::Human {
            0.25
        } else {
            0.0
        };
        while drawing.until + FINE <= end {
            drawing.until += FINE;
            let at = drawing.until;
            let joints = moves.joints(swing.clip, at);
            // What came before was left behind by however far the body went.
            let behind = Vec3::Z * (moves.travel(swing.clip, now) - moves.travel(swing.clip, at));
            for (&(from, to, _), &ribbon) in thin(swing).zip(&drawing.ribbons) {
                let Ok(mut ribbon) = ribbons.get_mut(ribbon) else {
                    continue;
                };
                let (hilt, tip) = swing.edge(&joints, from, to);
                let hilt = hilt.lerp(tip, start);
                ribbon.add(
                    place.transform_point(hilt - behind),
                    place.transform_point(tip - behind),
                    now - at,
                    strength,
                );
            }
        }
    }
}

fn finish(drawing: &Drawing, ribbons: &mut Query<&mut Ribbon>) {
    for &ribbon in &drawing.ribbons {
        if let Ok(mut ribbon) = ribbons.get_mut(ribbon) {
            ribbon.done = true;
        }
    }
}

/// Ages every ribbon and turns it into triangles.
fn weave(
    time: Res<Time>,
    owners: Query<&Drawing>,
    mut ribbons: Query<(Entity, &mut Ribbon, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    for (entity, mut ribbon, mesh) in &mut ribbons {
        let life = ribbon.life;
        for place in &mut ribbon.places {
            place.age += time.delta_secs();
        }
        while ribbon.places.back().is_some_and(|place| place.age > life) {
            ribbon.places.pop_back();
        }
        let wanted = owners.iter().any(|owner| owner.ribbons.contains(&entity));
        if ribbon.places.is_empty() && (ribbon.done || !wanted) {
            if ribbon.done {
                commands.entity(entity).despawn();
            }
            continue;
        }
        let Some(mut mesh) = meshes.get_mut(&mesh.0) else {
            continue;
        };
        let mut positions = Vec::with_capacity(STEPS * 2);
        let mut uvs = Vec::with_capacity(STEPS * 2);
        let mut colours = Vec::with_capacity(STEPS * 2);
        let LinearRgba {
            red, green, blue, ..
        } = ribbon.colour;
        let Some(last) = ribbon.places.back() else {
            continue;
        };
        for step in 0..STEPS {
            // Whatever is left over folds up at the end.
            let place = ribbon.places.get(step).unwrap_or(last);
            let age = place.age / life;
            positions.extend([place.from.to_array(), place.to.to_array()]);
            uvs.extend([[age, 0.0], [age, 1.0]]);
            colours.extend([[red, green, blue, place.strength]; 2]);
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colours);
    }
}
