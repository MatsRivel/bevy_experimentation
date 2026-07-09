use bevy::prelude::*;
use prototype_meshes::{
    make_bush_mesh, make_conveyor_mesh, make_dust_puff_mesh, make_grass_mesh,
    make_impact_ring_mesh, make_island_mesh, make_leaf_mesh, make_log_mesh, make_loose_item_mesh,
    make_ocean_mesh, make_player_mesh, make_slash_mesh, make_spark_mesh, make_squished_gnome_mesh,
    make_stump_mesh, make_tree_mesh, make_wood_chip_mesh,
};

use crate::{
    camera::{
        camera_mode_input, camera_zoom_input, follow_camera, spawn_camera, update_camera_focus,
        CameraFocus, CameraRig,
    },
    creature::CreaturePlugin,
    items::{resolve_item_pushers, spawn_item_prototypes, update_loose_items},
    online::{report_online_settings, OnlineSettings},
    player::{
        aim_player_with_cursor, animate_slashes, animate_visual_effects, attack_trees,
        draw_log_ties, spawn_player, sync_bind_xray, update_aim_cursor, update_flying_logs,
        update_log_interaction, update_logs, update_player_movement, AimCursor, LogInteraction,
    },
    vegetation::{spawn_vegetation, VisualAssets},
    world::{sync_floaters, IslandWorld, WATER_Y},
};

pub fn run() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.48, 0.69, 0.88)))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.86, 0.92, 1.0),
            brightness: 560.0,
            ..default()
        })
        .insert_resource(IslandWorld::new())
        .insert_resource(OnlineSettings::from_env())
        .init_resource::<AimCursor>()
        .init_resource::<CameraFocus>()
        .init_resource::<CameraRig>()
        .init_resource::<LogInteraction>()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Islands - Bevy Mesh Prototype".to_string(),
                resolution: (1440, 900).into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(CreaturePlugin)
        .add_systems(Startup, (setup_scene, report_online_settings))
        .add_systems(
            Update,
            (
                update_aim_cursor,
                aim_player_with_cursor,
                update_player_movement,
                resolve_item_pushers,
                update_log_interaction,
                update_camera_focus,
                update_flying_logs,
                camera_mode_input,
                camera_zoom_input,
                attack_trees,
                update_loose_items,
                update_logs,
                sync_floaters,
                sync_bind_xray,
                animate_slashes,
                animate_visual_effects,
                draw_log_ties,
                follow_camera,
            )
                .chain(),
        )
        .run();
}

fn setup_scene(
    mut commands: Commands,
    world: Res<IslandWorld>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let terrain_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        cull_mode: None,
        perceptual_roughness: 0.94,
        metallic: 0.0,
        ..default()
    });
    let water_material = materials.add(StandardMaterial {
        base_color: Color::srgba(0.08, 0.48, 0.72, 0.76),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.38,
        metallic: 0.0,
        ..default()
    });
    let vertex_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        cull_mode: None,
        perceptual_roughness: 0.86,
        metallic: 0.0,
        ..default()
    });
    let slash_material = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.9, 0.38, 0.62),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    });
    let effect_material = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    });
    let island_mesh = meshes.add(make_island_mesh(world.sim()));
    commands.spawn((
        Name::new("Procedural island mesh"),
        Mesh3d(island_mesh),
        MeshMaterial3d(terrain_material),
    ));

    let ocean_mesh = meshes.add(make_ocean_mesh(160.0, WATER_Y - 0.015));
    commands.spawn((
        Name::new("Large ocean mesh"),
        Mesh3d(ocean_mesh),
        MeshMaterial3d(water_material),
    ));

    let gnome_mesh = meshes.add(make_player_mesh());
    let assets = VisualAssets {
        vertex_material,
        slash_material,
        player_mesh: gnome_mesh.clone(),
        gnome_mesh,
        squished_gnome_mesh: meshes.add(make_squished_gnome_mesh()),
        tree_mesh: meshes.add(make_tree_mesh()),
        stump_mesh: meshes.add(make_stump_mesh()),
        log_mesh: meshes.add(make_log_mesh()),
        loose_item_mesh: meshes.add(make_loose_item_mesh()),
        conveyor_mesh: meshes.add(make_conveyor_mesh()),
        bush_mesh: meshes.add(make_bush_mesh()),
        grass_mesh: meshes.add(make_grass_mesh()),
        slash_mesh: meshes.add(make_slash_mesh()),
        effect_material,
        wood_chip_mesh: meshes.add(make_wood_chip_mesh()),
        leaf_mesh: meshes.add(make_leaf_mesh()),
        dust_puff_mesh: meshes.add(make_dust_puff_mesh()),
        impact_ring_mesh: meshes.add(make_impact_ring_mesh()),
        spark_mesh: meshes.add(make_spark_mesh()),
    };

    spawn_vegetation(&mut commands, &world, &assets);
    spawn_item_prototypes(&mut commands, &world, &assets);
    spawn_player(&mut commands, &world, &assets);
    spawn_camera(&mut commands, world.spawn_position());

    commands.insert_resource(assets);

    commands.spawn((
        DirectionalLight {
            illuminance: 14_000.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -1.1, -0.75, -0.35)),
    ));
}
