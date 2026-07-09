use bevy::prelude::*;

pub use bevy_loose_items::{resolve_item_pushers, update_loose_items, ConveyorBelt, LooseItem};

use crate::{
    vegetation::VisualAssets,
    world::{Floater, IslandWorld},
};

pub fn spawn_item_prototypes(commands: &mut Commands, world: &IslandWorld, assets: &VisualAssets) {
    let belts = [
        (Vec2::new(-3.5, 1.35), Vec2::X, 3.3, 0.72, 1.55),
        (Vec2::new(-0.25, 1.35), Vec2::X, 2.6, 0.72, 1.25),
    ];
    for (center, direction, length, width, speed) in belts {
        spawn_conveyor(
            commands, world, assets, center, direction, length, width, speed,
        );
    }

    for (index, xz) in [
        Vec2::new(-4.55, 1.35),
        Vec2::new(-4.05, 1.05),
        Vec2::new(-3.80, 1.70),
        Vec2::new(-1.35, 1.35),
    ]
    .into_iter()
    .enumerate()
    {
        spawn_loose_item(commands, world, assets, xz, index as f32);
    }
}

fn spawn_loose_item(
    commands: &mut Commands,
    world: &IslandWorld,
    assets: &VisualAssets,
    xz: Vec2,
    seed: f32,
) {
    let yaw = (seed * 1.91).sin() * 0.35;
    commands.spawn((
        Name::new("Loose prototype item"),
        Mesh3d(assets.loose_item_mesh.clone()),
        MeshMaterial3d(assets.vertex_material.clone()),
        Transform::from_xyz(xz.x, world.surface_y(xz) + 0.22, xz.y)
            .with_rotation(Quat::from_rotation_y(yaw)),
        LooseItem::new(0.24, 0.9),
        Floater {
            clearance: 0.20,
            bob_amount: 0.04,
            bob_speed: 1.55,
            phase: xz.x * 0.41 + xz.y,
        },
    ));
}

fn spawn_conveyor(
    commands: &mut Commands,
    world: &IslandWorld,
    assets: &VisualAssets,
    center: Vec2,
    direction: Vec2,
    length: f32,
    width: f32,
    speed: f32,
) {
    let direction = direction.normalize_or_zero();
    let yaw = direction.y.atan2(direction.x);
    commands.spawn((
        Name::new("Straight conveyor belt"),
        Mesh3d(assets.conveyor_mesh.clone()),
        MeshMaterial3d(assets.vertex_material.clone()),
        Transform::from_xyz(center.x, world.surface_y(center) + 0.035, center.y)
            .with_rotation(Quat::from_rotation_y(-yaw))
            .with_scale(Vec3::new(length, 1.0, width)),
        ConveyorBelt::straight(direction, length, width, speed),
    ));
}
