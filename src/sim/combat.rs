//! Swinging, dodging, parrying, being hit, and falling. Everyone fights by
//! these same rules. A swing hits whoever its blade touches, and nothing else
//! protects anyone: to avoid a blow, don't be where the blade goes.

use avian3d::prelude::{Collider, SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;

use super::{
    Body, Broken, Character, Crouch, Evasion, Facing, Footing, LookIntent, MoveIntent, Opening,
    Position, Posture, PreviousFacing, PreviousPosition, Qi, Recoil, Species, Weapon,
    collision::Layer,
    contact::{self, Part},
    motion::{self, Pose},
    movement::{MoveSpeed, Velocity},
    poses::{Clip, Joint, Library},
};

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

/// How far someone has cultivated: 0 while still gathering qi, 1 once they
/// have a foundation, and so on.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Realm(pub u8);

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

/// A quick step aside, and a roll that goes further and lower. Times are in
/// seconds from their start.
#[derive(Component, Clone, Copy, Debug)]
pub struct Dodge {
    pub stamina: f32,
    pub speed: f32,
    /// When the roll stops moving.
    pub travel: f32,
    pub done_at: f32,
    /// When a roll may turn into a cut.
    pub cut_at: f32,
    /// How much faster than usual the body turns to the roll's direction, and
    /// gets going.
    pub haste: f32,
    pub step: Step,
}

/// Quick on its feet, but upright: it only helps by its distance.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub stamina: f32,
    /// Metres covered, all of them by the time it `lands`.
    pub reach: f32,
    pub lands: f32,
    pub done_at: f32,
    /// When it may turn into a roll, and into anything else.
    pub roll_at: f32,
    pub free_at: f32,
}

impl Default for Dodge {
    /// Travels at the pace of the roll animation.
    fn default() -> Self {
        Self {
            stamina: 20.0,
            speed: 6.4,
            travel: 0.62,
            done_at: 0.74,
            cut_at: 0.50,
            haste: 2.5,
            step: Step {
                stamina: 10.0,
                reach: 2.2,
                lands: 0.32,
                done_at: 0.38,
                roll_at: 0.08,
                free_at: 0.20,
            },
        }
    }
}

impl Step {
    /// Metres covered after so many seconds: fast off the mark, then slowing.
    fn covered(&self, elapsed: f32) -> f32 {
        let x = (elapsed / self.lands).clamp(0.0, 1.0);
        self.reach * x * (3.0 - x * x) / 2.0
    }
}

/// What carries over from one action to the next.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Flow {
    /// Speed brought into the current action.
    momentum: Vec2,
    /// The swings that could come next in a combo that was walked or rolled out
    /// of, and seconds for which that is remembered.
    combo: Option<([usize; 2], f32)>,
}

impl Flow {
    /// Metres per second still carried along.
    pub fn speed(&self) -> f32 {
        self.momentum.length()
    }
}

/// Someone started to step or roll out of the way.
#[derive(Message, Clone, Copy, Debug)]
pub struct Evaded {
    pub who: Entity,
    pub way: Vec2,
    pub rolled: bool,
}

/// How fast someone fights. At 1 a swing takes as long as its weapon says.
#[derive(Component, Clone, Copy, Debug)]
pub struct Tempo(pub f32);

impl Default for Tempo {
    fn default() -> Self {
        Self(1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// The next swing of a combo, or the first one: a quick one or a heavy one.
    Attack,
    Heavy,
    /// One particular swing of the weapon.
    Slash(usize),
    Jump,
    /// Rolls the way the character wants to move, or else away from where
    /// they look.
    Dodge,
    /// The same, but a short upright step without turning away.
    Step,
    Parry,
}

impl Move {
    /// Whether it is meant to keep someone from harm.
    pub fn is_defence(self) -> bool {
        matches!(self, Self::Jump | Self::Dodge | Self::Step | Self::Parry)
    }

    /// Its place among the two ways to go on with a combo, if it does.
    fn strike(self) -> Option<usize> {
        match self {
            Self::Attack => Some(0),
            Self::Heavy => Some(1),
            _ => None,
        }
    }
}

/// Swings lined up to follow one another, each as soon as the body is ready for
/// it. A blow, or having to wait for too long, scatters them.
#[derive(Component, Clone, Debug, Default)]
pub struct Loaded {
    strikes: Vec<Move>,
    /// Seconds that the first has waited with nothing to wait for.
    waited: f32,
}

impl Loaded {
    pub const MOST: usize = 3;

    /// Lines up one more, unless there are enough. Only `Attack` and `Heavy`.
    pub fn push(&mut self, strike: Move) {
        if self.strikes.len() < Self::MOST && strike.strike().is_some() {
            self.strikes.push(strike);
            self.waited = 0.0;
        }
    }

    pub fn clear(&mut self) {
        self.strikes.clear();
    }

    pub fn strikes(&self) -> &[Move] {
        &self.strikes
    }
}

/// A wanted move, and the seconds for which it is remembered if the character
/// is still busy.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct ActionIntent(pub Option<(Move, f32)>);

impl ActionIntent {
    pub fn new(wanted: Move, seconds: f32) -> Self {
        Self(Some((wanted, seconds)))
    }

    pub fn wanted(&self) -> Option<Move> {
        self.0.map(|(wanted, _)| wanted)
    }

    fn fade(&mut self, dt: f32) {
        self.0 = self
            .0
            .map(|(wanted, seconds)| (wanted, seconds - dt))
            .filter(|(_, seconds)| *seconds > 0.0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stagger {
    Chest,
    Head,
    /// Thrown back by a heavy blow.
    Knocked,
    /// Thrown off balance by having a swing knocked aside.
    Parried,
    /// Posture broken: wide open for a while.
    Broken,
}

/// What the whole body is busy with. `elapsed` is in seconds.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub enum Action {
    #[default]
    Free,
    Swinging {
        attack: usize,
        /// Seconds into the attack's clip, now and one tick ago.
        elapsed: f32,
        before: f32,
        heading: f32,
        /// Who has been hit, by which cut.
        struck: Vec<(usize, Entity)>,
    },
    Dodging {
        elapsed: f32,
        heading: f32,
    },
    Stepping {
        elapsed: f32,
        way: Vec2,
        heading: f32,
    },
    Parrying {
        elapsed: f32,
        heading: f32,
    },
    Staggered {
        cause: Stagger,
        elapsed: f32,
        push: Vec2,
    },
    Dead {
        elapsed: f32,
        push: Vec2,
    },
}

/// Whether the character wants to keep low.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DuckIntent(pub bool);

/// Seconds left of the brief freeze that gives a hit its weight.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct HitPause(f32);

impl HitPause {
    /// Seconds over which time picks up again, as a blade drags free.
    const EASE: f32 = 0.08;

    pub fn hold(&mut self, seconds: f32) {
        self.0 = self.0.max(seconds + Self::EASE);
    }

    /// How fast time passes for the character, from 0 to 1.
    pub fn pace(&self) -> f32 {
        (1.0 - self.0 / Self::EASE).clamp(0.0, 1.0)
    }

    pub fn frozen(&self) -> bool {
        self.0 >= Self::EASE
    }
}

/// Movement dictated by the current action, overriding what the character wants.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Commitment(pub Option<Drive>);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drive {
    pub facing: f32,
    pub velocity: Vec2,
    /// Multiplies the usual turning speed and grip on the ground.
    pub haste: f32,
}

/// Gets back up at `home` some time after dying.
#[derive(Component, Clone, Copy, Debug)]
pub struct Revives {
    pub after: f32,
    pub home: Vec3,
}

#[derive(Resource, Clone, Debug)]
pub struct CombatRules {
    /// Seconds that the heaviest blow freezes both sides.
    pub hit_pause: f32,
    /// Radians per second at which it throws the victim's upper body over.
    pub recoil: f32,
    /// Seconds a victim can't act.
    pub stagger: f32,
    /// The same after a heavy blow, and when they may roll clear already.
    pub knocked: f32,
    pub roll_clear: f32,
    /// Seconds an attacker can't act after being parried.
    pub parried: f32,
    /// Seconds for which a victim is driven back.
    pub push: f32,
    /// Turning, in radians per second, while still winding up a swing.
    pub tracking: f32,
    /// Metres per second upwards when jumping, and what it costs.
    pub jump_speed: f32,
    pub jump_stamina: f32,
    /// Seconds before a corpse stops being in the way.
    pub corpse_solid: f32,
    /// What is left of a blow's damage, and of its weight, for each realm that
    /// the victim is above whoever struck it.
    pub realm_damage: f32,
    pub realm_weight: f32,
    /// Breaths of qi gathered by landing the heaviest blow, by knocking one
    /// aside, by a narrow escape, and each second anyway.
    pub qi_hit: f32,
    pub qi_parry: f32,
    pub qi_slip: f32,
    pub qi_breathing: f32,
    /// Posture shaken by the heaviest blow, and by having one knocked aside.
    pub posture_hit: f32,
    pub posture_parry: f32,
    /// Seconds before posture steadies, and the share regained each second.
    pub posture_rest: f32,
    pub posture_regain: f32,
    /// Seconds that someone stands open, when they may roll clear already, and
    /// how much more blows hurt meanwhile.
    pub broken: f32,
    pub broken_clear: f32,
    pub broken_damage: f32,
    /// Metres, and radians off the look direction, for an execution.
    pub execution_reach: f32,
    pub execution_aim: f32,
    /// Metres by which a blade may miss for it to be a narrow escape, seconds
    /// until it counts as missed, and seconds between two escapes.
    pub slip_margin: f32,
    pub slip_wait: f32,
    pub slip_rest: f32,
    /// Seconds to answer a narrow escape in, the furthest that the answer
    /// reaches out for, in metres, and how fast it gets there.
    pub counter_window: f32,
    pub counter_reach: f32,
    pub counter_speed: f32,
    /// Share of full speed kept up while winding up a swing on the move, and
    /// how quickly speed brought into one settles to that.
    pub stride: f32,
    pub drag: f32,
    /// Seconds for which a combo that was left is remembered.
    pub combo_memory: f32,
    /// Seconds that a loaded swing waits while it can't begin.
    pub load_memory: f32,
    /// Speed ahead from which a combo begins with a bound.
    pub run_cut_speed: f32,
    /// How much a blade's speed matters where it lands: the power of its speed,
    /// next to what the cut usually has, that its force grows with, and the
    /// least and most that this makes of it.
    pub swiftness: f32,
    pub swift: (f32, f32),
}

impl Default for CombatRules {
    fn default() -> Self {
        Self {
            hit_pause: 0.15,
            recoil: 13.0,
            stagger: 0.42,
            knocked: 1.50,
            roll_clear: 0.65,
            parried: 1.0,
            push: 0.45,
            tracking: 4.0,
            jump_speed: 5.8,
            jump_stamina: 10.0,
            corpse_solid: 0.6,
            realm_damage: 0.12,
            realm_weight: 0.6,
            qi_hit: 0.40,
            qi_parry: 0.60,
            qi_slip: 0.60,
            qi_breathing: 0.03,
            posture_hit: 24.0,
            posture_parry: 40.0,
            posture_rest: 1.6,
            posture_regain: 0.16,
            broken: 2.6,
            broken_clear: 1.1,
            broken_damage: 1.5,
            execution_reach: 2.7,
            execution_aim: 60_f32.to_radians(),
            slip_margin: 0.40,
            slip_wait: 0.10,
            slip_rest: 0.7,
            counter_window: 0.9,
            counter_reach: 5.0,
            counter_speed: 11.0,
            stride: 0.6,
            drag: 5.0,
            combo_memory: 0.7,
            load_memory: 0.4,
            run_cut_speed: 4.2,
            swiftness: 0.6,
            swift: (0.7, 1.3),
        }
    }
}

/// Someone was struck.
#[derive(Message, Clone, Copy, Debug)]
pub struct Hit {
    pub attacker: Entity,
    pub target: Entity,
    pub damage: f32,
    pub part: Part,
    /// Where the blade touched, and which way it was going.
    pub point: Vec3,
    pub direction: Vec3,
    /// How hard it feels, from 0 to 1. A killing blow is as heavy as they come.
    pub weight: f32,
    /// What the speed of the blade made of its force: 1 is usual.
    pub swiftness: f32,
}

/// A blow was knocked aside.
#[derive(Message, Clone, Copy, Debug)]
pub struct Parried {
    pub attacker: Entity,
    pub defender: Entity,
    /// Where the blades met.
    pub point: Vec3,
}

type Fighter = (
    &'static mut Action,
    (&'static mut ActionIntent, &'static mut Loaded),
    &'static mut Stamina,
    &'static mut HitPause,
    &'static mut Commitment,
    &'static mut Footing,
    &'static Facing,
    (&'static LookIntent, &'static MoveIntent),
    &'static DuckIntent,
    &'static Crouch,
    &'static Tempo,
    &'static Dodge,
    (&'static Species, Option<&'static Weapon>),
    (&'static mut Qi, &'static Opening, &'static mut Evasion),
    (
        Entity,
        &'static mut Flow,
        &'static Velocity,
        &'static MoveSpeed,
    ),
);

/// Moves every action along and starts the ones that are wanted.
pub(super) fn advance(
    time: Res<Time>,
    rules: Res<CombatRules>,
    library: Res<Library>,
    places: Query<&Position>,
    mut fighters: Query<Fighter>,
    mut evaded: MessageWriter<Evaded>,
) {
    /// Metres from a body at which a counter stops rushing in.
    const CLOSE: f32 = 1.5;
    let dt = time.delta_secs();
    for (
        mut action,
        (mut intent, mut loaded),
        mut stamina,
        mut pause,
        mut commitment,
        mut footing,
        facing,
        (look, movement),
        ducking,
        crouch,
        tempo,
        dodge,
        (species, weapon),
        (mut qi, opening, mut evasion),
        (who, mut flow, velocity, speed),
    ) in &mut fighters
    {
        let moves = library.of(*species);
        pause.0 = (pause.0 - dt).max(0.0);
        if pause.frozen() {
            if let Action::Swinging {
                elapsed, before, ..
            } = action.as_mut()
            {
                *before = *elapsed;
            }
            commitment.0 = Some(Drive {
                facing: facing.0,
                velocity: Vec2::ZERO,
                haste: 1.0,
            });
            continue;
        }

        // Time drags for a moment after a freeze, but the ground doesn't.
        let real_dt = dt;
        let dt = dt * pause.pace();
        stamina.rested += dt;
        if stamina.rested > stamina.rest {
            stamina.current = (stamina.current + stamina.regain * dt).min(stamina.max);
        }

        let ahead = look.0.unwrap_or(facing.direction());
        let moving = movement.0 != Vec2::ZERO || ducking.0;
        if matches!(
            *action,
            Action::Staggered { elapsed: 0.0, .. } | Action::Dead { .. }
        ) {
            loaded.clear();
        }
        if matches!(*action, Action::Free | Action::Staggered { .. }) {
            loaded.waited += dt;
            if loaded.waited > rules.load_memory {
                loaded.clear();
            }
        } else {
            loaded.waited = 0.0;
        }
        // Whatever is pressed on its own goes ahead of what is lined up.
        let lined_up = intent.0.is_none();
        let wanted = intent.wanted().or(loaded.strikes.first().copied());
        let strike = wanted.and_then(Move::strike);

        // The swings that follow if this one is chained.
        let running = velocity.0.dot(ahead) > rules.run_cut_speed;
        let mut next = match (weapon, flow.combo) {
            (Some(weapon), _) if crouch.0 > 0.5 => weapon.low_openers,
            (_, Some((next, _))) => next,
            (Some(weapon), None) => match weapon.run_cut {
                Some(bound) if running && *action == Action::Free => [bound, weapon.openers[1]],
                _ => weapon.openers,
            },
            _ => [0; 2],
        };
        let countering = evasion.can_counter() && strike.is_some();
        let was = action.clone();
        // Whether the character would be done even if nothing came next.
        let mut over = true;
        // The longest a character stays busy, given what they want to do next.
        let finished = match action.as_mut() {
            Action::Free => {
                flow.combo = flow
                    .combo
                    .map(|(next, left)| (next, left - dt))
                    .filter(|(_, left)| *left > 0.0);
                false
            }
            Action::Swinging {
                attack,
                elapsed,
                before,
                heading,
                ..
            } => weapon.is_none_or(|weapon| {
                let attack = weapon.attack(*attack);
                *before = *elapsed;
                *elapsed += dt * tempo.0 * attack.rate(*elapsed);
                if *elapsed < attack.strikes_at() {
                    let turn = rules.tracking * tempo.0 * dt;
                    let aim = Facing::towards(ahead).0;
                    *heading = Facing(*heading).turned_towards(aim, turn).0;
                }
                next = attack.then;
                let end = if moving {
                    attack.free_at
                } else {
                    moves.length(attack.clip)
                };
                over = *elapsed >= end;
                over || match wanted {
                    Some(Move::Attack | Move::Heavy | Move::Slash(_)) => {
                        *elapsed >= attack.chain_at
                    }
                    Some(Move::Dodge | Move::Step | Move::Parry | Move::Jump) => {
                        attack.may_leave(*elapsed)
                    }
                    None => false,
                }
            }),
            Action::Dodging { elapsed, .. } => {
                *elapsed += dt;
                over = *elapsed >= dodge.done_at;
                let cutting = strike.is_some() && *elapsed >= dodge.cut_at;
                over || cutting || (countering && *elapsed >= dodge.step.free_at)
            }
            Action::Stepping { elapsed, .. } => {
                *elapsed += dt;
                over = *elapsed >= dodge.step.done_at;
                over || match wanted {
                    Some(Move::Dodge) => *elapsed >= dodge.step.roll_at,
                    Some(Move::Step) | None => false,
                    Some(_) => *elapsed >= dodge.step.free_at,
                }
            }
            Action::Parrying { elapsed, .. } => {
                *elapsed += dt;
                weapon.is_none_or(|weapon| *elapsed >= weapon.parry.done_at)
            }
            Action::Staggered { cause, elapsed, .. } => {
                *elapsed += dt;
                over = *elapsed
                    >= match cause {
                        Stagger::Chest | Stagger::Head => rules.stagger,
                        Stagger::Knocked => rules.knocked,
                        Stagger::Parried => rules.parried,
                        Stagger::Broken => rules.broken,
                    };
                let clear = match cause {
                    Stagger::Knocked => rules.roll_clear,
                    Stagger::Broken => rules.broken_clear,
                    _ => f32::MAX,
                };
                let leaving = matches!(wanted, Some(Move::Dodge | Move::Step));
                over || (*elapsed >= clear && leaving)
            }
            Action::Dead { elapsed, .. } => {
                *elapsed += dt;
                false
            }
        };

        let grounded = !matches!(*footing, Footing::Falling { .. });
        if (finished || *action == Action::Free)
            && grounded
            && let Some(wanted) = wanted
        {
            let elapsed = 0.0;
            let heading = Facing::towards(ahead).0;
            // Flows on from a swing or a step, instead of starting afresh.
            let flowing = matches!(was, Action::Swinging { .. } | Action::Stepping { .. });
            let swing = |attack, heading| {
                let start = weapon.map_or(0.0, |weapon| weapon.attack(attack).lead_in);
                let elapsed = if flowing { start } else { 0.0 };
                weapon
                    .filter(|weapon| qi.current >= weapon.attack(attack).qi)
                    .map(|weapon| {
                        let action = Action::Swinging {
                            attack,
                            elapsed,
                            before: elapsed,
                            heading,
                            struck: Vec::new(),
                        };
                        (weapon.attack(attack).stamina, action)
                    })
            };
            // Whoever stands wide open is finished rather than fenced with.
            let finisher = weapon.and_then(|weapon| weapon.finisher).zip(opening.0);
            let foe = evasion.answer.and_then(|(whom, _)| places.get(whom).ok());
            let foe = foe.zip(places.get(who).ok());
            let counter = weapon
                .and_then(|weapon| weapon.counter)
                .zip(foe)
                .map(|(attack, (there, here))| (attack, (there.0 - here.0).xz()))
                .filter(|(_, offset)| offset.length() < rules.counter_reach);
            let roll_cut = weapon
                .and_then(|weapon| weapon.roll_cut)
                .filter(|_| matches!(was, Action::Dodging { .. }));
            let started = match wanted {
                Move::Attack | Move::Heavy => match (finisher, counter, roll_cut) {
                    (Some((attack, way)), ..) => swing(attack, Facing::towards(way).0),
                    (_, Some((attack, offset)), _) => swing(attack, Facing::towards(offset).0),
                    (.., Some(attack)) => swing(attack, heading),
                    _ => swing(next[strike.unwrap_or(0)], heading),
                },
                Move::Slash(attack) => swing(attack, heading),
                Move::Parry => weapon
                    .map(|weapon| (weapon.parry.stamina, Action::Parrying { elapsed, heading })),
                Move::Dodge => {
                    let way = movement.0.try_normalize().unwrap_or(-ahead);
                    let heading = Facing::towards(way).0;
                    Some((dodge.stamina, Action::Dodging { elapsed, heading }))
                }
                Move::Step => Some((
                    dodge.step.stamina,
                    Action::Stepping {
                        elapsed,
                        way: movement.0.try_normalize().unwrap_or(-ahead),
                        heading,
                    },
                )),
                Move::Jump => Some((rules.jump_stamina, Action::Free)),
            };
            if let Some((cost, started)) = started
                && stamina.current >= cost
            {
                flow.momentum = Vec2::ZERO;
                match (&started, weapon) {
                    (Action::Swinging { attack, .. }, Some(weapon)) => {
                        let swing = weapon.attack(*attack);
                        qi.current -= swing.qi;
                        flow.combo = None;
                        flow.momentum = match counter {
                            // Rushes at whoever just missed.
                            Some((counter, offset)) if counter == *attack => {
                                let gap = offset.length() - moves.travel(swing.clip, f32::MAX);
                                let far = (gap - CLOSE).max(0.0) * rules.drag * 1.5;
                                evasion.answer = None;
                                offset.normalize_or_zero() * far.min(rules.counter_speed)
                            }
                            // Techniques are performed on the spot.
                            _ if swing.qi >= 1.0 => Vec2::ZERO,
                            _ => velocity.0.clamp_length_max(speed.0),
                        };
                    }
                    (Action::Dodging { heading, .. }, _) => {
                        evaded.write(Evaded {
                            who,
                            way: Facing(*heading).direction(),
                            rolled: true,
                        });
                    }
                    (Action::Stepping { way, .. }, _) => {
                        evaded.write(Evaded {
                            who,
                            way: *way,
                            rolled: false,
                        });
                    }
                    _ => {}
                }
                if let (Action::Swinging { attack, .. }, Some(weapon)) = (&was, weapon) {
                    let still = matches!(started, Action::Swinging { .. });
                    let next = weapon.attack(*attack).then;
                    flow.combo = (!still).then_some((next, rules.combo_memory));
                }
                stamina.current -= cost;
                stamina.rested = 0.0;
                if lined_up {
                    loaded.strikes.remove(0);
                    loaded.waited = 0.0;
                }
                intent.0 = None;
                *action = started;
                if wanted == Move::Jump {
                    *footing = Footing::Falling {
                        speed: -rules.jump_speed,
                    };
                }
            } else if finished && over {
                *action = Action::Free;
            }
        } else if finished && over {
            *action = Action::Free;
        }
        if *action == Action::Free
            && let (Action::Swinging { attack, .. }, Some(weapon)) = (&was, weapon)
        {
            flow.combo = Some((weapon.attack(*attack).then, rules.combo_memory));
        }
        intent.fade(dt);

        commitment.0 = match action.as_ref() {
            Action::Free => None,
            Action::Swinging {
                attack,
                elapsed,
                before,
                heading,
                ..
            } => weapon.map(|weapon| {
                // Step exactly as far as the feet do in the animation.
                let attack = weapon.attack(*attack);
                let step = moves.travel(attack.clip, *elapsed) - moves.travel(attack.clip, *before)
                    + attack.stepped(*elapsed)
                    - attack.stepped(*before);
                // Whoever runs into a swing keeps going, and can press on until
                // the blade comes.
                let steered = if attack.qi < 1.0 && *elapsed < attack.strikes_at() {
                    movement.0.clamp_length_max(1.0) * speed.0 * rules.stride
                } else {
                    Vec2::ZERO
                };
                flow.momentum.smooth_nudge(&steered, rules.drag, real_dt);
                let way = Facing(*heading).direction();
                let along = flow.momentum.dot(way);
                let across = flow.momentum - way * along;
                let step = step / real_dt;
                let along = if along > 0.0 {
                    step.max(along)
                } else {
                    step + along
                };
                Drive {
                    facing: *heading,
                    velocity: way * along + across,
                    haste: if attack.clip == Clip::Counter {
                        dodge.haste
                    } else {
                        1.0
                    },
                }
            }),
            Action::Dodging { elapsed, heading } => Some(Drive {
                facing: *heading,
                velocity: if *elapsed < dodge.travel {
                    Facing(*heading).direction() * dodge.speed
                } else {
                    // Come up running if that is what's wanted.
                    movement.0.clamp_length_max(1.0) * speed.0
                },
                haste: dodge.haste,
            }),
            Action::Stepping {
                elapsed,
                way,
                heading,
            } => {
                let step = dodge.step;
                let far = step.covered(*elapsed + real_dt) - step.covered(*elapsed);
                Some(Drive {
                    facing: *heading,
                    velocity: if *elapsed < step.lands {
                        *way * far / real_dt
                    } else {
                        movement.0.clamp_length_max(1.0) * speed.0
                    },
                    haste: dodge.haste,
                })
            }
            Action::Parrying { heading, .. } => Some(Drive {
                facing: *heading,
                velocity: Vec2::ZERO,
                haste: dodge.haste,
            }),
            Action::Staggered { elapsed, push, .. } | Action::Dead { elapsed, push } => {
                Some(Drive {
                    facing: facing.0,
                    // Hard at first, then skidding to a stop.
                    velocity: *push * (1.0 - elapsed / rules.push).max(0.0).powi(2),
                    haste: 1.0,
                })
            }
        };
    }
}

type Combatant = (
    (Entity, &'static Species, &'static Realm, &'static Velocity),
    &'static Position,
    &'static PreviousPosition,
    &'static Facing,
    &'static PreviousFacing,
    &'static Pose,
    Option<&'static Weapon>,
    &'static mut Action,
    &'static mut Health,
    &'static mut HitPause,
    (&'static mut Stamina, &'static mut Posture, &'static mut Qi),
    &'static mut Recoil,
);

/// Something dangerous reaching a body.
pub(super) struct Blow {
    pub hit: Hit,
    /// Which cut of the attacker's swing it was, unless it was thrown.
    pub cut: Option<usize>,
    pub push: Vec2,
    pub heavy: bool,
    pub parried: bool,
    /// Whether landing it gathers qi. Techniques only spend it.
    pub earns: bool,
}

/// Everything that reached someone this tick.
#[derive(Resource, Default)]
pub(super) struct Blows {
    pub landed: Vec<Blow>,
    /// Who was only just missed, and by whom.
    pub near: Vec<(Entity, Entity)>,
}

/// Follows each blade through this tick and finds whom it touches first.
pub(super) fn strike(
    rules: Res<CombatRules>,
    library: Res<Library>,
    space: SpatialQuery,
    combatants: Query<Combatant>,
    mut blows: ResMut<Blows>,
) {
    /// Looks this many times along the blade's path each tick.
    const LOOKS: usize = 12;
    /// Nobody further away than this can be reached, in metres.
    const FAR: f32 = 10.0;
    let solid = SpatialQueryFilter::from_mask(Layer::Solid);

    for (
        (attacker, species, _, velocity),
        position,
        previous,
        facing,
        previous_facing,
        own,
        weapon,
        action,
        _,
        pause,
        ..,
    ) in &combatants
    {
        let (
            Some(weapon),
            Action::Swinging {
                attack,
                elapsed,
                before,
                struck,
                ..
            },
        ) = (weapon, action)
        else {
            continue;
        };
        if pause.frozen() {
            continue;
        }
        let attack = weapon.attack(*attack);
        let moves = library.of(*species);
        let mut reached = Vec::new();
        for look in 1..=LOOKS {
            let part = look as f32 / LOOKS as f32;
            let moment = before.lerp(*elapsed, part);
            let Some((index, cut)) = attack
                .cuts
                .iter()
                .enumerate()
                .find(|(_, cut)| (cut.from..cut.to).contains(&moment))
            else {
                continue;
            };
            let yaw = previous_facing.0 + facing.turned_since(*previous_facing) * part;
            let feet = previous.0.lerp(position.0, part);
            let joints_at = |moment| motion::placed(moves.joints(attack.clip, moment), feet, yaw);
            let (now, earlier) = (joints_at(moment), joints_at(moment - 0.01));

            for (
                (target, victim, _, fleeing),
                there,
                _,
                target_facing,
                _,
                pose,
                guard,
                target_action,
                ..,
            ) in &combatants
            {
                if target == attacker
                    || there.0.distance(position.0) > FAR
                    || matches!(target_action, Action::Dead { .. })
                    || struck.contains(&(index, target))
                    || reached.contains(&(index, target))
                {
                    continue;
                }
                let away = (there.0 - position.0).xz().normalize_or(facing.direction());
                let guarding = match (target_action, guard) {
                    (Action::Parrying { elapsed, .. }, Some(guard)) if !attack.unstoppable => {
                        *elapsed <= guard.parry.window
                            && target_facing.direction().angle_to(-away).abs() <= guard.parry.cover
                    }
                    _ => false,
                };
                let limbs = victim.anatomy().limbs;
                let reaching = attack.edges.iter().find_map(|&(from, to, girth)| {
                    let edge = attack.edge(&now, from, to);
                    let met = guarding
                        .then(|| contact::blades_meet(edge, girth, pose, part))
                        .flatten()
                        .map(|point| (Part::Arm, point));
                    let (body_part, point) = met.or_else(|| {
                        contact::touch(edge, girth, limbs, pose, part)
                            .map(|contact| (contact.part, contact.point))
                    })?;
                    let was = attack.edge(&earlier, from, to);
                    let direction = (edge.0 + edge.1 - was.0 - was.1).normalize_or_zero();
                    // Slow near the hilt, fast near the tip.
                    let long = edge.1 - edge.0;
                    let along = (point - edge.0).dot(long) / long.length_squared().max(1e-6);
                    let along = along.clamp(0.0, 1.0);
                    let struck_at = edge.0.lerp(edge.1, along);
                    let swung = (struck_at - was.0.lerp(was.1, along)) / 0.01;
                    let closing = (velocity.0 - fleeing.0).extend(0.0).xzy();
                    let speed = (swung * attack.rate(moment) + closing).length();
                    let usual = attack.usual_speed(moves, cut, (from, to));
                    let swift = if attack.even || attack.qi >= 1.0 {
                        1.0
                    } else {
                        (speed / usual)
                            .powf(rules.swiftness)
                            .clamp(rules.swift.0, rules.swift.1)
                    };
                    Some((body_part, point, direction, swift))
                });
                let Some((body_part, point, direction, swift)) = reaching else {
                    let near = attack.edges.iter().any(|&(from, to, girth)| {
                        let edge = attack.edge(&now, from, to);
                        contact::touch(edge, girth + rules.slip_margin, limbs, pose, part).is_some()
                    });
                    if near {
                        blows.near.push((target, attacker));
                    }
                    continue;
                };
                // Walls stop blades; other people don't.
                let chest = own.at(Joint::Chest, part);
                let walled = Dir3::new_and_length(point - chest).is_ok_and(|(way, length)| {
                    space.cast_ray(chest, way, length, true, &solid).is_some()
                });
                if walled {
                    continue;
                }
                reached.push((index, target));
                blows.landed.push(Blow {
                    hit: Hit {
                        attacker,
                        target,
                        damage: cut.force.damage * swift,
                        part: body_part,
                        point,
                        direction,
                        weight: (cut.force.weight * swift).min(1.0),
                        swiftness: swift,
                    },
                    cut: Some(index),
                    push: away * cut.force.push * swift,
                    heavy: cut.force.heavy,
                    parried: guarding,
                    earns: attack.qi == 0.0,
                });
            }
        }
    }
}

/// Settles what each blow does to both sides.
pub(super) fn land(
    rules: Res<CombatRules>,
    mut blows: ResMut<Blows>,
    mut combatants: Query<Combatant>,
    mut hits: MessageWriter<Hit>,
    mut parries: MessageWriter<Parried>,
    mut breaks: MessageWriter<Broken>,
) {
    for Blow {
        mut hit,
        cut,
        push,
        heavy,
        parried,
        earns,
    } in blows.landed.drain(..)
    {
        let elapsed = 0.0;
        let realm = |who| {
            combatants
                .get(who)
                .map_or(0, |((.., realm, _), ..)| realm.0)
        };
        let above = i32::from(realm(hit.target)) - i32::from(realm(hit.attacker));
        if above > 0 {
            hit.damage *= rules.realm_damage.powi(above);
            hit.weight *= rules.realm_weight.powi(above);
        }
        let is_broken = |action: &Action| {
            matches!(
                action,
                Action::Staggered {
                    cause: Stagger::Broken,
                    ..
                }
            )
        };
        if combatants
            .get(hit.target)
            .is_ok_and(|(.., action, _, _, _, _)| is_broken(action))
        {
            hit.damage *= rules.broken_damage;
        }
        if !parried
            && combatants
                .get(hit.target)
                .is_ok_and(|(.., health, _, _, _)| health.current <= hit.damage)
        {
            hit.weight = 1.0;
        }
        let freeze = rules.hit_pause * hit.weight;
        // Thrown over the way the blade went, and away from who swung it.
        let throw =
            (hit.direction.xz() + push.normalize_or_zero()).normalize_or_zero() * rules.recoil;
        // Whoever threw something doesn't feel it land.
        if let Some(cut) = cut
            && let Ok((
                (_, species, ..),
                ..,
                mut action,
                _,
                mut pause,
                (_, mut posture, mut qi),
                mut recoil,
            )) = combatants.get_mut(hit.attacker)
        {
            pause.hold(freeze);
            if earns && !parried {
                qi.gather(rules.qi_hit * hit.weight);
            }
            if parried {
                let heft = species.anatomy().heft;
                // Their own strength, thrown back at them.
                recoil.knock(-push.normalize_or_zero() * rules.recoil * 0.8 / heft);
                let broken = posture.shake(rules.posture_parry);
                if broken {
                    breaks.write(Broken {
                        who: hit.attacker,
                        by: hit.target,
                    });
                }
                *action = Action::Staggered {
                    cause: if broken {
                        Stagger::Broken
                    } else {
                        Stagger::Parried
                    },
                    elapsed,
                    push: -push / heft,
                };
            } else if let Action::Swinging { struck, .. } = action.as_mut() {
                struck.push((cut, hit.target));
            }
        }
        let Ok((
            (_, species, ..),
            ..,
            weapon,
            mut action,
            mut health,
            mut pause,
            (mut stamina, mut posture, mut qi),
            mut recoil,
        )) = combatants.get_mut(hit.target)
        else {
            continue;
        };
        let anatomy = species.anatomy();
        let push = push / anatomy.heft;
        pause.hold(freeze);
        if parried {
            recoil.knock(push.normalize_or_zero() * rules.recoil * 0.25);
            // Free at once, to answer while the attacker is off balance.
            *action = Action::Free;
            let refund = weapon.map_or(0.0, |weapon| weapon.parry.stamina);
            stamina.current = (stamina.current + refund).min(stamina.max);
            qi.gather(rules.qi_parry);
            parries.write(Parried {
                attacker: hit.attacker,
                defender: hit.target,
                point: hit.point,
            });
        } else {
            recoil.knock(throw * hit.weight / anatomy.heft);
            health.current = (health.current - hit.damage).max(0.0);
            let down = matches!(
                *action,
                Action::Staggered {
                    cause: Stagger::Knocked,
                    ..
                }
            );
            // The qi of a technique carries its wielder through light blows.
            let carried = matches!(&*action, Action::Swinging { attack, .. }
                if weapon.is_some_and(|weapon| weapon.attack(*attack).qi >= 1.0));
            // Once broken, only a heavy blow changes anything.
            let open = is_broken(&action);
            if health.current <= 0.0 {
                *action = Action::Dead { elapsed, push };
            } else if !open && !down && posture.shake(rules.posture_hit * hit.weight) {
                *action = Action::Staggered {
                    cause: Stagger::Broken,
                    elapsed,
                    push,
                };
                breaks.write(Broken {
                    who: hit.target,
                    by: hit.attacker,
                });
            } else if (heavy || !(down || open || carried)) && hit.weight >= anatomy.steady {
                let cause = match hit.part {
                    _ if heavy && anatomy.topples => Stagger::Knocked,
                    Part::Head => Stagger::Head,
                    _ => Stagger::Chest,
                };
                *action = Action::Staggered {
                    cause,
                    elapsed,
                    push,
                };
            }
            hits.write(hit);
        }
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
    &'static Species,
    &'static Body,
    &'static mut Action,
    &'static mut Health,
    &'static mut Position,
    &'static mut PreviousPosition,
    &'static Facing,
);

pub(super) fn revive(mut fallen: Query<Fallen, With<Character>>, mut commands: Commands) {
    for (
        entity,
        revives,
        species,
        body,
        mut action,
        mut health,
        mut position,
        mut previous,
        facing,
    ) in &mut fallen
    {
        if !matches!(*action, Action::Dead { elapsed, .. } if elapsed > revives.after) {
            continue;
        }
        *action = Action::Free;
        health.current = health.max;
        position.0 = revives.home;
        previous.0 = revives.home;
        commands.entity(entity).insert((
            super::collision::solid_body(*species, body, *position, *facing),
            Footing::Unknown,
        ));
    }
}
