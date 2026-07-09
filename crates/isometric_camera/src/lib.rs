use bevy::{camera::ScalingMode, input::mouse::MouseWheel, prelude::*};

const CAMERA_OFFSET: Vec3 = Vec3::new(15.8, 19.5, 15.8);
const CAMERA_ZOOM_STEP: f32 = 0.09;
const CAMERA_MIN_ZOOM: f32 = 0.62;
const CAMERA_MAX_ZOOM: f32 = 1.28;
const SHOULDER_DISTANCE_STEP: f32 = 0.35;
const SHOULDER_MIN_DISTANCE: f32 = 3.2;
const SHOULDER_MAX_DISTANCE: f32 = 8.5;
const SHOULDER_HEIGHT: f32 = 2.2;
const SHOULDER_SIDE: f32 = 0.72;
const SHOULDER_FOV: f32 = 58.0_f32.to_radians();
const FIRST_PERSON_EYE_HEIGHT: f32 = 0.62;
const FIRST_PERSON_FORWARD_OFFSET: f32 = 0.18;
const FIRST_PERSON_LOOK_AHEAD: f32 = 2.0;
const DEFAULT_LOOK_PITCH: f32 = -0.08;

#[derive(Component)]
pub struct MainCamera;

#[derive(Resource, Debug)]
pub struct CameraRig {
    pub zoom: f32,
    pub zoom_input_enabled: bool,
    pub shoulder_distance: f32,
    pub mode: CameraMode,
}

impl Default for CameraRig {
    fn default() -> Self {
        Self {
            zoom: 1.0,
            zoom_input_enabled: true,
            shoulder_distance: 5.4,
            mode: CameraMode::Isometric,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraMode {
    Isometric,
    Shoulder,
    FirstPerson,
}

impl CameraMode {
    pub fn next(self) -> Self {
        match self {
            Self::Isometric => Self::Shoulder,
            Self::Shoulder => Self::FirstPerson,
            Self::FirstPerson => Self::Isometric,
        }
    }
}

#[derive(Resource, Debug, Clone, Copy)]
pub struct CameraFocus {
    pub target: Vec3,
    pub heading: f32,
    pub pitch: f32,
    pub zoom_override: Option<f32>,
    pub mode_override: Option<CameraMode>,
}

impl CameraFocus {
    pub fn new(target: Vec3) -> Self {
        Self {
            target,
            heading: 0.0,
            pitch: DEFAULT_LOOK_PITCH,
            zoom_override: None,
            mode_override: None,
        }
    }
}

impl Default for CameraFocus {
    fn default() -> Self {
        Self::new(Vec3::ZERO)
    }
}

pub fn spawn_camera(commands: &mut Commands, focus: Vec3) {
    commands.spawn((
        Camera3d::default(),
        camera_transform(Vec3::new(focus.x, 0.0, focus.z)),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedVertical {
                viewport_height: 23.5,
            },
            scale: 1.0,
            ..OrthographicProjection::default_3d()
        }),
        MainCamera,
    ));
}

pub fn camera_mode_input(keyboard: Res<ButtonInput<KeyCode>>, mut rig: ResMut<CameraRig>) {
    if keyboard.just_pressed(KeyCode::KeyV) {
        rig.mode = rig.mode.next();
    }
}

pub fn camera_zoom_input(mut mouse_wheel: MessageReader<MouseWheel>, mut rig: ResMut<CameraRig>) {
    if !rig.zoom_input_enabled {
        let _ = mouse_wheel.read().count();
        return;
    }

    let scroll_delta: f32 = mouse_wheel.read().map(|event| event.y).sum();
    if scroll_delta.abs() <= f32::EPSILON {
        return;
    }

    match rig.mode {
        CameraMode::Isometric => {
            rig.zoom = (rig.zoom - scroll_delta * CAMERA_ZOOM_STEP)
                .clamp(CAMERA_MIN_ZOOM, CAMERA_MAX_ZOOM);
        }
        CameraMode::Shoulder => {
            rig.shoulder_distance = (rig.shoulder_distance - scroll_delta * SHOULDER_DISTANCE_STEP)
                .clamp(SHOULDER_MIN_DISTANCE, SHOULDER_MAX_DISTANCE);
        }
        CameraMode::FirstPerson => {}
    }
}

pub fn follow_camera(
    time: Res<Time>,
    rig: Res<CameraRig>,
    focus: Res<CameraFocus>,
    mut cameras: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    let Ok((mut camera, mut projection)) = cameras.single_mut() else {
        return;
    };

    let target = Vec3::new(focus.target.x, 0.0, focus.target.z);
    let target_zoom = focus.zoom_override.unwrap_or(rig.zoom);
    let mode = focus.mode_override.unwrap_or(rig.mode);
    let desired = match mode {
        CameraMode::Isometric => camera_transform(target),
        CameraMode::Shoulder => {
            shoulder_camera_transform(focus.target, focus.heading, focus.pitch, &rig)
        }
        CameraMode::FirstPerson => {
            first_person_camera_transform(focus.target, focus.heading, focus.pitch)
        }
    };
    let blend = match mode {
        CameraMode::Isometric => 1.0 - (-7.5 * time.delta_secs()).exp(),
        CameraMode::Shoulder | CameraMode::FirstPerson => 1.0,
    };
    camera.translation = camera.translation.lerp(desired.translation, blend);
    camera.rotation = camera.rotation.slerp(desired.rotation, blend);

    match (mode, &mut *projection) {
        (CameraMode::Isometric, Projection::Orthographic(orthographic)) => {
            orthographic.scale = orthographic.scale.lerp(target_zoom, blend);
        }
        (CameraMode::Isometric, projection) => {
            *projection = Projection::Orthographic(OrthographicProjection {
                scaling_mode: ScalingMode::FixedVertical {
                    viewport_height: 23.5,
                },
                scale: target_zoom,
                ..OrthographicProjection::default_3d()
            });
        }
        (CameraMode::Shoulder | CameraMode::FirstPerson, Projection::Perspective(perspective)) => {
            perspective.fov += (SHOULDER_FOV - perspective.fov) * blend;
        }
        (CameraMode::Shoulder | CameraMode::FirstPerson, projection) => {
            *projection = Projection::Perspective(PerspectiveProjection {
                fov: SHOULDER_FOV,
                near: 0.05,
                far: 1_000.0,
                ..default()
            });
        }
    }
}

fn camera_transform(target: Vec3) -> Transform {
    Transform::from_translation(target + CAMERA_OFFSET).looking_at(target, Vec3::Y)
}

fn shoulder_camera_transform(target: Vec3, heading: f32, pitch: f32, rig: &CameraRig) -> Transform {
    let forward = heading_forward(heading);
    let right = Vec3::new(-forward.z, 0.0, forward.x).normalize_or_zero();
    let position = target + Vec3::Y * SHOULDER_HEIGHT - forward * rig.shoulder_distance
        + right * SHOULDER_SIDE;
    let look_at = position + look_direction(heading, pitch) * 8.0;
    Transform::from_translation(position).looking_at(look_at, Vec3::Y)
}

fn first_person_camera_transform(target: Vec3, heading: f32, pitch: f32) -> Transform {
    let forward = heading_forward(heading);
    let eye = target + Vec3::Y * FIRST_PERSON_EYE_HEIGHT + forward * FIRST_PERSON_FORWARD_OFFSET;
    let look_at = eye + look_direction(heading, pitch) * FIRST_PERSON_LOOK_AHEAD;
    Transform::from_translation(eye).looking_at(look_at, Vec3::Y)
}

fn heading_forward(heading: f32) -> Vec3 {
    let forward = Vec3::new(heading.cos(), 0.0, heading.sin()).normalize_or_zero();
    if forward.length_squared() > f32::EPSILON {
        forward
    } else {
        Vec3::Z
    }
}

fn look_direction(heading: f32, pitch: f32) -> Vec3 {
    let pitch_cos = pitch.cos();
    Vec3::new(
        heading.cos() * pitch_cos,
        pitch.sin(),
        heading.sin() * pitch_cos,
    )
    .normalize_or_zero()
}
