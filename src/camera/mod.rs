//! One camera with two modes. Each mode keeps its own rig state, so switching
//! back to a mode can pick up where it left off.

mod cinema;
mod free;
mod tactical;

use bevy::{
    camera::Hdr,
    core_pipeline::tonemapping::Tonemapping,
    post_process::{
        bloom::Bloom,
        effect_stack::{ChromaticAberration, Vignette},
    },
    prelude::*,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};

use crate::input::{ActionSystems, Actions};

pub use cinema::{Cinema, CinemaSettings, Framing};
pub use free::{FreeRig, FreeSettings};
pub use tactical::{TacticalRig, TacticalSettings};

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<CameraMode>()
            .init_resource::<TacticalSettings>()
            .init_resource::<FreeSettings>()
            .init_resource::<CinemaSettings>()
            .init_resource::<Cinema>()
            .add_systems(Startup, spawn_camera)
            // State changes apply right after `PreUpdate`, so a switch takes
            // effect in the frame the key is pressed.
            .add_systems(PreUpdate, toggle_mode.after(ActionSystems))
            .add_systems(OnEnter(CameraMode::Free), free::start_from_current_view)
            .add_systems(
                Update,
                (
                    (cinema::direct, cinema::upset_lens).chain(),
                    (tactical::jolt, tactical::update)
                        .chain()
                        .after(cinema::direct)
                        .run_if(in_state(CameraMode::Tactical)),
                    free::update.run_if(in_state(CameraMode::Free)),
                    capture_cursor,
                ),
            );
    }
}

#[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CameraMode {
    /// Angled view from above that follows the player.
    #[default]
    Tactical,
    /// Detached camera that flies anywhere.
    Free,
}

fn spawn_camera(mut commands: Commands, settings: Res<TacticalSettings>) {
    let rig = TacticalRig::new(&settings);
    commands.spawn((
        Name::new("Main camera"),
        Camera3d::default(),
        Hdr,
        Tonemapping::TonyMcMapface,
        Bloom {
            intensity: 0.20,
            ..Bloom::NATURAL
        },
        ChromaticAberration {
            intensity: 0.0,
            ..default()
        },
        Vignette::default(),
        rig.transform(&settings),
        rig,
        FreeRig::default(),
    ));
}

fn toggle_mode(
    actions: Res<Actions>,
    mode: Res<State<CameraMode>>,
    mut next: ResMut<NextState<CameraMode>>,
) {
    if actions.toggle_camera {
        next.set(match mode.get() {
            CameraMode::Tactical => CameraMode::Free,
            CameraMode::Free => CameraMode::Tactical,
        });
    }
}

/// Hides and locks the cursor while the mouse is turning the camera.
fn capture_cursor(
    actions: Res<Actions>,
    mode: Res<State<CameraMode>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let turning = match mode.get() {
        CameraMode::Tactical => actions.drag_rotate,
        CameraMode::Free => actions.look,
    };
    let grab_mode = if turning {
        CursorGrabMode::Locked
    } else {
        CursorGrabMode::None
    };
    // Compare first: every write is sent on to the operating system.
    if cursor.grab_mode != grab_mode {
        cursor.grab_mode = grab_mode;
        cursor.visible = !turning;
    }
}
