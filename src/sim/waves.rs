//! Qi and wind thrown through the air. They follow the same rule as blades:
//! whoever is touched is hit, once, unless something solid was in the way.

use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;

use super::{
    Action, Facing, Hit, Joint, Pose, Position, Species, Weapon,
    collision::Layer,
    combat::{Blow, Blows},
    contact,
    weapon::Force,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaveKind {
    /// Qi off the edge of a sword. Anything solid stops it.
    Sword,
    /// Wind, which blows on past whatever it can't move.
    Wind,
}

/// A line of force that moves straight ahead.
#[derive(Clone, Copy, Debug)]
pub struct Wave {
    pub kind: WaveKind,
    /// Its two ends, as metres to the right of its path and up from the ground.
    pub ends: (Vec2, Vec2),
    /// Metres from the line to its surface.
    pub girth: f32,
    /// Metres ahead of the thrower at which it begins and ends.
    pub start: f32,
    pub range: f32,
    pub speed: f32,
    /// Metres that each end moves outwards for each metre travelled.
    pub spread: f32,
    pub force: Force,
}

/// A wave on its way.
#[derive(Component, Clone, Debug)]
pub struct Flying {
    pub wave: Wave,
    pub thrower: Entity,
    /// Where the thrower's feet were.
    pub from: Vec3,
    pub heading: Facing,
    /// Metres ahead of there, now and one tick ago.
    pub ahead: f32,
    pub before: f32,
    struck: Vec<Entity>,
}

impl Flying {
    /// Its two ends in the world, once it is `ahead` metres on its way.
    pub fn ends(&self, ahead: f32) -> (Vec3, Vec3) {
        let turn = Quat::from_rotation_y(self.heading.0);
        let wider = self.wave.spread * (ahead - self.wave.start);
        let place = |end: Vec2| {
            let across = end.x + end.x.signum() * wider;
            self.from + turn * Vec3::new(across, end.y, -ahead)
        };
        (place(self.wave.ends.0), place(self.wave.ends.1))
    }

    fn way(&self) -> Vec3 {
        let way = self.heading.direction();
        Vec3::new(way.x, 0.0, way.y)
    }
}

type Thrower = (
    Entity,
    &'static Weapon,
    &'static Action,
    &'static Position,
    &'static Facing,
);

/// Lets go of a wave when a swing gets to where it throws one.
pub(super) fn throw(throwers: Query<Thrower>, mut commands: Commands) {
    for (thrower, weapon, action, position, facing) in &throwers {
        let Action::Swinging {
            attack,
            elapsed,
            before,
            ..
        } = action
        else {
            continue;
        };
        for &(at, wave) in weapon.attack(*attack).throws {
            if *before < at && at <= *elapsed {
                commands.spawn((
                    Name::new("Wave"),
                    Flying {
                        wave,
                        thrower,
                        from: position.0,
                        heading: *facing,
                        ahead: wave.start,
                        before: wave.start,
                        struck: Vec::new(),
                    },
                ));
            }
        }
    }
}

type Target = (
    Entity,
    &'static Species,
    &'static Pose,
    &'static Position,
    &'static Action,
);

/// Moves every wave along and finds whom it touches on the way.
pub(super) fn sweep(
    time: Res<Time>,
    space: SpatialQuery,
    mut waves: Query<(Entity, &mut Flying)>,
    targets: Query<Target>,
    mut blows: ResMut<Blows>,
    mut commands: Commands,
) {
    /// Looks this many times along a wave's path each tick.
    const LOOKS: usize = 5;
    /// Metres around a body in which any of its limbs may be.
    const BULK: f32 = 5.0;
    let solid = SpatialQueryFilter::from_mask(Layer::Solid);

    for (entity, mut flying) in &mut waves {
        let wave = flying.wave;
        flying.before = flying.ahead;
        if flying.before >= wave.range {
            commands.entity(entity).despawn();
            continue;
        }
        flying.ahead = (flying.ahead + wave.speed * time.delta_secs()).min(wave.range);
        let way = flying.way();
        let blocked = |from: Vec3, to: Vec3| {
            Dir3::new_and_length(to - from).is_ok_and(|(way, length)| {
                space.cast_ray(from, way, length, true, &solid).is_some()
            })
        };
        if wave.kind == WaveKind::Sword {
            let middle = |ends: (Vec3, Vec3)| ends.0.midpoint(ends.1);
            let start = flying.from + Vec3::Y * (wave.ends.0.y + wave.ends.1.y) / 2.0;
            // From the thrower on at first, or it could begin beyond a wall.
            let last = if flying.before == wave.start {
                start
            } else {
                middle(flying.ends(flying.before))
            };
            if blocked(last, middle(flying.ends(flying.ahead))) {
                commands.entity(entity).despawn();
                continue;
            }
        }

        for look in 1..=LOOKS {
            let part = look as f32 / LOOKS as f32;
            let ends = flying.ends(flying.before.lerp(flying.ahead, part));
            for (target, species, pose, position, action) in &targets {
                let near = ends.0.distance(ends.1) / 2.0 + BULK;
                if target == flying.thrower
                    || matches!(action, Action::Dead { .. })
                    || flying.struck.contains(&target)
                    || ends.0.midpoint(ends.1).distance(position.0) > near
                {
                    continue;
                }
                let limbs = species.anatomy().limbs;
                let Some(contact) = contact::touch(ends, wave.girth, limbs, pose, part) else {
                    continue;
                };
                // Whoever stands behind something is sheltered: followed back
                // along the wave's own path, not to where it was thrown.
                let reached = match wave.kind {
                    WaveKind::Sword => contact.point,
                    WaveKind::Wind => pose.at(Joint::Chest, part),
                };
                let back = (reached - flying.from).dot(way) - wave.start * 0.5;
                if blocked(reached - way * back.max(0.0), reached) {
                    continue;
                }
                flying.struck.push(target);
                blows.landed.push(Blow {
                    hit: Hit {
                        attacker: flying.thrower,
                        target,
                        damage: wave.force.damage,
                        part: contact.part,
                        point: contact.point,
                        direction: way,
                        weight: wave.force.weight,
                        swiftness: 1.0,
                    },
                    cut: None,
                    push: flying.heading.direction() * wave.force.push,
                    heavy: wave.force.heavy,
                    parried: false,
                    earns: false,
                });
            }
        }
    }
}
