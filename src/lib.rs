//! BevyRPG. See `CLAUDE.md` for the module boundaries.

pub mod camera;
pub mod hud;
pub mod input;
pub mod player_control;
pub mod sim;
pub mod sound;
pub mod view;

use bevy::prelude::*;

/// The whole game. Expects `DefaultPlugins` to be present.
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            sim::SimPlugin,
            input::InputPlugin,
            camera::CameraPlugin,
            player_control::PlayerControlPlugin,
            view::ViewPlugin,
            hud::HudPlugin,
            sound::SoundPlugin,
        ));
    }
}
