//! Bodies with weight: feet that grip the ground through a combo, and blades
//! that hit as hard as they are fast.

use bevy::{prelude::*, time::TimeUpdateStrategy};
use bevy_rpg::sim::{
    ActionIntent, Hit, Joint, Level, Loaded, LookIntent, Move, MoveIntent, Player, Pose, SimPlugin,
    Weapon,
};

#[derive(Resource, Default)]
struct Hits(Vec<Hit>);

fn arena(bystanders: &[Vec3]) -> (App, Entity) {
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
    let world = app.world_mut();
    let mut players = world.query_filtered::<Entity, With<Player>>();
    let player = players.single(world).unwrap();
    give(&mut app, player, LookIntent(Some(Vec2::NEG_Y)));
    ticks(&mut app, 20);
    (app, player)
}

fn give<C: Component<Mutability = bevy::ecs::component::Mutable>>(
    app: &mut App,
    who: Entity,
    what: C,
) {
    *app.world_mut().get_mut::<C>(who).unwrap() = what;
}

fn ticks(app: &mut App, ticks: u32) {
    for _ in 0..ticks {
        app.update();
    }
}

/// The first blow of a swing at someone so many metres ahead.
fn blow(attack: usize, away: f32, running: bool) -> Hit {
    let (mut app, player) = arena(&[Vec3::new(0.0, 0.0, -away)]);
    if running {
        give(&mut app, player, MoveIntent(Vec2::NEG_Y));
    }
    give(
        &mut app,
        player,
        ActionIntent::new(Move::Slash(attack), 0.2),
    );
    ticks(&mut app, 60);
    let hits = &app.world().resource::<Hits>().0;
    *hits.first().expect("someone in reach is hit")
}

#[test]
fn feet_on_the_ground_stay_where_they_are() {
    let (l, h) = (Move::Attack, Move::Heavy);
    for strikes in [[l, l, l, l], [h, h, h, l], [l, h, l, h], [l, l, h, h]] {
        let (mut app, player) = arena(&[]);
        let mut slid = [0.0_f32; 2];
        let mut left = strikes.iter();
        for _ in 0..240 {
            let mut loaded = app.world_mut().get_mut::<Loaded>(player).unwrap();
            if loaded.strikes().is_empty()
                && let Some(&strike) = left.next()
            {
                loaded.push(strike);
            }
            app.update();
            let pose = app.world().get::<Pose>(player).unwrap();
            for (slid, toe) in slid.iter_mut().zip([Joint::ToeL, Joint::ToeR]) {
                let (before, now) = (pose.at(toe, 0.0), pose.at(toe, 1.0));
                if before.y.max(now.y) < 0.045 {
                    *slid += before.xz().distance(now.xz());
                }
            }
        }
        // Without a grip on the ground this is about a metre each.
        assert!(slid.iter().all(|slid| *slid < 0.15), "{strikes:?} {slid:?}");
    }
}

#[test]
fn legs_never_stretch() {
    let (mut app, player) = arena(&[]);
    let legs = [
        [Joint::ThighL, Joint::KneeL, Joint::FootL],
        [Joint::ThighR, Joint::KneeR, Joint::FootR],
    ];
    let lengths = |app: &App| {
        let pose = app.world().get::<Pose>(player).unwrap();
        legs.map(|leg| {
            let [thigh, knee, foot] = leg.map(|joint| pose.at(joint, 1.0));
            thigh.distance(knee) + knee.distance(foot)
        })
    };
    let still = lengths(&app);
    for attack in [Weapon::LIGHT_4, Weapon::STAB, Weapon::WHIRL] {
        give(
            &mut app,
            player,
            ActionIntent::new(Move::Slash(attack), 0.2),
        );
        for _ in 0..100 {
            app.update();
            for (now, still) in lengths(&app).iter().zip(still) {
                assert!(now - still < 0.02, "{attack}: {now} {still}");
            }
        }
    }
}

#[test]
fn the_fast_end_of_a_blade_hits_harder() {
    for attack in [Weapon::LIGHT_1, Weapon::HEAVY_1, Weapon::CLEAVE] {
        let (near, far) = (blow(attack, 0.8, false), blow(attack, 2.1, false));
        assert!(near.swiftness < 0.95, "{attack} {}", near.swiftness);
        assert!(far.swiftness > 1.05, "{attack} {}", far.swiftness);
        assert!(far.damage > near.damage * 1.2 && far.weight >= near.weight);
    }
}

#[test]
fn a_thrust_and_an_execution_are_as_hard_from_anywhere() {
    for attack in [Weapon::STAB, Weapon::EXECUTION] {
        for away in [0.8, 1.8] {
            assert_eq!(blow(attack, away, false).swiftness, 1.0);
        }
    }
}

#[test]
fn running_into_a_cut_puts_more_behind_it() {
    let (standing, running) = (
        blow(Weapon::HEAVY_1, 1.9, false),
        blow(Weapon::HEAVY_1, 2.6, true),
    );
    assert!(running.swiftness > standing.swiftness * 0.95);
    assert!(running.damage > 32.0, "{}", running.damage);
}
