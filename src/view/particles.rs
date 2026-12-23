//! Small things in great numbers, simulated on the graphics card.

use bevy::{
    asset::RenderAssetUsages,
    ecs::system::SystemParam,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use bevy_hanabi::prelude::{
    AccelModifier, Attribute, ColorBlendMask, ColorBlendMode, ColorOverLifetimeModifier,
    EffectAsset, EffectMaterial, EffectProperties, EffectSpawner, ExprWriter, HanabiPlugin,
    ImageSampleMapping, LinearDragModifier, OrientMode, OrientModifier, ParticleEffect,
    ParticleTextureModifier, SetAttributeModifier, SizeOverLifetimeModifier, SlotDimension,
    SpawnerSettings, VectorType, WriterExpr,
};

use super::glow::Hue;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(HanabiPlugin)
        .add_systems(Startup, prepare)
        .add_systems(Update, sweep_up);
}

#[derive(Resource)]
struct ParticleLook {
    sparks: Handle<EffectAsset>,
    motes: Handle<EffectAsset>,
    gather: Handle<EffectAsset>,
    petals: Handle<EffectAsset>,
    dust: Handle<EffectAsset>,
    /// A soft round smudge.
    smudge: Handle<Image>,
}

/// Seconds until a finished burst is removed.
#[derive(Component)]
struct Burst(f32);

/// What sets one effect apart from the rest.
struct Recipe {
    name: &'static str,
    most: u32,
    seconds: (f32, f32),
    pull: f32,
    drag: f32,
    along: bool,
    additive: bool,
    /// Size at birth, in the middle and at the end.
    sizes: [Vec2; 3],
}

impl Recipe {
    /// `start` gives place and velocity out of the properties `way` and
    /// `reach`.
    fn make(
        self,
        start: impl Fn(&ExprWriter, WriterExpr, WriterExpr) -> (WriterExpr, WriterExpr),
    ) -> EffectAsset {
        let writer = ExprWriter::new();
        let way = writer.add_property("way", Vec3::Y.into());
        let reach = writer.add_property("reach", 1.0.into());
        let hue = writer.add_property("hue", Vec4::ONE.into());
        let (place, velocity) = start(&writer, writer.prop(way), writer.prop(reach));
        let set = |attribute, value: WriterExpr| SetAttributeModifier::new(attribute, value.expr());
        let (place, velocity) = (
            set(Attribute::POSITION, place),
            set(Attribute::VELOCITY, velocity),
        );
        let age = set(Attribute::AGE, writer.lit(0.0));
        let life = set(
            Attribute::LIFETIME,
            writer
                .lit(self.seconds.0)
                .uniform(writer.lit(self.seconds.1)),
        );
        let colour = set(Attribute::HDR_COLOR, writer.prop(hue));
        let pull = AccelModifier::new(writer.lit(Vec3::Y * self.pull).expr());
        let drag = LinearDragModifier::new(writer.lit(self.drag).expr());
        let mut module = writer.finish();
        module.add_texture_slot("smudge", SlotDimension::D2);

        let mut fade = bevy_hanabi::Gradient::new();
        fade.add_key(0.0, Vec4::new(1.0, 1.0, 1.0, 0.0));
        fade.add_key(0.08, Vec4::ONE);
        fade.add_key(0.5, Vec4::new(0.8, 0.8, 0.8, 0.8));
        fade.add_key(1.0, Vec4::new(0.3, 0.3, 0.3, 0.0));
        let mut size = bevy_hanabi::Gradient::new();
        for (at, wide) in [0.0, 0.3, 1.0].into_iter().zip(self.sizes) {
            size.add_key(at, wide.extend(1.0));
        }
        EffectAsset::new(self.most, SpawnerSettings::once(1.0.into()), module)
            .with_name(self.name)
            .with_alpha_mode(if self.additive {
                bevy_hanabi::AlphaMode::Add
            } else {
                bevy_hanabi::AlphaMode::Blend
            })
            .init(place)
            .init(velocity)
            .init(age)
            .init(life)
            .init(colour)
            .update(pull)
            .update(drag)
            .render(ParticleTextureModifier {
                texture_slot: 0,
                sample_mapping: ImageSampleMapping::ModulateOpacityFromR,
            })
            .render(ColorOverLifetimeModifier {
                gradient: fade,
                blend: ColorBlendMode::Modulate,
                mask: ColorBlendMask::RGBA,
            })
            .render(SizeOverLifetimeModifier {
                gradient: size,
                screen_space_size: false,
            })
            .render(OrientModifier::new(if self.along {
                OrientMode::AlongVelocity
            } else {
                OrientMode::ParallelCameraDepthPlane
            }))
    }
}

fn prepare(
    mut commands: Commands,
    mut effects: ResMut<Assets<EffectAsset>>,
    mut images: ResMut<Assets<Image>>,
) {
    let square = Vec2::splat;
    // Anywhere from -1 to 1 along each axis.
    let any = |writer: &ExprWriter| {
        writer.rand(VectorType::VEC3F) * writer.lit(2.0) - writer.lit(Vec3::ONE)
    };
    let sparks = Recipe {
        name: "sparks",
        most: 96,
        seconds: (0.16, 0.55),
        pull: -13.0,
        drag: 2.6,
        along: true,
        additive: true,
        sizes: [
            Vec2::new(0.42, 0.035),
            Vec2::new(0.30, 0.026),
            Vec2::new(0.03, 0.01),
        ],
    }
    .make(|writer, way, reach| {
        let onwards = way * writer.lit(0.25).uniform(writer.lit(1.25));
        let velocity = (onwards + any(writer) * writer.lit(0.42)) * reach;
        (any(writer) * writer.lit(0.03), velocity)
    });
    let motes = Recipe {
        name: "motes",
        most: 64,
        seconds: (0.35, 1.3),
        pull: 0.9,
        drag: 1.5,
        along: false,
        additive: true,
        sizes: [square(0.03), square(0.10), square(0.01)],
    }
    .make(|writer, _, reach| {
        let place = any(writer) * reach;
        (place, any(writer) * writer.lit(0.8))
    });
    let gather = Recipe {
        name: "gather",
        most: 160,
        seconds: (0.35, 0.75),
        pull: 0.0,
        drag: 0.0,
        along: true,
        additive: true,
        sizes: [
            Vec2::new(0.05, 0.02),
            Vec2::new(0.34, 0.035),
            Vec2::new(0.08, 0.02),
        ],
    }
    .make(|writer, _, reach| {
        // Arrives as it dies. Rushes in from every side, a little askew.
        let out = any(writer).normalized();
        let place = out.clone() * reach;
        let askew = out.clone().cross(writer.lit(Vec3::Y)) * writer.lit(1.6);
        (place, out * writer.lit(-3.0) + askew)
    });
    let petals = Recipe {
        name: "petals",
        most: 128,
        seconds: (0.7, 1.7),
        pull: -0.7,
        drag: 2.4,
        along: true,
        additive: false,
        sizes: [square(0.04), Vec2::new(0.17, 0.10), Vec2::new(0.10, 0.05)],
    }
    .make(|writer, _, reach| {
        let out = (any(writer) * writer.lit(Vec3::new(1.0, 0.28, 1.0))).normalized();
        let speed = reach * writer.lit(0.4).uniform(writer.lit(1.2));
        (out.clone() * writer.lit(0.5), out * speed)
    });
    let dust = Recipe {
        name: "dust",
        most: 48,
        seconds: (0.6, 1.6),
        pull: 0.25,
        drag: 3.2,
        along: false,
        additive: false,
        sizes: [square(0.25), square(1.0), square(1.9)],
    }
    .make(|writer, _, reach| {
        let out = (any(writer) * writer.lit(Vec3::new(1.0, 0.0, 1.0)) + writer.lit(Vec3::Y * 0.12))
            .normalized();
        let speed = reach * writer.lit(1.2).uniform(writer.lit(6.5));
        (out.clone() * writer.lit(0.25), out * speed)
    });
    commands.insert_resource(ParticleLook {
        sparks: effects.add(sparks),
        motes: effects.add(motes),
        gather: effects.add(gather),
        petals: effects.add(petals),
        dust: effects.add(dust),
        smudge: images.add(smudge()),
    });
}

fn smudge() -> Image {
    const SIZE: u32 = 64;
    let middle = (SIZE as f32 - 1.0) / 2.0;
    let pixels = (0..SIZE * SIZE)
        .flat_map(|index| {
            let place = Vec2::new((index % SIZE) as f32, (index / SIZE) as f32);
            let left = (1.0 - place.distance(Vec2::splat(middle)) / middle).max(0.0);
            let value = (left * left * (3.0 - 2.0 * left) * 255.0) as u8;
            [value, value, value, value]
        })
        .collect();
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Throws particles into the world.
#[derive(SystemParam)]
pub(super) struct Particles<'w, 's> {
    commands: Commands<'w, 's>,
    look: Option<Res<'w, ParticleLook>>,
}

impl Particles<'_, '_> {
    fn burst(
        &mut self,
        effect: impl Fn(&ParticleLook) -> &Handle<EffectAsset>,
        at: Vec3,
        count: f32,
        way: Vec3,
        reach: f32,
        hue: LinearRgba,
    ) {
        let Some(look) = &self.look else {
            return;
        };
        self.commands.spawn((
            Burst(2.0),
            ParticleEffect::new(effect(look).clone()),
            EffectSpawner::new(&SpawnerSettings::once(count.into())),
            EffectMaterial {
                images: vec![look.smudge.clone()],
            },
            EffectProperties::default().with_properties([
                ("way".to_owned(), way.into()),
                ("reach".to_owned(), reach.into()),
                ("hue".to_owned(), hue.to_vec4().into()),
            ]),
            Transform::from_translation(at),
        ));
    }

    /// Thrown along a direction, at about this speed.
    pub fn sparks(&mut self, at: Vec3, way: Vec3, speed: f32, count: f32, hue: Hue) {
        self.burst(|look| &look.sparks, at, count, way, speed, hue.hot);
    }

    /// Hang around a place, rising.
    pub fn motes(&mut self, at: Vec3, reach: f32, hue: Hue) {
        self.burst(
            |look| &look.motes,
            at,
            7.0,
            Vec3::Y,
            reach,
            hue.glow * 2.0 + hue.hot * 0.3,
        );
    }

    /// Rush in from around a place.
    pub fn gather(&mut self, at: Vec3, reach: f32, count: f32, hue: Hue) {
        self.burst(
            |look| &look.gather,
            at,
            count,
            Vec3::Y,
            reach,
            hue.glow * 1.5 + hue.hot * 0.3,
        );
    }

    pub fn petals(&mut self, at: Vec3, speed: f32, count: f32) {
        let pink = LinearRgba::new(1.5, 0.42, 0.72, 0.95);
        self.burst(|look| &look.petals, at, count, Vec3::Y, speed, pink);
    }

    pub fn dust(&mut self, at: Vec3, strength: f32) {
        let earth = LinearRgba::new(0.36, 0.29, 0.21, 0.30);
        self.burst(
            |look| &look.dust,
            at,
            8.0 + 26.0 * strength,
            Vec3::Y,
            0.4 + strength,
            earth,
        );
    }
}

fn sweep_up(time: Res<Time>, mut bursts: Query<(Entity, &mut Burst)>, mut commands: Commands) {
    for (entity, mut burst) in &mut bursts {
        burst.0 -= time.delta_secs();
        if burst.0 <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}
