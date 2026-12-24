//! How techniques look, beat by beat: what appears around whoever performs
//! one, at which moment of its clip.

use bevy::prelude::*;
use std::f32::consts::PI;

use super::{
    glow::{Hue, Kind, Painter, QiMaterial},
    particles::Particles,
};
use crate::sim::{Action, Clip, HitPause, Library, Species, Weapon};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (perform, lengthen_blades)
            .chain()
            .after(super::place_bodies),
    );
}

#[derive(Clone, Copy)]
enum Beat {
    /// Signs on the ground: whether a lotus, how wide, and for how long.
    Sigil(bool, f32, f32),
    Aura(f32, f32),
    /// Qi rushing in, from how far.
    Gather(f32),
    /// A ring along the ground, how wide and how strong.
    Shock(f32, f32),
    Dust(f32),
    Petals(f32),
    /// Splits the ground, from how far ahead and for how long.
    Crack(f32, f32),
    /// Lights up the surroundings.
    Flash(f32),
}

/// What happens at which second of a technique's clip.
fn score(clip: Clip) -> &'static [(f32, Beat)] {
    match clip {
        Clip::MoonTide => &[
            (0.02, Beat::Sigil(false, 4.2, 1.7)),
            (0.02, Beat::Gather(2.2)),
            (0.33, Beat::Flash(500_000.0)),
            (0.33, Beat::Shock(3.0, 0.5)),
            (0.76, Beat::Flash(500_000.0)),
            (0.76, Beat::Shock(3.4, 0.5)),
            (1.25, Beat::Flash(1_500_000.0)),
            (1.25, Beat::Shock(6.0, 0.9)),
            (1.25, Beat::Dust(0.7)),
        ],
        Clip::Lotus => &[
            (0.02, Beat::Sigil(true, 6.4, 1.5)),
            (0.02, Beat::Gather(2.6)),
            (0.36, Beat::Petals(6.0)),
            (0.36, Beat::Flash(700_000.0)),
            (0.40, Beat::Shock(6.0, 0.8)),
            (0.64, Beat::Petals(9.0)),
            (0.66, Beat::Shock(7.6, 1.0)),
            (0.90, Beat::Dust(0.4)),
        ],
        Clip::HeavenSplitter => &[
            (0.02, Beat::Sigil(false, 6.5, 1.9)),
            (0.02, Beat::Aura(2.0, 1.1)),
            (0.02, Beat::Gather(3.0)),
            (0.30, Beat::Shock(4.0, 0.6)),
            (0.30, Beat::Dust(0.5)),
            (0.45, Beat::Gather(3.4)),
            (0.75, Beat::Gather(3.4)),
            (1.17, Beat::Crack(0.7, 17.0)),
            (1.17, Beat::Shock(11.0, 1.2)),
            (1.18, Beat::Dust(1.0)),
            (1.17, Beat::Flash(5_000_000.0)),
        ],
        Clip::MyriadSwords => &[
            (0.02, Beat::Sigil(false, 7.0, 2.7)),
            (0.05, Beat::Aura(1.9, 2.4)),
            (0.10, Beat::Gather(3.2)),
            (0.45, Beat::Shock(5.0, 0.7)),
            (0.45, Beat::Flash(900_000.0)),
            (0.60, Beat::Gather(3.0)),
            (1.20, Beat::Shock(4.0, 0.7)),
        ],
        Clip::Execution => &[
            (0.02, Beat::Gather(1.8)),
            (0.80, Beat::Flash(2_500_000.0)),
            (0.80, Beat::Shock(5.0, 0.9)),
        ],
        Clip::Counter => &[
            (0.01, Beat::Dust(0.35)),
            (0.17, Beat::Flash(700_000.0)),
            (0.20, Beat::Shock(3.6, 0.6)),
        ],
        Clip::RollCut | Clip::RunCut => &[(0.17, Beat::Dust(0.25))],
        Clip::Light4 => &[(0.18, Beat::Dust(0.2))],
        Clip::Heavy1 => &[(0.40, Beat::Dust(0.35))],
        Clip::Heavy2 => &[(0.36, Beat::Dust(0.35))],
        Clip::Heavy3 => &[
            (0.30, Beat::Dust(0.25)),
            (0.57, Beat::Shock(4.0, 0.6)),
            (0.57, Beat::Flash(500_000.0)),
            (0.58, Beat::Dust(0.8)),
        ],
        Clip::Launcher => &[(0.20, Beat::Dust(0.35))],
        Clip::Cleave => &[(0.35, Beat::Shock(2.8, 0.45)), (0.36, Beat::Dust(0.5))],
        Clip::Whirl => &[
            (0.18, Beat::Dust(0.25)),
            (0.56, Beat::Shock(4.4, 0.6)),
            (0.58, Beat::Dust(0.4)),
        ],
        Clip::SlashLeap => &[(0.62, Beat::Dust(0.35))],
        _ => &[],
    }
}

/// How far through a technique's clip its beats have been shown.
#[derive(Component)]
struct Shown {
    attack: usize,
    until: f32,
}

type Performer = (
    Entity,
    &'static Species,
    &'static Action,
    &'static Weapon,
    &'static Transform,
    Option<&'static mut Shown>,
);

fn perform(mut performers: Query<Performer>, mut painter: Painter, mut particles: Particles) {
    for (who, species, action, weapon, body, shown) in &mut performers {
        let Action::Swinging {
            attack, elapsed, ..
        } = action
        else {
            if shown.is_some() {
                painter.commands.entity(who).remove::<Shown>();
            }
            continue;
        };
        let since = shown
            .as_ref()
            .filter(|shown| shown.attack == *attack && shown.until <= *elapsed)
            .map_or(-1.0, |shown| shown.until);
        let now = Shown {
            attack: *attack,
            until: *elapsed,
        };
        match shown {
            Some(mut shown) => *shown = now,
            None => {
                painter.commands.entity(who).insert(now);
            }
        }
        let clip = weapon.attack(*attack).clip;
        let hue = Hue::of(*species, clip);
        let feet = body.translation;
        let chest = feet + Vec3::Y * 1.1;
        let ahead = body.rotation * Vec3::NEG_Z;
        for &(at, beat) in score(clip) {
            if !(since < at && at <= *elapsed) {
                continue;
            }
            match beat {
                Beat::Sigil(lotus, wide, life) => painter.sigil(who, feet, hue, lotus, wide, life),
                Beat::Aura(wide, life) => painter.aura(who, feet, hue, wide, life),
                Beat::Gather(reach) => particles.gather(chest, reach, 90.0, hue),
                Beat::Shock(wide, strength) => painter.shock(feet, hue, wide, strength),
                Beat::Dust(strength) => particles.dust(feet + Vec3::Y * 0.1, strength),
                Beat::Petals(speed) => particles.petals(chest, speed, 60.0),
                Beat::Crack(from, long) => {
                    painter.crack(feet + ahead * from, ahead, long, hue);
                    for step in 0..7 {
                        let along = feet + ahead * (from + 0.8 + step as f32 * 1.0);
                        particles.sparks(along, Vec3::Y * 1.1, 7.0, 22.0, hue);
                        particles.dust(along + Vec3::Y * 0.1, 0.25);
                    }
                }
                Beat::Flash(power) => painter.flash(chest + ahead, hue, power, 0.4),
            }
        }
    }
}

/// The qi that makes a blade longer than it is.
#[derive(Component)]
struct LongBlade(Entity);

type Blade = (
    Entity,
    &'static LongBlade,
    &'static MeshMaterial3d<QiMaterial>,
    &'static mut Transform,
);

type Wielder = (
    &'static Species,
    &'static Action,
    &'static Weapon,
    &'static HitPause,
    &'static Transform,
);

/// Shows qi along the blade for as long as it reaches further than steel.
fn lengthen_blades(
    fixed: Res<Time<Fixed>>,
    library: Res<Library>,
    wielders: Query<(Entity, Wielder), Without<LongBlade>>,
    mut blades: Query<Blade, Without<Camera3d>>,
    mut painter: Painter,
) {
    /// Seconds before the first cut and after the last.
    const EARLY: f32 = 0.55;
    const LATE: f32 = 0.42;
    let shown = |(species, action, weapon, pause, body): Wielder2| {
        let Action::Swinging {
            attack,
            elapsed,
            before,
            ..
        } = action
        else {
            return None;
        };
        let swing = weapon.attack(*attack);
        let (first, last) = (swing.cuts.first()?, swing.cuts.last()?);
        let part = if pause.frozen() {
            1.0
        } else {
            fixed.overstep_fraction()
        };
        let now = before.lerp(*elapsed, part);
        let (from, to) = ((first.from - EARLY).max(0.0), last.to + LATE);
        if swing.reach < 1.0 || !(from..to).contains(&now) {
            return None;
        }
        let joints = library.of(*species).joints(swing.clip, now);
        let &(hilt, tip, _) = swing.edges.first()?;
        let (hilt, tip) = swing.edge(&joints, hilt, tip);
        let mut place = *body;
        // The model faces the other way from its body.
        place.rotate_local_y(PI);
        let (hilt, tip) = (place.transform_point(hilt), place.transform_point(tip));
        let way = (tip - hilt).normalize_or(Vec3::Y);
        let long = hilt.distance(tip);
        // Its guard sits a third of the way up the shape, so it starts lower.
        let whole = long / 0.8;
        let middle = tip - way * whole * 0.5;
        let wide = whole.powf(0.75);
        // Hovers open until the last cut is done, then burns away.
        let through = if now < last.to {
            (now - from) / (last.to - from) * 0.7
        } else {
            0.7 + 0.3 * (now - last.to) / LATE
        };
        let place = Transform::from_translation(middle)
            .with_rotation(Quat::from_rotation_arc(Vec3::Z, way))
            .with_scale(Vec3::new(wide, wide, whole));
        Some((place, through, Hue::of(*species, swing.clip)))
    };

    let mut have = Vec::new();
    for (entity, blade, material, mut place) in &mut blades {
        let Some((at, through, _)) = wielders
            .get(blade.0)
            .ok()
            .and_then(|(_, wielder)| shown(wielder))
        else {
            painter.commands.entity(entity).despawn();
            continue;
        };
        have.push(blade.0);
        *place = at;
        if let Some(mut material) = painter.materials.get_mut(&material.0) {
            material.shape.y = through;
        }
    }
    for (who, wielder) in &wielders {
        if have.contains(&who) {
            continue;
        }
        if let Some((place, through, hue)) = shown(wielder) {
            let material = QiMaterial::new(Kind::Body, hue).with(through, 0.0, 0.8);
            let material = painter.materials.add(material);
            painter.commands.spawn((
                LongBlade(who),
                Mesh3d(painter.shapes.sword.clone()),
                MeshMaterial3d(material),
                place,
                bevy::light::NotShadowCaster,
            ));
        }
    }
}

type Wielder2<'a> = (
    &'a Species,
    &'a Action,
    &'a Weapon,
    &'a HitPause,
    &'a Transform,
);
