//! What the world is made of: the ground, solid shapes and buildings on it,
//! and who stands there. Physics reads this to block movement and the view to
//! draw it.

use std::f32::consts::FRAC_PI_2;

use avian3d::prelude::{Collider, CollisionLayers, LayerMask, RigidBody, Rotation};
use bevy::prelude::*;

use super::{
    Bystander, Player, Position, Revives, Sparring, Species, Tempo, Weapon, collision::Layer,
    hunting,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Block,
    /// A wedge that rises from nothing to full height along its own +X.
    Ramp,
    /// Round, and as wide as its size along X.
    Pillar,
    /// A block with its corners worn off.
    Boulder,
}

/// Something that can't be walked through.
#[derive(Component, Clone, Copy, Debug)]
pub struct Solid {
    pub shape: Shape,
    pub size: Vec3,
    pub centre: Vec3,
    /// Turn about +Y in radians.
    pub yaw: f32,
}

impl Solid {
    /// A block standing on the ground at `ground`, given as X and Z.
    pub fn block(ground: Vec2, size: Vec3) -> Self {
        Self::standing(Shape::Block, ground, size, 0.0)
    }

    /// A ramp standing on the ground at `ground`, given as X and Z.
    pub fn ramp(ground: Vec2, size: Vec3, yaw: f32) -> Self {
        Self::standing(Shape::Ramp, ground, size, yaw)
    }

    /// Corners of a boulder that fits its size, around its centre.
    pub fn boulder(&self) -> impl Iterator<Item = Vec3> {
        /// How far the corners are cut, as a share of each side.
        const WORN: f32 = 0.24;
        let half = self.size / 2.0;
        (0..24).map(move |index| {
            let sign = |bit: u32| if index & bit == 0 { -1.0 } else { 1.0 };
            // Each of the eight corners becomes three.
            let mut corner = Vec3::splat(1.0 - 2.0 * WORN);
            corner[index as usize / 8] = 1.0;
            // No two are worn quite alike.
            let uneven = 1.0 - 0.10 * (index as f32 * 0.618).fract();
            let ground = if sign(2) < 0.0 { 1.0 } else { uneven };
            corner * Vec3::new(sign(1) * uneven, sign(2) * ground, sign(4) * uneven) * half
        })
    }

    /// Something round standing on the ground at `ground`.
    pub fn pillar(ground: Vec2, width: f32, height: f32) -> Self {
        Self::standing(Shape::Pillar, ground, Vec3::new(width, height, width), 0.0)
    }

    fn standing(shape: Shape, ground: Vec2, size: Vec3, yaw: f32) -> Self {
        Self {
            shape,
            size,
            centre: Vec3::new(ground.x, size.y / 2.0, ground.y),
            yaw,
        }
    }

    pub fn rotation(&self) -> Quat {
        Quat::from_rotation_y(self.yaw)
    }

    fn collider(&self) -> Option<Collider> {
        let half = self.size / 2.0;
        match self.shape {
            Shape::Block => Some(Collider::cuboid(self.size.x, self.size.y, self.size.z)),
            Shape::Pillar => Some(Collider::cylinder(half.x, self.size.y)),
            Shape::Boulder => Collider::convex_hull(&self.boulder().collect::<Vec<_>>()),
            Shape::Ramp => {
                let profile = [(-half.x, -half.y), (half.x, -half.y), (half.x, half.y)];
                let corners: Vec<_> = [-half.z, half.z]
                    .into_iter()
                    .flat_map(|z| profile.map(|(x, y)| Vec3::new(x, y, z)))
                    .collect();
                Collider::convex_hull(&corners)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    /// Two towers with a passage between them.
    Gate,
    Wall,
    House,
    Hut,
    /// A roof on posts.
    Shelter,
    /// One of a few trees that look a little different.
    Pine(u8),
}

impl PropKind {
    /// Metres across along its own X and Z, and its height, roof and all.
    pub fn bulk(self) -> Vec3 {
        match self {
            Self::Gate => Vec3::new(Prop::GATE, 5.9, 2.8),
            Self::Wall => Vec3::new(Prop::WALL, 4.6, 0.6),
            Self::House => Vec3::new(7.1, 6.1, 6.9),
            Self::Hut => Vec3::new(10.2, 5.4, 8.2),
            Self::Shelter => Vec3::new(6.1, 5.4, 8.2),
            Self::Pine(_) => Vec3::new(3.2, 6.5, 3.2),
        }
    }
}

/// A building or a tree, drawn as a model. What stops bodies and blades is
/// made of simple shapes.
#[derive(Component, Clone, Copy, Debug)]
pub struct Prop {
    pub kind: PropKind,
    /// X and Z.
    pub place: Vec2,
    /// Turn about +Y in radians.
    pub yaw: f32,
}

impl Prop {
    /// Metres along a wall, and along the gate.
    const WALL: f32 = 12.16;
    const GATE: f32 = 17.48;

    fn solids(&self) -> Vec<Solid> {
        let block = |x, z, size| Solid::block(Vec2::new(x, z), size);
        let mut solids = match self.kind {
            PropKind::Gate => {
                let mut solids = Vec::new();
                for side in [-1.0, 1.0] {
                    solids.push(block(side * 7.3, -0.1, Vec3::new(2.9, 5.9, 2.8)));
                    solids.push(block(side * 3.65, 0.08, Vec3::new(4.5, 4.5, 0.5)));
                }
                let mut lintel = block(0.0, 0.08, Vec3::new(3.6, 2.0, 0.5));
                lintel.centre.y += 2.45;
                solids.push(lintel);
                solids
            }
            PropKind::Wall => vec![block(0.0, 0.05, Vec3::new(Self::WALL, 4.6, 0.5))],
            PropKind::House => vec![block(0.0, 0.0, Vec3::new(5.0, 5.5, 4.7))],
            PropKind::Hut => vec![block(0.0, 0.0, Vec3::new(9.0, 4.6, 6.6))],
            PropKind::Shelter => {
                let mut solids = vec![block(0.0, 0.0, Vec3::new(4.5, 0.56, 6.6))];
                for (x, z) in [(-2.0, -3.0), (2.0, -3.0), (-2.0, 3.0), (2.0, 3.0)] {
                    solids.push(block(x, z, Vec3::new(0.35, 2.6, 0.35)));
                }
                solids
            }
            PropKind::Pine(_) => vec![Solid::pillar(Vec2::ZERO, 0.55, 5.0)],
        };
        let turn = Quat::from_rotation_y(self.yaw);
        for solid in &mut solids {
            solid.centre = turn * solid.centre + Vec3::new(self.place.x, 0.0, self.place.y);
            solid.yaw += self.yaw;
        }
        solids
    }
}

#[derive(Resource, Clone, Debug)]
pub struct Level {
    /// Half the size of the ground along X and Z. It is centred on the origin
    /// with its surface at `y = 0`, and nobody can leave it.
    pub half_extents: Vec2,
    /// Where the player begins, and comes back to after dying.
    pub start: Vec3,
    pub solids: Vec<Solid>,
    pub props: Vec<Prop>,
    /// Where bystanders stand.
    pub bystanders: Vec<Vec3>,
    /// Where armed training partners stand.
    pub partners: Vec<Vec3>,
    /// Which beasts there are, and where they live.
    pub lairs: Vec<(Species, Vec3)>,
    /// Where beasts can't follow anyone, as X and Z.
    pub haven: Option<Rect>,
    /// Points along a path worn into the ground.
    pub road: Vec<Vec2>,
}

impl Level {
    pub fn empty() -> Self {
        Self {
            half_extents: Vec2::splat(20.0),
            start: Vec3::ZERO,
            solids: Vec::new(),
            props: Vec::new(),
            bystanders: Vec::new(),
            partners: Vec::new(),
            lairs: Vec::new(),
            haven: None,
            road: Vec::new(),
        }
    }

    /// Metres from the middle of the road.
    pub fn off_road(&self, place: Vec2) -> f32 {
        off_road(&self.road, place)
    }

    pub fn is_haven(&self, place: Vec3) -> bool {
        self.haven.is_some_and(|haven| haven.contains(place.xz()))
    }

    /// A walled village at the southern end, and wilds to the north of it that
    /// get worse the further one goes.
    fn village() -> Self {
        /// Where the northern wall with the gate runs, and how wide and deep
        /// the village is.
        const NORTH: f32 = 33.0;
        const WIDTH: f32 = Prop::GATE + 2.0 * Prop::WALL;
        const DEPTH: f32 = 3.0 * Prop::WALL;
        let prop = |kind, x, z, yaw| Prop {
            kind,
            place: Vec2::new(x, z),
            yaw,
        };

        let mut props = vec![
            prop(PropKind::Gate, 0.0, NORTH, 0.0),
            prop(PropKind::House, -13.0, 43.0, FRAC_PI_2),
            prop(PropKind::House, 13.5, 41.5, -FRAC_PI_2),
            prop(PropKind::Hut, 12.0, 54.0, -FRAC_PI_2),
            prop(PropKind::House, -13.0, 53.5, FRAC_PI_2),
            prop(PropKind::Shelter, -2.0, 63.0, FRAC_PI_2),
        ];
        for side in [-1.0, 1.0] {
            let along = side * (Prop::GATE + Prop::WALL) / 2.0;
            props.push(prop(PropKind::Wall, along, NORTH, 0.0));
            for step in 0..3 {
                let along = NORTH + Prop::WALL * (step as f32 + 0.5);
                props.push(prop(
                    PropKind::Wall,
                    side * WIDTH / 2.0,
                    along,
                    side * -FRAC_PI_2,
                ));
            }
        }
        // Four of them overlap a little to span the southern side.
        for step in 0..4 {
            let along = (step as f32 - 1.5) * (WIDTH - Prop::WALL) / 3.0;
            let apart = if step % 2 == 0 { 0.0 } else { 0.12 };
            props.push(prop(PropKind::Wall, along, NORTH + DEPTH + apart, 0.0));
        }

        /// Beasts, their lairs, and the metres kept clear of trees around them.
        const LAIRS: [(Species, Vec2, f32); 9] = [
            (Species::Wolf, Vec2::new(-10.0, 17.0), 5.0),
            (Species::Wolf, Vec2::new(16.0, 11.0), 5.0),
            (Species::Wolf, Vec2::new(18.5, 8.5), 4.0),
            (Species::Bat, Vec2::new(-20.0, 1.0), 3.5),
            (Species::Bat, Vec2::new(17.0, -8.0), 3.5),
            (Species::Bull, Vec2::new(-1.0, -12.0), 10.0),
            (Species::Spider, Vec2::new(-24.0, -29.0), 5.0),
            (Species::Spider, Vec2::new(23.0, -33.0), 5.0),
            (Species::Dragon, Vec2::new(0.0, -56.0), 16.0),
        ];
        let mut solids = Vec::new();
        // Something to get behind around the dragon.
        for (x, z, size, yaw) in [
            (-9.0, -47.0, Vec3::new(2.4, 2.3, 1.7), 0.4),
            (8.5, -48.5, Vec3::new(2.0, 2.6, 1.8), 1.1),
            (-11.5, -60.0, Vec3::new(2.6, 2.2, 1.8), 2.0),
            (11.0, -61.5, Vec3::new(2.2, 2.8, 2.0), 0.7),
            (1.5, -68.0, Vec3::new(3.0, 2.4, 1.9), 0.1),
            (6.5, 22.0, Vec3::new(1.6, 1.2, 1.3), 0.6),
            (-8.0, -4.5, Vec3::new(1.9, 1.6, 1.5), 0.9),
            (8.5, -17.0, Vec3::new(2.1, 1.9, 1.6), 0.3),
        ] {
            let mut rock = Solid::block(Vec2::new(x, z), size);
            rock.shape = Shape::Boulder;
            rock.yaw = yaw;
            solids.push(rock);
        }

        // From among the houses out of the gate, and winding north.
        let road: Vec<_> = (0..23)
            .map(|step| {
                let north = 56.0 - step as f32 * 4.5;
                let winding = ((NORTH - 6.0 - north) / 12.0).clamp(0.0, 1.0);
                Vec2::new((north / 13.0).sin() * 4.0 * winding, north)
            })
            .collect();
        let half_extents = Vec2::new(44.0, 76.0);
        let grounds = Rect::from_center_half_size(
            Vec2::new(0.0, NORTH + DEPTH / 2.0),
            Vec2::new(WIDTH, DEPTH) / 2.0,
        );
        /// Metres between trees, at the closest.
        const SPACING: f32 = 4.6;
        let columns = (half_extents.x / SPACING) as i32;
        let rows = (half_extents.y / SPACING) as i32;
        for column in -columns..=columns {
            for row in -rows..=rows {
                let chance = |salt: f32| {
                    let mixed = column as f32 * 12.99 + row as f32 * 78.23 + salt * 37.7;
                    (mixed.sin() * 43758.55).rem_euclid(1.0)
                };
                let jitter = Vec2::new(chance(1.0), chance(2.0)) - 0.5;
                let place = (Vec2::new(column as f32, row as f32) + jitter * 0.65) * SPACING;
                // Thin near the village, thick by the time spiders come.
                let depth = ((NORTH - place.y) / 70.0).clamp(0.0, 1.0);
                let clear = place.abs().cmpgt(half_extents - 1.0).any()
                    || grounds.inflate(3.0).contains(place)
                    || off_road(&road, place) < 3.2
                    || LAIRS
                        .iter()
                        .any(|(_, lair, room)| lair.distance(place) < *room)
                    || solids
                        .iter()
                        .any(|rock| rock.centre.xz().distance(place) < 2.5);
                if !clear && chance(3.0) < 0.30 + 0.45 * depth {
                    let variety = (chance(4.0) * 4.0) as u8;
                    props.push(Prop {
                        kind: PropKind::Pine(variety),
                        place,
                        yaw: chance(5.0) * std::f32::consts::TAU,
                    });
                }
            }
        }

        Self {
            half_extents,
            start: Vec3::new(0.0, 0.0, 47.0),
            solids,
            props,
            bystanders: vec![Vec3::new(4.5, 0.0, 43.0)],
            partners: vec![Vec3::new(-3.0, 0.0, 55.0)],
            lairs: LAIRS
                .iter()
                .map(|(species, lair, _)| (*species, Vec3::new(lair.x, 0.0, lair.y)))
                .collect(),
            haven: Some(grounds),
            road,
        }
    }
}

fn off_road(road: &[Vec2], place: Vec2) -> f32 {
    road.windows(2)
        .map(|part| {
            let along = part[1] - part[0];
            let nearest = (place - part[0]).dot(along) / along.length_squared();
            (part[0] + along * nearest.clamp(0.0, 1.0)).distance(place)
        })
        .fold(f32::MAX, f32::min)
}

impl Default for Level {
    fn default() -> Self {
        Self::village()
    }
}

pub(super) fn spawn_level(mut commands: Commands, level: Res<Level>) {
    const FLOOR_DEPTH: f32 = 1.0;
    let size = level.half_extents * 2.0;
    commands.spawn((
        Name::new("Floor"),
        RigidBody::Static,
        Collider::cuboid(size.x, FLOOR_DEPTH, size.y),
        avian3d::prelude::Position(Vec3::NEG_Y * FLOOR_DEPTH / 2.0),
    ));

    let unmoving = |solid: &Solid| {
        let Some(collider) = solid.collider() else {
            error!("no volume in {solid:?}");
            return None;
        };
        Some((
            RigidBody::Static,
            collider,
            avian3d::prelude::Position(solid.centre),
            Rotation(solid.rotation()),
        ))
    };
    for solid in &level.solids {
        if let Some(body) = unmoving(solid) {
            commands.spawn((Name::new("Solid"), *solid, body));
        }
    }
    for prop in &level.props {
        commands.spawn((Name::new("Prop"), *prop));
        for body in prop.solids().iter().filter_map(unmoving) {
            commands.spawn((Name::new("Part of a prop"), body));
        }
    }
    // The gate is open to people only.
    if let Some(haven) = level.haven {
        const THICK: f32 = 0.6;
        let middle = haven.center();
        let size = haven.size();
        for (along, width, turned) in [
            (Vec2::new(middle.x, haven.min.y), size.x, false),
            (Vec2::new(middle.x, haven.max.y), size.x, false),
            (Vec2::new(haven.min.x, middle.y), size.y, true),
            (Vec2::new(haven.max.x, middle.y), size.y, true),
        ] {
            let mut ward = Solid::block(along, Vec3::new(width, 6.0, THICK));
            ward.yaw = if turned { FRAC_PI_2 } else { 0.0 };
            if let Some(body) = unmoving(&ward) {
                commands.spawn((
                    Name::new("Ward"),
                    body,
                    CollisionLayers::new(Layer::Ward, LayerMask::ALL),
                ));
            }
        }
    }

    let standing_after = |after, place| (Position(place), Revives { after, home: place });
    let standing = |place| standing_after(4.0, place);
    commands.spawn((
        Player,
        Weapon::sword(),
        standing(level.start),
        Name::new("Player"),
    ));
    for &place in &level.bystanders {
        commands.spawn((Bystander::default(), standing(place), Name::new("Villager")));
    }
    for &place in &level.partners {
        commands.spawn((
            Sparring::default(),
            Weapon::sword(),
            // Slow enough to read and answer.
            Tempo(0.7),
            standing(place),
            Name::new("Training partner"),
        ));
    }
    for &(species, place) in &level.lairs {
        // Long enough to walk away from a beast that was beaten.
        let lurking = standing_after(20.0, place);
        match species {
            Species::Human => error!("people don't live in lairs"),
            Species::Wolf => {
                commands.spawn((hunting::wolf(), lurking, Name::new("Qi wolf")));
            }
            Species::Bull => {
                commands.spawn((hunting::bull(), lurking, Name::new("Qi bull")));
            }
            Species::Bat => {
                commands.spawn((hunting::bat(), lurking, Name::new("Qi bat")));
            }
            Species::Spider => {
                commands.spawn((hunting::spider(), lurking, Name::new("Qi spider")));
            }
            Species::Dragon => {
                commands.spawn((hunting::dragon(), lurking, Name::new("Dragon")));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_starts_inside_something() {
        let level = Level::default();
        let parts: Vec<_> = level.props.iter().flat_map(Prop::solids).collect();
        let people = [&level.bystanders[..], &level.partners, &[level.start]].concat();
        let beasts = level.lairs.iter().map(|(_, place)| *place);
        for place in people.into_iter().chain(beasts) {
            for solid in parts.iter().chain(&level.solids) {
                let near = solid.rotation().inverse() * (place - solid.centre);
                let clear = near.xz().abs() - solid.size.xz() / 2.0;
                assert!(clear.max_element() > 0.8, "{place} in {solid:?}");
            }
        }
        let pines = |prop: &&Prop| matches!(prop.kind, PropKind::Pine(_));
        assert!(level.props.iter().filter(pines).count() > 100);
    }

    #[test]
    fn only_the_village_is_a_haven() {
        let level = Level::default();
        assert!(level.is_haven(level.start));
        assert!(level.bystanders.iter().all(|&place| level.is_haven(place)));
        assert!(level.lairs.iter().all(|&(_, place)| !level.is_haven(place)));
    }
}
