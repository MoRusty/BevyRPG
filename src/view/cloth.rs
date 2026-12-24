//! Robes, sleeves, a sash and hair that hang, swing and stream. A net of
//! points that remember where they were, held where they are sewn on and
//! pushed out of the legs.

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};
use std::f32::consts::TAU;

use super::garb::Garb;
use crate::sim::{Joint, Player, Pose, Species, Weapon};

pub(super) fn plugin(app: &mut App) {
    app.add_observer(dress)
        .add_systems(Update, hang.after(super::place_bodies));
}

#[derive(Clone, Copy, PartialEq)]
enum Cut {
    /// Around the hips, open at the front.
    Skirt,
    /// A long end down one side, left or right.
    Sash(f32),
    /// From the forearm, left or right.
    Sleeve(f32),
    Hair,
}

#[derive(Component)]
struct Cloth {
    wearer: Entity,
    cut: Cut,
    columns: usize,
    rows: usize,
    /// Metres between two rows.
    drop: f32,
    /// How much wider each row is than the one above, in metres.
    flare: f32,
    now: Vec<Vec3>,
    before: Vec<Vec3>,
    /// Where the wearer's hips were.
    hips: Vec3,
    /// Metres between two columns, for each row.
    across: Vec<f32>,
}

impl Cloth {
    /// Share of the full length that hangs from a column. Sleeves widen
    /// towards the wrist.
    fn long(&self, column: usize) -> f32 {
        match self.cut {
            Cut::Sleeve(_) => 0.35 + 0.65 * column as f32 / (self.columns - 1) as f32,
            _ => 1.0,
        }
    }
}

fn dress(
    added: On<Add<Pose>>,
    wearers: Query<(&Species, Has<Player>, Has<Weapon>)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let wearer = added.event().entity;
    let Ok((Species::Human, player, armed)) = wearers.get(wearer) else {
        return;
    };
    // As if dipped in ink from below.
    let garb = Garb::of(player, armed);
    let (top, hem, trim, hair) = (garb.robe, garb.hem, garb.trim, garb.hair);
    let mut pieces = vec![
        (Cut::Skirt, 23, 9, 0.088, 0.036, top, hem),
        (Cut::Sash(1.0), 2, 9, 0.085, 0.0, trim, trim),
        (Cut::Hair, 5, 9, 0.070, 0.0, hair, hair),
    ];
    if player || armed {
        pieces.extend([
            (Cut::Sleeve(1.0), 7, 6, 0.088, 0.0, top, hem),
            (Cut::Sleeve(-1.0), 7, 6, 0.088, 0.0, top, hem),
            (Cut::Sash(-1.0), 2, 8, 0.080, 0.0, trim, trim),
        ]);
    }
    let fabric = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.75,
        reflectance: 0.25,
        cull_mode: None,
        double_sided: true,
        ..default()
    });
    for (cut, columns, rows, drop, flare, top, hem) in pieces {
        let points = columns * rows;
        let colours: Vec<_> = (0..points)
            .map(|index| {
                let down = (index / columns) as f32 / (rows - 1) as f32;
                let dip = ((down - 0.45) / 0.55).clamp(0.0, 1.0).powi(2);
                let mixed = Vec3::from(top).lerp(Vec3::from(hem), dip);
                [mixed.x, mixed.y, mixed.z, 1.0]
            })
            .collect();
        let sides = (0..rows as u32 - 1).flat_map(|row| {
            let wide = columns as u32;
            (0..wide - 1).flat_map(move |column| {
                let from = row * wide + column;
                [
                    from,
                    from + wide,
                    from + 1,
                    from + 1,
                    from + wide,
                    from + wide + 1,
                ]
            })
        });
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0; 3]; points])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; points])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
        .with_inserted_indices(Indices::U32(sides.collect()));
        commands.spawn((
            Name::new("Cloth"),
            Cloth {
                wearer,
                cut,
                columns,
                rows,
                drop,
                flare,
                hips: Vec3::ZERO,
                now: Vec::new(),
                before: Vec::new(),
                across: Vec::new(),
            },
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(fabric.clone()),
            Transform::default(),
            NoFrustumCulling,
        ));
    }
}

/// Where a body's parts are right now, and which way its hips point.
struct Frame<'a> {
    pose: &'a Pose,
    part: f32,
    hips: Vec3,
    right: Vec3,
    up: Vec3,
    back: Vec3,
}

impl<'a> Frame<'a> {
    fn new(pose: &'a Pose, part: f32) -> Self {
        let at = |joint| pose.at(joint, part);
        let up = (at(Joint::Chest) - at(Joint::Hips)).normalize_or(Vec3::Y);
        let across = at(Joint::ThighR) - at(Joint::ThighL);
        let right = (across - up * across.dot(up)).normalize_or(Vec3::X);
        Self {
            pose,
            part,
            hips: at(Joint::Hips),
            right,
            up,
            back: right.cross(up),
        }
    }

    fn at(&self, joint: Joint) -> Vec3 {
        self.pose.at(joint, self.part)
    }

    /// Where the top row is sewn on, and which way the cloth falls from there
    /// when it is new.
    fn seam(&self, cut: Cut, share: f32) -> (Vec3, Vec3) {
        match cut {
            Cut::Skirt => {
                // Starts just off the middle at the front and laps over it.
                let angle = (share - 0.5) * TAU * 0.97;
                let out = self.right * angle.sin() * 0.168 + self.back * angle.cos() * 0.135;
                (self.hips + self.up * 0.07 + out, out.normalize_or_zero())
            }
            Cut::Sash(side) => {
                let out = self.right * (0.155 * side + (share - 0.5) * 0.075) - self.back * 0.105;
                (self.hips + self.up * 0.075 + out, -self.back)
            }
            Cut::Sleeve(side) => {
                let (elbow, hand) = if side > 0.0 {
                    (self.at(Joint::ElbowR), self.at(Joint::HandR))
                } else {
                    (self.at(Joint::ElbowL), self.at(Joint::HandL))
                };
                let along = elbow.lerp(hand, share * 0.92 - 0.06);
                (along - Vec3::Y * 0.03, Vec3::ZERO)
            }
            Cut::Hair => {
                let (head, neck) = (self.at(Joint::Head), self.at(Joint::Neck));
                let up = (head - neck).normalize_or(Vec3::Y);
                let nose = self.at(Joint::Nose) - head;
                let back = -(nose - up * nose.dot(up)).normalize_or(-self.back);
                let side = up.cross(back);
                let place = head + up * 0.12 + back * 0.095 + side * (share - 0.5) * 0.12;
                (place, back)
            }
        }
    }
}

fn hang(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    wearers: Query<&Pose>,
    mut cloths: Query<(Entity, &mut Cloth, &Mesh3d)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
) {
    /// Seconds in each step, and the most steps in a frame.
    const STEP: f32 = 1.0 / 120.0;
    const MOST: u32 = 4;
    /// Metres per second of the wearer's own movement that the cloth feels.
    /// Beyond that it is carried along, or a quick step would blow it up like
    /// a sail.
    const WIND: f32 = 2.4;
    /// Speed kept from one step to the next. Air slows cloth down, but much
    /// more of it and a robe sinks like a parachute.
    const AIR: f32 = 0.986;
    let steps = ((time.delta_secs() / STEP).ceil() as u32).min(MOST);
    let dt = (time.delta_secs() / steps.max(1) as f32).min(STEP * 1.5);
    let gust = |place: Vec3| {
        let t = time.elapsed_secs();
        Vec3::new(
            (t * 1.3 + place.z * 0.7).sin() + 0.5 * (t * 3.1 + place.x).sin(),
            0.0,
            (t * 0.9 + place.x * 0.6).cos() * 0.6,
        ) * 1.3
    };
    for (entity, mut cloth, mesh) in &mut cloths {
        let Ok(pose) = wearers.get(cloth.wearer) else {
            commands.entity(entity).despawn();
            continue;
        };
        let frame = Frame::new(pose, fixed.overstep_fraction());
        let cloth = &mut *cloth;
        let (columns, rows) = (cloth.columns, cloth.rows);
        let seam: Vec<_> = (0..columns)
            .map(|column| frame.seam(cloth.cut, column as f32 / (columns - 1) as f32))
            .collect();
        // New, or its wearer was put somewhere else.
        let moved = cloth
            .now
            .first()
            .is_none_or(|first| first.distance(seam[0].0) > 2.0);
        if moved {
            let (drop, flare) = (cloth.drop, cloth.flare);
            cloth.now = (0..rows)
                .flat_map(|row| {
                    let down = row as f32;
                    seam.iter()
                        .map(move |(at, out)| *at - Vec3::Y * drop * down + *out * flare * down)
                })
                .collect();
            cloth.before = cloth.now.clone();
            cloth.across = (0..rows)
                .map(|row| cloth.now[row * columns].distance(cloth.now[row * columns + 1]))
                .collect();
        }
        let gone = if moved {
            Vec3::ZERO
        } else {
            frame.hips - cloth.hips
        };
        cloth.hips = frame.hips;
        let carried = gone - gone.clamp_length_max(WIND * time.delta_secs());
        let start: Vec<_> = cloth.now[..columns].to_vec();
        let legs = match cloth.cut {
            Cut::Skirt | Cut::Sash(_) => vec![
                (frame.at(Joint::ThighL), frame.at(Joint::KneeL), 0.105),
                (frame.at(Joint::ThighR), frame.at(Joint::KneeR), 0.105),
                (frame.at(Joint::KneeL), frame.at(Joint::FootL), 0.085),
                (frame.at(Joint::KneeR), frame.at(Joint::FootR), 0.085),
            ],
            Cut::Hair => vec![
                (frame.hips, frame.at(Joint::Neck), 0.155),
                (frame.at(Joint::Neck), frame.at(Joint::Head), 0.09),
            ],
            Cut::Sleeve(_) => vec![(frame.hips, frame.at(Joint::Chest), 0.15)],
        };
        for step in 1..=steps {
            let share = step as f32 / steps as f32;
            for column in 0..columns {
                cloth.now[column] = start[column].lerp(seam[column].0, share);
                cloth.before[column] = cloth.now[column];
            }
            for index in columns..columns * rows {
                let along = carried / steps as f32;
                let now = cloth.now[index] + along;
                let speed = (now - along - cloth.before[index]) * AIR;
                let pull = Vec3::NEG_Y * 9.8 + gust(now);
                cloth.before[index] = now;
                cloth.now[index] = now + speed + pull * dt * dt;
            }
            for _ in 0..5 {
                hold_together(cloth);
                for held in cloth.now.iter_mut().skip(columns) {
                    let mut place = *held;
                    for &(from, to, girth) in &legs {
                        let along = to - from;
                        let at = (place - from).dot(along) / along.length_squared().max(1e-6);
                        let near = from + along * at.clamp(0.0, 1.0);
                        let off = place - near;
                        let away = off.length();
                        if away < girth && away > 1e-5 {
                            place = near + off / away * girth;
                        }
                    }
                    place.y = place.y.max(0.02);
                    *held = place;
                }
            }
        }
        if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
            let positions: Vec<_> = cloth.now.iter().map(Vec3::to_array).collect();
            let normals: Vec<_> = (0..columns * rows)
                .map(|index| {
                    let (row, column) = (index / columns, index % columns);
                    let at = |row: usize, column: usize| cloth.now[row * columns + column];
                    let across =
                        at(row, (column + 1).min(columns - 1)) - at(row, column.saturating_sub(1));
                    let down =
                        at((row + 1).min(rows - 1), column) - at(row.saturating_sub(1), column);
                    across.cross(-down).normalize_or(Vec3::Y).to_array()
                })
                .collect();
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
            mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
        }
    }
}

/// Pulls every thread back to its length. Only the top row holds fast.
fn hold_together(cloth: &mut Cloth) {
    let (columns, rows) = (cloth.columns, cloth.rows);
    let longs: Vec<_> = (0..columns).map(|column| cloth.long(column)).collect();
    let mut pull = |a: usize, b: usize, long: f32, stiff: f32| {
        let way = cloth.now[b] - cloth.now[a];
        let off = way * (1.0 - long / way.length().max(1e-5)) * stiff;
        match (a < columns, b < columns) {
            (true, true) => {}
            (true, false) => cloth.now[b] -= off,
            (false, true) => cloth.now[a] += off,
            (false, false) => {
                cloth.now[a] += off * 0.5;
                cloth.now[b] -= off * 0.5;
            }
        }
    };
    let slant = (cloth.drop.powi(2) + cloth.flare.powi(2)).sqrt();
    for index in 0..columns * rows {
        let (row, column) = (index / columns, index % columns);
        if row + 1 < rows {
            pull(index, index + columns, slant * longs[column], 1.0);
        }
        // Heavy enough not to crumple.
        if row + 2 < rows {
            let long = slant * 2.0 * longs[column];
            pull(index, index + 2 * columns, long, 0.22);
        }
        if column + 2 < columns {
            pull(index, index + 2, cloth.across[row] * 2.0, 0.12);
        }
        if column + 1 < columns {
            pull(index, index + 1, cloth.across[row], 0.7);
        }
    }
}
