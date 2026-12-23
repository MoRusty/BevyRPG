use bevy::prelude::*;

use super::cinema::Framing;
use crate::{
    input::Actions,
    sim::{Broken, Hit, LookIntent, Parried, Player, Position, PreviousPosition},
};

#[derive(Resource, Clone, Debug)]
pub struct TacticalSettings {
    pub min_distance: f32,
    pub max_distance: f32,
    pub start_distance: f32,
    /// Radians below the horizon when fully zoomed in.
    pub near_pitch: f32,
    /// Radians below the horizon when fully zoomed out.
    pub far_pitch: f32,
    /// Height above the player's feet to look at.
    pub focus_height: f32,
    /// Radians per second while a rotate key is held.
    pub rotate_speed: f32,
    /// Radians per pixel of mouse drag.
    pub drag_sensitivity: f32,
    /// Fraction of the distance covered by one wheel notch.
    pub zoom_step: f32,
    /// Higher values settle on the target zoom sooner.
    pub zoom_smoothing: f32,
    /// Higher values follow the player more tightly.
    pub follow_smoothing: f32,
    /// How strongly the view is knocked and shaken by the player's blows. Zero
    /// turns it off.
    pub jolt: f32,
}

impl Default for TacticalSettings {
    fn default() -> Self {
        Self {
            min_distance: 5.0,
            max_distance: 28.0,
            start_distance: 15.0,
            near_pitch: 30_f32.to_radians(),
            far_pitch: 62_f32.to_radians(),
            focus_height: 1.0,
            rotate_speed: 2.0,
            drag_sensitivity: 0.005,
            zoom_step: 0.12,
            zoom_smoothing: 12.0,
            follow_smoothing: 12.0,
            jolt: 1.0,
        }
    }
}

/// The view being knocked about by blows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Jolt {
    /// Metres off centre, on a spring.
    offset: Vec3,
    speed: Vec3,
    /// How much the view trembles, from 0 to 1.
    shake: f32,
    seconds: f32,
}

impl Jolt {
    fn knock(&mut self, way: Vec3, strength: f32) {
        self.speed += way * 7.0 * strength;
        self.shake = (self.shake + strength).min(1.0);
    }

    fn settle(&mut self, dt: f32) {
        const STIFFNESS: f32 = 420.0;
        const DAMPING: f32 = 22.0;
        // Long frames would make the spring overshoot.
        let dt = dt.min(1.0 / 30.0);
        let pull = self.offset * STIFFNESS + self.speed * DAMPING;
        self.speed -= pull * dt;
        self.offset += self.speed * dt;
        self.shake = (self.shake - 3.2 * dt).max(0.0);
        self.seconds += dt;
    }

    fn tremble(&self) -> Quat {
        /// Radians at most.
        const REACH: f32 = 0.012;
        let much = REACH * self.shake * self.shake;
        let wave = |rate: f32| (self.seconds * rate).sin() * much;
        Quat::from_euler(EulerRot::YXZ, wave(83.0), wave(97.0), wave(71.0))
    }
}

/// Orbits a focus point. The pitch follows from the distance.
#[derive(Component, Clone, Debug)]
pub struct TacticalRig {
    pub yaw: f32,
    pub distance: f32,
    pub target_distance: f32,
    pub focus: Vec3,
    pub jolt: Jolt,
    /// How the current moment asks the camera to stand.
    pub framing: Framing,
}

impl TacticalRig {
    pub fn new(settings: &TacticalSettings) -> Self {
        Self {
            yaw: 45_f32.to_radians(),
            distance: settings.start_distance,
            target_distance: settings.start_distance,
            focus: Vec3::Y * settings.focus_height,
            jolt: Jolt::default(),
            framing: Framing::default(),
        }
    }

    pub fn transform(&self, settings: &TacticalSettings) -> Transform {
        let zoomed_out = ((self.distance - settings.min_distance)
            / (settings.max_distance - settings.min_distance))
            .clamp(0.0, 1.0);
        let pitch = settings.near_pitch.lerp(settings.far_pitch, zoomed_out);
        // Never flatter than this, or the ground gets in the way.
        let pitch = (pitch - self.framing.lower).max(0.2);
        let yaw = self.yaw + self.framing.around;
        let rotation = Quat::from_euler(EulerRot::YXZ, yaw, -pitch, 0.0);
        // Leans in a little on a heavy blow.
        let distance = self.distance * self.framing.distance * (1.0 - 0.05 * self.jolt.shake);
        Transform {
            translation: self.focus + self.jolt.offset + rotation * (Vec3::Z * distance),
            rotation: rotation * self.jolt.tremble(),
            ..default()
        }
    }
}

/// Knocks the view when the player is part of a blow, the way the blow went.
/// Shakes on through slow motion.
pub(super) fn jolt(
    time: Res<Time<Real>>,
    settings: Res<TacticalSettings>,
    mut hits: MessageReader<Hit>,
    mut parries: MessageReader<Parried>,
    mut broken: MessageReader<Broken>,
    player: Single<Entity, With<Player>>,
    mut rig: Single<&mut TacticalRig>,
) {
    rig.jolt.settle(time.delta_secs());
    for hit in hits.read() {
        // Taking a blow is worse than landing one.
        let share = if hit.target == *player {
            1.0
        } else if hit.attacker == *player {
            0.7
        } else {
            continue;
        };
        let strength = share * hit.weight * settings.jolt;
        rig.jolt.knock(hit.direction + Vec3::NEG_Y * 0.4, strength);
    }
    for broken in broken.read() {
        if [broken.who, broken.by].contains(&*player) {
            rig.jolt.knock(Vec3::NEG_Y, settings.jolt);
        }
    }
    for parry in parries.read() {
        if [parry.attacker, parry.defender].contains(&*player) {
            rig.jolt.knock(Vec3::NEG_Y, 0.6 * settings.jolt);
        }
    }
}

pub(super) fn update(
    time: Res<Time<Real>>,
    fixed: Res<Time<Fixed>>,
    actions: Res<Actions>,
    settings: Res<TacticalSettings>,
    player: Single<(&Position, &PreviousPosition, &LookIntent), With<Player>>,
    camera: Single<(&mut TacticalRig, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let (position, previous, look) = *player;
    let (mut rig, mut transform) = camera.into_inner();

    rig.yaw += actions.rotate * settings.rotate_speed * dt;
    if actions.drag_rotate {
        rig.yaw -= actions.pointer_delta.x * settings.drag_sensitivity;
    }

    // Scaling keeps each notch feeling the same whether near or far.
    let zoom = (1.0 - settings.zoom_step).powf(actions.zoom);
    rig.target_distance =
        (rig.target_distance * zoom).clamp(settings.min_distance, settings.max_distance);
    let target_distance = rig.target_distance;
    rig.distance
        .smooth_nudge(&target_distance, settings.zoom_smoothing, dt);

    let target = position.interpolated(*previous, fixed.overstep_fraction())
        + Vec3::Y * settings.focus_height
        + look
            .0
            .map_or(Vec3::ZERO, |way| Vec3::new(way.x, 0.0, way.y))
            * rig.framing.ahead;
    rig.focus
        .smooth_nudge(&target, settings.follow_smoothing, dt);

    *transform = rig.transform(&settings);
}
