use glam::{Vec2, Vec3};

pub const WATER_Y: f32 = 0.0;
pub const WALKABLE_SHORE_HEIGHT: f32 = WATER_Y + 0.08;

#[derive(Clone, Debug)]
pub struct IslandWorld {
    islands: Vec<Island>,
}

impl IslandWorld {
    pub fn new() -> Self {
        Self {
            islands: vec![
                Island::new(Vec2::new(0.0, 0.0), Vec2::new(8.1, 5.8), 1.18, 1.2),
                Island::new(Vec2::new(13.5, -7.0), Vec2::new(4.8, 3.5), 0.82, 4.7),
                Island::new(Vec2::new(-14.5, 7.2), Vec2::new(4.1, 3.1), 0.76, 8.4),
                Island::new(Vec2::new(-8.4, -10.0), Vec2::new(3.1, 2.3), 0.58, 12.6),
                Island::new(Vec2::new(18.8, 7.6), Vec2::new(2.6, 2.0), 0.52, 17.3),
            ],
        }
    }

    pub fn islands(&self) -> &[Island] {
        &self.islands
    }

    pub fn spawn_position(&self) -> Vec3 {
        let xz = Vec2::new(-2.7, -0.8);
        Vec3::new(xz.x, self.surface_y(xz) + 0.48, xz.y)
    }

    pub fn land_height(&self, xz: Vec2) -> Option<f32> {
        self.islands
            .iter()
            .filter_map(|island| island.height_at(xz))
            .max_by(|a, b| a.total_cmp(b))
    }

    pub fn surface_y(&self, xz: Vec2) -> f32 {
        self.land_height(xz).unwrap_or(WATER_Y)
    }

    pub fn is_land(&self, xz: Vec2) -> bool {
        self.land_height(xz)
            .is_some_and(|height| height >= WALKABLE_SHORE_HEIGHT)
    }

    pub fn is_walkable(&self, xz: Vec2, radius: f32) -> bool {
        let samples = [
            Vec2::ZERO,
            Vec2::X,
            -Vec2::X,
            Vec2::Y,
            -Vec2::Y,
            Vec2::new(0.707, 0.707),
            Vec2::new(-0.707, 0.707),
            Vec2::new(0.707, -0.707),
            Vec2::new(-0.707, -0.707),
        ];

        samples
            .into_iter()
            .all(|sample| self.is_land(xz + sample * radius))
    }

    pub fn normal_at(&self, xz: Vec2) -> Vec3 {
        let step = 0.18;
        let left = self.surface_y(xz - Vec2::X * step);
        let right = self.surface_y(xz + Vec2::X * step);
        let down = self.surface_y(xz - Vec2::Y * step);
        let up = self.surface_y(xz + Vec2::Y * step);
        Vec3::new(left - right, step * 2.0, down - up).normalize_or_zero()
    }
}

impl Default for IslandWorld {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Island {
    pub center: Vec2,
    pub radius: Vec2,
    pub height: f32,
    pub seed: f32,
}

impl Island {
    pub fn new(center: Vec2, radius: Vec2, height: f32, seed: f32) -> Self {
        Self {
            center,
            radius,
            height,
            seed,
        }
    }

    pub fn point_at(&self, angle: f32, radius_t: f32) -> Vec2 {
        let edge = self.edge_wobble(angle);
        self.center
            + Vec2::new(
                angle.cos() * self.radius.x * edge * radius_t,
                angle.sin() * self.radius.y * edge * radius_t,
            )
    }

    pub fn height_at(&self, xz: Vec2) -> Option<f32> {
        let local = xz - self.center;
        let angle = local.y.atan2(local.x);
        let edge = self.edge_wobble(angle);
        let normalized = Vec2::new(
            local.x / (self.radius.x * edge),
            local.y / (self.radius.y * edge),
        )
        .length();

        if normalized > 1.0 {
            return None;
        }

        let shore_depth = 1.0 - normalized;
        let shore_lift = smoothstep(0.0, 0.18, shore_depth) * 0.14;
        let mound = (1.0 - normalized * normalized).max(0.0).powf(0.62) * self.height;
        let roughness = terrain_noise(xz, self.seed) * 0.13 * smoothstep(0.12, 0.62, shore_depth);
        Some(WATER_Y + 0.035 + shore_lift + mound + roughness)
    }

    fn edge_wobble(&self, angle: f32) -> f32 {
        let a = angle + self.seed * 0.37;
        1.0 + (a * 3.0).sin() * 0.105 + (a * 5.0 + self.seed).cos() * 0.075
    }
}

pub fn terrain_noise(xz: Vec2, seed: f32) -> f32 {
    let a = (xz.x * 0.73 + seed * 1.31).sin();
    let b = (xz.y * 0.67 - seed * 0.91).cos();
    let c = ((xz.x + xz.y) * 0.39 + seed * 0.27).sin();
    (a * 0.48 + b * 0.36 + c * 0.16).clamp(-1.0, 1.0)
}

pub fn hash01(seed: f32, index: u32) -> f32 {
    let value = (seed * 37.719 + index as f32 * 19.193).sin() * 43_758.547;
    value - value.floor()
}

pub fn smoothstep(edge0: f32, edge1: f32, value: f32) -> f32 {
    let t = ((value - edge0) / (edge1 - edge0).max(f32::EPSILON)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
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
