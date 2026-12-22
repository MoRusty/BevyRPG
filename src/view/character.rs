//! The animated character model: blends movement clips to match the real
//! speed, then bends the spine, neck and head towards the look direction.

use std::f32::consts::PI;

use bevy::{
    app::AnimationSystems, ecs::system::SystemParam, prelude::*,
    world_serialization::WorldInstanceReady,
};

use crate::sim::{
    Action, Character, Facing, HitPause, Player, PreviousFacing, PreviousTwist, Twist, Velocity,
    Weapon,
};

const MODEL: &str = "characters/mannequin/AnimationLibrary_Godot_Standard.gltf";

/// Positions of the clips within `MODEL`.
const IDLE: usize = 9;
const WALK: usize = 45;
const JOG: usize = 13;
const GUARD: usize = 43;
const SWING: usize = 41;
const HURT: usize = 7;
const FALL: usize = 4;

/// How much of the look turn each bone takes, from the hips up. Adds up to 1.
const TWIST_SHARES: [(&str, f32); 5] = [
    ("DEF-spine.001", 0.12),
    ("DEF-spine.002", 0.16),
    ("DEF-spine.003", 0.20),
    ("DEF-neck", 0.24),
    ("DEF-head", 0.28),
];

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<GaitSettings>()
        .add_observer(dress_character)
        .add_observer(rig_model)
        .add_observer(tint_others)
        .add_observer(arm_model)
        .add_systems(Update, (animate_gait, animate_action).chain())
        .add_systems(
            PostUpdate,
            twist_to_look
                .after(AnimationSystems)
                .before(TransformSystems::Propagate),
        );
}

/// Measured from the clips: the ground speed at which the planted foot stays
/// put, and the length of one full cycle of two steps.
#[derive(Resource, Clone, Debug)]
struct GaitSettings {
    walk_speed: f32,
    walk_seconds: f32,
    jog_speed: f32,
    jog_seconds: f32,
    /// Stepping speed, in metres per second, for each radian per second of
    /// turning on the spot.
    turn_stepping: f32,
    /// Higher values change gait sooner.
    smoothing: f32,
}

impl Default for GaitSettings {
    fn default() -> Self {
        Self {
            walk_speed: 1.07,
            walk_seconds: 1.333,
            jog_speed: 5.72,
            jog_seconds: 0.917,
            turn_stepping: 0.1,
            smoothing: 20.0,
        }
    }
}

/// How to show one moment of movement.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Gait {
    idle: f32,
    walk: f32,
    jog: f32,
    /// Step cycles per second. Negative when moving backwards.
    cadence: f32,
}

impl GaitSettings {
    /// `speed` is negative when moving backwards.
    fn gait(&self, speed: f32) -> Gait {
        let pace = speed.abs();
        let moving = (pace / self.walk_speed).min(1.0);
        let jog = ((pace - self.walk_speed) / (self.jog_speed - self.walk_speed)).clamp(0.0, 1.0);
        // Above jogging speed the legs simply go faster.
        let hurry = (pace / self.jog_speed).max(1.0);
        let cadence = (1.0 / self.walk_seconds).lerp(1.0 / self.jog_seconds, jog) * hurry;
        Gait {
            idle: 1.0 - moving,
            walk: moving * (1.0 - jog),
            jog,
            cadence: cadence.copysign(speed),
        }
    }
}

/// A model that is still loading, and the character it belongs to.
#[derive(Component)]
struct ModelOf(Entity);

/// A loaded model, ready to animate.
#[derive(Component)]
struct Rig {
    character: Entity,
    animator: Entity,
    idle: AnimationNodeIndex,
    walk: AnimationNodeIndex,
    jog: AnimationNodeIndex,
    /// Idle with a weapon in hand.
    guard: AnimationNodeIndex,
    swing: AnimationNodeIndex,
    hurt: AnimationNodeIndex,
    fall: AnimationNodeIndex,
    /// The action clip showing, or fading out, and how strongly.
    action: Option<AnimationNodeIndex>,
    action_weight: f32,
    /// Every joint from the model's top down to the head, with its share of
    /// the twist.
    spine: Vec<(Entity, f32)>,
    /// Smoothed ground speed; negative is backwards.
    speed: f32,
    /// Progress through the step cycle, from 0 to 1.
    phase: f32,
}

fn dress_character(added: On<Add<Character>>, assets: Res<AssetServer>, mut commands: Commands) {
    let character = added.event().entity;
    commands
        .entity(character)
        .insert((Transform::default(), Visibility::default()))
        .with_child((
            Name::new("Model"),
            ModelOf(character),
            WorldAssetRoot(assets.load(format!("{MODEL}#Scene0"))),
            // The model looks along +Z, our characters along -Z.
            Transform::from_rotation(Quat::from_rotation_y(PI)),
        ));
}

/// Lookups within a spawned model.
#[derive(SystemParam)]
struct ModelTree<'w, 's> {
    children: Query<'w, 's, &'static Children>,
    parents: Query<'w, 's, &'static ChildOf>,
    names: Query<'w, 's, &'static Name>,
}

fn rig_model(
    ready: On<WorldInstanceReady>,
    models: Query<&ModelOf>,
    tree: ModelTree,
    mut players: Query<&mut AnimationPlayer>,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut commands: Commands,
) {
    let model = ready.event().entity;
    let Ok(&ModelOf(character)) = models.get(model) else {
        return;
    };
    let named = |entity: Entity| tree.names.get(entity).map_or("", Name::as_str);
    let mut parts = tree.children.iter_descendants(model);
    let (Some(animator), Some(head)) = (
        parts.find(|&part| players.contains(part)),
        tree.children
            .iter_descendants(model)
            .find(|&part| named(part) == "DEF-head"),
    ) else {
        error!("{MODEL} has no animation player or head bone");
        return;
    };

    let mut spine: Vec<_> = std::iter::once(head)
        .chain(
            tree.parents
                .iter_ancestors(head)
                .take_while(|&joint| joint != model),
        )
        .map(|joint| {
            let share = TWIST_SHARES
                .iter()
                .find(|(bone, _)| *bone == named(joint))
                .map_or(0.0, |(_, share)| *share);
            (joint, share)
        })
        .collect();
    spine.reverse();

    let mut graph = AnimationGraph::new();
    let mut add_clip = |clip: usize| {
        let clip = assets.load(format!("{MODEL}#Animation{clip}"));
        graph.add_clip(clip, 1.0, graph.root)
    };
    let (idle, walk, jog) = (add_clip(IDLE), add_clip(WALK), add_clip(JOG));
    let (guard, swing) = (add_clip(GUARD), add_clip(SWING));
    let (hurt, fall) = (add_clip(HURT), add_clip(FALL));
    if let Ok(mut player) = players.get_mut(animator) {
        player.play(idle).repeat();
        player.play(guard).repeat().set_weight(0.0);
        // The rest follow the step cycle or the simulation, not the clock.
        for clip in [walk, jog, swing, hurt, fall] {
            player.play(clip).pause().set_weight(0.0);
        }
    }
    commands
        .entity(animator)
        .insert(AnimationGraphHandle(graphs.add(graph)));
    commands.entity(model).insert(Rig {
        character,
        animator,
        idle,
        walk,
        jog,
        guard,
        swing,
        hurt,
        fall,
        action: None,
        action_weight: 0.0,
        spine,
        speed: 0.0,
        phase: 0.0,
    });
}

/// Shifts everyone but the player towards blue, to tell them apart.
fn tint_others(
    ready: On<WorldInstanceReady>,
    models: Query<&ModelOf>,
    players: Query<(), With<Player>>,
    children: Query<&Children>,
    mut parts: Query<&mut MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let model = ready.event().entity;
    if !models.get(model).is_ok_and(|of| !players.contains(of.0)) {
        return;
    }
    for part in children.iter_descendants(model) {
        let Ok(mut material) = parts.get_mut(part) else {
            continue;
        };
        let Some(mut tinted) = materials.get(&material.0).cloned() else {
            continue;
        };
        tinted.base_color = tinted.base_color.mix(&Color::srgb(0.15, 0.35, 0.75), 0.7);
        material.0 = materials.add(tinted);
    }
}

/// Puts a sword in the right hand of anyone who carries a weapon.
fn arm_model(
    ready: On<WorldInstanceReady>,
    models: Query<&ModelOf>,
    armed: Query<(), With<Weapon>>,
    tree: ModelTree,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut commands: Commands,
) {
    let model = ready.event().entity;
    if !models.get(model).is_ok_and(|of| armed.contains(of.0)) {
        return;
    }
    let Some(hand) = tree.children.iter_descendants(model).find(|&part| {
        tree.names
            .get(part)
            .is_ok_and(|n| n.as_str() == "DEF-hand.R")
    }) else {
        return;
    };
    let steel = materials.add(StandardMaterial {
        base_color: Color::srgb(0.80, 0.83, 0.88),
        metallic: 0.6,
        perceptual_roughness: 0.3,
        ..default()
    });
    let grip = materials.add(Color::srgb(0.18, 0.08, 0.06));
    // In the hand's space the fist closes around Z, and Y leads the cut.
    let palm = Vec3::new(0.0, 0.09, 0.0);
    for (size, along, material) in [
        (Vec3::new(0.028, 0.034, 0.22), 0.0, &grip),
        (Vec3::new(0.035, 0.14, 0.03), 0.12, &grip),
        (Vec3::new(0.012, 0.045, 0.85), 0.55, &steel),
    ] {
        commands.entity(hand).with_child((
            Mesh3d(meshes.add(Cuboid::from_size(size))),
            MeshMaterial3d(material.clone()),
            Transform::from_translation(palm + Vec3::Z * along),
        ));
    }
}

fn animate_gait(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    settings: Res<GaitSettings>,
    characters: Query<(&Velocity, &Facing, &PreviousFacing, Has<Weapon>)>,
    mut rigs: Query<&mut Rig>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let dt = time.delta_secs();
    for mut rig in &mut rigs {
        let Ok((velocity, facing, previous_facing, armed)) = characters.get(rig.character) else {
            continue;
        };
        let Ok(mut player) = players.get_mut(rig.animator) else {
            continue;
        };

        let turn_rate =
            facing.turned_since(*previous_facing).abs() / fixed.timestep().as_secs_f32();
        let pace = velocity.0.length().max(turn_rate * settings.turn_stepping);
        let speed = if velocity.0.dot(facing.direction()) < 0.0 {
            -pace
        } else {
            pace
        };
        rig.speed.smooth_nudge(&speed, settings.smoothing, dt);

        let gait = settings.gait(rig.speed);
        rig.phase = (rig.phase + gait.cadence * dt).rem_euclid(1.0);
        for (clip, weight, seconds) in [
            (rig.idle, if armed { 0.0 } else { gait.idle }, None),
            (rig.guard, if armed { gait.idle } else { 0.0 }, None),
            (rig.walk, gait.walk, Some(settings.walk_seconds)),
            (rig.jog, gait.jog, Some(settings.jog_seconds)),
        ] {
            let Some(playing) = player.animation_mut(clip) else {
                continue;
            };
            playing.set_weight(weight);
            if let Some(seconds) = seconds {
                playing.seek_to(rig.phase * seconds);
            }
        }
    }
}

/// Fades between moving about and the current action. The simulation decides
/// how far along the action is, so what is seen is what hits.
fn animate_action(
    time: Res<Time>,
    fixed: Res<Time<Fixed>>,
    characters: Query<(&Action, &HitPause)>,
    mut rigs: Query<&mut Rig>,
    mut players: Query<&mut AnimationPlayer>,
) {
    /// Actions take over quickly and let go gently.
    const FADE_IN: f32 = 30.0;
    const FADE_OUT: f32 = 10.0;

    for mut rig in &mut rigs {
        let Ok((action, pause)) = characters.get(rig.character) else {
            continue;
        };
        let Ok(mut player) = players.get_mut(rig.animator) else {
            continue;
        };

        let current = match action {
            Action::Free => None,
            Action::Swinging { elapsed, .. } => Some((rig.swing, *elapsed)),
            Action::Staggered { elapsed, .. } => Some((rig.hurt, *elapsed)),
            Action::Dead { elapsed, .. } => Some((rig.fall, *elapsed)),
        };
        let (target, rate) = if current.is_some() {
            (1.0, FADE_IN)
        } else {
            (0.0, FADE_OUT)
        };
        rig.action_weight
            .smooth_nudge(&target, rate, time.delta_secs());

        if let Some((clip, elapsed)) = current {
            rig.action = Some(clip);
            // Between ticks, show the way from the last tick to this one.
            let behind = if pause.0 > 0.0 {
                0.0
            } else {
                fixed.timestep().as_secs_f32() * (1.0 - fixed.overstep_fraction())
            };
            if let Some(playing) = player.animation_mut(clip) {
                playing.seek_to((elapsed - behind).max(0.0));
            }
        }

        let weight = rig.action_weight;
        for clip in [rig.idle, rig.guard, rig.walk, rig.jog] {
            if let Some(playing) = player.animation_mut(clip) {
                let shown = playing.weight() * (1.0 - weight);
                playing.set_weight(shown);
            }
        }
        for clip in [rig.swing, rig.hurt, rig.fall] {
            if let Some(playing) = player.animation_mut(clip) {
                playing.set_weight(if rig.action == Some(clip) {
                    weight
                } else {
                    0.0
                });
            }
        }
    }
}

/// Runs on top of the finished animation pose, which is rebuilt every frame.
fn twist_to_look(
    fixed: Res<Time<Fixed>>,
    characters: Query<(&Twist, &PreviousTwist)>,
    rigs: Query<&Rig>,
    mut joints: Query<&mut Transform>,
) {
    for rig in &rigs {
        let Ok((twist, previous)) = characters.get(rig.character) else {
            continue;
        };
        let twist = twist.interpolated(*previous, fixed.overstep_fraction());
        // The parent joint's rotation within the model.
        let mut parent = Quat::IDENTITY;
        for &(joint, share) in &rig.spine {
            let Ok(mut transform) = joints.get_mut(joint) else {
                break;
            };
            if share > 0.0 {
                // Turn about the model's upright axis, whatever way the bone lies.
                let turn = Quat::from_rotation_y(twist * share);
                transform.rotation = parent.inverse() * turn * parent * transform.rotation;
            }
            parent *= transform.rotation;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twist_shares_add_up_to_the_whole_turn() {
        let total: f32 = TWIST_SHARES.iter().map(|(_, share)| share).sum();
        assert!((total - 1.0).abs() < 1e-6, "{total}");
    }

    #[test]
    fn steps_match_the_ground_speed() {
        let settings = GaitSettings::default();
        let walk_stride = settings.walk_speed * settings.walk_seconds;
        let standing = settings.gait(0.0);
        assert_eq!(
            (standing.idle, standing.walk, standing.jog),
            (1.0, 0.0, 0.0)
        );

        let walking = settings.gait(settings.walk_speed);
        assert!((walking.cadence * walk_stride - settings.walk_speed).abs() < 1e-4);
        assert!((walking.walk - 1.0).abs() < 1e-6);

        let jogging = settings.gait(settings.jog_speed);
        assert!((jogging.cadence - 1.0 / settings.jog_seconds).abs() < 1e-4);
        assert!((jogging.jog - 1.0).abs() < 1e-6);
    }

    #[test]
    fn backing_up_plays_the_steps_in_reverse() {
        let settings = GaitSettings::default();
        let (ahead, back) = (settings.gait(3.0), settings.gait(-3.0));
        assert_eq!(ahead.cadence, -back.cadence);
        assert_eq!((ahead.walk, ahead.jog), (back.walk, back.jog));
    }
}
