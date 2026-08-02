//! Mouse editing: drag joints to reshape the creature, scroll to thicken.
//!
//! Dragging works from per-frame cursor *deltas* projected onto a plane parallel
//! to the screen, so movement follows the camera and never snaps. Without Shift
//! you grab an endpoint to lengthen / shorten a part; hold Shift to grab any
//! joint and move it, dragging its neighbours along like a chain.

use bevy::input::mouse::MouseWheel;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use super::camera::StudioCamera;
use super::simulate::Sim;
use super::skeleton::End;
use super::{ContextMenu, Creature, JointRef, PartId, UiWantsPointer};

const GRAB_RADIUS: f32 = 0.45;
const THICKEN_STEP: f32 = 0.04;
/// Radians of spin per pixel of horizontal drag while rolling an attachment.
const ROLL_DRAG: f32 = 0.01;
/// World units of in/out movement per wheel notch for an attachment.
const OFFSET_STEP: f32 = 0.05;
const MIN_JOINT_Y: f32 = 0.15;
const RIGHT_CLICK_SLOP: f32 = 6.0;

/// What the left button grabbed at press time (fixed for the whole drag).
#[derive(Clone, Copy, PartialEq)]
pub enum Grab {
    /// An endpoint being pulled to lengthen / shorten the part.
    End { part: PartId, end: End },
    /// Any joint being moved freely (neighbours follow).
    Joint { part: PartId, joint: usize },
    /// An attachment being slid across the body surface.
    Attach { index: usize },
}

/// Editing state that persists between frames.
#[derive(Resource, Default)]
pub struct EditState {
    /// What the left button is currently dragging.
    pub drag: Option<Grab>,
    /// Cursor position last frame (for relative-delta dragging).
    pub last_cursor: Option<Vec2>,
    /// Cursor position where the right button went down (click vs orbit).
    pub right_press: Option<Vec2>,
    /// Joint under the cursor when the right button went down.
    pub right_joint: Option<(PartId, usize)>,
}

/// What the cursor is currently targeting, so we can highlight it before a click.
#[derive(Resource, Default)]
pub struct Hover {
    pub grab: Option<Grab>,
}

fn ray_from(camera: &Camera, camera_transform: &GlobalTransform, cursor: Vec2) -> Option<Ray3d> {
    camera.viewport_to_world(camera_transform, cursor).ok()
}

fn cursor_ray(
    window: &Window,
    camera: &Camera,
    camera_transform: &GlobalTransform,
) -> Option<Ray3d> {
    ray_from(camera, camera_transform, window.cursor_position()?)
}

fn point_ray_dist_sq(point: Vec3, ray: &Ray3d) -> f32 {
    let dir = ray.direction.as_vec3();
    let t = (point - ray.origin).dot(dir).max(0.0);
    point.distance_squared(ray.origin + dir * t)
}

pub fn update_hover(
    keys: Res<ButtonInput<KeyCode>>,
    sim: Res<Sim>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<StudioCamera>>,
    mut hover: ResMut<Hover>,
    creature: Res<Creature>,
) {
    if sim.enabled {
        hover.grab = None;
        return;
    }
    let Ok(window) = windows.single() else {
        hover.grab = None;
        return;
    };
    let Ok((camera, camera_transform)) = cameras.single() else {
        return;
    };
    let Some(ray) = cursor_ray(window, camera, camera_transform) else {
        hover.grab = None;
        return;
    };

    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    hover.grab = pick_grab(&creature, &ray, shift);
}

pub fn drag_endpoints(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    sim: Res<Sim>,
    ui_wants: Res<UiWantsPointer>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<StudioCamera>>,
    mut edit: ResMut<EditState>,
    mut creature: ResMut<Creature>,
) {
    if sim.enabled {
        edit.drag = None;
        edit.last_cursor = None;
        return;
    }
    if mouse.just_released(MouseButton::Left) {
        edit.drag = None;
        edit.last_cursor = None;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Ok((camera, camera_transform)) = cameras.single() else {
        return;
    };
    let Some(ray) = cursor_ray(window, camera, camera_transform) else {
        return;
    };

    // Begin a drag. Shift grabs any joint (to move it); otherwise the nearest
    // endpoint (to lengthen / shorten).
    if mouse.just_pressed(MouseButton::Left) && !ui_wants.0 {
        let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
        edit.drag = pick_grab(&creature, &ray, shift);
        edit.last_cursor = window.cursor_position();
    }

    // Continue the active drag using this frame's cursor delta.
    if mouse.pressed(MouseButton::Left) {
        if let Some(grab) = edit.drag {
            let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
            match grab {
                // Plain drag slides the feature over the surface (rotates it about
                // the joint); Shift+drag rolls it about its own outward axis.
                Grab::Attach { index } => {
                    if shift {
                        if let (Some(prev), Some(curr)) =
                            (edit.last_cursor, window.cursor_position())
                        {
                            let dx = curr.x - prev.x;
                            if let Some(a) = creature.attachments.get_mut(index) {
                                a.roll += dx * ROLL_DRAG;
                                creature.dirty = true;
                            }
                        }
                    } else {
                        reposition_attachment(&mut creature, index, &ray);
                    }
                }
                _ => {
                    let prev_cursor = edit.last_cursor;
                    if let Some(anchor) = grab_anchor(&creature, grab) {
                        let delta =
                            cursor_delta(&ray, camera, camera_transform, anchor, prev_cursor);
                        if delta.length_squared() > 0.0 {
                            apply_grab(&mut creature, grab, anchor, delta);
                        }
                    }
                }
            }
        }
        edit.last_cursor = window.cursor_position();
    }
}

/// Pick what a left-press grabs: an attachment on the surface first (so it can
/// be rotated / rolled), then any joint with Shift, otherwise the nearest
/// endpoint.
fn pick_grab(creature: &Creature, ray: &Ray3d, shift: bool) -> Option<Grab> {
    if let Some(index) = pick_attachment(creature, ray) {
        return Some(Grab::Attach { index });
    }
    let mut best = f32::INFINITY;
    let mut pick = None;
    if shift {
        for part in &creature.parts {
            if part.is_derived() {
                continue;
            }
            for (i, &joint) in part.joints.iter().enumerate() {
                let d = point_ray_dist_sq(joint, ray);
                let reach = (part.radii[i] + 0.35).powi(2);
                if d < reach && d < best {
                    best = d;
                    pick = Some(Grab::Joint {
                        part: part.id,
                        joint: i,
                    });
                }
            }
        }
    } else {
        best = GRAB_RADIUS * GRAB_RADIUS;
        for part in &creature.parts {
            if part.is_derived() {
                continue;
            }
            for end in [End::Front, End::Back] {
                let d = point_ray_dist_sq(part.endpoint(end), ray);
                if d < best {
                    best = d;
                    pick = Some(Grab::End {
                        part: part.id,
                        end,
                    });
                }
            }
        }
    }
    pick
}

/// Current world position of whatever the drag grabbed.
fn grab_anchor(creature: &Creature, grab: Grab) -> Option<Vec3> {
    match grab {
        Grab::End { part, end } => creature.part(part).map(|p| p.endpoint(end)),
        Grab::Joint { part, joint } => {
            creature.part(part).and_then(|p| p.joints.get(joint).copied())
        }
        Grab::Attach { .. } => None,
    }
}

/// Nearest attachment to the cursor ray, if within its (small) reach.
fn pick_attachment(creature: &Creature, ray: &Ray3d) -> Option<usize> {
    let mut best = f32::INFINITY;
    let mut pick = None;
    for i in 0..creature.attachments.len() {
        if let Some((base, _dir, size)) = creature.attachment_world(i) {
            let d = point_ray_dist_sq(base, ray);
            let reach = (size * 1.7 + 0.05).powi(2);
            if d < reach && d < best {
                best = d;
                pick = Some(i);
            }
        }
    }
    pick
}

/// Direction from a sphere's centre to the first ray hit, or `None` on a miss.
fn ray_sphere_dir(ray: &Ray3d, center: Vec3, radius: f32) -> Option<Vec3> {
    let o = ray.origin - center;
    let d = ray.direction.as_vec3();
    let b = o.dot(d);
    let c = o.dot(o) - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let sqrt = disc.sqrt();
    let mut t = -b - sqrt;
    if t < 0.0 {
        t = -b + sqrt;
    }
    if t < 0.0 {
        return None;
    }
    Some(((ray.origin + d * t) - center).normalize_or_zero())
}

/// Slide an attachment across its joint's surface toward the cursor, keeping it
/// in contact. Stores the new direction in the joint's local frame so it follows
/// the limb afterwards.
fn reposition_attachment(creature: &mut Creature, index: usize, ray: &Ray3d) {
    let Some(a) = creature.attachments.get(index).copied() else {
        return;
    };
    let Some(part) = creature.part(a.part) else {
        return;
    };
    let Some(&joint) = part.joints.get(a.joint) else {
        return;
    };
    let radius = part.radii[a.joint];
    let (f, s, u) = part.joint_frame(a.joint);
    let world_dir = ray_sphere_dir(ray, joint, radius).unwrap_or_else(|| {
        // Ray missed the ball: aim at its closest point along the ray.
        let d = ray.direction.as_vec3();
        let t = (joint - ray.origin).dot(d).max(0.0);
        ((ray.origin + d * t) - joint).normalize_or_zero()
    });
    let mut local = Vec3::new(world_dir.dot(f), world_dir.dot(s), world_dir.dot(u)).normalize_or_zero();
    if local.length_squared() < 1e-6 {
        local = Vec3::X;
    }
    if let Some(a) = creature.attachments.get_mut(index) {
        a.local_dir = local;
    }
    creature.dirty = true;
}

/// This frame's cursor movement, projected onto the screen-parallel plane
/// through `anchor` (so it's a world-space delta at the joint's depth).
fn cursor_delta(
    ray: &Ray3d,
    camera: &Camera,
    camera_transform: &GlobalTransform,
    anchor: Vec3,
    prev_cursor: Option<Vec2>,
) -> Vec3 {
    let forward = camera_transform.forward().as_vec3();
    let plane = InfinitePlane3d::new(Dir3::new(forward).unwrap_or(Dir3::Z));
    let Some(curr) = ray.plane_intersection_point(anchor, plane) else {
        return Vec3::ZERO;
    };
    let prev = prev_cursor
        .and_then(|c| ray_from(camera, camera_transform, c))
        .and_then(|r| r.plane_intersection_point(anchor, plane));
    match prev {
        Some(prev) => curr - prev,
        None => Vec3::ZERO,
    }
}

/// Apply a drag delta to the grabbed part.
fn apply_grab(creature: &mut Creature, grab: Grab, anchor: Vec3, delta: Vec3) {
    match grab {
        Grab::End { part, end } => {
            if let Some(p) = creature.part_mut(part) {
                p.drag_endpoint(end, anchor + delta);
                creature.dirty = true;
            }
        }
        Grab::Joint { part, joint } => {
            let mut target = anchor + delta;
            target.y = target.y.max(MIN_JOINT_Y);
            if let Some(p) = creature.part_mut(part) {
                p.move_joint(joint, target);
                creature.dirty = true;
            }
        }
        Grab::Attach { .. } => {}
    }
}

pub fn scroll_thickness(
    mut wheel: MessageReader<MouseWheel>,
    mouse: Res<ButtonInput<MouseButton>>,
    sim: Res<Sim>,
    ui_wants: Res<UiWantsPointer>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<StudioCamera>>,
    mut creature: ResMut<Creature>,
) {
    // While the right/middle button orbits/zooms the camera, leave the wheel alone.
    if sim.enabled || mouse.pressed(MouseButton::Right) || mouse.pressed(MouseButton::Middle) || ui_wants.0 {
        wheel.clear();
        return;
    }

    let mut scroll = 0.0;
    for ev in wheel.read() {
        scroll += ev.y;
    }
    if scroll == 0.0 {
        return;
    }

    let Ok(window) = windows.single() else {
        return;
    };
    let Ok((camera, camera_transform)) = cameras.single() else {
        return;
    };
    let Some(ray) = cursor_ray(window, camera, camera_transform) else {
        return;
    };

    // Scrolling over an attachment pushes it out from / into the surface (stalks).
    if let Some(index) = pick_attachment(&creature, &ray) {
        if let Some(a) = creature.attachments.get(index).copied() {
            let radius = creature
                .part(a.part)
                .and_then(|p| p.radii.get(a.joint).copied())
                .unwrap_or(0.2);
            if let Some(am) = creature.attachments.get_mut(index) {
                am.offset = (am.offset + scroll * OFFSET_STEP).clamp(-radius * 0.8, 2.5);
                creature.dirty = true;
            }
        }
        return;
    }

    // Thicken only the single joint nearest the cursor.
    let mut best = f32::INFINITY;
    let mut pick = None;
    for part in &creature.parts {
        if part.is_derived() {
            continue;
        }
        for (i, &joint) in part.joints.iter().enumerate() {
            let d = point_ray_dist_sq(joint, &ray);
            let reach = (part.radii[i] + 0.45).powi(2);
            if d < reach && d < best {
                best = d;
                pick = Some((part.id, i));
            }
        }
    }
    let Some((id, joint)) = pick else {
        return;
    };
    if let Some(part) = creature.part_mut(id) {
        part.thicken_joint(joint, scroll * THICKEN_STEP);
        creature.dirty = true;
    }
}

/// Detect a right-click (press + release without an orbit drag) on a joint and
/// open the context menu there.
pub fn context_menu_pick(
    mouse: Res<ButtonInput<MouseButton>>,
    sim: Res<Sim>,
    ui_wants: Res<UiWantsPointer>,
    windows: Query<&Window, With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<StudioCamera>>,
    mut edit: ResMut<EditState>,
    mut menu: ResMut<ContextMenu>,
    creature: Res<Creature>,
) {
    if sim.enabled {
        return;
    }
    let Ok(window) = windows.single() else {
        return;
    };
    let Ok((camera, camera_transform)) = cameras.single() else {
        return;
    };

    if mouse.just_pressed(MouseButton::Right) {
        edit.right_press = window.cursor_position();
        edit.right_joint = None;
        if let Some(ray) = cursor_ray(window, camera, camera_transform) {
            let mut best = f32::INFINITY;
            for part in &creature.parts {
                if part.is_derived() {
                    continue;
                }
                for (i, &joint) in part.joints.iter().enumerate() {
                    let d = point_ray_dist_sq(joint, &ray);
                    let reach = (part.radii[i] + 0.3).powi(2);
                    if d < reach && d < best {
                        best = d;
                        edit.right_joint = Some((part.id, i));
                    }
                }
            }
        }
    }

    if mouse.just_released(MouseButton::Right) {
        if let (Some(press), Some((part, joint)), Some(cursor)) =
            (edit.right_press, edit.right_joint, window.cursor_position())
        {
            if press.distance(cursor) < RIGHT_CLICK_SLOP && !ui_wants.0 {
                menu.target = Some(JointRef { part, joint });
                menu.screen_pos = cursor;
            }
        }
        edit.right_press = None;
        edit.right_joint = None;
    }
}
