//! Moves characters through the solid world. Avian answers what a body would
//! hit; how that affects the character is decided here.

use avian3d::prelude::{
    Collider, CollisionLayers, LayerMask, MoveAndSlide, MoveAndSlideConfig,
    MoveAndSlideHitResponse, PhysicsLayer, RigidBody, Rotation, SpatialQueryFilter,
};
use bevy::prelude::*;

use super::{Body, Character, Facing, Level, Position, Species, Velocity};

/// The gap kept between a body and whatever it touches, in metres.
const SKIN: f32 = 0.01;

/// What there is to bump into.
#[derive(PhysicsLayer, Clone, Copy, Debug, Default)]
pub(super) enum Layer {
    /// Ground, walls and trees.
    #[default]
    Solid,
    /// Whoever stands on the ground.
    Walker,
    /// Whoever is on the wing. In nobody's way.
    Flier,
    /// What only beasts can't pass.
    Ward,
}

/// What stops this kind of body.
fn obstacles(species: Species) -> LayerMask {
    let mut mask = LayerMask::from(Layer::Solid);
    if !species.anatomy().flies {
        mask |= Layer::Walker;
    }
    if species != Species::Human {
        mask |= Layer::Ward;
    }
    mask
}

#[derive(Resource, Clone, Debug)]
pub struct GroundRules {
    /// Metres per second gained each second while falling.
    pub gravity: f32,
    /// Steepest slope that can be walked on, in radians.
    pub max_slope: f32,
    /// Drops up to this many metres are stepped down instead of fallen.
    pub step_down: f32,
}

impl Default for GroundRules {
    fn default() -> Self {
        Self {
            gravity: 20.0,
            max_slope: 45_f32.to_radians(),
            step_down: 0.3,
        }
    }
}

/// What a character is standing on.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub enum Footing {
    /// On walkable ground with this upward normal.
    Ground(Vec3),
    /// In the air or on a slope too steep to stand on, going down at `speed`
    /// metres per second. Negative while jumping up.
    Falling { speed: f32 },
    /// Not checked yet.
    #[default]
    Unknown,
}

/// Gives each new character a solid body.
pub(super) fn embody(
    added: On<Add<Character>>,
    bodies: Query<(&Species, &Body, &Position, &Facing)>,
    mut commands: Commands,
) {
    let entity = added.event().entity;
    let Ok((species, body, position, facing)) = bodies.get(entity) else {
        return;
    };
    commands
        .entity(entity)
        .insert(solid_body(*species, body, *position, *facing));
}

/// What makes a character solid.
pub(super) fn solid_body(
    species: Species,
    body: &Body,
    position: Position,
    facing: Facing,
) -> impl Bundle {
    let layer = if species.anatomy().flies {
        Layer::Flier
    } else {
        Layer::Walker
    };
    // Thinner by the skin, so that feet rest exactly on the ground.
    let upright = Collider::capsule(body.radius - SKIN, body.height - 2.0 * body.radius);
    let shape = match body.trunk {
        None => upright,
        Some(trunk) => {
            let up = Vec3::Y * (trunk.height - body.height / 2.0);
            let lying = Collider::capsule_endpoints(
                trunk.radius,
                up - Vec3::Z * (trunk.front - trunk.radius),
                up + Vec3::Z * (trunk.back - trunk.radius),
            );
            Collider::compound(vec![
                (Vec3::ZERO, Quat::IDENTITY, upright),
                (Vec3::ZERO, Quat::IDENTITY, lying),
            ])
        }
    };
    (
        RigidBody::Kinematic,
        shape,
        CollisionLayers::new(layer, LayerMask::ALL),
        avian3d::prelude::Position(body.centre(position)),
        Rotation(turned(body, facing)),
    )
}

/// How a body's shape is turned. An upright one looks the same from all sides.
fn turned(body: &Body, facing: Facing) -> Quat {
    match body.trunk {
        None => Quat::IDENTITY,
        Some(_) => Quat::from_rotation_y(facing.0),
    }
}

type Mover = (
    (Entity, &'static Species),
    &'static mut Position,
    &'static mut Velocity,
    &'static mut Footing,
    &'static Body,
    &'static Facing,
    &'static Collider,
);

pub(super) fn move_bodies(
    time: Res<Time>,
    level: Res<Level>,
    rules: Res<GroundRules>,
    world: MoveAndSlide,
    mut movers: Query<Mover>,
) {
    let dt = time.delta_secs();
    let least_upright = rules.max_slope.cos();
    let config = MoveAndSlideConfig {
        skin_width: SKIN,
        ..default()
    };

    for ((entity, species), mut position, mut velocity, mut footing, body, facing, collider) in
        &mut movers
    {
        let turn = turned(body, *facing);
        let ground = match *footing {
            Footing::Ground(normal) => Some(normal),
            _ => None,
        };
        // Standing still costs nothing and can't be nudged about.
        if ground.is_some() && velocity.0 == Vec2::ZERO {
            continue;
        }

        let motion = match (ground, *footing) {
            (Some(normal), _) => along_ground(velocity.0, normal),
            (None, Footing::Falling { speed }) => {
                Vec3::new(velocity.0.x, -speed - rules.gravity * dt, velocity.0.y)
            }
            (None, _) => Vec3::new(velocity.0.x, 0.0, velocity.0.y),
        };

        let filter =
            SpatialQueryFilter::from_excluded_entities([entity]).with_mask(obstacles(*species));
        let mut blocked = false;
        let moved = world.move_and_slide(
            collider,
            body.centre(*position),
            turn,
            motion,
            time.delta(),
            &config,
            &filter,
            |hit| {
                if hit.normal.y < least_upright {
                    blocked = true;
                    // Treat steep slopes as walls, or walking would climb them.
                    let flat = Vec3::new(hit.normal.x, 0.0, hit.normal.z);
                    if ground.is_some()
                        && hit.normal.y > 0.0
                        && let Ok(wall) = Dir3::new(flat)
                    {
                        *hit.normal = wall;
                    }
                }
                MoveAndSlideHitResponse::Accept
            },
        );
        if blocked {
            let speed = velocity.0.length();
            velocity.0 = moved.projected_velocity.xz().clamp_length_max(speed);
        }
        position.0 = moved.position - body.centre(Position::default());

        // Keep the whole body on the ground, not just its centre. Lose the
        // speed that pushed into an edge; keep sliding along it.
        let limit = (level.half_extents - body.radius).max(Vec2::ZERO);
        let wanted = position.0.xz();
        let inside = wanted.clamp(-limit, limit);
        velocity.0 = Vec2::select(inside.cmpeq(wanted), velocity.0, Vec2::ZERO);
        position.0.x = inside.x;
        position.0.z = inside.y;

        // Follow the ground down slopes, but don't pull a falling body to it.
        let reach = if ground.is_some() {
            rules.step_down
        } else {
            SKIN
        };
        let below = world.cast_move(
            collider,
            body.centre(*position),
            turn,
            Vec3::NEG_Y * reach,
            SKIN,
            &filter,
        );
        *footing = match below {
            Some(hit) if hit.normal1.y >= least_upright => {
                position.0.y -= hit.distance;
                Footing::Ground(hit.normal1)
            }
            _ if ground.is_some() => Footing::Falling { speed: 0.0 },
            _ => {
                let speed = -moved.projected_velocity.y;
                // Only a jump goes up; sliding along something never does.
                let rising = matches!(*footing, Footing::Falling { speed } if speed < 0.0);
                Footing::Falling {
                    speed: if rising { speed } else { speed.max(0.0) },
                }
            }
        };
    }
}

type Placed = (
    &'static Position,
    &'static Facing,
    &'static Body,
    &'static mut avian3d::prelude::Position,
    &'static mut Rotation,
);

type Shifted = Or<(Changed<Position>, Changed<Facing>)>;

/// Moves each character's solid body to where the character now is.
pub(super) fn place_colliders(mut bodies: Query<Placed, Shifted>) {
    for (position, facing, body, mut collider, mut rotation) in &mut bodies {
        collider.0 = body.centre(*position);
        rotation.0 = turned(body, *facing);
    }
}

/// Tilts ground movement to follow a slope at the same speed.
fn along_ground(velocity: Vec2, normal: Vec3) -> Vec3 {
    let rise = -(velocity.x * normal.x + velocity.y * normal.z) / normal.y;
    Vec3::new(velocity.x, rise, velocity.y).normalize_or_zero() * velocity.length()
}
