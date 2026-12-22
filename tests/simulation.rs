//! The simulation on its own, without a window, renderer or input.

use bevy::{prelude::*, time::TimeUpdateStrategy};
use bevy_rpg::sim::{
    Agility, Body, Facing, Footwork, Level, LookIntent, MoveIntent, MoveSpeed, Platform, Player,
    Position, SIM_HZ, SimPlugin, Twist, Velocity,
};

/// An app where each `update` runs exactly one simulation tick.
fn sim_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, SimPlugin))
        .insert_resource(Level::empty())
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1));
    app.finish();
    // Runs `Startup` with a zero-length frame, then lets the player settle.
    for _ in 0..5 {
        app.update();
    }
    app
}

fn walk(app: &mut App, intent: Vec2, ticks: u32) -> Vec3 {
    let world = app.world_mut();
    let mut players = world.query_filtered::<&mut MoveIntent, With<Player>>();
    players.single_mut(world).unwrap().0 = intent;
    for _ in 0..ticks {
        app.update();
    }
    let world = app.world_mut();
    let mut players = world.query_filtered::<&Position, With<Player>>();
    players.single(world).unwrap().0
}

fn player<C: Component + Copy>(app: &mut App) -> C {
    let world = app.world_mut();
    let mut players = world.query_filtered::<&C, With<Player>>();
    *players.single(world).unwrap()
}

#[test]
fn stands_still_without_intent() {
    let end = walk(&mut sim_app(), Vec2::ZERO, 30);
    assert!(end.abs_diff_eq(Vec3::ZERO, 1e-3), "{end}");
}

#[test]
fn builds_up_to_top_speed_and_holds_it() {
    let mut app = sim_app();
    let top_speed = MoveSpeed::default().0;

    walk(&mut app, Vec2::X, 3);
    let early = player::<Velocity>(&mut app).0.length();
    assert!(early > 0.0 && early < top_speed * 0.5, "{early}");

    let start = walk(&mut app, Vec2::X, 27);
    let end = walk(&mut app, Vec2::X, SIM_HZ as u32);
    assert!(((end - start).length() - top_speed).abs() < 1e-2, "{end}");
}

#[test]
fn oversized_intent_is_not_faster() {
    let mut app = sim_app();
    walk(&mut app, Vec2::splat(10.0), 60);
    let speed = player::<Velocity>(&mut app).0.length();
    assert!((speed - MoveSpeed::default().0).abs() < 1e-3, "{speed}");
}

#[test]
fn stops_within_a_short_slide() {
    let mut app = sim_app();
    let released = walk(&mut app, Vec2::X, 60);
    let stopped = walk(&mut app, Vec2::ZERO, 15);
    let slide = released.distance(stopped);
    assert!(slide > 0.05 && slide < 0.6, "{slide}");
    assert_eq!(player::<Velocity>(&mut app).0, Vec2::ZERO);
}

#[test]
fn turns_gradually_to_face_the_way_it_moves() {
    for direction in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::new(0.6, -0.8)] {
        let mut app = sim_app();
        walk(&mut app, direction, 1);
        let turned = Vec2::NEG_Y.angle_to(player::<Facing>(&mut app).direction());
        assert!(turned.abs() < 0.25, "snapped by {turned}");

        walk(&mut app, direction, 30);
        let facing = player::<Facing>(&mut app).direction();
        assert!(facing.abs_diff_eq(direction, 1e-3), "{facing}");

        walk(&mut app, Vec2::ZERO, 30);
        let kept = player::<Facing>(&mut app).direction();
        assert!(kept.abs_diff_eq(direction, 1e-3), "{kept}");
    }
}

#[test]
fn turns_the_short_way_round() {
    let mut app = sim_app();
    // Just either side of straight back, where the angle wraps.
    walk(&mut app, Vec2::new(0.1, 1.0), 40);
    for _ in 0..10 {
        walk(&mut app, Vec2::new(-0.1, 1.0), 1);
        let facing = player::<Facing>(&mut app).direction();
        assert!(facing.y > 0.9, "swung through {facing}");
    }
}

#[test]
fn whole_body_stays_on_the_platform() {
    let mut app = sim_app();
    let end = walk(&mut app, Vec2::new(1.0, -1.0), 1000);
    let limit = Platform::default().half_extents - Body::default().radius;
    assert!(
        end.abs_diff_eq(Vec3::new(limit.x, 0.0, -limit.y), 1e-3),
        "{end}"
    );
    assert_eq!(player::<Velocity>(&mut app).0, Vec2::ZERO);
}

fn look(app: &mut App, direction: Vec2) {
    let world = app.world_mut();
    let mut players = world.query_filtered::<&mut LookIntent, With<Player>>();
    players.single_mut(world).unwrap().0 = Some(direction);
}

/// Where the head ends up pointing.
fn gaze(app: &mut App) -> Vec2 {
    Facing(player::<Facing>(app).0 + player::<Twist>(app).0).direction()
}

#[test]
fn a_glance_turns_the_head_but_not_the_feet() {
    let mut app = sim_app();
    let aside = Vec2::from_angle(40_f32.to_radians()).rotate(Vec2::NEG_Y);
    look(&mut app, aside);
    walk(&mut app, Vec2::ZERO, 60);
    assert_eq!(player::<Facing>(&mut app).0, 0.0);
    let gaze = gaze(&mut app);
    assert!(gaze.abs_diff_eq(aside, 1e-2), "{gaze}");
}

#[test]
fn looking_far_round_brings_the_feet_along() {
    let mut app = sim_app();
    look(&mut app, Vec2::Y);
    walk(&mut app, Vec2::ZERO, 2);
    assert_eq!(player::<Footwork>(&mut app), Footwork::Pivoting);
    let end = walk(&mut app, Vec2::ZERO, 60);
    assert_eq!(player::<Footwork>(&mut app), Footwork::Standing);
    assert!(
        end.abs_diff_eq(Vec3::ZERO, 1e-3),
        "pivoting moved it to {end}"
    );
    let (feet, gaze) = (player::<Facing>(&mut app).direction(), gaze(&mut app));
    assert!(feet.dot(Vec2::Y) > 0.99, "{feet}");
    assert!(gaze.abs_diff_eq(Vec2::Y, 1e-2), "{gaze}");
}

#[test]
fn looks_sideways_while_walking_ahead() {
    let mut app = sim_app();
    look(&mut app, Vec2::from_angle(1.2).rotate(Vec2::X));
    walk(&mut app, Vec2::X, 60);
    assert_eq!(player::<Footwork>(&mut app), Footwork::Forward);
    let feet = player::<Facing>(&mut app).direction();
    assert!(feet.abs_diff_eq(Vec2::X, 1e-3), "{feet}");
    let twist = player::<Twist>(&mut app).0.abs();
    assert!((twist - 1.2).abs() < 1e-2, "{twist}");
}

#[test]
fn backs_away_more_slowly_while_looking_behind() {
    let mut app = sim_app();
    look(&mut app, Vec2::NEG_X);
    walk(&mut app, Vec2::X, 60);
    assert_eq!(player::<Footwork>(&mut app), Footwork::Backward);
    let feet = player::<Facing>(&mut app).direction();
    assert!(feet.abs_diff_eq(Vec2::NEG_X, 1e-3), "{feet}");
    let velocity = player::<Velocity>(&mut app).0;
    assert!(
        velocity.x > 1.0 && velocity.x < MoveSpeed::default().0 * 0.8,
        "{velocity}"
    );
}

#[test]
fn the_neck_never_twists_too_far() {
    let mut app = sim_app();
    let limit = Agility::default().max_twist + 1e-4;
    for step in 0..240 {
        // Sweep the look right round while changing direction.
        look(&mut app, Vec2::from_angle(step as f32 * 0.21));
        walk(&mut app, Vec2::from_angle(-(step / 20) as f32), 1);
        let twist = player::<Twist>(&mut app).0;
        assert!(twist.abs() <= limit, "{twist} at step {step}");
    }
}
