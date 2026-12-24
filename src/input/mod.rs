//! Turns keyboard and mouse state into named actions. This is the only module
//! that reads input devices.

use bevy::{
    ecs::system::SystemParam,
    input::{
        InputSystems,
        mouse::{
            AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollPixelsPerLine,
            MouseScrollUnit,
        },
    },
    prelude::*,
    window::PrimaryWindow,
};

pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Bindings>()
            .init_resource::<Actions>()
            .add_systems(
                PreUpdate,
                read_devices.in_set(ActionSystems).after(InputSystems),
            );
    }
}

/// `Actions` is up to date for the current frame once this set has run.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ActionSystems;

/// What the player is asking for this frame.
///
/// These values last one frame. `FixedUpdate` can run zero or several times in
/// a frame, so systems there must not read this directly.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Actions {
    /// Right is +X and forward is +Y. Not normalised.
    pub movement: Vec2,
    /// Up is positive.
    pub vertical: f32,
    pub boost: bool,
    /// Move slowly.
    pub walk: bool,
    /// Counter-clockwise, seen from above, is positive.
    pub rotate: f32,
    /// Wheel notches this frame; zooming in is positive.
    pub zoom: f32,
    /// Mouse movement this frame, in pixels.
    pub pointer_delta: Vec2,
    pub drag_rotate: bool,
    pub look: bool,
    pub toggle_camera: bool,
    pub attack: bool,
    pub heavy: bool,
    pub parry: bool,
    pub stab: bool,
    pub leap: bool,
    pub wave: bool,
    /// Techniques, in the order they are listed.
    pub techniques: [bool; 4],
    pub dodge: bool,
    pub jump: bool,
    pub duck: bool,
    /// Where the mouse is in the window, in logical pixels.
    pub cursor: Option<Vec2>,
}

#[derive(Resource, Clone, Debug)]
pub struct Bindings {
    pub forward: KeyCode,
    pub back: KeyCode,
    pub left: KeyCode,
    pub right: KeyCode,
    pub up: KeyCode,
    pub down: KeyCode,
    pub boost: KeyCode,
    pub walk: KeyCode,
    pub rotate_left: KeyCode,
    pub rotate_right: KeyCode,
    pub toggle_camera: KeyCode,
    pub drag_rotate: MouseButton,
    pub look: MouseButton,
    pub attack: MouseButton,
    pub heavy: MouseButton,
    pub parry: KeyCode,
    pub stab: KeyCode,
    pub leap: KeyCode,
    pub wave: KeyCode,
    pub techniques: [KeyCode; 4],
    pub dodge: KeyCode,
    pub jump: KeyCode,
    pub duck: KeyCode,
}

impl Default for Bindings {
    fn default() -> Self {
        Self {
            forward: KeyCode::KeyW,
            back: KeyCode::KeyS,
            left: KeyCode::KeyA,
            right: KeyCode::KeyD,
            up: KeyCode::Space,
            down: KeyCode::ControlLeft,
            boost: KeyCode::ShiftLeft,
            walk: KeyCode::AltLeft,
            rotate_left: KeyCode::KeyZ,
            rotate_right: KeyCode::KeyX,
            toggle_camera: KeyCode::Tab,
            drag_rotate: MouseButton::Middle,
            look: MouseButton::Right,
            attack: MouseButton::Left,
            heavy: MouseButton::Right,
            parry: KeyCode::KeyQ,
            stab: KeyCode::KeyR,
            leap: KeyCode::KeyF,
            wave: KeyCode::KeyC,
            techniques: [
                KeyCode::Digit1,
                KeyCode::Digit2,
                KeyCode::Digit3,
                KeyCode::Digit4,
            ],
            dodge: KeyCode::ShiftLeft,
            jump: KeyCode::Space,
            duck: KeyCode::ControlLeft,
        }
    }
}

#[derive(SystemParam)]
struct Mouse<'w> {
    buttons: Res<'w, ButtonInput<MouseButton>>,
    motion: Res<'w, AccumulatedMouseMotion>,
    scroll: Res<'w, AccumulatedMouseScroll>,
    pixels_per_line: Res<'w, MouseScrollPixelsPerLine>,
}

impl Mouse<'_> {
    /// Wheel movement this frame, whichever unit the device reports.
    fn notches(&self) -> f32 {
        match self.scroll.unit {
            MouseScrollUnit::Line => self.scroll.delta.y,
            MouseScrollUnit::Pixel => self.scroll.delta.y / **self.pixels_per_line,
        }
    }
}

fn read_devices(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Mouse,
    bindings: Res<Bindings>,
    window: Query<&Window, With<PrimaryWindow>>,
    mut actions: ResMut<Actions>,
) {
    // Drop everything while another window has focus, so nothing gets stuck.
    if window.single().is_ok_and(|window| !window.focused) {
        *actions = Actions::default();
        return;
    }

    let axis = |negative, positive| {
        f32::from(u8::from(keys.pressed(positive))) - f32::from(u8::from(keys.pressed(negative)))
    };

    *actions = Actions {
        movement: Vec2::new(
            axis(bindings.left, bindings.right),
            axis(bindings.back, bindings.forward),
        ),
        vertical: axis(bindings.down, bindings.up),
        boost: keys.pressed(bindings.boost),
        walk: keys.pressed(bindings.walk),
        rotate: axis(bindings.rotate_left, bindings.rotate_right),
        zoom: mouse.notches(),
        pointer_delta: mouse.motion.delta,
        drag_rotate: mouse.buttons.pressed(bindings.drag_rotate),
        look: mouse.buttons.pressed(bindings.look),
        toggle_camera: keys.just_pressed(bindings.toggle_camera),
        attack: mouse.buttons.just_pressed(bindings.attack),
        heavy: mouse.buttons.just_pressed(bindings.heavy),
        parry: keys.just_pressed(bindings.parry),
        stab: keys.just_pressed(bindings.stab),
        leap: keys.just_pressed(bindings.leap),
        wave: keys.just_pressed(bindings.wave),
        techniques: bindings.techniques.map(|key| keys.just_pressed(key)),
        dodge: keys.just_pressed(bindings.dodge),
        jump: keys.just_pressed(bindings.jump),
        duck: keys.pressed(bindings.duck),
        cursor: window.single().ok().and_then(Window::cursor_position),
    };
}
