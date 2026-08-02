//! Rebuilds the visible creature: a translucent fleshy body (~20% opacity) with
//! solid ball-joint bones (~80% opacity) inside, plus gizmo silhouette outlines.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

use super::interaction::{Grab, Hover};
use super::skeleton::{AttachKind, End, Part, PartId};
use super::{Creature, Symmetry};

const RING: usize = 14;
const BONE_RADIUS_FACTOR: f32 = 0.42;
const CONNECTOR_RADIUS_FACTOR: f32 = 0.24;

/// Shared meshes/materials used while rebuilding creature pieces.
#[derive(Resource)]
pub struct CreatureAssets {
    unit_sphere: Handle<Mesh>,
    unit_cylinder: Handle<Mesh>,
    unit_cube: Handle<Mesh>,
    body_mat: Handle<StandardMaterial>,
    bone_mat: Handle<StandardMaterial>,
    eye_mat: Handle<StandardMaterial>,
    pupil_mat: Handle<StandardMaterial>,
    mouth_mat: Handle<StandardMaterial>,
    skin_mat: Handle<StandardMaterial>,
}

/// Marks the fleshy body mesh entity for a part (one per part).
#[derive(Component)]
pub struct BodyPiece(pub PartId);

/// Marks a bone piece (sphere joint or cylinder connector). Rebuilt each change.
#[derive(Component)]
pub struct BonePiece;

/// Marks an attachment piece (eye/mouth/foot/hand). Rebuilt each change.
#[derive(Component)]
pub struct AttachPiece;

pub fn init_assets(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let unit_sphere = meshes.add(Mesh::from(Sphere::new(1.0)));
    let unit_cylinder = meshes.add(Mesh::from(Cylinder {
        radius: 1.0,
        half_height: 0.5,
    }));
    let unit_cube = meshes.add(Mesh::from(Cuboid::new(1.0, 1.0, 1.0)));
    let body_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.88, 0.76, 0.66, 0.22),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        double_sided: true,
        perceptual_roughness: 0.6,
        ..default()
    });
    let bone_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.96, 0.94, 0.90, 0.85),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.5,
        ..default()
    });
    let eye_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.98, 0.98, 0.97),
        perceptual_roughness: 0.25,
        ..default()
    });
    let pupil_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.05, 0.05, 0.07),
        perceptual_roughness: 0.2,
        ..default()
    });
    let mouth_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.35, 0.08, 0.1),
        perceptual_roughness: 0.5,
        ..default()
    });
    let skin_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.82, 0.66, 0.55),
        perceptual_roughness: 0.6,
        ..default()
    });
    commands.insert_resource(CreatureAssets {
        unit_sphere,
        unit_cylinder,
        unit_cube,
        body_mat,
        bone_mat,
        eye_mat,
        pupil_mat,
        mouth_mat,
        skin_mat,
    });
}

pub fn rebuild_creature(
    mut creature: ResMut<Creature>,
    symmetry: Res<Symmetry>,
    sim: Res<super::simulate::Sim>,
    assets: Res<CreatureAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut commands: Commands,
    body_q: Query<(Entity, &BodyPiece, &Mesh3d)>,
    bone_q: Query<Entity, With<BonePiece>>,
    attach_q: Query<Entity, With<AttachPiece>>,
) {
    let animating = sim.enabled;
    if !creature.dirty && !animating {
        return;
    }

    // Real edits keep limbs stuck to the spine and refresh mirrors. During
    // simulation we leave the stored creature untouched and render a pose.
    if creature.dirty {
        creature.reattach_branches();
        creature.sync_mirrors(&symmetry);
    }
    let render_parts: Vec<Part> = if animating {
        super::simulate::pose_walk(&creature, sim.time)
    } else {
        creature.parts.clone()
    };

    // Rebuild bones and attachments from scratch (counts change constantly).
    for entity in bone_q.iter().chain(attach_q.iter()) {
        commands.entity(entity).despawn();
    }

    // Despawn bodies whose part no longer exists (deleted limbs, dropped mirrors).
    let ids: Vec<PartId> = render_parts.iter().map(|p| p.id).collect();
    for (entity, piece, _) in body_q.iter() {
        if !ids.contains(&piece.0) {
            commands.entity(entity).despawn();
        }
    }

    for part in &render_parts {
        // ── Body: reuse the existing mesh for this part if we have one ──────
        let mut updated = false;
        for (_entity, piece, mesh3d) in body_q.iter() {
            if piece.0 == part.id {
                if let Some(mut mesh) = meshes.get_mut(&mesh3d.0) {
                    *mesh = build_body_mesh(part);
                    updated = true;
                }
                break;
            }
        }
        if !updated {
            let handle = meshes.add(build_body_mesh(part));
            commands.spawn((
                Name::new(format!("Body {:?}", part.id)),
                BodyPiece(part.id),
                Mesh3d(handle),
                MeshMaterial3d(assets.body_mat.clone()),
                Transform::default(),
            ));
        }

        // ── Bones: a sphere at every joint, a connector between joints ──────
        for (i, &joint) in part.joints.iter().enumerate() {
            let bone_r = part.radii[i] * BONE_RADIUS_FACTOR;
            commands.spawn((
                BonePiece,
                Mesh3d(assets.unit_sphere.clone()),
                MeshMaterial3d(assets.bone_mat.clone()),
                Transform::from_translation(joint).with_scale(Vec3::splat(bone_r)),
            ));
        }
        for i in 0..part.joints.len().saturating_sub(1) {
            let (a, b) = (part.joints[i], part.joints[i + 1]);
            let diff = b - a;
            let len = diff.length();
            if len < 1e-4 {
                continue;
            }
            let conn_r = (part.radii[i] + part.radii[i + 1]) * 0.5 * CONNECTOR_RADIUS_FACTOR;
            let mid = (a + b) * 0.5;
            let rot = Quat::from_rotation_arc(Vec3::Y, diff / len);
            commands.spawn((
                BonePiece,
                Mesh3d(assets.unit_cylinder.clone()),
                MeshMaterial3d(assets.bone_mat.clone()),
                Transform {
                    translation: mid,
                    rotation: rot,
                    scale: Vec3::new(conn_r, len, conn_r),
                },
            ));
        }
    }

    // ── Attachments: eyes / mouth / feet / hands snapped onto joints ────────
    for a in &creature.attachments {
        if let Some((tip, dir, size)) = super::attachment_world_on(&render_parts, a) {
            // Draw a thin stalk when the feature is pushed off the surface.
            if a.offset.abs() > 0.05 {
                let surface = tip - dir * a.offset;
                spawn_stalk(&mut commands, &assets, surface, tip, size);
            }
            spawn_attachment(&mut commands, &assets, a.kind, tip, dir, a.roll, size);
        }
    }

    creature.dirty = false;
}

/// Spawn a thin skin-coloured stalk connecting the body surface to an attachment.
fn spawn_stalk(commands: &mut Commands, assets: &CreatureAssets, a: Vec3, b: Vec3, size: f32) {
    let diff = b - a;
    let len = diff.length();
    if len < 1e-4 {
        return;
    }
    let rot = Quat::from_rotation_arc(Vec3::Y, diff / len);
    let r = (size * 0.28).clamp(0.02, 0.08);
    commands.spawn((
        AttachPiece,
        Mesh3d(assets.unit_cylinder.clone()),
        MeshMaterial3d(assets.skin_mat.clone()),
        Transform {
            translation: (a + b) * 0.5,
            rotation: rot,
            scale: Vec3::new(r, len, r),
        },
    ));
}

/// Spawn the mesh(es) for one attachment at its surface position, oriented
/// outward along `dir` with an extra `roll` spin.
fn spawn_attachment(
    commands: &mut Commands,
    assets: &CreatureAssets,
    kind: AttachKind,
    base: Vec3,
    dir: Vec3,
    roll: f32,
    size: f32,
) {
    let out = if dir.length_squared() < 1e-6 {
        Vec3::Z
    } else {
        dir
    };
    let rot = Quat::from_axis_angle(out, roll) * Quat::from_rotation_arc(Vec3::Z, out);
    match kind {
        AttachKind::Eye => {
            commands.spawn((
                AttachPiece,
                Mesh3d(assets.unit_sphere.clone()),
                MeshMaterial3d(assets.eye_mat.clone()),
                Transform::from_translation(base).with_scale(Vec3::splat(size)),
            ));
            commands.spawn((
                AttachPiece,
                Mesh3d(assets.unit_sphere.clone()),
                MeshMaterial3d(assets.pupil_mat.clone()),
                Transform::from_translation(base + out * size * 0.65)
                    .with_scale(Vec3::splat(size * 0.5)),
            ));
        }
        AttachKind::Mouth => {
            commands.spawn((
                AttachPiece,
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.mouth_mat.clone()),
                Transform {
                    translation: base,
                    rotation: rot,
                    scale: Vec3::new(size * 2.2, size * 0.7, size * 0.5),
                },
            ));
        }
        AttachKind::Foot => {
            commands.spawn((
                AttachPiece,
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.skin_mat.clone()),
                Transform {
                    translation: base,
                    rotation: rot,
                    scale: Vec3::new(size * 1.4, size * 0.6, size * 2.2),
                },
            ));
        }
        AttachKind::Hand => {
            commands.spawn((
                AttachPiece,
                Mesh3d(assets.unit_cube.clone()),
                MeshMaterial3d(assets.skin_mat.clone()),
                Transform {
                    translation: base,
                    rotation: rot,
                    scale: Vec3::new(size * 1.8, size * 0.4, size * 1.4),
                },
            ));
        }
    }
}

/// Draw silhouette outlines and endpoint grab handles every frame.
pub fn draw_outlines(
    creature: Res<Creature>,
    symmetry: Res<Symmetry>,
    sim: Res<super::simulate::Sim>,
    hover: Res<Hover>,
    mut gizmos: Gizmos,
) {
    // While previewing the walk we hide editing gizmos so the pose reads cleanly.
    if sim.enabled {
        return;
    }
    let outline = Color::srgba(0.1, 0.05, 0.02, 0.9);
    let spine_line = Color::srgb(0.55, 0.75, 1.0);
    let handle = Color::srgb(1.0, 0.85, 0.3);

    // Outline every part (sources and mirrors) so the silhouette reads.
    for part in &creature.parts {
        gizmos.linestrip(part.joints.iter().copied(), spine_line);
        for i in 0..part.joints.len() {
            let (side, up) = ring_axes(&part.joints, i);
            gizmos.linestrip(ring_points(part.joints[i], side, up, part.radii[i]), outline);
        }
    }

    // Grab handles only on editable source endpoints.
    for part in &creature.parts {
        if part.is_derived() {
            continue;
        }
        for end in [End::Front, End::Back] {
            let i = part.endpoint_index(end);
            let (side, up) = ring_axes(&part.joints, i);
            let r = part.radii[i] * 0.55;
            gizmos.linestrip(ring_points(part.joints[i], side, up, r), handle);
        }
    }

    draw_symmetry_planes(&creature, &symmetry, &mut gizmos);
    draw_hover_highlight(&creature, &hover, &mut gizmos);
}

/// Draw a bright ring on whatever a left-click would grab right now.
fn draw_hover_highlight(creature: &Creature, hover: &Hover, gizmos: &mut Gizmos) {
    let hl = Color::srgb(0.35, 1.0, 0.55);
    match hover.grab {
        Some(Grab::End { part, end }) => {
            if let Some(p) = creature.part(part) {
                let i = p.endpoint_index(end);
                let (side, up) = ring_axes(&p.joints, i);
                gizmos.linestrip(ring_points(p.joints[i], side, up, p.radii[i] * 0.7), hl);
            }
        }
        Some(Grab::Joint { part, joint }) => {
            if let Some(p) = creature.part(part) {
                if let Some(&j) = p.joints.get(joint) {
                    let (side, up) = ring_axes(&p.joints, joint);
                    gizmos.linestrip(ring_points(j, side, up, p.radii[joint] * 0.7), hl);
                }
            }
        }
        Some(Grab::Attach { index }) => {
            if let Some((base, dir, size)) = creature.attachment_world(index) {
                let mut side = Vec3::Y.cross(dir);
                if side.length_squared() < 1e-6 {
                    side = Vec3::X.cross(dir);
                }
                let side = side.normalize_or_zero();
                let up = dir.cross(side).normalize_or_zero();
                gizmos.linestrip(ring_points(base, side, up, size * 1.4), hl);
            }
        }
        None => {}
    }
}

/// Draw the spine's medial plane as a vertical ribbon following the spine, so
/// the user can see the axis mirrored limbs reflect across even when it bends.
fn draw_symmetry_planes(creature: &Creature, symmetry: &Symmetry, gizmos: &mut Gizmos) {
    if !symmetry.spine {
        return;
    }
    let Some(spine) = creature.part(PartId(0)) else {
        return;
    };
    let color = Color::srgba(0.4, 0.8, 1.0, 0.3);
    let up = 0.9;
    let down = 0.5;
    let tops: Vec<Vec3> = spine.joints.iter().map(|&j| j + Vec3::Y * up).collect();
    let bottoms: Vec<Vec3> = spine.joints.iter().map(|&j| j - Vec3::Y * down).collect();
    gizmos.linestrip(tops.clone(), color);
    gizmos.linestrip(bottoms.clone(), color);
    for (t, b) in tops.iter().zip(bottoms.iter()) {
        gizmos.line(*b, *t, color);
    }
}

fn tangent(joints: &[Vec3], i: usize) -> Vec3 {
    let n = joints.len();
    let a = if i == 0 { joints[0] } else { joints[i - 1] };
    let b = if i == n - 1 { joints[n - 1] } else { joints[i + 1] };
    let t = (b - a).normalize_or_zero();
    if t == Vec3::ZERO {
        Vec3::Z
    } else {
        t
    }
}

/// Two orthonormal axes spanning the cross-section plane at joint `i`.
fn ring_axes(joints: &[Vec3], i: usize) -> (Vec3, Vec3) {
    let t = tangent(joints, i);
    let mut side = Vec3::Y.cross(t);
    if side.length_squared() < 1e-6 {
        side = Vec3::X;
    }
    let side = side.normalize();
    let up = t.cross(side).normalize();
    (side, up)
}

fn ring_points(center: Vec3, side: Vec3, up: Vec3, radius: f32) -> Vec<Vec3> {
    (0..=RING)
        .map(|k| {
            let ang = k as f32 / RING as f32 * std::f32::consts::TAU;
            center + (side * ang.cos() + up * ang.sin()) * radius
        })
        .collect()
}

/// Build the fleshy body tube for a part as a capped tube around its joints.
fn build_body_mesh(part: &Part) -> Mesh {
    let joints = &part.joints;
    let n = joints.len();

    let mut positions: Vec<[f32; 3]> = Vec::with_capacity(n * RING + 2);
    let mut normals: Vec<[f32; 3]> = Vec::with_capacity(n * RING + 2);
    let mut uvs: Vec<[f32; 2]> = Vec::with_capacity(n * RING + 2);
    let mut indices: Vec<u32> = Vec::new();

    for (i, &center) in joints.iter().enumerate() {
        let (side, up) = ring_axes(joints, i);
        // Gently round the ends so the tube reads like a body, not a pipe.
        let end_t = i as f32 / (n - 1).max(1) as f32;
        let taper = 0.45 + 0.55 * (std::f32::consts::PI * end_t).sin().max(0.35);
        let r = part.radii[i] * taper;
        for k in 0..RING {
            let ang = k as f32 / RING as f32 * std::f32::consts::TAU;
            let dir = side * ang.cos() + up * ang.sin();
            positions.push((center + dir * r).to_array());
            normals.push(dir.to_array());
            uvs.push([k as f32 / RING as f32, end_t]);
        }
    }

    for i in 0..n - 1 {
        for k in 0..RING {
            let k2 = (k + 1) % RING;
            let a = (i * RING + k) as u32;
            let b = (i * RING + k2) as u32;
            let c = ((i + 1) * RING + k2) as u32;
            let d = ((i + 1) * RING + k) as u32;
            indices.extend([a, d, c, a, c, b]);
        }
    }

    // Front cap.
    let front_center = positions.len() as u32;
    positions.push(joints[0].to_array());
    normals.push((-tangent(joints, 0)).to_array());
    uvs.push([0.5, 0.0]);
    for k in 0..RING {
        let k2 = (k + 1) % RING;
        indices.extend([front_center, k2 as u32, k as u32]);
    }

    // Back cap.
    let back_center = positions.len() as u32;
    let last = n - 1;
    positions.push(joints[last].to_array());
    normals.push(tangent(joints, last).to_array());
    uvs.push([0.5, 1.0]);
    let base = (last * RING) as u32;
    for k in 0..RING {
        let k2 = (k + 1) % RING;
        indices.extend([back_center, base + k as u32, base + k2 as u32]);
    }

    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    .with_inserted_indices(Indices::U32(indices))
}
