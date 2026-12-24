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
    /// And to this bat, now as tall as a person.
    Bat,
    Spider,
    /// Always was like this.
    Dragon,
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
    /// Always on the wing. Its feet still mark the ground below it: how high
    /// it is up belongs to its animations.
    pub flies: bool,
    /// Whether its feet grip the ground while it stands and fights.
    pub plants: bool,
    /// The bones that turn towards what it looks at.
    bends: &'static [Bend],
}

/// A bone's share of a turn, and the joints it carries.
type Bend = (Joint, f32, &'static [Joint]);

const NECK_AND_HEAD: &[Bend] = &[
    (
        Joint::Neck,
        0.5,
        &[Joint::Head, Joint::Nose, Joint::Hilt, Joint::Tip],
    ),
    (Joint::Head, 0.5, &[Joint::Nose, Joint::Hilt, Joint::Tip]),
];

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
    flies: false,
    plants: true,
    // Backs bend in a way of their own.
    bends: &[],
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
    flies: false,
    plants: false,
    bends: NECK_AND_HEAD,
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
    flies: false,
    plants: false,
    bends: NECK_AND_HEAD,
};

const BAT: Anatomy = Anatomy {
    limbs: &[
        (Joint::Head, Joint::Nose, 0.24, Part::Head),
        (Joint::Neck, Joint::Head, 0.24, Part::Head),
        (Joint::Hips, Joint::Neck, 0.27, Part::Torso),
        (Joint::ShoulderL, Joint::ElbowL, 0.13, Part::Arm),
        (Joint::ElbowL, Joint::HandL, 0.12, Part::Arm),
        (Joint::ShoulderR, Joint::ElbowR, 0.13, Part::Arm),
        (Joint::ElbowR, Joint::HandR, 0.12, Part::Arm),
        (Joint::ThighL, Joint::KneeL, 0.08, Part::Leg),
        (Joint::KneeL, Joint::ToeL, 0.07, Part::Leg),
        (Joint::ThighR, Joint::KneeR, 0.08, Part::Leg),
        (Joint::KneeR, Joint::ToeR, 0.07, Part::Leg),
    ],
    gaits: GaitSettings {
        // Leaning into its flight shows how fast it goes, not its wings.
        walk_speed: 1.5,
        walk_seconds: 1.25,
        jog_speed: 5.5,
        jog_seconds: 1.25,
        turn_stepping: 0.0,
        smoothing: 8.0,
        ..HUMAN.gaits
    },
    heft: 0.6,
    steady: 0.0,
    topples: true,
    flies: true,
    plants: false,
    bends: NECK_AND_HEAD,
};

const SPIDER: Anatomy = Anatomy {
    limbs: &[
        (Joint::Neck, Joint::Nose, 0.25, Part::Head),
        (Joint::Hips, Joint::Neck, 0.26, Part::Torso),
        (Joint::Hips, Joint::TailTip, 0.42, Part::Torso),
        (Joint::ShoulderL, Joint::ElbowL, 0.07, Part::Arm),
        (Joint::ElbowL, Joint::HandL, 0.055, Part::Arm),
        (Joint::ShoulderR, Joint::ElbowR, 0.07, Part::Arm),
        (Joint::ElbowR, Joint::HandR, 0.055, Part::Arm),
        (Joint::Neck, Joint::MidElbowL, 0.07, Part::Leg),
        (Joint::MidElbowL, Joint::MidHandL, 0.055, Part::Leg),
        (Joint::Neck, Joint::MidElbowR, 0.07, Part::Leg),
        (Joint::MidElbowR, Joint::MidHandR, 0.055, Part::Leg),
        (Joint::Chest, Joint::MidKneeL, 0.07, Part::Leg),
        (Joint::MidKneeL, Joint::MidFootL, 0.055, Part::Leg),
        (Joint::Chest, Joint::MidKneeR, 0.07, Part::Leg),
        (Joint::MidKneeR, Joint::MidFootR, 0.055, Part::Leg),
        (Joint::ThighL, Joint::KneeL, 0.07, Part::Leg),
        (Joint::KneeL, Joint::FootL, 0.055, Part::Leg),
        (Joint::ThighR, Joint::KneeR, 0.07, Part::Leg),
        (Joint::KneeR, Joint::FootR, 0.055, Part::Leg),
    ],
    gaits: GaitSettings {
        walk_speed: 2.4,
        walk_seconds: 0.833,
        jog_speed: 4.8,
        jog_seconds: 0.417,
        turn_stepping: 0.9,
        smoothing: 14.0,
        ..HUMAN.gaits
    },
    heft: 3.0,
    steady: 0.65,
    topples: false,
    flies: false,
    plants: false,
    bends: &[(
        Joint::Neck,
        1.0,
        &[Joint::Head, Joint::Nose, Joint::Hilt, Joint::Tip],
    )],
};

const DRAGON: Anatomy = Anatomy {
    limbs: &[
        (Joint::Head, Joint::Nose, 0.42, Part::Head),
        (Joint::Neck, Joint::Head, 0.45, Part::Head),
        (Joint::Hips, Joint::Neck, 0.75, Part::Torso),
        (Joint::Hips, Joint::TailMid, 0.42, Part::Torso),
        (Joint::TailMid, Joint::TailTip, 0.22, Part::Torso),
        (Joint::ShoulderL, Joint::ElbowL, 0.28, Part::Arm),
        (Joint::ElbowL, Joint::HandL, 0.24, Part::Arm),
        (Joint::ShoulderR, Joint::ElbowR, 0.28, Part::Arm),
        (Joint::ElbowR, Joint::HandR, 0.24, Part::Arm),
        (Joint::ThighL, Joint::KneeL, 0.34, Part::Leg),
        (Joint::KneeL, Joint::FootL, 0.22, Part::Leg),
        (Joint::FootL, Joint::ToeL, 0.18, Part::Leg),
        (Joint::ThighR, Joint::KneeR, 0.34, Part::Leg),
        (Joint::KneeR, Joint::FootR, 0.22, Part::Leg),
        (Joint::FootR, Joint::ToeR, 0.18, Part::Leg),
    ],
    gaits: GaitSettings {
        walk_speed: 1.5,
        walk_seconds: 1.667,
        jog_speed: 6.0,
        jog_seconds: 1.667,
        smoothing: 4.0,
        ..BAT.gaits
    },
    heft: 20.0,
    steady: 2.0,
    topples: false,
    flies: true,
    plants: false,
    bends: NECK_AND_HEAD,
};

impl Species {
    pub const ALL: [Self; 6] = [
        Self::Human,
        Self::Wolf,
        Self::Bull,
        Self::Bat,
        Self::Spider,
        Self::Dragon,
    ];

    pub fn anatomy(self) -> &'static Anatomy {
        match self {
            Self::Human => &HUMAN,
            Self::Wolf => &WOLF,
            Self::Bull => &BULL,
            Self::Bat => &BAT,
            Self::Spider => &SPIDER,
            Self::Dragon => &DRAGON,
        }
    }

    /// Turns the upper body, or a beast's neck and head, by a scaled axis.
    /// The view bends the same bones by the same shares.
    pub(super) fn bend(self, joints: &mut Joints, bend: Vec3) {
        if self == Self::Human {
            bend_back(joints, bend);
            return;
        }
        for &(bone, share, carried) in self.anatomy().bends {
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
