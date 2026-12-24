//! Swinging a sword, and what it does to people.

use bevy::{prelude::*, time::TimeUpdateStrategy};
use bevy_rpg::sim::{
    Action, ActionIntent, Bystander, DuckIntent, Facing, Flying, Footing, Health, Hit, HitPause,
    Joint, Level, LookIntent, Move, MoveIntent, Parried, Part, Player, Pose, Position, Revives,
    SIM_HZ, SimPlugin, Solid, Sparring, Stagger, Stamina, Tempo, Weapon,
};

#[derive(Resource, Default)]
struct Hits(Vec<Hit>);

fn arena(bystanders: &[Vec3], solids: Vec<Solid>) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, SimPlugin))
        .insert_resource(Level {
            solids,
            bystanders: bystanders.to_vec(),
            ..Level::empty()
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

fn attack(app: &mut App, attack: usize) {
    set::<_, Player>(app, ActionIntent::new(Move::Slash(attack), 0.1));
}

/// Runs one whole swing.
fn swing(app: &mut App, index: usize) {
    attack(app, index);
    seconds(app, 2.0);
}

fn hits(app: &App) -> Vec<Hit> {
    app.world().resource::<Hits>().0.clone()
}

fn until_hit(app: &mut App) {
    for _ in 0..200 {
        if !hits(app).is_empty() {
            return;
        }
        app.update();
    }
    panic!("nothing was hit");
}

const AHEAD: Vec3 = Vec3::new(0.0, 0.0, -1.7);
const EVERY_SWING: [usize; 4] = [Weapon::RISING, Weapon::LEVEL, Weapon::FINISH, Weapon::LOW];

#[test]
fn each_cut_of_a_swing_hurts_someone_in_front_once() {
    for index in EVERY_SWING {
        let mut app = arena(&[AHEAD], vec![]);
        swing(&mut app, index);
        let cuts = Weapon::sword().attack(index).cuts;
        let landed = hits(&app);
        assert!(
            (1..=cuts.len()).contains(&landed.len()),
            "{index}: {landed:?}"
        );
        let lost: f32 = landed.iter().map(|hit| hit.damage).sum();
        let health = get::<Health, Bystander>(&mut app);
        assert_eq!(health.current, health.max - lost);
        assert_eq!(get::<Health, Player>(&mut app).current, 100.0);
    }
}

#[test]
fn nobody_is_hit_before_the_blade_moves() {
    let mut app = arena(&[AHEAD], vec![]);
    attack(&mut app, Weapon::RISING);
    seconds(&mut app, 0.28);
    assert_eq!(hits(&app).len(), 0, "hit during the wind-up");
    seconds(&mut app, 0.25);
    assert_eq!(hits(&app).len(), 1);
}

#[test]
fn blows_land_on_the_surface_of_a_body() {
    for index in EVERY_SWING {
        let mut app = arena(&[AHEAD], vec![]);
        attack(&mut app, index);
        until_hit(&mut app);
        let point = hits(&app)[0].point;
        let pose = get::<Pose, Bystander>(&mut app);
        let nearest = Joint::ALL
            .iter()
            .filter(|joint| !matches!(joint, Joint::Hilt | Joint::Tip))
            .map(|&joint| pose.at(joint, 1.0).distance(point))
            .fold(f32::MAX, f32::min);
        assert!(nearest < 0.3, "{index}: {nearest} from any joint");
    }
}

#[test]
fn people_behind_or_out_of_reach_are_safe() {
    let safe = [Vec3::new(0.0, 0.0, 1.8), Vec3::new(0.0, 0.0, -5.0)];
    for index in [Weapon::RISING, Weapon::LEVEL, Weapon::LOW] {
        let mut app = arena(&safe, vec![]);
        swing(&mut app, index);
        assert_eq!(hits(&app).len(), 0, "{index}");
    }
}

#[test]
fn one_sweep_hits_everyone_in_its_way() {
    let mut app = arena(&[AHEAD, Vec3::new(1.0, 0.0, -1.6)], vec![]);
    swing(&mut app, Weapon::LEVEL);
    assert_eq!(hits(&app).len(), 2);
}

#[test]
fn a_wall_stops_the_blade() {
    let wall = Solid::block(Vec2::new(0.0, -0.9), Vec3::new(4.0, 2.5, 0.1));
    for index in EVERY_SWING {
        let mut app = arena(&[AHEAD], vec![wall]);
        swing(&mut app, index);
        assert_eq!(hits(&app).len(), 0, "{index}");
    }
}

/// How many blows someone takes from one swing while doing something.
fn blows_taken(index: usize, distance: f32, prepare: impl Fn(&mut App)) -> usize {
    let mut app = arena(&[AHEAD.normalize() * distance], vec![]);
    attack(&mut app, index);
    prepare(&mut app);
    seconds(&mut app, 1.0);
    hits(&app).len()
}

#[test]
fn a_level_cut_passes_over_anyone_ducking() {
    let duck = |app: &mut App| set::<_, Bystander>(app, DuckIntent(true));
    for distance in [1.3, 1.5, 1.7, 1.9] {
        assert_eq!(
            blows_taken(Weapon::LEVEL, distance, |_| ()),
            1,
            "{distance}"
        );
        assert_eq!(blows_taken(Weapon::LEVEL, distance, duck), 0, "{distance}");
    }
    // Ducking is no use against a low one.
    assert_eq!(blows_taken(Weapon::LOW, 1.7, duck), 1);
}

#[test]
fn a_low_cut_passes_under_anyone_jumping() {
    let jump = |app: &mut App| {
        seconds(app, 0.2);
        set::<_, Bystander>(app, ActionIntent::new(Move::Jump, 0.1));
    };
    for distance in [1.3, 1.5, 1.7, 1.9] {
        assert_eq!(blows_taken(Weapon::LOW, distance, |_| ()), 1, "{distance}");
        assert_eq!(blows_taken(Weapon::LOW, distance, jump), 0, "{distance}");
    }
    // A jump does not clear a level one.
    assert_eq!(blows_taken(Weapon::LEVEL, 1.7, jump), 1);
}

#[test]
fn a_roll_only_helps_by_getting_out_of_the_way() {
    // Away, and it is too late to follow.
    let away = |app: &mut App| {
        seconds(app, 0.12);
        set::<_, Bystander>(app, MoveIntent(Vec2::NEG_Y));
        set::<_, Bystander>(app, ActionIntent::new(Move::Dodge, 0.1));
    };
    assert_eq!(blows_taken(Weapon::LEVEL, 1.8, away), 0);
    // Rolling into a low sweep too late is no protection.
    let into = |app: &mut App| {
        seconds(app, 0.3);
        set::<_, Bystander>(app, MoveIntent(Vec2::Y));
        set::<_, Bystander>(app, ActionIntent::new(Move::Dodge, 0.1));
    };
    assert_eq!(blows_taken(Weapon::LOW, 1.8, into), 1);
}

#[test]
fn a_jump_leaves_the_ground_and_comes_back() {
    let mut app = arena(&[], vec![]);
    set::<_, Player>(&mut app, ActionIntent::new(Move::Jump, 0.1));
    let mut highest = 0.0_f32;
    for _ in 0..60 {
        app.update();
        highest = highest.max(get::<Position, Player>(&mut app).0.y);
    }
    assert!((0.7..1.0).contains(&highest), "{highest}");
    assert!(matches!(
        get::<Footing, Player>(&mut app),
        Footing::Ground(_)
    ));
    assert!(get::<Position, Player>(&mut app).0.y.abs() < 0.02);
}

#[test]
fn a_swing_cannot_be_steered_once_the_blade_moves() {
    let mut app = arena(&[], vec![]);
    attack(&mut app, Weapon::RISING);
    seconds(&mut app, 0.32);
    set::<_, Player>(&mut app, MoveIntent(Vec2::X));
    set::<_, Player>(&mut app, LookIntent(Some(Vec2::X)));
    seconds(&mut app, 0.2);
    let end = get::<Position, Player>(&mut app).0;
    assert!(end.x.abs() < 0.01, "walked away to {end}");
    assert!(end.z < -0.6 && end.z > -1.2, "lunged to {end}");
    let facing = get::<Facing, Player>(&mut app).direction();
    assert!(facing.abs_diff_eq(Vec2::NEG_Y, 1e-2), "{facing}");

    // Its recovery can be walked out of.
    seconds(&mut app, 0.7);
    let freed = get::<Position, Player>(&mut app).0;
    assert!(freed.x > 0.5, "still stuck at {freed}");
}

#[test]
fn attacking_repeatedly_runs_through_the_combo() {
    let mut app = arena(&[], vec![]);
    let mut seen = Vec::new();
    for _ in 0..(3.5 * SIM_HZ) as u32 {
        set::<_, Player>(&mut app, ActionIntent::new(Move::Attack, 0.1));
        app.update();
        if let Action::Swinging { attack, .. } = get::<Action, Player>(&mut app)
            && seen.last() != Some(&attack)
        {
            seen.push(attack);
        }
    }
    assert_eq!(
        seen[..5],
        [
            Weapon::LIGHT_1,
            Weapon::LIGHT_2,
            Weapon::LIGHT_3,
            Weapon::LIGHT_4,
            Weapon::LIGHT_1
        ]
    );
}

#[test]
fn attacking_from_a_duck_sweeps_low() {
    let mut app = arena(&[], vec![]);
    set::<_, Player>(&mut app, DuckIntent(true));
    seconds(&mut app, 0.3);
    set::<_, Player>(&mut app, ActionIntent::new(Move::Attack, 0.1));
    app.update();
    let Action::Swinging { attack, .. } = get::<Action, Player>(&mut app) else {
        panic!("no swing");
    };
    assert_eq!(attack, Weapon::LOW);
}

#[test]
fn a_tired_arm_cannot_swing_until_rested() {
    let cost = Weapon::sword().attack(Weapon::RISING).stamina;
    let mut app = arena(&[], vec![]);
    let tired = Stamina {
        current: cost - 1.0,
        ..default()
    };
    set::<_, Player>(&mut app, tired);
    attack(&mut app, Weapon::RISING);
    seconds(&mut app, 0.3);
    assert_eq!(get::<Action, Player>(&mut app), Action::Free);

    seconds(&mut app, 4.0);
    let rested = get::<Stamina, Player>(&mut app);
    assert_eq!(rested.current, rested.max);
    attack(&mut app, Weapon::RISING);
    app.update();
    let spent = rested.max - get::<Stamina, Player>(&mut app).current;
    assert_eq!(spent, cost);
}

/// Someone armed and still in front of the player, who does only as told.
fn duel() -> App {
    let mut app = arena(&[AHEAD], vec![]);
    let world = app.world_mut();
    let other = world
        .query_filtered::<Entity, With<Bystander>>()
        .single(world)
        .unwrap();
    world.entity_mut(other).insert(Weapon::sword());
    app
}

/// The other swings and the player answers so many seconds later.
fn answer(app: &mut App, wanted: Move, delay: f32) {
    set::<_, Bystander>(app, ActionIntent::new(Move::Slash(Weapon::LEVEL), 0.1));
    seconds(app, delay);
    set::<_, Player>(app, ActionIntent::new(wanted, 0.05));
}

#[test]
fn being_hit_interrupts_a_swing_and_drives_you_back() {
    let mut app = duel();
    let before = get::<Position, Bystander>(&mut app).0;
    attack(&mut app, Weapon::RISING);
    seconds(&mut app, 0.3);
    set::<_, Bystander>(&mut app, ActionIntent::new(Move::Attack, 0.1));
    seconds(&mut app, 0.35);
    assert!(matches!(
        get::<Action, Bystander>(&mut app),
        Action::Staggered { .. }
    ));
    seconds(&mut app, 1.0);
    assert_eq!(get::<Health, Player>(&mut app).current, 100.0);
    let pushed = before.z - get::<Position, Bystander>(&mut app).0.z;
    assert!((0.1..1.0).contains(&pushed), "{pushed}");
}

#[test]
fn a_well_timed_parry_costs_the_attacker_their_balance() {
    #[derive(Resource, Default)]
    struct Count(usize);
    let mut app = duel();
    app.init_resource::<Count>().add_systems(
        Update,
        |mut new: MessageReader<Parried>, mut count: ResMut<Count>| count.0 += new.read().count(),
    );
    answer(&mut app, Move::Parry, 0.22);
    seconds(&mut app, 0.35);
    assert_eq!(hits(&app).len(), 0);
    assert_eq!(app.world().resource::<Count>().0, 1);
    assert_eq!(get::<Health, Player>(&mut app).current, 100.0);
    assert_eq!(get::<Stamina, Player>(&mut app).current, 100.0);
    assert!(matches!(
        get::<Action, Bystander>(&mut app),
        Action::Staggered {
            cause: Stagger::Parried,
            ..
        }
    ));

    // Long enough off balance to be punished.
    attack(&mut app, Weapon::RISING);
    seconds(&mut app, 0.7);
    assert_eq!(hits(&app).len(), 1);
}

#[test]
fn a_parry_too_early_or_facing_away_fails() {
    let mut early = duel();
    answer(&mut early, Move::Parry, 0.0);
    seconds(&mut early, 0.8);
    assert_eq!(hits(&early).len(), 1, "too early");

    let mut away = duel();
    set::<_, Player>(&mut away, LookIntent(Some(Vec2::Y)));
    seconds(&mut away, 0.5);
    answer(&mut away, Move::Parry, 0.22);
    seconds(&mut away, 0.6);
    assert_eq!(hits(&away).len(), 1, "facing away");
}

#[test]
fn a_roll_goes_where_you_steer_and_then_ends() {
    let mut app = arena(&[], vec![]);
    set::<_, Player>(&mut app, MoveIntent(Vec2::X));
    set::<_, Player>(&mut app, ActionIntent::new(Move::Dodge, 0.1));
    app.update();
    set::<_, Player>(&mut app, MoveIntent(Vec2::ZERO));
    seconds(&mut app, 1.0);
    let end = get::<Position, Player>(&mut app).0;
    assert!((3.2..4.5).contains(&end.x) && end.z.abs() < 0.05, "{end}");
    assert_eq!(get::<Action, Player>(&mut app), Action::Free);

    // Without steering it backs away from where you look.
    set::<_, Player>(&mut app, ActionIntent::new(Move::Dodge, 0.1));
    seconds(&mut app, 1.0);
    let back = get::<Position, Player>(&mut app).0 - end;
    assert!(back.z > 3.0 && back.x.abs() < 0.05, "{back}");
}

#[test]
fn techniques_cannot_be_abandoned_but_their_recovery_can() {
    let mut app = arena(&[], vec![]);
    attack(&mut app, Weapon::LOTUS);
    seconds(&mut app, 0.2);
    set::<_, Player>(&mut app, ActionIntent::new(Move::Dodge, 1.9));
    seconds(&mut app, 0.7);
    assert!(matches!(
        get::<Action, Player>(&mut app),
        Action::Swinging { .. }
    ));
    seconds(&mut app, 0.5);
    assert!(matches!(
        get::<Action, Player>(&mut app),
        Action::Dodging { .. }
    ));
}

#[test]
fn a_slower_fighter_takes_longer_to_land_the_same_blow() {
    let landed = |tempo| {
        let mut app = arena(&[AHEAD], vec![]);
        set::<_, Player>(&mut app, Tempo(tempo));
        attack(&mut app, Weapon::RISING);
        let mut ticks = 0;
        while hits(&app).is_empty() && ticks < 200 {
            app.update();
            ticks += 1;
        }
        ticks as f32
    };
    let ratio = landed(0.5) / landed(1.0);
    assert!((1.8..2.2).contains(&ratio), "{ratio}");
}

#[test]
fn enough_blows_kill_then_the_partner_gets_back_up() {
    let mut app = arena(&[AHEAD], vec![]);
    let mut tries = 0;
    while !matches!(get::<Action, Bystander>(&mut app), Action::Dead { .. }) {
        // Keep in range, since each blow drives them back.
        let there = get::<Position, Bystander>(&mut app).0;
        set::<_, Player>(&mut app, Position(there - AHEAD));
        set::<_, Player>(&mut app, Stamina::default());
        attack(&mut app, Weapon::RISING);
        seconds(&mut app, 1.0);
        tries += 1;
        assert!(tries < 8, "never died");
    }
    // From this close the blade isn't at its fastest.
    assert!((5..=6).contains(&hits(&app).len()), "{tries}");

    // The dead don't block the way.
    seconds(&mut app, 1.0);
    let start = get::<Position, Player>(&mut app).0;
    set::<_, Player>(&mut app, MoveIntent(Vec2::NEG_Y));
    seconds(&mut app, 0.8);
    let end = get::<Position, Player>(&mut app).0;
    assert!(start.z - end.z > 3.0, "{start} to {end}");

    let wait = get::<Revives, Bystander>(&mut app).after;
    seconds(&mut app, wait);
    assert_eq!(get::<Action, Bystander>(&mut app), Action::Free);
    assert_eq!(get::<Health, Bystander>(&mut app).current, 100.0);
}

#[test]
fn both_sides_freeze_for_a_moment_on_impact() {
    let mut app = arena(&[AHEAD], vec![]);
    attack(&mut app, Weapon::RISING);
    until_hit(&mut app);
    let there = get::<Position, Bystander>(&mut app);
    let elapsed = |app: &mut App| match get::<Action, Player>(app) {
        Action::Swinging { elapsed, .. } => elapsed,
        _ => panic!("stopped swinging"),
    };
    let before = elapsed(&mut app);
    seconds(&mut app, 0.05);
    assert_eq!(elapsed(&mut app), before);
    assert_eq!(get::<Position, Bystander>(&mut app), there);
}

fn sparring() -> App {
    let mut app = arena(&[], vec![]);
    app.world_mut().spawn((
        Sparring::default(),
        Weapon::sword(),
        Tempo(0.7),
        Position(AHEAD),
    ));
    app
}

#[test]
fn a_training_partner_only_fights_once_struck() {
    let mut app = sparring();
    seconds(&mut app, 5.0);
    assert_eq!(hits(&app).len(), 0, "started it");

    swing(&mut app, Weapon::RISING);
    assert_eq!(hits(&app).len(), 1);
    // Move off, so that they have to follow.
    set::<_, Player>(&mut app, Position(Vec3::new(3.0, 0.0, 2.0)));
    seconds(&mut app, 8.0);
    assert!(get::<Health, Player>(&mut app).current < 100.0);
}

#[test]
fn a_training_partner_stops_when_the_other_falls_or_leaves() {
    let mut app = sparring();
    swing(&mut app, Weapon::RISING);
    set::<_, Player>(&mut app, Position(Vec3::new(11.0, 0.0, 11.0)));
    seconds(&mut app, 0.1);
    assert_eq!(get::<Sparring, Sparring>(&mut app).opponent, None);

    let mut app = sparring();
    swing(&mut app, Weapon::RISING);
    for _ in 0..(40.0 * SIM_HZ) as u32 {
        app.update();
        if matches!(get::<Action, Player>(&mut app), Action::Dead { .. }) {
            break;
        }
    }
    seconds(&mut app, 0.1);
    assert!(matches!(
        get::<Action, Player>(&mut app),
        Action::Dead { .. }
    ));
    assert_eq!(get::<Sparring, Sparring>(&mut app).opponent, None);
}

#[test]
fn a_blow_knows_what_it_struck() {
    let mut app = arena(&[AHEAD], vec![]);
    swing(&mut app, Weapon::LOW);
    assert_eq!(hits(&app)[0].part, Part::Leg);
    let mut app = arena(&[AHEAD], vec![]);
    swing(&mut app, Weapon::LEVEL);
    assert_ne!(hits(&app)[0].part, Part::Leg);
}

#[test]
fn heavier_blows_hang_longer_and_throw_further() {
    // The finisher's first cut is light and its second heavy.
    let mut app = arena(&[AHEAD], vec![]);
    let head = |app: &mut App| get::<Pose, Bystander>(app).at(Joint::Head, 1.0);
    let feet = |app: &mut App| get::<Position, Bystander>(app).0;
    let mut felt = Vec::new();
    attack(&mut app, Weapon::FINISH);
    for blow in 1..=2 {
        for _ in 0..120 {
            if hits(&app).len() == blow {
                break;
            }
            app.update();
        }
        let hit = hits(&app)[blow - 1];
        let (start, mut frozen) = (feet(&mut app), 0);
        let mut leaned = 0.0_f32;
        for _ in 0..24 {
            app.update();
            frozen += u32::from(get::<HitPause, Player>(&mut app).frozen());
            let lean = (head(&mut app) - feet(&mut app)).xz().length();
            leaned = leaned.max(lean);
        }
        felt.push((hit.weight, frozen, leaned, start.distance(feet(&mut app))));
    }
    let (light, heavy) = (felt[0], felt[1]);
    assert!(light.0 < heavy.0, "weight {felt:?}");
    assert!(light.1 < heavy.1, "freeze {felt:?}");
    assert!(light.3 * 1.5 < heavy.3, "pushed {felt:?}");
    assert!((0.2..1.0).contains(&heavy.2), "lean {felt:?}");
}

#[test]
fn a_whole_combo_can_land_on_someone_standing_still() {
    let mut app = arena(&[AHEAD], vec![]);
    for _ in 0..(3.0 * SIM_HZ) as u32 {
        set::<_, Player>(&mut app, ActionIntent::new(Move::Attack, 0.1));
        app.update();
    }
    let cuts: Vec<_> = hits(&app).iter().map(|hit| hit.damage).collect();
    assert!(cuts.len() >= 4, "{cuts:?}");
    // Only the last one is this hard, however fast the others are.
    let last = cuts.iter().any(|damage| *damage > 24.0);
    assert!(last, "the last one missed: {cuts:?}");
}

#[test]
fn someone_knocked_down_can_roll_clear_and_is_not_held_down() {
    let knocked = Action::Staggered {
        cause: Stagger::Knocked,
        elapsed: 0.0,
        push: Vec2::ZERO,
    };
    let mut app = arena(&[AHEAD], vec![]);
    set::<_, Bystander>(&mut app, knocked.clone());
    seconds(&mut app, 0.3);
    set::<_, Bystander>(&mut app, ActionIntent::new(Move::Dodge, 0.6));
    seconds(&mut app, 0.2);
    assert!(matches!(
        get::<Action, Bystander>(&mut app),
        Action::Staggered { .. }
    ));
    seconds(&mut app, 0.25);
    assert!(matches!(
        get::<Action, Bystander>(&mut app),
        Action::Dodging { .. }
    ));

    // A light blow hurts, but they still get up on time.
    let mut app = arena(&[AHEAD], vec![]);
    set::<_, Bystander>(&mut app, knocked);
    seconds(&mut app, 0.4);
    attack(&mut app, Weapon::LOW);
    seconds(&mut app, 1.4);
    assert_eq!(hits(&app).len(), 1);
    assert_eq!(get::<Action, Bystander>(&mut app), Action::Free);
}

#[test]
fn a_stab_dash_covers_ground_and_hits_at_the_end_of_it() {
    // Out of reach of an ordinary swing.
    let far = Vec3::NEG_Z * 4.2;
    assert_eq!(blows_taken(Weapon::RISING, 4.2, |_| ()), 0);
    let mut app = arena(&[far], vec![]);
    swing(&mut app, Weapon::STAB);
    assert_eq!(hits(&app).len(), 1);

    let mut app = arena(&[], vec![]);
    swing(&mut app, Weapon::STAB);
    let end = get::<Position, Player>(&mut app).0;
    assert!((2.8..3.8).contains(&-end.z), "{end}");
}

#[test]
fn a_stab_is_dodged_by_stepping_aside() {
    let aside = |app: &mut App| {
        set::<_, Bystander>(app, MoveIntent(Vec2::X));
    };
    assert_eq!(blows_taken(Weapon::STAB, 3.6, aside), 0);
}

#[test]
fn a_leap_clears_a_low_cut_and_comes_down_heavily() {
    let mut app = arena(&[Vec3::NEG_Z * 4.0], vec![]);
    attack(&mut app, Weapon::LEAP);
    let mut highest = 0.0_f32;
    for _ in 0..120 {
        app.update();
        let pose = get::<Pose, Player>(&mut app);
        let feet = pose.at(Joint::ToeL, 1.0).y.min(pose.at(Joint::ToeR, 1.0).y);
        highest = highest.max(feet);
    }
    assert!(highest > 0.5, "{highest}");
    assert_eq!(hits(&app).len(), 1);
    assert_eq!(hits(&app)[0].weight, 1.0);
}

#[test]
fn a_sword_wave_flies_until_it_meets_a_wall() {
    let far = Vec3::NEG_Z * 7.0;
    let mut app = arena(&[far], vec![]);
    swing(&mut app, Weapon::WAVE);
    assert_eq!(hits(&app).len(), 1);

    let wall = Solid::block(Vec2::new(0.0, -4.0), Vec3::new(4.0, 2.8, 0.2));
    let mut app = arena(&[far], vec![wall]);
    swing(&mut app, Weapon::WAVE);
    assert_eq!(hits(&app).len(), 0);

    // It ends somewhere.
    let mut app = arena(&[Vec3::NEG_Z * 12.0], vec![]);
    swing(&mut app, Weapon::WAVE);
    assert_eq!(hits(&app).len(), 0);
    let world = app.world_mut();
    assert_eq!(world.query::<&Flying>().iter(world).count(), 0);
}

#[test]
fn a_sword_wave_misses_whoever_steps_aside() {
    let aside = |app: &mut App| {
        set::<_, Bystander>(app, MoveIntent(Vec2::X));
    };
    assert_eq!(blows_taken(Weapon::WAVE, 7.0, |_| ()), 1);
    assert_eq!(blows_taken(Weapon::WAVE, 7.0, aside), 0);
}
