//! Pure data model for the creature skeleton.
//!
//! A creature is a set of [`Part`]s. Part 0 is always the spine. Additional
//! parts are branches (arms, legs, tails, ...) that attach to a joint on their
//! parent part. Every part is a chain of *joints* (ball joints) with a uniform
//! fleshy `radius` around the bones.
//!
//! All positions are world-space. Editing a part keeps the joints spaced at
//! roughly [`SEG_LEN`] apart, inserting or removing vertebrae as an endpoint is
//! dragged — this is what makes "pull to lengthen / push to shorten" work.

use bevy::prelude::Vec3;

/// Target spacing between vertebrae along a part.
pub const SEG_LEN: f32 = 0.5;
/// Largest allowed spacing before a segment is split / neighbours are pulled.
pub const MAX_SEG: f32 = SEG_LEN * 1.5;
/// Height of the editing plane the spine lives on.
pub const SPINE_Y: f32 = 1.4;
/// Minimum fleshy radius of a part.
pub const MIN_RADIUS: f32 = 0.12;
/// Maximum fleshy radius of a part.
pub const MAX_RADIUS: f32 = 1.2;

/// Stable identifier for a [`Part`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PartId(pub u32);

/// Which end of a part chain an interaction targets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Front,
    Back,
}

/// A cosmetic feature snapped onto a joint (eyes, mouth, feet, hands).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachKind {
    Eye,
    Mouth,
    Foot,
    Hand,
}

impl AttachKind {
    pub const ALL: [AttachKind; 4] = [
        AttachKind::Eye,
        AttachKind::Mouth,
        AttachKind::Foot,
        AttachKind::Hand,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            AttachKind::Eye => "Eye",
            AttachKind::Mouth => "Mouth",
            AttachKind::Foot => "Foot",
            AttachKind::Hand => "Hand",
        }
    }

    /// Default half-size of the feature in world units.
    pub fn default_size(&self) -> f32 {
        match self {
            AttachKind::Eye => 0.12,
            AttachKind::Mouth => 0.16,
            AttachKind::Foot => 0.22,
            AttachKind::Hand => 0.2,
        }
    }
}

/// A feature attached to a specific joint of a part. Rendered oriented along
/// `local_dir` (expressed in that joint's frame, so it follows the limb) and
/// pushed to the body surface, with an extra `roll` spin about that direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attachment {
    pub kind: AttachKind,
    pub part: PartId,
    pub joint: usize,
    pub size: f32,
    /// Placement direction in the joint's local frame (forward, side, up).
    /// `(1, 0, 0)` is straight out along the joint's outward direction.
    pub local_dir: Vec3,
    /// Spin about the placement direction, in radians.
    pub roll: f32,
    /// Extra distance out from (or into) the body surface, for stalks etc.
    pub offset: f32,
}

/// One editable chain of ball joints wrapped in a fleshy body.
#[derive(Clone, Debug)]
pub struct Part {
    pub id: PartId,
    /// Ordered joint positions, front → back. Always at least two.
    pub joints: Vec<Vec3>,
    /// Fleshy radius at each joint (same length as `joints`).
    pub radii: Vec<f32>,
    /// `Some((parent, joint_index))` when this part branches off another part.
    pub parent: Option<(PartId, usize)>,
    /// When `Some`, this part is a live mirror of the given source part across
    /// the spine's medial plane: it is regenerated from that source while spine
    /// symmetry is on, and gets "baked" (cleared to `None`) when symmetry is
    /// turned off so the copy stays.
    pub derived_from: Option<PartId>,
}

impl Part {
    /// Whether this part is a live mirror copy (not directly editable).
    pub fn is_derived(&self) -> bool {
        self.derived_from.is_some()
    }
    /// Index of the joint at the requested end.
    pub fn endpoint_index(&self, end: End) -> usize {
        match end {
            End::Front => 0,
            End::Back => self.joints.len() - 1,
        }
    }

    /// World position of the endpoint at the requested end.
    pub fn endpoint(&self, end: End) -> Vec3 {
        self.joints[self.endpoint_index(end)]
    }

    /// Outward direction at joint `i`: away from the body at the ends, or the
    /// local tangent for interior joints. Used to orient attachments.
    pub fn joint_outward(&self, i: usize) -> Vec3 {
        let n = self.joints.len();
        let dir = if n < 2 {
            Vec3::Z
        } else if i == 0 {
            self.joints[0] - self.joints[1]
        } else if i == n - 1 {
            self.joints[n - 1] - self.joints[n - 2]
        } else {
            self.joints[i + 1] - self.joints[i - 1]
        };
        dir.normalize_or_zero()
    }

    /// A stable orthonormal frame at joint `i`: `(forward, side, up)` where
    /// forward is the outward direction. Used to place attachments so they
    /// follow the limb as it is reshaped.
    pub fn joint_frame(&self, i: usize) -> (Vec3, Vec3, Vec3) {
        let mut forward = self.joint_outward(i);
        if forward.length_squared() < 1e-6 {
            forward = Vec3::Z;
        }
        let mut side = Vec3::Y.cross(forward);
        if side.length_squared() < 1e-6 {
            side = Vec3::X.cross(forward);
        }
        if side.length_squared() < 1e-6 {
            side = Vec3::X;
        }
        let side = side.normalize();
        let up = forward.cross(side).normalize();
        (forward, side, up)
    }

    /// Move an endpoint to `target`, inserting or removing vertebrae so segment
    /// spacing stays close to [`SEG_LEN`]. The endpoint is advanced in small
    /// sub-steps so that fast (or teleporting) drags retract/extend smoothly
    /// instead of folding the chain back on itself. Always keeps >= 2 joints.
    pub fn drag_endpoint(&mut self, end: End, target: Vec3) {
        let step_len = SEG_LEN * 0.35;
        loop {
            let current = self.endpoint(end);
            let to_target = target - current;
            let remaining = to_target.length();
            let next = if remaining <= step_len {
                target
            } else {
                current + to_target / remaining * step_len
            };
            self.step_endpoint(end, next);
            if remaining <= step_len {
                break;
            }
        }
    }

    /// Move the endpoint a single small step and apply at most one insert/remove.
    fn step_endpoint(&mut self, end: End, pos: Vec3) {
        match end {
            End::Front => {
                self.joints[0] = pos;
                let d = self.joints[0].distance(self.joints[1]);
                if d > SEG_LEN * 1.5 {
                    let dir = (self.joints[0] - self.joints[1]).normalize_or_zero();
                    let inserted = self.joints[1] + dir * SEG_LEN;
                    let r = (self.radii[0] + self.radii[1]) * 0.5;
                    self.joints.insert(1, inserted);
                    self.radii.insert(1, r);
                } else if d < SEG_LEN * 0.6 && self.joints.len() > 2 {
                    self.joints.remove(1);
                    self.radii.remove(1);
                }
            }
            End::Back => {
                let e = self.joints.len() - 1;
                self.joints[e] = pos;
                let d = self.joints[e].distance(self.joints[e - 1]);
                if d > SEG_LEN * 1.5 {
                    let dir = (self.joints[e] - self.joints[e - 1]).normalize_or_zero();
                    let inserted = self.joints[e - 1] + dir * SEG_LEN;
                    let r = (self.radii[e] + self.radii[e - 1]) * 0.5;
                    self.joints.insert(e, inserted);
                    self.radii.insert(e, r);
                } else if d < SEG_LEN * 0.6 && self.joints.len() > 2 {
                    self.joints.remove(e - 1);
                    self.radii.remove(e - 1);
                }
            }
        }
    }

    /// Squared distance from `point` to the closest bone segment of this part.
    pub fn distance_sq_to(&self, point: Vec3) -> f32 {
        let mut best = f32::INFINITY;
        for pair in self.joints.windows(2) {
            let d = distance_sq_point_segment(point, pair[0], pair[1]);
            if d < best {
                best = d;
            }
        }
        best
    }

    /// Largest fleshy radius among this part's joints.
    pub fn max_radius(&self) -> f32 {
        self.radii.iter().copied().fold(MIN_RADIUS, f32::max)
    }

    /// Thicken (or thin) a single joint, clamped to the allowed range.
    pub fn thicken_joint(&mut self, joint: usize, delta: f32) {
        if let Some(r) = self.radii.get_mut(joint) {
            *r = (*r + delta).clamp(MIN_RADIUS, MAX_RADIUS);
        }
    }

    /// Move `joint` to `target`, dragging neighbours along so no segment
    /// stretches past [`MAX_SEG`]. The chain stays connected ("tied together")
    /// and the joint count never changes.
    pub fn move_joint(&mut self, joint: usize, target: Vec3) {
        if joint >= self.joints.len() {
            return;
        }
        self.joints[joint] = target;
        // Pull neighbours toward the back, stopping once a segment fits.
        for k in (joint + 1)..self.joints.len() {
            let anchor = self.joints[k - 1];
            if self.joints[k].distance(anchor) > MAX_SEG {
                let dir = (self.joints[k] - anchor).normalize_or_zero();
                self.joints[k] = anchor + dir * MAX_SEG;
            } else {
                break;
            }
        }
        // Pull neighbours toward the front.
        for k in (0..joint).rev() {
            let anchor = self.joints[k + 1];
            if self.joints[k].distance(anchor) > MAX_SEG {
                let dir = (self.joints[k] - anchor).normalize_or_zero();
                self.joints[k] = anchor + dir * MAX_SEG;
            } else {
                break;
            }
        }
    }
}

fn distance_sq_point_segment(p: Vec3, a: Vec3, b: Vec3) -> f32 {
    let ab = b - a;
    let len_sq = ab.length_squared();
    if len_sq <= f32::EPSILON {
        return p.distance_squared(a);
    }
    let t = ((p - a).dot(ab) / len_sq).clamp(0.0, 1.0);
    p.distance_squared(a + ab * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spine() -> Part {
        Part {
            id: PartId(0),
            joints: vec![Vec3::new(0.0, SPINE_Y, -0.5), Vec3::new(0.0, SPINE_Y, 0.5)],
            radii: vec![0.35, 0.35],
            parent: None,
            derived_from: None,
        }
    }

    #[test]
    fn dragging_far_adds_vertebrae() {
        let mut p = spine();
        let start = p.joints.len();
        p.drag_endpoint(End::Back, Vec3::new(0.0, SPINE_Y, 3.0));
        assert!(p.joints.len() > start, "pulling should insert vertebrae");
    }

    #[test]
    fn dragging_back_in_removes_vertebrae() {
        let mut p = spine();
        p.drag_endpoint(End::Back, Vec3::new(0.0, SPINE_Y, 3.0));
        let long = p.joints.len();
        p.drag_endpoint(End::Back, Vec3::new(0.0, SPINE_Y, 0.6));
        assert!(p.joints.len() < long, "pushing back in should remove vertebrae");
    }

    #[test]
    fn never_drops_below_two_joints() {
        let mut p = spine();
        p.drag_endpoint(End::Back, p.joints[0]);
        assert!(p.joints.len() >= 2);
    }

    #[test]
    fn endpoint_lookup_matches_end() {
        let p = spine();
        assert_eq!(p.endpoint(End::Front), p.joints[0]);
        assert_eq!(p.endpoint(End::Back), *p.joints.last().unwrap());
    }

    #[test]
    fn radii_track_joints() {
        let mut p = spine();
        p.drag_endpoint(End::Back, Vec3::new(0.0, SPINE_Y, 3.0));
        assert_eq!(p.joints.len(), p.radii.len());
        p.drag_endpoint(End::Back, Vec3::new(0.0, SPINE_Y, 0.6));
        assert_eq!(p.joints.len(), p.radii.len());
    }

    #[test]
    fn moving_joint_pulls_neighbours() {
        let mut p = spine();
        p.drag_endpoint(End::Back, Vec3::new(0.0, SPINE_Y, 3.0));
        let mid = p.joints.len() / 2;
        let count = p.joints.len();
        p.move_joint(mid, Vec3::new(5.0, SPINE_Y, p.joints[mid].z));
        assert_eq!(p.joints.len(), count, "moving must not change joint count");
        assert!(p.joints[mid].distance(p.joints[mid + 1]) <= MAX_SEG + 1e-3);
        assert!(p.joints[mid].distance(p.joints[mid - 1]) <= MAX_SEG + 1e-3);
    }
}
