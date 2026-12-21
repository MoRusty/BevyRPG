use bevy::prelude::*;

use crate::{
    input::Actions,
    sim::{Player, Position, PreviousPosition},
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
        }
    }
}

/// Orbits a focus point. The pitch follows from the distance.
#[derive(Component, Clone, Debug)]
pub struct TacticalRig {
    pub yaw: f32,
    pub distance: f32,
    pub target_distance: f32,
    pub focus: Vec3,
}

impl TacticalRig {
    pub fn new(settings: &TacticalSettings) -> Self {
        Self {
            yaw: 45_f32.to_radians(),
            distance: settings.start_distance,
            target_distance: settings.start_distance,
            focus: Vec3::Y * settings.focus_height,
        }
    }

    pub fn transform(&self, settings: &TacticalSettings) -> Transform {
        let zoomed_out = ((self.distance - settings.min_distance)
            / (settings.max_distance - settings.min_distance))
            .clamp(0.0, 1.0);
        let pitch = settings.near_pitch.lerp(settings.far_pitch, zoomed_out);
        let rotation = Quat::from_euler(EulerRot::YXZ, self.yaw, -pitch, 0.0);
        Transform {
            translation: self.focus + rotation * Vec3::Z * self.distance,
            rotation,
            ..default()
        }
    }
}

pub(super) fn update(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    actions: Res<Actions>,
    settings: Res<TacticalSettings>,
    player: Single<(&Position, &PreviousPosition), With<Player>>,
    camera: Single<(&mut TacticalRig, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let (position, previous) = *player;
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
        + Vec3::Y * settings.focus_height;
    rig.focus
        .smooth_nudge(&target, settings.follow_smoothing, dt);

    *transform = rig.transform(&settings);
}
