//! Which animations a body is in the middle of, and where that puts every
//! joint. The view plays exactly this, and blades hit exactly this.

use std::f32::consts::PI;

use bevy::prelude::*;

use super::{
    Action, Attack, Dodge, DuckIntent, Facing, Flow, Footing, HitPause, LookIntent, MoveIntent,
    Position, PreviousFacing, PreviousPosition, Recoil, Species, Stagger, Stance, Tread, Twist,
    Velocity, Weapon,
    poses::{Clip, JOINTS, Joint, Joints, Library, Moves},
};

/// Measured from the clips: the ground speed at which the planted foot stays
/// put, and the length of one full cycle of two steps.
#[derive(Clone, Copy, Debug)]
pub struct GaitSettings {
    pub walk_speed: f32,
    pub walk_seconds: f32,
    pub jog_speed: f32,
    pub jog_seconds: f32,
    pub crouch_speed: f32,
    pub crouch_seconds: f32,
    /// Stepping speed, in metres per second, for each radian per second of
    /// turning on the spot.
    pub turn_stepping: f32,
    /// Higher values change gait sooner.
    pub smoothing: f32,
}

/// How to show one moment of movement.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Gait {
    idle: f32,
    walk: f32,
    jog: f32,
    /// Step cycles per second. Negative when moving backwards.
    cadence: f32,
}

impl GaitSettings {
    /// `speed` is negative when moving backwards.
    fn gait(&self, speed: f32) -> Gait {
        let pace = speed.abs();
        let moving = (pace / self.walk_speed).min(1.0);
        let jog = ((pace - self.walk_speed) / (self.jog_speed - self.walk_speed)).clamp(0.0, 1.0);
        // Above jogging speed the legs simply go faster.
        let hurry = (pace / self.jog_speed).max(1.0);
        let cadence = (1.0 / self.walk_seconds).lerp(1.0 / self.jog_seconds, jog) * hurry;
        Gait {
            idle: 1.0 - moving,
            walk: moving * (1.0 - jog),
            jog: moving * jog,
            cadence: cadence * moving * speed.signum(),
        }
    }
}

/// One animation and how strongly it shows. Weights of a whole body add up to 1.
#[derive(Clone, Copy, Debug)]
pub struct Play {
    pub clip: Clip,
    /// Seconds into the clip. Looping clips keep counting past the end.
    pub time: f32,
    pub weight: f32,
    /// How strongly it shows in the legs, which may go on running under a
    /// swing.
    pub legs: f32,
}

#[derive(Clone, Copy, Debug)]
struct Layer {
    play: Play,
    /// Seconds of the clip passing each tick.
    step: f32,
    /// Weight when the current fade began.
    from: f32,
}

/// Actions fading over one another. Three let a fresh one start while two
/// others are still leaving.
pub const LAYERS: usize = 3;
pub const GAITS: usize = 6;

/// Everything a body is playing: ways of moving about underneath, with
/// actions over them.
#[derive(Component, Clone, Copy, Debug)]
pub struct Motion {
    pub gaits: [Play; GAITS],
    layers: [Layer; LAYERS],
    current: Option<usize>,
    /// How strongly each gait would show if nothing else were going on.
    ways: [f32; GAITS],
    /// How much of the legs is left to the gaits while acting, from 0 to 1.
    stride: f32,
    /// Seconds into, and length of, the fade towards `current`.
    fade: (f32, f32),
    /// Smoothed ground speed; negative is backwards.
    speed: f32,
    /// How much of standing still is spent on guard, from 0 to 1.
    wary: f32,
    /// Seconds in the air, and since landing.
    airborne: f32,
    landed: f32,
}

/// `Motion` as it was one tick earlier.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct PreviousMotion(pub Motion);

impl Default for Motion {
    fn default() -> Self {
        let still = |clip, weight| Play {
            clip,
            time: 0.0,
            weight,
            legs: weight,
        };
        let layer = Layer {
            play: still(Clip::Guard, 0.0),
            step: 0.0,
            from: 0.0,
        };
        Self {
            gaits: [
                still(Clip::Idle, 1.0),
                still(Clip::Guard, 0.0),
                still(Clip::Walk, 0.0),
                still(Clip::Jog, 0.0),
                still(Clip::Crouch, 0.0),
                still(Clip::CrouchWalk, 0.0),
            ],
            layers: [layer; LAYERS],
            current: None,
            ways: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            stride: 0.0,
            fade: (0.0, 0.0),
            speed: 0.0,
            wary: 1.0,
            airborne: 0.0,
            landed: f32::MAX,
        }
    }
}

impl Motion {
    pub fn layers(&self) -> [Play; LAYERS] {
        self.layers.map(|layer| layer.play)
    }

    /// Keeps up with an action that is now `time` into `clip`, fading over to
    /// it, within `fade` seconds, if it only just began.
    fn act(&mut self, wanted: Option<(Clip, f32)>, fade: f32, dt: f32) {
        let continuing = match (self.current, wanted) {
            (None, None) => true,
            (Some(current), Some((clip, time))) => {
                let play = self.layers[current].play;
                play.clip == clip && time >= play.time - 1e-4
            }
            _ => false,
        };
        if !continuing {
            for layer in &mut self.layers {
                layer.from = layer.play.weight;
            }
            self.fade = (0.0, fade);
            self.current = wanted.map(|(clip, time)| {
                // Take over whichever layer shows least.
                let slot = (0..LAYERS)
                    .min_by(|&a, &b| {
                        let weight = |slot: usize| self.layers[slot].play.weight;
                        weight(a).total_cmp(&weight(b))
                    })
                    .unwrap_or_default();
                self.layers[slot] = Layer {
                    play: Play {
                        clip,
                        time,
                        weight: 0.0,
                        legs: 0.0,
                    },
                    step: 0.0,
                    from: 0.0,
                };
                slot
            });
        }

        self.fade.0 += dt;
        let through = smooth((self.fade.0 / self.fade.1.max(1e-3)).min(1.0));
        for (slot, layer) in self.layers.iter_mut().enumerate() {
            let here = self.current == Some(slot);
            match wanted {
                Some((_, time)) if here => {
                    layer.step = time - layer.play.time;
                    layer.play.time = time;
                }
                // Let what is leaving finish its movement.
                _ => layer.play.time += layer.step,
            }
            let target = if here { 1.0 } else { 0.0 };
            layer.play.weight = layer.from.lerp(target, through);
        }
    }

    /// Gives the ways of moving about whatever weight the actions leave.
    fn settle(&mut self) {
        let shown: f32 = self.layers.iter().map(|layer| layer.play.weight).sum();
        let left = (1.0 - shown).max(0.0);
        let legs = left.lerp(1.0, self.stride);
        let total: f32 = self.ways.iter().sum::<f32>().max(1e-4);
        for (play, way) in self.gaits.iter_mut().zip(self.ways) {
            play.weight = left * way / total;
            play.legs = legs * way / total;
        }
        for layer in &mut self.layers {
            layer.play.legs = layer.play.weight * (1.0 - self.stride);
        }
    }

    /// Every clip that shows, at a time within it.
    fn shown(&self, moves: &Moves) -> impl Iterator<Item = Play> {
        let looped = self.gaits.map(|play| Play {
            time: play.time.rem_euclid(moves.length(play.clip)),
            ..play
        });
        let plays = looped.into_iter().chain(self.layers());
        plays.filter(|play| play.weight > 0.0 || play.legs > 0.0)
    }

    /// Metres by which running legs would sink into the ground, since a swing
    /// holds the hips lower than running does. The knees make up for it.
    pub fn sink(&self, moves: &Moves) -> f32 {
        if self.stride < 0.01 {
            return 0.0;
        }
        self.shown(moves)
            .map(|play| {
                let hips = moves.joints(play.clip, play.time)[Joint::Hips as usize].y;
                hips * (play.legs - play.weight)
            })
            .sum()
    }

    /// Every joint, relative to the feet of a body facing +Z.
    fn joints(&self, moves: &Moves) -> Joints {
        let mut joints = [Vec3::ZERO; JOINTS];
        // The legs on their own, from the hips.
        let mut legs = [Vec3::ZERO; JOINTS];
        for play in self.shown(moves) {
            let pose = moves.joints(play.clip, play.time);
            let hips = pose[Joint::Hips as usize];
            for ((sum, leg), joint) in joints.iter_mut().zip(&mut legs).zip(pose) {
                *sum += joint * play.weight;
                *leg += (joint - hips) * play.legs;
            }
        }
        if self.stride < 0.01 {
            return joints;
        }
        // They hang from the hips as those are turned by the swing.
        let across = |of: &Joints| of[Joint::ThighL as usize] - of[Joint::ThighR as usize];
        let turn = across(&legs)
            .try_normalize()
            .zip(across(&joints).try_normalize())
            .map_or(Quat::IDENTITY, |(from, to)| {
                Quat::from_rotation_arc(from, to)
            });
        let hips = joints[Joint::Hips as usize];
        let sink = Vec3::Y * self.sink(moves);
        for [thigh, knee, foot, toe] in LEGS {
            let place = |joint: Joint| hips + turn * legs[joint as usize];
            let (root, bend, end) = (place(thigh), place(knee), place(foot));
            joints[thigh as usize] = root;
            joints[knee as usize] = bent_knee(root, bend, end, end + sink);
            joints[foot as usize] = end + sink;
            joints[toe as usize] = place(toe) + sink;
        }
        joints
    }
}

pub(super) const LEGS: [[Joint; 4]; 2] = [
    [Joint::ThighL, Joint::KneeL, Joint::FootL, Joint::ToeL],
    [Joint::ThighR, Joint::KneeR, Joint::FootR, Joint::ToeR],
];

/// Where the knee of a leg goes when its foot moves to `target`, bending the
/// way it already does.
pub fn bent_knee(hip: Vec3, knee: Vec3, foot: Vec3, target: Vec3) -> Vec3 {
    let (thigh, shin) = (hip.distance(knee), knee.distance(foot));
    let way = target - hip;
    let long = way
        .length()
        .clamp((thigh - shin).abs() + 1e-3, thigh + shin - 1e-3);
    let way = way.normalize_or(Vec3::NEG_Y);
    let straight = (foot - hip).normalize_or(way);
    let bend = (knee - hip).reject_from_normalized(straight);
    let bend = bend.reject_from_normalized(way).normalize_or(Vec3::Z);
    let along = (thigh * thigh - shin * shin + long * long) / (2.0 * long);
    let out = (thigh * thigh - along * along).max(0.0).sqrt();
    hip + way * along + bend * out
}

/// Seconds to blend out of an action into whatever the feet are doing.
const FADE_OUT: f32 = 0.20;

/// Seconds to blend into a clip. Blows land hard; the rest flows.
fn fade_in(clip: Clip) -> f32 {
    match clip {
        Clip::HurtChest | Clip::HurtHead | Clip::Knockback | Clip::Reel => 0.06,
        Clip::Parry => 0.07,
        Clip::Roll | Clip::Jump | Clip::Land => 0.09,
        Clip::StepAhead | Clip::StepBack | Clip::StepLeft | Clip::StepRight => 0.07,
        _ => 0.13,
    }
}

/// Seconds to blend into a swing: longer the further the blade has to come,
/// but done before it is dangerous.
fn fade_into(attack: &Attack, elapsed: f32, blade: f32) -> f32 {
    let soon = attack.takes(elapsed, attack.strikes_at()) * 0.85;
    (0.08 + 0.10 * blade).clamp(0.09, 0.22).min(soon)
}

fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

/// How far down into a crouch, from 0 to 1.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Crouch(pub f32);

/// Every joint in the world, now and one tick ago.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Pose {
    pub now: Joints,
    pub before: Joints,
}

impl Pose {
    pub fn at(&self, joint: Joint, part: f32) -> Vec3 {
        self.before[joint as usize].lerp(self.now[joint as usize], part)
    }
}

/// Places joints given relative to a body facing +Z.
pub fn placed(joints: Joints, feet: Vec3, facing: f32) -> Joints {
    let turn = Quat::from_rotation_y(facing + PI);
    joints.map(|joint| feet + turn * joint)
}

type Crouching = (
    &'static DuckIntent,
    &'static Action,
    &'static Footing,
    &'static mut Crouch,
);

pub(super) fn duck(time: Res<Time>, mut bodies: Query<Crouching>) {
    /// Ducks each second: all the way down takes an eighth of one.
    const RATE: f32 = 8.0;
    for (intent, action, footing, mut crouch) in &mut bodies {
        let down =
            intent.0 && *action == Action::Free && !matches!(footing, Footing::Falling { .. });
        let target = if down { 1.0 } else { 0.0 };
        crouch.0 += (target - crouch.0).clamp(-RATE * time.delta_secs(), RATE * time.delta_secs());
    }
}

type Mover = (
    &'static Species,
    &'static mut Motion,
    &'static mut PreviousMotion,
    &'static Action,
    &'static HitPause,
    &'static Dodge,
    &'static Footing,
    &'static Crouch,
    &'static Velocity,
    (&'static MoveIntent, &'static LookIntent, &'static Flow),
    (&'static Facing, &'static PreviousFacing),
    Option<&'static Weapon>,
);

pub(super) fn animate(time: Res<Time>, library: Res<Library>, mut bodies: Query<Mover>) {
    let dt = time.delta_secs();
    for (
        species,
        mut motion,
        mut previous,
        action,
        pause,
        dodge,
        footing,
        crouch,
        velocity,
        (intent, look, flow),
        (facing, previous_facing),
        weapon,
    ) in &mut bodies
    {
        let settings = &species.anatomy().gaits;
        let moves = library.of(*species);
        previous.0 = *motion;
        if pause.frozen() {
            // Frozen, except that a blow just taken may still snap in.
            let wanted = action_clip(action, dodge, weapon, moves);
            let fade = wanted.map_or(FADE_OUT, |(clip, _)| fade_in(clip));
            motion.act(wanted, fade, dt);
            motion.settle();
            continue;
        }
        let real_dt = dt;
        let dt = dt * pause.pace();

        let turn_rate = facing.turned_since(*previous_facing).abs() / real_dt;
        let pace = velocity.0.length().max(turn_rate * settings.turn_stepping);
        let speed = if velocity.0.dot(facing.direction()) < 0.0 {
            -pace
        } else {
            pace
        };
        motion.speed.smooth_nudge(&speed, settings.smoothing, dt);

        if matches!(footing, Footing::Falling { .. }) {
            motion.airborne += dt;
            motion.landed = 0.0;
        } else {
            // Stepping off a kerb is no landing.
            if motion.landed == 0.0 && motion.airborne < 0.2 {
                motion.landed = f32::MAX;
            }
            motion.airborne = 0.0;
            motion.landed += dt;
        }

        let gait = settings.gait(motion.speed);
        let low = smooth(crouch.0);
        let creep = motion.speed / settings.crouch_speed;
        let creeping = creep.abs().min(1.0);
        // People keep a sword ready; beasts only lower their head at someone.
        let ready = weapon.is_some() && (*species == Species::Human || look.0.is_some());
        let wary = if ready { 1.0 } else { 0.0 };
        motion.wary.smooth_nudge(&wary, 10.0, dt);
        let armed = motion.wary;
        let Motion { gaits, ways, .. } = &mut *motion;
        for ((play, way), (weight, rate)) in gaits.iter_mut().zip(ways).zip([
            ((1.0 - low) * gait.idle * (1.0 - armed), 1.0),
            ((1.0 - low) * gait.idle * armed, 1.0),
            (
                (1.0 - low) * gait.walk,
                gait.cadence * settings.walk_seconds,
            ),
            ((1.0 - low) * gait.jog, gait.cadence * settings.jog_seconds),
            (low * (1.0 - creeping), 1.0),
            (low * creeping, creep),
        ]) {
            *way = weight;
            // Wings keep one beat whatever the pace, so that the ways of
            // flying can be mixed.
            play.time += if species.anatomy().flies {
                dt
            } else {
                rate * dt
            };
        }

        let wanted = action_clip(action, dodge, weapon, moves).or_else(|| {
            const LANDING: f32 = 0.16;
            if motion.airborne > 0.04 {
                // From the push-off to legs drawn up, then reaching down.
                Some((Clip::Jump, 0.2 + motion.airborne * 0.8))
            } else if motion.landed < LANDING && intent.0 == Vec2::ZERO {
                Some((Clip::Land, 0.05 + motion.landed))
            } else {
                None
            }
        });
        let swing = match action {
            Action::Swinging {
                attack, elapsed, ..
            } => weapon.map(|weapon| (weapon.attack(*attack), *elapsed)),
            _ => None,
        };
        // Legs run on under a swing for as long as the body does.
        let striding = swing.map_or(0.0, |(attack, _)| {
            if attack.strides {
                smooth(((flow.speed() - 0.8) / 1.8).clamp(0.0, 1.0))
            } else {
                0.0
            }
        });
        motion.stride.smooth_nudge(&striding, 16.0, dt);
        let fade = match (swing, wanted) {
            (Some((attack, elapsed)), _) => {
                let tip = |joints: Joints| joints[Joint::Tip as usize];
                let there = tip(moves.joints(attack.clip, elapsed));
                fade_into(attack, elapsed, tip(motion.joints(moves)).distance(there))
            }
            (None, Some((clip, _))) => fade_in(clip),
            (None, None) => FADE_OUT,
        };
        motion.act(wanted, fade, dt);
        motion.settle();
    }
}

/// The clip that shows an action, and how far into it the action is.
fn action_clip(
    action: &Action,
    dodge: &Dodge,
    weapon: Option<&Weapon>,
    moves: &Moves,
) -> Option<(Clip, f32)> {
    /// Seconds into the roll clip at which it stops travelling.
    const ROLL_TRAVEL: f32 = 0.88;
    match action {
        Action::Free => None,
        Action::Swinging {
            attack, elapsed, ..
        } => weapon.map(|weapon| (weapon.attack(*attack).clip, *elapsed)),
        Action::Dodging { elapsed, .. } => Some((Clip::Roll, elapsed * ROLL_TRAVEL / dodge.travel)),
        Action::Stepping {
            elapsed,
            way,
            heading,
        } => {
            let ahead = Facing(*heading).direction();
            // To the right when `across` is positive.
            let (along, across) = (way.dot(ahead), ahead.perp_dot(*way));
            let clip = match (along.abs() >= across.abs(), along > 0.0, across > 0.0) {
                (true, true, _) => Clip::StepAhead,
                (true, false, _) => Clip::StepBack,
                (false, _, true) => Clip::StepRight,
                (false, _, false) => Clip::StepLeft,
            };
            Some((clip, *elapsed))
        }
        Action::Parrying { elapsed, .. } => {
            // Snap up, hold while it can catch a blow, then lower quickly.
            let held = weapon.map_or(0.0, |weapon| weapon.parry.window);
            let lowering = (elapsed - held).max(0.0) * 2.6;
            Some((Clip::Parry, 0.08 + elapsed.min(held) + lowering))
        }
        Action::Staggered { cause, elapsed, .. } => {
            let clip = match cause {
                Stagger::Chest => Clip::HurtChest,
                Stagger::Head => Clip::HurtHead,
                Stagger::Knocked => Clip::Knockback,
                Stagger::Parried | Stagger::Broken => Clip::Reel,
            };
            let time = if *cause == Stagger::Knocked {
                // Down by the first, then quickly up from the second.
                const DOWN: f32 = 0.62;
                const RISING: f32 = 0.85;
                elapsed.min(DOWN)
                    + (elapsed - DOWN).max(0.0) * 1.7
                    + if *elapsed > DOWN { RISING - DOWN } else { 0.0 }
            } else if *cause == Stagger::Broken {
                // Sways for as long as it takes to recover.
                *elapsed * 0.55
            } else {
                *elapsed
            };
            Some((clip, time.min(moves.length(clip))))
        }
        Action::Dead { elapsed, .. } => Some((Clip::Fall, *elapsed)),
    }
}

type Posed = (
    &'static Species,
    &'static mut Pose,
    &'static Motion,
    &'static Position,
    &'static PreviousPosition,
    &'static Facing,
    &'static Twist,
    &'static Recoil,
    &'static mut Stance,
    (
        &'static Action,
        &'static Footing,
        &'static Velocity,
        &'static HitPause,
    ),
);

pub(super) fn pose(
    time: Res<Time>,
    library: Res<Library>,
    tread: Res<Tread>,
    mut bodies: Query<Posed>,
) {
    /// A jump of this many metres in one tick is not movement.
    const TELEPORT: f32 = 1.0;
    for (
        species,
        mut pose,
        motion,
        position,
        previous,
        facing,
        twist,
        recoil,
        mut stance,
        (action, footing, velocity, pause),
    ) in &mut bodies
    {
        let mut joints = motion.joints(library.of(*species));
        let bend = Vec3::Y * twist.0 + recoil.turn(*facing, 1.0);
        species.bend(&mut joints, bend);
        pose.before = pose.now;
        pose.now = placed(joints, position.0, facing.0);
        let fresh = pose.before[0] == Vec3::ZERO;
        let moved = fresh || position.0.distance(previous.0) > TELEPORT;
        if moved {
            *stance = Stance::default();
        }
        if species.anatomy().plants {
            let standing = match action {
                Action::Free => velocity.0.length() < tread.walking,
                // Running legs carry on by themselves.
                Action::Swinging { .. } => motion.stride < 0.3,
                Action::Parrying { .. } => true,
                Action::Staggered { cause, .. } => *cause != Stagger::Knocked,
                Action::Dodging { .. } | Action::Stepping { .. } | Action::Dead { .. } => false,
            };
            let standing = standing && !matches!(footing, Footing::Falling { .. });
            let dt = time.delta_secs() * pause.pace();
            stance.plant(&mut pose.now, position.0.y, standing, &tread, dt);
        }
        if moved {
            pose.before = pose.now;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_match_the_ground_speed() {
        let settings = Species::Human.anatomy().gaits;
        let walk_stride = settings.walk_speed * settings.walk_seconds;
        let standing = settings.gait(0.0);
        assert_eq!(
            (standing.idle, standing.walk, standing.jog),
            (1.0, 0.0, 0.0)
        );

        let walking = settings.gait(settings.walk_speed);
        assert!((walking.cadence * walk_stride - settings.walk_speed).abs() < 1e-4);
        assert!((walking.walk - 1.0).abs() < 1e-6);

        let jogging = settings.gait(settings.jog_speed);
        assert!((jogging.cadence - 1.0 / settings.jog_seconds).abs() < 1e-4);
        assert!((jogging.jog - 1.0).abs() < 1e-6);
    }

    #[test]
    fn backing_up_plays_the_steps_in_reverse() {
        let settings = Species::Human.anatomy().gaits;
        let (ahead, back) = (settings.gait(3.0), settings.gait(-3.0));
        assert_eq!(ahead.cadence, -back.cadence);
        assert_eq!((ahead.walk, ahead.jog), (back.walk, back.jog));
    }

    #[test]
    fn interrupting_an_action_never_jumps() {
        let library = Library::baked().unwrap();
        let moves = library.of(Species::Human);
        let dt = 1.0 / 60.0;
        let mut motion = Motion::default();
        let show = |motion: &mut Motion, wanted| {
            motion.act(
                wanted,
                wanted.map_or(FADE_OUT, |(clip, _)| fade_in(clip)),
                dt,
            );
            motion.settle();
            motion.joints(moves)
        };
        let mut before = show(&mut motion, None);
        // Swing, get hit twice in a row, roll twice, then stand.
        let clips = [
            (Clip::SlashRising, 0.0, 9),
            (Clip::HurtChest, 0.0, 5),
            (Clip::HurtChest, 0.0, 5),
            (Clip::Roll, 0.0, 30),
            (Clip::Roll, 0.0, 6),
        ];
        for (clip, start, ticks) in clips {
            for tick in 0..ticks {
                let now = show(&mut motion, Some((clip, start + tick as f32 * dt)));
                let hips = Joint::Hips as usize;
                let moved = now[hips].distance(before[hips]);
                assert!(moved < 0.13, "{clip:?} tick {tick}: {moved}");
                before = now;
            }
        }
        for _ in 0..30 {
            before = show(&mut motion, None);
        }
        let standing = moves.joints(Clip::Idle, 0.0);
        assert!(before[0].distance(standing[0]) < 1e-4);
    }
}
