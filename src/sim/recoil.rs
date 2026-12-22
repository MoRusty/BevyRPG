//! How blows throw the upper body about. A spring at the waist: knocked over
//! by a blow, it swings back upright.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::Facing;

/// How far the upper body is thrown over, as the horizontal direction (x, z)
/// of the lean with its angle in radians for a length.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Recoil {
    now: Vec2,
    before: Vec2,
    speed: Vec2,
}

impl Recoil {
    /// `blow` is in radians per second.
    pub fn knock(&mut self, blow: Vec2) {
        self.speed += blow;
    }

    /// The lean `part` of the way through the tick, as a turn of a body whose
    /// model faces +Z: a scaled axis within the model.
    pub fn turn(&self, facing: Facing, part: f32) -> Vec3 {
        let lean = self.before.lerp(self.now, part);
        Quat::from_rotation_y(-facing.0 - PI) * Vec3::new(lean.y, 0.0, -lean.x)
    }
}

pub(super) fn swing_back(time: Res<Time>, mut bodies: Query<&mut Recoil>) {
    /// Radians per second of the undamped spring, and the part of the damping
    /// that would stop it from ever overshooting.
    const PITCH: f32 = 15.0;
    const DAMPING: f32 = 0.55;
    /// Backs only bend so far.
    const FURTHEST: f32 = 0.65;
    let dt = time.delta_secs();
    for mut recoil in &mut bodies {
        recoil.before = recoil.now;
        let pull = recoil.now * PITCH * PITCH + recoil.speed * 2.0 * DAMPING * PITCH;
        let speed = recoil.speed - pull * dt;
        recoil.speed = speed;
        recoil.now = (recoil.now + speed * dt).clamp_length_max(FURTHEST);
    }
}
