//! Key presses through to player and camera movement, without a window.

use bevy::{
    input::{
        ButtonState, InputPlugin as DevicePlugin,
        keyboard::{Key, KeyboardInput},
        mouse::MouseButtonInput,
    },
    prelude::*,
    state::app::StatesPlugin,
    time::TimeUpdateStrategy,
};
use bevy_rpg::{
    camera::{CameraMode, CameraPlugin},
    input::InputPlugin,
    player_control::PlayerControlPlugin,
    sim::{Action, Level, Loaded, Move, Player, Position, SimPlugin, Weapon},
};

fn game_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, DevicePlugin, StatesPlugin))
        .add_plugins((SimPlugin, InputPlugin, CameraPlugin, PlayerControlPlugin))
        .insert_resource(Level::empty())
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1));
    app.finish();
    app.update();
    app
}

fn key(app: &mut App, key_code: KeyCode, state: ButtonState) {
    app.world_mut().write_message(KeyboardInput {
        key_code,
        logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
        state,
        text: None,
        repeat: false,
        window: Entity::PLACEHOLDER,
    });
}

fn tap_tab(app: &mut App) {
    key(app, KeyCode::Tab, ButtonState::Pressed);
    app.update();
    key(app, KeyCode::Tab, ButtonState::Released);
    app.update();
}

fn run(app: &mut App, frames: u32) {
    for _ in 0..frames {
        app.update();
    }
}

fn mode(app: &App) -> CameraMode {
    *app.world().resource::<State<CameraMode>>().get()
}

fn player(app: &mut App) -> Vec3 {
    let world = app.world_mut();
    let mut players = world.query_filtered::<&Position, With<Player>>();
    players.single(world).unwrap().0
}

fn camera(app: &mut App) -> Transform {
    let world = app.world_mut();
    let mut cameras = world.query_filtered::<&Transform, With<Camera3d>>();
    *cameras.single(world).unwrap()
}

#[test]
fn w_walks_away_from_the_tactical_camera_which_follows() {
    let mut app = game_app();
    let start = camera(&mut app);
    let ahead = start.forward().xz().normalize();

    key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
    run(&mut app, 60);

    let walked = player(&mut app).xz();
    assert!(walked.normalize().dot(ahead) > 0.999, "{walked}");
    let followed = (camera(&mut app).translation - start.translation).xz();
    assert!(followed.normalize().dot(ahead) > 0.999, "{followed}");
}

#[test]
fn switching_to_free_halts_the_player_and_flies_the_camera() {
    let mut app = game_app();
    key(&mut app, KeyCode::KeyW, ButtonState::Pressed);
    run(&mut app, 10);

    let before = player(&mut app);
    tap_tab(&mut app);
    assert_eq!(mode(&app), CameraMode::Free);
    let view = camera(&mut app);
    run(&mut app, 30);

    let halted = player(&mut app);
    assert!(halted.distance(before) < 0.6, "player must slide to a halt");
    run(&mut app, 10);
    assert_eq!(player(&mut app), halted, "player must stay put");
    let flown = camera(&mut app).translation - view.translation;
    assert!(flown.length() > 1.0);
    assert!(flown.normalize().dot(*view.forward()) > 0.999, "{flown}");
}

#[test]
fn returning_to_tactical_restores_the_view() {
    let mut app = game_app();
    let before = camera(&mut app);

    tap_tab(&mut app);
    key(&mut app, KeyCode::KeyD, ButtonState::Pressed);
    run(&mut app, 30);
    key(&mut app, KeyCode::KeyD, ButtonState::Released);
    run(&mut app, 1);
    assert!(camera(&mut app).translation.distance(before.translation) > 1.0);

    tap_tab(&mut app);
    assert_eq!(mode(&app), CameraMode::Tactical);
    let after = camera(&mut app);
    assert!(after.translation.abs_diff_eq(before.translation, 1e-3));
    assert!(after.rotation.angle_between(before.rotation) < 1e-3);
}

#[test]
fn number_keys_perform_techniques() {
    for (key_code, technique) in [
        (KeyCode::Digit1, Weapon::TIDE),
        (KeyCode::Digit2, Weapon::LOTUS),
        (KeyCode::Digit3, Weapon::HEAVEN),
        (KeyCode::Digit4, Weapon::MYRIAD),
    ] {
        let mut app = game_app();
        key(&mut app, key_code, ButtonState::Pressed);
        run(&mut app, 4);
        let world = app.world_mut();
        let mut players = world.query_filtered::<&Action, With<Player>>();
        let action = players.single(world).unwrap();
        assert!(
            matches!(action, Action::Swinging { attack, .. } if *attack == technique),
            "{key_code:?}: {action:?}"
        );
    }
}

#[test]
fn clicks_line_up_cuts_and_q_parries_instead() {
    let mut app = game_app();
    let click = |app: &mut App, button| {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            app.world_mut().write_message(MouseButtonInput {
                button,
                state,
                window: Entity::PLACEHOLDER,
            });
            run(app, 1);
        }
    };
    click(&mut app, MouseButton::Left);
    click(&mut app, MouseButton::Left);
    click(&mut app, MouseButton::Right);
    let world = app.world_mut();
    let mut players = world.query_filtered::<(&Action, &Loaded), With<Player>>();
    let (action, loaded) = players.single(world).unwrap();
    assert!(
        matches!(action, Action::Swinging { attack, .. } if *attack == Weapon::LIGHT_1),
        "{action:?}"
    );
    assert_eq!(loaded.strikes(), [Move::Attack, Move::Heavy]);

    key(&mut app, KeyCode::KeyQ, ButtonState::Pressed);
    run(&mut app, 30);
    let world = app.world_mut();
    let mut players = world.query_filtered::<(&Action, &Loaded), With<Player>>();
    let (action, loaded) = players.single(world).unwrap();
    assert!(matches!(action, Action::Parrying { .. }), "{action:?}");
    assert!(loaded.strikes().is_empty());
}

#[test]
fn shift_steps_aside_and_again_rolls() {
    let doing = |app: &mut App| {
        let world = app.world_mut();
        let mut players = world.query_filtered::<&Action, With<Player>>();
        players.single(world).unwrap().clone()
    };
    let mut app = game_app();
    key(&mut app, KeyCode::ShiftLeft, ButtonState::Pressed);
    run(&mut app, 3);
    assert!(matches!(doing(&mut app), Action::Stepping { .. }));
    key(&mut app, KeyCode::ShiftLeft, ButtonState::Released);
    run(&mut app, 1);
    key(&mut app, KeyCode::ShiftLeft, ButtonState::Pressed);
    run(&mut app, 6);
    assert!(matches!(doing(&mut app), Action::Dodging { .. }));
}
