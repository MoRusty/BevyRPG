//! Swinging a sword, and what it does to people.

use bevy::{prelude::*, time::TimeUpdateStrategy};
use bevy_rpg::sim::{
    Action, AttackIntent, Bystander, CombatRules, Facing, Health, Hit, Level, LookIntent,
    MoveIntent, Player, Position, Revives, SIM_HZ, SimPlugin, Solid, Stamina, Weapon,
};

#[derive(Resource, Default)]
struct Hits(Vec<Hit>);

fn arena(bystanders: &[Vec3], solids: Vec<Solid>) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, SimPlugin))
        .insert_resource(Level {
            solids,
            bystanders: bystanders.to_vec(),
        })
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .init_resource::<Hits>()
        .add_systems(
            Update,
            |mut new: MessageReader<Hit>, mut hits: ResMut<Hits>| hits.0.extend(new.read()),
        );
    app.finish();
    for _ in 0..5 {
        app.update();
    }
    set::<LookIntent, Player>(&mut app, LookIntent(Some(Vec2::NEG_Y)));
    app
}

fn set<C: Component<Mutability = bevy::ecs::component::Mutable>, Who: Component>(
    app: &mut App,
    value: C,
) {
    let world = app.world_mut();
    let mut query = world.query_filtered::<&mut C, With<Who>>();
    *query.single_mut(world).unwrap() = value;
}

fn get<C: Component + Clone, Who: Component>(app: &mut App) -> C {
    let world = app.world_mut();
    let mut query = world.query_filtered::<&C, With<Who>>();
    query.single(world).unwrap().clone()
}

fn seconds(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * SIM_HZ as f32).round() as u32 {
        app.update();
    }
}

fn swing(app: &mut App) {
    set::<_, Player>(app, AttackIntent(0.1));
    seconds(app, 1.2);
}

fn hits(app: &App) -> usize {
    app.world().resource::<Hits>().0.len()
}

const AHEAD: Vec3 = Vec3::new(0.0, 0.0, -1.5);

#[test]
fn a_swing_hurts_someone_in_front_exactly_once() {
    let mut app = arena(&[AHEAD], vec![]);
    swing(&mut app);
    assert_eq!(hits(&app), 1);
    let health = get::<Health, Bystander>(&mut app);
    assert_eq!(health.current, health.max - Weapon::sword().damage);
    assert_eq!(get::<Health, Player>(&mut app).current, 100.0);
}

#[test]
fn the_blow_lands_only_once_the_blade_arrives() {
    let mut app = arena(&[AHEAD], vec![]);
    set::<_, Player>(&mut app, AttackIntent(0.1));
    seconds(&mut app, Weapon::sword().cut.0);
    assert_eq!(hits(&app), 0, "hit during the wind-up");
    seconds(&mut app, 0.2);
    assert_eq!(hits(&app), 1);
}

#[test]
fn a_swing_hits_everyone_in_its_arc_and_nobody_else() {
    let everyone = [
        AHEAD,
        Vec3::new(1.2, 0.0, -0.9),
        // Behind, and out of reach.
        Vec3::new(0.0, 0.0, 1.5),
        Vec3::new(0.0, 0.0, -5.0),
    ];
    let mut app = arena(&everyone, vec![]);
    swing(&mut app);
    assert_eq!(hits(&app), 2);
}

#[test]
fn a_wall_stops_the_blade() {
    let wall = Solid::block(Vec2::new(0.0, -0.75), Vec3::new(3.0, 2.0, 0.1));
    let mut app = arena(&[AHEAD], vec![wall]);
    swing(&mut app);
    assert_eq!(hits(&app), 0);
}

#[test]
fn a_swing_cannot_be_steered_or_walked_out_of() {
    let mut app = arena(&[], vec![]);
    set::<_, Player>(&mut app, AttackIntent(0.1));
    seconds(&mut app, 0.1);
    set::<_, Player>(&mut app, MoveIntent(Vec2::X));
    set::<_, Player>(&mut app, LookIntent(Some(Vec2::X)));
    seconds(&mut app, 0.7);

    let end = get::<Position, Player>(&mut app).0;
    assert!(end.x.abs() < 0.01, "walked away to {end}");
    assert!(end.z < -0.2 && end.z > -0.8, "lunged to {end}");
    let facing = get::<Facing, Player>(&mut app).direction();
    assert!(facing.abs_diff_eq(Vec2::NEG_Y, 1e-2), "{facing}");

    seconds(&mut app, 0.5);
    let freed = get::<Position, Player>(&mut app).0;
    assert!(freed.x > 0.5, "still stuck at {freed}");
}

#[test]
fn swinging_turns_to_where_you_look_first() {
    let mut app = arena(&[Vec3::new(0.0, 0.0, 1.5)], vec![]);
    set::<_, Player>(&mut app, LookIntent(Some(Vec2::Y)));
    swing(&mut app);
    assert_eq!(hits(&app), 1);
}

#[test]
fn an_early_press_is_remembered_and_follows_on() {
    let mut app = arena(&[], vec![]);
    set::<_, Player>(&mut app, AttackIntent(0.1));
    seconds(&mut app, 0.65);
    set::<_, Player>(&mut app, AttackIntent(0.3));
    seconds(&mut app, 0.25);
    let Action::Swinging { elapsed, .. } = get::<Action, Player>(&mut app) else {
        panic!("no second swing");
    };
    assert!(elapsed < 0.15, "{elapsed}");
}

#[test]
fn a_tired_arm_cannot_swing_until_rested() {
    let mut app = arena(&[], vec![]);
    let tired = Stamina {
        current: Weapon::sword().stamina - 1.0,
        ..default()
    };
    set::<_, Player>(&mut app, tired);
    set::<_, Player>(&mut app, AttackIntent(0.1));
    seconds(&mut app, 0.3);
    assert_eq!(get::<Action, Player>(&mut app), Action::Free);

    seconds(&mut app, 4.0);
    let rested = get::<Stamina, Player>(&mut app);
    assert_eq!(rested.current, rested.max);

    set::<_, Player>(&mut app, AttackIntent(0.1));
    app.update();
    let spent = rested.max - get::<Stamina, Player>(&mut app).current;
    assert_eq!(spent, Weapon::sword().stamina);
}

#[test]
fn being_hit_interrupts_a_swing_and_drives_you_back() {
    let mut app = arena(&[AHEAD], vec![]);
    let world = app.world_mut();
    let other = world
        .query_filtered::<Entity, With<Bystander>>()
        .single(world)
        .unwrap();
    world.entity_mut(other).insert(Weapon::sword());
    let before = get::<Position, Bystander>(&mut app).0;

    set::<_, Player>(&mut app, AttackIntent(0.1));
    seconds(&mut app, 0.2);
    set::<_, Bystander>(&mut app, AttackIntent(0.1));
    seconds(&mut app, 0.35);
    assert!(matches!(
        get::<Action, Bystander>(&mut app),
        Action::Staggered { .. }
    ));
    seconds(&mut app, 1.0);
    assert_eq!(get::<Health, Player>(&mut app).current, 100.0);
    let pushed = before.z - get::<Position, Bystander>(&mut app).0.z;
    assert!((0.2..0.8).contains(&pushed), "{pushed}");
}

#[test]
fn enough_blows_kill_then_the_partner_gets_back_up() {
    let mut app = arena(&[AHEAD], vec![]);
    for _ in 0..4 {
        // Keep in range, since each blow drives them back.
        let there = get::<Position, Bystander>(&mut app).0;
        set::<_, Player>(&mut app, Position(there - AHEAD));
        set::<_, Player>(
            &mut app,
            Stamina {
                current: 100.0,
                ..default()
            },
        );
        swing(&mut app);
    }
    assert_eq!(hits(&app), 4);
    assert!(matches!(
        get::<Action, Bystander>(&mut app),
        Action::Dead { .. }
    ));

    // The dead don't block the way.
    let start = get::<Position, Player>(&mut app).0;
    set::<_, Player>(&mut app, MoveIntent(Vec2::NEG_Y));
    seconds(&mut app, 1.0);
    let end = get::<Position, Player>(&mut app).0;
    assert!(start.z - end.z > 4.0, "{start} to {end}");

    let wait = get::<Revives, Bystander>(&mut app).after;
    seconds(&mut app, wait);
    assert_eq!(get::<Action, Bystander>(&mut app), Action::Free);
    assert_eq!(get::<Health, Bystander>(&mut app).current, 100.0);
    let home = get::<Position, Bystander>(&mut app).0;
    assert!(home.abs_diff_eq(AHEAD, 0.02), "{home}");
}

#[test]
fn both_sides_freeze_for_a_moment_on_impact() {
    let mut app = arena(&[AHEAD], vec![]);
    set::<_, Player>(&mut app, AttackIntent(0.1));
    while hits(&app) == 0 {
        app.update();
    }
    let (before, there) = (
        get::<Action, Player>(&mut app),
        get::<Position, Bystander>(&mut app),
    );
    seconds(&mut app, CombatRules::default().hit_pause * 0.6);
    assert_eq!(get::<Action, Player>(&mut app), before);
    assert_eq!(get::<Position, Bystander>(&mut app), there);
}
