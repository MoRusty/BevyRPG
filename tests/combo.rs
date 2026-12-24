//! Swings that are lined up: which one follows which, how well they join, and
//! what scatters them.

use bevy::{prelude::*, time::TimeUpdateStrategy};
use bevy_rpg::sim::{
    Action, ActionIntent, Health, Hit, Joint, Level, Library, Loaded, LookIntent, Move, MoveIntent,
    Player, SimPlugin, Species, Weapon,
};

const L: Move = Move::Attack;
const H: Move = Move::Heavy;

#[derive(Resource, Default)]
struct Hits(Vec<Hit>);

fn arena(bystanders: &[Vec3]) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, SimPlugin))
        .insert_resource(Level {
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
    ticks(&mut app, 5);
    *player::<LookIntent>(&mut app) = LookIntent(Some(Vec2::NEG_Y));
    app
}

fn player<C: Component<Mutability = bevy::ecs::component::Mutable>>(app: &mut App) -> Mut<'_, C> {
    let world = app.world_mut();
    let mut query = world.query_filtered::<&mut C, With<Player>>();
    query.single_mut(world).unwrap()
}

fn ticks(app: &mut App, ticks: u32) {
    for _ in 0..ticks {
        app.update();
    }
}

fn swinging(app: &mut App) -> Option<(usize, f32)> {
    match *player::<Action>(app) {
        Action::Swinging {
            attack, elapsed, ..
        } => Some((attack, elapsed)),
        _ => None,
    }
}

/// Keeps the load topped up with these, and returns the swings that come of it
/// and the tick at which each began.
fn perform(app: &mut App, strikes: &[Move]) -> Vec<(usize, u32)> {
    let (mut seen, mut before, mut pressed) = (Vec::new(), None::<(usize, f32)>, 0);
    for tick in 0..600 {
        while pressed < strikes.len() && player::<Loaded>(app).strikes().len() < Loaded::MOST {
            player::<Loaded>(app).push(strikes[pressed]);
            pressed += 1;
        }
        app.update();
        let now = swinging(app);
        if let Some((attack, elapsed)) = now
            && before.is_none_or(|(was, at)| was != attack || elapsed < at)
        {
            seen.push((attack, tick));
        }
        before = now;
    }
    seen
}

#[test]
fn the_order_of_the_load_decides_the_swings() {
    use Weapon as W;
    for (strikes, swings) in [
        (
            vec![L, L, L, L, L],
            vec![W::LIGHT_1, W::LIGHT_2, W::LIGHT_3, W::LIGHT_4, W::LIGHT_1],
        ),
        (vec![H, H, H], vec![W::HEAVY_1, W::HEAVY_2, W::HEAVY_3]),
        (vec![L, H], vec![W::LIGHT_1, W::LAUNCHER]),
        (vec![L, L, H], vec![W::LIGHT_1, W::LIGHT_2, W::CLEAVE]),
        (
            vec![L, L, L, H],
            vec![W::LIGHT_1, W::LIGHT_2, W::LIGHT_3, W::WHIRL],
        ),
        (vec![H, L, L], vec![W::HEAVY_1, W::LIGHT_2, W::LIGHT_3]),
    ] {
        let mut app = arena(&[]);
        let seen: Vec<_> = perform(&mut app, &strikes)
            .iter()
            .map(|swing| swing.0)
            .collect();
        assert_eq!(seen, swings, "{strikes:?}");
    }
}

#[test]
fn the_first_press_cuts_at_once_and_no_more_than_three_wait() {
    let mut app = arena(&[]);
    player::<Loaded>(&mut app).push(L);
    ticks(&mut app, 1);
    assert_eq!(
        swinging(&mut app).map(|swing| swing.0),
        Some(Weapon::LIGHT_1)
    );
    assert!(player::<Loaded>(&mut app).strikes().is_empty());
    for strike in [L, H, L, H, H] {
        player::<Loaded>(&mut app).push(strike);
    }
    assert_eq!(player::<Loaded>(&mut app).strikes(), [L, H, L]);
}

#[test]
fn every_swing_begins_about_where_the_one_before_it_leaves_the_blade() {
    let app = arena(&[]);
    let moves = app.world().resource::<Library>().of(Species::Human);
    let sword = Weapon::sword();
    let mut worst = (0.0, String::new());
    for index in Weapon::LIGHT_1..=Weapon::RUN_CUT {
        let attack = sword.attack(index);
        for next in attack.then {
            let next = sword.attack(next);
            let left = moves.joints(attack.clip, attack.chain_at);
            let met = moves.joints(next.clip, next.lead_in);
            for joint in [
                Joint::Tip,
                Joint::HandR,
                Joint::Head,
                Joint::FootL,
                Joint::FootR,
            ] {
                let gap = left[joint as usize].distance(met[joint as usize]);
                if gap > worst.0 {
                    worst = (
                        gap,
                        format!("{:?} to {:?}, {joint:?}", attack.clip, next.clip),
                    );
                }
            }
        }
    }
    println!("widest gap {worst:?}");
    assert!(worst.0 < 0.4, "{worst:?}");
}

#[test]
fn getting_hurt_scatters_the_load() {
    let mut app = arena(&[]);
    player::<Loaded>(&mut app).push(L);
    ticks(&mut app, 5);
    player::<Loaded>(&mut app).push(H);
    *player::<Action>(&mut app) = Action::Staggered {
        cause: bevy_rpg::sim::Stagger::Chest,
        elapsed: 0.0,
        push: Vec2::ZERO,
    };
    ticks(&mut app, 2);
    assert!(player::<Loaded>(&mut app).strikes().is_empty());
}

#[test]
fn a_load_does_not_wait_for_ever() {
    let mut app = arena(&[]);
    player::<bevy_rpg::sim::Stamina>(&mut app).current = 0.0;
    player::<bevy_rpg::sim::Stamina>(&mut app).regain = 0.0;
    player::<Loaded>(&mut app).push(H);
    ticks(&mut app, 40);
    assert!(player::<Loaded>(&mut app).strikes().is_empty());
}

#[test]
fn a_dodge_goes_ahead_of_whatever_is_lined_up() {
    std::thread::scope(|threads| {
        for share in 0..4 {
            threads.spawn(move || (share * 4..share * 4 + 4).for_each(dodge_out_of));
        }
    });
}

/// Steps out of these four, repeated, at every ninth moment.
fn dodge_out_of(order: usize) {
    let strikes = [0, 1, 2, 3].map(|bit| if order >> bit & 1 == 1 { H } else { L });
    for pressed in (0..200).step_by(9) {
        let mut app = arena(&[]);
        player::<bevy_rpg::sim::Stamina>(&mut app).max = 9000.0;
        player::<bevy_rpg::sim::Stamina>(&mut app).current = 9000.0;
        let mut left = strikes.iter().copied().cycle();
        for _ in 0..pressed {
            while player::<Loaded>(&mut app).strikes().len() < 2 {
                let strike = left.next().unwrap_or(L);
                player::<Loaded>(&mut app).push(strike);
            }
            app.update();
        }
        let during = swinging(&mut app);
        *player::<ActionIntent>(&mut app) = ActionIntent::new(Move::Step, 0.6);
        let mut waited = 0;
        while !matches!(*player::<Action>(&mut app), Action::Stepping { .. }) {
            app.update();
            waited += 1;
            // Only a leap is a promise.
            let most = if during.is_some_and(|swing| swing.0 == Weapon::HEAVY_3) {
                32
            } else {
                20
            };
            assert!(waited < most, "{strikes:?} at {pressed}, in {during:?}");
        }
    }
}

#[test]
fn every_combo_lands_until_it_throws_its_victim_back() {
    for order in 0..16 {
        let strikes = [0, 1, 2, 3].map(|bit| if order >> bit & 1 == 1 { H } else { L });
        let mut app = arena(&[Vec3::new(0.0, 0.0, -1.7)]);
        // Someone who takes it all without falling, and an arm that never tires.
        let world = app.world_mut();
        for mut health in world.query::<&mut Health>().iter_mut(world) {
            (health.current, health.max) = (9000.0, 9000.0);
        }
        player::<bevy_rpg::sim::Stamina>(&mut app).regain = 900.0;
        player::<bevy_rpg::sim::Stamina>(&mut app).rest = 0.0;
        let swings = perform(&mut app, &strikes);
        let sword = Weapon::sword();
        let throws = |swing: &(usize, u32)| {
            let cuts = sword.attack(swing.0).cuts;
            cuts.iter().any(|cut| cut.force.heavy)
        };
        let due = swings
            .iter()
            .position(throws)
            .map_or(swings.len(), |last| last + 1);
        let hits = app.world().resource::<Hits>().0.len();
        assert!(hits >= due, "{strikes:?}: {hits} of {swings:?}");
    }
}

#[test]
fn a_combo_begun_at_a_run_begins_with_a_bound() {
    let mut app = arena(&[]);
    player::<MoveIntent>(&mut app).0 = Vec2::NEG_Y;
    ticks(&mut app, 40);
    player::<Loaded>(&mut app).push(L);
    ticks(&mut app, 2);
    assert_eq!(
        swinging(&mut app).map(|swing| swing.0),
        Some(Weapon::RUN_CUT)
    );
}

#[test]
fn combos_keep_a_quick_beat() {
    for (strikes, most) in [(vec![L; 8], 45), (vec![H; 4], 82)] {
        let mut app = arena(&[]);
        player::<bevy_rpg::sim::Stamina>(&mut app).max = 900.0;
        player::<bevy_rpg::sim::Stamina>(&mut app).current = 900.0;
        let swings = perform(&mut app, &strikes);
        println!("{swings:?}");
        for pair in swings.windows(2) {
            assert!(pair[1].1 - pair[0].1 < most, "{swings:?}");
        }
    }
}
