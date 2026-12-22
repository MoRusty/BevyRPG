//! What the world is made of: the platform, solid shapes on it, and who
//! stands there. Physics reads this to block movement and the view to draw it.

use std::f32::consts::PI;

use avian3d::prelude::{Collider, RigidBody, Rotation};
use bevy::prelude::*;

use super::{Bystander, Player, Position, Revives, Sparring, Tempo, Weapon, hunting};

/// The floor: a rectangle centred on the origin with its surface at `y = 0`.
/// Nobody can leave it.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Platform {
    /// Half the size along X and Z.
    pub half_extents: Vec2,
}

impl Default for Platform {
    fn default() -> Self {
        Self {
            half_extents: Vec2::splat(20.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Block,
    /// A wedge that rises from nothing to full height along its own +X.
    Ramp,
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
    /// A block standing on the platform at `ground`, given as X and Z.
    pub fn block(ground: Vec2, size: Vec3) -> Self {
        Self::standing(Shape::Block, ground, size, 0.0)
    }

    /// A ramp standing on the platform at `ground`, given as X and Z.
    pub fn ramp(ground: Vec2, size: Vec3, yaw: f32) -> Self {
        Self::standing(Shape::Ramp, ground, size, yaw)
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

#[derive(Resource, Clone, Debug)]
pub struct Level {
    pub solids: Vec<Solid>,
    /// Where bystanders stand.
    pub bystanders: Vec<Vec3>,
    /// Where armed training partners stand.
    pub partners: Vec<Vec3>,
    /// Where qi beasts have their lairs.
    pub wolves: Vec<Vec3>,
    pub bulls: Vec<Vec3>,
}

impl Level {
    pub fn empty() -> Self {
        Self {
            solids: Vec::new(),
            bystanders: Vec::new(),
            partners: Vec::new(),
            wolves: Vec::new(),
            bulls: Vec::new(),
        }
    }
}

impl Default for Level {
    /// The practice course.
    fn default() -> Self {
        Self {
            solids: vec![
                // A raised level with a gentle ramp up to it.
                Solid::block(Vec2::new(-7.0, -6.0), Vec3::new(6.0, 1.5, 5.0)),
                Solid::ramp(Vec2::new(-2.0, -6.0), Vec3::new(4.0, 1.5, 2.5), PI),
                // A slope too steep to climb.
                Solid::ramp(Vec2::new(5.0, -7.0), Vec3::new(1.2, 1.8, 3.0), 0.0),
                // A pillar, and two walls meeting in a corner.
                Solid::block(Vec2::new(3.0, -2.0), Vec3::new(0.8, 2.6, 0.8)),
                Solid::block(Vec2::new(5.0, 4.0), Vec3::new(6.0, 2.2, 0.4)),
                Solid::block(Vec2::new(7.8, 1.8), Vec3::new(0.4, 2.2, 4.0)),
            ],
            bystanders: vec![Vec3::new(2.0, 0.0, 7.0)],
            partners: vec![Vec3::new(-3.0, 0.0, 3.0)],
            wolves: vec![Vec3::new(-13.0, 0.0, 11.0)],
            bulls: vec![Vec3::new(13.0, 0.0, 13.0)],
        }
    }
}

pub(super) fn spawn_level(mut commands: Commands, platform: Res<Platform>, level: Res<Level>) {
    const FLOOR_DEPTH: f32 = 1.0;
    let size = platform.half_extents * 2.0;
    commands.spawn((
        Name::new("Floor"),
        RigidBody::Static,
        Collider::cuboid(size.x, FLOOR_DEPTH, size.y),
        avian3d::prelude::Position(Vec3::NEG_Y * FLOOR_DEPTH / 2.0),
    ));

    for solid in &level.solids {
        let Some(collider) = solid.collider() else {
            error!("no volume in {solid:?}");
            continue;
        };
        commands.spawn((
            Name::new("Solid"),
            *solid,
            RigidBody::Static,
            collider,
            avian3d::prelude::Position(solid.centre),
            Rotation(solid.rotation()),
        ));
    }

    let standing_after = |after, place| (Position(place), Revives { after, home: place });
    let standing = |place| standing_after(4.0, place);
    // Long enough to walk away from a beast that was beaten.
    let lurking = |place| standing_after(12.0, place);
    commands.spawn((
        Player,
        Weapon::sword(),
        standing(Vec3::ZERO),
        Name::new("Player"),
    ));
    for &place in &level.bystanders {
        commands.spawn((
            Bystander::default(),
            standing(place),
            Name::new("Bystander"),
        ));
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
    for &place in &level.wolves {
        commands.spawn((hunting::wolf(), lurking(place), Name::new("Qi wolf")));
    }
    for &place in &level.bulls {
        commands.spawn((hunting::bull(), lurking(place), Name::new("Qi bull")));
    }
}
