//! The animated character model. Plays what the simulation says each body is
//! doing, then bends the spine, neck and head towards the look direction and
//! away from blows.

use std::f32::consts::PI;

use bevy::{
    animation::AnimationTargetId, app::AnimationSystems, ecs::system::SystemParam, prelude::*,
    world_serialization::WorldInstanceReady,
};

use crate::sim::{
    Character, Clip, Facing, GAITS, LAYERS, Library, Motion, Play, PreviousFacing, PreviousMotion,
    PreviousTwist, Recoil, Species, Stance, Twist, Weapon, bent_knee,
};

const MODEL: &str = "characters/mannequin/AnimationLibrary_Godot_Standard.gltf";

const SWORD_CLIPS: &str = "characters/mannequin/sword.gltf";

const TECHNIQUES: &str = "characters/mannequin/techniques.gltf";

/// Modelled in the space of the right hand (see `tools/forge_jian.py`).
const JIAN: &str = "weapons/jian.glb#Scene0";

/// The file a human clip is in, and its place there.
fn source(clip: Clip) -> Option<(&'static str, usize)> {
    Some(match clip {
        Clip::Idle => (MODEL, 9),
        Clip::Guard => (MODEL, 43),
        Clip::Walk => (MODEL, 45),
        Clip::Jog => (MODEL, 13),
        Clip::Crouch => (MODEL, 2),
        Clip::CrouchWalk => (MODEL, 1),
        Clip::Jump => (MODEL, 16),
        Clip::Land => (MODEL, 14),
        Clip::Roll => (MODEL, 28),
        Clip::HurtChest => (MODEL, 7),
        Clip::HurtHead => (MODEL, 8),
        Clip::Fall => (MODEL, 4),
        Clip::SlashRising => (SWORD_CLIPS, 0),
        Clip::SlashLevel => (SWORD_CLIPS, 1),
        Clip::SlashLow => (SWORD_CLIPS, 2),
        Clip::SlashFinish => (SWORD_CLIPS, 3),
        Clip::StabDash => (SWORD_CLIPS, 4),
        Clip::SlashLeap => (SWORD_CLIPS, 5),
        Clip::Parry => (SWORD_CLIPS, 6),
        Clip::Reel => (SWORD_CLIPS, 7),
        Clip::Knockback => (SWORD_CLIPS, 8),
        Clip::MoonTide => (TECHNIQUES, 0),
        Clip::Lotus => (TECHNIQUES, 1),
        Clip::HeavenSplitter => (TECHNIQUES, 2),
        Clip::MyriadSwords => (TECHNIQUES, 3),
        Clip::Execution => (TECHNIQUES, 4),
        Clip::StepAhead => (TECHNIQUES, 5),
        Clip::StepBack => (TECHNIQUES, 6),
        Clip::StepLeft => (TECHNIQUES, 7),
        Clip::StepRight => (TECHNIQUES, 8),
        Clip::RollCut => (TECHNIQUES, 9),
        Clip::Counter => (TECHNIQUES, 10),
        Clip::Light1 => (TECHNIQUES, 11),
        Clip::Light2 => (TECHNIQUES, 12),
        Clip::Light3 => (TECHNIQUES, 13),
        Clip::Light4 => (TECHNIQUES, 14),
        Clip::Heavy1 => (TECHNIQUES, 15),
        Clip::Heavy2 => (TECHNIQUES, 16),
        Clip::Heavy3 => (TECHNIQUES, 17),
        Clip::Launcher => (TECHNIQUES, 18),
        Clip::Cleave => (TECHNIQUES, 19),
        Clip::Whirl => (TECHNIQUES, 20),
        Clip::RunCut => (TECHNIQUES, 21),
        // The rest belong to beasts.
        _ => return None,
    })
}

/// The clips in a beast's file, in order.
const BEAST_CLIPS: [Clip; 11] = [
    Clip::Idle,
    Clip::Walk,
    Clip::Jog,
    Clip::HurtChest,
    Clip::HurtHead,
    Clip::Reel,
    Clip::Knockback,
    Clip::Fall,
    Clip::Guard,
    Clip::Jump,
    Clip::Land,
];

/// How to show one species.
struct Look {
    model: &'static str,
    head: &'static str,
    /// How much of the look turn each bone takes, up to the head. Adds up to
    /// 1. The simulation bends bodies by the same amounts.
    twist: &'static [(&'static str, f32)],
    /// Its own clips, after those that every beast has.
    attacks: &'static [Clip],
}

const HUMAN: Look = Look {
    model: MODEL,
    head: "DEF-head",
    twist: &[
        ("DEF-spine.001", 0.12),
        ("DEF-spine.002", 0.16),
        ("DEF-spine.003", 0.20),
        ("DEF-neck", 0.24),
        ("DEF-head", 0.28),
    ],
    attacks: &[],
};

const WOLF: Look = Look {
    model: "characters/wolf/wolf.glb",
    head: "Head",
    twist: &[("Neck1", 0.5), ("Head", 0.5)],
    attacks: &[Clip::Bite, Clip::Lunge],
};

const BULL: Look = Look {
    model: "characters/bull/bull.glb",
    attacks: &[Clip::Gore, Clip::Charge],
    ..WOLF
};

const BAT: Look = Look {
    model: "characters/bat/bat.glb",
    head: "Head",
    twist: &[("Neck", 0.5), ("Head", 0.5)],
    attacks: &[Clip::Swoop, Clip::WingSlash],
};

const SPIDER: Look = Look {
    model: "characters/spider/spider.glb",
    head: "Head",
    twist: &[("Head", 1.0)],
    attacks: &[Clip::LegStab, Clip::Pounce],
};

const DRAGON: Look = Look {
    model: "characters/dragon/dragon.glb",
    attacks: &[Clip::WingSlash, Clip::WingGust, Clip::Bite, Clip::Dive],
    ..BAT
};

fn look(species: Species) -> &'static Look {
    match species {
        Species::Human => &HUMAN,
        Species::Wolf => &WOLF,
        Species::Bull => &BULL,
        Species::Bat => &BAT,
        Species::Spider => &SPIDER,
        Species::Dragon => &DRAGON,
    }
}

impl Look {
    /// Where each of its clips is: the file, and the place in it.
    fn clips(&self) -> Vec<(Clip, &'static str, usize)> {
        if self.attacks.is_empty() {
            return Clip::ALL
                .into_iter()
                .filter_map(|clip| source(clip).map(|(file, index)| (clip, file, index)))
                .collect();
        }
        BEAST_CLIPS
            .iter()
            .chain(self.attacks)
            .enumerate()
            .map(|(index, &clip)| (clip, self.model, index))
            .collect()
    }
}
pub(super) fn plugin(app: &mut App) {
    app.add_observer(dress_character)
        .add_observer(rig_model)
        .add_observer(arm_model)
        .add_systems(Update, play_motion)
        .add_systems(
            PostUpdate,
            (plant_legs, bend_spine)
                .chain()
                .after(AnimationSystems)
                .before(TransformSystems::Propagate),
        );
}

#[derive(Component)]
struct ModelOf(Entity);

/// Tells whose model was loaded.
#[derive(SystemParam)]
pub(super) struct Owners<'w, 's> {
    models: Query<'w, 's, &'static ModelOf>,
    species: Query<'w, 's, &'static Species>,
}

impl Owners<'_, '_> {
    pub fn of(&self, model: Entity) -> Option<(Entity, Species)> {
        let &ModelOf(character) = self.models.get(model).ok()?;
        let species = self.species.get(character).copied().unwrap_or_default();
        Some((character, species))
    }
}

/// A loaded model, ready to animate.
#[derive(Component)]
struct Rig {
    character: Entity,
    animator: Entity,
    /// The same clip can be fading out and starting afresh at once, so each has
    /// a node for every part of `Motion` that could play it.
    nodes: Vec<(usize, Clip, Share, AnimationNodeIndex)>,
    /// Thigh, shin and foot of each leg that can run under a swing, and the
    /// joints from the model's top down to where they hang.
    legs: Vec<[Entity; 3]>,
    hips: Vec<Entity>,
    /// Every joint from the model's top down to the head, with its share of
    /// the twist.
    spine: Vec<(Entity, f32)>,
}

/// What of a body a node moves. People's legs can do something else than the
/// rest of them.
#[derive(Clone, Copy, PartialEq)]
enum Share {
    Body,
    Legs,
}

const LEG_BONES: [[&str; 4]; 2] = [
    ["DEF-thigh.L", "DEF-shin.L", "DEF-foot.L", "DEF-toe.L"],
    ["DEF-thigh.R", "DEF-shin.R", "DEF-foot.R", "DEF-toe.R"],
];

fn dress_character(
    added: On<Add<Character>>,
    species: Query<&Species>,
    assets: Res<AssetServer>,
    mut commands: Commands,
) {
    let character = added.event().entity;
    let model = look(species.get(character).copied().unwrap_or_default()).model;
    commands
        .entity(character)
        .insert((Transform::default(), Visibility::default()))
        .with_child((
            Name::new("Model"),
            ModelOf(character),
            WorldAssetRoot(assets.load(format!("{model}#Scene0"))),
            // The model looks along +Z, our characters along -Z.
            Transform::from_rotation(Quat::from_rotation_y(PI)),
        ));
}

/// Lookups within a spawned model.
#[derive(SystemParam)]
pub(super) struct ModelTree<'w, 's> {
    targets: Query<'w, 's, &'static AnimationTargetId>,
    pub children: Query<'w, 's, &'static Children>,
    parents: Query<'w, 's, &'static ChildOf>,
    pub names: Query<'w, 's, &'static Name>,
}

fn rig_model(
    ready: On<WorldInstanceReady>,
    owners: Owners,
    tree: ModelTree,
    mut players: Query<&mut AnimationPlayer>,
    assets: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut commands: Commands,
) {
    let model = ready.event().entity;
    let Some((character, species)) = owners.of(model) else {
        return;
    };
    let look = look(species);
    let named = |entity: Entity| tree.names.get(entity).map_or("", Name::as_str);
    let mut parts = tree.children.iter_descendants(model);
    let (Some(animator), Some(head)) = (
        parts.find(|&part| players.contains(part)),
        tree.children
            .iter_descendants(model)
            .find(|&part| named(part) == look.head),
    ) else {
        error!("{} has no animation player or head bone", look.model);
        return;
    };

    let mut spine: Vec<_> = std::iter::once(head)
        .chain(
            tree.parents
                .iter_ancestors(head)
                .take_while(|&joint| joint != model),
        )
        .map(|joint| {
            let share = look
                .twist
                .iter()
                .find(|(bone, _)| *bone == named(joint))
                .map_or(0.0, |(_, share)| *share);
            (joint, share)
        })
        .collect();
    spine.reverse();

    let bone = |name: &str| {
        tree.children
            .iter_descendants(model)
            .find(|&part| named(part) == name)
    };
    let legs: Vec<[Entity; 3]> = LEG_BONES
        .iter()
        .filter_map(|[thigh, shin, foot, _]| Some([bone(thigh)?, bone(shin)?, bone(foot)?]))
        .collect();
    let mut hips: Vec<_> = legs.first().map_or_else(Vec::new, |[thigh, ..]| {
        tree.parents
            .iter_ancestors(*thigh)
            .take_while(|&joint| joint != model)
            .collect()
    });
    hips.reverse();

    let mut graph = AnimationGraph::new();
    let mut nodes = Vec::new();
    // A node with a group's bit set leaves that group alone.
    const BODY: u32 = 0;
    const LEGS: u32 = 1;
    for part in tree.children.iter_descendants(model) {
        if let Ok(&target) = tree.targets.get(part) {
            let leg = LEG_BONES.iter().flatten().any(|bone| *bone == named(part));
            graph.add_target_to_mask_group(target, if leg { LEGS } else { BODY });
        }
    }
    for (clip, file, index) in look.clips() {
        let handle = assets.load(format!("{file}#Animation{index}"));
        let gait = Motion::default()
            .gaits
            .iter()
            .position(|play| play.clip == clip);
        let slots = match gait {
            Some(slot) => slot..slot + 1,
            None => GAITS..GAITS + LAYERS,
        };
        for slot in slots {
            let mut add = |share, still: u32| {
                let node = graph.add_clip_with_mask(handle.clone(), 1 << still, 1.0, graph.root);
                nodes.push((slot, clip, share, node));
            };
            add(Share::Body, LEGS);
            add(Share::Legs, BODY);
        }
    }
    if let Ok(mut player) = players.get_mut(animator) {
        // The simulation keeps the time, not the clock.
        for &(.., node) in &nodes {
            player.play(node).pause().set_weight(0.0);
        }
    }
    commands
        .entity(animator)
        .insert(AnimationGraphHandle(graphs.add(graph)));
    commands.entity(model).insert(Rig {
        character,
        animator,
        nodes,
        legs,
        hips,
        spine,
    });
}

/// Puts a sword in the right hand of anyone who carries a weapon.
fn arm_model(
    ready: On<WorldInstanceReady>,
    owners: Owners,
    armed: Query<(), With<Weapon>>,
    tree: ModelTree,
    assets: Res<AssetServer>,
    mut commands: Commands,
) {
    let model = ready.event().entity;
    if !owners
        .of(model)
        .is_some_and(|(who, species)| species == Species::Human && armed.contains(who))
    {
        return;
    }
    let Some(hand) = tree.children.iter_descendants(model).find(|&part| {
        tree.names
            .get(part)
            .is_ok_and(|n| n.as_str() == "DEF-hand.R")
    }) else {
        return;
    };
    commands
        .entity(hand)
        .with_child((Name::new("Sword"), WorldAssetRoot(assets.load(JIAN))));
}

/// Shows each body between its last two ticks.
fn play_motion(
    fixed: Res<Time<Fixed>>,
    library: Res<Library>,
    characters: Query<(&Species, &Motion, &PreviousMotion)>,
    rigs: Query<&Rig>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let part = fixed.overstep_fraction();
    for rig in &rigs {
        let Ok((species, motion, previous)) = characters.get(rig.character) else {
            continue;
        };
        let moves = library.of(*species);
        let Ok(mut player) = players.get_mut(rig.animator) else {
            continue;
        };
        let now = playing(motion);
        let before = playing(&previous.0);
        for &(slot, clip, share, node) in &rig.nodes {
            let Some(animation) = player.animation_mut(node) else {
                continue;
            };
            let at = |plays: &[Play]| plays.get(slot).filter(|play| play.clip == clip).copied();
            let weight = |play: Play| match share {
                Share::Body => play.weight,
                Share::Legs => play.legs,
            };
            let (time, weight) = match (at(&before), at(&now)) {
                (Some(old), Some(new)) => {
                    // A clip that starts over doesn't rewind through itself.
                    let restarted = slot >= GAITS && new.time < old.time;
                    let from = if restarted { new.time } else { old.time };
                    let weight = weight(old).lerp(weight(new), part);
                    (from.lerp(new.time, part), weight)
                }
                (None, Some(new)) => (new.time, weight(new) * part),
                (Some(old), None) => (old.time, weight(old) * (1.0 - part)),
                (None, None) => (0.0, 0.0),
            };
            let length = moves.length(clip);
            animation.set_weight(weight).seek_to(if slot < GAITS {
                time.rem_euclid(length)
            } else {
                time.clamp(0.0, length)
            });
        }
    }
}

fn playing(motion: &Motion) -> [Play; GAITS + LAYERS] {
    let layers = motion.layers();
    std::array::from_fn(|slot| {
        if slot < GAITS {
            motion.gaits[slot]
        } else {
            layers[slot - GAITS]
        }
    })
}

type Standing = (
    &'static Species,
    &'static Motion,
    &'static PreviousMotion,
    &'static Stance,
    (&'static Facing, &'static PreviousFacing),
);

/// Bends the knees of legs that run under a swing, so that their feet stay on
/// the ground however low the hips are held, and of legs whose feet stay where
/// they were set down.
fn plant_legs(
    fixed: Res<Time<Fixed>>,
    library: Res<Library>,
    characters: Query<Standing>,
    rigs: Query<&Rig>,
    mut joints: Query<&mut Transform>,
) {
    for rig in &rigs {
        let Ok((species, motion, previous, stance, (facing, previous_facing))) =
            characters.get(rig.character)
        else {
            continue;
        };
        let moves = library.of(*species);
        let part = fixed.overstep_fraction();
        let sink = previous.0.sink(moves).lerp(motion.sink(moves), part);
        // Within the model, which looks the other way.
        let turned = facing.interpolated(*previous_facing, part) * Quat::from_rotation_y(PI);
        let shifts = stance
            .shifts(part)
            .map(|shift| turned.inverse() * shift + Vec3::Y * sink);
        if shifts.iter().all(|shift| shift.length() < 1e-3) {
            continue;
        }
        let mut hips = Transform::IDENTITY;
        for &joint in &rig.hips {
            if let Ok(joint) = joints.get(joint) {
                hips = hips * *joint;
            }
        }
        for (&[thigh, shin, foot], shift) in rig.legs.iter().zip(shifts) {
            let Ok([mut thigh, mut shin, mut foot]) = joints.get_many_mut([thigh, shin, foot])
            else {
                continue;
            };
            let upper = hips * *thigh;
            let lower = upper * *shin;
            let end = lower * *foot;
            let target = end.translation + shift;
            let (hip, knee) = (upper.translation, lower.translation);
            let bent = bent_knee(hip, knee, end.translation, target);
            let turn = |from: Vec3, to: Vec3| {
                Quat::from_rotation_arc(from.normalize_or(Vec3::Y), to.normalize_or(Vec3::Y))
            };
            let upper = turn(knee - hip, bent - hip) * upper.rotation;
            let lower = turn(end.translation - knee, target - bent) * lower.rotation;
            thigh.rotation = hips.rotation.inverse() * upper;
            shin.rotation = upper.inverse() * lower;
            foot.rotation = lower.inverse() * end.rotation;
        }
    }
}

/// Runs on top of the finished animation pose, which is rebuilt every frame.
fn bend_spine(
    fixed: Res<Time<Fixed>>,
    characters: Query<(&Twist, &PreviousTwist, &Recoil, &Facing)>,
    rigs: Query<&Rig>,
    mut joints: Query<&mut Transform>,
) {
    for rig in &rigs {
        let Ok((twist, previous, recoil, facing)) = characters.get(rig.character) else {
            continue;
        };
        let part = fixed.overstep_fraction();
        let bend = Vec3::Y * twist.interpolated(*previous, part) + recoil.turn(*facing, part);
        // The parent joint's rotation within the model.
        let mut parent = Quat::IDENTITY;
        for &(joint, share) in &rig.spine {
            let Ok(mut transform) = joints.get_mut(joint) else {
                break;
            };
            if share > 0.0 {
                // Turn within the model, whatever way the bone lies.
                let turn = Quat::from_scaled_axis(bend * share);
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
        for look in [HUMAN, WOLF, BULL, BAT, SPIDER, DRAGON] {
            let total: f32 = look.twist.iter().map(|(_, share)| share).sum();
            assert!((total - 1.0).abs() < 1e-6, "{}: {total}", look.model);
        }
    }

    #[test]
    fn beasts_clips_are_where_we_look_for_them() {
        for look in [WOLF, BULL, BAT, SPIDER, DRAGON] {
            let bytes = std::fs::read(format!("assets/{}", look.model)).unwrap();
            let text = String::from_utf8_lossy(&bytes);
            let listed = text.split("\"animations\"").nth(1).unwrap();
            let names: Vec<_> = listed.split("\"name\":\"").skip(1).collect();
            for (clip, _, index) in look.clips() {
                let name = format!("{}\"", clip.name());
                assert!(names[index].starts_with(&name), "{clip:?} {index}");
            }
        }
    }
}
