//! What a blow looks like where it lands: the line of the cut hanging in the
//! air, sparks thrown along it, dust under a heavy one, and a victim shuddering
//! while the blow hangs.

use bevy::prelude::*;

use super::{
    glow::{Hue, Painter},
    particles::Particles,
};
use crate::sim::{
    Action, Broken, Clip, Evaded, Hit, HitPause, Parried, Position, Slipped, Species, Weapon,
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, (land, deflect, reveal, kick_off));
}

/// Dust behind whoever throws themselves out of the way.
fn kick_off(mut evaded: MessageReader<Evaded>, bodies: Query<&Position>, mut particles: Particles) {
    for evaded in evaded.read() {
        if let Ok(feet) = bodies.get(evaded.who) {
            let behind = Vec3::new(-evaded.way.x, 0.0, -evaded.way.y) * 0.35;
            let strength = if evaded.rolled { 0.35 } else { 0.22 };
            particles.dust(feet.0 + behind + Vec3::Y * 0.06, strength);
        }
    }
}

fn land(
    mut hits: MessageReader<Hit>,
    attackers: Query<(&Species, &Action, Option<&Weapon>)>,
    positions: Query<&Position>,
    mut painter: Painter,
    mut particles: Particles,
) {
    /// The weight from which a blow raises dust.
    const HEAVY: f32 = 0.85;
    for hit in hits.read() {
        let hue = attackers
            .get(hit.attacker)
            .map_or(Hue::STEEL, |(species, action, weapon)| {
                match (action, weapon) {
                    (Action::Swinging { attack, .. }, Some(weapon)) => {
                        Hue::of(*species, weapon.attack(*attack).clip)
                    }
                    // Whatever they threw goes on without them.
                    _ => Hue::of(*species, Clip::MyriadSwords),
                }
            });
        let weight = hit.weight;
        // Embers from steel on a body, whatever qi it carried.
        let embers = Hue {
            hot: LinearRgba::rgb(9.0, 3.6, 0.9),
            glow: LinearRgba::rgb(3.0, 0.7, 0.1),
        };
        let along = (hit.direction + Vec3::Y * 0.25).normalize_or(Vec3::Y);
        particles.sparks(
            hit.point,
            along,
            4.5 + 6.0 * weight,
            16.0 + 34.0 * weight,
            embers,
        );
        painter.gash(
            hit.point,
            hit.direction,
            1.3 + 2.2 * weight,
            hue,
            0.10 + 0.10 * weight,
        );
        painter.flare(hit.point, hue, 0.8 + 1.4 * weight, 0.12 + 0.10 * weight);
        if weight > HEAVY {
            particles.sparks(hit.point, along, 8.0, 34.0, hue);
            painter.flash(hit.point, hue, 900_000.0 * weight, 0.25);
            if let Ok(feet) = positions.get(hit.target) {
                particles.dust(feet.0 + Vec3::Y * 0.08, 0.35);
                painter.shock(feet.0, hue, 3.2, 0.5);
            }
        }
    }
}

fn deflect(mut parries: MessageReader<Parried>, mut painter: Painter, mut particles: Particles) {
    for parry in parries.read() {
        particles.sparks(parry.point, Vec3::Y * 0.4, 10.0, 70.0, Hue::GOLD);
        particles.sparks(parry.point, Vec3::ZERO, 7.0, 30.0, Hue::STEEL);
        painter.flare(parry.point, Hue::GOLD, 2.6, 0.26);
        painter.flash(parry.point, Hue::GOLD, 1_400_000.0, 0.25);
    }
}

/// A posture that breaks, and a blade let past.
fn reveal(
    mut broken: MessageReader<Broken>,
    mut slipped: MessageReader<Slipped>,
    bodies: Query<&Position>,
    mut painter: Painter,
    mut particles: Particles,
) {
    for broken in broken.read() {
        if let Ok(feet) = bodies.get(broken.who) {
            let chest = feet.0 + Vec3::Y * 1.1;
            painter.shock(feet.0, Hue::BLOOD, 6.0, 1.0);
            painter.flare(chest, Hue::BLOOD, 4.0, 0.45);
            painter.sigil(broken.who, feet.0, Hue::BLOOD, false, 3.0, 2.4);
            painter.flash(chest, Hue::BLOOD, 2_000_000.0, 0.5);
            particles.sparks(chest, Vec3::Y * 0.3, 8.0, 60.0, Hue::BLOOD);
        }
    }
    for slip in slipped.read() {
        if let Ok(feet) = bodies.get(slip.who) {
            painter.shock(feet.0, Hue::JADE, 4.0, 0.7);
            particles.motes(feet.0 + Vec3::Y, 0.8, Hue::JADE);
            particles.gather(feet.0 + Vec3::Y, 1.6, 50.0, Hue::JADE);
        }
    }
}

/// Shakes a victim in place for as long as the blow hangs. Runs after bodies
/// have been placed.
pub(super) fn shudder(time: Res<Time>, mut victims: Query<(&HitPause, &Action, &mut Transform)>) {
    /// Metres either way, and radians per second.
    const REACH: f32 = 0.022;
    const RATE: f32 = 190.0;
    for (pause, action, mut transform) in &mut victims {
        if let Action::Staggered { push, .. } | Action::Dead { push, .. } = action
            && pause.frozen()
        {
            let way = push.normalize_or_zero();
            let shift = REACH * (time.elapsed_secs() * RATE).sin();
            transform.translation += Vec3::new(way.x, 0.0, way.y) * shift;
        }
    }
}
