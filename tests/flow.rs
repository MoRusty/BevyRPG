//! How one move runs into the next: speed kept, dodges never lost, and what
//! comes out of a step, a roll or a narrow escape.

use bevy::{prelude::*, time::TimeUpdateStrategy};
use bevy_rpg::sim::{
    Action, ActionIntent, Bystander, Facing, Health, Hit, Joint, Level, LookIntent, Move,
    MoveIntent, Player, Pose, Position, SimPlugin, Slipped, Velocity, Weapon,
};

#[derive(Resource, Default)]
struct Seen {
    hits: Vec<Hit>,
    slipped: usize,
}

fn arena(bystanders: &[Vec3]) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, SimPlugin))
        .insert_resource(Level {
            bystanders: bystanders.to_vec(),
            ..Level::empty()
        })
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .init_resource::<Seen>()
        .add_systems(
            Update,
            |mut hits: MessageReader<Hit>,
             mut slipped: MessageReader<Slipped>,
             mut seen: ResMut<Seen>| {
                seen.hits.extend(hits.read());
                seen.slipped += slipped.read().count();
            },
        );
    app.finish();
    for _ in 0..5 {
        app.update();
    }
    *one::<LookIntent, Player>(&mut app) = LookIntent(Some(Vec2::NEG_Y));
    app
}

fn one<C: Component<Mutability = bevy::ecs::component::Mutable>, Who: Component>(
    app: &mut App,
) -> Mut<'_, C> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<&mut C, With<Who>>();
    query.single_mut(world).unwrap()
}

fn ticks(app: &mut App, ticks: u32) {
    for _ in 0..ticks {
        app.update();
    }
}

fn act(app: &mut App, wanted: Move, seconds: f32) {
    *one::<ActionIntent, Player>(app) = ActionIntent::new(wanted, seconds);
}

fn swinging(app: &mut App) -> Option<usize> {
    match *one::<Action, Player>(app) {
        Action::Swinging { attack, .. } => Some(attack),
        _ => None,
    }
}

fn speed(app: &mut App) -> f32 {
    one::<Velocity, Player>(app).0.length()
}

#[test]
fn a_run_carries_on_through_a_swing() {
    let mut app = arena(&[]);
    one::<MoveIntent, Player>(&mut app).0 = Vec2::NEG_Y;
    ticks(&mut app, 30);
    assert!(speed(&mut app) > 4.5);
    act(&mut app, Move::Attack, 0.1);
    let mut slowest = f32::MAX;
    for _ in 0..16 {
        app.update();
        slowest = slowest.min(speed(&mut app));
    }
    assert!(swinging(&mut app).is_some());
    assert!(slowest > 2.5, "stopped dead: {slowest}");

    // Someone standing still only steps as far as the swing itself does.
    let mut app = arena(&[]);
    act(&mut app, Move::Attack, 0.1);
    ticks(&mut app, 60);
    let gone = one::<Position, Player>(&mut app).0.length();
    assert!(gone < 1.3, "{gone}");
}

#[test]
fn running_legs_stay_on_the_ground_and_never_jump() {
    let mut app = arena(&[]);
    one::<MoveIntent, Player>(&mut app).0 = Vec2::NEG_Y;
    ticks(&mut app, 30);
    let mut before: Option<[Vec3; 2]> = None;
    for tick in 0..150 {
        act(&mut app, Move::Attack, 0.1);
        app.update();
        let at = one::<Position, Player>(&mut app).0;
        let pose = one::<Pose, Player>(&mut app);
        let feet = [Joint::FootL, Joint::FootR].map(|foot| pose.at(foot, 1.0) - at);
        for (side, foot) in feet.iter().enumerate() {
            assert!(foot.y > 0.03, "tick {tick}: under the ground, {foot}");
            if let Some(before) = before {
                let moved = foot.distance(before[side]);
                assert!(moved < 0.32, "tick {tick}: {moved}");
            }
        }
        before = Some(feet);
    }
}

/// Presses it at every third moment of a whole combo.
fn never_lost(wanted: Move) {
    for pressed in (0..110).step_by(3) {
        let mut app = arena(&[]);
        for _ in 0..pressed {
            act(&mut app, Move::Attack, 0.3);
            app.update();
        }
        act(&mut app, wanted, 0.6);
        let mut waited = 0;
        while !matches!(
            *one::<Action, Player>(&mut app),
            Action::Dodging { .. } | Action::Stepping { .. }
        ) {
            app.update();
            waited += 1;
            assert!(waited < 18, "{wanted:?} pressed at tick {pressed}");
        }
    }
}

#[test]
fn a_step_pressed_at_any_time_in_a_combo_happens_soon() {
    never_lost(Move::Step);
}

#[test]
fn a_roll_pressed_at_any_time_in_a_combo_happens_soon() {
    never_lost(Move::Dodge);
}

#[test]
fn a_blade_on_its_way_cannot_be_called_back() {
    let mut app = arena(&[]);
    act(&mut app, Move::Attack, 0.1);
    let sword = Weapon::sword();
    let cut = sword.attack(Weapon::LIGHT_1).cuts[0];
    loop {
        app.update();
        if let Action::Swinging { elapsed, .. } = *one::<Action, Player>(&mut app)
            && elapsed >= cut.from
        {
            break;
        }
    }
    act(&mut app, Move::Step, 0.6);
    ticks(&mut app, 3);
    assert!(swinging(&mut app).is_some());
}

#[test]
fn a_step_is_quick_and_keeps_facing_the_enemy() {
    for way in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
        let mut app = arena(&[]);
        one::<MoveIntent, Player>(&mut app).0 = way;
        act(&mut app, Move::Step, 0.1);
        app.update();
        one::<MoveIntent, Player>(&mut app).0 = Vec2::ZERO;
        ticks(&mut app, 12);
        let early = one::<Position, Player>(&mut app).0.xz().dot(way);
        assert!(early > 1.2, "{way}: slow off the mark, {early}");
        ticks(&mut app, 18);
        assert_eq!(*one::<Action, Player>(&mut app), Action::Free);
        let gone = one::<Position, Player>(&mut app).0.xz();
        assert!((1.9..2.6).contains(&gone.dot(way)), "{way}: {gone}");
        let facing = one::<Facing, Player>(&mut app).direction();
        assert!(facing.dot(Vec2::NEG_Y) > 0.99, "{way}: {facing}");
    }
}

#[test]
fn a_second_dodge_turns_a_step_into_a_roll() {
    let mut app = arena(&[]);
    act(&mut app, Move::Step, 0.1);
    ticks(&mut app, 3);
    act(&mut app, Move::Dodge, 0.6);
    ticks(&mut app, 6);
    assert!(matches!(
        *one::<Action, Player>(&mut app),
        Action::Dodging { .. }
    ));
}

#[test]
fn an_attack_out_of_a_roll_cuts_up_from_the_ground_and_lands() {
    let mut app = arena(&[Vec3::new(0.0, 0.0, -5.2)]);
    one::<MoveIntent, Player>(&mut app).0 = Vec2::NEG_Y;
    act(&mut app, Move::Dodge, 0.1);
    app.update();
    one::<MoveIntent, Player>(&mut app).0 = Vec2::ZERO;
    ticks(&mut app, 20);
    act(&mut app, Move::Attack, 0.3);
    ticks(&mut app, 14);
    assert_eq!(swinging(&mut app), Some(Weapon::ROLL_CUT));
    ticks(&mut app, 40);
    assert_eq!(app.world().resource::<Seen>().hits.len(), 1);
}

#[test]
fn a_combo_goes_on_after_a_step() {
    let mut app = arena(&[]);
    act(&mut app, Move::Attack, 0.1);
    ticks(&mut app, 30);
    act(&mut app, Move::Step, 0.6);
    ticks(&mut app, 16);
    act(&mut app, Move::Attack, 0.3);
    ticks(&mut app, 14);
    assert_eq!(swinging(&mut app), Some(Weapon::LIGHT_2));

    // But not for ever.
    let mut app = arena(&[]);
    act(&mut app, Move::Attack, 0.1);
    ticks(&mut app, 180);
    act(&mut app, Move::Attack, 0.1);
    ticks(&mut app, 2);
    assert_eq!(swinging(&mut app), Some(Weapon::LIGHT_1));
}

/// The bystander swings; the player gets out of the way so many ticks later.
fn evade(wanted: Move, way: Vec2, late: u32) -> App {
    let mut app = arena(&[Vec3::new(0.0, 0.0, -1.7)]);
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<Bystander>>();
    let who = query.single(world).unwrap();
    world.entity_mut(who).insert((
        Weapon::sword(),
        ActionIntent::new(Move::Slash(Weapon::LEVEL), 0.1),
    ));
    ticks(&mut app, late);
    one::<MoveIntent, Player>(&mut app).0 = way;
    act(&mut app, wanted, 0.1);
    app.update();
    one::<MoveIntent, Player>(&mut app).0 = Vec2::ZERO;
    app
}

#[test]
fn a_narrow_escape_can_be_answered_even_from_afar() {
    let escaped = (0..26)
        .map(|late| {
            let mut app = evade(Move::Step, Vec2::Y, late);
            for _ in 0..30 {
                if app.world().resource::<Seen>().slipped > 0 {
                    break;
                }
                app.update();
            }
            app
        })
        .find(|app| {
            let seen = app.world().resource::<Seen>();
            seen.slipped == 1 && seen.hits.is_empty()
        });
    let mut app = escaped.expect("no step is a narrow escape");
    act(&mut app, Move::Attack, 0.3);
    ticks(&mut app, 14);
    assert_eq!(swinging(&mut app), Some(Weapon::COUNTER));
    ticks(&mut app, 40);
    let hits = &app.world().resource::<Seen>().hits;
    assert_eq!(hits.len(), 1, "the answer missed");
    assert_eq!(hits[0].weight, 1.0);
    // Only once.
    ticks(&mut app, 60);
    act(&mut app, Move::Attack, 0.1);
    ticks(&mut app, 2);
    assert_ne!(swinging(&mut app), Some(Weapon::COUNTER));
}

#[test]
fn a_step_too_late_protects_nobody() {
    let mut app = evade(Move::Step, Vec2::NEG_Y, 18);
    ticks(&mut app, 40);
    assert!(one::<Health, Player>(&mut app).current < 100.0);
}
