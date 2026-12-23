//! What qi and wind look like on their way through the air. Follows the very
//! line that decides who is hit.

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use super::{
    glow::{Hue, Kind, QiMaterial},
    particles::Particles,
};
use crate::sim::{Flying, WaveKind};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_observer(show)
        .add_systems(Update, (shed, carry, fade_out).chain());
}

#[derive(Resource)]
struct WaveLook {
    /// One metre from end to end, bowed forwards and thinning out behind.
    crescent: Handle<Mesh>,
    puff: Handle<Mesh>,
    /// Its V runs from its front to its tail.
    blade: Handle<Mesh>,
    moon: Handle<QiMaterial>,
    gold: Handle<QiMaterial>,
    wind: Handle<StandardMaterial>,
    dust: Handle<StandardMaterial>,
}

/// One piece of what is seen of a wave.
#[derive(Component, Clone, Copy)]
struct Streak {
    wave: Entity,
    /// Where along the line it is, from one end at 0 to the other at 1, and how
    /// far above it and behind it, in metres.
    along: f32,
    above: f32,
    behind: f32,
    /// Its size across, forwards and upwards.
    size: Vec3,
    /// Seconds since its wave was gone.
    gone: f32,
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut qi: ResMut<Assets<QiMaterial>>,
) {
    let mut glow = |base_color: Color, alpha_mode| {
        materials.add(StandardMaterial {
            base_color,
            alpha_mode,
            unlit: true,
            cull_mode: None,
            double_sided: true,
            ..default()
        })
    };
    commands.insert_resource(WaveLook {
        crescent: meshes.add(crescent()),
        puff: meshes.add(Sphere::new(0.5).mesh().uv(12, 8)),
        blade: meshes.add(blade()),
        moon: qi.add(QiMaterial::new(Kind::Crescent, Hue::MOON)),
        gold: qi.add(QiMaterial::new(Kind::Crescent, Hue::GOLD)),
        wind: glow(Color::linear_rgba(0.85, 0.95, 1.0, 0.55), AlphaMode::Blend),
        dust: glow(Color::srgba(0.72, 0.66, 0.52, 0.13), AlphaMode::Blend),
    });
}

/// A crescent moon one metre from tip to tip, flying point-blank at -Z.
fn blade() -> Mesh {
    const STEPS: u32 = 32;
    const ROWS: u32 = 6;
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    for step in 0..=STEPS {
        let share = step as f32 / STEPS as f32;
        let across = share * 2.0 - 1.0;
        let bow = 1.0 - across * across;
        for row in 0..=ROWS {
            let back = row as f32 / ROWS as f32;
            positions.push([across * 0.5, 0.0, (0.62 * back - 0.45) * bow]);
            uvs.push([share, back]);
        }
    }
    let sides = (0..STEPS).flat_map(|step| {
        (0..ROWS).flat_map(move |row| {
            let from = step * (ROWS + 1) + row;
            let next = from + ROWS + 1;
            [from, next, from + 1, from + 1, next, next + 1]
        })
    });
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(sides.collect()))
}

fn crescent() -> Mesh {
    const STEPS: u32 = 24;
    let mut positions = Vec::new();
    let mut colours = Vec::new();
    for step in 0..=STEPS {
        let across = step as f32 / STEPS as f32 * 2.0 - 1.0;
        let bow = 1.0 - across * across;
        let front = -0.42 * bow;
        // Three rows: a sharp front, its bright middle, and a soft tail.
        for (back, alpha) in [(0.0, 0.0), (0.06, 1.0), (0.50, 0.0)] {
            positions.push([across * 0.5, 0.0, front + back * bow]);
            colours.push([1.0, 1.0, 1.0, alpha * bow.sqrt()]);
        }
    }
    let sides = (0..STEPS).flat_map(|step| {
        [0, 1].into_iter().flat_map(move |row| {
            let from = step * 3 + row;
            [from, from + 3, from + 1, from + 1, from + 3, from + 4]
        })
    });
    let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colours)
    .with_inserted_indices(Indices::U32(sides.collect()))
}

fn show(
    added: On<Add<Flying>>,
    waves: Query<&Flying>,
    look: Res<WaveLook>,
    mut commands: Commands,
) {
    let entity = added.event().entity;
    let Ok(flying) = waves.get(entity) else {
        return;
    };
    let mut spawn = |mesh: &Handle<Mesh>, material: &Handle<StandardMaterial>, streak: Streak| {
        commands.spawn((
            streak,
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material.clone()),
            Transform::from_scale(Vec3::ZERO),
            NotShadowCaster,
        ));
    };
    // The one a Heaven Splitter leaves running along the ground.
    let golden = flying.wave.girth > 0.3;
    let streak = Streak {
        wave: entity,
        along: 0.5,
        above: 0.0,
        behind: 0.0,
        size: Vec3::ONE,
        gone: 0.0,
    };
    match flying.wave.kind {
        WaveKind::Sword => {
            let long = flying.wave.ends.0.distance(flying.wave.ends.1) + 0.5;
            let hue = if golden { &look.gold } else { &look.moon };
            for (behind, share) in [(0.0, 1.0), (0.45, 0.72)] {
                commands.spawn((
                    Streak {
                        behind,
                        size: Vec3::new(long * share, 1.0, (0.9 + 0.75 * long) * share),
                        ..streak
                    },
                    Mesh3d(look.blade.clone()),
                    MeshMaterial3d(hue.clone()),
                    Transform::from_scale(Vec3::ZERO),
                    NotShadowCaster,
                ));
            }
        }
        WaveKind::Wind => {
            const GUSTS: usize = 26;
            const PUFFS: usize = 16;
            // Unrelated steps spread them without a pattern.
            let spread = |index: usize, step: f32| (index as f32 * step).fract();
            for index in 0..GUSTS {
                let long = 0.9 + 1.5 * spread(index, 0.236);
                spawn(
                    &look.crescent,
                    &look.wind,
                    Streak {
                        along: spread(index, 0.618),
                        above: -0.8 + 2.3 * spread(index, 0.414),
                        behind: 1.8 * spread(index, 0.732) - 0.3,
                        size: Vec3::new(long, 1.0, long * 0.8),
                        ..streak
                    },
                );
            }
            for index in 0..PUFFS {
                let wide = 0.6 + 0.7 * spread(index, 0.236);
                spawn(
                    &look.puff,
                    &look.dust,
                    Streak {
                        along: spread(index, 0.618),
                        above: -0.85,
                        behind: 0.2 + 1.6 * spread(index, 0.414),
                        size: Vec3::new(wide, wide * 0.6, wide),
                        ..streak
                    },
                );
            }
        }
    }
}

/// Sheds motes along the way.
fn shed(time: Res<Time>, waves: Query<&Flying>, mut particles: Particles, mut wait: Local<f32>) {
    *wait -= time.delta_secs();
    if *wait > 0.0 {
        return;
    }
    *wait = 0.035;
    for flying in waves
        .iter()
        .filter(|flying| flying.wave.kind == WaveKind::Sword)
    {
        let (left, right) = flying.ends(flying.ahead);
        let golden = flying.wave.girth > 0.3;
        let hue = if golden { Hue::GOLD } else { Hue::MOON };
        particles.motes(left.midpoint(right), left.distance(right) * 0.5, hue);
        if golden {
            particles.dust(left.with_y(0.1), 0.5);
        }
    }
}

/// Keeps every streak where its wave is between two ticks.
fn carry(
    fixed: Res<Time<Fixed>>,
    waves: Query<&Flying>,
    mut streaks: Query<(&Streak, &mut Transform)>,
) {
    for (streak, mut transform) in &mut streaks {
        let Ok(flying) = waves.get(streak.wave) else {
            continue;
        };
        let wave = flying.wave;
        let ahead = flying.before.lerp(flying.ahead, fixed.overstep_fraction());
        let (left, right) = flying.ends((ahead - streak.behind).max(wave.start * 0.5));
        let across = right - left;
        let Ok(line) = Dir3::new(across) else {
            continue;
        };
        let way = flying.heading.direction();
        let way = Vec3::new(way.x, 0.0, way.y);
        transform.translation = left + across * streak.along + Vec3::Y * streak.above;
        transform.rotation = Transform::default()
            .aligned_by(Dir3::X, line, Dir3::NEG_Z, way)
            .rotation;
        // Swells out of nothing and thins towards the end of its reach.
        let through = (ahead - wave.start) / (wave.range - wave.start);
        let strength = (through * 8.0 + 0.3).min(1.0) * (1.0 - through.powi(4) * 0.7);
        let wider = 1.0 + (across.length() / line_length(wave.ends) - 1.0) * 0.5;
        transform.scale = streak.size * strength * wider;
    }
}

fn line_length(ends: (Vec2, Vec2)) -> f32 {
    ends.0.distance(ends.1).max(1e-3)
}

/// What is left of a wave that is gone shrinks away.
fn fade_out(
    time: Res<Time>,
    waves: Query<(), With<Flying>>,
    mut streaks: Query<(Entity, &mut Streak, &mut Transform)>,
    mut commands: Commands,
) {
    const LINGER: f32 = 0.18;
    for (entity, mut streak, mut transform) in &mut streaks {
        if waves.contains(streak.wave) {
            continue;
        }
        streak.gone += time.delta_secs();
        if streak.gone > LINGER {
            commands.entity(entity).despawn();
        } else {
            let left = 1.0 - time.delta_secs() / LINGER;
            transform.scale *= left.max(0.0);
        }
    }
}
