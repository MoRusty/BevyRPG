//! A training partner: peaceful until struck, then fights back until someone
//! falls or the other gives up and leaves.

use bevy::prelude::*;

use super::{Action, ActionIntent, Bystander, Hit, LookIntent, Move, MoveIntent, Position, Weapon};

/// One thing a partner does: wait, open with a swing, then maybe follow it up.
#[derive(Clone, Copy, Debug)]
pub struct Phrase {
    /// Seconds before it.
    pub wait: f32,
    pub opener: usize,
    pub follow_ups: usize,
}

#[derive(Component, Clone, Debug)]
#[require(Bystander)]
pub struct Sparring {
    /// Who struck last, while there is a quarrel.
    pub opponent: Option<Entity>,
    /// Gone through in turn. Uneven, so that the next swing has to be seen
    /// rather than counted.
    pub routine: Vec<Phrase>,
    /// Phrases started so far.
    pub phrases: usize,
    /// Seconds until the next one.
    pub wait: f32,
    /// Swings begun in this one, and how many should follow its first.
    pub swings: usize,
    pub follow_ups: usize,
    /// How far the swing was, when last looked at.
    pub elapsed: f32,
    /// Metres kept from the opponent, at least and at most.
    pub distance: (f32, f32),
    /// Fraction of full speed when closing in.
    pub pace: f32,
    /// Metres beyond which the opponent has left.
    pub gives_up: f32,
}

impl Default for Sparring {
    fn default() -> Self {
        let phrase = |wait, opener, follow_ups| Phrase {
            wait,
            opener,
            follow_ups,
        };
        Self {
            opponent: None,
            routine: vec![
                phrase(1.0, Weapon::LEVEL, 0),
                phrase(0.9, Weapon::LOW, 0),
                phrase(1.2, Weapon::RISING, 1),
                phrase(0.6, Weapon::LEVEL, 0),
                phrase(1.4, Weapon::LOW, 0),
                phrase(0.8, Weapon::RISING, 2),
            ],
            phrases: 0,
            wait: 0.0,
            swings: 0,
            follow_ups: 0,
            elapsed: f32::MAX,
            distance: (1.3, 2.0),
            pace: 0.5,
            gives_up: 9.0,
        }
    }
}

impl Sparring {
    fn next(&self) -> Option<Phrase> {
        let next = self.phrases % self.routine.len().max(1);
        self.routine.get(next).copied()
    }
}

pub(super) fn take_offence(mut hits: MessageReader<Hit>, mut partners: Query<&mut Sparring>) {
    for hit in hits.read() {
        if let Ok(mut partner) = partners.get_mut(hit.target) {
            if partner.opponent.is_none() {
                partner.wait = partner.next().map_or(1.0, |phrase| phrase.wait);
            }
            partner.opponent = Some(hit.attacker);
        }
    }
}

type Partner = (
    &'static mut Sparring,
    &'static Position,
    &'static Action,
    &'static mut LookIntent,
    &'static mut MoveIntent,
    &'static mut ActionIntent,
);

pub(super) fn spar(
    time: Res<Time>,
    others: Query<(&Position, &Action)>,
    mut partners: Query<Partner>,
) {
    for (mut partner, position, action, mut look, mut movement, mut intent) in &mut partners {
        movement.0 = Vec2::ZERO;
        let Some(opponent) = partner.opponent else {
            continue;
        };
        let target = others
            .get(opponent)
            .ok()
            .filter(|(_, theirs)| !matches!(theirs, Action::Dead { .. }))
            .map(|(theirs, _)| (theirs.0 - position.0).xz())
            .filter(|offset| offset.length() < partner.gives_up);
        let Some(offset) = target.filter(|_| !matches!(action, Action::Dead { .. })) else {
            partner.opponent = None;
            continue;
        };

        let towards = offset.normalize_or_zero();
        look.0 = Some(towards);
        let (nearest, furthest) = partner.distance;
        match action {
            Action::Free => {
                partner.swings = 0;
                partner.elapsed = f32::MAX;
            }
            Action::Swinging { elapsed, .. } => {
                if *elapsed < partner.elapsed {
                    // One more swing of the phrase has begun.
                    partner.swings += 1;
                }
                partner.elapsed = *elapsed;
                if partner.swings <= partner.follow_ups {
                    // Kept wanting until the swing allows it.
                    intent.0 = Some((Move::Attack, 0.05));
                }
                continue;
            }
            _ => continue,
        }
        if offset.length() > furthest {
            movement.0 = towards * partner.pace;
        } else if offset.length() < nearest {
            movement.0 = -towards * partner.pace;
        }
        partner.wait -= time.delta_secs();
        if offset.length() <= furthest
            && partner.wait <= 0.0
            && let Some(phrase) = partner.next()
        {
            intent.0 = Some((Move::Slash(phrase.opener), 0.1));
            partner.follow_ups = phrase.follow_ups;
            partner.phrases += 1;
            partner.wait = partner.next().map_or(1.0, |phrase| phrase.wait);
        }
    }
}
