//! Swords of qi. They gather around whoever called them, pick someone out and
//! fly at them. Like any blade they only hurt whom they touch, and anything
//! solid stops them.

use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;

use super::{
    Action, Facing, Hit, Pose, Position, Species, Weapon,
    collision::Layer,
    combat::{Blow, Blows},
    contact,
    poses::Joint,
    weapon::Force,
};

/// Many swords called at once.
#[derive(Clone, Copy, Debug)]
pub struct Volley {
    pub count: usize,
    /// Seconds from being called until the first flies, and between each and
    /// the next.
    pub hover: f32,
    pub apart: f32,
    pub speed: f32,
    /// Radians per second that one can turn after its target.
    pub turning: f32,
    /// Metres within which they find a target.
    pub range: f32,
    /// Seconds in flight before one fades.
    pub lasts: f32,
    pub force: Force,
}

/// One of them.
#[derive(Component, Clone, Debug)]
pub struct FlyingSword {
    pub volley: Volley,
    pub index: usize,
    pub owner: Entity,
    /// Its middle, and where its point is headed, now and one tick ago.
    pub middle: Vec3,
    pub way: Vec3,
    pub before: (Vec3, Vec3),
    /// Seconds since it was called.
    pub age: f32,
    pub target: Option<Entity>,
    pub stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Hovering,
    Flying,
    /// Stuck in something, for this many seconds so far.
    Spent(f32),
}

impl FlyingSword {
    pub const LENGTH: f32 = 1.15;
    /// Seconds that one stays where it struck.
    pub const LINGER: f32 = 1.1;

    fn ends(&self, part: f32) -> (Vec3, Vec3) {
        let middle = self.before.0.lerp(self.middle, part);
        let half = self.before.1.lerp(self.way, part).normalize_or_zero() * Self::LENGTH / 2.0;
        (middle - half, middle + half)
    }

    /// Its place in the fan behind its owner, and which way it points there.
    fn perch(&self, feet: Vec3, facing: Facing) -> (Vec3, Vec3) {
        let share = (self.index as f32 + 0.5) / self.volley.count as f32 * 2.0 - 1.0;
        let angle = share * 1.75;
        let out = Vec3::new(angle.sin(), angle.cos(), 0.0);
        // Every other one stands further back, in a second row.
        let row = (self.index % 2) as f32;
        let turn = Quat::from_rotation_y(facing.0);
        let bob = (self.age * 3.0 + self.index as f32).sin() * 0.05;
        let place = Vec3::new(0.0, 1.75 + bob, 0.55 + 0.35 * row) + out * (1.35 + 0.5 * row);
        (feet + turn * place, turn * (out + Vec3::NEG_Z * 0.25))
    }
}

type Caller = (
    Entity,
    &'static Weapon,
    &'static Action,
    &'static Position,
    &'static Facing,
);

pub(super) fn call(callers: Query<Caller>, mut commands: Commands) {
    for (owner, weapon, action, position, facing) in &callers {
        let Action::Swinging {
            attack,
            elapsed,
            before,
            ..
        } = action
        else {
            continue;
        };
        let Some((at, volley)) = weapon.attack(*attack).volley else {
            continue;
        };
        if !(*before < at && at <= *elapsed) {
            continue;
        }
        for index in 0..volley.count {
            let mut sword = FlyingSword {
                volley,
                index,
                owner,
                middle: Vec3::ZERO,
                way: Vec3::Y,
                before: default(),
                age: 0.0,
                target: None,
                stage: Stage::Hovering,
            };
            (sword.middle, sword.way) = sword.perch(position.0, *facing);
            sword.before = (sword.middle, sword.way);
            commands.spawn((Name::new("Flying sword"), sword));
        }
    }
}

type Target = (
    Entity,
    &'static Species,
    &'static Pose,
    &'static Position,
    &'static Action,
    &'static Facing,
    Has<Weapon>,
);

/// Whom the swords go for: armed and alive, the best aligned first. Several
/// share the swords between them.
fn picked(sword: &FlyingSword, targets: &Query<Target>) -> Option<Entity> {
    let (.., owner_at, _, facing, _) = targets.get(sword.owner).ok()?;
    let ahead = facing.direction();
    let mut found: Vec<_> = targets
        .iter()
        .filter(|(target, .., action, _, armed)| {
            *armed && *target != sword.owner && !matches!(action, Action::Dead { .. })
        })
        .filter_map(|(target, _, _, there, ..)| {
            let way = (there.0 - owner_at.0).xz();
            let aim = way.normalize_or_zero().dot(ahead);
            (way.length() < sword.volley.range && aim > 0.35)
                .then_some((target, way.length() * (2.0 - aim)))
        })
        .collect();
    found.sort_by(|a, b| a.1.total_cmp(&b.1));
    found.truncate(4);
    found
        .get(sword.index % found.len().max(1))
        .map(|(target, _)| *target)
}

pub(super) fn fly(
    time: Res<Time>,
    space: SpatialQuery,
    mut swords: Query<(Entity, &mut FlyingSword)>,
    targets: Query<Target>,
    mut blows: ResMut<Blows>,
    mut commands: Commands,
) {
    /// Metres from the middle of the blade to its surface.
    const GIRTH: f32 = 0.05;
    const LOOKS: usize = 5;
    let dt = time.delta_secs();
    let solid = SpatialQueryFilter::from_mask(Layer::Solid);
    for (entity, mut sword) in &mut swords {
        sword.age += dt;
        sword.before = (sword.middle, sword.way);
        match sword.stage {
            Stage::Spent(seconds) if seconds > FlyingSword::LINGER => {
                commands.entity(entity).despawn();
                continue;
            }
            Stage::Spent(seconds) => {
                sword.stage = Stage::Spent(seconds + dt);
                continue;
            }
            Stage::Hovering => {
                let Ok((_, _, _, feet, action, facing, _)) = targets.get(sword.owner) else {
                    commands.entity(entity).despawn();
                    continue;
                };
                // They fall apart with whoever holds them up.
                if matches!(action, Action::Dead { .. }) {
                    commands.entity(entity).despawn();
                    continue;
                }
                let (place, mut way) = sword.perch(feet.0, *facing);
                let ahead = facing.direction();
                let launch = sword.volley.hover + sword.volley.apart * sword.index as f32;
                let left = launch - sword.age;
                if sword.target.is_none() && left < 0.3 {
                    sword.target = picked(&sword, &targets);
                }
                let mark = sword
                    .target
                    .and_then(|target| targets.get(target).ok())
                    .map_or(
                        feet.0 + Vec3::new(ahead.x, 0.0, ahead.y) * 9.0,
                        |(_, _, pose, ..)| pose.at(Joint::Chest, 1.0),
                    );
                // Points at its mark just before it goes.
                let aimed = 1.0 - (left / 0.3).clamp(0.0, 1.0);
                way = way
                    .normalize_or(Vec3::Y)
                    .lerp((mark - place).normalize_or(Vec3::Y), aimed * aimed);
                sword.middle = place;
                sword.way = way.normalize_or(Vec3::Y);
                if left <= 0.0 {
                    sword.stage = Stage::Flying;
                }
                continue;
            }
            Stage::Flying => {}
        }

        let launch = sword.volley.hover + sword.volley.apart * sword.index as f32;
        if sword.age - launch > sword.volley.lasts {
            commands.entity(entity).despawn();
            continue;
        }
        if let Some((_, _, pose, _, action, ..)) =
            sword.target.and_then(|target| targets.get(target).ok())
            && !matches!(action, Action::Dead { .. })
        {
            let wanted = (pose.at(Joint::Chest, 1.0) - sword.middle).normalize_or(sword.way);
            let off = sword.way.angle_between(wanted);
            if off > 1e-4 {
                let share = (sword.volley.turning * dt / off).min(1.0);
                sword.way = sword.way.slerp(wanted, share).normalize_or(wanted);
            }
        }
        let step = sword.way * sword.volley.speed * dt;
        sword.middle += step;

        let mut struck = None;
        for look in 1..=LOOKS {
            let part = look as f32 / LOOKS as f32;
            let ends = sword.ends(part);
            struck = targets
                .iter()
                .filter(|(target, _, _, there, action, ..)| {
                    *target != sword.owner
                        && !matches!(action, Action::Dead { .. })
                        && there.0.distance(sword.middle) < 6.0
                })
                .find_map(|(target, species, pose, ..)| {
                    contact::touch(ends, GIRTH, species.anatomy().limbs, pose, part)
                        .map(|contact| (target, contact))
                });
            if struck.is_some() {
                break;
            }
        }
        let from = sword.before.0;
        let tip = sword.ends(1.0).1;
        if let Ok((way, length)) = Dir3::new_and_length(tip - from)
            && let Some(wall) = space.cast_ray(from, way, length, true, &solid)
            && struck
                .as_ref()
                .is_none_or(|(_, contact)| contact.point.distance(from) > wall.distance)
        {
            sword.middle = from + *way * (wall.distance - FlyingSword::LENGTH * 0.25);
            sword.stage = Stage::Spent(0.0);
            continue;
        }
        if let Some((target, contact)) = struck {
            let force = sword.volley.force;
            blows.landed.push(Blow {
                hit: Hit {
                    attacker: sword.owner,
                    target,
                    damage: force.damage,
                    part: contact.part,
                    point: contact.point,
                    direction: sword.way,
                    weight: force.weight,
                    swiftness: 1.0,
                },
                cut: None,
                push: sword.way.xz().normalize_or_zero() * force.push,
                heavy: force.heavy,
                parried: false,
                earns: false,
            });
            commands.entity(entity).despawn();
        }
    }
}
