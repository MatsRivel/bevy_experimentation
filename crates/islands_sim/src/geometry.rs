use glam::{Vec2, Vec3};

pub fn rotate_xz(value: Vec2, radians: f32) -> Vec2 {
    let (sin, cos) = radians.sin_cos();
    Vec2::new(value.x * cos - value.y * sin, value.x * sin + value.y * cos)
}

pub fn quadratic_bezier(a: Vec3, b: Vec3, c: Vec3, t: f32) -> Vec3 {
    let one_minus = 1.0 - t;
    a * one_minus * one_minus + b * 2.0 * one_minus * t + c * t * t
}

pub fn quadratic_bezier_tangent(a: Vec3, b: Vec3, c: Vec3, t: f32) -> Vec3 {
    (b - a) * (2.0 * (1.0 - t)) + (c - b) * (2.0 * t)
}

pub fn closest_point_on_segment(point: Vec2, start: Vec2, end: Vec2) -> Vec2 {
    let segment = end - start;
    let length_sq = segment.length_squared();
    if length_sq <= f32::EPSILON {
        return start;
    }
    let t = (point - start).dot(segment) / length_sq;
    start + segment * t.clamp(0.0, 1.0)
}

pub fn closest_points_between_segments(
    a_start: Vec2,
    a_end: Vec2,
    b_start: Vec2,
    b_end: Vec2,
) -> (Vec2, Vec2) {
    if let Some(point) = segment_intersection(a_start, a_end, b_start, b_end) {
        return (point, point);
    }

    let candidates = [
        (a_start, closest_point_on_segment(a_start, b_start, b_end)),
        (a_end, closest_point_on_segment(a_end, b_start, b_end)),
        (closest_point_on_segment(b_start, a_start, a_end), b_start),
        (closest_point_on_segment(b_end, a_start, a_end), b_end),
    ];

    candidates
        .into_iter()
        .min_by(|(a0, b0), (a1, b1)| {
            a0.distance_squared(*b0)
                .total_cmp(&a1.distance_squared(*b1))
        })
        .unwrap_or((a_start, b_start))
}

pub fn distance_to_segment(point: Vec2, start: Vec2, end: Vec2) -> f32 {
    point.distance(closest_point_on_segment(point, start, end))
}

fn segment_intersection(a_start: Vec2, a_end: Vec2, b_start: Vec2, b_end: Vec2) -> Option<Vec2> {
    let a = a_end - a_start;
    let b = b_end - b_start;
    let denominator = cross2(a, b);
    if denominator.abs() <= f32::EPSILON {
        return None;
    }

    let offset = b_start - a_start;
    let t = cross2(offset, b) / denominator;
    let u = cross2(offset, a) / denominator;
    if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
        Some(a_start + a * t)
    } else {
        None
    }
}

fn cross2(a: Vec2, b: Vec2) -> f32 {
    a.x * b.y - a.y * b.x
}
