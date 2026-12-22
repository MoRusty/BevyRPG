//! Bars for health and stamina: the player's in the corner, and one over
//! anyone else who has been hurt.

use bevy::prelude::*;

use crate::sim::{Action, Body, Health, Player, Position, Stamina};

const HEALTH: Color = Color::srgb(0.78, 0.18, 0.16);
const STAMINA: Color = Color::srgb(0.35, 0.68, 0.32);
const BACKING: Color = Color::srgba(0.03, 0.03, 0.05, 0.75);

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(give_bar)
            .add_systems(Startup, (spawn_player_bars, spawn_move_list))
            .add_systems(Update, (fill_player_bars, place_bars));
    }
}

#[derive(Component, Clone, Copy)]
enum Gauge {
    Health,
    Stamina,
}

/// Floats over this character.
#[derive(Component)]
struct BarOver(Entity);

/// The coloured part of a floating bar.
#[derive(Component)]
struct Fill;

fn bar(width: f32, height: f32) -> impl Bundle {
    (
        Node {
            width: Val::Px(width),
            height: Val::Px(height),
            padding: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BackgroundColor(BACKING),
    )
}

fn fill(color: Color) -> impl Bundle {
    (
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        BackgroundColor(color),
    )
}

fn spawn_player_bars(mut commands: Commands) {
    commands.spawn((
        Name::new("Player bars"),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(24.0),
            bottom: Val::Px(24.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(6.0),
            ..default()
        },
        children![
            (bar(280.0, 18.0), children![(Gauge::Health, fill(HEALTH))]),
            (bar(220.0, 12.0), children![(Gauge::Stamina, fill(STAMINA))]),
        ],
    ));
}

/// Which keys do what, as long as there is no menu to look it up in.
fn spawn_move_list(mut commands: Commands) {
    commands.spawn((
        Name::new("Move list"),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(24.0),
            bottom: Val::Px(24.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(BACKING),
        children![(
            Text::new(
                "R  Stab dash\nF  Leaping slash\nC  Sword wave\n\
                 Left / right mouse  Slash / parry\n\
                 Shift / Space / Ctrl  Roll / jump / duck",
            ),
            TextFont {
                font_size: FontSize::Px(13.0),
                ..default()
            },
            TextColor(Color::srgba(1.0, 1.0, 1.0, 0.75)),
        )],
    ));
}

fn fill_player_bars(
    player: Single<(&Health, &Stamina), With<Player>>,
    mut gauges: Query<(&Gauge, &mut Node)>,
) {
    let (health, stamina) = *player;
    for (gauge, mut node) in &mut gauges {
        let full = match gauge {
            Gauge::Health => health.current / health.max,
            Gauge::Stamina => stamina.current / stamina.max,
        };
        node.width = Val::Percent(full * 100.0);
    }
}

fn give_bar(added: On<Add<Health>>, players: Query<(), With<Player>>, mut commands: Commands) {
    let character = added.event().entity;
    if players.contains(character) {
        return;
    }
    commands.spawn((
        BarOver(character),
        Node {
            position_type: PositionType::Absolute,
            width: Val::Px(70.0),
            height: Val::Px(9.0),
            padding: UiRect::all(Val::Px(2.0)),
            ..default()
        },
        BackgroundColor(BACKING),
        Visibility::Hidden,
        children![(Fill, fill(HEALTH))],
    ));
}

fn place_bars(
    camera: Single<(&Camera, &GlobalTransform)>,
    characters: Query<(&Position, &Body, &Health, &Action)>,
    mut bars: Query<(&BarOver, &mut Node, &mut Visibility, &Children), Without<Fill>>,
    mut fills: Query<&mut Node, With<Fill>>,
) {
    let (camera, camera_transform) = *camera;
    for (over, mut node, mut visibility, children) in &mut bars {
        let spot = characters
            .get(over.0)
            .ok()
            .filter(|(_, _, health, action)| {
                health.current < health.max && !matches!(action, Action::Dead { .. })
            })
            .and_then(|(position, body, health, _)| {
                let above = position.0 + Vec3::Y * (body.height + 0.25);
                let spot = camera.world_to_viewport(camera_transform, above).ok()?;
                Some((spot, health.current / health.max))
            });
        let Some((spot, full)) = spot else {
            *visibility = Visibility::Hidden;
            continue;
        };
        *visibility = Visibility::Inherited;
        node.left = Val::Px(spot.x - 35.0);
        node.top = Val::Px(spot.y);
        for &child in children {
            if let Ok(mut fill) = fills.get_mut(child) {
                fill.width = Val::Percent(full * 100.0);
            }
        }
    }
}
