pub mod geometry;
pub mod terrain;

pub use geometry::{
    closest_point_on_segment, closest_points_between_segments, distance_to_segment,
    quadratic_bezier, quadratic_bezier_tangent, rotate_xz,
};
pub use terrain::{
    hash01, smoothstep, terrain_noise, Island, IslandWorld, WALKABLE_SHORE_HEIGHT, WATER_Y,
};
