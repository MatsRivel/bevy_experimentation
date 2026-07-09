use bevy::prelude::*;

const DEFAULT_GROUND_FRICTION: f32 = 3.8;
const DEFAULT_STOP_SPEED: f32 = 0.035;
const DEFAULT_PUSH_SPEED: f32 = 2.8;

#[derive(Component, Debug, Clone, Copy)]
pub struct LooseItem {
    pub velocity: Vec2,
    pub radius: f32,
    pub mass: f32,
    pub ground_friction: f32,
    pub stop_speed: f32,
}

impl LooseItem {
    pub fn new(radius: f32, mass: f32) -> Self {
        Self {
            velocity: Vec2::ZERO,
            radius,
            mass,
            ground_friction: DEFAULT_GROUND_FRICTION,
            stop_speed: DEFAULT_STOP_SPEED,
        }
    }
}

#[derive(Component, Debug, Clone, Copy)]
pub struct ConveyorBelt {
    pub direction: Vec2,
    pub half_length: f32,
    pub half_width: f32,
    pub speed: f32,
    pub strength: f32,
    pub vertical_tolerance: f32,
}

impl ConveyorBelt {
    pub fn straight(direction: Vec2, length: f32, width: f32, speed: f32) -> Self {
        Self {
            direction: direction.normalize_or_zero(),
            half_length: length * 0.5,
            half_width: width * 0.5,
            speed,
            strength: 9.0,
            vertical_tolerance: 0.48,
        }
    }
}

#[derive(Component, Debug, Clone, Copy)]
pub struct ItemPusher {
    pub radius: f32,
    pub push_speed: f32,
}

impl ItemPusher {
    pub fn new(radius: f32) -> Self {
        Self {
            radius,
            push_speed: DEFAULT_PUSH_SPEED,
        }
    }
}

pub fn resolve_item_pushers(
    time: Res<Time>,
    pushers: Query<(&ItemPusher, &Transform), Without<LooseItem>>,
    mut items: Query<(&mut LooseItem, &Transform)>,
) {
    let dt = time.delta_secs();

    for (pusher, pusher_transform) in &pushers {
        let pusher_xz = Vec2::new(
            pusher_transform.translation.x,
            pusher_transform.translation.z,
        );
        for (mut item, item_transform) in &mut items {
            let item_xz = Vec2::new(item_transform.translation.x, item_transform.translation.z);
            let offset = item_xz - pusher_xz;
            let distance = offset.length();
            let min_distance = item.radius + pusher.radius;
            if distance >= min_distance {
                continue;
            }

            let direction = if distance > f32::EPSILON {
                offset / distance
            } else {
                Vec2::X
            };
            let pressure = (1.0 - distance / min_distance).clamp(0.0, 1.0);
            let target = direction * pusher.push_speed * pressure / item.mass.sqrt().max(0.7);
            item.velocity = item.velocity.lerp(target, (dt * 8.0).min(0.55));
        }
    }
}

pub fn update_loose_items(
    time: Res<Time>,
    conveyors: Query<(&ConveyorBelt, &Transform), Without<LooseItem>>,
    mut items: Query<(&mut LooseItem, &mut Transform), Without<ConveyorBelt>>,
) {
    let dt = time.delta_secs();

    for (mut item, mut transform) in &mut items {
        let mut conveyor_target = None;
        for (belt, belt_transform) in &conveyors {
            if let Some(velocity) =
                conveyor_velocity_at(item.radius, &transform, belt, belt_transform)
            {
                conveyor_target = Some((velocity, belt.strength));
                break;
            }
        }

        if let Some((target, strength)) = conveyor_target {
            let blend = (strength * dt / item.mass.sqrt().max(0.6)).min(1.0);
            item.velocity = item.velocity.lerp(target, blend);
        }

        transform.translation.x += item.velocity.x * dt;
        transform.translation.z += item.velocity.y * dt;

        let friction = item.ground_friction;
        item.velocity *= (1.0 - friction * dt).max(0.0);
        if item.velocity.length_squared() < item.stop_speed.powi(2) {
            item.velocity = Vec2::ZERO;
        }
    }

    let mut combinations = items.iter_combinations_mut();
    while let Some([(mut a_item, mut a_transform), (mut b_item, mut b_transform)]) =
        combinations.fetch_next()
    {
        resolve_item_pair(&mut a_item, &mut a_transform, &mut b_item, &mut b_transform);
    }
}

fn conveyor_velocity_at(
    item_radius: f32,
    item_transform: &Transform,
    belt: &ConveyorBelt,
    belt_transform: &Transform,
) -> Option<Vec2> {
    if (item_transform.translation.y - belt_transform.translation.y).abs() > belt.vertical_tolerance
    {
        return None;
    }

    let direction = if belt.direction.length_squared() > f32::EPSILON {
        belt.direction
    } else {
        Vec2::X
    };
    let side = Vec2::new(-direction.y, direction.x);
    let item_xz = Vec2::new(item_transform.translation.x, item_transform.translation.z);
    let center = Vec2::new(belt_transform.translation.x, belt_transform.translation.z);
    let local = item_xz - center;
    let along = local.dot(direction);
    let lateral = local.dot(side);
    let on_belt = along.abs() <= belt.half_length + item_radius * 0.35
        && lateral.abs() <= belt.half_width + item_radius * 0.50;
    on_belt.then_some(direction * belt.speed)
}

fn resolve_item_pair(
    a_item: &mut LooseItem,
    a_transform: &mut Transform,
    b_item: &mut LooseItem,
    b_transform: &mut Transform,
) {
    let a = Vec2::new(a_transform.translation.x, a_transform.translation.z);
    let b = Vec2::new(b_transform.translation.x, b_transform.translation.z);
    let delta = b - a;
    let distance = delta.length();
    let min_distance = a_item.radius + b_item.radius;
    if distance >= min_distance {
        return;
    }

    let normal = if distance > f32::EPSILON {
        delta / distance
    } else {
        Vec2::X
    };
    let overlap = min_distance - distance;
    let total_mass = a_item.mass + b_item.mass;
    let a_share = b_item.mass / total_mass;
    let b_share = a_item.mass / total_mass;

    a_transform.translation.x -= normal.x * overlap * a_share;
    a_transform.translation.z -= normal.y * overlap * a_share;
    b_transform.translation.x += normal.x * overlap * b_share;
    b_transform.translation.z += normal.y * overlap * b_share;

    let closing_speed = (a_item.velocity - b_item.velocity).dot(normal);
    if closing_speed > 0.0 {
        let impulse = normal * closing_speed * 0.36;
        a_item.velocity -= impulse * a_share;
        b_item.velocity += impulse * b_share;
    }
}
