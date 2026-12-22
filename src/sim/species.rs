//! What kinds of body there are, and how each is built.

use bevy::prelude::*;

use super::{
    contact::Part,
    motion::GaitSettings,
    poses::{Joint, Joints},
};

#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Species {
    #[default]
    Human,
    /// A wolf that qi has got into, twice the size it should be.
    Wolf,
    /// The same happened to this bull.
    Bull,
}

/// A rounded limb between two joints, with its thickness in metres.
pub type Limb = (Joint, Joint, f32, Part);

/// What sets one kind of body apart from another.
#[derive(Clone, Copy, Debug)]
pub struct Anatomy {
    pub limbs: &'static [Limb],
    pub gaits: GaitSettings,
    /// How little blows shift it, next to a person.
    pub heft: f32,
    /// Blows lighter than this don't stop it from what it is doing.
    pub steady: f32,
    /// Whether a heavy blow throws it off its feet.
    pub topples: bool,
}

const HUMAN: Anatomy = Anatomy {
    limbs: &[
        (Joint::Neck, Joint::Head, 0.10, Part::Head),
        (Joint::Hips, Joint::Chest, 0.14, Part::Torso),
        (Joint::Chest, Joint::Neck, 0.12, Part::Torso),
        (Joint::ShoulderL, Joint::ShoulderR, 0.08, Part::Torso),
        (Joint::ShoulderL, Joint::ElbowL, 0.05, Part::Arm),
        (Joint::ElbowL, Joint::HandL, 0.045, Part::Arm),
        (Joint::ShoulderR, Joint::ElbowR, 0.05, Part::Arm),
        (Joint::ElbowR, Joint::HandR, 0.045, Part::Arm),
        (Joint::ThighL, Joint::KneeL, 0.08, Part::Leg),
        (Joint::KneeL, Joint::FootL, 0.055, Part::Leg),
        (Joint::FootL, Joint::ToeL, 0.045, Part::Leg),
        (Joint::ThighR, Joint::KneeR, 0.08, Part::Leg),
        (Joint::KneeR, Joint::FootR, 0.055, Part::Leg),
        (Joint::FootR, Joint::ToeR, 0.045, Part::Leg),
        (Joint::ThighL, Joint::Hips, 0.10, Part::Torso),
        (Joint::ThighR, Joint::Hips, 0.10, Part::Torso),
    ],
    gaits: GaitSettings {
        walk_speed: 1.07,
        walk_seconds: 1.333,
        jog_speed: 5.72,
        jog_seconds: 0.917,
        crouch_speed: 0.62,
        crouch_seconds: 2.0,
        turn_stepping: 0.1,
        smoothing: 20.0,
    },
    heft: 1.0,
    steady: 0.0,
    topples: true,
};

const WOLF: Anatomy = Anatomy {
    limbs: &[
        (Joint::Head, Joint::Nose, 0.12, Part::Head),
        (Joint::Neck, Joint::Head, 0.18, Part::Head),
        (Joint::Chest, Joint::Neck, 0.20, Part::Torso),
        (Joint::Hips, Joint::Chest, 0.18, Part::Torso),
        (Joint::ShoulderL, Joint::ElbowL, 0.12, Part::Arm),
        (Joint::ElbowL, Joint::HandL, 0.055, Part::Arm),
        (Joint::ShoulderR, Joint::ElbowR, 0.12, Part::Arm),
        (Joint::ElbowR, Joint::HandR, 0.055, Part::Arm),
        (Joint::Hips, Joint::ThighL, 0.16, Part::Torso),
        (Joint::ThighL, Joint::KneeL, 0.10, Part::Leg),
        (Joint::KneeL, Joint::FootL, 0.05, Part::Leg),
        (Joint::FootL, Joint::ToeL, 0.05, Part::Leg),
        (Joint::Hips, Joint::ThighR, 0.16, Part::Torso),
        (Joint::ThighR, Joint::KneeR, 0.10, Part::Leg),
        (Joint::KneeR, Joint::FootR, 0.05, Part::Leg),
        (Joint::FootR, Joint::ToeR, 0.05, Part::Leg),
    ],
    gaits: GaitSettings {
        walk_speed: 0.75,
        walk_seconds: 1.042,
        jog_speed: 4.7,
        jog_seconds: 0.542,
        turn_stepping: 0.25,
        smoothing: 14.0,
        ..HUMAN.gaits
    },
    heft: 0.9,
    steady: 0.0,
    topples: true,
};

const BULL: Anatomy = Anatomy {
    limbs: &[
        (Joint::Head, Joint::Nose, 0.19, Part::Head),
        // Horn to horn.
        (Joint::Hilt, Joint::Tip, 0.06, Part::Head),
        (Joint::Neck, Joint::Head, 0.32, Part::Head),
        (Joint::Chest, Joint::Neck, 0.48, Part::Torso),
        (Joint::Hips, Joint::Chest, 0.37, Part::Torso),
        (Joint::ShoulderL, Joint::ElbowL, 0.18, Part::Arm),
        (Joint::ElbowL, Joint::HandL, 0.11, Part::Arm),
        (Joint::ShoulderR, Joint::ElbowR, 0.18, Part::Arm),
        (Joint::ElbowR, Joint::HandR, 0.11, Part::Arm),
        (Joint::Hips, Joint::ThighL, 0.27, Part::Torso),
        (Joint::ThighL, Joint::KneeL, 0.17, Part::Leg),
        (Joint::KneeL, Joint::FootL, 0.08, Part::Leg),
        (Joint::FootL, Joint::ToeL, 0.07, Part::Leg),
        (Joint::Hips, Joint::ThighR, 0.27, Part::Torso),
        (Joint::ThighR, Joint::KneeR, 0.17, Part::Leg),
        (Joint::KneeR, Joint::FootR, 0.08, Part::Leg),
        (Joint::FootR, Joint::ToeR, 0.07, Part::Leg),
    ],
    gaits: GaitSettings {
        walk_speed: 1.1,
        walk_seconds: 1.167,
        jog_speed: 4.0,
        jog_seconds: 0.583,
        turn_stepping: 0.5,
        smoothing: 10.0,
        ..HUMAN.gaits
    },
    heft: 4.0,
    steady: 0.9,
    topples: false,
};

impl Species {
    pub const ALL: [Self; 3] = [Self::Human, Self::Wolf, Self::Bull];

    pub fn anatomy(self) -> &'static Anatomy {
        match self {
            Self::Human => &HUMAN,
            Self::Wolf => &WOLF,
            Self::Bull => &BULL,
        }
    }

    /// Turns the upper body, or a beast's neck and head, by a scaled axis.
    /// The view bends the same bones by the same shares.
    pub(super) fn bend(self, joints: &mut Joints, bend: Vec3) {
        if self == Self::Human {
            bend_back(joints, bend);
            return;
        }
        /// Each bone's share of the turn, and the joints it carries.
        const NECK: [(Joint, f32, &[Joint]); 2] = [
            (
                Joint::Neck,
                0.5,
                &[Joint::Head, Joint::Nose, Joint::Hilt, Joint::Tip],
            ),
            (Joint::Head, 0.5, &[Joint::Nose, Joint::Hilt, Joint::Tip]),
        ];
        for (bone, share, carried) in NECK {
            let pivot = joints[bone as usize];
            let turn = Quat::from_scaled_axis(bend * share);
            for &joint in carried {
                let place = &mut joints[joint as usize];
                *place = pivot + turn * (*place - pivot);
            }
        }
    }
}

fn bend_back(joints: &mut Joints, bend: Vec3) {
    /// How much of the bend is taken by the bones up to a joint, and how far
    /// up from the hips to the chest it seems to pivot.
    const CHEST: (f32, f32) = (0.28, 0.45);
    const UPPER: (f32, f32) = (0.48, 0.68);
    const HEAD: (f32, f32) = (0.90, 1.2);
    let hips = joints[Joint::Hips as usize];
    let back = joints[Joint::Chest as usize] - hips;
    for joint in Joint::ALL {
        let (share, height) = match joint {
            Joint::Hips
            | Joint::ThighL
            | Joint::KneeL
            | Joint::FootL
            | Joint::ToeL
            | Joint::ThighR
            | Joint::KneeR
            | Joint::FootR
            | Joint::ToeR => continue,
            Joint::Chest => CHEST,
            Joint::Head | Joint::Nose => HEAD,
            _ => UPPER,
        };
        let pivot = hips + back * height;
        let place = &mut joints[joint as usize];
        *place = pivot + Quat::from_scaled_axis(bend * share) * (*place - pivot);
    }
}
