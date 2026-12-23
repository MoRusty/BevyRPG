//! Gathering qi, breaking posture, and what techniques do.

use bevy::{prelude::*, time::TimeUpdateStrategy};
use bevy_rpg::sim::{
    Action, ActionIntent, Broken, Bystander, DuckIntent, FlyingSword, Health, Hit, Hunter, Level,
    LookIntent, Move, Player, Position, Posture, Qi, SIM_HZ, SimPlugin, Slipped, Solid, Stage,
    Stagger, Tempo, Weapon, wolf,
};

#[derive(Resource, Default)]
struct Seen {
    hits: Vec<Hit>,
    broken: Vec<Broken>,
    slipped: Vec<Slipped>,
}

fn arena(bystanders: &[Vec3], solids: Vec<Solid>) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, SimPlugin))
        .insert_resource(Level {
            solids,
            bystanders: bystanders.to_vec(),
            ..Level::empty()
        })
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .init_resource::<Seen>()
        .add_systems(
            Update,
            |mut hits: MessageReader<Hit>,
             mut broken: MessageReader<Broken>,
             mut slipped: MessageReader<Slipped>,
             mut seen: ResMut<Seen>| {
                seen.hits.extend(hits.read());
                seen.broken.extend(broken.read());
                seen.slipped.extend(slipped.read());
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

fn seconds(app: &mut App, seconds: f32) {
    for _ in 0..(seconds * SIM_HZ as f32).round() as u32 {
        app.update();
    }
}

fn act(app: &mut App, wanted: Move) {
    *one::<ActionIntent, Player>(app) = ActionIntent::new(wanted, 0.1);
}

fn seen(app: &App) -> &Seen {
    app.world().resource::<Seen>()
}

fn arm_bystander(app: &mut App) -> Entity {
    let world = app.world_mut();
    let mut query = world.query_filtered::<Entity, With<Bystander>>();
    let who = query.single(world).unwrap();
    world.entity_mut(who).insert(Weapon::sword());
    who
}

const AHEAD: Vec3 = Vec3::new(0.0, 0.0, -1.7);

#[test]
fn steel_gathers_qi_and_techniques_spend_it() {
    let mut app = arena(&[AHEAD], vec![]);
    one::<Qi, Player>(&mut app).current = 0.0;
    act(&mut app, Move::Slash(Weapon::RISING));
    seconds(&mut app, 1.2);
    let gathered = one::<Qi, Player>(&mut app).current;
    assert!(gathered > 0.15, "{gathered}");

    one::<Qi, Player>(&mut app).current = 1.0;
    act(&mut app, Move::Slash(Weapon::LOTUS));
    seconds(&mut app, 2.0);
    assert!(seen(&app).hits.len() >= 2, "{:?}", seen(&app).hits);
    let left = one::<Qi, Player>(&mut app).current;
    assert!(left < 0.15, "a technique gathered qi: {left}");
}

#[test]
fn nobody_can_spend_qi_they_do_not_have() {
    let mut app = arena(&[AHEAD], vec![]);
    one::<Qi, Player>(&mut app).current = 1.5;
    act(&mut app, Move::Slash(Weapon::HEAVEN));
    seconds(&mut app, 0.2);
    assert_eq!(*one::<Action, Player>(&mut app), Action::Free);
    assert!(one::<Qi, Player>(&mut app).current >= 1.5);
}

#[test]
fn every_technique_strikes_someone_in_front() {
    for technique in [Weapon::TIDE, Weapon::LOTUS, Weapon::HEAVEN, Weapon::MYRIAD] {
        let mut app = arena(&[Vec3::new(0.0, 0.0, -2.4)], vec![]);
        arm_bystander(&mut app);
        act(&mut app, Move::Slash(technique));
        seconds(&mut app, 3.2);
        assert!(!seen(&app).hits.is_empty(), "{technique}");
    }
}

#[test]
fn the_lotus_cuts_all_around_and_no_further_than_its_edge() {
    let around = [
        Vec3::new(0.0, 0.0, -2.6),
        Vec3::new(2.6, 0.0, 0.0),
        Vec3::new(-2.6, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 2.6),
        Vec3::new(5.5, 0.0, 0.0),
    ];
    let mut app = arena(&around, vec![]);
    act(&mut app, Move::Slash(Weapon::LOTUS));
    seconds(&mut app, 2.0);
    let mut struck: Vec<_> = seen(&app).hits.iter().map(|hit| hit.target).collect();
    struck.sort();
    struck.dedup();
    assert_eq!(struck.len(), 4);
    assert!(seen(&app).hits.len() >= 5, "{}", seen(&app).hits.len());
}

#[test]
fn the_heaven_splitter_reaches_far_but_only_in_a_line() {
    let line = [Vec3::new(0.0, 0.0, -7.0), Vec3::new(2.5, 0.0, -5.0)];
    let mut app = arena(&line, vec![]);
    act(&mut app, Move::Slash(Weapon::HEAVEN));
    seconds(&mut app, 2.5);
    let hits = &seen(&app).hits;
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|hit| hit.point.x.abs() < 1.0), "{hits:?}");
}

#[test]
fn called_swords_go_for_the_armed_and_leave_villagers_alone() {
    let mut app = arena(&[Vec3::new(1.5, 0.0, -7.0)], vec![]);
    act(&mut app, Move::Slash(Weapon::MYRIAD));
    seconds(&mut app, 3.5);
    assert_eq!(seen(&app).hits.len(), 0, "struck a villager");

    let mut app = arena(&[Vec3::new(1.5, 0.0, -7.0)], vec![]);
    arm_bystander(&mut app);
    one::<Health, Bystander>(&mut app).current = 1000.0;
    act(&mut app, Move::Slash(Weapon::MYRIAD));
    seconds(&mut app, 3.5);
    assert!(seen(&app).hits.len() >= 10, "{}", seen(&app).hits.len());
}

#[test]
fn a_wall_stops_called_swords() {
    let wall = Solid::block(Vec2::new(0.0, -4.0), Vec3::new(8.0, 4.0, 0.4));
    let mut app = arena(&[Vec3::new(0.0, 0.0, -7.0)], vec![wall]);
    arm_bystander(&mut app);
    act(&mut app, Move::Slash(Weapon::MYRIAD));
    let mut stuck = 0;
    for _ in 0..210 {
        app.update();
        let world = app.world_mut();
        let mut swords = world.query::<&FlyingSword>();
        stuck = stuck.max(
            swords
                .iter(world)
                .filter(|sword| matches!(sword.stage, Stage::Spent(_)))
                .count(),
        );
    }
    assert_eq!(seen(&app).hits.len(), 0);
    assert!(stuck > 8, "{stuck}");
}

#[test]
fn enough_weight_breaks_posture_and_opens_an_execution() {
    let mut app = arena(&[AHEAD], vec![]);
    *one::<Posture, Bystander>(&mut app) = Posture::of(10.0);
    one::<Health, Bystander>(&mut app).current = 1000.0;
    act(&mut app, Move::Slash(Weapon::RISING));
    seconds(&mut app, 1.0);
    assert_eq!(seen(&app).broken.len(), 1);
    assert!(matches!(
        *one::<Action, Bystander>(&mut app),
        Action::Staggered {
            cause: Stagger::Broken,
            ..
        }
    ));
    let before = seen(&app).hits.len();
    act(&mut app, Move::Attack);
    app.update();
    assert!(matches!(
        *one::<Action, Player>(&mut app),
        Action::Swinging {
            attack: Weapon::EXECUTION,
            ..
        }
    ));
    seconds(&mut app, 2.0);
    let dealt: f32 = seen(&app).hits[before..].iter().map(|hit| hit.damage).sum();
    assert!(dealt >= 150.0, "{dealt}");
}

#[test]
fn posture_steadies_when_left_alone() {
    let mut app = arena(&[AHEAD], vec![]);
    one::<Posture, Bystander>(&mut app).shake(50.0);
    seconds(&mut app, 1.0);
    assert_eq!(one::<Posture, Bystander>(&mut app).shaken, 50.0);
    seconds(&mut app, 6.0);
    assert_eq!(one::<Posture, Bystander>(&mut app).shaken, 0.0);
}

/// The bystander swings while the player does `escape`.
fn narrowly(place: Vec3, swing: usize, escape: impl Fn(&mut App, u32)) -> (usize, usize) {
    let mut app = arena(&[place], vec![]);
    let who = arm_bystander(&mut app);
    app.world_mut()
        .entity_mut(who)
        .insert((Tempo(1.0), ActionIntent::new(Move::Slash(swing), 0.1)));
    for tick in 0..70 {
        escape(&mut app, tick);
        app.update();
    }
    (seen(&app).hits.len(), seen(&app).slipped.len())
}

#[test]
fn a_blade_let_past_by_a_hands_breadth_is_worth_qi() {
    let close = Vec3::new(0.0, 0.0, -1.5);
    let ducked = narrowly(close, Weapon::LEVEL, |app, _| {
        one::<DuckIntent, Player>(app).0 = true;
    });
    assert_eq!(ducked, (0, 1), "ducking under it");
    let stood = narrowly(close, Weapon::LEVEL, |_, _| {});
    assert_eq!((stood.0 > 0, stood.1), (true, 0), "being hit");
    let far = narrowly(Vec3::new(0.0, 0.0, -5.0), Weapon::LEVEL, |app, _| {
        one::<DuckIntent, Player>(app).0 = true;
    });
    assert_eq!(far, (0, 0), "too far off to matter");
}

#[test]
fn techniques_end_where_the_body_is() {
    // Turning and leaping happen in the clip; the feet must end on the ground
    // under the body, ready to walk.
    for technique in [Weapon::TIDE, Weapon::LOTUS, Weapon::HEAVEN, Weapon::MYRIAD] {
        let mut app = arena(&[], vec![]);
        act(&mut app, Move::Slash(technique));
        seconds(&mut app, 3.6);
        assert_eq!(
            *one::<Action, Player>(&mut app),
            Action::Free,
            "{technique}"
        );
        let at = one::<Position, Player>(&mut app).0;
        assert!(at.y.abs() < 0.05 && at.x.abs() < 0.05, "{technique}: {at}");
    }
}

fn add_wolf(app: &mut App, at: Vec3) -> Entity {
    let strong = Health {
        current: 9000.0,
        max: 9000.0,
    };
    let world = app.world_mut();
    world.spawn(wolf()).insert((Position(at), strong)).id()
}

#[test]
fn the_lotus_and_the_landing_strike_what_is_low_and_close() {
    for (technique, at) in [
        (Weapon::LOTUS, Vec3::new(0.0, 0.0, -2.4)),
        (Weapon::LOTUS, Vec3::new(1.8, 0.0, 0.6)),
        (Weapon::HEAVEN, Vec3::new(1.0, 0.0, -2.0)),
    ] {
        let mut app = arena(&[], vec![]);
        let wolf = add_wolf(&mut app, at);
        // Stands still.
        app.world_mut().entity_mut(wolf).remove::<Hunter>();
        act(&mut app, Move::Slash(technique));
        seconds(&mut app, 2.5);
        let struck = seen(&app).hits.iter().any(|hit| hit.target == wolf);
        assert!(struck, "{technique} at {at}");
    }
}

#[test]
fn a_bite_hurts_but_does_not_stop_a_technique() {
    let mut app = arena(&[], vec![]);
    for side in [-0.6, 0.6] {
        add_wolf(&mut app, Vec3::new(side, 0.0, 1.6));
    }
    let performing = |action: &Action| matches!(action, Action::Swinging { attack, .. } if *attack == Weapon::MYRIAD);
    let mut bitten = 0;
    for _ in 0..900 {
        // Never runs out of qi, health or posture.
        one::<Qi, Player>(&mut app).current = 3.0;
        one::<Posture, Player>(&mut app).shaken = 0.0;
        one::<Health, Player>(&mut app).current = 100.0;
        if *one::<Action, Player>(&mut app) == Action::Free {
            act(&mut app, Move::Slash(Weapon::MYRIAD));
        }
        let before = performing(&one::<Action, Player>(&mut app));
        app.update();
        if before && one::<Health, Player>(&mut app).current < 100.0 {
            bitten += 1;
            assert!(performing(&one::<Action, Player>(&mut app)));
        }
    }
    assert!(bitten > 0, "nobody bit");
}

#[test]
fn both_cuts_of_an_execution_reach_a_beast() {
    let mut app = arena(&[], vec![]);
    let wolf = add_wolf(&mut app, Vec3::new(0.0, 0.0, -1.8));
    app.world_mut().entity_mut(wolf).remove::<Hunter>();
    app.world_mut().entity_mut(wolf).insert(Action::Staggered {
        cause: Stagger::Broken,
        elapsed: 0.2,
        push: Vec2::ZERO,
    });
    act(&mut app, Move::Slash(Weapon::EXECUTION));
    seconds(&mut app, 2.0);
    assert_eq!(seen(&app).hits.len(), 2, "{:?}", seen(&app).hits);
}
