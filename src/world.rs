use bevy::prelude::*;

pub use islands_sim::{hash01, Island, WALKABLE_SHORE_HEIGHT, WATER_Y};

#[derive(Resource, Clone, Debug, Default)]
pub struct IslandWorld {
    sim: islands_sim::IslandWorld,
}

impl IslandWorld {
    pub fn new() -> Self {
        Self {
            sim: islands_sim::IslandWorld::new(),
        }
    }

    pub fn islands(&self) -> &[Island] {
        self.sim.islands()
    }

    pub fn sim(&self) -> &islands_sim::IslandWorld {
        &self.sim
    }

    pub fn spawn_position(&self) -> Vec3 {
        self.sim.spawn_position()
    }

    pub fn land_height(&self, xz: Vec2) -> Option<f32> {
        self.sim.land_height(xz)
    }

    pub fn surface_y(&self, xz: Vec2) -> f32 {
        self.sim.surface_y(xz)
    }

    pub fn is_walkable(&self, xz: Vec2, radius: f32) -> bool {
        self.sim.is_walkable(xz, radius)
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub struct Floater {
    pub clearance: f32,
    pub bob_amount: f32,
    pub bob_speed: f32,
    pub phase: f32,
}

pub fn sync_floaters(
    time: Res<Time>,
    world: Res<IslandWorld>,
    mut floaters: Query<(&Floater, &mut Transform)>,
) {
    let dt = time.delta_secs();
    let blend = 1.0 - (-14.0 * dt).exp();

    for (floater, mut transform) in &mut floaters {
        let xz = Vec2::new(transform.translation.x, transform.translation.z);
        let water_y = WATER_Y
            + floater.clearance
            + (time.elapsed_secs() * floater.bob_speed + floater.phase).sin() * floater.bob_amount;
        let target_y = world
            .land_height(xz)
            .filter(|height| *height >= WALKABLE_SHORE_HEIGHT)
            .map(|height| height + floater.clearance)
            .unwrap_or(water_y);

        transform.translation.y = transform.translation.y.lerp(target_y, blend);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_is_on_land() {
        let world = IslandWorld::new();
        let spawn = world.spawn_position();
        assert!(world.is_walkable(Vec2::new(spawn.x, spawn.z), 0.35));
    }

    #[test]
    fn far_ocean_is_not_walkable() {
        let world = IslandWorld::new();
        assert!(!world.is_walkable(Vec2::new(60.0, 60.0), 0.35));
    }
}
