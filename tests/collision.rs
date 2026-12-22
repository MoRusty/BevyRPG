//! Walking into, around, up and off things.

use std::f32::consts::PI;

use bevy::{prelude::*, time::TimeUpdateStrategy};
use bevy_rpg::sim::{
    Body, Bystander, Facing, Footing, Level, MoveIntent, Player, Position, Shape, SimPlugin, Solid,
    Twist, Velocity,
};

fn app_with(level: Level) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, SimPlugin))
        .insert_resource(level)
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1));
    app.finish();
    for _ in 0..5 {
        app.update();
    }
    app
}

fn solids(solids: Vec<Solid>) -> App {
    app_with(Level {
        solids,
        ..Level::empty()
    })
}

fn get<C: Component + Copy, Who: Component>(app: &mut App) -> C {
    let world = app.world_mut();
    *world
        .query_filtered::<&C, With<Who>>()
        .single(world)
        .unwrap()
}

fn walk(app: &mut App, intent: Vec2, ticks: u32) -> Vec3 {
    let world = app.world_mut();
    let mut players = world.query_filtered::<&mut MoveIntent, With<Player>>();
    players.single_mut(world).unwrap().0 = intent;
    for _ in 0..ticks {
        app.update();
    }
    get::<Position, Player>(app).0
}

fn grounded(app: &mut App) -> bool {
    matches!(get::<Footing, Player>(app), Footing::Ground(_))
}

/// A wall across the way at x = 3, with its near face at x = 2.9.
fn wall() -> Solid {
    Solid::block(Vec2::new(3.0, 0.0), Vec3::new(0.2, 2.0, 12.0))
}

/// A raised level from x = 4 with a ramp leading up to it from x = 1.
fn ramp_and_level() -> Vec<Solid> {
    vec![
        Solid::ramp(Vec2::new(2.5, 0.0), Vec3::new(3.0, 1.5, 3.0), 0.0),
        Solid::block(Vec2::new(6.0, 0.0), Vec3::new(4.0, 1.5, 3.0)),
    ]
}

#[test]
fn a_wall_stops_you() {
    let mut app = solids(vec![wall()]);
    let end = walk(&mut app, Vec2::X, 120);
    let touching = 2.9 - Body::default().radius;
    assert!((end.x - touching).abs() < 0.02, "{end}");
    assert!(end.y.abs() < 1e-2, "{end}");
    assert!(get::<Velocity, Player>(&mut app).0.length() < 0.1);
}

#[test]
fn walking_into_a_wall_at_an_angle_slides_along_it() {
    let mut app = solids(vec![wall()]);
    walk(&mut app, Vec2::ONE, 60);
    let start = walk(&mut app, Vec2::ONE, 1);
    let end = walk(&mut app, Vec2::ONE, 30);
    assert!(end.x < 2.9 && (end.x - start.x).abs() < 0.02, "{end}");
    assert!(end.z - start.z > 1.0, "{start} to {end}");
}

#[test]
fn a_corner_holds_without_shaking() {
    let mut app = solids(vec![
        wall(),
        Solid::block(Vec2::new(0.0, 3.0), Vec3::new(12.0, 2.0, 0.2)),
    ]);
    let settled = walk(&mut app, Vec2::ONE, 180);
    assert!(settled.x < 2.9 && settled.z < 2.9, "{settled}");
    for _ in 0..60 {
        let now = walk(&mut app, Vec2::ONE, 1);
        assert!(now.distance(settled) < 5e-3, "{settled} to {now}");
    }
}

#[test]
fn walks_up_a_ramp_onto_the_level_and_back_down() {
    let mut app = solids(ramp_and_level());
    for _ in 0..80 {
        walk(&mut app, Vec2::X, 1);
        assert!(grounded(&mut app), "left the ground going up");
    }
    let top = get::<Position, Player>(&mut app).0;
    assert!(top.x > 4.5 && (top.y - 1.5).abs() < 0.02, "{top}");

    for _ in 0..90 {
        walk(&mut app, Vec2::NEG_X, 1);
        assert!(grounded(&mut app), "left the ground going down");
    }
    let bottom = get::<Position, Player>(&mut app).0;
    assert!(bottom.x < 0.5 && bottom.y.abs() < 0.02, "{bottom}");
}

#[test]
fn a_steep_slope_cannot_be_climbed() {
    let steep = Solid::ramp(Vec2::new(3.0, 0.0), Vec3::new(1.2, 1.8, 6.0), 0.0);
    let end = walk(&mut solids(vec![steep]), Vec2::X, 180);
    assert!(end.y < 0.1 && end.x < 2.6, "{end}");
}

#[test]
fn walking_off_a_ledge_falls_to_the_floor() {
    let mut app = solids(ramp_and_level());
    walk(&mut app, Vec2::X, 80);
    // Off the side of the raised level.
    let mut fell = false;
    for _ in 0..90 {
        walk(&mut app, Vec2::Y, 1);
        fell |= !grounded(&mut app);
    }
    let end = get::<Position, Player>(&mut app).0;
    assert!(fell, "never fell");
    assert!(grounded(&mut app) && end.y.abs() < 0.02, "{end}");
}

#[test]
fn a_bystander_blocks_the_way_and_stays_put() {
    let place = Vec3::new(3.0, 0.0, 0.0);
    let mut app = app_with(Level {
        bystanders: vec![place],
        ..Level::empty()
    });
    let end = walk(&mut app, Vec2::X, 120);
    assert!(end.x < 3.0 && end.distance(place) > 0.78, "{end}");
    let stayed = get::<Position, Bystander>(&mut app).0;
    assert!(stayed.distance(place) < 0.01, "{stayed}");
}

#[test]
fn a_bystander_watches_only_when_you_are_near() {
    let mut app = app_with(Level {
        bystanders: vec![Vec3::new(4.0, 0.0, 0.0)],
        ..Level::empty()
    });
    walk(&mut app, Vec2::ZERO, 90);
    let gaze = |app: &mut App| {
        Facing(get::<Facing, Bystander>(app).0 + get::<Twist, Bystander>(app).0).direction()
    };
    let near = gaze(&mut app);
    assert!(near.abs_diff_eq(Vec2::NEG_X, 1e-2), "{near}");

    walk(&mut app, Vec2::NEG_X, 120);
    walk(&mut app, Vec2::ZERO, 60);
    assert!(get::<Twist, Bystander>(&mut app).0.abs() < 1e-2);
}

/// A bit of everything.
fn course() -> Level {
    Level {
        solids: vec![
            // A raised level with a gentle ramp up to it.
            Solid::block(Vec2::new(-7.0, -6.0), Vec3::new(6.0, 1.5, 5.0)),
            Solid::ramp(Vec2::new(-2.0, -6.0), Vec3::new(4.0, 1.5, 2.5), PI),
            // A slope too steep to climb.
            Solid::ramp(Vec2::new(5.0, -7.0), Vec3::new(1.2, 1.8, 3.0), 0.0),
            // A pillar, and two walls meeting in a corner.
            Solid::block(Vec2::new(3.0, -2.0), Vec3::new(0.8, 2.6, 0.8)),
            Solid::block(Vec2::new(5.0, 4.0), Vec3::new(6.0, 2.2, 0.4)),
            Solid::block(Vec2::new(7.8, 1.8), Vec3::new(0.4, 2.2, 4.0)),
        ],
        bystanders: vec![Vec3::new(2.0, 0.0, 7.0)],
        ..Level::empty()
    }
}

/// Leaves the village by the gate and comes up against its walls.
#[test]
fn the_only_way_out_of_the_village_is_the_gate() {
    let level = || Level {
        lairs: vec![],
        partners: vec![],
        ..Level::default()
    };
    let start = level().start;
    let out = walk(&mut app_with(level()), Vec2::NEG_Y, 420);
    assert!(out.z < 30.0, "stuck at {out}");

    let haven = level().haven.unwrap();
    for (way, to) in [(Vec2::X, 0.0), (Vec2::NEG_X, 0.0), (Vec2::NEG_Y, 6.0)] {
        let mut app = app_with(level());
        // Clear of the houses first.
        walk(&mut app, Vec2::X, (to * 13.0) as u32);
        let end = walk(&mut app, way, 900);
        assert!(haven.contains(end.xz()), "left {start} for {end}");
    }
}

/// Wanders the course and checks that nothing is ever walked into.
#[test]
fn wandering_never_ends_up_inside_anything() {
    let mut app = app_with(course());
    let level = course();
    let mut angle = 0.0_f32;
    for step in 0..6000_u32 {
        if step.is_multiple_of(45) {
            angle += 2.4 + (step as f32 * 0.37).sin() * PI;
        }
        let feet = walk(&mut app, Vec2::from_angle(angle), 1);
        assert!(feet.is_finite() && feet.y > -0.02, "{feet} at step {step}");
        for solid in level.solids.iter().filter(|s| s.shape == Shape::Block) {
            // The middle of the body must stay out of the block.
            let middle = feet + Vec3::Y * 0.9 - solid.centre;
            let inside = middle.abs().cmplt(solid.size / 2.0).all();
            assert!(!inside, "{feet} is inside {solid:?} at step {step}");
        }
    }
}
