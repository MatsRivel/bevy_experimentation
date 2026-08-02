//! The studio "room" the creature is built in.

use bevy::prelude::*;

use super::camera::StudioCamera;
use super::skeleton::SPINE_Y;

pub fn setup_studio(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(ClearColor(Color::srgb(0.10, 0.12, 0.16)));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb(0.80, 0.86, 1.0),
        brightness: 320.0,
        ..default()
    });

    // Soft studio floor.
    let floor_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.20, 0.26),
        perceptual_roughness: 0.95,
        metallic: 0.0,
        ..default()
    });
    commands.spawn((
        Name::new("Studio floor"),
        Mesh3d(meshes.add(Plane3d::default().mesh().size(60.0, 60.0))),
        MeshMaterial3d(floor_mat),
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));

    // A raised podium the creature stands on, Spore-style.
    let podium_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.26, 0.29, 0.36),
        perceptual_roughness: 0.7,
        metallic: 0.1,
        ..default()
    });
    commands.spawn((
        Name::new("Podium"),
        Mesh3d(meshes.add(Cylinder {
            radius: 2.6,
            half_height: 0.1,
        })),
        MeshMaterial3d(podium_mat),
        Transform::from_xyz(0.0, 0.1, 0.0),
    ));

    // Key light.
    commands.spawn((
        Name::new("Key light"),
        DirectionalLight {
            illuminance: 11_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.95, 0.7, 0.0)),
    ));
    // Cool fill light.
    commands.spawn((
        Name::new("Fill light"),
        DirectionalLight {
            illuminance: 4_000.0,
            shadow_maps_enabled: false,
            color: Color::srgb(0.7, 0.82, 1.0),
            ..default()
        },
        Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -0.5, -1.9, 0.0)),
    ));

    // Camera, framed on the creature.
    let target = Vec3::new(0.0, SPINE_Y, 0.0);
    commands.spawn((
        Name::new("Studio camera"),
        StudioCamera,
        Camera3d::default(),
        Transform::from_xyz(5.0, SPINE_Y + 2.4, 5.0).looking_at(target, Vec3::Y),
    ));
}
