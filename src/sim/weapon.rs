//! Weapons, and how each swing of one goes. Jaws and horns are weapons too.

use bevy::prelude::*;

use super::poses::Clip;

/// What someone fights with.
#[derive(Component, Clone, Copy, Debug)]
pub struct Weapon {
    pub attacks: &'static [Attack],
    /// Metres from the middle of whatever strikes to its surface.
    pub girth: f32,
    pub parry: Parry,
}

/// One swing. Times are seconds into its clip, which plays at `rates`.
#[derive(Clone, Copy, Debug)]
pub struct Attack {
    pub clip: Clip,
    /// Whether it is too much to be knocked aside.
    pub unstoppable: bool,
    pub stamina: f32,
    /// Playing speeds, each up to a time. Slow while winding up, then quick.
    pub rates: &'static [(f32, f32)],
    pub cuts: &'static [Cut],
    /// Metres stepped forward while winding up, besides what the clip travels.
    /// Keeps up with a victim who was just driven back.
    pub step_in: f32,
    /// When the next swing of a combo may follow, and which one that is.
    pub chain_at: f32,
    pub next: usize,
    /// When the wielder may roll, jump or parry out of it.
    pub recover_at: f32,
    /// When the wielder may walk out of it.
    pub free_at: f32,
}

/// A stretch of a swing in which the blade is dangerous.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub from: f32,
    pub to: f32,
    pub damage: f32,
    /// How hard it feels, from 0 to 1: how long the blow hangs, how far the
    /// victim is thrown over and how much the view shakes.
    pub weight: f32,
    /// Speed at which a victim is driven back.
    pub push: f32,
    /// Throws a victim back instead of only making them flinch.
    pub heavy: bool,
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
    pub fn rate(&self, time: f32) -> f32 {
        self.rates
            .iter()
            .find(|(until, _)| time < *until)
            .map_or(1.0, |(_, rate)| *rate)
    }

    /// Metres of `step_in` taken by `time`.
    pub fn stepped(&self, time: f32) -> f32 {
        self.step_in * EaseFunction::SmoothStep.sample_clamped(time / self.strikes_at())
    }

    /// When the blade first becomes dangerous.
    pub fn strikes_at(&self) -> f32 {
        self.cuts.first().map_or(0.0, |cut| cut.from)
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

    pub fn sword() -> Self {
        const LIGHT: Cut = Cut {
            from: 0.20,
            to: 0.30,
            damage: 20.0,
            weight: 0.5,
            push: 4.5,
            heavy: false,
        };
        const SWORD: [Attack; 4] = [
            Attack {
                clip: Clip::SlashRising,
                unstoppable: false,
                stamina: 16.0,
                rates: &[(0.17, 0.45), (0.30, 1.0), (0.43, 0.7), (9.0, 1.1)],
                cuts: &[Cut {
                    from: 0.195,
                    to: 0.285,
                    ..LIGHT
                }],
                step_in: 0.0,
                chain_at: 0.40,
                next: Weapon::LEVEL,
                recover_at: 0.36,
                free_at: 0.60,
            },
            Attack {
                clip: Clip::SlashLevel,
                unstoppable: false,
                stamina: 16.0,
                rates: &[(0.19, 0.45), (0.31, 1.0), (0.53, 0.9), (9.0, 1.1)],
                cuts: &[LIGHT],
                step_in: 0.65,
                chain_at: 0.45,
                next: Weapon::FINISH,
                recover_at: 0.40,
                free_at: 0.72,
            },
            Attack {
                clip: Clip::SlashFinish,
                unstoppable: false,
                stamina: 26.0,
                rates: &[(0.06, 0.5), (0.20, 0.8), (0.57, 0.9), (0.72, 1.0)],
                cuts: &[
                    Cut {
                        from: 0.07,
                        to: 0.21,
                        damage: 14.0,
                        weight: 0.4,
                        push: 2.5,
                        heavy: false,
                    },
                    Cut {
                        from: 0.60,
                        to: 0.72,
                        damage: 32.0,
                        weight: 1.0,
                        push: 10.0,
                        heavy: true,
                    },
                ],
                step_in: 0.65,
                chain_at: 1.15,
                next: Weapon::RISING,
                recover_at: 0.95,
                free_at: 1.15,
            },
            Attack {
                clip: Clip::SlashLow,
                unstoppable: false,
                stamina: 16.0,
                rates: &[(0.19, 0.45), (0.31, 1.0), (0.53, 0.9), (9.0, 1.1)],
                cuts: &[LIGHT],
                step_in: 0.65,
                chain_at: 0.45,
                next: Weapon::FINISH,
                recover_at: 0.40,
                free_at: 0.72,
            },
        ];
        Self {
            attacks: &SWORD,
            girth: 0.02,
            parry: Parry {
                stamina: 12.0,
                window: 0.24,
                done_at: 0.50,
                cover: 75_f32.to_radians(),
            },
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
                unstoppable: false,
                stamina: 12.0,
                rates: &[(0.20, 0.62), (0.48, 1.1), (0.83, 3.0), (9.0, 1.4)],
                cuts: &[Cut {
                    from: 0.26,
                    to: 0.46,
                    damage: 13.0,
                    weight: 0.45,
                    push: 3.0,
                    heavy: false,
                }],
                step_in: 0.0,
                chain_at: 1.20,
                next: Weapon::BITE,
                recover_at: 1.10,
                free_at: 1.15,
            },
            Attack {
                clip: Clip::Lunge,
                unstoppable: false,
                stamina: 25.0,
                rates: &[(0.20, 0.55), (0.34, 0.9), (1.0, 1.15), (9.0, 0.9)],
                cuts: &[Cut {
                    from: 0.40,
                    to: 0.97,
                    damage: 22.0,
                    weight: 0.75,
                    push: 7.0,
                    heavy: false,
                }],
                step_in: 0.0,
                chain_at: 1.45,
                next: Weapon::BITE,
                recover_at: 1.40,
                free_at: 1.40,
            },
        ];
        Self {
            attacks: &JAWS,
            girth: 0.07,
            parry: Parry::NONE,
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
                unstoppable: false,
                stamina: 15.0,
                rates: &[(0.40, 0.75), (0.66, 1.0), (9.0, 0.7)],
                cuts: &[Cut {
                    from: 0.45,
                    to: 0.65,
                    damage: 24.0,
                    weight: 0.8,
                    push: 8.0,
                    heavy: false,
                }],
                step_in: 0.0,
                chain_at: 0.95,
                next: Weapon::GORE,
                recover_at: 0.95,
                free_at: 0.95,
            },
            Attack {
                clip: Clip::Charge,
                unstoppable: true,
                stamina: 35.0,
                rates: &[(0.60, 0.7), (2.35, 1.6), (9.0, 0.9)],
                cuts: &[Cut {
                    from: 0.66,
                    to: 2.50,
                    damage: 36.0,
                    weight: 1.0,
                    push: 11.0,
                    heavy: true,
                }],
                step_in: 0.0,
                chain_at: 3.10,
                next: Weapon::GORE,
                recover_at: 3.0,
                free_at: 3.0,
            },
        ];
        Self {
            attacks: &HORNS,
            girth: 0.13,
            parry: Parry::NONE,
        }
    }

    pub fn attack(&self, index: usize) -> &'static Attack {
        &self.attacks[index % self.attacks.len()]
    }
}
