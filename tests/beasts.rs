//! Fighting a qi wolf and a qi bull.

use bevy::{ecs::component::Mutable, prelude::*, time::TimeUpdateStrategy};
use bevy_rpg::sim::{
    Action, ActionIntent, Facing, Health, Hit, Hunter, Joint, Level, LookIntent, Move, MoveIntent,
    Parried, Player, Pose, Position, Revives, SIM_HZ, SimPlugin, Solid, Stagger, Weapon,
};

#[derive(Resource, Default)]
struct Log {
    hits: Vec<Hit>,
    parries: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Beast {
    Wolf,
    Bull,
}

/// The player at the origin and a beast straight ahead of them.
fn lair(beast: Beast, distance: f32, solids: Vec<Solid>) -> App {
    let place = vec![Vec3::NEG_Z * distance];
    let mut level = Level {
        solids,
        ..Level::empty()
    };
    match beast {
        Beast::Wolf => level.wolves = place,
        Beast::Bull => level.bulls = place,
    }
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

const MOVES: [(Beast, usize, f32); 4] = [
    (Beast::Wolf, Weapon::BITE, 1.7),
    (Beast::Wolf, Weapon::LUNGE, 3.6),
    (Beast::Bull, Weapon::GORE, 2.0),
    (Beast::Bull, Weapon::CHARGE, 6.0),
];

#[test]
fn each_attack_hurts_someone_who_stays_put_once() {
    for (beast, attack, distance) in MOVES {
        let mut app = lair(beast, distance, vec![]);
        tame(&mut app);
        act::<Target>(&mut app, Move::Slash(attack));
        seconds(&mut app, 3.5);
        let landed = hits(&app);
        assert_eq!(landed.len(), 1, "{attack} from {distance}: {landed:?}");
        assert_eq!(
            get::<Health, Player>(&mut app).current,
            100.0 - landed[0].damage
        );
    }
}

#[test]
fn stepping_aside_from_a_lunge_or_a_charge_avoids_it() {
    for (beast, attack, distance, wait) in [
        (Beast::Wolf, Weapon::LUNGE, 3.6, 0.65),
        (Beast::Bull, Weapon::CHARGE, 6.0, 1.0),
    ] {
        let mut app = lair(beast, distance, vec![]);
        tame(&mut app);
        act::<Target>(&mut app, Move::Slash(attack));
        seconds(&mut app, wait);
        set::<_, Player>(&mut app, MoveIntent(Vec2::X));
        seconds(&mut app, 0.5);
        set::<_, Player>(&mut app, MoveIntent(Vec2::ZERO));
        seconds(&mut app, 2.0);
        assert_eq!(hits(&app).len(), 0, "{attack}");
    }
}

#[test]
fn a_bull_is_only_stopped_by_heavy_blows() {
    let mut app = lair(Beast::Bull, 2.4, vec![]);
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
    let mut app = lair(Beast::Wolf, 1.8, vec![]);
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
        (Beast::Wolf, Weapon::BITE, 1.7, true),
        (Beast::Bull, Weapon::GORE, 2.0, true),
        (Beast::Bull, Weapon::CHARGE, 6.0, false),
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
    for beast in [Beast::Wolf, Beast::Bull] {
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
    for beast in [Beast::Wolf, Beast::Bull] {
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
    let mut app = lair(Beast::Wolf, 12.0, vec![]);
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
    for beast in [Beast::Wolf, Beast::Bull] {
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
        assert_eq!(used.len(), 2, "{used:?}");
        seconds(&mut app, 1.0);
        assert!(get::<Hunter, Hunter>(&mut app).prey.is_none());
        println!("prey lasted {:.1} s", ticks as f32 / 60.0);
    }
}
