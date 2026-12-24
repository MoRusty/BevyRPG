//! What the player has left: health, stamina, posture and qi in the corner,
//! what each technique costs, and bars over anyone else who has been hurt or
//! shaken.

use bevy::prelude::*;

use crate::sim::{
    Action, Body, Evasion, Health, Loaded, Move, Opening, Player, Position, Posture, Qi, Stagger,
    Stamina, Weapon,
};

const HEALTH: Color = Color::srgb(0.72, 0.13, 0.12);
const STAMINA: Color = Color::srgb(0.36, 0.60, 0.34);
const POSTURE: Color = Color::srgb(0.95, 0.68, 0.20);
const QI: Color = Color::srgb(0.35, 0.92, 0.85);
const BACKING: Color = Color::srgba(0.02, 0.02, 0.04, 0.72);
const INK: Color = Color::srgba(0.95, 0.93, 0.86, 0.9);

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_observer(give_bar)
            .add_systems(
                Startup,
                (
                    spawn_player_bars,
                    spawn_techniques,
                    spawn_move_list,
                    spawn_prompt,
                    spawn_marks,
                ),
            )
            .add_systems(
                Update,
                (
                    fill_player_bars,
                    light_techniques,
                    place_bars,
                    prompt,
                    show_loaded,
                ),
            );
    }
}

#[derive(Component, Clone, Copy)]
enum Gauge {
    Health,
    Stamina,
    Posture,
    /// One breath of qi, counted from zero.
    Breath(usize),
}

/// Floats over this character.
#[derive(Component)]
struct BarOver(Entity);

/// The coloured part of a floating bar.
#[derive(Component, Clone, Copy, PartialEq)]
enum Fill {
    Health,
    Posture,
}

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

/// One breath of qi: a jewel that fills up.
fn breath(index: usize) -> impl Bundle {
    (
        Node {
            width: Val::Px(20.0),
            height: Val::Px(20.0),
            padding: UiRect::all(Val::Px(3.0)),
            align_items: AlignItems::FlexEnd,
            ..default()
        },
        UiTransform::from_rotation(Rot2::degrees(45.0)),
        BackgroundColor(BACKING),
        children![(Gauge::Breath(index), fill(QI))],
    )
}

fn spawn_player_bars(mut commands: Commands) {
    commands.spawn((
        Name::new("Player bars"),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(28.0),
            bottom: Val::Px(28.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(6.0),
            ..default()
        },
        children![
            (
                Node {
                    column_gap: Val::Px(14.0),
                    margin: UiRect::new(Val::Px(6.0), Val::ZERO, Val::ZERO, Val::Px(8.0)),
                    ..default()
                },
                children![breath(0), breath(1), breath(2)],
            ),
            (bar(300.0, 16.0), children![(Gauge::Health, fill(HEALTH))]),
            (bar(230.0, 10.0), children![(Gauge::Stamina, fill(STAMINA))]),
            (bar(230.0, 7.0), children![(Gauge::Posture, fill(POSTURE))]),
        ],
    ));
}

/// What one technique is called, dimmed while there is not enough qi for it.
#[derive(Component)]
struct Technique(usize);

const TECHNIQUES: [(&str, &str, usize); 4] = [
    ("1", "Moon Tide", Weapon::TIDE),
    ("2", "Falling Lotus", Weapon::LOTUS),
    ("3", "Heaven Splitter", Weapon::HEAVEN),
    ("4", "Myriad Swords", Weapon::MYRIAD),
];

fn spawn_techniques(mut commands: Commands) {
    let costs = Weapon::sword();
    commands
        .spawn((
            Name::new("Techniques"),
            Node {
                position_type: PositionType::Absolute,
                right: Val::Px(24.0),
                bottom: Val::Px(26.0),
                column_gap: Val::Px(8.0),
                ..default()
            },
        ))
        .with_children(|row| {
            for (key, name, attack) in TECHNIQUES {
                let breaths = costs.attack(attack).qi as usize;
                row.spawn((
                    Technique(attack),
                    Node {
                        min_width: Val::Px(128.0),
                        padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                        border: UiRect::bottom(Val::Px(2.0)),
                        flex_direction: FlexDirection::Column,
                        ..default()
                    },
                    BackgroundColor(BACKING),
                    BorderColor::all(QI),
                    children![
                        words(format!("{key}   {name}"), 14.0),
                        words(
                            format!("{breaths} breath{}", if breaths == 1 { "" } else { "s" }),
                            11.0
                        ),
                    ],
                ));
            }
        });
}

fn words(text: String, size: f32) -> impl Bundle {
    (
        Text::new(text),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(INK),
    )
}

/// Which keys do what, as long as there is no menu to look it up in.
fn spawn_move_list(mut commands: Commands) {
    commands.spawn((
        Name::new("Move list"),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(24.0),
            top: Val::Px(20.0),
            padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
            ..default()
        },
        BackgroundColor(BACKING),
        children![words(
            "Left / right mouse  Light / heavy cut, in any order     Q  Parry\n\
             R  Stab dash     F  Leaping slash     C  Sword wave\n\
             Shift  Sidestep, twice to roll     Space / Ctrl  Jump / duck\n\
             Hit, parry and narrowly dodge to gather qi"
                .to_owned(),
            12.0,
        )],
    ));
}

/// Shows up when someone can be finished, or answered.
#[derive(Component)]
struct Prompt;

fn spawn_prompt(mut commands: Commands) {
    commands.spawn((
        Prompt,
        Name::new("Execute prompt"),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(80.0),
            margin: UiRect::left(Val::Px(-82.0)),
            padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
            border: UiRect::all(Val::Px(1.0)),
            ..default()
        },
        BackgroundColor(Color::srgba(0.22, 0.01, 0.02, 0.85)),
        BorderColor::all(Color::srgb(0.9, 0.25, 0.18)),
        Visibility::Hidden,
        children![(PromptText, words("Left mouse  Execute".to_owned(), 15.0))],
    ));
}

#[derive(Component)]
struct PromptText;

/// One swing that is lined up, counted from the next one.
#[derive(Component)]
struct Mark(usize);

fn spawn_marks(mut commands: Commands) {
    commands
        .spawn((
            Name::new("Loaded swings"),
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                bottom: Val::Px(98.0),
                height: Val::Px(26.0),
                column_gap: Val::Px(14.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|row| {
            for index in 0..Loaded::MOST {
                row.spawn((
                    Mark(index),
                    Node {
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    UiTransform::from_rotation(Rot2::degrees(45.0)),
                    BackgroundColor(INK),
                    BorderColor::all(BACKING),
                    Visibility::Hidden,
                ));
            }
        });
}

/// Small and pale for a quick cut, big and golden for a heavy one.
fn show_loaded(
    loaded: Single<&Loaded, With<Player>>,
    mut marks: Query<(&Mark, &mut Node, &mut BackgroundColor, &mut Visibility)>,
) {
    for (mark, mut node, mut colour, mut visibility) in &mut marks {
        let Some(strike) = loaded.strikes().get(mark.0) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let (size, shade) = match strike {
            Move::Heavy => (Val::Px(20.0), POSTURE),
            _ => (Val::Px(12.0), INK),
        };
        if node.width != size {
            node.width = size;
            node.height = size;
        }
        colour.set_if_neq(BackgroundColor(shade));
        visibility.set_if_neq(Visibility::Inherited);
    }
}

fn prompt(
    player: Single<(&Opening, &Evasion, &Action), With<Player>>,
    mut prompt: Single<&mut Visibility, With<Prompt>>,
    mut text: Single<&mut Text, With<PromptText>>,
) {
    let (opening, evasion, action) = *player;
    let busy = matches!(action, Action::Dead { .. } | Action::Swinging { .. });
    let shown = (opening.0.is_some() || evasion.can_counter()) && !busy;
    if shown {
        let words = if opening.0.is_some() {
            "Left mouse  Execute"
        } else {
            "Left mouse  Counter"
        };
        text.set_if_neq(Text::new(words));
    }
    prompt.set_if_neq(if shown {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
}

fn fill_player_bars(
    player: Single<(&Health, &Stamina, &Posture, &Qi), With<Player>>,
    mut gauges: Query<(&Gauge, &mut Node)>,
) {
    let (health, stamina, posture, qi) = *player;
    for (gauge, mut node) in &mut gauges {
        let share = match gauge {
            Gauge::Health => health.current / health.max,
            Gauge::Stamina => stamina.current / stamina.max,
            Gauge::Posture => posture.shaken / posture.max,
            Gauge::Breath(index) => {
                node.height = Val::Percent((qi.current - *index as f32).clamp(0.0, 1.0) * 100.0);
                continue;
            }
        };
        node.width = Val::Percent(share * 100.0);
    }
}

fn light_techniques(
    player: Single<(&Qi, &Weapon), With<Player>>,
    mut techniques: Query<(&Technique, &mut BorderColor, &Children)>,
    mut texts: Query<&mut TextColor>,
) {
    let (qi, weapon) = *player;
    for (technique, mut border, children) in &mut techniques {
        let ready = qi.current >= weapon.attack(technique.0).qi;
        let alpha = if ready { 1.0 } else { 0.3 };
        border.set_if_neq(BorderColor::all(QI.with_alpha(alpha)));
        for &child in children {
            if let Ok(mut colour) = texts.get_mut(child) {
                colour.set_if_neq(TextColor(INK.with_alpha(alpha)));
            }
        }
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
            width: Val::Px(84.0),
            height: Val::Px(15.0),
            padding: UiRect::all(Val::Px(2.0)),
            row_gap: Val::Px(2.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(BACKING),
        Visibility::Hidden,
        children![
            (
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(6.0),
                    ..default()
                },
                children![(Fill::Health, fill(HEALTH))],
            ),
            // Grows from the middle outwards.
            (
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(3.0),
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                children![(Fill::Posture, fill(POSTURE))],
            ),
        ],
    ));
}

fn place_bars(
    camera: Single<(&Camera, &GlobalTransform)>,
    characters: Query<(&Position, &Body, &Health, &Posture, &Action)>,
    mut bars: Query<(Entity, &BarOver, &mut Node, &mut Visibility), Without<Fill>>,
    children: Query<&Children>,
    mut fills: Query<(&Fill, &mut Node)>,
) {
    let (camera, camera_transform) = *camera;
    for (bar, over, mut node, mut visibility) in &mut bars {
        let spot = characters
            .get(over.0)
            .ok()
            .filter(|(_, _, health, posture, action)| {
                (health.current < health.max || posture.shaken > 0.0)
                    && !matches!(action, Action::Dead { .. })
            })
            .and_then(|(position, body, health, posture, action)| {
                let above = position.0 + Vec3::Y * (body.height + 0.25);
                let spot = camera.world_to_viewport(camera_transform, above).ok()?;
                let broken = matches!(
                    action,
                    Action::Staggered {
                        cause: Stagger::Broken,
                        ..
                    }
                );
                let shaken = if broken {
                    1.0
                } else {
                    posture.shaken / posture.max
                };
                Some((spot, health.current / health.max, shaken))
            });
        let Some((spot, health, shaken)) = spot else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        visibility.set_if_neq(Visibility::Inherited);
        node.left = Val::Px(spot.x - 42.0);
        node.top = Val::Px(spot.y);
        for part in children.iter_descendants(bar) {
            if let Ok((fill, mut node)) = fills.get_mut(part) {
                node.width = Val::Percent(
                    100.0
                        * if *fill == Fill::Health {
                            health
                        } else {
                            shaken
                        },
                );
            }
        }
    }
}
