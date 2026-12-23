//! What fighting well earns, and what fighting badly costs.
//!
//! Steel fills a gauge of qi: by landing blows, by knocking them aside and by
//! letting them pass within a hand's breadth. Techniques spend it. Every blow
//! also shakes the posture of whoever takes it, and someone whose posture
//! breaks stands open to an execution.

use bevy::prelude::*;

use super::{
    Action, CombatRules, Crouch, Facing, Footing, Hit, LookIntent, Position, Stagger, Weapon,
    combat::Blows,
};

/// Counted in breaths. Techniques cost one or more.
#[derive(Component, Clone, Copy, Debug)]
pub struct Qi {
    pub current: f32,
    pub max: f32,
}

impl Default for Qi {
    fn default() -> Self {
        Self {
            current: 3.0,
            max: 3.0,
        }
    }
}

impl Qi {
    pub fn gather(&mut self, breaths: f32) {
        self.current = (self.current + breaths).min(self.max);
    }
}

/// How shaken someone is. Breaks when full.
#[derive(Component, Clone, Copy, Debug)]
pub struct Posture {
    pub shaken: f32,
    pub max: f32,
    /// Seconds since it was last shaken.
    pub rested: f32,
}

impl Default for Posture {
    fn default() -> Self {
        Self::of(100.0)
    }
}

impl Posture {
    pub const fn of(max: f32) -> Self {
        Self {
            shaken: 0.0,
            max,
            rested: 0.0,
        }
    }

    /// Whether that was too much.
    pub fn shake(&mut self, much: f32) -> bool {
        self.shaken += much;
        self.rested = 0.0;
        let broken = self.shaken >= self.max;
        if broken {
            self.shaken = 0.0;
        }
        broken
    }
}

/// Someone close by whose posture is broken: which way, for whoever could
/// finish them.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Opening(pub Option<Vec2>);

/// A blade that came close to someone getting out of its way.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Evasion {
    /// Who swung it, and seconds until it can no longer touch.
    danger: Option<(Entity, f32)>,
    /// Seconds until another escape counts.
    rest: f32,
    /// Who was let past, and seconds left to answer them.
    pub(super) answer: Option<(Entity, f32)>,
}

impl Evasion {
    /// Whether the next attack answers a blade that just went past.
    pub fn can_counter(&self) -> bool {
        self.answer.is_some()
    }
}

/// Someone's posture broke.
#[derive(Message, Clone, Copy, Debug)]
pub struct Broken {
    pub who: Entity,
    pub by: Entity,
}

/// Someone let a blade pass by a hand's breadth.
#[derive(Message, Clone, Copy, Debug)]
pub struct Slipped {
    pub who: Entity,
    pub past: Entity,
}

pub(super) fn settle(
    time: Res<Time>,
    rules: Res<CombatRules>,
    mut fighters: Query<(&mut Qi, &mut Posture, &super::Health, &Action)>,
) {
    let dt = time.delta_secs();
    for (mut qi, mut posture, health, action) in &mut fighters {
        if matches!(action, Action::Dead { .. }) {
            posture.shaken = 0.0;
            continue;
        }
        qi.gather(rules.qi_breathing * dt);
        posture.rested += dt;
        if posture.rested > rules.posture_rest {
            // The wounded take longer to steady themselves.
            let spirit = 0.3 + 0.7 * health.current / health.max;
            let regained = posture.max * rules.posture_regain * spirit * dt;
            posture.shaken = (posture.shaken - regained).max(0.0);
        }
    }
}

/// Finds whom everyone could finish.
pub(super) fn seek_openings(
    rules: Res<CombatRules>,
    targets: Query<(Entity, &Position, &Action)>,
    mut fighters: Query<(Entity, &Position, &Facing, &LookIntent, &mut Opening), With<Weapon>>,
) {
    for (own, position, facing, look, mut opening) in &mut fighters {
        let ahead = look.0.unwrap_or(facing.direction());
        let nearest = targets
            .iter()
            .filter(|(target, _, action)| {
                *target != own
                    && matches!(
                        action,
                        Action::Staggered {
                            cause: Stagger::Broken,
                            ..
                        }
                    )
            })
            .map(|(_, there, _)| (there.0 - position.0).xz())
            .filter(|way| {
                way.length() < rules.execution_reach
                    && way.normalize_or(ahead).dot(ahead) > rules.execution_aim.cos()
            })
            .min_by(|a, b| a.length().total_cmp(&b.length()));
        opening.set_if_neq(Opening(nearest));
    }
}

type Evader = (
    &'static Action,
    &'static Crouch,
    &'static Footing,
    &'static mut Evasion,
);

/// Rewards those who a blade only just missed. Being missed is not enough:
/// they must have been rolling, ducking or in the air.
pub(super) fn slip(
    time: Res<Time>,
    rules: Res<CombatRules>,
    mut blows: ResMut<Blows>,
    mut hits: MessageReader<Hit>,
    mut evaders: Query<Evader>,
    mut slipped: MessageWriter<Slipped>,
) {
    for (who, by) in blows.near.drain(..) {
        let Ok((action, crouch, footing, mut evasion)) = evaders.get_mut(who) else {
            continue;
        };
        let evading = matches!(action, Action::Dodging { .. } | Action::Stepping { .. })
            || crouch.0 > 0.5
            || matches!(footing, Footing::Falling { .. });
        if evading && evasion.rest <= 0.0 && evasion.danger.is_none() {
            evasion.danger = Some((by, rules.slip_wait));
        }
    }
    for hit in hits.read() {
        if let Ok((.., mut evasion)) = evaders.get_mut(hit.target) {
            evasion.danger = None;
            evasion.answer = None;
            evasion.rest = rules.slip_rest;
        }
    }
    let dt = time.delta_secs();
    for (who, mut evasion) in evaders
        .transmute_lens::<(Entity, &mut Evasion)>()
        .query()
        .iter_mut()
    {
        evasion.rest = (evasion.rest - dt).max(0.0);
        evasion.answer = evasion
            .answer
            .map(|(whom, left)| (whom, left - dt))
            .filter(|(_, left)| *left > 0.0);
        if let Some((past, wait)) = evasion.danger {
            evasion.danger = Some((past, wait - dt)).filter(|(_, wait)| *wait > 0.0);
            if evasion.danger.is_none() {
                evasion.rest = rules.slip_rest;
                evasion.answer = Some((past, rules.counter_window));
                slipped.write(Slipped { who, past });
            }
        }
    }
}

pub(super) fn reward_slips(
    rules: Res<CombatRules>,
    mut slipped: MessageReader<Slipped>,
    mut fighters: Query<&mut Qi>,
) {
    for slip in slipped.read() {
        if let Ok(mut qi) = fighters.get_mut(slip.who) {
            qi.gather(rules.qi_slip);
        }
    }
}
