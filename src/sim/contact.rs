//! The solid shape of a posed body, and where a moving blade touches it.

use bevy::prelude::*;

use super::{motion::Pose, poses::Joint, species::Limb};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Head,
    Torso,
    Arm,
    Leg,
}

#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub part: Part,
    /// On the surface of the body.
    pub point: Vec3,
}

/// Where a blade between two points, `girth` thick to either side, meets a
/// body `part` of the way through the tick. The deepest contact wins.
pub fn touch(
    blade: (Vec3, Vec3),
    girth: f32,
    limbs: &[Limb],
    body: &Pose,
    part: f32,
) -> Option<Contact> {
    limbs
        .iter()
        .filter_map(|&(from, to, thickness, kind)| {
            let limb = (body.at(from, part), body.at(to, part));
            let (on_blade, on_limb) = closest(blade, limb);
            let depth = thickness + girth - on_blade.distance(on_limb);
            let out = (on_blade - on_limb).normalize_or(Vec3::Y);
            (depth > 0.0).then_some((depth, kind, on_limb + out * thickness))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, part, point)| Contact { part, point })
}

/// Whether two blades meet, allowing for the reach of a deliberate block.
pub fn blades_meet(blade: (Vec3, Vec3), girth: f32, body: &Pose, part: f32) -> Option<Vec3> {
    const GUARD: f32 = 0.10;
    let guard = (body.at(Joint::Hilt, part), body.at(Joint::Tip, part));
    let (a, b) = closest(blade, guard);
    (a.distance(b) < GUARD + girth).then_some(a.midpoint(b))
}

/// The closest points of two line segments, one on each.
fn closest(a: (Vec3, Vec3), b: (Vec3, Vec3)) -> (Vec3, Vec3) {
    let (along_a, along_b, between) = (a.1 - a.0, b.1 - b.0, a.0 - b.0);
    let (aa, bb, ab) = (
        along_a.length_squared().max(1e-9),
        along_b.length_squared().max(1e-9),
        along_a.dot(along_b),
    );
    let (ar, br) = (along_a.dot(between), along_b.dot(between));
    let spread = aa * bb - ab * ab;
    let mut s = if spread > 1e-9 {
        ((ab * br - ar * bb) / spread).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut t = (ab * s + br) / bb;
    if !(0.0..=1.0).contains(&t) {
        t = t.clamp(0.0, 1.0);
        s = ((ab * t - ar) / aa).clamp(0.0, 1.0);
    }
    (a.0 + along_a * s, b.0 + along_b * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closest_points_of_crossing_parallel_and_distant_segments() {
        let x = (Vec3::NEG_X, Vec3::X);
        let above = |from: Vec3, to: Vec3| (from + Vec3::Y, to + Vec3::Y);
        for (other, distance) in [
            (above(Vec3::NEG_Z, Vec3::Z), 1.0),
            (above(Vec3::NEG_X, Vec3::X), 1.0),
            ((Vec3::X * 3.0, Vec3::X * 5.0), 2.0),
            ((Vec3::new(1.0, 4.0, 3.0), Vec3::new(1.0, 9.0, 3.0)), 5.0),
        ] {
            let (a, b) = closest(x, other);
            assert!((a.distance(b) - distance).abs() < 1e-5, "{other:?}");
        }
    }
}
