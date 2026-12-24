//! Where a body's joints and weapon are throughout each animation. Baked from
//! the same clips the view plays (see `tools/bake_animations.pl` and
//! `tools/forge_techniques.py` for people, and `tools/bake_beasts.pl`), so that
//! what is seen is what can be hit.

use bevy::prelude::*;

use super::Species;

fn baked(species: Species) -> &'static str {
    match species {
        Species::Human => concat!(
            include_str!("../../assets/characters/mannequin/poses.txt"),
            include_str!("../../assets/characters/mannequin/techniques.txt"),
        ),
        Species::Wolf => include_str!("../../assets/characters/wolf/poses.txt"),
        Species::Bull => include_str!("../../assets/characters/bull/poses.txt"),
        Species::Bat => include_str!("../../assets/characters/bat/poses.txt"),
        Species::Spider => include_str!("../../assets/characters/spider/poses.txt"),
        Species::Dragon => include_str!("../../assets/characters/dragon/poses.txt"),
    }
}

macro_rules! named {
    ($(#[$note:meta])* $kind:ident { $($(#[$about:meta])* $item:ident = $name:literal,)* }) => {
        $(#[$note])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $kind { $($(#[$about])* $item,)* }

        impl $kind {
            pub const ALL: [Self; [$($name),*].len()] = [$(Self::$item),*];

            /// Its name in the baked file.
            pub fn name(self) -> &'static str {
                match self { $(Self::$item => $name,)* }
            }
        }
    };
}

named!(Clip {
    Idle = "Idle_Loop",
    /// Ready to fight: sword up, or head down for a beast.
    Guard = "Sword_Idle",
    Walk = "Walk_Loop",
    Jog = "Jog_Fwd_Loop",
    Crouch = "Crouch_Idle_Loop",
    CrouchWalk = "Crouch_Fwd_Loop",
    Jump = "Jump_Start",
    Land = "Jump_Land",
    Roll = "Roll",
    SlashRising = "Slash_Rising",
    SlashLevel = "Slash_Level",
    SlashLow = "Slash_Low",
    SlashFinish = "Slash_Finish",
    StabDash = "Stab_Dash",
    SlashLeap = "Slash_Leap",
    Parry = "Parry",
    HurtChest = "Hit_Chest",
    HurtHead = "Hit_Head",
    Knockback = "Knockback",
    Reel = "Reel",
    Fall = "Death01",
    Bite = "Bite",
    Lunge = "Lunge",
    Gore = "Gore",
    Charge = "Charge",
    Swoop = "Swoop",
    WingSlash = "Wing_Slash",
    WingGust = "Wing_Gust",
    Dive = "Dive",
    LegStab = "Leg_Stab",
    Pounce = "Pounce",
    MoonTide = "Moon_Tide",
    Lotus = "Lotus",
    HeavenSplitter = "Heaven_Splitter",
    MyriadSwords = "Myriad_Swords",
    Execution = "Execution",
    StepAhead = "Step_Ahead",
    StepBack = "Step_Back",
    StepLeft = "Step_Left",
    StepRight = "Step_Right",
    RollCut = "Roll_Cut",
    Counter = "Counter",
    Light1 = "Light_1",
    Light2 = "Light_2",
    Light3 = "Light_3",
    Light4 = "Light_4",
    Heavy1 = "Heavy_1",
    Heavy2 = "Heavy_2",
    Heavy3 = "Heavy_3",
    Launcher = "Launcher",
    Cleave = "Cleave",
    Whirl = "Whirl",
    RunCut = "Run_Cut",
});

named!(
/// A beast's front legs or wings count as its arms, down to the end. Joints
/// that a kind of body doesn't have stay at its hips.
Joint {
    Hips = "hips",
    Chest = "chest",
    Neck = "neck",
    Head = "head",
    ShoulderL = "shoulder_L",
    ElbowL = "elbow_L",
    HandL = "hand_L",
    ThighL = "thigh_L",
    KneeL = "knee_L",
    FootL = "foot_L",
    ToeL = "toe_L",
    ShoulderR = "shoulder_R",
    ElbowR = "elbow_R",
    HandR = "hand_R",
    ThighR = "thigh_R",
    KneeR = "knee_R",
    FootR = "foot_R",
    ToeR = "toe_R",
    Nose = "nose",
    /// The two ends of whatever it mainly strikes with: a blade, a wolf's
    /// jaws, or a bull's two horns.
    Hilt = "hilt",
    Tip = "tip",
    TailMid = "tail_mid",
    TailTip = "tail_tip",
    /// A spider's middle legs.
    MidElbowL = "mid_elbow_L",
    MidHandL = "mid_hand_L",
    MidKneeL = "mid_knee_L",
    MidFootL = "mid_foot_L",
    MidElbowR = "mid_elbow_R",
    MidHandR = "mid_hand_R",
    MidKneeR = "mid_knee_R",
    MidFootR = "mid_foot_R",
});

pub const JOINTS: usize = Joint::ALL.len();

/// Joint positions in metres. In a `Library` they are relative to the feet of
/// a body facing +Z, as the model does.
pub type Joints = [Vec3; JOINTS];

#[derive(Clone, Debug, Default)]
struct Track {
    frames_per_second: f32,
    /// Forward travel so far, and the joints without it.
    frames: Vec<(f32, Joints)>,
}

/// How each species moves.
#[derive(Resource, Clone, Debug)]
pub struct Library([Moves; Species::ALL.len()]);

impl Library {
    pub fn baked() -> Result<Self, String> {
        let mut moves = Vec::with_capacity(Species::ALL.len());
        for species in Species::ALL {
            moves.push(Moves::parse(baked(species))?);
        }
        let all = moves.try_into().map_err(|_| "a species is missing")?;
        Ok(Self(all))
    }

    pub fn of(&self, species: Species) -> &Moves {
        &self.0[species as usize]
    }
}

/// Every clip's joints over time, for one species.
#[derive(Clone, Debug)]
pub struct Moves {
    /// In the order of `Clip::ALL`. Empty for clips the species doesn't have.
    tracks: Vec<Track>,
}

impl Moves {
    fn parse(text: &str) -> Result<Self, String> {
        let mut tracks = vec![Track::default(); Clip::ALL.len()];
        let mut order = Vec::new();
        let mut current = None;
        for line in text.lines().filter(|line| !line.starts_with('#')) {
            let mut words = line.split_whitespace();
            match line.split_whitespace().next() {
                Some("joints") => {
                    let names: Vec<_> = words.skip(1).collect();
                    let column = |joint: Joint| names.iter().position(|name| *name == joint.name());
                    let hips = column(Joint::Hips).ok_or("there are no hips")?;
                    order = Joint::ALL
                        .iter()
                        .map(|&joint| column(joint).unwrap_or(hips))
                        .collect();
                }
                Some("clip") => {
                    let name = words.nth(1).unwrap_or_default();
                    current = Clip::ALL.iter().position(|clip| clip.name() == name);
                    if let Some(track) = current {
                        tracks[track].frames_per_second = words
                            .nth(1)
                            .and_then(|word| word.parse().ok())
                            .ok_or("a clip has no frame rate")?;
                    }
                }
                Some(_) => {
                    let Some(track) = current else { continue };
                    let values = line
                        .split_whitespace()
                        .map(|word| word.parse::<f32>().map(|value| value / 1000.0))
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(|error| error.to_string())?;
                    let mut joints = [Vec3::ZERO; JOINTS];
                    for (joint, &column) in joints.iter_mut().zip(&order) {
                        let start = 1 + column * 3;
                        *joint = values
                            .get(start..start + 3)
                            .map(Vec3::from_slice)
                            .ok_or("a frame is too short")?;
                    }
                    let travel = values.first().copied().unwrap_or_default();
                    tracks[track].frames.push((travel, joints));
                }
                None => {}
            }
        }
        let moves = Self { tracks };
        if moves.has(Clip::Idle) {
            Ok(moves)
        } else {
            Err("no poses for standing still".into())
        }
    }

    pub fn has(&self, clip: Clip) -> bool {
        !self.tracks[clip as usize].frames.is_empty()
    }

    /// A body stands still through a clip it doesn't have.
    fn track(&self, clip: Clip) -> &Track {
        let clip = if self.has(clip) { clip } else { Clip::Idle };
        &self.tracks[clip as usize]
    }

    /// Length in seconds.
    pub fn length(&self, clip: Clip) -> f32 {
        let track = self.track(clip);
        (track.frames.len() - 1) as f32 / track.frames_per_second
    }

    /// Metres travelled forward since the clip started, as of `time`.
    pub fn travel(&self, clip: Clip, time: f32) -> f32 {
        let (from, to, part) = self.around(clip, time);
        from.0.lerp(to.0, part)
    }

    /// Times outside the clip give its first or last pose.
    pub fn joints(&self, clip: Clip, time: f32) -> Joints {
        let (from, to, part) = self.around(clip, time);
        std::array::from_fn(|joint| from.1[joint].lerp(to.1[joint], part))
    }

    fn around(&self, clip: Clip, time: f32) -> (&(f32, Joints), &(f32, Joints), f32) {
        let track = self.track(clip);
        let frames = &track.frames;
        let last = frames.len() - 1;
        let at = (time * track.frames_per_second).clamp(0.0, last as f32);
        let from = at as usize;
        (&frames[from], &frames[(from + 1).min(last)], at.fract())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::Weapon;

    #[test]
    fn everyone_has_the_clips_they_use() {
        let library = Library::baked().unwrap();
        for (species, weapon) in [
            (Species::Human, Weapon::sword()),
            (Species::Wolf, Weapon::jaws()),
            (Species::Bull, Weapon::horns()),
            (Species::Bat, Weapon::bat_wings()),
            (Species::Spider, Weapon::spider_legs()),
            (Species::Dragon, Weapon::dragon()),
        ] {
            let moves = library.of(species);
            for clip in [Clip::Guard, Clip::Walk, Clip::Jog, Clip::Fall, Clip::Reel] {
                assert!(moves.has(clip), "{species:?} {clip:?}");
            }
            for attack in weapon.attacks {
                assert!(moves.has(attack.clip), "{species:?} {:?}", attack.clip);
            }
        }
    }
}
