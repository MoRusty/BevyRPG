//! Weapons, and how each swing of one goes. Jaws, horns and wings are weapons
//! too.

use bevy::prelude::*;

use super::{
    poses::{Clip, Joint, Joints, Moves},
    swords::Volley,
    waves::{Wave, WaveKind},
};

/// What someone fights with.
#[derive(Component, Clone, Copy, Debug)]
pub struct Weapon {
    pub attacks: &'static [Attack],
    pub parry: Parry,
    /// The swing that finishes someone whose posture is broken.
    pub finisher: Option<usize>,
    /// How a light and a heavy combo begin, from standing and from ducking.
    pub openers: [usize; 2],
    pub low_openers: [usize; 2],
    /// The swing that begins a combo at a run.
    pub run_cut: Option<usize>,
    /// The swings that come out of a roll, and right after a narrow escape.
    pub roll_cut: Option<usize>,
    pub counter: Option<usize>,
}

/// What strikes: everything between two joints, and the metres from the middle
/// of it to its surface.
pub type Edge = (Joint, Joint, f32);

/// One swing. Times are seconds into its clip, which plays at `rates`.
#[derive(Clone, Copy, Debug)]
pub struct Attack {
    pub clip: Clip,
    /// Whether it is too much to be knocked aside.
    pub unstoppable: bool,
    pub stamina: f32,
    /// Breaths of qi that it takes. Only what takes none gathers any.
    pub qi: f32,
    /// Metres by which qi lengthens its edges.
    pub reach: f32,
    /// Playing speeds, each up to a time. Slow while winding up, then quick.
    pub rates: &'static [(f32, f32)],
    /// What is dangerous during its cuts.
    pub edges: &'static [Edge],
    pub cuts: &'static [Cut],
    /// Waves of qi or wind that it sends off, and when.
    pub throws: &'static [(f32, Wave)],
    /// Swords of qi that it calls, and when.
    pub volley: Option<(f32, Volley)>,
    /// Where in the clip it begins when it follows another swing or a step.
    pub lead_in: f32,
    /// Whether the legs may keep running under it.
    pub strides: bool,
    /// Whether it strikes as hard as ever however fast its edge is going, like
    /// a thrust with the whole body behind it. Techniques always do.
    pub even: bool,
    /// Metres stepped forward while winding up, besides what the clip travels.
    /// Keeps up with a victim who was just driven back.
    pub step_in: f32,
    /// When the next swing of a combo may follow, and which one that is: after
    /// a light press, and after a heavy one.
    pub chain_at: f32,
    pub then: [usize; 2],
    /// When the wielder may roll, step, jump or parry out of it for good, and
    /// before that, while no blade is on its way.
    pub recover_at: f32,
    pub feints: &'static [(f32, f32)],
    /// When the wielder may walk out of it.
    pub free_at: f32,
}

/// A stretch of a swing in which the blade is dangerous.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub from: f32,
    pub to: f32,
    pub force: Force,
}

/// What a blow does to whoever it lands on.
#[derive(Clone, Copy, Debug)]
pub struct Force {
    pub damage: f32,
    /// How hard it feels, from 0 to 1: how long the blow hangs, how far the
    /// victim is thrown over and how much the view shakes.
    pub weight: f32,
    /// Speed at which a victim is driven back.
    pub push: f32,
    /// Throws a victim back instead of only making them flinch.
    pub heavy: bool,
}

impl Force {
    const fn new(damage: f32, weight: f32, push: f32, heavy: bool) -> Self {
        Self {
            damage,
            weight,
            push,
            heavy,
        }
    }
}

/// Knocking a blow aside with a weapon. Times are in seconds from its start.
#[derive(Clone, Copy, Debug)]
pub struct Parry {
    /// Given back when a blow is caught.
    pub stamina: f32,
    /// Until when a blow is caught.
    pub window: f32,
    /// When the wielder is free again after catching nothing.
    pub done_at: f32,
    /// Angle either side of ahead that is covered, in radians.
    pub cover: f32,
}

impl Parry {
    /// For those who can't.
    const NONE: Self = Self {
        stamina: 0.0,
        window: 0.0,
        done_at: 0.0,
        cover: 0.0,
    };
}

impl Attack {
    /// What most attacks have in common.
    const PLAIN: Self = Self {
        clip: Clip::Idle,
        unstoppable: false,
        stamina: 0.0,
        qi: 0.0,
        reach: 0.0,
        rates: &[],
        edges: &[],
        cuts: &[],
        throws: &[],
        volley: None,
        lead_in: 0.0,
        strides: false,
        even: false,
        step_in: 0.0,
        chain_at: 0.0,
        then: [0; 2],
        recover_at: 0.0,
        feints: &[],
        free_at: 0.0,
    };

    /// The same for beasts, whose whole weight is behind whatever they do.
    const BODY: Self = Self {
        even: true,
        ..Self::PLAIN
    };

    /// Where one of its edges is, qi and all. Only a blade grows longer.
    pub fn edge(&self, joints: &Joints, from: Joint, to: Joint) -> (Vec3, Vec3) {
        let longer = if to == Joint::Tip { self.reach } else { 0.0 };
        let (from, to) = (joints[from as usize], joints[to as usize]);
        (from, to + (to - from).normalize_or_zero() * longer)
    }

    pub fn rate(&self, time: f32) -> f32 {
        self.rates
            .iter()
            .find(|(until, _)| time < *until)
            .map_or(1.0, |(_, rate)| *rate)
    }

    /// Whether the wielder may roll, step, jump or parry out of it by now.
    pub fn may_leave(&self, time: f32) -> bool {
        time >= self.recover_at
            || self
                .feints
                .iter()
                .any(|(from, to)| (*from..*to).contains(&time))
    }

    /// Seconds that it takes to get from one time in the clip to another.
    pub fn takes(&self, from: f32, to: f32) -> f32 {
        let mut start = 0.0;
        let mut seconds = 0.0;
        for &(until, rate) in self.rates.iter().chain(&[(f32::MAX, 1.0)]) {
            seconds += (to.min(until) - from.max(start)).max(0.0) / rate;
            start = until;
        }
        seconds
    }

    /// Metres per second at which the business end of an edge goes through a
    /// cut, on average.
    pub fn usual_speed(&self, moves: &Moves, cut: &Cut, edge: (Joint, Joint)) -> f32 {
        const LOOKS: usize = 8;
        /// Most blows land this far along a blade.
        const ALONG: f32 = 0.7;
        const APART: f32 = 0.01;
        let place = |time| {
            let (from, to) = self.edge(&moves.joints(self.clip, time), edge.0, edge.1);
            from.lerp(to, ALONG) + Vec3::Z * moves.travel(self.clip, time)
        };
        let speeds = (0..LOOKS).map(|look| {
            let time = cut.from + (cut.to - cut.from) * (look as f32 + 0.5) / LOOKS as f32;
            place(time).distance(place(time - APART)) / APART * self.rate(time)
        });
        (speeds.sum::<f32>() / LOOKS as f32).max(1.0)
    }

    /// Metres of `step_in` taken by `time`.
    pub fn stepped(&self, time: f32) -> f32 {
        self.step_in * EaseFunction::SmoothStep.sample_clamped(time / self.strikes_at())
    }

    /// When it first becomes dangerous.
    pub fn strikes_at(&self) -> f32 {
        let cuts = self.cuts.iter().map(|cut| cut.from);
        cuts.chain(self.throws.iter().map(|(at, _)| *at))
            .chain(self.volley.iter().map(|(at, volley)| at + volley.hover))
            .reduce(f32::min)
            .unwrap_or_default()
    }
}

impl Weapon {
    /// Up from the right hip to the left shoulder.
    pub const RISING: usize = 0;
    /// Flat across at neck height, from left to right. Can be ducked.
    pub const LEVEL: usize = 1;
    /// A spinning rise and a heavy blow from overhead.
    pub const FINISH: usize = 2;
    /// Across at knee height, from left to right. Can be jumped.
    pub const LOW: usize = 3;
    /// A long dash with the blade held out ahead. Straight, once begun.
    pub const STAB: usize = 4;
    /// A leap over whatever is low, ending in a blow from overhead.
    pub const LEAP: usize = 5;
    /// A rising slash whose qi flies on ahead.
    pub const WAVE: usize = 6;
    /// Three great waves: rising, level and falling.
    pub const TIDE: usize = 7;
    /// Two turns with a long edge of qi, through everyone around.
    pub const LOTUS: usize = 8;
    /// A leap, and a blade of qi as long as a house brought down.
    pub const HEAVEN: usize = 9;
    /// Swords out of thin air.
    pub const MYRIAD: usize = 10;
    /// For someone whose posture is broken.
    pub const EXECUTION: usize = 11;
    /// Up from the ground, out of a roll.
    pub const ROLL_CUT: usize = 12;
    /// Drawn from the hip at whoever just missed.
    pub const COUNTER: usize = 13;
    /// Quick ones, ending in a whole turn. Every swing from here on begins and
    /// ends in one of two poses, so that any of them can follow any other.
    pub const LIGHT_1: usize = 14;
    pub const LIGHT_2: usize = 15;
    pub const LIGHT_3: usize = 16;
    pub const LIGHT_4: usize = 17;
    /// From over the shoulder, all the way around, and off the ground.
    pub const HEAVY_1: usize = 18;
    pub const HEAVY_2: usize = 19;
    pub const HEAVY_3: usize = 20;
    /// Heavy ones after one, two and three quick ones: up from the ground, down
    /// from overhead, and twice around.
    pub const LAUNCHER: usize = 21;
    pub const CLEAVE: usize = 22;
    pub const WHIRL: usize = 23;
    /// A long bound out of a run.
    pub const RUN_CUT: usize = 24;

    pub fn sword() -> Self {
        const LIGHT: Cut = Cut {
            from: 0.20,
            to: 0.30,
            force: Force::new(20.0, 0.5, 4.5, false),
        };
        const BLADE: &[Edge] = &[(Joint::Hilt, Joint::Tip, 0.02)];
        const TIDE: Wave = Wave {
            kind: WaveKind::Sword,
            ends: (Vec2::new(0.9, 0.35), Vec2::new(-0.9, 2.6)),
            girth: 0.10,
            start: 0.6,
            speed: 17.0,
            range: 13.0,
            spread: 0.05,
            force: Force::new(20.0, 0.6, 5.0, false),
        };
        const SWORD: [Attack; 25] = [
            Attack {
                clip: Clip::SlashRising,
                stamina: 16.0,
                rates: &[(0.17, 0.60), (0.30, 1.0), (0.43, 0.9), (9.0, 1.1)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.195,
                    to: 0.285,
                    ..LIGHT
                }],
                lead_in: 0.05,
                strides: true,
                chain_at: 0.34,
                then: [Weapon::LIGHT_2, Weapon::LAUNCHER],
                recover_at: 0.30,
                feints: &[(0.0, 0.185)],
                free_at: 0.44,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::SlashLevel,
                stamina: 16.0,
                rates: &[(0.19, 0.60), (0.31, 1.0), (0.53, 1.0), (9.0, 1.1)],
                edges: BLADE,
                cuts: &[LIGHT],
                lead_in: 0.05,
                strides: true,
                step_in: 0.65,
                chain_at: 0.38,
                then: [Weapon::LIGHT_3, Weapon::CLEAVE],
                recover_at: 0.32,
                feints: &[(0.0, 0.19)],
                free_at: 0.48,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::SlashFinish,
                stamina: 26.0,
                rates: &[(0.06, 0.5), (0.20, 0.8), (0.57, 0.9), (0.72, 1.0)],
                edges: BLADE,
                cuts: &[
                    Cut {
                        from: 0.07,
                        to: 0.21,
                        force: Force::new(14.0, 0.4, 2.5, false),
                    },
                    Cut {
                        from: 0.60,
                        to: 0.72,
                        force: Force::new(32.0, 1.0, 10.0, true),
                    },
                ],
                step_in: 0.65,
                chain_at: 0.98,
                then: [Weapon::LIGHT_1, Weapon::HEAVY_1],
                recover_at: 0.76,
                feints: &[(0.0, 0.06), (0.23, 0.58)],
                free_at: 0.92,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::SlashLow,
                stamina: 16.0,
                rates: &[(0.19, 0.60), (0.31, 1.0), (0.53, 1.0), (9.0, 1.1)],
                edges: BLADE,
                cuts: &[LIGHT],
                lead_in: 0.05,
                strides: true,
                step_in: 0.65,
                chain_at: 0.38,
                then: [Weapon::LIGHT_3, Weapon::CLEAVE],
                recover_at: 0.32,
                feints: &[(0.0, 0.19)],
                free_at: 0.48,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::StabDash,
                even: true,
                stamina: 24.0,
                rates: &[(0.17, 0.7), (0.52, 0.8), (0.70, 0.8), (9.0, 1.4)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.23,
                    to: 0.50,
                    force: Force::new(26.0, 0.7, 7.0, false),
                }],
                chain_at: 0.60,
                then: [Weapon::LIGHT_1, Weapon::HEAVY_1],
                recover_at: 0.54,
                feints: &[(0.0, 0.17)],
                free_at: 0.68,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::SlashLeap,
                stamina: 32.0,
                rates: &[(0.10, 0.6), (0.45, 0.8), (0.60, 0.9), (9.0, 1.0)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.45,
                    to: 0.59,
                    force: Force::new(38.0, 1.0, 10.0, true),
                }],
                chain_at: 0.85,
                then: [Weapon::LIGHT_1, Weapon::HEAVY_1],
                recover_at: 0.68,
                feints: &[(0.0, 0.10)],
                free_at: 0.85,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::SlashRising,
                stamina: 30.0,
                rates: &[(0.17, 0.32), (0.30, 1.0), (0.43, 0.7), (9.0, 1.1)],
                throws: &[(
                    0.24,
                    Wave {
                        kind: WaveKind::Sword,
                        // Low on the right to high on the left, as the blade goes.
                        ends: (Vec2::new(0.55, 0.45), Vec2::new(-0.55, 2.35)),
                        girth: 0.09,
                        start: 0.5,
                        speed: 15.0,
                        range: 9.0,
                        spread: 0.0,
                        force: Force::new(22.0, 0.55, 5.0, false),
                    },
                )],
                qi: 0.5,
                strides: true,
                chain_at: 0.40,
                then: [Weapon::LIGHT_2, Weapon::LAUNCHER],
                recover_at: 0.31,
                free_at: 0.48,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::MoonTide,
                unstoppable: true,
                stamina: 20.0,
                qi: 1.0,
                reach: 0.4,
                rates: &[
                    (0.24, 0.75),
                    (0.46, 1.05),
                    (0.66, 0.95),
                    (1.12, 0.95),
                    (1.30, 1.05),
                    (9.0, 1.15),
                ],
                edges: BLADE,
                cuts: &[
                    Cut {
                        from: 0.26,
                        to: 0.40,
                        force: Force::new(12.0, 0.5, 4.0, false),
                    },
                    Cut {
                        from: 0.69,
                        to: 0.83,
                        force: Force::new(12.0, 0.5, 4.0, false),
                    },
                    Cut {
                        from: 1.18,
                        to: 1.29,
                        force: Force::new(20.0, 0.9, 8.0, true),
                    },
                ],
                throws: &[
                    (0.33, TIDE),
                    // Level, at the height of a neck: it can be ducked.
                    (
                        0.76,
                        Wave {
                            ends: (Vec2::new(1.5, 1.42), Vec2::new(-1.5, 1.42)),
                            ..TIDE
                        },
                    ),
                    (
                        1.25,
                        Wave {
                            ends: (Vec2::new(0.02, 0.1), Vec2::new(-0.02, 3.4)),
                            speed: 22.0,
                            range: 17.0,
                            spread: 0.0,
                            force: Force::new(36.0, 1.0, 11.0, true),
                            ..TIDE
                        },
                    ),
                ],
                chain_at: 1.55,
                then: [Weapon::LIGHT_1, Weapon::HEAVY_1],
                recover_at: 1.45,
                free_at: 1.70,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Lotus,
                unstoppable: true,
                stamina: 20.0,
                qi: 1.0,
                reach: 1.5,
                rates: &[(0.30, 0.80), (0.92, 1.0), (1.30, 0.95), (9.0, 1.25)],
                edges: BLADE,
                cuts: &[
                    Cut {
                        from: 0.33,
                        to: 0.62,
                        force: Force::new(24.0, 0.65, 3.0, false),
                    },
                    Cut {
                        from: 0.62,
                        to: 0.92,
                        force: Force::new(34.0, 1.0, 11.0, true),
                    },
                ],
                chain_at: 1.35,
                then: [Weapon::LIGHT_1, Weapon::HEAVY_1],
                recover_at: 1.20,
                free_at: 1.45,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::HeavenSplitter,
                unstoppable: true,
                stamina: 25.0,
                qi: 2.0,
                // The landing crushes whoever ran in underneath.
                reach: 5.5,
                rates: &[
                    (0.30, 0.85),
                    (0.86, 1.05),
                    (1.02, 0.55),
                    (1.20, 1.0),
                    (1.75, 1.0),
                    (9.0, 1.25),
                ],
                edges: &[
                    (Joint::Hilt, Joint::Tip, 0.14),
                    (Joint::Hips, Joint::FootL, 1.2),
                ],
                cuts: &[Cut {
                    from: 1.06,
                    to: 1.20,
                    force: Force::new(110.0, 1.0, 13.0, true),
                }],
                throws: &[(
                    1.19,
                    Wave {
                        // Runs on along the ground from where the point struck.
                        ends: (Vec2::new(0.02, 0.05), Vec2::new(-0.02, 2.2)),
                        girth: 0.35,
                        start: 6.5,
                        speed: 30.0,
                        range: 18.0,
                        spread: 0.0,
                        force: Force::new(40.0, 0.9, 10.0, true),
                        ..TIDE
                    },
                )],
                chain_at: 1.95,
                then: [Weapon::LIGHT_1, Weapon::HEAVY_1],
                recover_at: 1.75,
                free_at: 2.05,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::MyriadSwords,
                stamina: 15.0,
                qi: 3.0,
                rates: &[(2.10, 1.0), (9.0, 1.3)],
                volley: Some((
                    0.45,
                    Volley {
                        count: 16,
                        hover: 0.75,
                        apart: 0.055,
                        speed: 27.0,
                        turning: 5.5,
                        range: 20.0,
                        lasts: 1.6,
                        force: Force::new(15.0, 0.4, 2.0, false),
                    },
                )),
                chain_at: 2.30,
                then: [Weapon::LIGHT_1, Weapon::HEAVY_1],
                recover_at: 2.15,
                free_at: 2.40,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Execution,
                even: true,
                unstoppable: true,
                rates: &[
                    (0.21, 0.85),
                    (0.32, 1.1),
                    (0.66, 0.85),
                    (1.05, 1.0),
                    (1.4, 0.85),
                    (9.0, 1.1),
                ],
                edges: &[(Joint::Hilt, Joint::Tip, 0.05)],
                cuts: &[
                    Cut {
                        from: 0.22,
                        to: 0.32,
                        force: Force::new(40.0, 0.9, 0.5, false),
                    },
                    Cut {
                        from: 0.74,
                        to: 1.02,
                        force: Force::new(80.0, 1.0, 11.0, true),
                    },
                ],
                chain_at: 1.60,
                then: [Weapon::LIGHT_1, Weapon::HEAVY_1],
                recover_at: 1.35,
                free_at: 1.70,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::RollCut,
                stamina: 18.0,
                rates: &[(0.16, 1.0), (0.31, 0.95), (9.0, 1.0)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.18,
                    to: 0.31,
                    force: Force::new(24.0, 0.65, 6.0, false),
                }],
                chain_at: 0.42,
                then: [Weapon::LIGHT_2, Weapon::LAUNCHER],
                recover_at: 0.34,
                feints: &[(0.0, 0.16)],
                free_at: 0.52,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Counter,
                stamina: 10.0,
                reach: 0.5,
                rates: &[(0.14, 0.9), (0.28, 1.0), (0.45, 0.8), (9.0, 1.1)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.165,
                    to: 0.28,
                    force: Force::new(44.0, 1.0, 8.0, true),
                }],
                chain_at: 0.55,
                then: [Weapon::LIGHT_1, Weapon::CLEAVE],
                recover_at: 0.40,
                free_at: 0.65,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Light1,
                stamina: 12.0,
                rates: &[(0.19, 0.80), (0.33, 1.0), (9.0, 0.85)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.20,
                    to: 0.33,
                    force: Force::new(16.0, 0.45, 3.5, false),
                }],
                lead_in: 0.12,
                strides: true,
                step_in: 0.25,
                chain_at: 0.41,
                then: [Weapon::LIGHT_2, Weapon::LAUNCHER],
                recover_at: 0.34,
                feints: &[(0.0, 0.19)],
                free_at: 0.48,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Light2,
                stamina: 12.0,
                rates: &[(0.19, 0.80), (0.32, 1.0), (9.0, 0.85)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.19,
                    to: 0.32,
                    force: Force::new(16.0, 0.45, 3.5, false),
                }],
                lead_in: 0.12,
                strides: true,
                step_in: 0.25,
                chain_at: 0.41,
                then: [Weapon::LIGHT_3, Weapon::CLEAVE],
                recover_at: 0.33,
                feints: &[(0.0, 0.18)],
                free_at: 0.48,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Light3,
                stamina: 13.0,
                rates: &[(0.20, 0.80), (0.34, 1.0), (9.0, 0.85)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.21,
                    to: 0.35,
                    force: Force::new(18.0, 0.5, 3.5, false),
                }],
                lead_in: 0.12,
                strides: true,
                step_in: 0.25,
                chain_at: 0.45,
                then: [Weapon::LIGHT_4, Weapon::WHIRL],
                recover_at: 0.36,
                feints: &[(0.0, 0.20)],
                free_at: 0.52,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Light4,
                stamina: 17.0,
                rates: &[(0.19, 0.75), (0.46, 1.0), (9.0, 0.9)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.21,
                    to: 0.46,
                    force: Force::new(28.0, 0.85, 8.0, true),
                }],
                lead_in: 0.10,
                step_in: 0.25,
                chain_at: 0.64,
                then: [Weapon::LIGHT_1, Weapon::HEAVY_1],
                recover_at: 0.48,
                feints: &[(0.0, 0.20)],
                free_at: 0.68,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Heavy1,
                stamina: 20.0,
                rates: &[(0.28, 0.75), (0.45, 1.0), (9.0, 0.9)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.31,
                    to: 0.45,
                    force: Force::new(32.0, 0.9, 4.5, false),
                }],
                step_in: 0.25,
                chain_at: 0.62,
                then: [Weapon::LIGHT_2, Weapon::HEAVY_2],
                recover_at: 0.48,
                feints: &[(0.0, 0.29)],
                free_at: 0.70,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Heavy2,
                stamina: 20.0,
                rates: &[(0.28, 0.75), (0.45, 1.0), (9.0, 0.9)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.31,
                    to: 0.45,
                    force: Force::new(34.0, 0.9, 4.5, false),
                }],
                step_in: 0.45,
                chain_at: 0.64,
                then: [Weapon::LIGHT_3, Weapon::HEAVY_3],
                recover_at: 0.48,
                feints: &[(0.0, 0.29)],
                free_at: 0.72,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Heavy3,
                stamina: 26.0,
                rates: &[(0.20, 0.8), (0.47, 0.85), (0.60, 1.0), (9.0, 1.0)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.48,
                    to: 0.60,
                    force: Force::new(50.0, 1.0, 11.0, true),
                }],
                step_in: 0.35,
                chain_at: 1.12,
                then: [Weapon::LIGHT_1, Weapon::HEAVY_1],
                recover_at: 0.66,
                feints: &[(0.0, 0.26)],
                free_at: 0.98,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Launcher,
                stamina: 20.0,
                rates: &[(0.19, 0.75), (0.36, 0.95), (9.0, 0.95)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.20,
                    to: 0.36,
                    force: Force::new(28.0, 0.8, 2.5, true),
                }],
                step_in: 0.30,
                chain_at: 0.56,
                then: [Weapon::LIGHT_1, Weapon::HEAVY_3],
                recover_at: 0.40,
                feints: &[(0.0, 0.18)],
                free_at: 0.62,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Cleave,
                stamina: 22.0,
                rates: &[(0.24, 0.75), (0.38, 1.0), (9.0, 0.95)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.27,
                    to: 0.38,
                    force: Force::new(40.0, 1.0, 5.0, false),
                }],
                step_in: 0.30,
                chain_at: 0.68,
                then: [Weapon::LIGHT_2, Weapon::HEAVY_2],
                recover_at: 0.48,
                feints: &[(0.0, 0.23)],
                free_at: 0.74,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::Whirl,
                stamina: 26.0,
                rates: &[(0.14, 0.7), (0.66, 0.85), (9.0, 1.0)],
                edges: BLADE,
                cuts: &[
                    Cut {
                        from: 0.15,
                        to: 0.28,
                        force: Force::new(14.0, 0.45, 1.5, false),
                    },
                    Cut {
                        from: 0.32,
                        to: 0.44,
                        force: Force::new(14.0, 0.45, 1.5, false),
                    },
                    Cut {
                        from: 0.49,
                        to: 0.67,
                        force: Force::new(34.0, 1.0, 11.0, true),
                    },
                ],
                step_in: 0.25,
                chain_at: 1.02,
                then: [Weapon::LIGHT_1, Weapon::HEAVY_1],
                recover_at: 0.69,
                feints: &[(0.0, 0.14), (0.28, 0.32), (0.44, 0.49)],
                free_at: 0.98,
                ..Attack::PLAIN
            },
            Attack {
                clip: Clip::RunCut,
                stamina: 16.0,
                rates: &[(0.32, 0.9), (9.0, 0.9)],
                edges: BLADE,
                cuts: &[Cut {
                    from: 0.15,
                    to: 0.32,
                    force: Force::new(24.0, 0.7, 6.0, false),
                }],
                chain_at: 0.44,
                then: [Weapon::LIGHT_2, Weapon::LAUNCHER],
                recover_at: 0.34,
                feints: &[(0.0, 0.10)],
                free_at: 0.52,
                ..Attack::PLAIN
            },
        ];
        Self {
            attacks: &SWORD,
            parry: Parry {
                stamina: 12.0,
                window: 0.24,
                done_at: 0.50,
                cover: 75_f32.to_radians(),
            },
            finisher: Some(Weapon::EXECUTION),
            openers: [Weapon::LIGHT_1, Weapon::HEAVY_1],
            low_openers: [Weapon::LOW, Weapon::LAUNCHER],
            run_cut: Some(Weapon::RUN_CUT),
            roll_cut: Some(Weapon::ROLL_CUT),
            counter: Some(Weapon::COUNTER),
        }
    }

    /// A quick snap at whatever is right in front.
    pub const BITE: usize = 0;
    /// A leap from several metres away. Straight, once in the air.
    pub const LUNGE: usize = 1;

    /// A wolf's.
    pub fn jaws() -> Self {
        const JAWS: [Attack; 2] = [
            Attack {
                clip: Clip::Bite,
                stamina: 12.0,
                rates: &[(0.20, 0.62), (0.48, 1.1), (0.83, 3.0), (9.0, 1.4)],
                edges: &[(Joint::Hilt, Joint::Tip, 0.07)],
                cuts: &[Cut {
                    from: 0.26,
                    to: 0.46,
                    force: Force::new(13.0, 0.45, 3.0, false),
                }],
                chain_at: 1.20,
                then: [Weapon::BITE; 2],
                recover_at: 1.10,
                free_at: 1.15,
                ..Attack::BODY
            },
            Attack {
                clip: Clip::Lunge,
                stamina: 25.0,
                rates: &[(0.20, 0.55), (0.34, 0.9), (1.0, 1.15), (9.0, 0.9)],
                edges: &[(Joint::Hilt, Joint::Tip, 0.07)],
                cuts: &[Cut {
                    from: 0.40,
                    to: 0.97,
                    force: Force::new(22.0, 0.75, 7.0, false),
                }],
                chain_at: 1.45,
                then: [Weapon::BITE; 2],
                recover_at: 1.40,
                free_at: 1.40,
                ..Attack::BODY
            },
        ];
        Self {
            attacks: &JAWS,
            parry: Parry::NONE,
            finisher: None,
            openers: [0; 2],
            low_openers: [0; 2],
            run_cut: None,
            roll_cut: None,
            counter: None,
        }
    }

    /// A sideways hook of the horns, from low to high.
    pub const GORE: usize = 0;
    /// Three strides with the horns down. Straight, once it is running.
    pub const CHARGE: usize = 1;

    /// A bull's.
    pub fn horns() -> Self {
        const HORNS: [Attack; 2] = [
            Attack {
                clip: Clip::Gore,
                stamina: 15.0,
                rates: &[(0.40, 0.75), (0.66, 1.0), (9.0, 0.7)],
                edges: &[(Joint::Hilt, Joint::Tip, 0.13)],
                cuts: &[Cut {
                    from: 0.45,
                    to: 0.65,
                    force: Force::new(24.0, 0.8, 8.0, false),
                }],
                chain_at: 0.95,
                then: [Weapon::GORE; 2],
                recover_at: 0.95,
                free_at: 0.95,
                ..Attack::BODY
            },
            Attack {
                clip: Clip::Charge,
                unstoppable: true,
                stamina: 35.0,
                rates: &[(0.60, 0.7), (2.35, 1.6), (9.0, 0.9)],
                edges: &[(Joint::Hilt, Joint::Tip, 0.13)],
                cuts: &[Cut {
                    from: 0.66,
                    to: 2.50,
                    force: Force::new(36.0, 1.0, 11.0, true),
                }],
                chain_at: 3.10,
                then: [Weapon::GORE; 2],
                recover_at: 3.0,
                free_at: 3.0,
                ..Attack::BODY
            },
        ];
        Self {
            attacks: &HORNS,
            parry: Parry::NONE,
            finisher: None,
            openers: [0; 2],
            low_openers: [0; 2],
            run_cut: None,
            roll_cut: None,
            counter: None,
        }
    }

    /// Drops out of the air mouth first.
    pub const SWOOP: usize = 0;
    /// Spins past with its wings out.
    pub const WING: usize = 1;

    /// A bat's teeth and wings.
    pub fn bat_wings() -> Self {
        const BAT: [Attack; 2] = [
            Attack {
                clip: Clip::Swoop,
                stamina: 20.0,
                rates: &[(0.16, 0.42), (0.60, 0.95), (9.0, 1.1)],
                edges: &[(Joint::Hilt, Joint::Tip, 0.16)],
                cuts: &[Cut {
                    from: 0.23,
                    to: 0.50,
                    force: Force::new(14.0, 0.5, 4.0, false),
                }],
                chain_at: 1.20,
                recover_at: 1.10,
                free_at: 1.10,
                ..Attack::BODY
            },
            Attack {
                clip: Clip::WingSlash,
                stamina: 20.0,
                rates: &[(0.20, 0.36), (0.58, 0.75), (9.0, 0.8)],
                edges: &[
                    (Joint::ElbowL, Joint::HandL, 0.10),
                    (Joint::ElbowR, Joint::HandR, 0.10),
                ],
                cuts: &[Cut {
                    from: 0.24,
                    to: 0.58,
                    force: Force::new(18.0, 0.6, 6.0, false),
                }],
                chain_at: 0.86,
                recover_at: 0.80,
                free_at: 0.80,
                ..Attack::BODY
            },
        ];
        Self {
            attacks: &BAT,
            parry: Parry::NONE,
            finisher: None,
            openers: [0; 2],
            low_openers: [0; 2],
            run_cut: None,
            roll_cut: None,
            counter: None,
        }
    }

    /// Both front legs, driven into the ground.
    pub const LEGS: usize = 0;
    /// A high spring that comes down legs first.
    pub const POUNCE: usize = 1;

    /// A spider's.
    pub fn spider_legs() -> Self {
        const LEGS: &[Edge] = &[
            (Joint::ElbowL, Joint::HandL, 0.07),
            (Joint::ElbowR, Joint::HandR, 0.07),
        ];
        const SPIDER: [Attack; 2] = [
            Attack {
                clip: Clip::LegStab,
                stamina: 15.0,
                rates: &[(0.30, 0.50), (0.47, 0.8), (9.0, 0.7)],
                edges: LEGS,
                cuts: &[Cut {
                    from: 0.32,
                    to: 0.47,
                    force: Force::new(28.0, 0.7, 6.0, false),
                }],
                chain_at: 0.62,
                then: [Weapon::LEGS; 2],
                recover_at: 0.72,
                free_at: 0.72,
                ..Attack::BODY
            },
            Attack {
                clip: Clip::Pounce,
                unstoppable: true,
                stamina: 35.0,
                rates: &[(0.46, 0.62), (1.10, 0.95), (9.0, 0.9)],
                edges: &[
                    (Joint::ElbowL, Joint::HandL, 0.07),
                    (Joint::ElbowR, Joint::HandR, 0.07),
                    (Joint::Neck, Joint::Tip, 0.26),
                ],
                cuts: &[Cut {
                    from: 0.80,
                    to: 1.12,
                    force: Force::new(42.0, 1.0, 10.0, true),
                }],
                chain_at: 1.65,
                then: [Weapon::LEGS; 2],
                recover_at: 1.60,
                free_at: 1.60,
                ..Attack::BODY
            },
        ];
        Self {
            attacks: &SPIDER,
            parry: Parry::NONE,
            finisher: None,
            openers: [0; 2],
            low_openers: [0; 2],
            run_cut: None,
            roll_cut: None,
            counter: None,
        }
    }

    /// Rears up and snaps down at whoever stands in front, over the head of
    /// anyone right under it.
    pub const SNAP: usize = 0;
    /// Two beats of wind, low damage but hard to stand up to.
    pub const GUST: usize = 2;
    /// Climbs away, then falls feet first a long way ahead.
    pub const DIVE: usize = 3;

    /// All that a dragon has. `WING` works for it as for a bat.
    pub fn dragon() -> Self {
        const WIND: Wave = Wave {
            kind: WaveKind::Wind,
            ends: (Vec2::new(-1.6, 1.0), Vec2::new(1.6, 1.0)),
            girth: 0.9,
            start: 2.0,
            speed: 15.0,
            range: 14.0,
            spread: 0.28,
            force: Force::new(8.0, 0.6, 22.0, false),
        };
        const DRAGON: [Attack; 4] = [
            Attack {
                clip: Clip::Bite,
                unstoppable: true,
                stamina: 15.0,
                rates: &[(0.33, 0.42), (0.58, 0.9), (9.0, 0.7)],
                edges: &[(Joint::Hilt, Joint::Tip, 0.42)],
                cuts: &[Cut {
                    from: 0.36,
                    to: 0.56,
                    force: Force::new(80.0, 1.0, 9.0, true),
                }],
                chain_at: 1.05,
                recover_at: 1.0,
                free_at: 1.0,
                ..Attack::BODY
            },
            Attack {
                clip: Clip::WingSlash,
                unstoppable: true,
                stamina: 20.0,
                rates: &[(0.21, 0.26), (0.60, 0.62), (9.0, 0.55)],
                edges: &[
                    (Joint::ElbowL, Joint::HandL, 0.26),
                    (Joint::ElbowR, Joint::HandR, 0.26),
                    (Joint::TailMid, Joint::TailTip, 0.22),
                ],
                cuts: &[Cut {
                    from: 0.25,
                    to: 0.60,
                    force: Force::new(70.0, 1.0, 12.0, true),
                }],
                chain_at: 0.86,
                recover_at: 0.84,
                free_at: 0.84,
                ..Attack::BODY
            },
            Attack {
                clip: Clip::WingGust,
                unstoppable: true,
                stamina: 25.0,
                rates: &[(0.62, 0.75), (9.0, 0.95)],
                throws: &[(0.78, WIND), (1.32, WIND)],
                chain_at: 2.0,
                recover_at: 1.9,
                free_at: 1.9,
                ..Attack::BODY
            },
            Attack {
                clip: Clip::Dive,
                unstoppable: true,
                stamina: 35.0,
                rates: &[(1.16, 0.9), (1.70, 0.85), (9.0, 1.0)],
                edges: &[
                    (Joint::KneeL, Joint::ToeL, 0.30),
                    (Joint::KneeR, Joint::ToeR, 0.30),
                    (Joint::Hips, Joint::Chest, 0.80),
                ],
                cuts: &[Cut {
                    from: 1.34,
                    to: 1.74,
                    force: Force::new(90.0, 1.0, 13.0, true),
                }],
                chain_at: 2.9,
                recover_at: 2.7,
                free_at: 2.7,
                ..Attack::BODY
            },
        ];
        Self {
            attacks: &DRAGON,
            parry: Parry::NONE,
            finisher: None,
            openers: [0; 2],
            low_openers: [0; 2],
            run_cut: None,
            roll_cut: None,
            counter: None,
        }
    }

    pub fn attack(&self, index: usize) -> &'static Attack {
        &self.attacks[index % self.attacks.len()]
    }
}
