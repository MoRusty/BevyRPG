//! Feet that grip the ground. The clips and the moves between them slide the
//! feet about; here a foot stays where it was set down until it is lifted, or
//! takes a quick step once the body has left it too far behind.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::{
    motion::{LEGS, bent_knee},
    poses::Joints,
};

/// Heights are in metres above the ground, of the ball of the foot.
#[derive(Resource, Clone, Copy, Debug)]
pub struct Tread {
    /// Below this a foot is set down, and above the other it is lifted.
    pub down: f32,
    pub up: f32,
    /// Metres that a foot may stay behind before it steps after the body, one
    /// foot at a time, and the metres at which it no longer waits its turn.
    pub slack: f32,
    pub most: f32,
    /// How long such a step takes, and how high it goes.
    pub seconds: f32,
    pub height: f32,
    /// How quickly a foot in the air returns to where the clip has it.
    pub ease: f32,
    /// Ground speed above which someone who is free is walking, not standing.
    pub walking: f32,
}

impl Default for Tread {
    fn default() -> Self {
        Self {
            down: 0.050,
            up: 0.060,
            slack: 0.17,
            most: 0.34,
            seconds: 0.13,
            height: 0.07,
            ease: 16.0,
            walking: 0.25,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Grip {
    #[default]
    Loose,
    /// Set down at this place (x, z) in the world.
    Held(Vec2),
    /// Catching up, from so far off, and the share of the step that is done.
    Stepping(Vec2, f32),
}

#[derive(Clone, Copy, Debug, Default)]
struct Foot {
    grip: Grip,
    /// Metres from where the clip has it, now and one tick ago.
    shift: Vec3,
    before: Vec3,
}

/// How both feet, left and right, stand on the ground.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Stance([Foot; 2]);

impl Stance {
    /// Metres by which each foot is off its place in the clip, `part` of the
    /// way through the tick.
    pub fn shifts(&self, part: f32) -> [Vec3; 2] {
        self.0.map(|foot| foot.before.lerp(foot.shift, part))
    }

    /// Moves the legs of a body, given in the world, so that its feet stay put.
    pub(super) fn plant(
        &mut self,
        joints: &mut Joints,
        ground: f32,
        standing: bool,
        tread: &Tread,
        dt: f32,
    ) {
        for side in 0..LEGS.len() {
            let [thigh, knee, foot, toe] = LEGS[side].map(|joint| joints[joint as usize]);
            let other = matches!(self.0[1 - side].grip, Grip::Stepping(..));
            let this = &mut self.0[side];
            this.before = this.shift;
            let height = toe.y - ground;
            let reach = thigh.distance(knee) + knee.distance(foot) - 0.005;
            let reaches = |shift: Vec3| thigh.distance(foot + shift) <= reach;

            if !standing {
                this.grip = Grip::Loose;
            }
            match this.grip {
                Grip::Held(_) if height > tread.up => this.grip = Grip::Loose,
                Grip::Held(at) => {
                    let behind = at - toe.xz();
                    let far = behind.length();
                    this.shift = Vec3::new(behind.x, 0.0, behind.y);
                    if far > tread.most || !reaches(this.shift) || (far > tread.slack && !other) {
                        this.grip = Grip::Stepping(behind, 0.0);
                    }
                }
                _ => {}
            }
            match &mut this.grip {
                Grip::Held(_) => {}
                Grip::Loose => {
                    this.shift *= (-tread.ease * dt).exp();
                    if standing && height < tread.down {
                        this.grip = Grip::Held((toe + this.shift).xz());
                    }
                }
                Grip::Stepping(from, through) => {
                    *through = (*through + dt / tread.seconds).min(1.0);
                    let left = 1.0 - EaseFunction::SmoothStep.sample_clamped(*through);
                    let high = (*through * PI).sin() * tread.height;
                    let high = high * (from.length() / tread.slack).min(1.0);
                    this.shift = Vec3::new(from.x * left, high, from.y * left);
                    if *through >= 1.0 {
                        this.grip = Grip::Loose;
                    }
                }
            }
            // Legs are only so long.
            if !reaches(this.shift) {
                let within = (0..6).fold((0.0, 1.0), |(near, far), _| {
                    let middle = f32::midpoint(near, far);
                    if reaches(this.shift * middle) {
                        (middle, far)
                    } else {
                        (near, middle)
                    }
                });
                this.shift *= within.0;
            }

            let [_, bend, end, ball] = LEGS[side];
            joints[bend as usize] = bent_knee(thigh, knee, foot, foot + this.shift);
            joints[end as usize] = foot + this.shift;
            joints[ball as usize] = toe + this.shift;
        }
    }
}
