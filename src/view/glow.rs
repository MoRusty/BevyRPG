//! What qi is drawn with: one material for everything made of it, and
//! one-off pieces that play through and are gone.

use bevy::{
    light::NotShadowCaster, prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef,
};

use crate::sim::{Clip, Species};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<QiMaterial>::default())
        .init_resource::<Shapes>()
        .add_systems(Update, (play, follow).chain().after(super::place_bodies));
}

/// The numbers must match the shader's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kind {
    Slash = 0,
    Crescent = 1,
    Streak = 2,
    Body = 3,
    Sigil = 4,
    Shock = 5,
    Crack = 6,
    Flare = 7,
    Gash = 8,
    Aura = 9,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(super) struct QiMaterial {
    #[uniform(0)]
    hot: LinearRgba,
    #[uniform(0)]
    glow: LinearRgba,
    /// Kind, how far through its life, seed and strength.
    #[uniform(0)]
    pub shape: Vec4,
}

impl QiMaterial {
    pub fn new(kind: Kind, hue: Hue) -> Self {
        Self {
            hot: hue.hot,
            glow: hue.glow,
            shape: Vec4::new(kind as u32 as f32, 0.0, 0.0, 1.0),
        }
    }

    pub fn with(mut self, through: f32, seed: f32, strength: f32) -> Self {
        self.shape = Vec4::new(self.shape.x, through, seed, strength);
        self
    }
}

impl Material for QiMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/qi.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &bevy::pbr::MaterialPipeline,
        descriptor: &mut bevy::render::render_resource::RenderPipelineDescriptor,
        _: &bevy::mesh::MeshVertexBufferLayoutRef,
        _: bevy::pbr::MaterialPipelineKey<Self>,
    ) -> Result<(), bevy::render::render_resource::SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

/// The colour of someone's qi, and of where it is densest. Above 1 it blooms.
#[derive(Clone, Copy, Debug)]
pub(super) struct Hue {
    pub hot: LinearRgba,
    pub glow: LinearRgba,
}

impl Hue {
    const fn new(hot: [f32; 3], glow: [f32; 3]) -> Self {
        Self {
            hot: LinearRgba::rgb(hot[0], hot[1], hot[2]),
            glow: LinearRgba::rgb(glow[0], glow[1], glow[2]),
        }
    }

    pub const STEEL: Self = Self::new([2.2, 2.5, 2.9], [0.55, 0.75, 1.0]);
    pub const MOON: Self = Self::new([4.2, 5.6, 7.0], [0.25, 0.95, 2.6]);
    pub const LOTUS: Self = Self::new([7.0, 4.4, 5.6], [2.7, 0.30, 1.15]);
    pub const GOLD: Self = Self::new([8.0, 6.0, 3.2], [3.0, 1.10, 0.14]);
    pub const JADE: Self = Self::new([4.0, 6.4, 5.4], [0.12, 2.0, 1.25]);
    pub const BLOOD: Self = Self::new([7.0, 2.6, 2.0], [2.6, 0.08, 0.10]);
    pub const FROST: Self = Self::new([3.4, 4.6, 6.0], [0.30, 0.90, 1.9]);

    /// What a species' attack is drawn in.
    pub fn of(species: Species, clip: Clip) -> Self {
        match (species, clip) {
            (
                _,
                Clip::MoonTide
                | Clip::SlashRising
                | Clip::Launcher
                | Clip::Cleave
                | Clip::Whirl
                | Clip::Light4,
            ) => Self::MOON,
            (_, Clip::Lotus) => Self::LOTUS,
            (_, Clip::HeavenSplitter) => Self::GOLD,
            (_, Clip::MyriadSwords | Clip::Counter) => Self::JADE,
            (_, Clip::Execution) => Self::BLOOD,
            (Species::Human, _) => Self::STEEL,
            (Species::Wolf, _) => Self::FROST,
            (Species::Bull, _) => Self::BLOOD,
            (Species::Bat, _) => Self::new([4.0, 2.8, 6.0], [1.1, 0.35, 2.2]),
            (Species::Spider, _) => Self::new([3.6, 5.5, 2.4], [0.5, 1.9, 0.20]),
            (Species::Dragon, _) => Self::GOLD,
        }
    }
}

/// Meshes that pieces are made from, each one metre across.
#[derive(Resource)]
pub(super) struct Shapes {
    /// Lies on the ground. X across, and V running towards -Z.
    flat: Handle<Mesh>,
    /// Faces the camera, once turned.
    upright: Handle<Mesh>,
    /// Open at both ends, standing on the ground.
    tube: Handle<Mesh>,
    /// One metre of sword, its point towards +Z.
    pub sword: Handle<Mesh>,
}

impl FromWorld for Shapes {
    fn from_world(world: &mut World) -> Self {
        let sword = world
            .resource::<AssetServer>()
            .load("weapons/qi_sword.glb#Mesh0/Primitive0");
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        Self {
            flat: meshes.add(
                // The plane's V runs towards +Z.
                Plane3d::default()
                    .mesh()
                    .size(1.0, 1.0)
                    .build()
                    .rotated_by(Quat::from_rotation_y(std::f32::consts::PI)),
            ),
            upright: meshes.add(Rectangle::new(1.0, 1.0)),
            tube: meshes.add(tube()),
            sword,
        }
    }
}

fn tube() -> Mesh {
    use bevy::mesh::{Indices, PrimitiveTopology};
    const SIDES: u32 = 32;
    let mut positions = Vec::new();
    let mut uvs = Vec::new();
    for side in 0..=SIDES {
        let share = side as f32 / SIDES as f32;
        let around = Vec2::from_angle(share * std::f32::consts::TAU) * 0.5;
        for (up, wide) in [(0.0, 1.0), (0.5, 0.86), (1.0, 0.62)] {
            positions.push([around.x * wide, up, around.y * wide]);
            uvs.push([share, up]);
        }
    }
    let sides = (0..SIDES).flat_map(|side| {
        [0, 1].into_iter().flat_map(move |row| {
            let from = side * 3 + row;
            [from, from + 3, from + 1, from + 1, from + 3, from + 4]
        })
    });
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            vec![[0.0, 1.0, 0.0]; positions.len()],
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(sides.collect()))
}

/// A piece of light that plays through once.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct Piece {
    pub age: f32,
    pub life: f32,
    /// Its size at first and at last. Grows fast, then slower.
    pub grows: (Vec3, Vec3),
}

/// Stays at this character's feet.
#[derive(Component, Clone, Copy)]
struct Follows(Entity);

/// A light that flares up and dies.
#[derive(Component)]
struct Flash {
    age: f32,
    life: f32,
    power: f32,
}

/// Makes pieces of light.
#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Painter<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub materials: ResMut<'w, Assets<QiMaterial>>,
    pub shapes: Res<'w, Shapes>,
    camera: Query<'w, 's, &'static Transform, With<Camera3d>>,
    count: Local<'s, u32>,
}

impl Painter<'_, '_> {
    fn piece(
        &mut self,
        mesh: Handle<Mesh>,
        material: QiMaterial,
        place: Transform,
        life: f32,
        grows: (Vec3, Vec3),
    ) -> Entity {
        *self.count = self.count.wrapping_add(1);
        self.commands
            .spawn((
                Piece {
                    age: 0.0,
                    life,
                    grows,
                },
                Mesh3d(mesh),
                MeshMaterial3d(self.materials.add(material)),
                place.with_scale(grows.0),
                NotShadowCaster,
            ))
            .id()
    }

    /// Something different each time.
    fn seed(&self) -> f32 {
        (*self.count as f32 * 0.618).fract()
    }

    /// A circle of signs under someone's feet.
    pub fn sigil(&mut self, who: Entity, feet: Vec3, hue: Hue, lotus: bool, wide: f32, life: f32) {
        let seed = if lotus { 1.0 } else { 0.0 };
        let material = QiMaterial::new(Kind::Sigil, hue).with(0.0, seed, 0.75);
        let size = Vec3::splat(wide);
        let place = Transform::from_translation(feet + Vec3::Y * 0.035);
        let piece = self.piece(
            self.shapes.flat.clone(),
            material,
            place,
            life,
            (size, size),
        );
        self.commands.entity(piece).insert(Follows(who));
    }

    /// Qi pouring up around someone.
    pub fn aura(&mut self, who: Entity, feet: Vec3, hue: Hue, wide: f32, life: f32) {
        let seed = self.seed() * 9.0;
        let material = QiMaterial::new(Kind::Aura, hue).with(0.0, seed, 0.8);
        let size = Vec3::new(wide, 2.7, wide);
        let place = Transform::from_translation(feet);
        let piece = self.piece(
            self.shapes.tube.clone(),
            material,
            place,
            life,
            (size, size),
        );
        self.commands.entity(piece).insert(Follows(who));
    }

    pub fn shock(&mut self, at: Vec3, hue: Hue, wide: f32, strength: f32) {
        let seed = self.seed() * 9.0;
        let material = QiMaterial::new(Kind::Shock, hue).with(0.0, seed, strength);
        let grows = (Vec3::splat(wide * 0.15), Vec3::splat(wide));
        let place = Transform::from_translation(at + Vec3::Y * 0.05);
        self.piece(self.shapes.flat.clone(), material, place, 0.5, grows);
    }

    /// A wound in the ground, running from here along a direction.
    pub fn crack(&mut self, from: Vec3, way: Vec3, long: f32, hue: Hue) {
        let seed = self.seed() * 9.0;
        let material = QiMaterial::new(Kind::Crack, hue).with(0.0, seed, 1.0);
        let size = Vec3::new(1.5, 1.0, long);
        let place = Transform::from_translation(from + way * long * 0.5 + Vec3::Y * 0.025)
            .looking_to(way, Vec3::Y);
        self.piece(self.shapes.flat.clone(), material, place, 6.0, (size, size));
    }

    fn towards_camera(&self, at: Vec3) -> Transform {
        let eye = self.camera.single().copied().unwrap_or_default();
        // In front of whatever was hit.
        let nearer = at + (eye.translation - at).normalize_or_zero() * 0.35;
        Transform::from_translation(nearer).with_rotation(eye.rotation)
    }

    pub fn flare(&mut self, at: Vec3, hue: Hue, wide: f32, life: f32) {
        let seed = self.seed();
        let material = QiMaterial::new(Kind::Flare, hue).with(0.0, seed, 1.0);
        let grows = (Vec3::splat(wide * 0.7), Vec3::splat(wide));
        let place = self.towards_camera(at);
        self.piece(self.shapes.upright.clone(), material, place, life, grows);
    }

    /// The line of a cut, hanging in the air for an instant.
    pub fn gash(&mut self, at: Vec3, along: Vec3, long: f32, hue: Hue, life: f32) {
        let mut place = self.towards_camera(at);
        let seen = place.rotation.inverse() * along;
        place.rotate_local_z(seen.y.atan2(seen.x));
        let size = Vec3::new(long, long * 0.22, 1.0);
        let material = QiMaterial::new(Kind::Gash, hue);
        let grows = (size * 0.8, size);
        self.piece(self.shapes.upright.clone(), material, place, life, grows);
    }

    pub fn flash(&mut self, at: Vec3, hue: Hue, power: f32, life: f32) {
        self.commands.spawn((
            Flash {
                age: 0.0,
                life,
                power,
            },
            PointLight {
                color: hue.glow.into(),
                range: 16.0,
                intensity: 0.0,
                ..default()
            },
            Transform::from_translation(at),
        ));
    }
}

fn play(
    time: Res<Time>,
    mut pieces: Query<(
        Entity,
        &mut Piece,
        &MeshMaterial3d<QiMaterial>,
        &mut Transform,
    )>,
    mut flashes: Query<(Entity, &mut Flash, &mut PointLight)>,
    mut materials: ResMut<Assets<QiMaterial>>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    for (entity, mut piece, material, mut place) in &mut pieces {
        piece.age += dt;
        let through = piece.age / piece.life;
        if through >= 1.0 {
            commands.entity(entity).despawn();
            continue;
        }
        let (first, last) = piece.grows;
        place.scale = first.lerp(last, 1.0 - (1.0 - through).powi(3));
        if let Some(mut material) = materials.get_mut(&material.0) {
            material.shape.y = through;
        }
    }
    for (entity, mut flash, mut light) in &mut flashes {
        flash.age += dt;
        let left = 1.0 - flash.age / flash.life;
        if left <= 0.0 {
            commands.entity(entity).despawn();
        } else {
            light.intensity = flash.power * left * left;
        }
    }
}

fn follow(
    bodies: Query<&Transform, Without<Follows>>,
    mut pieces: Query<(&Follows, &mut Transform)>,
) {
    for (follows, mut place) in &mut pieces {
        if let Ok(body) = bodies.get(follows.0) {
            place.translation.x = body.translation.x;
            place.translation.z = body.translation.z;
        }
    }
}
