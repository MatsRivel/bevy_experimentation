use glam::{Vec2, Vec3};
use islands_sim::IslandWorld as SimIslandWorld;
use spacetimedb::{Identity, ReducerContext, Table};

const WATER_Y_MM: i32 = 0;
const PLAYER_RADIUS_MM: i32 = 360;
const PLAYER_CLEARANCE_MM: i32 = 480;
const PLAYER_MOVE_LIMIT_MM: i32 = 900;
const ATTACK_RANGE_MM: i32 = 1_550;
const TREE_RADIUS_MM: i32 = 380;
const TREE_LOG_HEIGHT_SCALE_MILLI: i32 = 4_200;
const TREE_LOG_MIN_HEIGHT_MM: i32 = 1_250;
const GNOME_RADIUS_MM: i32 = 320;
const CRUSHABLE_HEIGHT_MM: i32 = 620;
const LOG_RADIUS_MM: i32 = 580;
const LOG_COLLISION_RADIUS_MM: i32 = LOG_RADIUS_MM * 30 / 100;
const LOG_HALF_LENGTH_MM: i32 = LOG_RADIUS_MM * 116 / 100;
const LOG_STACK_OVERLAP_MM: i32 = 260;
const LOG_WATER_DRAG_PER_SEC: i32 = 220;
const LOG_GROUND_DRAG_PER_SEC: i32 = 5_400;
const LOG_GROUND_STOP_SPEED_MMPS: i32 = 90;
const LOG_STATE_LOOSE: u8 = 0;
const LOG_STATE_FLYING: u8 = 1;
const LOG_STATE_ROOTED: u8 = 2;
const LOG_FLIGHT_SPEED_MMPS: i32 = 54_000;
const LOG_FLIGHT_MIN_MS: u32 = 60;
const LOG_FLIGHT_MAX_MS: u32 = 240;
const LOG_LAUNCH_MAX_DISTANCE_MM: i32 = 28_000;
const LOG_LAUNCH_BASE_APEX_MM: i32 = 460;
const LOG_LAUNCH_DISTANCE_APEX_PER_MILLE: i32 = 80;
const LOG_LAUNCH_ARCH_APEX_MM: i32 = 4_200;
const LOG_LAUNCH_STEPS: usize = 18;
const TWO_PI_MILLIRAD: i32 = 6_284;
const CRUSHED_KIND_CHARACTER: u8 = 0;
const CRUSHED_KIND_NPC: u8 = 1;

#[spacetimedb::table(accessor = player, public)]
pub struct Player {
    #[primary_key]
    pub identity: Identity,
    pub name: String,
    pub connected: bool,
    pub character_id: Option<u64>,
}

#[spacetimedb::table(accessor = character, public)]
pub struct Character {
    #[primary_key]
    #[auto_inc]
    pub id: u64,
    pub owner: Identity,
    pub x_mm: i32,
    pub y_mm: i32,
    pub z_mm: i32,
    pub facing_millirad: i32,
    pub vy_mmps: i32,
    pub grounded: bool,
    pub radius_mm: i32,
    pub alive: bool,
    pub crushed: bool,
}

#[spacetimedb::table(accessor = gnome_npc, public)]
pub struct GnomeNpc {
    #[primary_key]
    #[auto_inc]
    pub id: u64,
    pub x_mm: i32,
    pub y_mm: i32,
    pub z_mm: i32,
    pub radius_mm: i32,
    pub alive: bool,
    pub crushed: bool,
}

#[spacetimedb::table(accessor = squished_gnome, public)]
pub struct SquishedGnome {
    #[primary_key]
    #[auto_inc]
    pub id: u64,
    pub x_mm: i32,
    pub y_mm: i32,
    pub z_mm: i32,
    pub yaw_millirad: i32,
    pub crushed_kind: u8,
    pub crushed_id: u64,
}

#[spacetimedb::table(accessor = tree, public)]
pub struct Tree {
    #[primary_key]
    #[auto_inc]
    pub id: u64,
    pub x_mm: i32,
    pub z_mm: i32,
    pub hp: i16,
    pub radius_mm: i32,
    pub alive: bool,
}

#[spacetimedb::table(accessor = log_body, public)]
pub struct LogBody {
    #[primary_key]
    #[auto_inc]
    pub id: u64,
    pub x_mm: i32,
    pub y_mm: i32,
    pub z_mm: i32,
    pub vx_mmps: i32,
    pub vz_mmps: i32,
    pub radius_mm: i32,
    pub mass_milli: i32,
    pub in_water: bool,
    pub state: u8,
    pub axis_x_milli: i32,
    pub axis_y_milli: i32,
    pub axis_z_milli: i32,
    pub flight_start_x_mm: i32,
    pub flight_start_y_mm: i32,
    pub flight_start_z_mm: i32,
    pub flight_target_x_mm: i32,
    pub flight_target_y_mm: i32,
    pub flight_target_z_mm: i32,
    pub flight_elapsed_ms: u32,
    pub flight_duration_ms: u32,
    pub flight_arc_height_mm: i32,
    pub impact_x_mm: i32,
    pub impact_y_mm: i32,
    pub impact_z_mm: i32,
    pub hit_log_id: Option<u64>,
    pub hit_character_id: Option<u64>,
    pub hit_gnome_npc_id: Option<u64>,
    pub support_log_id: Option<u64>,
}

#[spacetimedb::reducer(init)]
pub fn init(ctx: &ReducerContext) {
    seed_trees(ctx);
    seed_gnome_npcs(ctx);
}

#[spacetimedb::reducer(client_connected)]
pub fn identity_connected(ctx: &ReducerContext) {
    connect_or_create_player(ctx, "Player".to_string());
}

#[spacetimedb::reducer(client_disconnected)]
pub fn identity_disconnected(ctx: &ReducerContext) {
    let sender = ctx.sender();
    if let Some(mut player) = ctx.db.player().identity().find(sender) {
        player.connected = false;
        ctx.db.player().identity().update(player);
    }
}

#[spacetimedb::reducer]
pub fn join_world(ctx: &ReducerContext, name: String) {
    connect_or_create_player(ctx, clean_name(name));
}

#[spacetimedb::reducer]
pub fn move_character(ctx: &ReducerContext, dx_mm: i32, dz_mm: i32) {
    let Some(mut character) = sender_alive_character(ctx) else {
        return;
    };

    character.x_mm += dx_mm.clamp(-PLAYER_MOVE_LIMIT_MM, PLAYER_MOVE_LIMIT_MM);
    character.z_mm += dz_mm.clamp(-PLAYER_MOVE_LIMIT_MM, PLAYER_MOVE_LIMIT_MM);
    character.y_mm = surface_y_mm(character.x_mm, character.z_mm) + PLAYER_CLEARANCE_MM;
    ctx.db.character().id().update(character);
}

#[spacetimedb::reducer]
pub fn face_character(ctx: &ReducerContext, facing_millirad: i32) {
    let Some(mut character) = sender_alive_character(ctx) else {
        return;
    };

    character.facing_millirad = facing_millirad.rem_euclid(TWO_PI_MILLIRAD);
    ctx.db.character().id().update(character);
}

#[spacetimedb::reducer]
pub fn sync_character(
    ctx: &ReducerContext,
    x_mm: i32,
    y_mm: i32,
    z_mm: i32,
    facing_millirad: i32,
    vy_mmps: i32,
    grounded: bool,
) {
    let Some(mut character) = sender_alive_character(ctx) else {
        return;
    };

    character.x_mm = x_mm;
    character.y_mm = y_mm;
    character.z_mm = z_mm;
    character.facing_millirad = facing_millirad.rem_euclid(TWO_PI_MILLIRAD);
    character.vy_mmps = vy_mmps;
    character.grounded = grounded;
    ctx.db.character().id().update(character);
}

#[spacetimedb::reducer]
pub fn attack_tree(ctx: &ReducerContext, tree_id: u64) {
    let Some(character) = sender_alive_character(ctx) else {
        return;
    };
    let Some(mut target) = ctx.db.tree().id().find(tree_id) else {
        return;
    };
    if !target.alive {
        return;
    }

    let dx = target.x_mm - character.x_mm;
    let dz = target.z_mm - character.z_mm;
    let max_distance = ATTACK_RANGE_MM + target.radius_mm + character.radius_mm;
    if distance_sq(dx, dz) > (max_distance * max_distance) as i64 {
        return;
    }

    target.hp -= 1;
    if target.hp <= 0 {
        target.alive = false;
        let (dir_x, dir_z) = direction_from_millirad(character.facing_millirad);
        spawn_log(ctx, target.x_mm, target.z_mm, dir_x, dir_z);
    }
    ctx.db.tree().id().update(target);
}

#[spacetimedb::reducer]
pub fn push_log(ctx: &ReducerContext, log_id: u64, impulse_x_mmps: i32, impulse_z_mmps: i32) {
    if sender_alive_character(ctx).is_none() {
        return;
    }
    let Some(mut log) = ctx.db.log_body().id().find(log_id) else {
        return;
    };
    if log.state != LOG_STATE_LOOSE {
        return;
    }

    log.vx_mmps += impulse_x_mmps.clamp(-2_500, 2_500) / log.mass_milli.max(1) * 1_000;
    log.vz_mmps += impulse_z_mmps.clamp(-2_500, 2_500) / log.mass_milli.max(1) * 1_000;
    ctx.db.log_body().id().update(log);
}

#[spacetimedb::reducer]
pub fn sync_log(
    ctx: &ReducerContext,
    log_id: u64,
    x_mm: i32,
    y_mm: i32,
    z_mm: i32,
    vx_mmps: i32,
    vz_mmps: i32,
) {
    if sender_alive_character(ctx).is_none() {
        return;
    }
    let Some(mut log) = ctx.db.log_body().id().find(log_id) else {
        return;
    };
    if log.state == LOG_STATE_FLYING {
        return;
    }

    log.x_mm = x_mm;
    log.y_mm = y_mm;
    log.z_mm = z_mm;
    log.vx_mmps = vx_mmps;
    log.vz_mmps = vz_mmps;
    log.in_water = surface_y_mm(x_mm, z_mm) <= WATER_Y_MM + 80;
    ctx.db.log_body().id().update(log);
}

#[spacetimedb::reducer]
pub fn sync_log_pose(
    ctx: &ReducerContext,
    log_id: u64,
    x_mm: i32,
    y_mm: i32,
    z_mm: i32,
    vx_mmps: i32,
    vz_mmps: i32,
    axis_x_milli: i32,
    axis_y_milli: i32,
    axis_z_milli: i32,
    state: u8,
) {
    if sender_alive_character(ctx).is_none() {
        return;
    }
    let Some(mut log) = ctx.db.log_body().id().find(log_id) else {
        return;
    };

    log.x_mm = x_mm;
    log.y_mm = y_mm;
    log.z_mm = z_mm;
    log.vx_mmps = vx_mmps;
    log.vz_mmps = vz_mmps;
    set_log_axis(&mut log, axis_x_milli, axis_y_milli, axis_z_milli);
    log.state = clamp_log_state(state);
    log.in_water = surface_y_mm(x_mm, z_mm) <= WATER_Y_MM + 80;
    if log.state != LOG_STATE_ROOTED {
        log.support_log_id = None;
    }
    if log.state != LOG_STATE_FLYING {
        clear_log_flight(&mut log);
    }
    ctx.db.log_body().id().update(log);
}

#[spacetimedb::reducer]
pub fn launch_log(
    ctx: &ReducerContext,
    log_id: u64,
    target_x_mm: i32,
    target_z_mm: i32,
    arch_milli: i32,
) {
    let Some(character) = sender_alive_character(ctx) else {
        return;
    };
    let Some(mut log) = ctx.db.log_body().id().find(log_id) else {
        return;
    };
    if log.state == LOG_STATE_FLYING {
        return;
    }

    let (fallback_x, fallback_z) = direction_from_millirad(character.facing_millirad);
    let path = log_launch_path(
        ctx,
        &log,
        character.id,
        target_x_mm,
        target_z_mm,
        arch_milli,
        fallback_x,
        fallback_z,
    );

    log.state = LOG_STATE_FLYING;
    log.vx_mmps = 0;
    log.vz_mmps = 0;
    log.flight_start_x_mm = log.x_mm;
    log.flight_start_y_mm = log.y_mm;
    log.flight_start_z_mm = log.z_mm;
    log.flight_target_x_mm = path.center_x_mm;
    log.flight_target_y_mm = path.center_y_mm;
    log.flight_target_z_mm = path.center_z_mm;
    log.flight_elapsed_ms = 0;
    log.flight_duration_ms = path.duration_ms;
    log.flight_arc_height_mm = path.arc_height_mm;
    log.impact_x_mm = path.impact_x_mm;
    log.impact_y_mm = path.impact_y_mm;
    log.impact_z_mm = path.impact_z_mm;
    log.hit_log_id = path.hit_log_id;
    log.hit_character_id = path.hit_character_id;
    log.hit_gnome_npc_id = path.hit_gnome_npc_id;
    log.support_log_id = None;
    set_log_axis(
        &mut log,
        path.axis_x_milli,
        path.axis_y_milli,
        path.axis_z_milli,
    );
    ctx.db.log_body().id().update(log);
}

#[spacetimedb::reducer]
pub fn tick(ctx: &ReducerContext, dt_ms: u32) {
    let dt_ms = dt_ms.clamp(1, 100);
    let log_ids = ctx
        .db
        .log_body()
        .iter()
        .map(|log| log.id)
        .collect::<Vec<_>>();

    for log_id in log_ids {
        let Some(mut log) = ctx.db.log_body().id().find(log_id) else {
            continue;
        };

        if log.state == LOG_STATE_FLYING {
            tick_flying_log(ctx, log, dt_ms);
            continue;
        }

        if log.state == LOG_STATE_ROOTED {
            if !support_log_is_valid(ctx, log.support_log_id) {
                log.state = LOG_STATE_LOOSE;
                log.support_log_id = None;
            } else {
                log.vx_mmps = 0;
                log.vz_mmps = 0;
                ctx.db.log_body().id().update(log);
                continue;
            }
        }

        log.x_mm += log.vx_mmps * dt_ms as i32 / 1_000;
        log.z_mm += log.vz_mmps * dt_ms as i32 / 1_000;
        resolve_log_tree_contacts(ctx, &mut log);
        log.in_water = surface_y_mm(log.x_mm, log.z_mm) <= WATER_Y_MM + 80;
        log.y_mm = if log.in_water {
            WATER_Y_MM + 220
        } else {
            surface_y_mm(log.x_mm, log.z_mm) + 220
        };

        let drag = if log.in_water {
            LOG_WATER_DRAG_PER_SEC
        } else {
            LOG_GROUND_DRAG_PER_SEC
        };
        let keep_per_mille = (1_000 - drag * dt_ms as i32 / 1_000).clamp(0, 1_000);
        log.vx_mmps = log.vx_mmps * keep_per_mille / 1_000;
        log.vz_mmps = log.vz_mmps * keep_per_mille / 1_000;
        if !log.in_water
            && distance_sq(log.vx_mmps, log.vz_mmps)
                < (LOG_GROUND_STOP_SPEED_MMPS * LOG_GROUND_STOP_SPEED_MMPS) as i64
        {
            log.vx_mmps = 0;
            log.vz_mmps = 0;
        }

        ctx.db.log_body().id().update(log);
    }
}

fn tick_flying_log(ctx: &ReducerContext, mut log: LogBody, dt_ms: u32) {
    log.flight_elapsed_ms = (log.flight_elapsed_ms + dt_ms).min(log.flight_duration_ms.max(1));
    let t = log.flight_elapsed_ms as f32 / log.flight_duration_ms.max(1) as f32;
    let arc_y = (core::f32::consts::PI * t).sin() * log.flight_arc_height_mm as f32;
    log.x_mm = lerp_i32(log.flight_start_x_mm, log.flight_target_x_mm, t);
    log.y_mm = lerp_i32(log.flight_start_y_mm, log.flight_target_y_mm, t) + arc_y.round() as i32;
    log.z_mm = lerp_i32(log.flight_start_z_mm, log.flight_target_z_mm, t);
    log.vx_mmps = 0;
    log.vz_mmps = 0;

    if log.flight_elapsed_ms < log.flight_duration_ms {
        ctx.db.log_body().id().update(log);
        return;
    }

    log.x_mm = log.flight_target_x_mm;
    log.y_mm = log.flight_target_y_mm;
    log.z_mm = log.flight_target_z_mm;
    log.state = LOG_STATE_ROOTED;
    log.in_water = surface_y_mm(log.x_mm, log.z_mm) <= WATER_Y_MM + 80;
    let support_log_id = log.hit_log_id;

    if let Some(hit_log_id) = support_log_id {
        root_hit_log(ctx, hit_log_id);
    }
    let yaw_millirad = yaw_from_axis(log.axis_x_milli, log.axis_z_milli);
    if let Some(character_id) = log.hit_character_id {
        crush_character(
            ctx,
            character_id,
            log.impact_x_mm,
            log.impact_y_mm,
            log.impact_z_mm,
            yaw_millirad,
        );
    }
    if let Some(npc_id) = log.hit_gnome_npc_id {
        crush_gnome_npc(
            ctx,
            npc_id,
            log.impact_x_mm,
            log.impact_y_mm,
            log.impact_z_mm,
            yaw_millirad,
        );
    }

    clear_log_flight(&mut log);
    log.support_log_id = support_log_id;
    ctx.db.log_body().id().update(log);
}

fn connect_or_create_player(ctx: &ReducerContext, name: String) {
    seed_trees(ctx);
    seed_gnome_npcs(ctx);
    let sender = ctx.sender();
    if let Some(mut player) = ctx.db.player().identity().find(sender) {
        player.name = name;
        player.connected = true;
        if player.character_id.is_none() {
            player.character_id = Some(spawn_character(ctx, sender));
        }
        ctx.db.player().identity().update(player);
        return;
    }

    let character_id = spawn_character(ctx, sender);
    ctx.db.player().insert(Player {
        identity: sender,
        name,
        connected: true,
        character_id: Some(character_id),
    });
}

fn spawn_character(ctx: &ReducerContext, owner: Identity) -> u64 {
    let spawn_x = -2_700;
    let spawn_z = -800;
    let inserted = ctx.db.character().insert(Character {
        id: 0,
        owner,
        x_mm: spawn_x,
        y_mm: surface_y_mm(spawn_x, spawn_z) + PLAYER_CLEARANCE_MM,
        z_mm: spawn_z,
        facing_millirad: 0,
        vy_mmps: 0,
        grounded: true,
        radius_mm: PLAYER_RADIUS_MM,
        alive: true,
        crushed: false,
    });
    inserted.id
}

fn spawn_log(ctx: &ReducerContext, x_mm: i32, z_mm: i32, dir_x_milli: i32, dir_z_milli: i32) {
    let spawn_x = x_mm + dir_x_milli * 640 / 1_000;
    let spawn_y = surface_y_mm(x_mm, z_mm) + 220;
    let spawn_z = z_mm + dir_z_milli * 640 / 1_000;
    let mut log = LogBody {
        id: 0,
        x_mm: spawn_x,
        y_mm: spawn_y,
        z_mm: spawn_z,
        vx_mmps: dir_x_milli * 1_900 / 1_000,
        vz_mmps: dir_z_milli * 1_900 / 1_000,
        radius_mm: LOG_RADIUS_MM,
        mass_milli: 1_100,
        in_water: false,
        state: LOG_STATE_LOOSE,
        axis_x_milli: dir_x_milli,
        axis_y_milli: 0,
        axis_z_milli: dir_z_milli,
        flight_start_x_mm: spawn_x,
        flight_start_y_mm: spawn_y,
        flight_start_z_mm: spawn_z,
        flight_target_x_mm: spawn_x,
        flight_target_y_mm: spawn_y,
        flight_target_z_mm: spawn_z,
        flight_elapsed_ms: 0,
        flight_duration_ms: 0,
        flight_arc_height_mm: 0,
        impact_x_mm: spawn_x,
        impact_y_mm: spawn_y,
        impact_z_mm: spawn_z,
        hit_log_id: None,
        hit_character_id: None,
        hit_gnome_npc_id: None,
        support_log_id: None,
    };
    set_log_axis(&mut log, dir_x_milli, 0, dir_z_milli);
    ctx.db.log_body().insert(log);
}

fn sender_character(ctx: &ReducerContext) -> Option<Character> {
    let sender = ctx.sender();
    let player = ctx.db.player().identity().find(sender)?;
    let character_id = player.character_id?;
    ctx.db.character().id().find(character_id)
}

fn sender_alive_character(ctx: &ReducerContext) -> Option<Character> {
    let character = sender_character(ctx)?;
    (character.alive && !character.crushed).then_some(character)
}

fn seed_trees(ctx: &ReducerContext) {
    if ctx.db.tree().count() > 0 {
        return;
    }

    for (x_mm, z_mm) in [
        (-3_400, -1_600),
        (-1_200, 1_700),
        (2_200, -2_100),
        (3_800, 1_000),
        (600, 3_100),
        (-5_300, 1_200),
        (12_200, -7_300),
        (14_700, -6_000),
        (-13_800, 7_100),
        (-8_900, -10_400),
    ] {
        ctx.db.tree().insert(Tree {
            id: 0,
            x_mm,
            z_mm,
            hp: 3,
            radius_mm: TREE_RADIUS_MM,
            alive: true,
        });
    }
}

fn seed_gnome_npcs(ctx: &ReducerContext) {
    if ctx.db.gnome_npc().count() > 0 {
        return;
    }

    for (x_mm, z_mm) in [
        (12_600, -7_400),
        (14_000, -6_400),
        (-14_900, 7_500),
        (-13_400, 6_700),
    ] {
        ctx.db.gnome_npc().insert(GnomeNpc {
            id: 0,
            x_mm,
            y_mm: surface_y_mm(x_mm, z_mm) + PLAYER_CLEARANCE_MM,
            z_mm,
            radius_mm: GNOME_RADIUS_MM,
            alive: true,
            crushed: false,
        });
    }
}

fn log_launch_path(
    ctx: &ReducerContext,
    log: &LogBody,
    shooter_character_id: u64,
    target_x_mm: i32,
    target_z_mm: i32,
    arch_milli: i32,
    fallback_x_milli: i32,
    fallback_z_milli: i32,
) -> LaunchPath {
    let (target_x_mm, target_z_mm) = clamped_launch_target(
        log.x_mm,
        log.z_mm,
        target_x_mm,
        target_z_mm,
        fallback_x_milli,
        fallback_z_milli,
    );
    let start_x = log.x_mm as f32;
    let start_y = log.y_mm as f32;
    let start_z = log.z_mm as f32;
    let dx = target_x_mm as f32 - start_x;
    let dz = target_z_mm as f32 - start_z;
    let distance = (dx * dx + dz * dz).sqrt();
    let (horizontal_x, horizontal_z) = if distance > f32::EPSILON {
        (dx / distance, dz / distance)
    } else {
        (
            fallback_x_milli as f32 / 1_000.0,
            fallback_z_milli as f32 / 1_000.0,
        )
    };
    let arch = (arch_milli as f32 / 1_000.0).clamp(0.0, 1.0);
    let target_y = surface_y_mm(target_x_mm, target_z_mm) + 60;
    let start_contact_x = start_x + horizontal_x * LOG_HALF_LENGTH_MM as f32;
    let start_contact_y = start_y;
    let start_contact_z = start_z + horizontal_z * LOG_HALF_LENGTH_MM as f32;
    let control_t = 0.48 + arch * 0.42;
    let control_x = start_contact_x + (target_x_mm as f32 - start_contact_x) * control_t;
    let control_z = start_contact_z + (target_z_mm as f32 - start_contact_z) * control_t;
    let apex_lift = LOG_LAUNCH_BASE_APEX_MM as f32
        + distance * LOG_LAUNCH_DISTANCE_APEX_PER_MILLE as f32 / 1_000.0
        + arch * arch * LOG_LAUNCH_ARCH_APEX_MM as f32;
    let control_y = start_contact_y.max(target_y as f32) + apex_lift;
    let duration_ms =
        ((distance / LOG_FLIGHT_SPEED_MMPS as f32) * 1_000.0 + arch * (100.0 / 3.0)).round() as u32;
    let duration_ms = duration_ms.clamp(LOG_FLIGHT_MIN_MS, LOG_FLIGHT_MAX_MS);
    let arc_height_mm = (apex_lift * 0.45).round().max(240.0) as i32;

    let mut contact_x = target_x_mm;
    let mut contact_y = target_y;
    let mut contact_z = target_z_mm;
    let mut axis_x = horizontal_x;
    let mut axis_y = 0.0;
    let mut axis_z = horizontal_z;
    let mut hit_log_id = None;
    let mut hit_character_id = None;
    let mut hit_gnome_npc_id = None;
    let mut hit = false;

    for step in 1..=LOG_LAUNCH_STEPS {
        let t = step as f32 / LOG_LAUNCH_STEPS as f32;
        let (point_x, point_y, point_z) = quadratic_bezier_3d(
            (start_contact_x, start_contact_y, start_contact_z),
            (control_x, control_y, control_z),
            (target_x_mm as f32, target_y as f32, target_z_mm as f32),
            t,
        );
        let (tan_x, tan_y, tan_z) = quadratic_bezier_tangent_3d(
            (start_contact_x, start_contact_y, start_contact_z),
            (control_x, control_y, control_z),
            (target_x_mm as f32, target_y as f32, target_z_mm as f32),
            t,
        );
        let (sample_axis_x, sample_axis_y, sample_axis_z) = normalize_3d(tan_x, tan_y, tan_z);

        if let Some(contact) = launch_crushable_contact(
            ctx,
            point_x,
            point_y,
            point_z,
            LOG_COLLISION_RADIUS_MM as f32,
            shooter_character_id,
        ) {
            contact_x = contact.x_mm;
            contact_y = contact.y_mm;
            contact_z = contact.z_mm;
            axis_x = sample_axis_x;
            axis_y = sample_axis_y;
            axis_z = sample_axis_z;
            hit_character_id = contact.character_id;
            hit_gnome_npc_id = contact.gnome_npc_id;
            hit = true;
            break;
        }

        if let Some(contact) = launch_tree_contact(
            ctx,
            point_x,
            point_y,
            point_z,
            LOG_COLLISION_RADIUS_MM as f32,
        ) {
            contact_x = contact.x_mm;
            contact_y = contact.y_mm;
            contact_z = contact.z_mm;
            axis_x = sample_axis_x;
            axis_y = sample_axis_y;
            axis_z = sample_axis_z;
            hit = true;
            break;
        }

        if let Some(contact) = launch_log_contact(
            ctx,
            log.id,
            point_x,
            point_y,
            point_z,
            LOG_COLLISION_RADIUS_MM as f32,
            horizontal_x,
            horizontal_z,
        ) {
            contact_x = contact.x_mm;
            contact_y = contact.y_mm;
            contact_z = contact.z_mm;
            axis_x = horizontal_x;
            axis_y = 0.0;
            axis_z = horizontal_z;
            hit_log_id = Some(contact.log_id);
            hit = true;
            break;
        }

        let surface_y = surface_y_mm(point_x.round() as i32, point_z.round() as i32) + 60;
        if point_y <= surface_y as f32 {
            contact_x = point_x.round() as i32;
            contact_y = surface_y;
            contact_z = point_z.round() as i32;
            axis_x = sample_axis_x;
            axis_y = sample_axis_y;
            axis_z = sample_axis_z;
            hit = true;
            break;
        }
    }

    if !hit {
        let (tan_x, tan_y, tan_z) = quadratic_bezier_tangent_3d(
            (start_contact_x, start_contact_y, start_contact_z),
            (control_x, control_y, control_z),
            (target_x_mm as f32, target_y as f32, target_z_mm as f32),
            1.0,
        );
        let axis = normalize_3d(tan_x, tan_y, tan_z);
        axis_x = axis.0;
        axis_y = axis.1;
        axis_z = axis.2;
    }

    let center_x = contact_x as f32 - axis_x * LOG_HALF_LENGTH_MM as f32;
    let center_y = contact_y as f32 - axis_y * LOG_HALF_LENGTH_MM as f32;
    let center_z = contact_z as f32 - axis_z * LOG_HALF_LENGTH_MM as f32;

    LaunchPath {
        center_x_mm: center_x.round() as i32,
        center_y_mm: center_y.round() as i32,
        center_z_mm: center_z.round() as i32,
        impact_x_mm: contact_x,
        impact_y_mm: contact_y,
        impact_z_mm: contact_z,
        axis_x_milli: (axis_x * 1_000.0).round() as i32,
        axis_y_milli: (axis_y * 1_000.0).round() as i32,
        axis_z_milli: (axis_z * 1_000.0).round() as i32,
        hit_log_id,
        hit_character_id,
        hit_gnome_npc_id,
        duration_ms,
        arc_height_mm,
    }
}

fn launch_crushable_contact(
    ctx: &ReducerContext,
    point_x: f32,
    point_y: f32,
    point_z: f32,
    projectile_radius: f32,
    shooter_character_id: u64,
) -> Option<LaunchCrushableContact> {
    let mut best: Option<(f32, LaunchCrushableContact)> = None;

    for character in ctx.db.character().iter() {
        if !character.alive || character.crushed || character.id == shooter_character_id {
            continue;
        }
        let distance = distance_2d_f32(point_x, point_z, character.x_mm, character.z_mm);
        if distance > projectile_radius + character.radius_mm as f32 {
            continue;
        }
        let min_y = character.y_mm - PLAYER_CLEARANCE_MM;
        let max_y = min_y + CRUSHABLE_HEIGHT_MM;
        if point_y < min_y as f32 || point_y > (max_y as f32 + projectile_radius) {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|(best_distance, _)| distance < *best_distance)
        {
            best = Some((
                distance,
                LaunchCrushableContact {
                    x_mm: character.x_mm,
                    y_mm: min_y + 60,
                    z_mm: character.z_mm,
                    character_id: Some(character.id),
                    gnome_npc_id: None,
                },
            ));
        }
    }

    for gnome in ctx.db.gnome_npc().iter() {
        if !gnome.alive || gnome.crushed {
            continue;
        }
        let distance = distance_2d_f32(point_x, point_z, gnome.x_mm, gnome.z_mm);
        if distance > projectile_radius + gnome.radius_mm as f32 {
            continue;
        }
        let min_y = gnome.y_mm - PLAYER_CLEARANCE_MM;
        let max_y = min_y + CRUSHABLE_HEIGHT_MM;
        if point_y < min_y as f32 || point_y > (max_y as f32 + projectile_radius) {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|(best_distance, _)| distance < *best_distance)
        {
            best = Some((
                distance,
                LaunchCrushableContact {
                    x_mm: gnome.x_mm,
                    y_mm: min_y + 60,
                    z_mm: gnome.z_mm,
                    character_id: None,
                    gnome_npc_id: Some(gnome.id),
                },
            ));
        }
    }

    best.map(|(_, contact)| contact)
}

fn launch_tree_contact(
    ctx: &ReducerContext,
    point_x: f32,
    point_y: f32,
    point_z: f32,
    projectile_radius: f32,
) -> Option<LaunchTreeContact> {
    let mut best: Option<(f32, LaunchTreeContact)> = None;

    for tree in ctx.db.tree().iter() {
        if !tree.alive {
            continue;
        }

        let tree_y = surface_y_mm(tree.x_mm, tree.z_mm);
        let tree_height = tree_height_mm(tree.radius_mm);
        let distance = distance_2d_f32(point_x, point_z, tree.x_mm, tree.z_mm);
        let combined_radius = projectile_radius + tree.radius_mm as f32;
        if distance > combined_radius {
            continue;
        }
        if point_y < tree_y as f32 || point_y > (tree_y + tree_height) as f32 + projectile_radius {
            continue;
        }

        let (normal_x, normal_z) = if distance > f32::EPSILON {
            (
                (point_x - tree.x_mm as f32) / distance,
                (point_z - tree.z_mm as f32) / distance,
            )
        } else {
            (1.0, 0.0)
        };
        let contact_distance =
            (combined_radius - LOG_STACK_OVERLAP_MM as f32 * 0.5).max(tree.radius_mm as f32);
        let contact_x = tree.x_mm as f32 + normal_x * contact_distance;
        let contact_z = tree.z_mm as f32 + normal_z * contact_distance;
        let contact_y = point_y.clamp(tree_y as f32, (tree_y + tree_height) as f32);

        if best
            .as_ref()
            .is_none_or(|(best_distance, _)| distance < *best_distance)
        {
            best = Some((
                distance,
                LaunchTreeContact {
                    x_mm: contact_x.round() as i32,
                    y_mm: contact_y.round() as i32,
                    z_mm: contact_z.round() as i32,
                },
            ));
        }
    }

    best.map(|(_, contact)| contact)
}

fn launch_log_contact(
    ctx: &ReducerContext,
    projectile_log_id: u64,
    point_x: f32,
    point_y: f32,
    point_z: f32,
    projectile_radius: f32,
    fallback_x: f32,
    fallback_z: f32,
) -> Option<LaunchLogContact> {
    let mut best: Option<(f32, LaunchLogContact)> = None;

    for obstacle in ctx.db.log_body().iter() {
        if obstacle.id == projectile_log_id || obstacle.state == LOG_STATE_FLYING {
            continue;
        }
        let (start_x, start_z, end_x, end_z, radius, vertical_extent) =
            log_obstacle_capsule(&obstacle, projectile_radius);
        let (closest_x, closest_z) =
            closest_point_on_segment(point_x, point_z, start_x, start_z, end_x, end_z);
        let offset_x = point_x - closest_x;
        let offset_z = point_z - closest_z;
        let distance = (offset_x * offset_x + offset_z * offset_z).sqrt();
        let combined_radius = projectile_radius + radius;
        if distance > combined_radius {
            continue;
        }
        if point_y < obstacle.y_mm as f32 - vertical_extent
            || point_y > obstacle.y_mm as f32 + vertical_extent
        {
            continue;
        }
        let (normal_x, normal_z) = if distance > f32::EPSILON {
            (offset_x / distance, offset_z / distance)
        } else {
            normalize_2d(-fallback_x, -fallback_z)
        };
        let contact_distance =
            (combined_radius - LOG_STACK_OVERLAP_MM as f32).max(projectile_radius * 0.35);
        let contact_x = closest_x + normal_x * contact_distance;
        let contact_z = closest_z + normal_z * contact_distance;
        let contact_y = point_y
            .clamp(
                obstacle.y_mm as f32 - vertical_extent + projectile_radius,
                obstacle.y_mm as f32 + vertical_extent - projectile_radius,
            )
            .round() as i32;
        if best
            .as_ref()
            .is_none_or(|(best_distance, _)| distance < *best_distance)
        {
            best = Some((
                distance,
                LaunchLogContact {
                    log_id: obstacle.id,
                    x_mm: contact_x.round() as i32,
                    y_mm: contact_y,
                    z_mm: contact_z.round() as i32,
                },
            ));
        }
    }

    best.map(|(_, contact)| contact)
}

fn resolve_log_tree_contacts(ctx: &ReducerContext, log: &mut LogBody) {
    if log.state != LOG_STATE_LOOSE {
        return;
    }

    for tree in ctx.db.tree().iter() {
        if !tree.alive {
            continue;
        }

        let (start_x, start_z, end_x, end_z, log_radius, _vertical_extent) =
            log_obstacle_capsule(log, 0.0);
        let (closest_x, closest_z) = closest_point_on_segment(
            tree.x_mm as f32,
            tree.z_mm as f32,
            start_x,
            start_z,
            end_x,
            end_z,
        );
        let offset_x = closest_x - tree.x_mm as f32;
        let offset_z = closest_z - tree.z_mm as f32;
        let distance = (offset_x * offset_x + offset_z * offset_z).sqrt();
        let min_distance = log_radius + tree.radius_mm as f32;
        if distance >= min_distance {
            continue;
        }

        let (normal_x, normal_z) = if distance > f32::EPSILON {
            (offset_x / distance, offset_z / distance)
        } else {
            normalize_2d(
                log.x_mm as f32 - tree.x_mm as f32,
                log.z_mm as f32 - tree.z_mm as f32,
            )
        };
        let overlap = min_distance - distance;
        log.x_mm += (normal_x * overlap).round() as i32;
        log.z_mm += (normal_z * overlap).round() as i32;

        let inward_speed = log.vx_mmps as f32 * normal_x + log.vz_mmps as f32 * normal_z;
        if inward_speed < 0.0 {
            log.vx_mmps = (log.vx_mmps as f32 - normal_x * inward_speed).round() as i32;
            log.vz_mmps = (log.vz_mmps as f32 - normal_z * inward_speed).round() as i32;
        }
    }
}

fn root_hit_log(ctx: &ReducerContext, log_id: u64) {
    let Some(mut log) = ctx.db.log_body().id().find(log_id) else {
        return;
    };
    log.state = LOG_STATE_ROOTED;
    log.vx_mmps = 0;
    log.vz_mmps = 0;
    clear_log_flight(&mut log);
    ctx.db.log_body().id().update(log);
}

fn support_log_is_valid(ctx: &ReducerContext, support_log_id: Option<u64>) -> bool {
    let Some(support_log_id) = support_log_id else {
        return true;
    };

    ctx.db
        .log_body()
        .id()
        .find(support_log_id)
        .is_some_and(|support| support.state == LOG_STATE_ROOTED)
}

fn crush_character(
    ctx: &ReducerContext,
    character_id: u64,
    x_mm: i32,
    y_mm: i32,
    z_mm: i32,
    yaw_millirad: i32,
) {
    let Some(mut character) = ctx.db.character().id().find(character_id) else {
        return;
    };
    if character.crushed {
        return;
    }
    character.alive = false;
    character.crushed = true;
    character.x_mm = x_mm;
    character.y_mm = y_mm + PLAYER_CLEARANCE_MM;
    character.z_mm = z_mm;
    character.vy_mmps = 0;
    character.grounded = true;
    ctx.db.character().id().update(character);
    insert_squished_gnome(
        ctx,
        x_mm,
        y_mm,
        z_mm,
        yaw_millirad,
        CRUSHED_KIND_CHARACTER,
        character_id,
    );
}

fn crush_gnome_npc(
    ctx: &ReducerContext,
    npc_id: u64,
    x_mm: i32,
    y_mm: i32,
    z_mm: i32,
    yaw_millirad: i32,
) {
    let Some(mut gnome) = ctx.db.gnome_npc().id().find(npc_id) else {
        return;
    };
    if gnome.crushed {
        return;
    }
    gnome.alive = false;
    gnome.crushed = true;
    gnome.x_mm = x_mm;
    gnome.y_mm = y_mm + PLAYER_CLEARANCE_MM;
    gnome.z_mm = z_mm;
    ctx.db.gnome_npc().id().update(gnome);
    insert_squished_gnome(
        ctx,
        x_mm,
        y_mm,
        z_mm,
        yaw_millirad,
        CRUSHED_KIND_NPC,
        npc_id,
    );
}

fn insert_squished_gnome(
    ctx: &ReducerContext,
    x_mm: i32,
    y_mm: i32,
    z_mm: i32,
    yaw_millirad: i32,
    crushed_kind: u8,
    crushed_id: u64,
) {
    ctx.db.squished_gnome().insert(SquishedGnome {
        id: 0,
        x_mm,
        y_mm,
        z_mm,
        yaw_millirad,
        crushed_kind,
        crushed_id,
    });
}

fn surface_y_mm(x_mm: i32, z_mm: i32) -> i32 {
    let x = x_mm as f32 / 1_000.0;
    let z = z_mm as f32 / 1_000.0;
    (SimIslandWorld::new().surface_y(Vec2::new(x, z)) * 1_000.0).round() as i32
}

fn direction_from_millirad(millirad: i32) -> (i32, i32) {
    let radians = millirad as f32 / 1_000.0;
    (
        (radians.cos() * 1_000.0).round() as i32,
        (radians.sin() * 1_000.0).round() as i32,
    )
}

fn distance_sq(x: i32, z: i32) -> i64 {
    (x as i64) * (x as i64) + (z as i64) * (z as i64)
}

fn distance_2d_f32(point_x: f32, point_z: f32, x_mm: i32, z_mm: i32) -> f32 {
    let dx = point_x - x_mm as f32;
    let dz = point_z - z_mm as f32;
    (dx * dx + dz * dz).sqrt()
}

fn tree_height_mm(radius_mm: i32) -> i32 {
    (radius_mm * TREE_LOG_HEIGHT_SCALE_MILLI / 1_000).max(TREE_LOG_MIN_HEIGHT_MM)
}

fn clean_name(name: String) -> String {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        "Player".to_string()
    } else {
        trimmed.chars().take(24).collect()
    }
}

fn clamp_log_state(state: u8) -> u8 {
    match state {
        LOG_STATE_LOOSE | LOG_STATE_FLYING | LOG_STATE_ROOTED => state,
        _ => LOG_STATE_LOOSE,
    }
}

fn clear_log_flight(log: &mut LogBody) {
    log.flight_start_x_mm = log.x_mm;
    log.flight_start_y_mm = log.y_mm;
    log.flight_start_z_mm = log.z_mm;
    log.flight_target_x_mm = log.x_mm;
    log.flight_target_y_mm = log.y_mm;
    log.flight_target_z_mm = log.z_mm;
    log.flight_elapsed_ms = 0;
    log.flight_duration_ms = 0;
    log.flight_arc_height_mm = 0;
    log.impact_x_mm = log.x_mm;
    log.impact_y_mm = log.y_mm;
    log.impact_z_mm = log.z_mm;
    log.hit_log_id = None;
    log.hit_character_id = None;
    log.hit_gnome_npc_id = None;
}

fn set_log_axis(log: &mut LogBody, x_milli: i32, y_milli: i32, z_milli: i32) {
    let (x, y, z) = normalize_3d(x_milli as f32, y_milli as f32, z_milli as f32);
    log.axis_x_milli = (x * 1_000.0).round() as i32;
    log.axis_y_milli = (y * 1_000.0).round() as i32;
    log.axis_z_milli = (z * 1_000.0).round() as i32;
}

fn yaw_from_axis(axis_x_milli: i32, axis_z_milli: i32) -> i32 {
    ((axis_z_milli as f32).atan2(axis_x_milli as f32) * 1_000.0).round() as i32
}

fn lerp_i32(a: i32, b: i32, t: f32) -> i32 {
    (a as f32 + (b - a) as f32 * t).round() as i32
}

fn clamped_launch_target(
    start_x_mm: i32,
    start_z_mm: i32,
    target_x_mm: i32,
    target_z_mm: i32,
    fallback_x_milli: i32,
    fallback_z_milli: i32,
) -> (i32, i32) {
    let dx = target_x_mm - start_x_mm;
    let dz = target_z_mm - start_z_mm;
    let distance = ((dx as f32 * dx as f32) + (dz as f32 * dz as f32)).sqrt();
    if distance > LOG_LAUNCH_MAX_DISTANCE_MM as f32 {
        let scale = LOG_LAUNCH_MAX_DISTANCE_MM as f32 / distance;
        (
            start_x_mm + (dx as f32 * scale).round() as i32,
            start_z_mm + (dz as f32 * scale).round() as i32,
        )
    } else if distance <= f32::EPSILON {
        (
            start_x_mm + fallback_x_milli * 100 / 1_000,
            start_z_mm + fallback_z_milli * 100 / 1_000,
        )
    } else {
        (target_x_mm, target_z_mm)
    }
}

fn quadratic_bezier_3d(
    a: (f32, f32, f32),
    b: (f32, f32, f32),
    c: (f32, f32, f32),
    t: f32,
) -> (f32, f32, f32) {
    let result = islands_sim::quadratic_bezier(
        Vec3::new(a.0, a.1, a.2),
        Vec3::new(b.0, b.1, b.2),
        Vec3::new(c.0, c.1, c.2),
        t,
    );
    (result.x, result.y, result.z)
}

fn quadratic_bezier_tangent_3d(
    a: (f32, f32, f32),
    b: (f32, f32, f32),
    c: (f32, f32, f32),
    t: f32,
) -> (f32, f32, f32) {
    let result = islands_sim::quadratic_bezier_tangent(
        Vec3::new(a.0, a.1, a.2),
        Vec3::new(b.0, b.1, b.2),
        Vec3::new(c.0, c.1, c.2),
        t,
    );
    (result.x, result.y, result.z)
}

fn normalize_2d(x: f32, z: f32) -> (f32, f32) {
    let length = (x * x + z * z).sqrt();
    if length > f32::EPSILON {
        (x / length, z / length)
    } else {
        (1.0, 0.0)
    }
}

fn normalize_3d(x: f32, y: f32, z: f32) -> (f32, f32, f32) {
    let length = (x * x + y * y + z * z).sqrt();
    if length > f32::EPSILON {
        (x / length, y / length, z / length)
    } else {
        (1.0, 0.0, 0.0)
    }
}

fn closest_point_on_segment(
    point_x: f32,
    point_z: f32,
    start_x: f32,
    start_z: f32,
    end_x: f32,
    end_z: f32,
) -> (f32, f32) {
    let result = islands_sim::closest_point_on_segment(
        Vec2::new(point_x, point_z),
        Vec2::new(start_x, start_z),
        Vec2::new(end_x, end_z),
    );
    (result.x, result.y)
}

fn log_obstacle_capsule(log: &LogBody, projectile_radius: f32) -> (f32, f32, f32, f32, f32, f32) {
    let (axis_x, axis_z) = normalize_2d(log.axis_x_milli as f32, log.axis_z_milli as f32);
    let half_length = LOG_HALF_LENGTH_MM as f32;
    let radius = LOG_COLLISION_RADIUS_MM as f32;
    let start_x = log.x_mm as f32 - axis_x * half_length;
    let start_z = log.z_mm as f32 - axis_z * half_length;
    let end_x = log.x_mm as f32 + axis_x * half_length;
    let end_z = log.z_mm as f32 + axis_z * half_length;
    let axis_y = log.axis_y_milli as f32 / 1_000.0;
    let vertical_extent = axis_y.abs() * half_length + radius + projectile_radius;
    (start_x, start_z, end_x, end_z, radius, vertical_extent)
}

struct LaunchPath {
    center_x_mm: i32,
    center_y_mm: i32,
    center_z_mm: i32,
    impact_x_mm: i32,
    impact_y_mm: i32,
    impact_z_mm: i32,
    axis_x_milli: i32,
    axis_y_milli: i32,
    axis_z_milli: i32,
    hit_log_id: Option<u64>,
    hit_character_id: Option<u64>,
    hit_gnome_npc_id: Option<u64>,
    duration_ms: u32,
    arc_height_mm: i32,
}

struct LaunchCrushableContact {
    x_mm: i32,
    y_mm: i32,
    z_mm: i32,
    character_id: Option<u64>,
    gnome_npc_id: Option<u64>,
}

struct LaunchTreeContact {
    x_mm: i32,
    y_mm: i32,
    z_mm: i32,
}

struct LaunchLogContact {
    log_id: u64,
    x_mm: i32,
    y_mm: i32,
    z_mm: i32,
}
