//! Turntable / orbit camera for inspecting the creature.
//!
//! Middle-mouse drag orbits (Blender-style); Shift + middle-mouse pans; the wheel
//! zooms while orbiting or panning. Right-drag also orbits. The left mouse button
//! and the plain scroll wheel are reserved for editing, so camera control never
//! fights the sculpting controls.

use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;

// In Bevy 0.19 `MouseMotion`/`MouseWheel` are buffered messages, read via `MessageReader`.

use super::skeleton::SPINE_Y;

/// Marks the single studio camera.
#[derive(Component)]
pub struct StudioCamera;

#[derive(Resource)]
pub struct OrbitCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub target: Vec3,
}

impl Default for OrbitCamera {
    fn default() -> Self {
        Self {
            yaw: std::f32::consts::FRAC_PI_4,
            pitch: -0.5,
            distance: 7.5,
            target: Vec3::new(0.0, SPINE_Y, 0.0),
        }
    }
}

const ORBIT_SENSITIVITY: f32 = 0.006;
const PAN_SENSITIVITY: f32 = 0.0016;
const ZOOM_STEP: f32 = 0.6;
const MIN_DISTANCE: f32 = 2.5;
const MAX_DISTANCE: f32 = 20.0;
const MIN_PITCH: f32 = -1.45;
const MAX_PITCH: f32 = 0.35;

pub fn orbit_camera(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut motion: MessageReader<MouseMotion>,
    mut wheel: MessageReader<MouseWheel>,
    mut orbit: ResMut<OrbitCamera>,
    mut cam_q: Query<&mut Transform, With<StudioCamera>>,
) {
    let shift = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let panning = mouse.pressed(MouseButton::Middle) && shift;
    let orbiting =
        !panning && (mouse.pressed(MouseButton::Right) || mouse.pressed(MouseButton::Middle));

    if orbiting || panning {
        let mut delta = Vec2::ZERO;
        for ev in motion.read() {
            delta += ev.delta;
        }

        let rot = Quat::from_euler(EulerRot::YXZ, orbit.yaw, orbit.pitch, 0.0);
        if panning {
            // Slide the look-at target across the camera's screen plane.
            let right = rot * Vec3::X;
            let up = rot * Vec3::Y;
            let scale = PAN_SENSITIVITY * orbit.distance;
            orbit.target += (-delta.x * right + delta.y * up) * scale;
        } else {
            orbit.yaw -= delta.x * ORBIT_SENSITIVITY;
            orbit.pitch = (orbit.pitch - delta.y * ORBIT_SENSITIVITY).clamp(MIN_PITCH, MAX_PITCH);
        }

        for ev in wheel.read() {
            orbit.distance = (orbit.distance - ev.y * ZOOM_STEP).clamp(MIN_DISTANCE, MAX_DISTANCE);
        }
    } else {
        motion.clear();
    }

    let Ok(mut transform) = cam_q.single_mut() else {
        return;
    };
    let rot = Quat::from_euler(EulerRot::YXZ, orbit.yaw, orbit.pitch, 0.0);
    let offset = rot * Vec3::new(0.0, 0.0, orbit.distance);
    transform.translation = orbit.target + offset;
    transform.look_at(orbit.target, Vec3::Y);
}
