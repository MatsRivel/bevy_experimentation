//! A toy walk-cycle previewer. Toggling it on animates a *pose* (a throwaway
//! clone of the parts) without touching the edited creature: the body bobs up
//! and down while each leg's foot is solved with FABRIK inverse kinematics so
//! every joint keeps its original length.

use bevy::prelude::*;

use super::skeleton::{AttachKind, Part, PartId};
use super::Creature;

/// Movement-simulator state. When `enabled`, editing is paused and the creature
/// is rendered from an animated pose instead of its stored joints.
#[derive(Resource, Default)]
pub struct Sim {
    pub enabled: bool,
    pub time: f32,
}

/// Advance the simulation clock while it's running.
pub fn advance_sim(time: Res<Time>, mut sim: ResMut<Sim>) {
    if sim.enabled {
        sim.time += time.delta_secs();
    }
}

const STRIDE_FREQ: f32 = 3.0;
const BODY_BOB: f32 = 0.08;
const STRIDE: f32 = 0.26;
const LIFT: f32 = 0.16;

/// Build an animated pose for the given time. The whole body bobs vertically,
/// then each leg's foot is IK-solved back toward a stepping target near the
/// ground, so legs extend and compress while keeping their segment lengths.
pub fn pose_walk(creature: &Creature, t: f32) -> Vec<Part> {
    let mut parts = creature.parts.clone();
    let base = &creature.parts;

    // 1) Bob the entire body up and down (twice per stride).
    let bob = (t * STRIDE_FREQ * 2.0).sin() * BODY_BOB;
    for p in &mut parts {
        for j in &mut p.joints {
            j.y += bob;
        }
    }

    // Forward axis of the creature, taken from the spine's overall direction.
    let forward = base
        .iter()
        .find(|p| p.id == PartId(0))
        .map(|p| {
            let a = p.joints.first().copied().unwrap_or(Vec3::ZERO);
            let b = p.joints.last().copied().unwrap_or(Vec3::Z);
            (b - a).normalize_or_zero()
        })
        .filter(|v| v.length_squared() > 1e-6)
        .unwrap_or(Vec3::Z);

    // 2) Collect legs: any non-spine part carrying a foot, or that points down.
    let legs: Vec<PartId> = base
        .iter()
        .filter(|p| p.id != PartId(0))
        .filter(|p| {
            let has_foot = creature
                .attachments
                .iter()
                .any(|a| a.part == p.id && a.kind == AttachKind::Foot);
            let root_y = p.joints.first().map(|j| j.y).unwrap_or(0.0);
            let tip_y = p.joints.last().map(|j| j.y).unwrap_or(root_y);
            has_foot || tip_y < root_y - 0.05
        })
        .map(|p| p.id)
        .collect();

    // 3) Step each leg toward a gait target, keeping segment lengths.
    for (li, leg_id) in legs.iter().enumerate() {
        let Some(base_leg) = base.iter().find(|p| p.id == *leg_id) else {
            continue;
        };
        if base_leg.joints.len() < 2 {
            continue;
        }
        let lengths: Vec<f32> = base_leg
            .joints
            .windows(2)
            .map(|w| (w[1] - w[0]).length())
            .collect();
        let rest_foot = *base_leg.joints.last().unwrap();

        // Opposite legs (source vs. its mirror) march out of phase.
        let phase = t * STRIDE_FREQ + if li % 2 == 0 { 0.0 } else { std::f32::consts::PI };
        let lift = phase.sin().max(0.0) * LIFT;
        let along = phase.cos() * STRIDE;
        let mut target = rest_foot + forward * along + Vec3::Y * lift;
        target.y = target.y.max(0.05);

        let Some(leg) = parts.iter_mut().find(|p| p.id == *leg_id) else {
            continue;
        };
        let root = leg.joints[0];
        fabrik(&mut leg.joints, root, target, &lengths, 6);
    }

    parts
}

/// A minimal FABRIK solver: reach `target` from a pinned `root` while preserving
/// each `lengths[i]` segment. Runs a few forward/backward passes.
fn fabrik(joints: &mut [Vec3], root: Vec3, target: Vec3, lengths: &[f32], iters: usize) {
    let n = joints.len();
    if n < 2 || lengths.len() < n - 1 {
        return;
    }
    for _ in 0..iters {
        // Forward reach: pull the tip to the target, then chain back.
        joints[n - 1] = target;
        for i in (0..n - 1).rev() {
            let dir = safe_dir(joints[i] - joints[i + 1]);
            joints[i] = joints[i + 1] + dir * lengths[i];
        }
        // Backward reach: pin the root, then chain forward.
        joints[0] = root;
        for i in 1..n {
            let dir = safe_dir(joints[i] - joints[i - 1]);
            joints[i] = joints[i - 1] + dir * lengths[i - 1];
        }
    }
}

fn safe_dir(v: Vec3) -> Vec3 {
    let d = v.normalize_or_zero();
    if d.length_squared() < 1e-6 {
        Vec3::Y
    } else {
        d
    }
}
