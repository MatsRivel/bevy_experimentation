use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiPrimaryContextPass};
use creature_genetics::{CreatureConfig, CreaturePose};

use crate::world::IslandWorld;

// ─── Resources ───────────────────────────────────────────────────────────────

/// The live, slider-driven gene values for the one creature.
#[derive(Resource)]
pub struct CreatureGenes(pub CreatureConfig);

impl Default for CreatureGenes {
    fn default() -> Self {
        Self(CreatureConfig::default())
    }
}

#[derive(Resource, Clone, Copy)]
pub struct CreaturePlacement {
    pub xz: Vec2,
}

// ─── Components ──────────────────────────────────────────────────────────────

/// Marks the creature body mesh entity.
#[derive(Component)]
pub struct CreatureBody;

/// Marks one leg segment mesh entity. `leg` is 0-3, `seg` is 0-based from hip.
#[derive(Component)]
pub struct CreatureLegSegment {
    pub leg: usize,
    pub seg: usize,
}

// ─── Plugin ──────────────────────────────────────────────────────────────────

pub struct CreaturePlugin;

impl Plugin for CreaturePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CreatureGenes>()
            .add_plugins(bevy_egui::EguiPlugin::default())
            .add_systems(Startup, (init_creature_placement, spawn_creature).chain())
            .add_systems(EguiPrimaryContextPass, creature_slider_ui)
            .add_systems(
                Update,
                (rebuild_creature_meshes, update_creature_pose).chain(),
            );
    }
}

// ─── Startup ─────────────────────────────────────────────────────────────────

fn init_creature_placement(mut commands: Commands, world: Res<IslandWorld>) {
    let spawn = world.spawn_position();
    commands.insert_resource(CreaturePlacement {
        xz: Vec2::new(spawn.x, spawn.z),
    });
}

fn spawn_creature(
    mut commands: Commands,
    genes: Res<CreatureGenes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let body_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.35, 0.20),
        perceptual_roughness: 0.8,
        ..default()
    });
    let leg_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.38, 0.25, 0.14),
        perceptual_roughness: 0.8,
        ..default()
    });

    let config = &genes.0;

    // Body — horizontal capsule
    commands.spawn((
        Name::new("Creature Body"),
        CreatureBody,
        Mesh3d(meshes.add(body_capsule(config))),
        MeshMaterial3d(body_mat),
        Transform::default(),
    ));

    // Leg segments
    let seg_count = config.legs.segment_count.max(2);
    for leg in 0..4 {
        for seg in 0..seg_count {
            commands.spawn((
                Name::new(format!("Leg{leg} Seg{seg}")),
                CreatureLegSegment { leg, seg },
                Mesh3d(meshes.add(leg_cylinder(config))),
                MeshMaterial3d(leg_mat.clone()),
                Transform::default(),
            ));
        }
    }
}

// ─── Slider UI ───────────────────────────────────────────────────────────────

fn creature_slider_ui(mut genes: ResMut<CreatureGenes>, mut contexts: EguiContexts) {
    let Ok(ctx) = contexts.ctx_mut() else {
        return;
    };
    let cfg = &mut genes.0;

    egui::Window::new("Creature Genes")
        .resizable(false)
        .show(ctx, |ui| {
            ui.heading("Body");
            ui.add(egui::Slider::new(&mut cfg.body.length, 0.5..=6.0).text("length"));
            ui.add(egui::Slider::new(&mut cfg.body.width, 0.3..=4.0).text("width"));
            ui.add(egui::Slider::new(&mut cfg.body.height, 0.2..=2.0).text("height"));

            ui.add_space(8.0);
            ui.heading("Legs");

            let seg_count_min = 2usize;
            let seg_count_max = 6usize;
            let mut seg = cfg.legs.segment_count;
            ui.add(
                egui::Slider::new(&mut seg, seg_count_min..=seg_count_max).text("segment_count"),
            );
            cfg.legs.segment_count = seg;

            ui.add(egui::Slider::new(&mut cfg.legs.length, 0.5..=6.0).text("length"));
            ui.add(
                egui::Slider::new(&mut cfg.legs.off_ground_height, 0.1..=5.0)
                    .text("off_ground_height"),
            );
            ui.add(
                egui::Slider::new(&mut cfg.legs.stance_width, 0.5..=5.0).text("stance_width"),
            );
            ui.add(
                egui::Slider::new(&mut cfg.legs.stance_length, 0.5..=5.0).text("stance_length"),
            );

            let max_h = cfg.legs.max_achievable_height(&cfg.body);
            let eff_h = cfg.legs.effective_height(&cfg.body);
            ui.add_space(4.0);
            ui.label(format!("max reachable height: {max_h:.2}"));
            ui.label(format!("effective height:     {eff_h:.2}"));
        });
}

// ─── Mesh rebuild when config changes ────────────────────────────────────────

/// Recreate meshes when body or leg dimensions change.
fn rebuild_creature_meshes(
    genes: Res<CreatureGenes>,
    body_q: Query<&Mesh3d, With<CreatureBody>>,
    seg_q: Query<(&Mesh3d, &CreatureLegSegment)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    mut materials: ResMut<Assets<StandardMaterial>>,
    // Track previous config to detect changes
    mut prev: Local<Option<CreatureConfig>>,
    all_legs_q: Query<Entity, With<CreatureLegSegment>>,
) {
    if !genes.is_changed() {
        return;
    }
    let config = &genes.0;

    // Update body mesh in-place
    if let Ok(mesh3d) = body_q.single() {
        if let Some(mesh) = meshes.get_mut(&mesh3d.0) {
            *mesh = body_capsule(config);
        }
    }

    // If segment count changed, despawn all leg segments and respawn them
    let needs_respawn = prev
        .map(|p| p.legs.segment_count != config.legs.segment_count)
        .unwrap_or(false);

    if needs_respawn {
        for e in all_legs_q.iter() {
            commands.entity(e).despawn();
        }
        let leg_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.38, 0.25, 0.14),
            perceptual_roughness: 0.8,
            ..default()
        });
        for leg in 0..4 {
            for seg in 0..config.legs.segment_count {
                commands.spawn((
                    Name::new(format!("Leg{leg} Seg{seg}")),
                    CreatureLegSegment { leg, seg },
                    Mesh3d(meshes.add(leg_cylinder(config))),
                    MeshMaterial3d(leg_mat.clone()),
                    Transform::default(),
                ));
            }
        }
    } else {
        // Just update existing meshes in-place
        for (mesh3d, _) in seg_q.iter() {
            if let Some(mesh) = meshes.get_mut(&mesh3d.0) {
                *mesh = leg_cylinder(config);
            }
        }
    }

    *prev = Some(*config);
}

// ─── Pose update ─────────────────────────────────────────────────────────────

fn update_creature_pose(
    genes: Res<CreatureGenes>,
    placement: Res<CreaturePlacement>,
    world: Res<IslandWorld>,
    mut body_q: Query<&mut Transform, (With<CreatureBody>, Without<CreatureLegSegment>)>,
    mut seg_q: Query<(&mut Transform, &CreatureLegSegment), Without<CreatureBody>>,
) {
    let config = &genes.0;
    let xz = placement.xz;
    let ground_y = world.surface_y(xz);
    let pose = CreaturePose::solve(config, Vec3::new(xz.x, 0.0, xz.y), ground_y);

    if let Ok(mut t) = body_q.single_mut() {
        t.translation = pose.body_center;
        t.rotation = Quat::IDENTITY;
    }

    for (mut t, seg_comp) in seg_q.iter_mut() {
        let leg_state = &pose.legs[seg_comp.leg];
        if seg_comp.seg >= leg_state.segments.len() {
            continue;
        }
        let segment = &leg_state.segments[seg_comp.seg];
        let mid = (segment.start + segment.end) * 0.5;
        let diff = segment.end - segment.start;
        let len = diff.length();
        t.translation = mid;
        if len > 0.001 {
            // Point the cylinder's Y axis along the segment direction
            t.rotation = Quat::from_rotation_arc(Vec3::Y, diff / len);
        }
        // Scale the cylinder to the actual segment length
        let seg_len = config.legs.segment_length();
        if seg_len > 0.001 {
            t.scale = Vec3::new(1.0, len / seg_len, 1.0);
        }
    }
}

// ─── Mesh helpers ────────────────────────────────────────────────────────────

fn body_capsule(config: &CreatureConfig) -> Mesh {
    let bc = &config.body;
    Mesh::from(Cuboid::new(bc.width, bc.height, bc.length))
}

fn leg_cylinder(config: &CreatureConfig) -> Mesh {
    let radius = config.body.width * 0.07;
    let seg_len = config.legs.segment_length();
    Mesh::from(Cylinder {
        radius,
        half_height: seg_len * 0.5,
    })
}
