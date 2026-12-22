//! What the simulation looks like. Reads simulation state, never changes it.

mod character;
mod impact;
mod qi;
mod trail;

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    light::GlobalAmbientLight,
    math::Affine2,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

use crate::sim::{Facing, Platform, Position, PreviousFacing, PreviousPosition, Shape, Solid};

pub struct ViewPlugin;

impl Plugin for ViewPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb(0.10, 0.12, 0.16)))
            .insert_resource(GlobalAmbientLight {
                brightness: 300.0,
                ..default()
            })
            .add_plugins((character::plugin, impact::plugin, qi::plugin, trail::plugin))
            .add_observer(draw_solid)
            .add_systems(Startup, (spawn_light, spawn_platform))
            .add_systems(Update, (place_bodies, impact::shudder).chain());
    }
}

fn spawn_light(mut commands: Commands) {
    commands.spawn((
        Name::new("Sun"),
        DirectionalLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(6.0, 12.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn spawn_platform(
    mut commands: Commands,
    platform: Res<Platform>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    const THICKNESS: f32 = 0.5;
    /// Keeps the slab's top just below the tiled surface so they don't flicker.
    const GAP: f32 = 0.01;
    let size = platform.half_extents * 2.0;

    commands.spawn((
        Name::new("Platform"),
        Mesh3d(meshes.add(Cuboid::new(size.x, THICKNESS, size.y))),
        MeshMaterial3d(materials.add(Color::srgb(0.25, 0.27, 0.30))),
        Transform::from_xyz(0.0, -THICKNESS / 2.0 - GAP, 0.0),
    ));
    commands.spawn((
        Name::new("Platform surface"),
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, platform.half_extents))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(images.add(checkerboard())),
            // One texture repeat covers 2 x 2 tiles, making each tile 1 m wide.
            uv_transform: Affine2::from_scale(platform.half_extents),
            perceptual_roughness: 0.9,
            ..default()
        })),
    ));
}

/// A repeating 2 x 2 checker, so movement is easy to see.
fn checkerboard() -> Image {
    const LIGHT: [u8; 4] = [128, 136, 128, 255];
    const DARK: [u8; 4] = [104, 112, 106, 255];
    let mut image = Image::new(
        Extent3d {
            width: 2,
            height: 2,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        [LIGHT, DARK, DARK, LIGHT].concat(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::nearest()
    });
    image
}

fn place_bodies(
    fixed: Res<Time<Fixed>>,
    mut bodies: Query<(
        &Position,
        &PreviousPosition,
        &Facing,
        &PreviousFacing,
        &mut Transform,
    )>,
) {
    let alpha = fixed.overstep_fraction();
    for (position, previous_position, facing, previous_facing, mut transform) in &mut bodies {
        transform.translation = position.interpolated(*previous_position, alpha);
        transform.rotation = facing.interpolated(*previous_facing, alpha);
    }
}

fn draw_solid(
    added: On<Add<Solid>>,
    solids: Query<&Solid>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let entity = added.event().entity;
    let Ok(solid) = solids.get(entity) else {
        return;
    };
    let half = solid.size / 2.0;
    let (mesh, color) = match solid.shape {
        Shape::Block => (
            meshes.add(Cuboid::from_size(solid.size)),
            Color::srgb(0.42, 0.40, 0.38),
        ),
        Shape::Ramp => (
            meshes.add(Extrusion::new(
                Triangle2d::new(
                    Vec2::new(-half.x, -half.y),
                    Vec2::new(half.x, -half.y),
                    Vec2::new(half.x, half.y),
                ),
                solid.size.z,
            )),
            Color::srgb(0.50, 0.44, 0.34),
        ),
    };
    commands.entity(entity).insert((
        Mesh3d(mesh),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: color,
            perceptual_roughness: 0.9,
            ..default()
        })),
        Transform::from_translation(solid.centre).with_rotation(solid.rotation()),
    ));
}
