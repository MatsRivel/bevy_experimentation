use bevy::{
    asset::RenderAssetUsages, mesh::Indices, prelude::*, render::render_resource::PrimitiveTopology,
};

use islands_sim::{hash01, smoothstep, terrain_noise, Island, IslandWorld, WATER_Y};

const ISLAND_SEGMENTS: usize = 88;
const ISLAND_RINGS: usize = 14;

type Rgba = [f32; 4];

pub fn make_ocean_mesh(size: f32, y: f32) -> Mesh {
    let half = size * 0.5;
    let color_a = [0.06, 0.39, 0.62, 0.78];
    let color_b = [0.10, 0.55, 0.76, 0.70];
    let mut builder = MeshBuilder::default();

    let corners = [
        (Vec3::new(-half, y, -half), color_a),
        (Vec3::new(half, y, -half), color_b),
        (Vec3::new(half, y, half), color_a),
        (Vec3::new(-half, y, half), color_b),
    ];
    let ids = corners.map(|(position, color)| builder.push(position, Vec3::Y, color, [0.0, 0.0]));
    builder
        .indices
        .extend([ids[0], ids[2], ids[1], ids[0], ids[3], ids[2]]);
    builder.finish()
}

pub fn make_island_mesh(world: &IslandWorld) -> Mesh {
    let mut builder = MeshBuilder::default();

    for island in world.islands() {
        let center_index = builder.push(
            Vec3::new(
                island.center.x,
                island.height_at(island.center).unwrap_or(WATER_Y),
                island.center.y,
            ),
            world.normal_at(island.center),
            top_color(
                0.0,
                island.height_at(island.center).unwrap_or(WATER_Y),
                island.seed,
            ),
            [0.5, 0.5],
        );

        let mut rings = Vec::with_capacity(ISLAND_RINGS);
        for ring in 1..=ISLAND_RINGS {
            let t = ring as f32 / ISLAND_RINGS as f32;
            let mut ring_indices = Vec::with_capacity(ISLAND_SEGMENTS);
            for segment in 0..ISLAND_SEGMENTS {
                let angle = segment as f32 / ISLAND_SEGMENTS as f32 * std::f32::consts::TAU;
                let xz = island.point_at(angle, t);
                let y = island.height_at(xz).unwrap_or(WATER_Y + 0.02);
                let normal = world.normal_at(xz);
                let color = top_color(t, y, island.seed + segment as f32 * 0.03);
                ring_indices.push(builder.push(
                    Vec3::new(xz.x, y, xz.y),
                    normal,
                    color,
                    [xz.x * 0.04, xz.y * 0.04],
                ));
            }
            rings.push(ring_indices);
        }

        for segment in 0..ISLAND_SEGMENTS {
            let next = (segment + 1) % ISLAND_SEGMENTS;
            builder
                .indices
                .extend([center_index, rings[0][next], rings[0][segment]]);
        }

        for ring in 0..ISLAND_RINGS - 1 {
            for segment in 0..ISLAND_SEGMENTS {
                let next = (segment + 1) % ISLAND_SEGMENTS;
                let a = rings[ring][segment];
                let b = rings[ring][next];
                let c = rings[ring + 1][next];
                let d = rings[ring + 1][segment];
                builder.indices.extend([a, b, c, a, c, d]);
            }
        }

        add_island_skirt(&mut builder, world, island, &rings[ISLAND_RINGS - 1]);
    }

    builder.finish()
}

pub fn make_player_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    add_box(
        &mut builder,
        Vec3::new(0.0, -0.34, -0.09),
        Vec3::new(0.16, 0.24, 0.12),
        [0.12, 0.08, 0.06, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(0.0, -0.34, 0.09),
        Vec3::new(0.16, 0.24, 0.12),
        [0.12, 0.08, 0.06, 1.0],
    );
    add_cylinder_y(
        &mut builder,
        Vec3::new(0.0, -0.28, 0.0),
        0.22,
        0.50,
        14,
        [0.24, 0.40, 0.23, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(0.0, -0.03, 0.0),
        Vec3::new(0.50, 0.08, 0.48),
        [0.16, 0.09, 0.05, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(0.25, 0.00, 0.0),
        Vec3::new(0.09, 0.34, 0.13),
        [0.72, 0.43, 0.30, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(-0.25, 0.00, 0.0),
        Vec3::new(0.09, 0.34, 0.13),
        [0.72, 0.43, 0.30, 1.0],
    );
    add_squashed_sphere(
        &mut builder,
        Vec3::new(0.0, 0.26, 0.0),
        Vec3::new(0.24, 0.21, 0.24),
        10,
        6,
        [0.97, 0.67, 0.45, 1.0],
    );
    add_squashed_sphere(
        &mut builder,
        Vec3::new(0.22, 0.23, 0.0),
        Vec3::new(0.07, 0.06, 0.06),
        8,
        4,
        [1.0, 0.60, 0.42, 1.0],
    );
    add_squashed_sphere(
        &mut builder,
        Vec3::new(0.15, 0.10, 0.0),
        Vec3::new(0.16, 0.16, 0.19),
        10,
        5,
        [0.90, 0.86, 0.76, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(0.19, 0.10, 0.0),
        Vec3::new(0.06, 0.24, 0.16),
        [0.74, 0.74, 0.66, 1.0],
    );
    add_cone_y(
        &mut builder,
        Vec3::new(0.0, 0.39, 0.0),
        0.25,
        0.46,
        14,
        [0.76, 0.08, 0.06, 1.0],
    );
    builder.finish()
}

pub fn make_squished_gnome_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    add_squashed_sphere(
        &mut builder,
        Vec3::new(0.0, 0.035, 0.0),
        Vec3::new(0.30, 0.035, 0.24),
        12,
        4,
        [0.24, 0.38, 0.22, 1.0],
    );
    add_cone_y(
        &mut builder,
        Vec3::new(0.0, 0.05, 0.0),
        0.18,
        0.30,
        12,
        [0.76, 0.08, 0.06, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(-0.26, 0.16, -0.08),
        Vec3::new(0.07, 0.34, 0.08),
        [0.72, 0.43, 0.30, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(-0.26, 0.16, 0.08),
        Vec3::new(0.07, 0.34, 0.08),
        [0.72, 0.43, 0.30, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(0.26, 0.15, -0.10),
        Vec3::new(0.08, 0.32, 0.09),
        [0.12, 0.08, 0.06, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(0.26, 0.15, 0.10),
        Vec3::new(0.08, 0.32, 0.09),
        [0.12, 0.08, 0.06, 1.0],
    );
    builder.finish()
}

pub fn make_tree_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    add_cylinder_y(
        &mut builder,
        Vec3::new(0.0, 0.0, 0.0),
        0.13,
        1.18,
        12,
        [0.43, 0.25, 0.13, 1.0],
    );
    add_cone_y(
        &mut builder,
        Vec3::new(0.0, 0.78, 0.0),
        0.62,
        0.9,
        14,
        [0.10, 0.42, 0.18, 1.0],
    );
    add_cone_y(
        &mut builder,
        Vec3::new(0.0, 1.16, 0.0),
        0.48,
        0.78,
        14,
        [0.13, 0.52, 0.23, 1.0],
    );
    add_cone_y(
        &mut builder,
        Vec3::new(0.0, 1.48, 0.0),
        0.34,
        0.62,
        14,
        [0.18, 0.58, 0.27, 1.0],
    );
    builder.finish()
}

pub fn make_stump_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    add_cylinder_y(
        &mut builder,
        Vec3::ZERO,
        0.18,
        0.24,
        12,
        [0.47, 0.28, 0.15, 1.0],
    );
    builder.finish()
}

pub fn make_log_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    add_cylinder_x(
        &mut builder,
        Vec3::ZERO,
        0.18,
        1.35,
        14,
        [0.48, 0.29, 0.15, 1.0],
        [0.72, 0.52, 0.30, 1.0],
    );
    builder.finish()
}

pub fn make_loose_item_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    add_box(
        &mut builder,
        Vec3::new(0.0, 0.20, 0.0),
        Vec3::new(0.42, 0.40, 0.42),
        [0.58, 0.38, 0.20, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(0.0, 0.42, 0.0),
        Vec3::new(0.44, 0.045, 0.44),
        [0.72, 0.50, 0.28, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(0.0, 0.22, 0.0),
        Vec3::new(0.47, 0.05, 0.10),
        [0.36, 0.22, 0.12, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(0.0, 0.22, 0.0),
        Vec3::new(0.10, 0.05, 0.47),
        [0.36, 0.22, 0.12, 1.0],
    );
    builder.finish()
}

pub fn make_conveyor_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    add_box(
        &mut builder,
        Vec3::new(0.0, 0.025, 0.0),
        Vec3::new(1.0, 0.05, 1.0),
        [0.12, 0.13, 0.12, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(0.0, 0.065, -0.43),
        Vec3::new(1.05, 0.045, 0.08),
        [0.26, 0.28, 0.25, 1.0],
    );
    add_box(
        &mut builder,
        Vec3::new(0.0, 0.065, 0.43),
        Vec3::new(1.05, 0.045, 0.08),
        [0.26, 0.28, 0.25, 1.0],
    );
    for x in [-0.32, 0.0, 0.32] {
        add_box(
            &mut builder,
            Vec3::new(x, 0.085, 0.0),
            Vec3::new(0.12, 0.035, 0.70),
            [0.70, 0.54, 0.18, 1.0],
        );
    }
    builder.finish()
}

pub fn make_bush_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    add_squashed_sphere(
        &mut builder,
        Vec3::new(0.0, 0.22, 0.0),
        Vec3::new(0.48, 0.30, 0.42),
        12,
        7,
        [0.12, 0.50, 0.22, 1.0],
    );
    add_squashed_sphere(
        &mut builder,
        Vec3::new(0.22, 0.28, -0.08),
        Vec3::new(0.30, 0.25, 0.32),
        10,
        6,
        [0.17, 0.58, 0.28, 1.0],
    );
    builder.finish()
}

pub fn make_grass_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();

    for blade in 0..18 {
        let angle = blade as f32 * 2.399;
        let width = 0.035 + hash01(23.0, blade) * 0.03;
        let height = 0.22 + hash01(29.0, blade) * 0.22;
        let radius = hash01(31.0, blade) * 0.28;
        let base = Vec3::new(angle.cos() * radius, 0.0, angle.sin() * radius);
        let side = Vec3::new(-angle.sin(), 0.0, angle.cos()) * width;
        let lean = Vec3::new(angle.cos(), 0.0, angle.sin()) * (0.05 + height * 0.12);
        let tip = base + lean + Vec3::Y * height;
        let color = [
            0.23 + hash01(37.0, blade) * 0.09,
            0.55 + hash01(41.0, blade) * 0.16,
            0.18 + hash01(43.0, blade) * 0.08,
            1.0,
        ];
        let normal = side.cross(tip - base).normalize_or_zero();
        let a = builder.push(base - side, normal, color, [0.0, 0.0]);
        let b = builder.push(base + side, normal, color, [1.0, 0.0]);
        let c = builder.push(tip, normal, color, [0.5, 1.0]);
        builder.indices.extend([a, b, c]);
    }

    builder.finish()
}

pub fn make_slash_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    let steps = 16;
    let inner = 0.34;
    let outer = 1.2;
    let half_angle = 0.58;

    for step in 0..=steps {
        let t = step as f32 / steps as f32;
        let angle = -half_angle + t * half_angle * 2.0;
        let color = [1.0, 0.88, 0.28, 0.65 * (1.0 - (t - 0.5).abs() * 0.7)];
        builder.push(
            Vec3::new(angle.cos() * inner, 0.0, angle.sin() * inner),
            Vec3::Y,
            color,
            [0.0, t],
        );
        builder.push(
            Vec3::new(angle.cos() * outer, 0.0, angle.sin() * outer),
            Vec3::Y,
            color,
            [1.0, t],
        );
    }

    for step in 0..steps {
        let base = (step * 2) as u32;
        builder
            .indices
            .extend([base, base + 3, base + 1, base, base + 2, base + 3]);
    }

    builder.finish()
}

pub fn make_wood_chip_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    add_box(
        &mut builder,
        Vec3::ZERO,
        Vec3::new(0.12, 0.045, 0.035),
        [0.70, 0.45, 0.22, 1.0],
    );
    builder.finish()
}

pub fn make_leaf_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    let color_a = [0.18, 0.64, 0.24, 0.94];
    let color_b = [0.10, 0.44, 0.18, 0.86];
    let normal = Vec3::Y;
    let center = builder.push(Vec3::ZERO, normal, color_a, [0.5, 0.5]);
    let tip = builder.push(Vec3::new(0.0, 0.0, 0.11), normal, color_a, [0.5, 1.0]);
    let right = builder.push(Vec3::new(0.055, 0.0, 0.0), normal, color_b, [1.0, 0.5]);
    let bottom = builder.push(Vec3::new(0.0, 0.0, -0.13), normal, color_b, [0.5, 0.0]);
    let left = builder.push(Vec3::new(-0.055, 0.0, 0.0), normal, color_b, [0.0, 0.5]);
    builder
        .indices
        .extend([center, tip, right, center, right, bottom]);
    builder
        .indices
        .extend([center, bottom, left, center, left, tip]);
    builder.finish()
}

pub fn make_dust_puff_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    add_squashed_sphere(
        &mut builder,
        Vec3::ZERO,
        Vec3::new(0.18, 0.055, 0.18),
        10,
        4,
        [0.78, 0.68, 0.48, 0.42],
    );
    builder.finish()
}

pub fn make_impact_ring_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    let steps = 28;
    let inner = 0.42;
    let outer = 0.62;
    for step in 0..steps {
        let t = step as f32 / steps as f32;
        let angle = t * std::f32::consts::TAU;
        let radial = Vec3::new(angle.cos(), 0.0, angle.sin());
        let alpha = 0.52 + 0.10 * (angle * 3.0).sin();
        builder.push(radial * inner, Vec3::Y, [0.86, 0.66, 0.34, alpha], [0.0, t]);
        builder.push(
            radial * outer,
            Vec3::Y,
            [1.0, 0.86, 0.48, alpha * 0.65],
            [1.0, t],
        );
    }
    for step in 0..steps {
        let next = (step + 1) % steps;
        let a = (step * 2) as u32;
        let b = a + 1;
        let c = (next * 2) as u32;
        let d = c + 1;
        builder.indices.extend([a, c, d, a, d, b]);
    }
    builder.finish()
}

pub fn make_spark_mesh() -> Mesh {
    let mut builder = MeshBuilder::default();
    add_cone_y(
        &mut builder,
        Vec3::new(0.0, -0.04, 0.0),
        0.032,
        0.22,
        6,
        [1.0, 0.78, 0.24, 0.92],
    );
    builder.finish()
}

fn add_island_skirt(
    builder: &mut MeshBuilder,
    world: &IslandWorld,
    island: &Island,
    outer_top: &[u32],
) {
    let mut skirt_top = Vec::with_capacity(ISLAND_SEGMENTS);
    let mut skirt_bottom = Vec::with_capacity(ISLAND_SEGMENTS);

    for segment in 0..ISLAND_SEGMENTS {
        let angle = segment as f32 / ISLAND_SEGMENTS as f32 * std::f32::consts::TAU;
        let xz = island.point_at(angle, 1.0);
        let y = island.height_at(xz).unwrap_or(WATER_Y + 0.02);
        let outward = Vec3::new(angle.cos(), -0.16, angle.sin()).normalize_or_zero();
        let top_color = [0.46, 0.34, 0.21, 1.0];
        let lower_color = [0.28, 0.24, 0.20, 1.0];
        skirt_top.push(builder.push(
            Vec3::new(xz.x, y - 0.02, xz.y),
            outward,
            top_color,
            [segment as f32 / ISLAND_SEGMENTS as f32, 0.0],
        ));
        skirt_bottom.push(builder.push(
            Vec3::new(
                xz.x,
                WATER_Y - 0.92 - terrain_noise(xz, island.seed).abs() * 0.18,
                xz.y,
            ),
            outward,
            lower_color,
            [segment as f32 / ISLAND_SEGMENTS as f32, 1.0],
        ));
    }

    for segment in 0..ISLAND_SEGMENTS {
        let next = (segment + 1) % ISLAND_SEGMENTS;
        let a = skirt_top[segment];
        let b = skirt_top[next];
        let c = skirt_bottom[next];
        let d = skirt_bottom[segment];
        builder.indices.extend([a, b, c, a, c, d]);

        let top = outer_top[segment];
        let next_top = outer_top[next];
        builder.indices.extend([top, next_top, b, top, b, a]);
    }

    let _ = world;
}

fn top_color(radius_t: f32, y: f32, seed: f32) -> Rgba {
    let beach = smoothstep(0.72, 1.0, radius_t);
    let height_mix = smoothstep(WATER_Y + 0.35, WATER_Y + 1.35, y);
    let grain = (seed * 8.31).sin() * 0.035;
    let sand = Vec3::new(0.79, 0.68, 0.42);
    let grass = Vec3::new(0.22, 0.56, 0.24);
    let high = Vec3::new(0.36, 0.58, 0.30);
    let color = grass.lerp(high, height_mix * 0.55).lerp(sand, beach * 0.76) + Vec3::splat(grain);
    [
        color.x.clamp(0.05, 0.95),
        color.y.clamp(0.05, 0.95),
        color.z.clamp(0.05, 0.95),
        1.0,
    ]
}

fn add_cylinder_y(
    builder: &mut MeshBuilder,
    base_center: Vec3,
    radius: f32,
    height: f32,
    segments: usize,
    color: Rgba,
) {
    let bottom_y = base_center.y;
    let top_y = base_center.y + height;
    let bottom_center = builder.push(
        Vec3::new(base_center.x, bottom_y, base_center.z),
        -Vec3::Y,
        color,
        [0.5, 0.5],
    );
    let top_center = builder.push(
        Vec3::new(base_center.x, top_y, base_center.z),
        Vec3::Y,
        color,
        [0.5, 0.5],
    );

    let mut bottom = Vec::with_capacity(segments);
    let mut top = Vec::with_capacity(segments);
    for segment in 0..segments {
        let angle = segment as f32 / segments as f32 * std::f32::consts::TAU;
        let normal = Vec3::new(angle.cos(), 0.0, angle.sin());
        let offset = normal * radius;
        bottom.push(builder.push(
            Vec3::new(base_center.x + offset.x, bottom_y, base_center.z + offset.z),
            normal,
            color,
            [segment as f32 / segments as f32, 0.0],
        ));
        top.push(builder.push(
            Vec3::new(base_center.x + offset.x, top_y, base_center.z + offset.z),
            normal,
            color,
            [segment as f32 / segments as f32, 1.0],
        ));
    }

    for segment in 0..segments {
        let next = (segment + 1) % segments;
        builder.indices.extend([
            bottom[segment],
            top[segment],
            top[next],
            bottom[segment],
            top[next],
            bottom[next],
        ]);
        builder
            .indices
            .extend([bottom_center, bottom[segment], bottom[next]]);
        builder
            .indices
            .extend([top_center, top[next], top[segment]]);
    }
}

fn add_cylinder_x(
    builder: &mut MeshBuilder,
    center: Vec3,
    radius: f32,
    length: f32,
    segments: usize,
    bark: Rgba,
    cut: Rgba,
) {
    let left_x = center.x - length * 0.5;
    let right_x = center.x + length * 0.5;
    let left_center = builder.push(
        Vec3::new(left_x, center.y, center.z),
        -Vec3::X,
        cut,
        [0.5, 0.5],
    );
    let right_center = builder.push(
        Vec3::new(right_x, center.y, center.z),
        Vec3::X,
        cut,
        [0.5, 0.5],
    );
    let mut left = Vec::with_capacity(segments);
    let mut right = Vec::with_capacity(segments);

    for segment in 0..segments {
        let angle = segment as f32 / segments as f32 * std::f32::consts::TAU;
        let normal = Vec3::new(0.0, angle.cos(), angle.sin());
        let offset = normal * radius;
        left.push(builder.push(
            Vec3::new(left_x, center.y + offset.y, center.z + offset.z),
            normal,
            bark,
            [segment as f32 / segments as f32, 0.0],
        ));
        right.push(builder.push(
            Vec3::new(right_x, center.y + offset.y, center.z + offset.z),
            normal,
            bark,
            [segment as f32 / segments as f32, 1.0],
        ));
    }

    for segment in 0..segments {
        let next = (segment + 1) % segments;
        builder.indices.extend([
            left[segment],
            left[next],
            right[next],
            left[segment],
            right[next],
            right[segment],
        ]);
        builder
            .indices
            .extend([left_center, left[next], left[segment]]);
        builder
            .indices
            .extend([right_center, right[segment], right[next]]);
    }
}

fn add_cone_y(
    builder: &mut MeshBuilder,
    base_center: Vec3,
    radius: f32,
    height: f32,
    segments: usize,
    color: Rgba,
) {
    let tip = base_center + Vec3::Y * height;
    let tip_index = builder.push(tip, Vec3::Y, lighten(color, 0.08), [0.5, 1.0]);
    let center = builder.push(base_center, -Vec3::Y, darken(color, 0.08), [0.5, 0.5]);
    let mut base = Vec::with_capacity(segments);

    for segment in 0..segments {
        let angle = segment as f32 / segments as f32 * std::f32::consts::TAU;
        let radial = Vec3::new(angle.cos(), 0.0, angle.sin());
        let normal = Vec3::new(radial.x, radius / height, radial.z).normalize_or_zero();
        base.push(builder.push(
            base_center + radial * radius,
            normal,
            color,
            [segment as f32 / segments as f32, 0.0],
        ));
    }

    for segment in 0..segments {
        let next = (segment + 1) % segments;
        builder
            .indices
            .extend([base[segment], tip_index, base[next]]);
        builder.indices.extend([center, base[segment], base[next]]);
    }
}

fn add_squashed_sphere(
    builder: &mut MeshBuilder,
    center: Vec3,
    radius: Vec3,
    segments: usize,
    rings: usize,
    color: Rgba,
) {
    let mut rows = Vec::with_capacity(rings + 1);
    for ring in 0..=rings {
        let v = ring as f32 / rings as f32;
        let phi = -std::f32::consts::FRAC_PI_2 + v * std::f32::consts::PI;
        let y = phi.sin();
        let ring_radius = phi.cos();
        let mut row = Vec::with_capacity(segments);
        for segment in 0..segments {
            let u = segment as f32 / segments as f32;
            let theta = u * std::f32::consts::TAU;
            let unit = Vec3::new(theta.cos() * ring_radius, y, theta.sin() * ring_radius);
            let position = center + unit * radius;
            let shade = 0.05 * unit.y + 0.03 * theta.sin();
            row.push(builder.push(
                position,
                unit.normalize_or_zero(),
                lighten(color, shade),
                [u, v],
            ));
        }
        rows.push(row);
    }

    for ring in 0..rings {
        for segment in 0..segments {
            let next = (segment + 1) % segments;
            let a = rows[ring][segment];
            let b = rows[ring][next];
            let c = rows[ring + 1][next];
            let d = rows[ring + 1][segment];
            builder.indices.extend([a, d, c, a, c, b]);
        }
    }
}

fn add_box(builder: &mut MeshBuilder, center: Vec3, size: Vec3, color: Rgba) {
    let h = size * 0.5;
    let corners = [
        center + Vec3::new(-h.x, -h.y, -h.z),
        center + Vec3::new(h.x, -h.y, -h.z),
        center + Vec3::new(h.x, h.y, -h.z),
        center + Vec3::new(-h.x, h.y, -h.z),
        center + Vec3::new(-h.x, -h.y, h.z),
        center + Vec3::new(h.x, -h.y, h.z),
        center + Vec3::new(h.x, h.y, h.z),
        center + Vec3::new(-h.x, h.y, h.z),
    ];
    let faces = [
        ([0, 1, 2, 3], -Vec3::Z),
        ([5, 4, 7, 6], Vec3::Z),
        ([4, 0, 3, 7], -Vec3::X),
        ([1, 5, 6, 2], Vec3::X),
        ([3, 2, 6, 7], Vec3::Y),
        ([4, 5, 1, 0], -Vec3::Y),
    ];

    for (indices, normal) in faces {
        let a = builder.push(corners[indices[0]], normal, color, [0.0, 0.0]);
        let b = builder.push(corners[indices[1]], normal, color, [1.0, 0.0]);
        let c = builder.push(corners[indices[2]], normal, color, [1.0, 1.0]);
        let d = builder.push(corners[indices[3]], normal, color, [0.0, 1.0]);
        builder.indices.extend([a, b, c, a, c, d]);
    }
}

fn lighten(color: Rgba, amount: f32) -> Rgba {
    [
        (color[0] + amount).clamp(0.0, 1.0),
        (color[1] + amount).clamp(0.0, 1.0),
        (color[2] + amount).clamp(0.0, 1.0),
        color[3],
    ]
}

fn darken(color: Rgba, amount: f32) -> Rgba {
    lighten(color, -amount)
}

#[derive(Default)]
struct MeshBuilder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colors: Vec<Rgba>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl MeshBuilder {
    fn push(&mut self, position: Vec3, normal: Vec3, color: Rgba, uv: [f32; 2]) -> u32 {
        self.positions.push([position.x, position.y, position.z]);
        self.normals.push([normal.x, normal.y, normal.z]);
        self.colors.push(color);
        self.uvs.push(uv);
        (self.positions.len() - 1) as u32
    }

    fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
        .with_inserted_indices(Indices::U32(self.indices))
    }
}
