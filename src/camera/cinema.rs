//! Moments that deserve a closer look: time slows, the camera moves in, and
//! the lens reacts. Only the player's own moments count.

use bevy::{
    post_process::effect_stack::{ChromaticAberration, Vignette},
    prelude::*,
};

use super::tactical::TacticalRig;
use crate::sim::{Action, Broken, Clip, Hit, Parried, Player, Slipped, Weapon};

#[derive(Resource, Clone, Debug)]
pub struct CinemaSettings {
    /// Whether time may slow down.
    pub slow_motion: bool,
    /// How far the camera moves of its own accord. Zero keeps it still.
    pub movement: f32,
    /// How strongly the lens reacts to blows.
    pub lens: f32,
}

impl Default for CinemaSettings {
    fn default() -> Self {
        Self {
            slow_motion: true,
            movement: 1.0,
            lens: 1.0,
        }
    }
}

/// How the current moment is shown.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Cinema {
    /// How fast time should run, and for how many real seconds.
    slow: Option<(f32, f32)>,
    /// How much the lens is upset, from 0 to 1.
    upset: f32,
    /// Darkness around the edges, from 0 to 1.
    dark: f32,
}

impl Cinema {
    /// The slowest moment wins, and the longest.
    fn slow(&mut self, speed: f32, seconds: f32) {
        let (already, left) = self.slow.unwrap_or((1.0, 0.0));
        self.slow = Some((already.min(speed), left.max(seconds)));
    }
}

/// How the camera should stand for this moment, compared to where the player
/// put it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    /// Share of the distance.
    pub distance: f32,
    /// Radians around, and radians lower.
    pub around: f32,
    pub lower: f32,
    /// Metres ahead of the player to look at.
    pub ahead: f32,
}

impl Default for Framing {
    fn default() -> Self {
        Self {
            distance: 1.0,
            around: 0.0,
            lower: 0.0,
            ahead: 0.0,
        }
    }
}

impl Framing {
    fn approach(&mut self, to: Self, rate: f32, dt: f32) {
        self.distance.smooth_nudge(&to.distance, rate, dt);
        self.around.smooth_nudge(&to.around, rate, dt);
        self.lower.smooth_nudge(&to.lower, rate, dt);
        self.ahead.smooth_nudge(&to.ahead, rate, dt);
    }

    /// How a technique is best seen.
    fn of(clip: Clip, elapsed: f32) -> Option<Self> {
        let frame = |distance, around, lower, ahead| Self {
            distance,
            around,
            lower,
            ahead,
        };
        Some(match clip {
            Clip::Execution if elapsed < 1.25 => frame(0.52, 0.45, 0.24, 0.7),
            Clip::HeavenSplitter if elapsed < 0.95 => frame(0.80, 0.0, 0.20, 0.5),
            Clip::HeavenSplitter if elapsed < 1.7 => frame(1.12, 0.0, 0.04, 3.0),
            Clip::MyriadSwords if elapsed < 1.1 => frame(0.82, 0.0, 0.18, 0.0),
            Clip::MyriadSwords if elapsed < 2.2 => frame(1.05, 0.0, 0.05, 2.0),
            Clip::MoonTide if elapsed < 1.4 => frame(0.95, 0.0, 0.05, 1.5),
            Clip::Lotus if elapsed < 1.1 => frame(0.88, 0.25, 0.08, 0.0),
            _ => return None,
        })
    }
}

/// Decides how this moment should look.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Moments<'w, 's> {
    hits: MessageReader<'w, 's, Hit>,
    parries: MessageReader<'w, 's, Parried>,
    broken: MessageReader<'w, 's, Broken>,
    slipped: MessageReader<'w, 's, Slipped>,
}

pub(super) fn direct(
    real: Res<Time<Real>>,
    settings: Res<CinemaSettings>,
    mut clock: ResMut<Time<Virtual>>,
    mut cinema: ResMut<Cinema>,
    mut moments: Moments,
    player: Single<(Entity, &Action, &Weapon), With<Player>>,
    mut rig: Single<&mut TacticalRig>,
) {
    let dt = real.delta_secs().min(0.1);
    let (player, action, weapon) = *player;
    let performing = match action {
        Action::Swinging {
            attack, elapsed, ..
        } => Some((weapon.attack(*attack).clip, *elapsed)),
        _ => None,
    };
    let executing = performing.is_some_and(|(clip, _)| clip == Clip::Execution);

    for hit in moments.hits.read() {
        if hit.target == player || hit.attacker == player {
            cinema.upset = (cinema.upset + 0.55 * hit.weight * hit.weight).min(1.0);
        }
        if hit.attacker == player && executing && hit.weight >= 1.0 {
            cinema.slow(0.22, 0.42);
        }
    }
    for parry in moments.parries.read() {
        if parry.defender == player {
            cinema.upset = (cinema.upset + 0.45).min(1.0);
            cinema.slow(0.35, 0.12);
        }
    }
    for broken in moments.broken.read() {
        if broken.who == player || broken.by == player {
            cinema.upset = 1.0;
            cinema.slow(0.28, 0.38);
        }
    }
    for slip in moments.slipped.read() {
        if slip.who == player {
            cinema.upset = cinema.upset.max(0.5);
            cinema.slow(0.30, 0.42);
        }
    }
    // Hangs in the air for a breath before heaven comes down.
    if let Some((Clip::HeavenSplitter, elapsed)) = performing
        && (0.84..0.98).contains(&elapsed)
    {
        cinema.slow(0.45, 0.02);
    }

    let speed = match &mut cinema.slow {
        Some((speed, left)) => {
            *left -= dt;
            // Eases back in over the last moments.
            let back = 1.0 - (*left / 0.15).clamp(0.0, 1.0);
            let now = speed.lerp(1.0, back);
            if *left <= 0.0 {
                cinema.slow = None;
            }
            now
        }
        None => 1.0,
    };
    let speed = if settings.slow_motion { speed } else { 1.0 };
    if (clock.relative_speed() - speed).abs() > 1e-3 {
        clock.set_relative_speed(speed);
    }

    let wanted = performing
        .and_then(|(clip, elapsed)| Framing::of(clip, elapsed))
        .unwrap_or_default();
    let still = Framing::default();
    let share = settings.movement;
    let wanted = Framing {
        distance: still.distance.lerp(wanted.distance, share),
        around: wanted.around * share,
        lower: wanted.lower * share,
        ahead: wanted.ahead * share,
    };
    let rate = if wanted == still { 3.2 } else { 6.0 };
    rig.framing.approach(wanted, rate, dt);

    cinema.upset = (cinema.upset - 3.4 * dt).max(0.0);
    let dark = if executing || speed < 0.6 { 1.0 } else { 0.0 };
    cinema.dark.smooth_nudge(&dark, 9.0, dt);
}

pub(super) fn upset_lens(
    settings: Res<CinemaSettings>,
    cinema: Res<Cinema>,
    mut lens: Single<(&mut ChromaticAberration, &mut Vignette)>,
) {
    let (fringes, edges) = &mut *lens;
    fringes.intensity = 0.022 * cinema.upset * cinema.upset * settings.lens;
    edges.intensity = 0.28 + 0.5 * cinema.dark * settings.lens;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_in_slow_motion_never_speeds_time_up() {
        let mut cinema = Cinema::default();
        cinema.slow(0.25, 0.4);
        cinema.slow(0.6, 0.1);
        assert_eq!(cinema.slow, Some((0.25, 0.4)));
    }

    #[test]
    fn the_camera_only_moves_for_techniques() {
        assert_eq!(Framing::of(Clip::SlashRising, 0.2), None);
        assert!(Framing::of(Clip::Execution, 0.2).is_some());
    }
}
