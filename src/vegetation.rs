use bevy::prelude::*;

use crate::world::{hash01, Floater, Island, IslandWorld, WATER_Y};

#[derive(Resource, Clone)]
pub struct VisualAssets {
    pub vertex_material: Handle<StandardMaterial>,
    pub slash_material: Handle<StandardMaterial>,
    pub player_mesh: Handle<Mesh>,
    pub gnome_mesh: Handle<Mesh>,
    pub squished_gnome_mesh: Handle<Mesh>,
    pub tree_mesh: Handle<Mesh>,
    pub stump_mesh: Handle<Mesh>,
    pub log_mesh: Handle<Mesh>,
    pub loose_item_mesh: Handle<Mesh>,
    pub conveyor_mesh: Handle<Mesh>,
    pub bush_mesh: Handle<Mesh>,
    pub grass_mesh: Handle<Mesh>,
    pub slash_mesh: Handle<Mesh>,
    pub effect_material: Handle<StandardMaterial>,
    pub wood_chip_mesh: Handle<Mesh>,
    pub leaf_mesh: Handle<Mesh>,
    pub dust_puff_mesh: Handle<Mesh>,
    pub impact_ring_mesh: Handle<Mesh>,
    pub spark_mesh: Handle<Mesh>,
}

#[derive(Component, Debug)]
pub struct Tree {
    pub hp: i32,
    pub radius: f32,
    pub base_yaw: f32,
    pub wobble: f32,
}

#[derive(Component)]
pub struct Bush;

#[derive(Component)]
pub struct Grass;

#[derive(Component, Debug)]
pub struct Gnome;

#[derive(Component, Debug, Clone, Copy)]
pub struct CrushableGnome {
    pub radius: f32,
}

#[derive(Component)]
pub struct SquishedGnome;

pub fn spawn_vegetation(commands: &mut Commands, world: &IslandWorld, assets: &VisualAssets) {
    for (island_index, island) in world.islands().iter().enumerate() {
        let tree_count = if island_index == 0 { 20 } else { 7 };
        let bush_count = if island_index == 0 { 24 } else { 9 };
        let grass_count = if island_index == 0 { 44 } else { 16 };

        scatter_trees(commands, world, assets, island, island_index, tree_count);
        scatter_bushes(commands, world, assets, island, island_index, bush_count);
        scatter_grass(commands, world, assets, island, island_index, grass_count);
        if island_index > 0 {
            scatter_gnomes(commands, world, assets, island, island_index, 2);
        }
    }
}

fn scatter_trees(
    commands: &mut Commands,
    world: &IslandWorld,
    assets: &VisualAssets,
    island: &Island,
    island_index: usize,
    count: usize,
) {
    for n in 0..count {
        let point = scatter_point(island, island_index, n, 0.18, 0.78);
        if !world.is_walkable(point, 0.7) || world.surface_y(point) < WATER_Y + 0.28 {
            continue;
        }

        let scale = 0.82 + hash01(island.seed, n as u32 + 611) * 0.38;
        let yaw = hash01(island.seed, n as u32 + 907) * std::f32::consts::TAU;
        commands.spawn((
            Name::new("Cuttable tree"),
            Mesh3d(assets.tree_mesh.clone()),
            MeshMaterial3d(assets.vertex_material.clone()),
            Transform::from_xyz(point.x, world.surface_y(point), point.y)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(scale)),
            Tree {
                hp: 3,
                radius: 0.38 * scale,
                base_yaw: yaw,
                wobble: 0.0,
            },
            Floater {
                clearance: 0.0,
                bob_amount: 0.035,
                bob_speed: 1.4,
                phase: island.seed + n as f32,
            },
        ));
    }
}

fn scatter_bushes(
    commands: &mut Commands,
    world: &IslandWorld,
    assets: &VisualAssets,
    island: &Island,
    island_index: usize,
    count: usize,
) {
    for n in 0..count {
        let point = scatter_point(island, island_index + 13, n, 0.24, 0.88);
        if !world.is_walkable(point, 0.35) {
            continue;
        }

        let scale = 0.62 + hash01(island.seed, n as u32 + 101) * 0.42;
        commands.spawn((
            Name::new("Bush"),
            Mesh3d(assets.bush_mesh.clone()),
            MeshMaterial3d(assets.vertex_material.clone()),
            Transform::from_xyz(point.x, world.surface_y(point), point.y)
                .with_rotation(Quat::from_rotation_y(
                    hash01(island.seed, n as u32 + 205) * std::f32::consts::TAU,
                ))
                .with_scale(Vec3::splat(scale)),
            Bush,
        ));
    }
}

fn scatter_grass(
    commands: &mut Commands,
    world: &IslandWorld,
    assets: &VisualAssets,
    island: &Island,
    island_index: usize,
    count: usize,
) {
    for n in 0..count {
        let point = scatter_point(island, island_index + 29, n, 0.10, 0.94);
        if !world.is_walkable(point, 0.18) {
            continue;
        }

        let scale = 0.72 + hash01(island.seed, n as u32 + 311) * 0.58;
        commands.spawn((
            Name::new("Grass clump"),
            Mesh3d(assets.grass_mesh.clone()),
            MeshMaterial3d(assets.vertex_material.clone()),
            Transform::from_xyz(point.x, world.surface_y(point) + 0.02, point.y)
                .with_rotation(Quat::from_rotation_y(
                    hash01(island.seed, n as u32 + 409) * std::f32::consts::TAU,
                ))
                .with_scale(Vec3::splat(scale)),
            Grass,
        ));
    }
}

fn scatter_gnomes(
    commands: &mut Commands,
    world: &IslandWorld,
    assets: &VisualAssets,
    island: &Island,
    island_index: usize,
    count: usize,
) {
    for n in 0..count {
        let point = scatter_point(island, island_index + 47, n, 0.22, 0.70);
        if !world.is_walkable(point, 0.34) {
            continue;
        }

        let yaw = hash01(island.seed, n as u32 + 701) * std::f32::consts::TAU;
        commands.spawn((
            Name::new("Idle island gnome"),
            Mesh3d(assets.gnome_mesh.clone()),
            MeshMaterial3d(assets.vertex_material.clone()),
            Transform::from_xyz(point.x, world.surface_y(point) + 0.48, point.y)
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(Vec3::splat(0.82)),
            Gnome,
            CrushableGnome { radius: 0.32 },
        ));
    }
}

fn scatter_point(
    island: &Island,
    island_index: usize,
    n: usize,
    min_radius: f32,
    max_radius: f32,
) -> Vec2 {
    let i = n as u32;
    let angle = hash01(island.seed + island_index as f32 * 5.17, i + 17) * std::f32::consts::TAU;
    let radius_t = min_radius
        + (max_radius - min_radius)
            * hash01(island.seed + island_index as f32 * 7.23, i + 43).sqrt();
    island.point_at(angle, radius_t)
}
