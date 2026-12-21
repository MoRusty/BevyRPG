//! The simulation on its own, without a window, renderer or input.

use bevy::{
    prelude::*,
    time::{TimePlugin, TimeUpdateStrategy},
};
use bevy_rpg::sim::{Body, MoveIntent, MoveSpeed, Platform, Player, Position, SIM_HZ, SimPlugin};

/// An app where each `update` runs exactly one simulation tick.
fn sim_app() -> App {
    let mut app = App::new();
    app.add_plugins((TimePlugin, SimPlugin))
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1));
    app.update(); // Runs `Startup`; the clock starts with a zero-length frame.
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

#[test]
fn stands_still_without_intent() {
    assert_eq!(walk(&mut sim_app(), Vec2::ZERO, 30), Vec3::ZERO);
}

#[test]
fn covers_its_speed_in_one_second() {
    let end = walk(&mut sim_app(), Vec2::X, SIM_HZ as u32);
    let expected = Vec3::X * MoveSpeed::default().0;
    assert!(end.abs_diff_eq(expected, 1e-3), "{end}");
}

#[test]
fn oversized_intent_is_not_faster() {
    let end = walk(&mut sim_app(), Vec2::splat(10.0), 30);
    let expected = MoveSpeed::default().0 * 0.5;
    assert!((end.length() - expected).abs() < 1e-3, "{end}");
}

#[test]
fn whole_body_stays_on_the_platform() {
    let end = walk(&mut sim_app(), Vec2::new(1.0, -1.0), 1000);
    let limit = Platform::default().half_extents - Body::default().radius;
    assert!(
        end.abs_diff_eq(Vec3::new(limit.x, 0.0, -limit.y), 1e-4),
        "{end}"
    );
}
