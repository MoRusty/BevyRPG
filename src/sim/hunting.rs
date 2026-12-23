//! How a qi beast hunts: keep a distance while sizing its prey up, then go
//! through its attacks, each from the distance it works at.

use bevy::prelude::*;

use super::{
    Action, ActionIntent, Agility, Body, Character, Facing, Handling, Health, Hit, Level,
    LookIntent, Move, MoveIntent, MoveSpeed, Player, Position, Posture, Realm, Revives, Species,
    Stamina, Velocity, Weapon, movement::Trunk,
};

/// One attack, and when to use it.
#[derive(Clone, Copy, Debug)]
pub struct Habit {
    pub attack: usize,
    /// Seconds of stalking before it.
    pub wait: f32,
    /// Metres from the prey at which it works, at least and at most.
    pub reach: (f32, f32),
}

#[derive(Component, Clone, Debug)]
#[require(Character)]
pub struct Hunter {
    pub prey: Option<Entity>,
    /// Gone through in turn. Uneven, so that it can't be counted out.
    pub habits: &'static [Habit],
    /// Attacks started or given up so far.
    pub turns: usize,
    /// Seconds until the next one. Below zero while trying to get to it.
    pub wait: f32,
    /// Metres within which someone becomes prey, and beyond which they got away.
    pub notices: f32,
    pub gives_up: f32,
    /// Metres from home beyond which nobody is worth going after.
    pub roams: f32,
    /// Metres kept from the prey while stalking, at least and at most.
    pub distance: (f32, f32),
    /// Fraction of full speed while stalking.
    pub pace: f32,
    /// How much of that goes into circling, and which way round.
    pub circling: f32,
    pub side: f32,
}

impl Hunter {
    fn habit(&self) -> Habit {
        self.habits[self.turns % self.habits.len()]
    }

    fn move_on(&mut self) {
        self.turns += 1;
        self.wait = self.habit().wait;
        self.side = -self.side;
    }
}

/// Fast and light. Circles, darts in to bite, and leaps from further off.
pub fn wolf() -> impl Bundle {
    const HABITS: [Habit; 5] = {
        const fn bite(wait: f32) -> Habit {
            Habit {
                attack: Weapon::BITE,
                wait,
                reach: (0.0, 1.95),
            }
        }
        const fn lunge(wait: f32) -> Habit {
            Habit {
                attack: Weapon::LUNGE,
                wait,
                reach: (2.8, 4.2),
            }
        }
        [lunge(1.4), bite(1.1), bite(0.3), lunge(1.7), bite(0.8)]
    };
    (
        (Species::Wolf, Posture::of(45.0)),
        Weapon::jaws(),
        Hunter {
            prey: None,
            habits: &HABITS,
            turns: 0,
            wait: HABITS[0].wait,
            notices: 8.0,
            gives_up: 14.0,
            roams: 24.0,
            distance: (3.0, 4.0),
            pace: 0.32,
            circling: 0.8,
            side: 1.0,
        },
        Body {
            radius: 0.28,
            height: 1.1,
            trunk: Some(Trunk {
                radius: 0.24,
                height: 0.80,
                front: 0.85,
                back: 0.62,
            }),
        },
        Health {
            current: 80.0,
            max: 80.0,
        },
        MoveSpeed(5.2),
        Handling {
            acceleration: 18.0,
            ..default()
        },
        Agility {
            turn_speed: 7.0,
            max_twist: 65_f32.to_radians(),
            pivot_at: 25_f32.to_radians(),
            ..default()
        },
    )
}

/// Slow and heavy. Turns to face its prey, gores whoever is close and charges
/// whoever is not.
pub fn bull() -> impl Bundle {
    const HABITS: [Habit; 4] = {
        const fn gore(wait: f32) -> Habit {
            Habit {
                attack: Weapon::GORE,
                wait,
                reach: (0.0, 2.3),
            }
        }
        const fn charge(wait: f32) -> Habit {
            Habit {
                attack: Weapon::CHARGE,
                wait,
                reach: (3.5, 9.0),
            }
        }
        [charge(1.2), gore(0.7), gore(1.1), charge(0.9)]
    };
    (
        (Species::Bull, Posture::of(95.0)),
        Weapon::horns(),
        Hunter {
            prey: None,
            habits: &HABITS,
            turns: 0,
            wait: HABITS[0].wait,
            notices: 9.0,
            gives_up: 15.0,
            roams: 22.0,
            distance: (0.0, 5.0),
            pace: 0.5,
            circling: 0.0,
            side: 1.0,
        },
        Body {
            radius: 0.45,
            height: 1.8,
            trunk: Some(Trunk {
                radius: 0.42,
                height: 1.15,
                front: 1.30,
                back: 1.20,
            }),
        },
        Health {
            current: 220.0,
            max: 220.0,
        },
        MoveSpeed(2.8),
        Handling {
            acceleration: 6.0,
            braking: 10.0,
            ..default()
        },
        Agility {
            turn_speed: 2.4,
            look_smoothing: 7.0,
            max_twist: 45_f32.to_radians(),
            pivot_at: 15_f32.to_radians(),
            ..default()
        },
    )
}

/// Hovers out of reach, then drops on its prey or spins past it.
pub fn bat() -> impl Bundle {
    const HABITS: [Habit; 5] = {
        const fn swoop(wait: f32) -> Habit {
            Habit {
                attack: Weapon::SWOOP,
                wait,
                reach: (2.0, 3.3),
            }
        }
        const fn wing(wait: f32) -> Habit {
            Habit {
                attack: Weapon::WING,
                wait,
                reach: (0.8, 2.3),
            }
        }
        [swoop(1.5), wing(1.2), swoop(0.9), swoop(1.8), wing(0.7)]
    };
    (
        (Species::Bat, Posture::of(34.0)),
        Weapon::bat_wings(),
        Hunter {
            prey: None,
            habits: &HABITS,
            turns: 0,
            wait: HABITS[0].wait,
            notices: 9.0,
            gives_up: 14.0,
            roams: 24.0,
            distance: (3.6, 4.8),
            pace: 0.6,
            circling: 0.9,
            side: 1.0,
        },
        Body {
            radius: 0.35,
            height: 2.6,
            trunk: None,
        },
        Health {
            current: 55.0,
            max: 55.0,
        },
        MoveSpeed(5.0),
        Handling {
            acceleration: 14.0,
            braking: 12.0,
            commitment: 140.0,
            ..default()
        },
        Agility {
            turn_speed: 6.0,
            max_twist: 40_f32.to_radians(),
            pivot_at: 15_f32.to_radians(),
            ..default()
        },
    )
}

/// Creeps in, stabs with its front legs, often twice, and springs at whoever
/// backs away.
pub fn spider() -> impl Bundle {
    const HABITS: [Habit; 6] = {
        const fn stab(wait: f32) -> Habit {
            Habit {
                attack: Weapon::LEGS,
                wait,
                reach: (0.0, 2.7),
            }
        }
        const fn pounce(wait: f32) -> Habit {
            Habit {
                attack: Weapon::POUNCE,
                wait,
                reach: (3.6, 5.6),
            }
        }
        [
            pounce(1.0),
            stab(0.5),
            stab(0.05),
            pounce(1.3),
            stab(0.7),
            stab(0.05),
        ]
    };
    (
        (Species::Spider, Posture::of(110.0)),
        Weapon::spider_legs(),
        Hunter {
            prey: None,
            habits: &HABITS,
            turns: 0,
            wait: HABITS[0].wait,
            notices: 9.0,
            gives_up: 16.0,
            roams: 24.0,
            distance: (2.6, 4.4),
            pace: 0.6,
            circling: 0.6,
            side: 1.0,
        },
        Body {
            radius: 0.5,
            height: 1.1,
            trunk: None,
        },
        Health {
            current: 260.0,
            max: 260.0,
        },
        MoveSpeed(4.8),
        Handling {
            acceleration: 16.0,
            commitment: 120.0,
            ..default()
        },
        Agility {
            turn_speed: 4.0,
            max_twist: 25_f32.to_radians(),
            pivot_at: 10_f32.to_radians(),
            ..default()
        },
    )
}

/// A whole realm above everything else here. Slow to turn, and every attack
/// can be seen coming, but no mistake is forgiven.
pub fn dragon() -> impl Bundle {
    const HABITS: [Habit; 7] = {
        const fn habit(attack: usize, wait: f32, nearest: f32, furthest: f32) -> Habit {
            Habit {
                attack,
                wait,
                reach: (nearest, furthest),
            }
        }
        [
            habit(Weapon::GUST, 1.2, 3.5, 12.0),
            habit(Weapon::DIVE, 0.8, 6.5, 9.5),
            habit(Weapon::WING, 1.0, 0.0, 4.2),
            habit(Weapon::SNAP, 0.8, 2.8, 5.0),
            habit(Weapon::GUST, 0.6, 2.5, 12.0),
            habit(Weapon::WING, 0.9, 0.0, 4.2),
            habit(Weapon::DIVE, 1.4, 6.5, 9.5),
        ]
    };
    (
        (Species::Dragon, Realm(1), Posture::of(150.0)),
        Weapon::dragon(),
        Hunter {
            prey: None,
            habits: &HABITS,
            turns: 0,
            wait: HABITS[0].wait,
            notices: 15.0,
            gives_up: 24.0,
            roams: 24.0,
            distance: (3.5, 8.0),
            pace: 0.4,
            circling: 0.5,
            side: 1.0,
        },
        Body {
            radius: 0.9,
            height: 5.2,
            trunk: None,
        },
        Health {
            current: 500.0,
            max: 500.0,
        },
        Stamina {
            regain: 60.0,
            ..default()
        },
        MoveSpeed(5.5),
        Handling {
            acceleration: 7.0,
            braking: 9.0,
            commitment: 140.0,
            ..default()
        },
        Agility {
            turn_speed: 2.2,
            look_smoothing: 5.0,
            max_twist: 45_f32.to_radians(),
            pivot_at: 12_f32.to_radians(),
            ..default()
        },
    )
}

/// Whoever hurts a beast becomes its prey, unless one of its own kind got in
/// the way.
pub(super) fn turn_on_attacker(
    mut hits: MessageReader<Hit>,
    mut hunters: Query<&mut Hunter>,
    species: Query<&Species>,
) {
    for hit in hits.read() {
        if species.get(hit.attacker).ok() != species.get(hit.target).ok()
            && let Ok(mut hunter) = hunters.get_mut(hit.target)
        {
            hunter.prey = Some(hit.attacker);
        }
    }
}

type Beast = (
    &'static mut Hunter,
    &'static Position,
    &'static Facing,
    &'static Velocity,
    &'static Action,
    &'static mut LookIntent,
    &'static mut MoveIntent,
    &'static mut ActionIntent,
    Option<&'static Revives>,
);

pub(super) fn hunt(
    time: Res<Time>,
    level: Res<Level>,
    others: Query<(Entity, &Position, &Action, Has<Player>)>,
    mut hunters: Query<Beast>,
) {
    /// Radians off straight ahead at which an attack may start.
    const AIM: f32 = 0.5;
    /// Seconds spent trying to get to where an attack works.
    const PATIENCE: f32 = 1.6;
    /// How near home counts as home, and how fast it goes back there.
    const HOME: f32 = 1.5;
    const HOMEWARD: f32 = 0.4;

    for (
        mut hunter,
        position,
        facing,
        velocity,
        action,
        mut look,
        mut movement,
        mut intent,
        revives,
    ) in &mut hunters
    {
        movement.0 = Vec2::ZERO;
        look.0 = None;
        if matches!(action, Action::Dead { .. }) {
            hunter.prey = None;
            continue;
        }
        let offset_to = |there: &Position| (there.0 - position.0).xz();
        let home = revives.map_or(position.0, |revives| revives.home);
        // Alive, and somewhere it would follow them to.
        let fair = |there: &Position, theirs: &Action| {
            !matches!(theirs, Action::Dead { .. })
                && !level.is_haven(there.0)
                && there.0.distance(home) < hunter.roams
        };
        let known =
            hunter
                .prey
                .and_then(|prey| others.get(prey).ok())
                .filter(|(_, there, theirs, _)| {
                    fair(there, theirs) && offset_to(there).length() < hunter.gives_up
                });
        let prey = known.or_else(|| {
            others
                .iter()
                .filter(|(_, there, theirs, player)| {
                    *player && fair(there, theirs) && offset_to(there).length() < hunter.notices
                })
                .min_by(|a, b| {
                    let distance = |there| offset_to(there).length();
                    distance(a.1).total_cmp(&distance(b.1))
                })
        });
        hunter.prey = prey.map(|(entity, ..)| entity);
        let Some((_, there, ..)) = prey else {
            let back = (home - position.0).xz();
            if back.length() > HOME {
                movement.0 = back.normalize_or_zero() * HOMEWARD;
            }
            continue;
        };

        let offset = offset_to(there);
        let distance = offset.length();
        let towards = offset.normalize_or(facing.direction());
        look.0 = Some(towards);
        if *action != Action::Free {
            continue;
        }

        hunter.wait -= time.delta_secs();
        if hunter.wait > 0.0 {
            let (nearest, furthest) = hunter.distance;
            let approach = if distance > furthest {
                1.0
            } else if distance < nearest {
                -1.0
            } else {
                0.0
            };
            let around = towards.perp() * hunter.side * hunter.circling;
            movement.0 = (towards * approach + around).clamp_length_max(1.0) * hunter.pace;
            continue;
        }
        let habit = hunter.habit();
        let (nearest, furthest) = habit.reach;
        if distance > furthest {
            movement.0 = towards;
        } else if distance < nearest {
            movement.0 = -towards * 0.6;
        } else if facing.direction().angle_to(towards).abs() < AIM {
            intent.0 = Some((Move::Slash(habit.attack), 0.1));
            hunter.move_on();
            continue;
        }
        // Don't chase or back into a wall for ever. Turning on the spot is fine.
        let stuck = movement.0 != Vec2::ZERO && velocity.0.length() < 0.1;
        if hunter.wait < -PATIENCE || (hunter.wait < -0.4 && stuck) {
            hunter.move_on();
        }
    }
}
