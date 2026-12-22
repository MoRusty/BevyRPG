//! Fighting what lives outside the village.

use bevy::{ecs::component::Mutable, prelude::*, time::TimeUpdateStrategy};
use bevy_rpg::sim::{
    Action, ActionIntent, DuckIntent, Facing, Health, Hit, Hunter, Joint, Level, LookIntent, Move,
    MoveIntent, Parried, Player, Pose, Position, Revives, SIM_HZ, SimPlugin, Solid, Species,
    Stagger, Weapon,
};

#[derive(Resource, Default)]
struct Log {
    hits: Vec<Hit>,
    parries: usize,
}

/// The player at the origin and a beast straight ahead of them.
fn lair(beast: Species, distance: f32, solids: Vec<Solid>) -> App {
    let level = Level {
        solids,
        ..Level::empty()
    };
    lair_in(beast, distance, level)
}

fn lair_in(beast: Species, distance: f32, mut level: Level) -> App {
    level.lairs = vec![(beast, Vec3::NEG_Z * distance)];
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, SimPlugin))
        .insert_resource(level)
        .insert_resource(TimeUpdateStrategy::FixedTimesteps(1))
        .init_resource::<Log>()
        .add_systems(
            Update,
            |mut hits: MessageReader<Hit>,
             mut parries: MessageReader<Parried>,
             mut log: ResMut<Log>| {
                log.hits.extend(hits.read());
                log.parries += parries.read().count();
            },
        );
    app.finish();
    app.update();
    // Turned towards the player, and told what to do by the test.
    set::<_, Hunter>(&mut app, Facing(std::f32::consts::PI));
    app
}

/// Keeps a beast from deciding anything itself.
fn tame(app: &mut App) {
    let world = app.world_mut();
    let mut beasts = world.query_filtered::<Entity, With<Hunter>>();
    let beast = beasts.single(world).unwrap();
    world
        .entity_mut(beast)
        .insert(Target)
        .remove::<Hunter>()
        .insert(LookIntent(Some(Vec2::Y)));
    for _ in 0..5 {
        app.update();
    }
    set::<_, Player>(app, LookIntent(Some(Vec2::NEG_Y)));
}

#[derive(Component)]
struct Target;

fn set<C: Component<Mutability = Mutable>, Who: Component>(app: &mut App, value: C) {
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

fn act<Who: Component>(app: &mut App, wanted: Move) {
    set::<_, Who>(app, ActionIntent::new(wanted, 0.1));
}

fn hits(app: &App) -> Vec<Hit> {
    app.world().resource::<Log>().hits.clone()
}

const MOVES: [(Species, usize, f32); 12] = [
    (Species::Bat, Weapon::SWOOP, 2.6),
    (Species::Bat, Weapon::WING, 1.8),
    (Species::Spider, Weapon::LEGS, 2.0),
    (Species::Spider, Weapon::POUNCE, 4.6),
    (Species::Dragon, Weapon::WING, 3.0),
    (Species::Dragon, Weapon::SNAP, 3.8),
    (Species::Dragon, Weapon::GUST, 7.0),
    (Species::Dragon, Weapon::DIVE, 8.0),
    (Species::Wolf, Weapon::BITE, 1.7),
    (Species::Wolf, Weapon::LUNGE, 3.6),
    (Species::Bull, Weapon::GORE, 2.0),
    (Species::Bull, Weapon::CHARGE, 6.0),
];

#[test]
fn each_attack_hurts_someone_who_stays_put_once() {
    for (beast, attack, distance) in MOVES {
        let mut app = lair(beast, distance, vec![]);
        tame(&mut app);
        act::<Target>(&mut app, Move::Slash(attack));
        seconds(&mut app, 3.5);
        let landed = hits(&app);
        // The dragon's second beat of wind follows them.
        let most = if (beast, attack) == (Species::Dragon, Weapon::GUST) {
            2
        } else {
            1
        };
        assert!(
            (1..=most).contains(&landed.len()),
            "{beast:?} {attack} from {distance}: {landed:?}"
        );
        assert_eq!(
            get::<Health, Player>(&mut app).current,
            100.0 - landed.iter().map(|hit| hit.damage).sum::<f32>()
        );
    }
}

#[test]
fn stepping_aside_from_a_long_attack_avoids_it() {
    for (beast, attack, distance, wait) in [
        (Species::Spider, Weapon::POUNCE, 4.6, 0.9),
        (Species::Dragon, Weapon::DIVE, 8.0, 0.9),
        (Species::Wolf, Weapon::LUNGE, 3.6, 0.65),
        (Species::Bull, Weapon::CHARGE, 6.0, 1.0),
    ] {
        let mut app = lair(beast, distance, vec![]);
        tame(&mut app);
        act::<Target>(&mut app, Move::Slash(attack));
        seconds(&mut app, wait);
        set::<_, Player>(&mut app, MoveIntent(Vec2::X));
        seconds(&mut app, 0.5);
        set::<_, Player>(&mut app, MoveIntent(Vec2::ZERO));
        seconds(&mut app, 2.0);
        assert_eq!(hits(&app).len(), 0, "{beast:?} {attack}");
    }
}

#[test]
fn a_bull_is_only_stopped_by_heavy_blows() {
    let mut app = lair(Species::Bull, 2.4, vec![]);
    tame(&mut app);
    let mut worst = 0.0_f32;
    for (swing, flinches) in [(Weapon::RISING, false), (Weapon::FINISH, true)] {
        let before = hits(&app).len();
        act::<Player>(&mut app, Move::Slash(swing));
        let mut flinched = false;
        for _ in 0..90 {
            app.update();
            flinched |= matches!(
                get::<Action, Target>(&mut app),
                Action::Staggered { cause, .. } if cause != Stagger::Knocked
            );
            worst = worst.max(get::<Position, Target>(&mut app).0.length());
        }
        assert!(hits(&app).len() > before, "{swing} missed");
        assert_eq!(flinched, flinches, "{swing}");
    }
    assert!(worst < 3.6, "driven back to {worst}");
}

#[test]
fn a_wolf_is_bowled_over_by_a_heavy_blow() {
    let mut app = lair(Species::Wolf, 1.8, vec![]);
    tame(&mut app);
    act::<Player>(&mut app, Move::Slash(Weapon::FINISH));
    let mut lowest = f32::MAX;
    for _ in 0..180 {
        app.update();
        let pose = get::<Pose, Target>(&mut app);
        lowest = lowest.min(pose.at(Joint::Hips, 1.0).y);
    }
    assert!(lowest < 0.45, "{lowest}");
    // And gets up again.
    assert_eq!(get::<Action, Target>(&mut app), Action::Free);
    assert!(get::<Pose, Target>(&mut app).at(Joint::Hips, 1.0).y > 0.9);
}

#[test]
fn a_bite_can_be_parried_and_a_charge_cannot() {
    for (beast, attack, distance, parried) in [
        (Species::Wolf, Weapon::BITE, 1.7, true),
        (Species::Bull, Weapon::GORE, 2.0, true),
        (Species::Bull, Weapon::CHARGE, 6.0, false),
    ] {
        // Tried at every moment, one of which has to be right.
        let mut caught = 0;
        for tick in 0..32 {
            let mut app = lair(beast, distance, vec![]);
            tame(&mut app);
            act::<Target>(&mut app, Move::Slash(attack));
            seconds(&mut app, 0.1 + tick as f32 * 0.05);
            act::<Player>(&mut app, Move::Parry);
            seconds(&mut app, 0.5);
            caught += app.world().resource::<Log>().parries;
        }
        assert_eq!(caught > 0, parried, "{attack}: {caught}");
    }
}

#[test]
fn beasts_can_be_hit_from_every_side() {
    use std::f32::consts::{FRAC_PI_2, PI};
    for beast in [Species::Wolf, Species::Bull] {
        for (turn, distance) in [(0.0, 1.9), (PI, 2.3), (FRAC_PI_2, 1.4), (-FRAC_PI_2, 1.4)] {
            let mut app = lair(beast, distance, vec![]);
            tame(&mut app);
            set::<_, Target>(&mut app, Facing(turn));
            set::<_, Target>(&mut app, LookIntent(None));
            seconds(&mut app, 0.1);
            act::<Player>(&mut app, Move::Slash(Weapon::RISING));
            seconds(&mut app, 1.0);
            assert_eq!(hits(&app).len(), 1, "facing {turn}");
        }
    }
}

#[test]
fn nobody_walks_through_a_beast() {
    use std::f32::consts::FRAC_PI_2;
    for beast in [Species::Wolf, Species::Bull] {
        for (turn, nearest) in [(0.0, 0.9), (FRAC_PI_2, 0.6)] {
            let mut app = lair(beast, 3.0, vec![]);
            tame(&mut app);
            set::<_, Target>(&mut app, Facing(turn));
            set::<_, Target>(&mut app, LookIntent(None));
            app.update();
            set::<_, Player>(&mut app, MoveIntent(Vec2::NEG_Y));
            for _ in 0..90 {
                app.update();
                let gap = get::<Position, Player>(&mut app)
                    .0
                    .distance(get::<Position, Target>(&mut app).0);
                assert!(gap > nearest, "{gap} facing {turn}");
            }
        }
    }
}

#[test]
fn beasts_leave_distant_people_alone_and_go_home() {
    let mut app = lair(Species::Wolf, 12.0, vec![]);
    seconds(&mut app, 3.0);
    assert_eq!(get::<Position, Hunter>(&mut app).0.z, -12.0);

    // Come close, then get away.
    set::<_, Player>(&mut app, Position(Vec3::NEG_Z * 6.0));
    seconds(&mut app, 1.0);
    assert!(get::<Hunter, Hunter>(&mut app).prey.is_some());
    set::<_, Player>(&mut app, Position(Vec3::new(0.0, 0.0, 19.0)));
    seconds(&mut app, 8.0);
    assert!(get::<Hunter, Hunter>(&mut app).prey.is_none());
    let home = get::<Revives, Hunter>(&mut app).home;
    assert!(get::<Position, Hunter>(&mut app).0.distance(home) < 1.6);
}

#[test]
fn a_hunt_uses_every_attack_and_ends_with_the_prey() {
    for (beast, attacks) in [
        (Species::Wolf, 2),
        (Species::Bull, 2),
        (Species::Bat, 2),
        (Species::Spider, 2),
        // Too short a meeting to see all four.
        (Species::Dragon, 1),
    ] {
        let mut app = lair(beast, 6.0, vec![]);
        let mut used = Vec::new();
        let mut ticks = 0;
        while get::<Health, Player>(&mut app).current > 0.0 {
            app.update();
            if let Action::Swinging { attack, .. } = get::<Action, Hunter>(&mut app)
                && !used.contains(&attack)
            {
                used.push(attack);
            }
            ticks += 1;
            assert!(ticks < 60 * 60, "still alive after a minute");
        }
        assert!(used.len() >= attacks, "{beast:?} only used {used:?}");
        seconds(&mut app, 1.0);
        assert!(get::<Hunter, Hunter>(&mut app).prey.is_none());
        println!("prey lasted {:.1} s against {beast:?}", ticks as f32 / 60.0);
    }
}

#[test]
fn ducking_goes_under_a_bat() {
    let mut app = lair(Species::Bat, 1.8, vec![]);
    tame(&mut app);
    set::<_, Player>(&mut app, DuckIntent(true));
    seconds(&mut app, 0.4);
    act::<Target>(&mut app, Move::Slash(Weapon::WING));
    seconds(&mut app, 2.0);
    assert_eq!(hits(&app).len(), 0);
}

#[test]
fn a_dragon_cannot_bite_whoever_stands_right_under_it() {
    let mut app = lair(Species::Dragon, 1.2, vec![]);
    tame(&mut app);
    act::<Target>(&mut app, Move::Slash(Weapon::SNAP));
    seconds(&mut app, 2.0);
    assert_eq!(hits(&app).len(), 0);
}

#[test]
fn wind_throws_people_back_unless_they_are_behind_a_rock() {
    let rock = Solid::block(Vec2::new(0.0, -1.5), Vec3::new(2.4, 2.3, 1.2));
    for (solids, sheltered) in [(vec![], false), (vec![rock], true)] {
        let mut app = lair(Species::Dragon, 8.0, solids);
        tame(&mut app);
        act::<Target>(&mut app, Move::Slash(Weapon::GUST));
        seconds(&mut app, 3.0);
        let place = get::<Position, Player>(&mut app).0;
        assert_eq!(hits(&app).is_empty(), sheltered);
        assert_eq!(place.z < 1.0, sheltered, "{place}");
        // It hurts little: the danger is in where it leaves you.
        assert!(get::<Health, Player>(&mut app).current > 80.0);
    }
}

#[test]
fn a_dragon_hardly_feels_a_sword_and_kills_in_two_blows() {
    let mut app = lair(Species::Dragon, 2.2, vec![]);
    tame(&mut app);
    act::<Player>(&mut app, Move::Slash(Weapon::FINISH));
    seconds(&mut app, 2.0);
    let health = get::<Health, Target>(&mut app);
    let lost = health.max - health.current;
    assert!(lost > 0.0 && lost < 10.0, "{lost}");
    for cut in Weapon::dragon()
        .attacks
        .iter()
        .flat_map(|attack| attack.cuts)
    {
        assert!(cut.force.damage >= 50.0 && cut.force.damage < 100.0);
    }
}

#[test]
fn a_flying_bat_is_reached_by_a_wave_a_leap_and_a_raised_blade() {
    for (swing, distance) in [
        (Weapon::WAVE, 6.0),
        (Weapon::LEAP, 3.0),
        (Weapon::RISING, 1.6),
    ] {
        let mut app = lair(Species::Bat, distance, vec![]);
        tame(&mut app);
        act::<Player>(&mut app, Move::Slash(swing));
        seconds(&mut app, 2.0);
        assert_eq!(hits(&app).len(), 1, "{swing} from {distance}");
    }
}

#[test]
fn beasts_stop_at_the_edge_of_a_haven() {
    let haven = Rect::new(-15.0, -4.0, 15.0, 15.0);
    for beast in [Species::Wolf, Species::Bat, Species::Dragon] {
        let level = Level {
            haven: Some(haven),
            ..Level::empty()
        };
        let mut app = lair_in(beast, 9.0, level);
        set::<_, Player>(&mut app, Position(Vec3::NEG_Z * 5.0));
        seconds(&mut app, 0.5);
        assert!(get::<Hunter, Hunter>(&mut app).prey.is_some());
        // Nothing gets in, even when it is made to try.
        set::<_, Player>(&mut app, Position(Vec3::Z * 8.0));
        seconds(&mut app, 0.5);
        assert!(get::<Hunter, Hunter>(&mut app).prey.is_none(), "{beast:?}");
        tame(&mut app);
        set::<_, Target>(&mut app, MoveIntent(Vec2::Y));
        seconds(&mut app, 4.0);
        let place = get::<Position, Target>(&mut app).0;
        assert!(place.z < -4.0, "{beast:?} got to {place}");
    }
}

#[test]
fn people_can_leave_a_haven() {
    let level = Level {
        haven: Some(Rect::new(-15.0, -4.0, 15.0, 15.0)),
        ..Level::empty()
    };
    let mut app = lair_in(Species::Wolf, 19.0, level);
    set::<_, Player>(&mut app, MoveIntent(Vec2::NEG_Y));
    seconds(&mut app, 2.0);
    assert!(get::<Position, Player>(&mut app).0.z < -5.0);
}

#[test]
fn a_dragon_opens_with_a_gust_even_if_it_has_to_turn_round_first() {
    let mut app = lair(Species::Dragon, 8.0, vec![]);
    set::<_, Hunter>(&mut app, Facing(0.0));
    for _ in 0..300 {
        app.update();
        if let Action::Swinging { attack, .. } = get::<Action, Hunter>(&mut app) {
            assert_eq!(attack, Weapon::GUST);
            return;
        }
    }
    panic!("it never attacked");
}
