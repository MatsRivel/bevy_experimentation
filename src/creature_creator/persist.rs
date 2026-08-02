//! Save/load the creature to a small JSON file. We convert to plain-typed
//! snapshot structs (`[f32; 3]`, `u32`) so we don't depend on glam's serde
//! feature being enabled.

use std::fs;

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::skeleton::{AttachKind, Attachment, Part, PartId};
use super::Creature;

/// Where the creature is written, relative to the working directory.
pub const SAVE_PATH: &str = "creature.json";

#[derive(Serialize, Deserialize)]
struct PartSave {
    id: u32,
    joints: Vec<[f32; 3]>,
    radii: Vec<f32>,
    parent: Option<(u32, usize)>,
    derived_from: Option<u32>,
}

#[derive(Serialize, Deserialize)]
struct AttachSave {
    kind: u8,
    part: u32,
    joint: usize,
    size: f32,
    local_dir: [f32; 3],
    roll: f32,
    offset: f32,
}

#[derive(Serialize, Deserialize)]
struct CreatureSave {
    next_id: u32,
    parts: Vec<PartSave>,
    attachments: Vec<AttachSave>,
}

fn kind_to_u8(k: AttachKind) -> u8 {
    match k {
        AttachKind::Eye => 0,
        AttachKind::Mouth => 1,
        AttachKind::Foot => 2,
        AttachKind::Hand => 3,
    }
}

fn u8_to_kind(v: u8) -> AttachKind {
    match v {
        1 => AttachKind::Mouth,
        2 => AttachKind::Foot,
        3 => AttachKind::Hand,
        _ => AttachKind::Eye,
    }
}

fn v(p: Vec3) -> [f32; 3] {
    [p.x, p.y, p.z]
}

fn u(a: [f32; 3]) -> Vec3 {
    Vec3::new(a[0], a[1], a[2])
}

/// Serialize the creature to [`SAVE_PATH`]. Returns a human-readable error.
pub fn save(creature: &Creature) -> Result<(), String> {
    let snapshot = CreatureSave {
        next_id: creature.next_id,
        parts: creature
            .parts
            .iter()
            .map(|p| PartSave {
                id: p.id.0,
                joints: p.joints.iter().map(|&j| v(j)).collect(),
                radii: p.radii.clone(),
                parent: p.parent.map(|(id, j)| (id.0, j)),
                derived_from: p.derived_from.map(|id| id.0),
            })
            .collect(),
        attachments: creature
            .attachments
            .iter()
            .map(|a| AttachSave {
                kind: kind_to_u8(a.kind),
                part: a.part.0,
                joint: a.joint,
                size: a.size,
                local_dir: v(a.local_dir),
                roll: a.roll,
                offset: a.offset,
            })
            .collect(),
    };
    let json = serde_json::to_string_pretty(&snapshot).map_err(|e| e.to_string())?;
    fs::write(SAVE_PATH, json).map_err(|e| e.to_string())
}

/// Replace the creature with the contents of [`SAVE_PATH`].
pub fn load(creature: &mut Creature) -> Result<(), String> {
    let json = fs::read_to_string(SAVE_PATH).map_err(|e| e.to_string())?;
    let snapshot: CreatureSave = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    creature.parts = snapshot
        .parts
        .into_iter()
        .map(|p| Part {
            id: PartId(p.id),
            joints: p.joints.into_iter().map(u).collect(),
            radii: p.radii,
            parent: p.parent.map(|(id, j)| (PartId(id), j)),
            derived_from: p.derived_from.map(PartId),
        })
        .collect();
    creature.attachments = snapshot
        .attachments
        .into_iter()
        .map(|a| Attachment {
            kind: u8_to_kind(a.kind),
            part: PartId(a.part),
            joint: a.joint,
            size: a.size,
            local_dir: u(a.local_dir),
            roll: a.roll,
            offset: a.offset,
        })
        .collect();
    creature.next_id = snapshot.next_id;
    creature.dirty = true;
    Ok(())
}
