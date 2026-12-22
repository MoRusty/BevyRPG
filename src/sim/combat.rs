//! Swinging, being hit, and falling. Everyone fights by these same rules, and
//! a swing hits whoever is in its way.

use avian3d::prelude::{Collider, SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;

use super::{Body, Character, Facing, Footing, LookIntent, Position, PreviousPosition};

#[derive(Component, Clone, Copy, Debug)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

impl Default for Health {
    fn default() -> Self {
        Self {
            current: 100.0,
            max: 100.0,
        }
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Stamina {
    pub current: f32,
    pub max: f32,
    /// Regained each second while resting.
    pub regain: f32,
    /// Seconds after an effort before it starts coming back.
    pub rest: f32,
    /// Seconds since the last effort.
    pub rested: f32,
}

impl Default for Stamina {
    fn default() -> Self {
        Self {
            current: 100.0,
            max: 100.0,
            regain: 35.0,
            rest: 0.8,
            rested: 0.0,
        }
    }
}

/// A weapon in hand and how one swing of it goes. Times are in seconds from
/// the start of the swing.
#[derive(Component, Clone, Copy, Debug)]
pub struct Weapon {
    pub damage: f32,
    pub stamina: f32,
    /// Metres from the wielder's middle to the tip.
    pub reach: f32,
    /// The arc covered, from right to left, in radians.
    pub sweep: f32,
    /// When the blade starts and stops cutting.
    pub cut: (f32, f32),
    /// When a queued swing may follow on.
    pub chain_at: f32,
    /// When the wielder is free to move again.
    pub done_at: f32,
    /// Forward speed during the cut.
    pub lunge: f32,
    /// Speed at which a victim is driven back.
    pub push: f32,
}

impl Weapon {
    /// Timed to match the sword swing animation.
    pub fn sword() -> Self {
        Self {
            damage: 25.0,
            stamina: 22.0,
            reach: 1.7,
            sweep: 160_f32.to_radians(),
            cut: (0.33, 0.48),
            chain_at: 0.80,
            done_at: 0.95,
            lunge: 3.0,
            push: 4.0,
        }
    }

    /// Where the blade points at `time`, in radians to the right of ahead.
    fn blade_angle(&self, time: f32) -> f32 {
        let (start, end) = self.cut;
        let progress = ((time - start) / (end - start)).clamp(0.0, 1.0);
        self.sweep * (0.5 - progress)
    }
}

/// Seconds for which a wanted attack stays queued. Zero means none is wanted.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct AttackIntent(pub f32);

/// What the whole body is busy with. `elapsed` is in seconds.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub enum Action {
    #[default]
    Free,
    Swinging {
        elapsed: f32,
        /// The direction the swing was committed to.
        heading: f32,
        /// Everyone this swing has already hit.
        struck: Vec<Entity>,
    },
    Staggered {
        elapsed: f32,
        push: Vec2,
    },
    Dead {
        elapsed: f32,
        push: Vec2,
    },
}

/// Seconds left of the brief freeze that gives a hit its weight.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct HitPause(pub f32);

/// Movement dictated by the current action, overriding what the character wants.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Commitment(pub Option<Drive>);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    pub facing: f32,
    pub velocity: Vec2,
}

/// Gets back up at `home` some time after dying.
#[derive(Component, Clone, Copy, Debug)]
pub struct Revives {
    pub after: f32,
    pub home: Vec3,
}

#[derive(Resource, Clone, Debug)]
pub struct CombatRules {
    pub hit_pause: f32,
    /// Seconds a victim can't act.
    pub stagger: f32,
    /// Seconds for which a victim is driven back.
    pub push: f32,
    /// Seconds before a corpse stops being in the way.
    pub corpse_solid: f32,
}

impl Default for CombatRules {
    fn default() -> Self {
        Self {
            hit_pause: 0.07,
            stagger: 0.45,
            push: 0.12,
            corpse_solid: 0.6,
        }
    }
}

/// Someone was struck.
#[derive(Message, Clone, Copy, Debug)]
pub struct Hit {
    pub attacker: Entity,
    pub target: Entity,
    pub damage: f32,
    /// Where the blow landed.
    pub point: Vec3,
}

type Fighter = (
    &'static mut Action,
    &'static mut AttackIntent,
    &'static mut Stamina,
    &'static mut HitPause,
    &'static mut Commitment,
    &'static Facing,
    &'static LookIntent,
    Option<&'static Weapon>,
);

/// Moves every action along and starts the ones that are wanted.
pub(super) fn advance(time: Res<Time>, rules: Res<CombatRules>, mut fighters: Query<Fighter>) {
    let dt = time.delta_secs();
    for (mut action, mut intent, mut stamina, mut pause, mut commitment, facing, look, weapon) in
        &mut fighters
    {
        if pause.0 > 0.0 {
            pause.0 -= dt;
            commitment.0 = Some(Drive {
                facing: facing.0,
                velocity: Vec2::ZERO,
            });
            continue;
        }

        stamina.rested += dt;
        if stamina.rested > stamina.rest {
            stamina.current = (stamina.current + stamina.regain * dt).min(stamina.max);
        }

        let finished = match action.as_mut() {
            Action::Free => false,
            Action::Swinging { elapsed, .. } => {
                *elapsed += dt;
                weapon.is_none_or(|weapon| {
                    *elapsed >= weapon.done_at || (intent.0 > 0.0 && *elapsed >= weapon.chain_at)
                })
            }
            Action::Staggered { elapsed, .. } => {
                *elapsed += dt;
                *elapsed >= rules.stagger
            }
            Action::Dead { elapsed, .. } => {
                *elapsed += dt;
                false
            }
        };
        if finished {
            *action = Action::Free;
        }

        if *action == Action::Free
            && intent.0 > 0.0
            && let Some(weapon) = weapon
            && stamina.current >= weapon.stamina
        {
            intent.0 = 0.0;
            stamina.current -= weapon.stamina;
            stamina.rested = 0.0;
            *action = Action::Swinging {
                elapsed: 0.0,
                heading: look.0.map_or(facing.0, |look| Facing::towards(look).0),
                struck: Vec::new(),
            };
        }
        intent.0 = (intent.0 - dt).max(0.0);

        commitment.0 = match action.as_ref() {
            Action::Free => None,
            Action::Swinging {
                elapsed, heading, ..
            } => {
                let cutting = weapon.filter(|w| (w.cut.0..w.cut.1).contains(elapsed));
                Some(Drive {
                    facing: *heading,
                    velocity: Facing(*heading).direction() * cutting.map_or(0.0, |w| w.lunge),
                })
            }
            Action::Staggered { elapsed, push } | Action::Dead { elapsed, push } => Some(Drive {
                facing: facing.0,
                velocity: if *elapsed < rules.push {
                    *push
                } else {
                    Vec2::ZERO
                },
            }),
        };
    }
}

type Combatant = (
    Entity,
    &'static Position,
    &'static Body,
    &'static Facing,
    Option<&'static Weapon>,
    &'static mut Action,
    &'static mut Health,
    &'static mut HitPause,
);

/// Finds whom each blade passed through this tick, and hurts them.
pub(super) fn strike(
    time: Res<Time>,
    rules: Res<CombatRules>,
    space: SpatialQuery,
    mut combatants: Query<Combatant>,
    mut hits: MessageWriter<Hit>,
) {
    /// Blades don't reach people this much higher or lower, in metres.
    const MAX_RISE: f32 = 1.2;
    let dt = time.delta_secs();
    let mut landed = Vec::new();

    for (attacker, position, body, facing, weapon, action, _, pause) in &combatants {
        let (
            Some(weapon),
            Action::Swinging {
                elapsed, struck, ..
            },
        ) = (weapon, action)
        else {
            continue;
        };
        let (start, end) = weapon.cut;
        if pause.0 > 0.0 || *elapsed < start || *elapsed - dt > end {
            continue;
        }
        let (from, to) = (
            weapon.blade_angle(*elapsed - dt),
            weapon.blade_angle(*elapsed),
        );

        for (target, target_position, target_body, _, _, target_action, _, _) in &combatants {
            if target == attacker
                || struck.contains(&target)
                || matches!(target_action, Action::Dead { .. })
            {
                continue;
            }
            let offset = target_position.0 - position.0;
            let distance = offset.xz().length();
            if offset.y.abs() > MAX_RISE || distance - target_body.radius > weapon.reach {
                continue;
            }
            // How wide the target looks from here, as an angle either side.
            let width = (target_body.radius / distance.max(target_body.radius)).asin();
            let angle = facing.direction().angle_to(offset.xz());
            if angle - width > from || angle + width < to {
                continue;
            }
            // Walls stop blades; other people don't.
            let chest = body.centre(*position);
            let gap = target_body.centre(*target_position) - chest;
            let blocked = Dir3::new_and_length(gap).is_ok_and(|(direction, length)| {
                space
                    .cast_ray_predicate(
                        chest,
                        direction,
                        length,
                        true,
                        &SpatialQueryFilter::default(),
                        &|entity| !combatants.contains(entity),
                    )
                    .is_some()
            });
            if blocked {
                continue;
            }
            let away = gap.xz().normalize_or(facing.direction());
            landed.push((
                Hit {
                    attacker,
                    target,
                    damage: weapon.damage,
                    point: chest + gap - (away * target_body.radius).extend(0.0).xzy(),
                },
                away * weapon.push,
            ));
        }
    }

    for (hit, push) in landed {
        if let Ok((.., mut action, _, mut pause)) = combatants.get_mut(hit.attacker) {
            if let Action::Swinging { struck, .. } = action.as_mut() {
                struck.push(hit.target);
            }
            pause.0 = rules.hit_pause;
        }
        if let Ok((.., mut action, mut health, mut pause)) = combatants.get_mut(hit.target) {
            health.current = (health.current - hit.damage).max(0.0);
            pause.0 = rules.hit_pause;
            let elapsed = 0.0;
            *action = if health.current > 0.0 {
                Action::Staggered { elapsed, push }
            } else {
                Action::Dead { elapsed, push }
            };
        }
        hits.write(hit);
    }
}

/// Lets people walk over the dead.
pub(super) fn settle_corpses(
    rules: Res<CombatRules>,
    corpses: Query<(Entity, &Action, &Footing), With<Collider>>,
    mut commands: Commands,
) {
    for (entity, action, footing) in &corpses {
        if let (Action::Dead { elapsed, .. }, Footing::Ground(_)) = (action, footing)
            && *elapsed > rules.corpse_solid
        {
            commands.entity(entity).remove::<Collider>();
        }
    }
}

type Fallen = (
    Entity,
    &'static Revives,
    &'static Body,
    &'static mut Action,
    &'static mut Health,
    &'static mut Position,
    &'static mut PreviousPosition,
);

pub(super) fn revive(mut fallen: Query<Fallen, With<Character>>, mut commands: Commands) {
    for (entity, revives, body, mut action, mut health, mut position, mut previous) in &mut fallen {
        if !matches!(*action, Action::Dead { elapsed, .. } if elapsed > revives.after) {
            continue;
        }
        *action = Action::Free;
        health.current = health.max;
        position.0 = revives.home;
        previous.0 = revives.home;
        commands.entity(entity).insert((
            super::collision::solid_body(body, *position),
            Footing::Unknown,
        ));
    }
}
