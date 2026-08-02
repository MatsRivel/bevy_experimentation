//! Spore-like creature creator — the "creature phase" editor room.
//!
//! A creature is a spine plus branch limbs, each a chain of ball joints wrapped
//! in a translucent body. You drag endpoints to lengthen/shorten, Shift-drag any
//! joint to move it (neighbours follow), scroll to thicken a joint, and
//! right-click a joint to branch, attach features, or edit nodes. Optional spine
//! symmetry mirrors limbs across the body's medial plane.
#![allow(dead_code)]

mod camera;
mod interaction;
mod persist;
mod render;
mod scene;
mod simulate;
mod skeleton;
mod ui;

use bevy::prelude::*;

pub use skeleton::{AttachKind, Attachment, Part, PartId, SPINE_Y};

/// The creature being edited.
#[derive(Resource)]
pub struct Creature {
    /// All parts: the spine, user-drawn branches, and mirror copies. Mirror
    /// copies carry `derived_from`/`reflect` and are regenerated while their
    /// planes are active, then baked into plain parts when symmetry is disabled.
    pub parts: Vec<Part>,
    /// Cosmetic features (eyes, mouth, feet, hands) snapped onto joints.
    pub attachments: Vec<Attachment>,
    pub next_id: u32,
    /// Set whenever the geometry changes so meshes get rebuilt.
    pub dirty: bool,
}

impl Default for Creature {
    fn default() -> Self {
        let spine = Part {
            id: PartId(0),
            joints: vec![
                Vec3::new(0.0, SPINE_Y, -0.6),
                Vec3::new(0.0, SPINE_Y, 0.0),
                Vec3::new(0.0, SPINE_Y, 0.6),
            ],
            radii: vec![0.38, 0.38, 0.38],
            parent: None,
            derived_from: None,
        };
        Self {
            parts: vec![spine],
            attachments: Vec::new(),
            next_id: 1,
            dirty: true,
        }
    }
}

impl Creature {
    pub fn part(&self, id: PartId) -> Option<&Part> {
        self.parts.iter().find(|p| p.id == id)
    }

    pub fn part_mut(&mut self, id: PartId) -> Option<&mut Part> {
        self.parts.iter_mut().find(|p| p.id == id)
    }

    /// Sprout a new limb rooted at `joint` of `part_id`. The limb is a short
    /// two-joint chain the user can then drag out. If `sym` has active planes,
    /// a mirror copy is created per reflection at the same time.
    pub fn add_branch(&mut self, part_id: PartId, joint: usize, sym: &Symmetry) {
        let Some(parent) = self.part(part_id) else {
            return;
        };
        let n = parent.joints.len();
        let origin = parent.joints.get(joint).copied().unwrap_or(parent.joints[0]);
        let a = parent.joints[joint.saturating_sub(1)];
        let b = parent.joints[(joint + 1).min(n - 1)];
        let tangent = (b - a).normalize_or_zero();
        let mut side = Vec3::Y.cross(tangent);
        if side.length_squared() < 1e-5 {
            side = Vec3::X;
        }
        // Point the new limb out to the side and slightly down.
        let dir = (side.normalize() - Vec3::Y * 0.4).normalize_or_zero();
        let source_id = PartId(self.next_id);
        self.next_id += 1;
        let end = origin + dir * (skeleton::SEG_LEN * 1.6);
        let joints = vec![origin, end];
        let radii = vec![0.18, 0.18];
        self.parts.push(Part {
            id: source_id,
            joints: joints.clone(),
            radii: radii.clone(),
            parent: Some((part_id, joint)),
            derived_from: None,
        });

        // Mirror across the spine's medial plane when symmetry is on.
        if sym.spine {
            let reflected = self.reflect_across_spine(&joints);
            let id = PartId(self.next_id);
            self.next_id += 1;
            self.parts.push(Part {
                id,
                joints: reflected,
                radii: radii.clone(),
                parent: None,
                derived_from: Some(source_id),
            });
        }
        self.dirty = true;
    }

    /// Insert a node next to `joint` (splitting the segment toward a neighbour) so
    /// features can be placed more finely. Attachment joint indices shift to match.
    pub fn insert_node(&mut self, part_id: PartId, joint: usize) {
        let at = {
            let Some(p) = self.part_mut(part_id) else {
                return;
            };
            let n = p.joints.len();
            let (a, b, at) = if joint + 1 < n {
                (p.joints[joint], p.joints[joint + 1], joint + 1)
            } else if joint > 0 {
                (p.joints[joint - 1], p.joints[joint], joint)
            } else {
                return;
            };
            let ra = p.radii[at - 1];
            let rb = p.radii[at.min(n - 1)];
            p.joints.insert(at, (a + b) * 0.5);
            p.radii.insert(at, (ra + rb) * 0.5);
            at
        };
        for a in &mut self.attachments {
            if a.part == part_id && a.joint >= at {
                a.joint += 1;
            }
        }
        self.dirty = true;
    }

    /// Remove a single node from a part (keeps at least two). Attachments on that
    /// node are dropped and later indices shift down.
    pub fn delete_node(&mut self, part_id: PartId, joint: usize) {
        {
            let Some(p) = self.part_mut(part_id) else {
                return;
            };
            if p.joints.len() <= 2 || joint >= p.joints.len() {
                return;
            }
            p.joints.remove(joint);
            p.radii.remove(joint);
        }
        self.attachments
            .retain(|a| !(a.part == part_id && a.joint == joint));
        for a in &mut self.attachments {
            if a.part == part_id && a.joint > joint {
                a.joint -= 1;
            }
        }
        self.dirty = true;
    }

    /// Remove a branch part and every part descended from it. The spine (part 0)
    /// is never removed, so the creature can't be split in two.
    pub fn delete_subtree(&mut self, part_id: PartId) {
        if part_id == PartId(0) {
            return;
        }
        let mut remove = vec![part_id];
        let mut i = 0;
        while i < remove.len() {
            let cur = remove[i];
            for p in &self.parts {
                if let Some((parent, _)) = p.parent {
                    if parent == cur && !remove.contains(&p.id) {
                        remove.push(p.id);
                    }
                }
            }
            i += 1;
        }
        self.parts.retain(|p| !remove.contains(&p.id));
        self.prune_attachments();
        self.dirty = true;
    }

    /// Keep every branch's root joint stuck to its parent joint, translating the
    /// whole limb rigidly so limbs follow the spine when it's edited. Parents are
    /// always earlier in `parts` than their children, so one pass suffices.
    pub fn reattach_branches(&mut self) {
        for i in 0..self.parts.len() {
            if self.parts[i].is_derived() {
                continue;
            }
            let Some((parent_id, joint_idx)) = self.parts[i].parent else {
                continue;
            };
            let anchor = self
                .parts
                .iter()
                .find(|p| p.id == parent_id && !p.is_derived())
                .and_then(|p| p.joints.get(joint_idx).copied().or_else(|| p.joints.last().copied()));
            let Some(anchor) = anchor else {
                continue;
            };
            let delta = anchor - self.parts[i].joints[0];
            if delta.length_squared() > 1e-10 {
                for j in &mut self.parts[i].joints {
                    *j += delta;
                }
            }
        }
    }

    /// Update mirror copies: regenerate ones that are still live from their
    /// source by reflecting across the spine's medial plane, bake (detach) them
    /// when symmetry is off so they persist, and drop ones whose source is gone.
    pub fn sync_mirrors(&mut self, sym: &Symmetry) {
        let mut i = 0;
        while i < self.parts.len() {
            let Some(src_id) = self.parts[i].derived_from else {
                i += 1;
                continue;
            };
            if !sym.spine {
                // Bake: keep the geometry but make it an ordinary part.
                self.parts[i].derived_from = None;
                i += 1;
                continue;
            }
            let src = self
                .parts
                .iter()
                .find(|p| p.id == src_id && !p.is_derived())
                .map(|p| (p.joints.clone(), p.radii.clone()));
            match src {
                Some((joints, radii)) => {
                    let reflected = self.reflect_across_spine(&joints);
                    self.parts[i].joints = reflected;
                    self.parts[i].radii = radii;
                    i += 1;
                }
                None => {
                    self.parts.remove(i);
                }
            }
        }
        self.prune_attachments();
    }

    /// Reflect a chain of joints across the spine's medial plane, taken at the
    /// spine joint nearest the chain's root. This keeps mirrored limbs attached
    /// even when the spine is bent.
    pub fn reflect_across_spine(&self, joints: &[Vec3]) -> Vec<Vec3> {
        let (anchor, normal) =
            self.spine_medial_plane(joints.first().copied().unwrap_or(Vec3::ZERO));
        joints
            .iter()
            .map(|&p| p - 2.0 * (p - anchor).dot(normal) * normal)
            .collect()
    }

    /// The spine's left/right medial plane nearest `near`: `(point, unit_normal)`.
    /// The normal is horizontal (spine tangent × up), so mirroring swaps sides.
    pub fn spine_medial_plane(&self, near: Vec3) -> (Vec3, Vec3) {
        let Some(spine) = self.part(PartId(0)) else {
            return (Vec3::ZERO, Vec3::X);
        };
        let n = spine.joints.len();
        let mut idx = 0;
        let mut best = f32::INFINITY;
        for (i, &j) in spine.joints.iter().enumerate() {
            let d = j.distance_squared(near);
            if d < best {
                best = d;
                idx = i;
            }
        }
        let tangent = if n < 2 {
            Vec3::Z
        } else if idx == 0 {
            spine.joints[1] - spine.joints[0]
        } else if idx == n - 1 {
            spine.joints[n - 1] - spine.joints[n - 2]
        } else {
            spine.joints[idx + 1] - spine.joints[idx - 1]
        };
        let mut normal = tangent.cross(Vec3::Y);
        if normal.length_squared() < 1e-6 {
            normal = Vec3::X;
        }
        (spine.joints[idx], normal.normalize())
    }

    /// Attach a cosmetic feature to a joint. When `part_id` is a source part with
    /// active mirrors, the feature is copied onto each mirror too, so it stays
    /// after symmetry is baked off.
    pub fn add_attachment(&mut self, kind: AttachKind, part_id: PartId, joint: usize, sym: &Symmetry) {
        let size = kind.default_size();
        self.attachments.push(Attachment {
            kind,
            part: part_id,
            joint,
            size,
            local_dir: Vec3::X,
            roll: 0.0,
            offset: 0.0,
        });
        let mirror_ids: Vec<PartId> = self
            .parts
            .iter()
            .filter(|p| p.derived_from == Some(part_id) && sym.spine)
            .map(|p| p.id)
            .collect();
        for id in mirror_ids {
            self.attachments.push(Attachment {
                kind,
                part: id,
                joint,
                size,
                local_dir: Vec3::X,
                roll: 0.0,
                offset: 0.0,
            });
        }
        self.dirty = true;
    }

    /// World-space placement of an attachment: `(tip position, outward direction,
    /// size)`. `None` if its part/joint no longer exists.
    pub fn attachment_world(&self, index: usize) -> Option<(Vec3, Vec3, f32)> {
        attachment_world_on(&self.parts, self.attachments.get(index)?)
    }

    /// Drop attachments whose part or joint no longer exists.
    fn prune_attachments(&mut self) {
        let parts = &self.parts;
        self.attachments.retain(|a| {
            parts
                .iter()
                .any(|p| p.id == a.part && a.joint < p.joints.len())
        });
    }
}

/// World-space placement of an attachment against an arbitrary set of parts
/// (used both for the live creature and for animated poses): `(tip position,
/// outward direction, size)`. The tip sits `radius + offset` out from the joint.
pub fn attachment_world_on(parts: &[Part], a: &Attachment) -> Option<(Vec3, Vec3, f32)> {
    let part = parts.iter().find(|p| p.id == a.part)?;
    let &joint = part.joints.get(a.joint)?;
    let (f, s, u) = part.joint_frame(a.joint);
    let mut dir = (f * a.local_dir.x + s * a.local_dir.y + u * a.local_dir.z).normalize_or_zero();
    if dir.length_squared() < 1e-6 {
        dir = f;
    }
    let tip = joint + dir * (part.radii[a.joint] + a.offset);
    Some((tip, dir, a.size))
}

/// Whether egui wants the pointer this frame (so we don't edit through the UI).
#[derive(Resource, Default)]
pub struct UiWantsPointer(pub bool);

/// Bilateral symmetry across the spine's medial plane. When on, each new limb
/// gets a live mirror copy that follows the spine even when it bends.
#[derive(Resource, Default)]
pub struct Symmetry {
    pub spine: bool,
}

impl Symmetry {
    pub fn any(&self) -> bool {
        self.spine
    }
}

/// A specific joint on a part, used by the right-click context menu.
#[derive(Clone, Copy)]
pub struct JointRef {
    pub part: PartId,
    pub joint: usize,
}

/// The right-click joint menu, shown by the UI when `target` is set.
#[derive(Resource, Default)]
pub struct ContextMenu {
    pub target: Option<JointRef>,
    pub screen_pos: Vec2,
}

/// Last save/load message shown in the panel.
#[derive(Resource, Default)]
pub struct IoStatus(pub String);

pub struct CreatureCreatorPlugin;

impl Plugin for CreatureCreatorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Creature>()
            .init_resource::<UiWantsPointer>()
            .init_resource::<ContextMenu>()
            .init_resource::<Symmetry>()
            .init_resource::<simulate::Sim>()
            .init_resource::<IoStatus>()
            .init_resource::<interaction::EditState>()
            .init_resource::<interaction::Hover>()
            .init_resource::<camera::OrbitCamera>()
            .add_plugins(bevy_egui::EguiPlugin::default())
            .add_systems(Startup, (scene::setup_studio, render::init_assets))
            .add_systems(bevy_egui::EguiPrimaryContextPass, ui::creator_panel)
            .add_systems(
                Update,
                (
                    simulate::advance_sim,
                    interaction::update_hover,
                    interaction::drag_endpoints,
                    interaction::scroll_thickness,
                    interaction::context_menu_pick,
                    camera::orbit_camera,
                    render::rebuild_creature,
                    render::draw_outlines,
                )
                    .chain(),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source_branch(c: &Creature) -> &Part {
        c.parts
            .iter()
            .find(|p| p.parent.is_some() && !p.is_derived())
            .expect("a source branch")
    }

    #[test]
    fn branch_follows_parent_joint() {
        let mut c = Creature::default();
        c.add_branch(PartId(0), 1, &Symmetry::default());
        let branch = source_branch(&c).id;
        let before = c.part(branch).unwrap().joints[0];

        // Move the spine joint the branch hangs from.
        let shift = Vec3::new(1.0, 0.0, 0.5);
        c.part_mut(PartId(0)).unwrap().joints[1] += shift;
        c.reattach_branches();

        let after = c.part(branch).unwrap().joints[0];
        assert!((after - before - shift).length() < 1e-4);
    }

    #[test]
    fn branch_mirrors_at_draw_time() {
        let mut c = Creature::default();
        let sym = Symmetry { spine: true };
        c.add_branch(PartId(0), 1, &sym);

        let source = source_branch(&c);
        let mirror = c.parts.iter().find(|p| p.is_derived()).expect("a mirror");
        assert!((mirror.joints[1].x + source.joints[1].x).abs() < 1e-4);
        assert!((mirror.joints[1].z - source.joints[1].z).abs() < 1e-4);
    }

    #[test]
    fn active_mirror_follows_source() {
        let mut c = Creature::default();
        let sym = Symmetry { spine: true };
        c.add_branch(PartId(0), 1, &sym);
        let src_id = source_branch(&c).id;

        c.part_mut(src_id).unwrap().joints[1] += Vec3::new(0.5, 0.2, 0.0);
        c.sync_mirrors(&sym);

        let src = c.part(src_id).unwrap();
        let mirror = c.parts.iter().find(|p| p.is_derived()).unwrap();
        assert!((mirror.joints[1].x + src.joints[1].x).abs() < 1e-4);
        assert!((mirror.joints[1].y - src.joints[1].y).abs() < 1e-4);
    }

    #[test]
    fn disabling_symmetry_bakes_mirror() {
        let mut c = Creature::default();
        c.add_branch(
            PartId(0),
            1,
            &Symmetry { spine: true },
        );
        let count = c.parts.len();

        c.sync_mirrors(&Symmetry::default());

        assert_eq!(c.parts.len(), count, "mirror kept, not removed");
        assert!(c.parts.iter().all(|p| !p.is_derived()), "all baked");
    }

    #[test]
    fn attachment_mirrors_when_added() {
        let mut c = Creature::default();
        let sym = Symmetry { spine: true };
        c.add_branch(PartId(0), 1, &sym);
        let src_id = source_branch(&c).id;
        c.add_attachment(AttachKind::Foot, src_id, 1, &sym);
        // One on the source, one on its mirror.
        assert_eq!(c.attachments.len(), 2);
    }

    #[test]
    fn deleting_limb_prunes_attachments() {
        let mut c = Creature::default();
        c.add_branch(PartId(0), 1, &Symmetry::default());
        let src_id = source_branch(&c).id;
        c.add_attachment(AttachKind::Eye, src_id, 1, &Symmetry::default());
        assert_eq!(c.attachments.len(), 1);
        c.delete_subtree(src_id);
        assert!(c.attachments.is_empty(), "attachment removed with its limb");
    }

    #[test]
    fn spine_mirror_stays_attached_when_bent() {
        let mut c = Creature::default();
        // Bend the spine sideways so a flat-plane mirror would float in the air.
        c.part_mut(PartId(0)).unwrap().joints[1] += Vec3::new(0.6, 0.0, 0.0);
        let sym = Symmetry { spine: true };
        c.add_branch(PartId(0), 1, &sym);

        let src = source_branch(&c);
        let src_root = src.joints[0];
        let src_tip = src.joints[1];
        let mirror = c.parts.iter().find(|p| p.is_derived()).unwrap();
        // Mirror root sits on the same spine joint (attached, not floating).
        assert!(mirror.joints[0].distance(src_root) < 1e-4);
        // Mirror tip is reflected to the opposite side.
        assert!(mirror.joints[1].distance(src_tip) > 1e-3);
    }

    #[test]
    fn insert_node_adds_a_joint() {
        let mut c = Creature::default();
        let before = c.part(PartId(0)).unwrap().joints.len();
        c.insert_node(PartId(0), 1);
        let after = c.part(PartId(0)).unwrap().joints.len();
        assert_eq!(after, before + 1);
        assert_eq!(c.part(PartId(0)).unwrap().radii.len(), after);
    }

    #[test]
    fn delete_node_shifts_attachments() {
        let mut c = Creature::default();
        c.add_attachment(AttachKind::Eye, PartId(0), 2, &Symmetry::default());
        c.delete_node(PartId(0), 0);
        assert_eq!(c.attachments[0].joint, 1, "attachment index shifts down");
        assert_eq!(c.part(PartId(0)).unwrap().joints.len(), 2);
    }

    #[test]
    fn delete_node_keeps_minimum_two() {
        let mut c = Creature::default();
        c.delete_node(PartId(0), 0);
        c.delete_node(PartId(0), 0);
        assert_eq!(c.part(PartId(0)).unwrap().joints.len(), 2);
    }
}
