use bevy::{
    ecs::query::QueryFilter,
    input::mouse::{MouseMotion, MouseWheel},
    prelude::*,
    window::{CursorOptions, PrimaryWindow},
};
use bevy_loose_items::ItemPusher;

use crate::{
    camera::{CameraFocus, CameraMode, CameraRig, MainCamera},
    geometry::{
        closest_point_on_segment, closest_points_between_segments, distance_to_segment,
        quadratic_bezier, quadratic_bezier_tangent, rotate_xz,
    },
    vegetation::{Bush, CrushableGnome, Grass, SquishedGnome, Tree, VisualAssets},
    world::{hash01, Floater, IslandWorld, WATER_Y},
};

pub const PLAYER_RADIUS: f32 = 0.23;
const PLAYER_CLEARANCE: f32 = 0.48;
const PLAYER_SPEED: f32 = 4.8;
const PLAYER_JUMP_SPEED: f32 = 5.8;
const PLAYER_GRAVITY: f32 = 15.5;
const PLAYER_DEAD_SINK_SPEED: f32 = 0.8;
const PLAYER_WATER_DEATH_Y: f32 = WATER_Y - 0.72;
const PLAYER_LOG_PUSH: f32 = 3.8;
const ATTACK_RANGE: f32 = 1.55;
const ATTACK_HALF_ANGLE: f32 = 0.82;
const ATTACK_COOLDOWN: f32 = 0.34;
const LOG_COLLISION_DAMPING: f32 = 0.42;
const LOG_WATER_DRAG: f32 = 0.22;
const LOG_GROUND_DRAG: f32 = 5.4;
const LOG_GROUND_STOP_SPEED: f32 = 0.09;
const LOG_TIE_REACH: f32 = 1.9;
const LOG_TIE_MIN_LENGTH: f32 = 0.25;
const LOG_TIE_MAX_LENGTH: f32 = 2.35;
const LOG_TIE_STIFFNESS: f32 = 0.82;
const LOG_TIE_DAMPING: f32 = 0.30;
const LOG_PLANK_SOLVER_ITERATIONS: usize = 4;
const LOG_PLANK_GIZMO_WIDTH: f32 = 0.055;
const LOG_PLANK_WALK_WIDTH: f32 = 0.34;
const LOG_WALK_RADIUS_SCALE: f32 = 0.86;
const LOG_WALK_CLEARANCE: f32 = 0.52;
const CURSOR_MARGIN: f32 = 6.0;
const NON_ISO_MOUSE_YAW_SENSITIVITY: f32 = 0.0032;
const NON_ISO_MOUSE_PITCH_SENSITIVITY: f32 = 0.0027;
const NON_ISO_MIN_PITCH: f32 = -1.18;
const NON_ISO_MAX_PITCH: f32 = 0.72;
const BIND_ROPE_PICK_RADIUS: f32 = 0.34;
const BIND_ANCHOR_MARKER_HEIGHT: f32 = 0.74;
const LOG_BIND_HALF_LENGTH_SCALE: f32 = 1.16;
const LOG_BIND_HALF_WIDTH_SCALE: f32 = 0.34;
const LOG_COLLISION_HALF_LENGTH_SCALE: f32 = 1.16;
const LOG_COLLISION_RADIUS_SCALE: f32 = 0.30;
const LOG_ROPE_LOCAL_Y: f32 = 0.08;
const LOG_GRAB_REACH: f32 = 1.45;
const LOG_GRAB_FORWARD_DOT: f32 = 0.46;
const LOG_CARRY_LIFT: f32 = 0.34;
const LOG_HELD_SCROLL_YAW_STEP: f32 = 0.18;
const LOG_ROOT_SINK: f32 = 0.58;
const LOG_LAUNCH_HOLD_SECS: f32 = 1.0;
const LOG_LAUNCH_PREVIEW_STEPS: usize = 36;
const LOG_LAUNCH_MIN_ARCH: f32 = 0.0;
const LOG_LAUNCH_MAX_ARCH: f32 = 1.0;
const LOG_LAUNCH_ARCH_STEP: f32 = 0.07;
const LOG_LAUNCH_DEFAULT_ARCH: f32 = 0.34;
const LOG_LAUNCH_DEFAULT_DISTANCE: f32 = 4.8;
const LOG_LAUNCH_MAX_DISTANCE: f32 = 28.0;
const LOG_LAUNCH_BASE_APEX: f32 = 0.46;
const LOG_LAUNCH_DISTANCE_APEX: f32 = 0.08;
const LOG_LAUNCH_ARCH_APEX: f32 = 4.2;
const LOG_LAUNCH_BAR_WIDTH: f32 = 1.18;
const LOG_LAUNCH_MARK_RADIUS: f32 = 0.42;
const LOG_FLIGHT_SPEED: f32 = 54.0;
const LOG_FLIGHT_MIN_DURATION: f32 = 0.06;
const LOG_FLIGHT_MAX_DURATION: f32 = 0.24;
const LOG_STACK_OVERLAP: f32 = 0.26;
const LOG_SUPPORT_CONTACT_MARGIN: f32 = 0.12;
const LOG_SLAM_PUSH_RADIUS: f32 = 2.15;
const LOG_SLAM_PUSH_SPEED: f32 = 2.35;
const LOG_ROOTED_CAPSULE_MAX_AXIS_Y: f32 = 0.58;
const TREE_LOG_HEIGHT_SCALE: f32 = 4.2;
const TREE_LOG_MIN_HEIGHT: f32 = 1.25;
const LOG_FLIGHT_TRAIL_INTERVAL: f32 = 0.035;
const EFFECT_GRAVITY: f32 = 5.8;

#[derive(Component, Debug)]
pub struct Player {
    pub facing: f32,
    pub attack_cooldown: f32,
    pub vertical_velocity: f32,
    pub grounded: bool,
    pub dead: bool,
}

#[derive(Component, Debug)]
pub struct LogBody {
    pub velocity: Vec2,
    pub radius: f32,
    pub mass: f32,
    pub state: LogState,
    pub support: Option<Entity>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogState {
    Loose,
    CarriedFlat,
    CarriedUpright,
    Flying,
    Rooted,
}

impl LogState {
    fn is_carried(self) -> bool {
        matches!(self, Self::CarriedFlat | Self::CarriedUpright)
    }

    fn is_flying(self) -> bool {
        matches!(self, Self::Flying)
    }
}

#[derive(Resource, Debug)]
pub struct AimCursor {
    pub captured: bool,
    pub screen_pos: Vec2,
    pub world_xz: Option<Vec2>,
    initialized: bool,
}

impl Default for AimCursor {
    fn default() -> Self {
        Self {
            captured: false,
            screen_pos: Vec2::ZERO,
            world_xz: None,
            initialized: false,
        }
    }
}

#[derive(Component, Debug)]
pub struct CursorDot;

#[derive(Resource, Default, Debug)]
pub struct LogInteraction {
    pub held_log: Option<Entity>,
    pub held_assembly: Vec<HeldLogPose>,
    pub held_anchor: Option<HeldAnchor>,
    pub launch: Option<LogLaunch>,
    pub slam: Option<LogSlam>,
    pub bind_mode: bool,
    pub bind_anchor: Option<BindAnchor>,
    pub bind_focus: Option<Entity>,
    pub ties: Vec<LogTie>,
}

#[derive(Debug, Clone)]
pub struct HeldLogPose {
    pub entity: Entity,
    pub local_translation: Vec3,
    pub local_rotation: Quat,
}

#[derive(Component, Debug, Clone)]
pub struct FlyingLog {
    pub start_translation: Vec3,
    pub end_translation: Vec3,
    pub start_rotation: Quat,
    pub end_rotation: Quat,
    pub elapsed: f32,
    pub duration: f32,
    pub arc_height: f32,
    pub trail_timer: f32,
    pub support: Option<Entity>,
    pub impact: Option<FlightImpact>,
}

#[derive(Debug, Clone, Copy)]
pub struct FlightImpact {
    pub contact: Vec3,
    pub hit_log: Option<Entity>,
    pub hit_crushable: Option<Entity>,
}

#[derive(Debug, Clone, Copy)]
pub struct HeldAnchor {
    pub local_offset: Vec2,
    pub local_rotation: Quat,
    pub surface_clearance: f32,
    pub yaw_offset: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct LogLaunch {
    pub elapsed: f32,
    pub arch: f32,
    pub target_xz: Vec2,
    pub facing: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct LogSlam {
    pub elapsed: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct LogTie {
    pub a: Entity,
    pub b: Entity,
    pub a_anchor: Vec2,
    pub b_anchor: Vec2,
    pub length: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct BindAnchor {
    pub log: Entity,
    pub local: Vec2,
    pub world: Vec3,
}

#[derive(Clone, Copy, Debug)]
struct LogSnapshot {
    entity: Entity,
    xz: Vec2,
    y: f32,
    radius: f32,
    rotation: Quat,
    state: LogState,
}

#[derive(Clone, Copy, Debug)]
struct GnomeSnapshot {
    entity: Entity,
    xz: Vec2,
    ground_y: f32,
    center_y: f32,
    radius: f32,
}

#[derive(Clone, Copy, Debug)]
struct TreeObstacleSnapshot {
    xz: Vec2,
    ground_y: f32,
    radius: f32,
    height: f32,
}

#[derive(Component, Debug)]
pub struct Slash {
    pub age: f32,
    pub lifetime: f32,
}

#[derive(Component, Debug)]
pub struct VisualEffect {
    pub age: f32,
    pub lifetime: f32,
    pub velocity: Vec3,
    pub gravity: f32,
    pub spin: f32,
    pub start_scale: Vec3,
    pub end_scale: Vec3,
}

pub fn spawn_player(commands: &mut Commands, world: &IslandWorld, assets: &VisualAssets) {
    let spawn = world.spawn_position();
    commands.spawn((
        Name::new("Player"),
        Mesh3d(assets.player_mesh.clone()),
        MeshMaterial3d(assets.vertex_material.clone()),
        Transform::from_translation(spawn),
        CrushableGnome { radius: 0.32 },
        ItemPusher::new(PLAYER_RADIUS),
        Player {
            facing: 0.0,
            attack_cooldown: 0.0,
            vertical_velocity: 0.0,
            grounded: true,
            dead: false,
        },
    ));
}

pub fn update_aim_cursor(
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    cameras: Query<(&Camera, &GlobalTransform), With<MainCamera>>,
    rig: Res<CameraRig>,
    interaction: Res<LogInteraction>,
    mut cursor: ResMut<AimCursor>,
    mut cursor_dots: Query<(&mut Node, &mut Visibility), With<CursorDot>>,
) {
    let Ok((window, mut cursor_options)) = windows.single_mut() else {
        return;
    };

    let relative_mouse = !interaction.bind_mode
        && matches!(rig.mode, CameraMode::Shoulder | CameraMode::FirstPerson);
    cursor.captured = relative_mouse;
    cursor_options.visible = !relative_mouse;
    cursor_options.grab_mode = if relative_mouse {
        bevy::window::CursorGrabMode::Locked
    } else {
        bevy::window::CursorGrabMode::None
    };

    if relative_mouse {
        cursor.screen_pos = Vec2::new(window.width() * 0.5, window.height() * 0.5);
        cursor.initialized = true;
        cursor.world_xz = screen_world_xz(cursor.screen_pos, &cameras);
        if let Ok((_dot, mut visibility)) = cursor_dots.single_mut() {
            *visibility = Visibility::Hidden;
        }
        return;
    }

    if let Some(screen_pos) = window.cursor_position() {
        cursor.screen_pos = screen_pos;
        cursor.initialized = true;
    }

    if !cursor.initialized {
        cursor.world_xz = None;
        if let Ok((_node, mut visibility)) = cursor_dots.single_mut() {
            *visibility = Visibility::Hidden;
        }
        return;
    }

    cursor.screen_pos.x = cursor.screen_pos.x.clamp(
        CURSOR_MARGIN,
        (window.width() - CURSOR_MARGIN).max(CURSOR_MARGIN),
    );
    cursor.screen_pos.y = cursor.screen_pos.y.clamp(
        CURSOR_MARGIN,
        (window.height() - CURSOR_MARGIN).max(CURSOR_MARGIN),
    );

    cursor.world_xz = screen_world_xz(cursor.screen_pos, &cameras);

    if let Ok((_dot, mut visibility)) = cursor_dots.single_mut() {
        *visibility = Visibility::Hidden;
    }
}

pub fn aim_player_with_cursor(
    mut mouse_motion: MessageReader<MouseMotion>,
    cursor: Res<AimCursor>,
    rig: Res<CameraRig>,
    interaction: Res<LogInteraction>,
    mut focus: ResMut<CameraFocus>,
    mut players: Query<(&mut Player, &Transform)>,
) {
    let mouse_delta = mouse_motion
        .read()
        .fold(Vec2::ZERO, |acc, event| acc + event.delta);

    if !interaction.bind_mode && matches!(rig.mode, CameraMode::Shoulder | CameraMode::FirstPerson)
    {
        mouse_look_player(mouse_delta, &mut focus, &mut players);
        return;
    }

    let Some(cursor_xz) = cursor.world_xz else {
        return;
    };

    for (mut player, transform) in &mut players {
        if player.dead {
            continue;
        }

        let player_xz = Vec2::new(transform.translation.x, transform.translation.z);
        let delta = cursor_xz - player_xz;
        if delta.length_squared() > f32::EPSILON {
            player.facing = delta.y.atan2(delta.x);
        }
    }
}

fn mouse_look_player(
    mouse_delta: Vec2,
    focus: &mut CameraFocus,
    players: &mut Query<(&mut Player, &Transform)>,
) {
    if mouse_delta.length_squared() <= f32::EPSILON {
        return;
    }

    focus.pitch = (focus.pitch - mouse_delta.y * NON_ISO_MOUSE_PITCH_SENSITIVITY)
        .clamp(NON_ISO_MIN_PITCH, NON_ISO_MAX_PITCH);
    let yaw = mouse_delta.x * NON_ISO_MOUSE_YAW_SENSITIVITY;

    for (mut player, _transform) in players.iter_mut() {
        if !player.dead {
            player.facing += yaw;
        }
    }
}

pub fn update_player_movement(
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    world: Res<IslandWorld>,
    interaction: Res<LogInteraction>,
    cameras: Query<&GlobalTransform, With<MainCamera>>,
    trees: Query<(&Tree, &Transform), (Without<Player>, Without<LogBody>)>,
    mut logs: Query<(Entity, &mut LogBody, &mut Transform), (Without<Player>, Without<Tree>)>,
    mut players: Query<(&mut Player, &mut Transform), (Without<Tree>, Without<LogBody>)>,
) {
    let dt = time.delta_secs();
    let movement = input_movement(&keyboard, cameras.single().ok());
    let movement_dir = movement.normalize_or_zero();
    let jump_pressed = keyboard.just_pressed(KeyCode::Space);
    let log_snapshots = log_snapshots(&mut logs);

    for (mut player, mut transform) in &mut players {
        player.attack_cooldown = (player.attack_cooldown - dt).max(0.0);

        if player.dead {
            transform.translation.y -= PLAYER_DEAD_SINK_SPEED * dt;
            continue;
        }

        if interaction.bind_mode {
            update_player_vertical(
                false,
                time.elapsed_secs(),
                dt,
                &world,
                &log_snapshots,
                &interaction.ties,
                &mut player,
                &mut transform,
            );
            continue;
        }

        if movement_dir.length_squared() > f32::EPSILON {
            let current = Vec2::new(transform.translation.x, transform.translation.z);
            let desired = slide_move(
                current,
                movement_dir * PLAYER_SPEED * dt,
                &world,
                &trees,
                &log_snapshots,
                &interaction.ties,
            );
            let pushed = resolve_player_logs(
                current,
                desired,
                transform.translation.y,
                movement_dir,
                dt,
                &world,
                &trees,
                &log_snapshots,
                &interaction,
                &mut logs,
            );
            transform.translation.x = pushed.x;
            transform.translation.z = pushed.y;
        }

        update_player_vertical(
            jump_pressed,
            time.elapsed_secs(),
            dt,
            &world,
            &log_snapshots,
            &interaction.ties,
            &mut player,
            &mut transform,
        );
        transform.rotation = Quat::from_rotation_y(-player.facing);
    }
}

pub fn attack_trees(
    mut commands: Commands,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    assets: Res<VisualAssets>,
    world: Res<IslandWorld>,
    interaction: Res<LogInteraction>,
    mut players: Query<(&mut Player, &Transform)>,
    mut trees: Query<(Entity, &mut Tree, &Transform)>,
) {
    if interaction.bind_mode
        || interaction.held_log.is_some()
        || interaction.launch.is_some()
        || interaction.slam.is_some()
    {
        return;
    }
    if !mouse_buttons.pressed(MouseButton::Left) {
        return;
    }

    for (mut player, player_transform) in &mut players {
        if player.dead {
            continue;
        }

        if player.attack_cooldown > 0.0 {
            continue;
        }

        player.attack_cooldown = ATTACK_COOLDOWN;
        let origin = Vec2::new(
            player_transform.translation.x,
            player_transform.translation.z,
        );
        let facing = facing_dir(player.facing);

        commands.spawn((
            Name::new("Attack slash"),
            Mesh3d(assets.slash_mesh.clone()),
            MeshMaterial3d(assets.slash_material.clone()),
            Transform::from_xyz(
                origin.x + facing.x * 0.24,
                world.surface_y(origin) + 0.08,
                origin.y + facing.y * 0.24,
            )
            .with_rotation(Quat::from_rotation_y(-player.facing)),
            Slash {
                age: 0.0,
                lifetime: 0.16,
            },
        ));

        let mut target = None;
        for (entity, tree, tree_transform) in &mut trees {
            let tree_xz = Vec2::new(tree_transform.translation.x, tree_transform.translation.z);
            let to_tree = tree_xz - origin;
            let distance = to_tree.length();
            if distance > ATTACK_RANGE + tree.radius || distance <= f32::EPSILON {
                continue;
            }
            let direction_ok = facing.dot(to_tree / distance) >= ATTACK_HALF_ANGLE.cos();
            if !direction_ok {
                continue;
            }
            let better = target
                .map(|(_, best_distance): (Entity, f32)| distance < best_distance)
                .unwrap_or(true);
            if better {
                target = Some((entity, distance));
            }
        }

        let Some((tree_entity, _distance)) = target else {
            continue;
        };

        let Ok((entity, mut tree, tree_transform)) = trees.get_mut(tree_entity) else {
            continue;
        };

        tree.hp -= 1;
        tree.wobble = 1.0;
        let tree_xz = Vec2::new(tree_transform.translation.x, tree_transform.translation.z);
        spawn_chop_effect(
            &mut commands,
            &assets,
            Vec3::new(
                tree_xz.x - facing.x * tree.radius * 0.35,
                tree_transform.translation.y + 0.62 * tree_transform.scale.y.max(0.8),
                tree_xz.y - facing.y * tree.radius * 0.35,
            ),
            facing,
            tree_transform.translation.x * 2.7 + tree_transform.translation.z,
        );
        if tree.hp <= 0 {
            fell_tree(
                &mut commands,
                &assets,
                &world,
                entity,
                tree_transform,
                facing,
            );
        }
    }
}

pub fn update_log_interaction(
    mut commands: Commands,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut mouse_wheel: MessageReader<MouseWheel>,
    cursor: Res<AimCursor>,
    rig: Res<CameraRig>,
    focus: Res<CameraFocus>,
    cameras: Query<(&Camera, &GlobalTransform), (With<MainCamera>, Without<LogBody>)>,
    assets: Res<VisualAssets>,
    world: Res<IslandWorld>,
    players: Query<(&Player, &Transform)>,
    trees: Query<(&Tree, &Transform), (Without<Player>, Without<LogBody>)>,
    crushables: Query<(Entity, &CrushableGnome, &Transform), Without<LogBody>>,
    mut interaction: ResMut<LogInteraction>,
    mut logs: Query<(Entity, &mut LogBody, &mut Transform), (Without<Player>, Without<MainCamera>)>,
) {
    if keyboard.just_pressed(KeyCode::Escape) {
        if interaction.launch.is_some() {
            interaction.launch = None;
            return;
        }
        if interaction.slam.is_some() {
            interaction.slam = None;
            return;
        }
        interaction.bind_mode = false;
        interaction.bind_anchor = None;
        interaction.bind_focus = None;
        return;
    }

    if keyboard.just_pressed(KeyCode::KeyB) {
        interaction.bind_mode = !interaction.bind_mode;
        interaction.bind_anchor = None;
        interaction.bind_focus = None;
        interaction.launch = None;
        interaction.slam = None;
    }

    let cursor_xz = cursor.world_xz;
    let player_entry = players.single().ok();
    let snapshots = log_snapshots_interaction(&mut logs);
    let scroll_delta: f32 = mouse_wheel.read().map(|event| event.y).sum();

    if interaction.bind_mode {
        interaction.bind_focus = interaction
            .bind_anchor
            .map(|anchor| anchor.log)
            .or_else(|| {
                cursor_xz
                    .and_then(|_| pick_log_anchor(cursor.screen_pos, &cameras, &snapshots))
                    .map(|anchor| anchor.log)
            });
        update_bind_mode(
            &mouse_buttons,
            &keyboard,
            &cursor,
            &cameras,
            &snapshots,
            &mut interaction,
        );
        return;
    }

    if let Some((player, player_transform)) = player_entry {
        if player.dead {
            return;
        }

        let carrying_log = interaction.held_log.is_some();
        if keyboard.just_pressed(KeyCode::KeyE) {
            toggle_carried_log(
                &mut commands,
                &world,
                &mut interaction,
                player,
                player_transform,
                &snapshots,
                &mut logs,
            );
            return;
        }

        if carrying_log
            && interaction.launch.is_none()
            && interaction.slam.is_none()
            && mouse_buttons.just_pressed(MouseButton::Left)
        {
            let held_state = interaction.held_log.and_then(|held| {
                snapshots
                    .iter()
                    .find(|snapshot| snapshot.entity == held)
                    .map(|snapshot| snapshot.state)
            });
            if held_state == Some(LogState::CarriedUpright) {
                interaction.slam = Some(LogSlam { elapsed: 0.0 });
            } else {
                interaction.launch = Some(LogLaunch {
                    elapsed: 0.0,
                    arch: LOG_LAUNCH_DEFAULT_ARCH,
                    target_xz: launch_target_xz(
                        cursor_xz,
                        rig.mode,
                        focus.pitch,
                        player,
                        player_transform,
                        &world,
                    ),
                    facing: player.facing,
                });
            }
        }

        let mut launch_to_fire = None;
        if let Some(launch) = &mut interaction.launch {
            launch.elapsed += time.delta_secs();
            launch.facing = player.facing;
            launch.target_xz = launch_target_xz(
                cursor_xz,
                rig.mode,
                focus.pitch,
                player,
                player_transform,
                &world,
            );
            if scroll_delta.abs() > f32::EPSILON {
                launch.arch = (launch.arch + scroll_delta * LOG_LAUNCH_ARCH_STEP)
                    .clamp(LOG_LAUNCH_MIN_ARCH, LOG_LAUNCH_MAX_ARCH);
            }
            if mouse_buttons.just_released(MouseButton::Left) {
                let launch = *launch;
                if launch.elapsed >= LOG_LAUNCH_HOLD_SECS {
                    launch_to_fire = Some(launch);
                }
                interaction.launch = None;
            }
        }

        let mut slam_to_fire = false;
        if let Some(slam) = &mut interaction.slam {
            slam.elapsed += time.delta_secs();
            if mouse_buttons.just_released(MouseButton::Left) {
                slam_to_fire = slam.elapsed >= LOG_LAUNCH_HOLD_SECS;
                interaction.slam = None;
            }
        }

        if let Some(launch) = launch_to_fire {
            launch_held_assembly(
                &mut commands,
                &world,
                &mut interaction,
                player,
                player_transform,
                launch,
                &assets,
                &mut logs,
                &trees,
                &crushables,
            );
            return;
        }

        if slam_to_fire {
            root_held_assembly(&mut commands, &world, &mut interaction, &assets, &mut logs);
            return;
        }

        if interaction.launch.is_none()
            && interaction.slam.is_none()
            && keyboard.just_pressed(KeyCode::KeyR)
        {
            rotate_held_log(&mut interaction, &mut logs);
        }

        if interaction.launch.is_none()
            && interaction.slam.is_none()
            && interaction.held_log.is_some()
            && scroll_delta.abs() > f32::EPSILON
        {
            rotate_held_assembly_yaw(&mut interaction, scroll_delta);
        }

        if let Some(held) = interaction.held_log {
            if logs.get_mut(held).is_ok() {
                position_held_assembly(&world, player, player_transform, &interaction, &mut logs);
            } else {
                interaction.held_log = None;
                interaction.held_assembly.clear();
                interaction.held_anchor = None;
                interaction.launch = None;
                interaction.slam = None;
            }
        }
    }
}

pub fn update_logs(
    mut commands: Commands,
    time: Res<Time>,
    world: Res<IslandWorld>,
    interaction: Res<LogInteraction>,
    trees: Query<(&Tree, &Transform), Without<LogBody>>,
    mut logs: Query<(Entity, &mut LogBody, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let tree_obstacles = tree_obstacle_snapshots(&trees);
    let snapshots = logs
        .iter_mut()
        .map(|(entity, log, transform)| log_snapshot(entity, &log, &transform))
        .collect::<Vec<_>>();

    for (entity, mut log, mut transform) in logs.iter_mut() {
        if log.state == LogState::Rooted
            && log
                .support
                .is_some_and(|support| !support_is_valid(entity, support, &snapshots))
        {
            log.state = LogState::Loose;
            log.support = None;
            log.velocity = Vec2::ZERO;
            let xz = Vec2::new(transform.translation.x, transform.translation.z);
            commands.entity(entity).insert(Floater {
                clearance: 0.22,
                bob_amount: 0.055,
                bob_speed: 1.7,
                phase: xz.x * 0.4 + xz.y,
            });
        }

        if log.state != LogState::Loose {
            log.velocity = Vec2::ZERO;
            continue;
        }

        let xz = Vec2::new(transform.translation.x, transform.translation.z);
        let in_water = world
            .land_height(xz)
            .is_none_or(|height| height < WATER_Y + 0.08);
        if in_water {
            log.velocity += Vec2::new(0.03, -0.018) * dt;
        }

        transform.translation.x += log.velocity.x * dt;
        transform.translation.z += log.velocity.y * dt;

        let drag = if in_water {
            LOG_WATER_DRAG
        } else {
            LOG_GROUND_DRAG
        };
        log.velocity *= (1.0 - drag * dt).max(0.0);
        if !in_water && log.velocity.length_squared() < LOG_GROUND_STOP_SPEED.powi(2) {
            log.velocity = Vec2::ZERO;
        }

        resolve_log_trees(&mut log, &mut transform, &tree_obstacles);
    }

    let mut combinations = logs.iter_combinations_mut();
    while let Some([(_, mut a_body, mut a_transform), (_, mut b_body, mut b_transform)]) =
        combinations.fetch_next()
    {
        if a_body.state.is_carried()
            || b_body.state.is_carried()
            || a_body.state.is_flying()
            || b_body.state.is_flying()
        {
            continue;
        }

        resolve_log_pair(
            &mut *a_body,
            &mut *a_transform,
            &mut *b_body,
            &mut *b_transform,
        );
    }

    for (_entity, mut log, mut transform) in logs.iter_mut() {
        resolve_log_trees(&mut log, &mut transform, &tree_obstacles);
    }

    for _ in 0..LOG_PLANK_SOLVER_ITERATIONS {
        for tie in &interaction.ties {
            let Ok([(_, mut a_body, mut a_transform), (_, mut b_body, mut b_transform)]) =
                logs.get_many_mut([tie.a, tie.b])
            else {
                continue;
            };
            if a_body.state.is_carried()
                || b_body.state.is_carried()
                || a_body.state.is_flying()
                || b_body.state.is_flying()
            {
                continue;
            }
            resolve_log_tie(
                tie,
                &mut *a_body,
                &mut *a_transform,
                &mut *b_body,
                &mut *b_transform,
            );
        }
    }

    for (_entity, mut log, mut transform) in logs.iter_mut() {
        resolve_log_trees(&mut log, &mut transform, &tree_obstacles);
    }
}

pub fn update_flying_logs(
    mut commands: Commands,
    time: Res<Time>,
    assets: Res<VisualAssets>,
    mut logs: Query<(Entity, &mut LogBody, &mut Transform, &mut FlyingLog)>,
    mut hit_logs: Query<&mut LogBody, Without<FlyingLog>>,
) {
    let dt = time.delta_secs();
    for (entity, mut log, mut transform, mut flight) in &mut logs {
        flight.elapsed = (flight.elapsed + dt).min(flight.duration);
        let t = (flight.elapsed / flight.duration.max(f32::EPSILON)).clamp(0.0, 1.0);
        transform.translation = flight.start_translation.lerp(flight.end_translation, t)
            + Vec3::Y * (std::f32::consts::PI * t).sin() * flight.arc_height;
        transform.rotation = flight.start_rotation.slerp(flight.end_rotation, t);
        log.velocity = Vec2::ZERO;

        flight.trail_timer -= dt;
        if t < 0.96 && flight.trail_timer <= 0.0 {
            spawn_throw_trail_effect(
                &mut commands,
                &assets,
                transform.translation,
                flight.end_rotation * Vec3::X,
            );
            flight.trail_timer = LOG_FLIGHT_TRAIL_INTERVAL;
        }

        if t < 1.0 {
            continue;
        }

        transform.translation = flight.end_translation;
        transform.rotation = flight.end_rotation;
        log.state = LogState::Rooted;
        log.support = flight.support;
        let impact_contact = flight
            .impact
            .map(|impact| impact.contact)
            .unwrap_or(flight.end_translation);
        spawn_log_impact_effect(
            &mut commands,
            &assets,
            impact_contact,
            flight.end_rotation * Vec3::X,
        );
        if let Some(impact) = flight.impact {
            if let Some(hit_log) = impact.hit_log {
                if let Ok(mut hit_log_body) = hit_logs.get_mut(hit_log) {
                    commands.entity(hit_log).remove::<Floater>();
                    hit_log_body.state = LogState::Rooted;
                    hit_log_body.support = None;
                    hit_log_body.velocity = Vec2::ZERO;
                }
            }
            if let Some(hit_crushable) = impact.hit_crushable {
                crush_gnome(
                    &mut commands,
                    &assets,
                    hit_crushable,
                    impact.contact,
                    flight.end_rotation,
                );
            }
        }
        commands.entity(entity).remove::<FlyingLog>();
    }
}

pub fn draw_log_ties(
    cursor: Res<AimCursor>,
    world: Res<IslandWorld>,
    interaction: Res<LogInteraction>,
    mut gizmos: Gizmos,
    cameras: Query<(&Camera, &GlobalTransform), (With<MainCamera>, Without<LogBody>)>,
    logs: Query<(Entity, &LogBody, &Transform)>,
    trees: Query<(&Tree, &Transform), Without<LogBody>>,
    crushables: Query<(Entity, &CrushableGnome, &Transform), Without<LogBody>>,
) {
    for tie in &interaction.ties {
        let (Ok((_a_entity, _a_log, a)), Ok((_b_entity, _b_log, b))) =
            (logs.get(tie.a), logs.get(tie.b))
        else {
            continue;
        };
        let a_anchor = log_anchor_world(a, tie.a_anchor);
        let b_anchor = log_anchor_world(b, tie.b_anchor);
        draw_plank_gizmo(
            &mut gizmos,
            a_anchor,
            b_anchor,
            Color::srgb(0.68, 0.48, 0.25),
        );
    }

    draw_launch_preview(
        &mut gizmos,
        &world,
        &interaction,
        &logs,
        &trees,
        &crushables,
    );
    draw_slam_preview(&mut gizmos, &world, &interaction, &logs);

    if !interaction.bind_mode {
        return;
    }

    if let Some(anchor) = interaction.bind_anchor {
        if let Ok((_entity, _log, transform)) = logs.get(anchor.log) {
            let rope_start = log_anchor_world(transform, anchor.local);
            let base = rope_start + Vec3::Y * 0.12;
            let top = base + Vec3::Y * BIND_ANCHOR_MARKER_HEIGHT;
            gizmos.line(base, top, Color::srgb(0.92, 0.82, 0.28));
            if cursor.world_xz.is_some() {
                let cursor_xz = screen_world_xz_at_y(cursor.screen_pos, rope_start.y, &cameras)
                    .or(cursor.world_xz);
                let Some(cursor_xz) = cursor_xz else {
                    return;
                };
                gizmos.line(
                    rope_start,
                    Vec3::new(cursor_xz.x, rope_start.y, cursor_xz.y),
                    Color::srgb(0.88, 0.72, 0.34),
                );
            }
            gizmos.line(
                top + Vec3::new(-0.24, 0.0, 0.0),
                top + Vec3::new(0.24, 0.0, 0.0),
                Color::srgb(0.92, 0.82, 0.28),
            );
            gizmos.line(
                top + Vec3::new(0.0, 0.0, -0.24),
                top + Vec3::new(0.0, 0.0, 0.24),
                Color::srgb(0.92, 0.82, 0.28),
            );
        }
    }
}

pub fn sync_bind_xray(
    interaction: Res<LogInteraction>,
    cameras: Query<&Transform, With<MainCamera>>,
    logs: Query<&Transform, With<LogBody>>,
    mut blockers: Query<(&Transform, &mut Visibility), Or<(With<Tree>, With<Bush>, With<Grass>)>>,
) {
    let (Some(anchor), true, Ok(camera_transform)) = (
        interaction.bind_anchor,
        interaction.bind_mode,
        cameras.single(),
    ) else {
        for (_transform, mut visibility) in &mut blockers {
            *visibility = Visibility::Inherited;
        }
        return;
    };

    let Ok(log_transform) = logs.get(anchor.log) else {
        for (_transform, mut visibility) in &mut blockers {
            *visibility = Visibility::Inherited;
        }
        return;
    };

    let target = log_anchor_world(log_transform, anchor.local);
    let camera_xz = Vec2::new(
        camera_transform.translation.x,
        camera_transform.translation.z,
    );
    let target_xz = Vec2::new(target.x, target.z);
    if camera_xz.distance_squared(target_xz) <= f32::EPSILON {
        return;
    }

    for (transform, mut visibility) in &mut blockers {
        let blocker_xz = Vec2::new(transform.translation.x, transform.translation.z);
        let distance = distance_to_segment(blocker_xz, camera_xz, target_xz);
        *visibility = if distance < 1.05 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
}

pub fn animate_slashes(
    mut commands: Commands,
    time: Res<Time>,
    mut slashes: Query<(Entity, &mut Slash, &mut Transform), (Without<Player>, Without<Tree>)>,
    mut trees: Query<(&mut Tree, &mut Transform), Without<Slash>>,
) {
    let dt = time.delta_secs();
    for (entity, mut slash, mut transform) in &mut slashes {
        slash.age += dt;
        let t = slash.age / slash.lifetime;
        transform.scale = Vec3::splat(1.0 + t * 0.22);
        if slash.age >= slash.lifetime {
            commands.entity(entity).despawn();
        }
    }

    for (mut tree, mut transform) in &mut trees {
        tree.wobble = (tree.wobble - dt * 3.4).max(0.0);
        let shake =
            (time.elapsed_secs() * 34.0 + transform.translation.x).sin() * tree.wobble * 0.11;
        transform.rotation = Quat::from_rotation_y(tree.base_yaw) * Quat::from_rotation_z(shake);
    }
}

pub fn animate_visual_effects(
    mut commands: Commands,
    time: Res<Time>,
    mut effects: Query<(Entity, &mut VisualEffect, &mut Transform)>,
) {
    let dt = time.delta_secs();
    for (entity, mut effect, mut transform) in &mut effects {
        effect.age += dt;
        let t = (effect.age / effect.lifetime.max(f32::EPSILON)).clamp(0.0, 1.0);
        effect.velocity.y -= effect.gravity * dt;
        transform.translation += effect.velocity * dt;
        transform.rotate_y(effect.spin * dt);
        transform.scale = effect.start_scale.lerp(effect.end_scale, t);
        if effect.age >= effect.lifetime {
            commands.entity(entity).despawn();
        }
    }
}

fn fell_tree(
    commands: &mut Commands,
    assets: &VisualAssets,
    world: &IslandWorld,
    tree_entity: Entity,
    tree_transform: &Transform,
    fall_dir: Vec2,
) {
    let xz = Vec2::new(tree_transform.translation.x, tree_transform.translation.z);
    let ground_y = world.surface_y(xz);
    let scale = tree_transform.scale.x.max(0.6);
    let fall_angle = fall_dir.y.atan2(fall_dir.x);
    commands.entity(tree_entity).despawn();
    spawn_tree_fall_effect(
        commands,
        assets,
        Vec3::new(xz.x, ground_y + 0.1, xz.y),
        fall_dir,
        scale,
    );

    commands.spawn((
        Name::new("Tree stump"),
        Mesh3d(assets.stump_mesh.clone()),
        MeshMaterial3d(assets.vertex_material.clone()),
        Transform::from_xyz(xz.x, ground_y, xz.y)
            .with_rotation(Quat::from_rotation_y(
                tree_transform.rotation.to_euler(EulerRot::YXZ).0,
            ))
            .with_scale(Vec3::splat(scale)),
    ));

    commands.spawn((
        Name::new("Floating log"),
        Mesh3d(assets.log_mesh.clone()),
        MeshMaterial3d(assets.vertex_material.clone()),
        Transform::from_xyz(
            xz.x + fall_dir.x * 0.64 * scale,
            ground_y + 0.22,
            xz.y + fall_dir.y * 0.64 * scale,
        )
        .with_rotation(Quat::from_rotation_y(-fall_angle))
        .with_scale(Vec3::splat(scale)),
        LogBody {
            velocity: fall_dir * (1.55 + scale * 0.35),
            radius: 0.58 * scale,
            mass: 1.1 * scale,
            state: LogState::Loose,
            support: None,
        },
        Floater {
            clearance: 0.22,
            bob_amount: 0.055,
            bob_speed: 1.7,
            phase: xz.x * 0.4 + xz.y,
        },
    ));
}

fn update_player_vertical(
    jump_pressed: bool,
    elapsed: f32,
    dt: f32,
    world: &IslandWorld,
    logs: &[LogSnapshot],
    ties: &[LogTie],
    player: &mut Player,
    transform: &mut Transform,
) {
    let xz = Vec2::new(transform.translation.x, transform.translation.z);
    let Some(target_y) = player_support_y(world, logs, ties, xz, elapsed) else {
        player.grounded = false;
        player.vertical_velocity -= PLAYER_GRAVITY * dt;
        transform.translation.y += player.vertical_velocity * dt;

        if transform.translation.y < WATER_Y {
            transform.translation.y -= PLAYER_DEAD_SINK_SPEED * dt;
        }
        if transform.translation.y <= PLAYER_WATER_DEATH_Y {
            player.dead = true;
        }
        return;
    };

    if jump_pressed && player.grounded {
        player.vertical_velocity = PLAYER_JUMP_SPEED;
        player.grounded = false;
    }

    if !player.grounded {
        player.vertical_velocity -= PLAYER_GRAVITY * dt;
        transform.translation.y += player.vertical_velocity * dt;

        if transform.translation.y <= target_y {
            transform.translation.y = target_y;
            player.vertical_velocity = 0.0;
            player.grounded = true;
        }
    } else {
        transform.translation.y = transform
            .translation
            .y
            .lerp(target_y, 1.0 - (-18.0 * dt).exp());
    }
}

fn player_support_y(
    world: &IslandWorld,
    logs: &[LogSnapshot],
    ties: &[LogTie],
    xz: Vec2,
    _elapsed: f32,
) -> Option<f32> {
    let terrain_y = world
        .land_height(xz)
        .filter(|height| *height >= WATER_Y + 0.08)
        .map(|height| height + PLAYER_CLEARANCE);
    let structure_y = structure_support_y(logs, ties, xz);

    terrain_y
        .into_iter()
        .chain(structure_y)
        .max_by(|a, b| a.total_cmp(b))
}

fn update_bind_mode(
    mouse_buttons: &ButtonInput<MouseButton>,
    keyboard: &ButtonInput<KeyCode>,
    cursor: &AimCursor,
    cameras: &Query<(&Camera, &GlobalTransform), (With<MainCamera>, Without<LogBody>)>,
    logs: &[LogSnapshot],
    interaction: &mut LogInteraction,
) {
    if mouse_buttons.just_pressed(MouseButton::Right) {
        interaction.bind_anchor = None;
        return;
    }

    if keyboard.just_pressed(KeyCode::KeyR) {
        if let Some(cursor_xz) = cursor.world_xz {
            remove_nearest_tie(interaction, cursor_xz, logs);
        }
        return;
    }

    if mouse_buttons.just_pressed(MouseButton::Left) {
        interaction.bind_anchor = cursor
            .world_xz
            .and_then(|_| pick_log_anchor(cursor.screen_pos, cameras, logs));
        return;
    }

    if mouse_buttons.just_released(MouseButton::Left) {
        let Some(start) = interaction.bind_anchor.take() else {
            return;
        };
        let Some(end) = cursor
            .world_xz
            .and_then(|_| pick_log_anchor(cursor.screen_pos, cameras, logs))
        else {
            return;
        };
        if start.log != end.log {
            add_log_tie(interaction, start, end);
        }
        return;
    }

    if !mouse_buttons.pressed(MouseButton::Left) {
        interaction.bind_anchor = None;
    }
}

fn toggle_carried_log(
    commands: &mut Commands,
    world: &IslandWorld,
    interaction: &mut LogInteraction,
    player: &Player,
    player_transform: &Transform,
    logs: &[LogSnapshot],
    log_query: &mut Query<
        (Entity, &mut LogBody, &mut Transform),
        (Without<Player>, Without<MainCamera>),
    >,
) {
    if interaction.held_log.take().is_some() {
        drop_held_assembly(commands, interaction, log_query);
        return;
    }

    let player_xz = Vec2::new(
        player_transform.translation.x,
        player_transform.translation.z,
    );
    let facing = facing_dir(player.facing);
    let Some(target) = pick_front_log(player_xz, facing, logs) else {
        return;
    };

    let Some(root_snapshot) = logs.iter().find(|log| log.entity == target).copied() else {
        return;
    };
    let carry_state = if root_snapshot.state == LogState::Rooted {
        LogState::CarriedUpright
    } else {
        LogState::CarriedFlat
    };
    let component = connected_log_component(target, &interaction.ties);
    let player_xz = Vec2::new(
        player_transform.translation.x,
        player_transform.translation.z,
    );
    let root_translation = Vec3::new(root_snapshot.xz.x, root_snapshot.y, root_snapshot.xz.y);
    let player_rotation = player_yaw_rotation(player.facing);
    let root_inverse = root_snapshot.rotation.inverse();

    interaction.held_assembly = component
        .iter()
        .filter_map(|entity| {
            let snapshot = logs.iter().find(|log| log.entity == *entity)?;
            Some(HeldLogPose {
                entity: *entity,
                local_translation: root_inverse
                    * (Vec3::new(snapshot.xz.x, snapshot.y, snapshot.xz.y) - root_translation),
                local_rotation: root_inverse * snapshot.rotation,
            })
        })
        .collect();
    interaction.held_anchor = Some(HeldAnchor {
        local_offset: rotate_xz(root_snapshot.xz - player_xz, -player.facing),
        local_rotation: player_rotation.inverse() * root_snapshot.rotation,
        surface_clearance: root_snapshot.y - world.surface_y(root_snapshot.xz),
        yaw_offset: 0.0,
    });

    for entity in component {
        if let Ok((entity, mut log, _transform)) = log_query.get_mut(entity) {
            commands.entity(entity).remove::<Floater>();
            log.state = carry_state;
            log.velocity = Vec2::ZERO;
            log.support = None;
        }
    }

    interaction.held_log = Some(target);
    interaction.launch = None;
    interaction.slam = None;
    position_held_assembly(world, player, player_transform, interaction, log_query);
}

fn drop_held_assembly(
    commands: &mut Commands,
    interaction: &mut LogInteraction,
    log_query: &mut Query<
        (Entity, &mut LogBody, &mut Transform),
        (Without<Player>, Without<MainCamera>),
    >,
) {
    for pose in interaction.held_assembly.clone() {
        if let Ok((entity, mut log, mut transform)) = log_query.get_mut(pose.entity) {
            log.state = LogState::Loose;
            log.velocity = Vec2::ZERO;
            log.support = None;
            transform.translation.y -= LOG_CARRY_LIFT;
            let xz = Vec2::new(transform.translation.x, transform.translation.z);
            commands.entity(entity).insert(Floater {
                clearance: 0.22,
                bob_amount: 0.055,
                bob_speed: 1.7,
                phase: xz.x * 0.4 + xz.y,
            });
        }
    }

    interaction.held_log = None;
    interaction.held_assembly.clear();
    interaction.held_anchor = None;
    interaction.launch = None;
    interaction.slam = None;
}

fn root_held_assembly(
    commands: &mut Commands,
    world: &IslandWorld,
    interaction: &mut LogInteraction,
    assets: &VisualAssets,
    log_query: &mut Query<
        (Entity, &mut LogBody, &mut Transform),
        (Without<Player>, Without<MainCamera>),
    >,
) {
    let held_entities = interaction
        .held_log
        .map(|held| held_component_entities(interaction, held))
        .unwrap_or_default();
    let mut planted_center = None;
    let root_y_offset = interaction
        .held_log
        .and_then(|held| {
            log_query
                .get_mut(held)
                .ok()
                .map(|(_entity, log, transform)| {
                    let root_xz = Vec2::new(transform.translation.x, transform.translation.z);
                    let planted_y =
                        world.surface_y(root_xz) + log_half_length(log.radius) * LOG_ROOT_SINK;
                    planted_center = Some(Vec3::new(root_xz.x, planted_y, root_xz.y));
                    planted_y - transform.translation.y
                })
        })
        .unwrap_or(0.0);

    for pose in interaction.held_assembly.clone() {
        if let Ok((entity, mut log, mut transform)) = log_query.get_mut(pose.entity) {
            commands.entity(entity).remove::<Floater>();
            log.state = LogState::Rooted;
            log.velocity = Vec2::ZERO;
            log.support = None;
            transform.translation.y += root_y_offset;
        }
    }

    if let Some(center) = planted_center {
        spawn_log_impact_effect(commands, assets, center, Vec3::Y);
        apply_slam_push(log_query, &held_entities, Vec2::new(center.x, center.z));
    }

    interaction.held_log = None;
    interaction.held_assembly.clear();
    interaction.held_anchor = None;
    interaction.launch = None;
    interaction.slam = None;
}

fn apply_slam_push(
    log_query: &mut Query<
        (Entity, &mut LogBody, &mut Transform),
        (Without<Player>, Without<MainCamera>),
    >,
    excluded: &[Entity],
    center: Vec2,
) {
    for (entity, mut log, mut transform) in log_query.iter_mut() {
        if excluded.contains(&entity) || log.state != LogState::Loose {
            continue;
        }

        let log_xz = Vec2::new(transform.translation.x, transform.translation.z);
        let offset = log_xz - center;
        let distance = offset.length();
        if distance > LOG_SLAM_PUSH_RADIUS {
            continue;
        }

        let direction = if distance > f32::EPSILON {
            offset / distance
        } else {
            Vec2::X
        };
        let strength = (1.0 - distance / LOG_SLAM_PUSH_RADIUS).clamp(0.0, 1.0);
        log.velocity += direction * LOG_SLAM_PUSH_SPEED * strength;
        transform.translation.x += direction.x * 0.035 * strength;
        transform.translation.z += direction.y * 0.035 * strength;
    }
}

fn launch_held_assembly(
    commands: &mut Commands,
    world: &IslandWorld,
    interaction: &mut LogInteraction,
    player: &Player,
    player_transform: &Transform,
    launch: LogLaunch,
    assets: &VisualAssets,
    log_query: &mut Query<
        (Entity, &mut LogBody, &mut Transform),
        (Without<Player>, Without<MainCamera>),
    >,
    trees: &Query<(&Tree, &Transform), (Without<Player>, Without<LogBody>)>,
    crushables: &Query<(Entity, &CrushableGnome, &Transform), Without<LogBody>>,
) {
    let Some(held) = interaction.held_log else {
        interaction.launch = None;
        return;
    };
    let Some(anchor) = interaction.held_anchor else {
        interaction.launch = None;
        return;
    };
    let (start, _root_rotation) = held_root_pose(world, player, player_transform, anchor);
    let half_length = match log_query.get_mut(held) {
        Ok((_entity, log, _transform)) => log_half_length(log.radius),
        Err(_) => {
            interaction.held_log = None;
            interaction.held_assembly.clear();
            interaction.held_anchor = None;
            interaction.launch = None;
            return;
        }
    };
    let poses = if interaction.held_assembly.is_empty() {
        vec![HeldLogPose {
            entity: held,
            local_translation: Vec3::ZERO,
            local_rotation: Quat::IDENTITY,
        }]
    } else {
        interaction.held_assembly.clone()
    };
    let held_entities: Vec<Entity> = poses.iter().map(|pose| pose.entity).collect();
    let obstacles: Vec<LogSnapshot> = log_query
        .iter_mut()
        .filter_map(|(entity, log, transform)| {
            (!held_entities.contains(&entity) && !log.state.is_flying())
                .then(|| log_snapshot(entity, &log, &transform))
        })
        .collect();
    let tree_obstacles = tree_obstacle_snapshots(trees);
    let gnome_obstacles = gnome_snapshots(world, crushables);
    let held_radius = match log_query.get_mut(held) {
        Ok((_entity, log, _transform)) => log_collision_radius(log.radius),
        Err(_) => 0.16,
    };
    let path = log_launch_path(
        start,
        half_length,
        held_radius,
        launch.target_xz,
        launch.arch,
        launch.facing,
        world,
        &obstacles,
        &tree_obstacles,
        &gnome_obstacles,
    );

    spawn_throw_release_effect(commands, assets, start, facing_dir(launch.facing));

    for pose in poses {
        if let Ok((entity, mut log, mut transform)) = log_query.get_mut(pose.entity) {
            commands.entity(entity).remove::<Floater>();
            log.state = LogState::Flying;
            log.velocity = Vec2::ZERO;
            log.support = None;
            let start_translation = transform.translation;
            let start_rotation = transform.rotation;
            let end_translation = path.center + path.rotation * pose.local_translation;
            let end_rotation = path.rotation * pose.local_rotation;
            transform.translation = start_translation;
            transform.rotation = start_rotation;
            commands.entity(entity).insert(FlyingLog {
                start_translation,
                end_translation,
                start_rotation,
                end_rotation,
                elapsed: 0.0,
                duration: path.duration,
                arc_height: path.arc_height,
                trail_timer: 0.0,
                support: path.hit_log,
                impact: (pose.entity == held).then_some(FlightImpact {
                    contact: path.contact,
                    hit_log: path.hit_log,
                    hit_crushable: path.hit_gnome,
                }),
            });
        }
    }

    interaction.held_log = None;
    interaction.held_assembly.clear();
    interaction.held_anchor = None;
    interaction.launch = None;
    interaction.slam = None;
}

fn crush_gnome(
    commands: &mut Commands,
    assets: &VisualAssets,
    gnome: Entity,
    contact: Vec3,
    log_rotation: Quat,
) {
    commands.entity(gnome).despawn();
    let axis = log_rotation * Vec3::X;
    let yaw = axis.z.atan2(axis.x);
    spawn_crush_effect(commands, assets, contact, axis);
    commands.spawn((
        Name::new("Squished gnome"),
        Mesh3d(assets.squished_gnome_mesh.clone()),
        MeshMaterial3d(assets.vertex_material.clone()),
        Transform::from_xyz(contact.x, contact.y - 0.03, contact.z)
            .with_rotation(Quat::from_rotation_y(-yaw)),
        SquishedGnome,
    ));
}

fn spawn_chop_effect(
    commands: &mut Commands,
    assets: &VisualAssets,
    origin: Vec3,
    facing: Vec2,
    seed: f32,
) {
    let side = Vec2::new(-facing.y, facing.x);
    for i in 0..5 {
        let jitter = hash01(seed, i) * 2.0 - 1.0;
        let dir = (facing * (0.75 + hash01(seed + 1.7, i) * 0.35) + side * jitter * 0.65)
            .normalize_or_zero();
        let velocity = Vec3::new(
            dir.x * (1.1 + hash01(seed + 3.0, i) * 1.0),
            1.0 + hash01(seed + 4.0, i) * 0.9,
            dir.y * (1.1 + hash01(seed + 5.0, i) * 1.0),
        );
        let spin = (hash01(seed + 6.0, i) * 2.0 - 1.0) * 14.0;
        let mesh = if i % 2 == 0 {
            assets.wood_chip_mesh.clone()
        } else {
            assets.leaf_mesh.clone()
        };
        spawn_visual_effect(
            commands,
            "Chop chip",
            mesh,
            assets.effect_material.clone(),
            Transform::from_translation(origin + Vec3::Y * (hash01(seed + 7.0, i) * 0.28))
                .with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    dir.y.atan2(dir.x),
                    hash01(seed + 8.0, i) * 1.2,
                    jitter * 0.8,
                ))
                .with_scale(Vec3::splat(0.9 + hash01(seed + 9.0, i) * 0.45)),
            VisualEffect {
                age: 0.0,
                lifetime: 0.34 + hash01(seed + 10.0, i) * 0.18,
                velocity,
                gravity: EFFECT_GRAVITY,
                spin,
                start_scale: Vec3::splat(0.9),
                end_scale: Vec3::splat(0.25),
            },
        );
    }

    for i in 0..2 {
        spawn_dust_puff(
            commands,
            assets,
            origin + Vec3::new(side.x, 0.0, side.y) * ((hash01(seed + 11.0, i) - 0.5) * 0.35),
            0.16 + hash01(seed + 12.0, i) * 0.08,
            0.42 + hash01(seed + 13.0, i) * 0.16,
        );
    }
}

fn spawn_tree_fall_effect(
    commands: &mut Commands,
    assets: &VisualAssets,
    origin: Vec3,
    fall_dir: Vec2,
    scale: f32,
) {
    spawn_impact_ring(
        commands,
        assets,
        origin + Vec3::Y * 0.025,
        0.55 * scale,
        1.55 * scale,
    );
    for i in 0..9 {
        let spread = hash01(origin.x + origin.z, i) * std::f32::consts::TAU;
        let radial = Vec2::new(spread.cos(), spread.sin());
        let dir = (fall_dir * 0.75 + radial * 0.55).normalize_or_zero();
        let mesh = if i % 3 == 0 {
            assets.wood_chip_mesh.clone()
        } else {
            assets.leaf_mesh.clone()
        };
        spawn_visual_effect(
            commands,
            "Tree fall debris",
            mesh,
            assets.effect_material.clone(),
            Transform::from_translation(
                origin + Vec3::new(radial.x, 0.15 + hash01(origin.x, i) * 0.55, radial.y) * 0.35,
            )
            .with_rotation(Quat::from_rotation_y(spread))
            .with_scale(Vec3::splat(1.2 * scale)),
            VisualEffect {
                age: 0.0,
                lifetime: 0.55 + hash01(origin.z + 2.0, i) * 0.25,
                velocity: Vec3::new(
                    dir.x * (1.2 + hash01(origin.x + 3.0, i) * 1.5),
                    1.3 + hash01(origin.z + 4.0, i) * 1.2,
                    dir.y * (1.2 + hash01(origin.x + 5.0, i) * 1.5),
                ),
                gravity: EFFECT_GRAVITY,
                spin: (hash01(origin.z + 6.0, i) * 2.0 - 1.0) * 10.0,
                start_scale: Vec3::splat(1.0),
                end_scale: Vec3::splat(0.2),
            },
        );
    }
}

fn spawn_throw_release_effect(
    commands: &mut Commands,
    assets: &VisualAssets,
    origin: Vec3,
    facing: Vec2,
) {
    spawn_impact_ring(commands, assets, origin + Vec3::Y * 0.03, 0.38, 1.05);
    for i in 0..4 {
        let side = Vec2::new(-facing.y, facing.x);
        let offset = side * ((hash01(origin.x + origin.z, i) - 0.5) * 0.45);
        spawn_dust_puff(
            commands,
            assets,
            origin + Vec3::new(offset.x, 0.05, offset.y)
                - Vec3::new(facing.x, 0.0, facing.y) * 0.25,
            0.12,
            0.35,
        );
    }
}

fn spawn_throw_trail_effect(
    commands: &mut Commands,
    assets: &VisualAssets,
    origin: Vec3,
    axis: Vec3,
) {
    let yaw = axis.z.atan2(axis.x);
    spawn_visual_effect(
        commands,
        "Throw trail",
        assets.dust_puff_mesh.clone(),
        assets.effect_material.clone(),
        Transform::from_translation(origin - Vec3::Y * 0.05)
            .with_rotation(Quat::from_rotation_y(-yaw))
            .with_scale(Vec3::splat(0.45)),
        VisualEffect {
            age: 0.0,
            lifetime: 0.18,
            velocity: Vec3::new(-axis.x, 0.08, -axis.z).normalize_or_zero() * 0.35,
            gravity: 0.0,
            spin: 3.0,
            start_scale: Vec3::splat(0.35),
            end_scale: Vec3::splat(1.25),
        },
    );
}

fn spawn_log_impact_effect(
    commands: &mut Commands,
    assets: &VisualAssets,
    origin: Vec3,
    axis: Vec3,
) {
    spawn_impact_ring(commands, assets, origin + Vec3::Y * 0.035, 0.45, 1.45);
    let base_angle = axis.z.atan2(axis.x);
    for i in 0..7 {
        let angle =
            base_angle + (hash01(origin.x * 1.7 + origin.z, i) - 0.5) * std::f32::consts::PI * 1.2;
        let dir = Vec2::new(angle.cos(), angle.sin());
        spawn_visual_effect(
            commands,
            "Impact spark",
            assets.spark_mesh.clone(),
            assets.effect_material.clone(),
            Transform::from_translation(origin + Vec3::Y * (0.08 + hash01(origin.y, i) * 0.18))
                .with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    -angle,
                    0.55 + hash01(origin.x + 2.0, i) * 0.55,
                    0.0,
                ))
                .with_scale(Vec3::splat(0.85 + hash01(origin.z + 3.0, i) * 0.55)),
            VisualEffect {
                age: 0.0,
                lifetime: 0.20 + hash01(origin.z + 4.0, i) * 0.12,
                velocity: Vec3::new(dir.x * 2.2, 1.0 + hash01(origin.x + 5.0, i), dir.y * 2.2),
                gravity: EFFECT_GRAVITY * 1.35,
                spin: (hash01(origin.y + 6.0, i) * 2.0 - 1.0) * 8.0,
                start_scale: Vec3::splat(1.0),
                end_scale: Vec3::splat(0.05),
            },
        );
    }
    for i in 0..3 {
        let angle = hash01(origin.x - origin.z, i) * std::f32::consts::TAU;
        spawn_dust_puff(
            commands,
            assets,
            origin + Vec3::new(angle.cos(), 0.0, angle.sin()) * 0.18,
            0.20,
            0.72,
        );
    }
}

fn spawn_crush_effect(commands: &mut Commands, assets: &VisualAssets, origin: Vec3, axis: Vec3) {
    spawn_log_impact_effect(commands, assets, origin, axis);
    spawn_visual_effect(
        commands,
        "Crush pop",
        assets.impact_ring_mesh.clone(),
        assets.effect_material.clone(),
        Transform::from_translation(origin + Vec3::Y * 0.05)
            .with_rotation(Quat::from_rotation_y(-axis.z.atan2(axis.x)))
            .with_scale(Vec3::splat(0.32)),
        VisualEffect {
            age: 0.0,
            lifetime: 0.22,
            velocity: Vec3::Y * 0.08,
            gravity: 0.0,
            spin: 0.0,
            start_scale: Vec3::splat(0.28),
            end_scale: Vec3::splat(1.15),
        },
    );
}

fn spawn_impact_ring(
    commands: &mut Commands,
    assets: &VisualAssets,
    origin: Vec3,
    start_scale: f32,
    end_scale: f32,
) {
    spawn_visual_effect(
        commands,
        "Impact ring",
        assets.impact_ring_mesh.clone(),
        assets.effect_material.clone(),
        Transform::from_translation(origin).with_scale(Vec3::splat(start_scale)),
        VisualEffect {
            age: 0.0,
            lifetime: 0.20,
            velocity: Vec3::ZERO,
            gravity: 0.0,
            spin: 0.0,
            start_scale: Vec3::splat(start_scale),
            end_scale: Vec3::splat(end_scale),
        },
    );
}

fn spawn_dust_puff(
    commands: &mut Commands,
    assets: &VisualAssets,
    origin: Vec3,
    start_scale: f32,
    end_scale: f32,
) {
    spawn_visual_effect(
        commands,
        "Dust puff",
        assets.dust_puff_mesh.clone(),
        assets.effect_material.clone(),
        Transform::from_translation(origin + Vec3::Y * 0.045).with_scale(Vec3::splat(start_scale)),
        VisualEffect {
            age: 0.0,
            lifetime: 0.28,
            velocity: Vec3::Y * 0.16,
            gravity: 0.25,
            spin: 1.2,
            start_scale: Vec3::splat(start_scale),
            end_scale: Vec3::splat(end_scale),
        },
    );
}

fn spawn_visual_effect(
    commands: &mut Commands,
    name: &'static str,
    mesh: Handle<Mesh>,
    material: Handle<StandardMaterial>,
    transform: Transform,
    effect: VisualEffect,
) {
    commands.spawn((
        Name::new(name),
        Mesh3d(mesh),
        MeshMaterial3d(material),
        transform,
        effect,
    ));
}

fn position_held_assembly(
    world: &IslandWorld,
    player: &Player,
    player_transform: &Transform,
    interaction: &LogInteraction,
    log_query: &mut Query<
        (Entity, &mut LogBody, &mut Transform),
        (Without<Player>, Without<MainCamera>),
    >,
) {
    let Some(held) = interaction.held_log else {
        return;
    };
    let Some(anchor) = interaction.held_anchor else {
        return;
    };
    let (root_translation, root_rotation) = held_root_pose(world, player, player_transform, anchor);

    let Some((root_translation, root_rotation, root_state)) = ({
        let Ok((_entity, mut root_log, mut root_transform)) = log_query.get_mut(held) else {
            return;
        };
        root_log.velocity = Vec2::ZERO;
        root_transform.translation = root_translation;
        root_transform.rotation = root_rotation;
        Some((root_translation, root_rotation, root_log.state))
    }) else {
        return;
    };

    for pose in interaction.held_assembly.clone() {
        if pose.entity == held {
            continue;
        }
        if let Ok((_entity, mut log, mut transform)) = log_query.get_mut(pose.entity) {
            log.state = root_state;
            log.velocity = Vec2::ZERO;
            transform.translation = root_translation + root_rotation * pose.local_translation;
            transform.rotation = root_rotation * pose.local_rotation;
        }
    }
}

fn held_root_pose(
    world: &IslandWorld,
    player: &Player,
    player_transform: &Transform,
    anchor: HeldAnchor,
) -> (Vec3, Quat) {
    let player_xz = Vec2::new(
        player_transform.translation.x,
        player_transform.translation.z,
    );
    let root_xz = player_xz + rotate_xz(anchor.local_offset, player.facing);
    let root_translation = Vec3::new(
        root_xz.x,
        world.surface_y(root_xz) + anchor.surface_clearance + LOG_CARRY_LIFT,
        root_xz.y,
    );
    let root_rotation = player_yaw_rotation(player.facing)
        * Quat::from_rotation_y(anchor.yaw_offset)
        * anchor.local_rotation;
    (root_translation, root_rotation)
}

fn connected_log_component(start: Entity, ties: &[LogTie]) -> Vec<Entity> {
    let mut stack = vec![start];
    let mut visited = Vec::new();

    while let Some(entity) = stack.pop() {
        if visited.contains(&entity) {
            continue;
        }
        visited.push(entity);

        for tie in ties {
            if tie.a == entity && !visited.contains(&tie.b) {
                stack.push(tie.b);
            } else if tie.b == entity && !visited.contains(&tie.a) {
                stack.push(tie.a);
            }
        }
    }

    visited
}

fn held_component_entities(interaction: &LogInteraction, held: Entity) -> Vec<Entity> {
    if interaction.held_assembly.is_empty() {
        vec![held]
    } else {
        interaction
            .held_assembly
            .iter()
            .map(|pose| pose.entity)
            .collect()
    }
}

fn rotate_held_log(
    interaction: &mut LogInteraction,
    log_query: &mut Query<
        (Entity, &mut LogBody, &mut Transform),
        (Without<Player>, Without<MainCamera>),
    >,
) {
    let Some(held) = interaction.held_log else {
        return;
    };
    let Ok((_entity, mut log, _transform)) = log_query.get_mut(held) else {
        interaction.held_log = None;
        interaction.held_anchor = None;
        return;
    };

    let (next_state, tilt) = match log.state {
        LogState::CarriedFlat => (
            LogState::CarriedUpright,
            Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
        ),
        LogState::CarriedUpright => (
            LogState::CarriedFlat,
            Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2),
        ),
        other => (other, Quat::IDENTITY),
    };
    if let Some(anchor) = &mut interaction.held_anchor {
        anchor.local_rotation *= tilt;
    }
    log.state = next_state;
}

fn rotate_held_assembly_yaw(interaction: &mut LogInteraction, scroll_delta: f32) {
    if let Some(anchor) = &mut interaction.held_anchor {
        anchor.yaw_offset += scroll_delta * LOG_HELD_SCROLL_YAW_STEP;
    }
}

fn launch_target_xz(
    cursor_xz: Option<Vec2>,
    camera_mode: CameraMode,
    look_pitch: f32,
    player: &Player,
    player_transform: &Transform,
    world: &IslandWorld,
) -> Vec2 {
    let player_xz = Vec2::new(
        player_transform.translation.x,
        player_transform.translation.z,
    );

    match camera_mode {
        CameraMode::Isometric => cursor_xz
            .unwrap_or_else(|| player_xz + facing_dir(player.facing) * LOG_LAUNCH_DEFAULT_DISTANCE),
        CameraMode::Shoulder | CameraMode::FirstPerson => view_launch_target_xz(
            player_xz,
            player_transform.translation.y,
            player.facing,
            look_pitch,
            world,
        ),
    }
}

fn view_launch_target_xz(
    player_xz: Vec2,
    player_y: f32,
    facing: f32,
    look_pitch: f32,
    world: &IslandWorld,
) -> Vec2 {
    let forward = facing_dir(facing);
    let terrain_y = world.surface_y(player_xz);
    let eye_y = player_y + 0.75;
    let drop_to_ground = (eye_y - terrain_y).max(0.35);
    let horizontal = look_pitch.cos().abs().max(0.08);
    let downward = (-look_pitch.sin()).max(0.0);
    let distance = if downward > 0.025 {
        (drop_to_ground * horizontal / downward).clamp(1.8, LOG_LAUNCH_MAX_DISTANCE)
    } else {
        LOG_LAUNCH_MAX_DISTANCE
    };

    player_xz + forward * distance
}

fn pick_front_log(player: Vec2, facing: Vec2, logs: &[LogSnapshot]) -> Option<Entity> {
    logs.iter()
        .filter_map(|log| {
            if log.state.is_carried() || log.state.is_flying() {
                return None;
            }

            let (start, end, radius) = log_capsule_snapshot(log);
            let closest = closest_point_on_segment(player, start, end);
            let to_log = closest - player;
            let distance = to_log.length();
            if distance > LOG_GRAB_REACH + radius || distance <= f32::EPSILON {
                return None;
            }
            let forward_dot = facing.dot(to_log / distance);
            (forward_dot >= LOG_GRAB_FORWARD_DOT).then_some((log.entity, distance))
        })
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(entity, _distance)| entity)
}

fn pick_log_anchor(
    screen_pos: Vec2,
    cameras: &Query<(&Camera, &GlobalTransform), (With<MainCamera>, Without<LogBody>)>,
    logs: &[LogSnapshot],
) -> Option<BindAnchor> {
    logs.iter()
        .filter_map(|log| {
            let cursor = screen_world_xz_at_y(screen_pos, log.y + LOG_ROPE_LOCAL_Y, cameras)?;
            let (start, end, radius) = log_capsule_snapshot(log);
            let cursor_distance = distance_to_segment(cursor, start, end);
            if cursor_distance > LOG_TIE_REACH.max(radius + 0.5) {
                return None;
            }

            let local = log_local_anchor(cursor, log);
            let world = log_anchor_world_snapshot(log, local);
            Some((
                BindAnchor {
                    log: log.entity,
                    local,
                    world,
                },
                cursor_distance,
            ))
        })
        .min_by(|(_, a), (_, b)| a.total_cmp(b))
        .map(|(anchor, _distance)| anchor)
}

fn remove_nearest_tie(
    interaction: &mut LogInteraction,
    cursor: Vec2,
    logs: &[LogSnapshot],
) -> Option<LogTie> {
    let (index, distance) = interaction
        .ties
        .iter()
        .enumerate()
        .filter_map(|(index, tie)| {
            let a = logs.iter().find(|log| log.entity == tie.a)?;
            let b = logs.iter().find(|log| log.entity == tie.b)?;
            let a_world = log_anchor_world_snapshot(a, tie.a_anchor);
            let b_world = log_anchor_world_snapshot(b, tie.b_anchor);
            let a_xz = Vec2::new(a_world.x, a_world.z);
            let b_xz = Vec2::new(b_world.x, b_world.z);
            Some((index, distance_to_segment(cursor, a_xz, b_xz)))
        })
        .min_by(|(_, a), (_, b)| a.total_cmp(b))?;

    (distance <= BIND_ROPE_PICK_RADIUS).then(|| interaction.ties.swap_remove(index))
}

fn log_local_anchor(cursor: Vec2, log: &LogSnapshot) -> Vec2 {
    let delta = Vec3::new(cursor.x - log.xz.x, 0.0, cursor.y - log.xz.y);
    let local = log.rotation.inverse() * delta;
    let half_length = (log.radius * LOG_BIND_HALF_LENGTH_SCALE).max(0.48);
    let half_width = (log.radius * LOG_BIND_HALF_WIDTH_SCALE).max(0.14);
    Vec2::new(
        local.x.clamp(-half_length, half_length),
        local.z.clamp(-half_width, half_width),
    )
}

fn log_snapshots(
    logs: &mut Query<(Entity, &mut LogBody, &mut Transform), (Without<Player>, Without<Tree>)>,
) -> Vec<LogSnapshot> {
    logs.iter_mut()
        .map(|(entity, log, transform)| log_snapshot(entity, &log, &transform))
        .collect()
}

fn log_snapshots_interaction(
    logs: &mut Query<
        (Entity, &mut LogBody, &mut Transform),
        (Without<Player>, Without<MainCamera>),
    >,
) -> Vec<LogSnapshot> {
    logs.iter_mut()
        .map(|(entity, log, transform)| log_snapshot(entity, &log, &transform))
        .collect()
}

fn log_snapshot(entity: Entity, log: &LogBody, transform: &Transform) -> LogSnapshot {
    LogSnapshot {
        entity,
        xz: Vec2::new(transform.translation.x, transform.translation.z),
        y: transform.translation.y,
        radius: log.radius,
        rotation: transform.rotation,
        state: log.state,
    }
}

fn gnome_snapshots(
    world: &IslandWorld,
    gnomes: &Query<(Entity, &CrushableGnome, &Transform), Without<LogBody>>,
) -> Vec<GnomeSnapshot> {
    gnomes
        .iter()
        .map(|(entity, crushable, transform)| {
            let xz = Vec2::new(transform.translation.x, transform.translation.z);
            GnomeSnapshot {
                entity,
                xz,
                ground_y: world.surface_y(xz),
                center_y: transform.translation.y,
                radius: crushable.radius * transform.scale.x.max(transform.scale.z),
            }
        })
        .collect()
}

fn tree_obstacle_snapshots<F: QueryFilter>(
    trees: &Query<(&Tree, &Transform), F>,
) -> Vec<TreeObstacleSnapshot> {
    trees
        .iter()
        .map(|(tree, transform)| {
            let radius = tree.radius.max(0.18);
            TreeObstacleSnapshot {
                xz: Vec2::new(transform.translation.x, transform.translation.z),
                ground_y: transform.translation.y,
                radius,
                height: (tree.radius * TREE_LOG_HEIGHT_SCALE).max(TREE_LOG_MIN_HEIGHT),
            }
        })
        .collect()
}

fn log_support_y(logs: &[LogSnapshot], xz: Vec2) -> Option<f32> {
    logs.iter()
        .filter_map(|log| match log.state {
            LogState::Loose => {
                let (start, end, collision_radius) = log_capsule_snapshot(log);
                let walk_radius = log_walk_radius(log.radius, collision_radius);
                (distance_to_segment(xz, start, end) <= walk_radius)
                    .then_some(log.y + LOG_WALK_CLEARANCE)
            }
            LogState::Rooted if log_uses_capsule_hitbox(log.state, log.rotation) => {
                let (start, end, collision_radius) = log_capsule_snapshot(log);
                let walk_radius = log_walk_radius(log.radius, collision_radius);
                (distance_to_segment(xz, start, end) <= walk_radius)
                    .then_some(log.y + LOG_WALK_CLEARANCE)
            }
            LogState::Rooted => {
                let walk_radius = log_collision_radius(log.radius) + PLAYER_RADIUS * 1.3;
                (xz.distance(log.xz) <= walk_radius)
                    .then_some(rooted_log_support_y(log.radius, log.y))
            }
            LogState::CarriedFlat | LogState::CarriedUpright | LogState::Flying => None,
        })
        .max_by(|a, b| a.total_cmp(b))
}

fn plank_support_y(logs: &[LogSnapshot], ties: &[LogTie], xz: Vec2) -> Option<f32> {
    ties.iter()
        .filter_map(|tie| {
            let a = logs.iter().find(|log| log.entity == tie.a)?;
            let b = logs.iter().find(|log| log.entity == tie.b)?;
            if a.state.is_carried()
                || a.state.is_flying()
                || b.state.is_carried()
                || b.state.is_flying()
            {
                return None;
            }

            let a_world = log_anchor_world_snapshot(a, tie.a_anchor);
            let b_world = log_anchor_world_snapshot(b, tie.b_anchor);
            let a_xz = Vec2::new(a_world.x, a_world.z);
            let b_xz = Vec2::new(b_world.x, b_world.z);
            let width = LOG_PLANK_WALK_WIDTH + PLAYER_RADIUS * 0.85;
            (distance_to_segment(xz, a_xz, b_xz) <= width)
                .then_some(a_world.y.max(b_world.y) + LOG_WALK_CLEARANCE)
        })
        .max_by(|a, b| a.total_cmp(b))
}

fn structure_support_y(logs: &[LogSnapshot], ties: &[LogTie], xz: Vec2) -> Option<f32> {
    log_support_y(logs, xz)
        .into_iter()
        .chain(plank_support_y(logs, ties, xz))
        .max_by(|a, b| a.total_cmp(b))
}

fn has_walk_support(world: &IslandWorld, logs: &[LogSnapshot], ties: &[LogTie], xz: Vec2) -> bool {
    world.is_walkable(xz, PLAYER_RADIUS) || structure_support_y(logs, ties, xz).is_some()
}

fn add_log_tie(interaction: &mut LogInteraction, a: BindAnchor, b: BindAnchor) {
    let length = Vec2::new(a.world.x, a.world.z)
        .distance(Vec2::new(b.world.x, b.world.z))
        .clamp(LOG_TIE_MIN_LENGTH, LOG_TIE_MAX_LENGTH);
    interaction.ties.push(LogTie {
        a: a.log,
        b: b.log,
        a_anchor: a.local,
        b_anchor: b.local,
        length,
    });
}

fn draw_plank_gizmo(gizmos: &mut Gizmos, a: Vec3, b: Vec3, color: Color) {
    let delta = b - a;
    let side = Vec3::new(-delta.z, 0.0, delta.x).normalize_or_zero() * LOG_PLANK_GIZMO_WIDTH;
    let lift = Vec3::Y * 0.015;
    gizmos.line(a + lift, b + lift, color);
    gizmos.line(a + side, b + side, color);
    gizmos.line(a - side, b - side, color);
}

fn draw_launch_preview(
    gizmos: &mut Gizmos,
    world: &IslandWorld,
    interaction: &LogInteraction,
    logs: &Query<(Entity, &LogBody, &Transform)>,
    trees: &Query<(&Tree, &Transform), Without<LogBody>>,
    gnomes: &Query<(Entity, &CrushableGnome, &Transform), Without<LogBody>>,
) {
    let (Some(launch), Some(held)) = (interaction.launch, interaction.held_log) else {
        return;
    };
    let Ok((_entity, log, transform)) = logs.get(held) else {
        return;
    };
    let held_entities = held_component_entities(interaction, held);
    let obstacles: Vec<LogSnapshot> = logs
        .iter()
        .filter_map(|(entity, log, transform)| {
            (!held_entities.contains(&entity) && !log.state.is_flying())
                .then(|| log_snapshot(entity, log, transform))
        })
        .collect();
    let tree_obstacles = tree_obstacle_snapshots(trees);
    let gnome_obstacles = gnome_snapshots(world, gnomes);
    let path = log_launch_path(
        transform.translation,
        log_half_length(log.radius),
        log_collision_radius(log.radius),
        launch.target_xz,
        launch.arch,
        launch.facing,
        world,
        &obstacles,
        &tree_obstacles,
        &gnome_obstacles,
    );
    let ready = launch.elapsed >= LOG_LAUNCH_HOLD_SECS;
    let color = if ready {
        Color::srgb(0.58, 0.96, 0.48)
    } else {
        Color::srgb(0.90, 0.54, 0.20)
    };
    let charge = (launch.elapsed / LOG_LAUNCH_HOLD_SECS).clamp(0.0, 1.0);

    draw_launch_charge_bar(gizmos, transform.translation, launch.facing, charge, ready);
    draw_launch_origin_marker(gizmos, transform.translation, launch.facing, charge, color);

    for (index, pair) in path.points.windows(2).enumerate() {
        let segment_color = if ready || index % 2 == 0 {
            color
        } else {
            Color::srgb(0.58, 0.43, 0.30)
        };
        gizmos.line(pair[0], pair[1], segment_color);
    }

    draw_launch_landing_marker(gizmos, &path, color, ready);
}

fn draw_slam_preview(
    gizmos: &mut Gizmos,
    world: &IslandWorld,
    interaction: &LogInteraction,
    logs: &Query<(Entity, &LogBody, &Transform)>,
) {
    let (Some(slam), Some(held)) = (interaction.slam, interaction.held_log) else {
        return;
    };
    let Ok((_entity, log, transform)) = logs.get(held) else {
        return;
    };

    let charge = (slam.elapsed / LOG_LAUNCH_HOLD_SECS).clamp(0.0, 1.0);
    let ready = slam.elapsed >= LOG_LAUNCH_HOLD_SECS;
    let color = if ready {
        Color::srgb(0.58, 0.96, 0.48)
    } else {
        Color::srgb(0.90, 0.54, 0.20)
    };
    let axis = transform.rotation * Vec3::X;
    let facing = if axis.x.abs() + axis.z.abs() > f32::EPSILON {
        axis.z.atan2(axis.x)
    } else {
        0.0
    };
    draw_launch_charge_bar(gizmos, transform.translation, facing, charge, ready);

    let xz = Vec2::new(transform.translation.x, transform.translation.z);
    let planted = Vec3::new(
        xz.x,
        world.surface_y(xz) + log_half_length(log.radius) * LOG_ROOT_SINK + 0.04,
        xz.y,
    );
    let radius = 0.24 + charge * 0.28;
    gizmos.line(
        planted - Vec3::X * radius,
        planted + Vec3::X * radius,
        color,
    );
    gizmos.line(
        planted - Vec3::Z * radius,
        planted + Vec3::Z * radius,
        color,
    );
    gizmos.line(
        planted + Vec3::new(-radius, 0.0, -radius) * 0.72,
        planted + Vec3::new(radius, 0.0, radius) * 0.72,
        color,
    );
    gizmos.line(
        planted + Vec3::new(-radius, 0.0, radius) * 0.72,
        planted + Vec3::new(radius, 0.0, -radius) * 0.72,
        color,
    );
}

fn draw_launch_charge_bar(
    gizmos: &mut Gizmos,
    held_center: Vec3,
    facing: f32,
    charge: f32,
    ready: bool,
) {
    let forward = Vec3::new(facing.cos(), 0.0, facing.sin()).normalize_or_zero();
    let right = Vec3::new(-forward.z, 0.0, forward.x).normalize_or_zero();
    let right = if right.length_squared() > f32::EPSILON {
        right
    } else {
        Vec3::X
    };
    let center = held_center + Vec3::Y * 0.92 - forward * 0.10;
    let left = center - right * (LOG_LAUNCH_BAR_WIDTH * 0.5);
    let right_edge = center + right * (LOG_LAUNCH_BAR_WIDTH * 0.5);
    let fill_end = left.lerp(right_edge, charge);
    let back = Color::srgb(0.20, 0.20, 0.17);
    let fill = if ready {
        Color::srgb(0.54, 1.0, 0.46)
    } else {
        Color::srgb(1.0, 0.66, 0.22)
    };

    for offset in [-0.018, 0.0, 0.018] {
        let lift = Vec3::Y * offset;
        gizmos.line(left + lift, right_edge + lift, back);
        gizmos.line(left + lift, fill_end + lift, fill);
    }

    let tick = Vec3::Y * 0.08;
    gizmos.line(left - tick, left + tick, back);
    gizmos.line(right_edge - tick, right_edge + tick, fill);
}

fn draw_launch_origin_marker(
    gizmos: &mut Gizmos,
    held_center: Vec3,
    facing: f32,
    charge: f32,
    color: Color,
) {
    let forward = Vec3::new(facing.cos(), 0.0, facing.sin()).normalize_or_zero();
    let right = Vec3::new(-forward.z, 0.0, forward.x).normalize_or_zero();
    let lift = Vec3::Y * (0.10 + charge * 0.08);
    let width = 0.22 + charge * 0.18;
    let length = 0.42 + charge * 0.26;
    gizmos.line(
        held_center + lift + forward * length,
        held_center + lift - forward * length,
        color,
    );
    gizmos.line(
        held_center + lift + right * width,
        held_center + lift - right * width,
        color,
    );
}

fn draw_launch_landing_marker(gizmos: &mut Gizmos, path: &LaunchPath, color: Color, ready: bool) {
    let landing = path.contact + Vec3::Y * 0.04;
    let axis = path.rotation * Vec3::X;
    let forward = Vec3::new(axis.x, 0.0, axis.z).normalize_or_zero();
    let forward = if forward.length_squared() > f32::EPSILON {
        forward
    } else {
        Vec3::X
    };
    let side = Vec3::new(-forward.z, 0.0, forward.x);
    let radius = if ready {
        LOG_LAUNCH_MARK_RADIUS * 1.16
    } else {
        LOG_LAUNCH_MARK_RADIUS
    };
    let front = landing + forward * radius;
    let right = landing + side * radius * 0.72;
    let back = landing - forward * radius;
    let left = landing - side * radius * 0.72;

    gizmos.line(front, right, color);
    gizmos.line(right, back, color);
    gizmos.line(back, left, color);
    gizmos.line(left, front, color);
    gizmos.line(front, back, color);
    gizmos.line(left, right, color);

    if ready {
        let lift = Vec3::Y * 0.18;
        gizmos.line(landing, landing + lift, Color::srgb(0.72, 1.0, 0.56));
        gizmos.line(
            front + lift * 0.45,
            back + lift * 0.45,
            Color::srgb(0.72, 1.0, 0.56),
        );
    }
}

struct LaunchPath {
    points: Vec<Vec3>,
    contact: Vec3,
    center: Vec3,
    rotation: Quat,
    hit_log: Option<Entity>,
    hit_gnome: Option<Entity>,
    duration: f32,
    arc_height: f32,
}

struct LaunchLogContact {
    entity: Entity,
    point: Vec3,
}

struct LaunchTreeContact {
    point: Vec3,
}

struct LaunchGnomeContact {
    entity: Entity,
    point: Vec3,
}

fn log_launch_path(
    start_center: Vec3,
    half_length: f32,
    collision_radius: f32,
    target_xz: Vec2,
    arch: f32,
    fallback_facing: f32,
    world: &IslandWorld,
    obstacles: &[LogSnapshot],
    tree_obstacles: &[TreeObstacleSnapshot],
    gnomes: &[GnomeSnapshot],
) -> LaunchPath {
    let start_xz = Vec2::new(start_center.x, start_center.z);
    let target_xz = clamped_launch_target(start_xz, target_xz, fallback_facing);
    let delta = target_xz - start_xz;
    let horizontal = if delta.length_squared() > f32::EPSILON {
        delta.normalize()
    } else {
        facing_dir(fallback_facing)
    };
    let horizontal_axis = Vec3::new(horizontal.x, 0.0, horizontal.y).normalize_or_zero();
    let target_contact = Vec3::new(target_xz.x, world.surface_y(target_xz) + 0.06, target_xz.y);
    let start_contact = start_center + horizontal_axis * half_length;
    let distance = start_xz.distance(target_xz);
    let arch = arch.clamp(LOG_LAUNCH_MIN_ARCH, LOG_LAUNCH_MAX_ARCH);
    let control_t = 0.48 + arch * 0.42;
    let control_xz = Vec2::new(start_contact.x, start_contact.z).lerp(target_xz, control_t);
    let apex_lift = LOG_LAUNCH_BASE_APEX
        + distance * LOG_LAUNCH_DISTANCE_APEX
        + arch * arch * LOG_LAUNCH_ARCH_APEX;
    let duration = (distance / LOG_FLIGHT_SPEED + arch * (0.10 / 3.0))
        .clamp(LOG_FLIGHT_MIN_DURATION, LOG_FLIGHT_MAX_DURATION);
    let arc_height = (apex_lift * 0.45).max(0.24);
    let control = Vec3::new(
        control_xz.x,
        start_contact.y.max(target_contact.y) + apex_lift,
        control_xz.y,
    );
    let mut points = Vec::with_capacity(LOG_LAUNCH_PREVIEW_STEPS + 1);
    let mut contact = start_center;
    let mut center = start_center;
    let mut impact_axis = horizontal_axis;
    let mut hit_log = None;
    let mut hit_gnome = None;
    let mut hit = false;

    points.push(start_contact);
    for step in 1..=LOG_LAUNCH_PREVIEW_STEPS {
        let t = step as f32 / LOG_LAUNCH_PREVIEW_STEPS as f32;
        let mut point = quadratic_bezier(start_contact, control, target_contact, t);
        let tangent = quadratic_bezier_tangent(start_contact, control, target_contact, t);
        let axis = tangent.normalize_or_zero();
        if let Some(gnome_contact) = launch_gnome_contact(point, collision_radius, gnomes) {
            contact = gnome_contact.point;
            impact_axis = axis;
            center = contact - impact_axis * half_length;
            points.push(contact);
            hit_gnome = Some(gnome_contact.entity);
            hit = true;
            break;
        }
        if let Some(tree_contact) = launch_tree_contact(point, collision_radius, tree_obstacles) {
            contact = tree_contact.point;
            impact_axis = axis;
            center = contact - impact_axis * half_length;
            points.push(contact);
            hit = true;
            break;
        }
        if let Some(log_contact) =
            launch_log_contact(point, collision_radius, horizontal_axis, obstacles)
        {
            contact = log_contact.point;
            impact_axis = horizontal_axis;
            center = contact - impact_axis * half_length;
            points.push(contact);
            hit_log = Some(log_contact.entity);
            hit = true;
            break;
        }

        let xz = Vec2::new(point.x, point.z);
        let surface_y = world.surface_y(xz) + 0.06;
        if point.y <= surface_y {
            point.y = surface_y;
            contact = point;
            impact_axis = axis;
            center = contact - impact_axis * half_length;
            points.push(point);
            hit = true;
            break;
        }
        contact = point;
        center = point - axis * half_length;
        impact_axis = axis;
        points.push(point);
    }

    if !hit {
        contact = target_contact;
        impact_axis = quadratic_bezier_tangent(start_contact, control, target_contact, 1.0)
            .normalize_or_zero();
        center = contact - impact_axis * half_length;
        if let Some(last) = points.last_mut() {
            *last = contact;
        }
    }

    let axis = if impact_axis.length_squared() > f32::EPSILON {
        impact_axis
    } else {
        horizontal_axis
    };
    let rotation = Quat::from_rotation_arc(Vec3::X, axis);

    LaunchPath {
        points,
        contact,
        center,
        rotation,
        hit_log,
        hit_gnome,
        duration,
        arc_height,
    }
}

fn launch_gnome_contact(
    point: Vec3,
    projectile_radius: f32,
    gnomes: &[GnomeSnapshot],
) -> Option<LaunchGnomeContact> {
    let point_xz = Vec2::new(point.x, point.z);
    let mut best: Option<(f32, LaunchGnomeContact)> = None;

    for gnome in gnomes {
        let distance = point_xz.distance(gnome.xz);
        if distance > projectile_radius + gnome.radius {
            continue;
        }

        let min_y = gnome.ground_y;
        let max_y = gnome.center_y + 0.48;
        if point.y < min_y || point.y > max_y + projectile_radius {
            continue;
        }

        if best
            .as_ref()
            .is_none_or(|(best_distance, _)| distance < *best_distance)
        {
            best = Some((
                distance,
                LaunchGnomeContact {
                    entity: gnome.entity,
                    point: Vec3::new(gnome.xz.x, gnome.ground_y + 0.06, gnome.xz.y),
                },
            ));
        }
    }

    best.map(|(_distance, contact)| contact)
}

fn launch_tree_contact(
    point: Vec3,
    projectile_radius: f32,
    trees: &[TreeObstacleSnapshot],
) -> Option<LaunchTreeContact> {
    let point_xz = Vec2::new(point.x, point.z);
    let mut best: Option<(f32, LaunchTreeContact)> = None;

    for tree in trees {
        let offset = point_xz - tree.xz;
        let distance = offset.length();
        let combined_radius = projectile_radius + tree.radius;
        if distance > combined_radius {
            continue;
        }

        if point.y < tree.ground_y || point.y > tree.ground_y + tree.height + projectile_radius {
            continue;
        }

        let normal = if distance > f32::EPSILON {
            offset / distance
        } else {
            Vec2::X
        };
        let contact_distance = (combined_radius - LOG_STACK_OVERLAP * 0.5).max(tree.radius);
        let contact_xz = tree.xz + normal * contact_distance;
        let contact = LaunchTreeContact {
            point: Vec3::new(
                contact_xz.x,
                point.y.clamp(tree.ground_y, tree.ground_y + tree.height),
                contact_xz.y,
            ),
        };
        if best
            .as_ref()
            .is_none_or(|(best_distance, _)| distance < *best_distance)
        {
            best = Some((distance, contact));
        }
    }

    best.map(|(_distance, contact)| contact)
}

fn clamped_launch_target(start_xz: Vec2, target_xz: Vec2, fallback_facing: f32) -> Vec2 {
    let delta = target_xz - start_xz;
    let distance = delta.length();
    if distance > LOG_LAUNCH_MAX_DISTANCE {
        start_xz + delta / distance * LOG_LAUNCH_MAX_DISTANCE
    } else if distance <= f32::EPSILON {
        start_xz + facing_dir(fallback_facing) * 0.1
    } else {
        target_xz
    }
}

fn launch_log_contact(
    point: Vec3,
    projectile_radius: f32,
    horizontal_axis: Vec3,
    obstacles: &[LogSnapshot],
) -> Option<LaunchLogContact> {
    let point_xz = Vec2::new(point.x, point.z);
    let fallback_normal = Vec2::new(-horizontal_axis.x, -horizontal_axis.z).normalize_or_zero();
    let mut best: Option<(f32, LaunchLogContact)> = None;

    for obstacle in obstacles {
        let (start, end, radius) = log_obstacle_capsule_snapshot(obstacle);
        let closest = closest_point_on_segment(point_xz, start, end);
        let offset = point_xz - closest;
        let distance = offset.length();
        let combined_radius = projectile_radius + radius;
        if distance > combined_radius {
            continue;
        }

        let axis_y = (obstacle.rotation * Vec3::X).y.abs();
        let vertical_extent =
            axis_y * log_half_length(obstacle.radius) + radius + projectile_radius;
        if point.y < obstacle.y - vertical_extent || point.y > obstacle.y + vertical_extent {
            continue;
        }

        let normal = if distance > f32::EPSILON {
            offset / distance
        } else if fallback_normal.length_squared() > f32::EPSILON {
            fallback_normal
        } else {
            Vec2::X
        };
        let contact_distance = (combined_radius - LOG_STACK_OVERLAP).max(projectile_radius * 0.35);
        let contact_xz = closest + normal * contact_distance;
        let point = Vec3::new(
            contact_xz.x,
            point.y.clamp(
                obstacle.y - vertical_extent + projectile_radius,
                obstacle.y + vertical_extent - projectile_radius,
            ),
            contact_xz.y,
        );
        let score = distance;
        if best
            .as_ref()
            .is_none_or(|(best_score, _)| score < *best_score)
        {
            best = Some((
                score,
                LaunchLogContact {
                    entity: obstacle.entity,
                    point,
                },
            ));
        }
    }

    best.map(|(_score, contact)| contact)
}

fn log_capsule(body: &LogBody, transform: &Transform) -> (Vec2, Vec2, f32) {
    if !log_uses_capsule_hitbox(body.state, transform.rotation) {
        let center = Vec2::new(transform.translation.x, transform.translation.z);
        return (center, center, log_collision_radius(body.radius));
    }

    log_capsule_from_parts(
        Vec2::new(transform.translation.x, transform.translation.z),
        transform.rotation,
        body.radius,
    )
}

fn log_capsule_snapshot(log: &LogSnapshot) -> (Vec2, Vec2, f32) {
    if !log_uses_capsule_hitbox(log.state, log.rotation) {
        return (log.xz, log.xz, log_collision_radius(log.radius));
    }

    log_capsule_from_parts(log.xz, log.rotation, log.radius)
}

fn log_obstacle_capsule_snapshot(log: &LogSnapshot) -> (Vec2, Vec2, f32) {
    let axis_3d = log.rotation * Vec3::X;
    let axis = Vec2::new(axis_3d.x, axis_3d.z);
    let collision_radius = log_collision_radius(log.radius);
    if axis.length_squared() <= f32::EPSILON {
        return (log.xz, log.xz, collision_radius);
    }

    let axis = axis.normalize();
    let half_length = log_half_length(log.radius);
    (
        log.xz - axis * half_length,
        log.xz + axis * half_length,
        collision_radius,
    )
}

fn support_is_valid(entity: Entity, support: Entity, logs: &[LogSnapshot]) -> bool {
    if entity == support {
        return false;
    }

    let Some(log) = logs.iter().find(|log| log.entity == entity) else {
        return false;
    };
    let Some(support_log) = logs.iter().find(|log| log.entity == support) else {
        return false;
    };
    if log.state != LogState::Rooted || support_log.state != LogState::Rooted {
        return false;
    }

    let (a_start, a_end, a_radius) = log_obstacle_capsule_snapshot(log);
    let (b_start, b_end, b_radius) = log_obstacle_capsule_snapshot(support_log);
    let (a_contact, b_contact) = closest_points_between_segments(a_start, a_end, b_start, b_end);
    a_contact.distance(b_contact) <= a_radius + b_radius + LOG_SUPPORT_CONTACT_MARGIN
}

fn log_capsule_from_parts(center: Vec2, rotation: Quat, radius: f32) -> (Vec2, Vec2, f32) {
    let axis_3d = rotation * Vec3::X;
    let axis = Vec2::new(axis_3d.x, axis_3d.z).normalize_or_zero();
    let axis = if axis.length_squared() > f32::EPSILON {
        axis
    } else {
        Vec2::X
    };
    let half_length = log_half_length(radius);
    let collision_radius = log_collision_radius(radius);
    (
        center - axis * half_length,
        center + axis * half_length,
        collision_radius,
    )
}

fn log_uses_capsule_hitbox(state: LogState, rotation: Quat) -> bool {
    match state {
        LogState::Loose => true,
        LogState::Rooted => (rotation * Vec3::X).y.abs() <= LOG_ROOTED_CAPSULE_MAX_AXIS_Y,
        LogState::CarriedFlat | LogState::CarriedUpright | LogState::Flying => false,
    }
}

fn log_half_length(radius: f32) -> f32 {
    (radius * LOG_COLLISION_HALF_LENGTH_SCALE).max(0.48)
}

fn log_collision_radius(radius: f32) -> f32 {
    (radius * LOG_COLLISION_RADIUS_SCALE).max(0.15)
}

fn log_walk_radius(radius: f32, collision_radius: f32) -> f32 {
    (collision_radius + PLAYER_RADIUS * 0.95)
        .max(collision_radius + radius * 0.22)
        .max(radius * LOG_WALK_RADIUS_SCALE * 0.42)
        .max(0.24)
}

fn player_yaw_rotation(facing: f32) -> Quat {
    Quat::from_rotation_y(-facing)
}

fn rooted_log_support_y(radius: f32, center_y: f32) -> f32 {
    center_y + log_half_length(radius) + PLAYER_CLEARANCE
}

fn connected_log_stats(
    start: Entity,
    interaction: &LogInteraction,
    logs: &[LogSnapshot],
) -> (usize, bool) {
    let mut stack = vec![start];
    let mut visited = Vec::new();
    let mut anchored = false;

    while let Some(entity) = stack.pop() {
        if visited.contains(&entity) {
            continue;
        }
        visited.push(entity);

        if logs
            .iter()
            .any(|log| log.entity == entity && log.state == LogState::Rooted)
        {
            anchored = true;
        }

        for tie in &interaction.ties {
            if tie.a == entity && !visited.contains(&tie.b) {
                stack.push(tie.b);
            } else if tie.b == entity && !visited.contains(&tie.a) {
                stack.push(tie.a);
            }
        }
    }

    (visited.len().max(1), anchored)
}

fn resolve_player_logs(
    current: Vec2,
    mut desired: Vec2,
    player_y: f32,
    movement_dir: Vec2,
    dt: f32,
    world: &IslandWorld,
    trees: &Query<(&Tree, &Transform), (Without<Player>, Without<LogBody>)>,
    log_snapshots: &[LogSnapshot],
    interaction: &LogInteraction,
    logs: &mut Query<(Entity, &mut LogBody, &mut Transform), (Without<Player>, Without<Tree>)>,
) -> Vec2 {
    if !world.is_walkable(desired, PLAYER_RADIUS)
        && structure_support_y(log_snapshots, &interaction.ties, desired).is_some()
    {
        return desired;
    }

    for (entity, mut log, mut log_transform) in logs.iter_mut() {
        if log.state.is_carried() || log.state.is_flying() {
            continue;
        }

        let (log_start, log_end, log_radius) = log_capsule(&log, &log_transform);
        let closest = closest_point_on_segment(desired, log_start, log_end);
        let to_player = desired - closest;
        let distance = to_player.length();
        let min_distance = PLAYER_RADIUS + log_radius;
        let walkable_capsule = log_uses_capsule_hitbox(log.state, log_transform.rotation);
        let walk_radius = log_walk_radius(log.radius, log_radius);
        if walkable_capsule
            && distance <= walk_radius
            && player_y >= log_transform.translation.y + LOG_WALK_CLEARANCE * 0.25
        {
            continue;
        }

        let standing_height = if log.state == LogState::Rooted {
            rooted_log_support_y(log.radius, log_transform.translation.y) - 0.24
        } else {
            log_transform.translation.y + LOG_WALK_CLEARANCE * 0.62
        };

        if player_y >= standing_height && distance <= log_radius + PLAYER_RADIUS * 0.8 {
            continue;
        }

        if distance >= min_distance {
            continue;
        }

        let normal = if distance > f32::EPSILON {
            to_player / distance
        } else if movement_dir.length_squared() > f32::EPSILON {
            -movement_dir
        } else {
            Vec2::X
        };
        let overlap = min_distance - distance;
        let corrected = closest + normal * min_distance;

        if log.state == LogState::Rooted {
            desired = if position_clear(corrected, world, trees, log_snapshots, &interaction.ties) {
                corrected
            } else {
                current
            };
            continue;
        }

        let (connected_count, anchored) = connected_log_stats(entity, interaction, log_snapshots);
        if anchored {
            desired = if position_clear(corrected, world, trees, log_snapshots, &interaction.ties) {
                corrected
            } else {
                current
            };
            continue;
        }

        let group_drag = (connected_count as f32).sqrt().max(1.0);
        let push_dir = movement_dir.normalize_or_zero();
        let contact = push_dir.dot(-normal).max(0.18);
        let target_velocity =
            push_dir * PLAYER_LOG_PUSH * contact / (log.mass.sqrt().max(0.7) * group_drag);
        let blend = (dt * 5.5 / group_drag).min(0.34);
        log.velocity = log.velocity.lerp(target_velocity, blend);

        log_transform.translation.x += push_dir.x * overlap * 0.10;
        log_transform.translation.z += push_dir.y * overlap * 0.10;

        desired = if position_clear(corrected, world, trees, log_snapshots, &interaction.ties) {
            corrected
        } else {
            current
        };
    }

    desired
}

fn resolve_log_pair(
    a_body: &mut LogBody,
    a_transform: &mut Transform,
    b_body: &mut LogBody,
    b_transform: &mut Transform,
) {
    let (a_start, a_end, a_radius) = log_capsule(a_body, a_transform);
    let (b_start, b_end, b_radius) = log_capsule(b_body, b_transform);
    let (a_contact, b_contact) = closest_points_between_segments(a_start, a_end, b_start, b_end);
    let delta = b_contact - a_contact;
    let distance = delta.length();
    let min_distance = a_radius + b_radius;

    if distance >= min_distance {
        return;
    }

    let normal = if distance > f32::EPSILON {
        delta / distance
    } else {
        let centers = Vec2::new(b_transform.translation.x, b_transform.translation.z)
            - Vec2::new(a_transform.translation.x, a_transform.translation.z);
        let fallback = centers.normalize_or_zero();
        if fallback.length_squared() > f32::EPSILON {
            fallback
        } else {
            Vec2::X
        }
    };
    let overlap = min_distance - distance;
    let (a_share, b_share) = log_motion_shares(a_body, b_body);
    if a_share == 0.0 && b_share == 0.0 {
        return;
    }

    a_transform.translation.x -= normal.x * overlap * a_share;
    a_transform.translation.z -= normal.y * overlap * a_share;
    b_transform.translation.x += normal.x * overlap * b_share;
    b_transform.translation.z += normal.y * overlap * b_share;

    let closing_speed = (a_body.velocity - b_body.velocity).dot(normal);
    if closing_speed > 0.0 {
        let impulse = normal * closing_speed * LOG_COLLISION_DAMPING;
        a_body.velocity -= impulse * a_share;
        b_body.velocity += impulse * b_share;
    }
}

fn resolve_log_trees(
    log: &mut LogBody,
    log_transform: &mut Transform,
    trees: &[TreeObstacleSnapshot],
) {
    if log.state != LogState::Loose {
        return;
    }

    for tree in trees {
        let (log_start, log_end, log_radius) = log_capsule(log, log_transform);
        let closest = closest_point_on_segment(tree.xz, log_start, log_end);
        let offset = closest - tree.xz;
        let distance = offset.length();
        let min_distance = log_radius + tree.radius;
        if distance >= min_distance {
            continue;
        }

        let normal = if distance > f32::EPSILON {
            offset / distance
        } else {
            let center = Vec2::new(log_transform.translation.x, log_transform.translation.z);
            (center - tree.xz).normalize_or_zero()
        };
        let normal = if normal.length_squared() > f32::EPSILON {
            normal
        } else {
            Vec2::X
        };
        let overlap = min_distance - distance;
        log_transform.translation.x += normal.x * overlap;
        log_transform.translation.z += normal.y * overlap;

        let inward_speed = log.velocity.dot(normal);
        if inward_speed < 0.0 {
            log.velocity -= normal * inward_speed;
            log.velocity *= 1.0 - LOG_COLLISION_DAMPING * 0.35;
        }
    }
}

fn resolve_log_tie(
    tie: &LogTie,
    a_body: &mut LogBody,
    a_transform: &mut Transform,
    b_body: &mut LogBody,
    b_transform: &mut Transform,
) {
    let a_anchor = log_anchor_world(a_transform, tie.a_anchor);
    let b_anchor = log_anchor_world(b_transform, tie.b_anchor);
    let a_xz = Vec2::new(a_anchor.x, a_anchor.z);
    let b_xz = Vec2::new(b_anchor.x, b_anchor.z);
    let delta = b_xz - a_xz;
    let distance = delta.length();
    if distance <= f32::EPSILON {
        return;
    }
    let error = distance - tie.length;
    if error.abs() <= 0.01 {
        return;
    }

    let normal = delta / distance;
    let (a_share, b_share) = log_motion_shares(a_body, b_body);
    if a_share == 0.0 && b_share == 0.0 {
        return;
    }
    let correction = normal * error * LOG_TIE_STIFFNESS;

    a_transform.translation.x += correction.x * a_share;
    a_transform.translation.z += correction.y * a_share;
    b_transform.translation.x -= correction.x * b_share;
    b_transform.translation.z -= correction.y * b_share;

    let constraint_speed = (b_body.velocity - a_body.velocity).dot(normal);
    if constraint_speed.abs() > f32::EPSILON {
        let damp = normal * constraint_speed * LOG_TIE_DAMPING;
        a_body.velocity += damp * a_share;
        b_body.velocity -= damp * b_share;
    }
}

fn log_motion_shares(a_body: &LogBody, b_body: &LogBody) -> (f32, f32) {
    let a_fixed = a_body.state == LogState::Rooted;
    let b_fixed = b_body.state == LogState::Rooted;

    match (a_fixed, b_fixed) {
        (true, true) => (0.0, 0.0),
        (true, false) => (0.0, 1.0),
        (false, true) => (1.0, 0.0),
        (false, false) => {
            let total_mass = a_body.mass + b_body.mass;
            (b_body.mass / total_mass, a_body.mass / total_mass)
        }
    }
}

fn input_movement(
    keyboard: &ButtonInput<KeyCode>,
    camera_transform: Option<&GlobalTransform>,
) -> Vec2 {
    let (forward, right) = camera_axes(camera_transform);
    let mut movement = Vec2::ZERO;

    if keyboard.pressed(KeyCode::KeyW) {
        movement += forward;
    }
    if keyboard.pressed(KeyCode::KeyS) {
        movement -= forward;
    }
    if keyboard.pressed(KeyCode::KeyD) {
        movement += right;
    }
    if keyboard.pressed(KeyCode::KeyA) {
        movement -= right;
    }

    movement
}

fn camera_axes(camera_transform: Option<&GlobalTransform>) -> (Vec2, Vec2) {
    let Some(camera_transform) = camera_transform else {
        return (Vec2::Y, Vec2::X);
    };

    let forward_3d = camera_transform.forward();
    let right_3d = camera_transform.right();
    let forward = Vec2::new(forward_3d.x, forward_3d.z).normalize_or_zero();
    let right = Vec2::new(right_3d.x, right_3d.z).normalize_or_zero();

    if forward.length_squared() <= f32::EPSILON || right.length_squared() <= f32::EPSILON {
        (Vec2::Y, Vec2::X)
    } else {
        (forward, right)
    }
}

fn slide_move(
    current: Vec2,
    delta: Vec2,
    world: &IslandWorld,
    trees: &Query<(&Tree, &Transform), (Without<Player>, Without<LogBody>)>,
    logs: &[LogSnapshot],
    ties: &[LogTie],
) -> Vec2 {
    let desired = current + delta;
    if position_clear(desired, world, trees, logs, ties) {
        return desired;
    }

    let x_only = current + Vec2::new(delta.x, 0.0);
    let z_only = current + Vec2::new(0.0, delta.y);
    let x_clear = position_clear(x_only, world, trees, logs, ties);
    let z_clear = position_clear(z_only, world, trees, logs, ties);

    match (x_clear, z_clear) {
        (true, true) => {
            if delta.x.abs() >= delta.y.abs() {
                x_only
            } else {
                z_only
            }
        }
        (true, false) => x_only,
        (false, true) => z_only,
        (false, false) => current,
    }
}

fn position_clear(
    xz: Vec2,
    world: &IslandWorld,
    trees: &Query<(&Tree, &Transform), (Without<Player>, Without<LogBody>)>,
    logs: &[LogSnapshot],
    ties: &[LogTie],
) -> bool {
    has_walk_support(world, logs, ties, xz)
        && trees.iter().all(|(tree, transform)| {
            let tree_xz = Vec2::new(transform.translation.x, transform.translation.z);
            xz.distance_squared(tree_xz) > (PLAYER_RADIUS + tree.radius).powi(2)
        })
}

fn screen_world_xz(
    screen_pos: Vec2,
    cameras: &Query<(&Camera, &GlobalTransform), With<MainCamera>>,
) -> Option<Vec2> {
    screen_world_xz_at_y(screen_pos, 0.0, cameras)
}

fn screen_world_xz_at_y<F: QueryFilter>(
    screen_pos: Vec2,
    y: f32,
    cameras: &Query<(&Camera, &GlobalTransform), F>,
) -> Option<Vec2> {
    let (camera, camera_transform) = cameras.single().ok()?;
    let ray = camera
        .viewport_to_world(camera_transform, screen_pos)
        .ok()?;
    let point = ray.plane_intersection_point(Vec3::Y * y, InfinitePlane3d::new(Dir3::Y))?;
    Some(Vec2::new(point.x, point.z))
}

fn log_anchor_world(transform: &Transform, local: Vec2) -> Vec3 {
    transform.translation + transform.rotation * Vec3::new(local.x, LOG_ROPE_LOCAL_Y, local.y)
}

fn log_anchor_world_snapshot(log: &LogSnapshot, local: Vec2) -> Vec3 {
    Vec3::new(log.xz.x, log.y, log.xz.y)
        + log.rotation * Vec3::new(local.x, LOG_ROPE_LOCAL_Y, local.y)
}

fn facing_dir(radians: f32) -> Vec2 {
    Vec2::new(radians.cos(), radians.sin())
}
