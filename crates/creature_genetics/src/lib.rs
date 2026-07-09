use glam::Vec3;

/// Body shape parameters (horizontal pill/capsule)
#[derive(Debug, Clone, Copy)]
pub struct BodyConfig {
    /// Length along the forward axis
    pub length: f32,
    /// Width (left-right)
    pub width: f32,
    /// Height (up-down, the capsule radius)
    pub height: f32,
}

impl Default for BodyConfig {
    fn default() -> Self {
        Self { length: 2.0, width: 1.0, height: 0.6 }
    }
}

/// Leg parameters, shared by all four legs.
#[derive(Debug, Clone, Copy)]
pub struct LegConfig {
    /// Number of segments per leg (>= 2)
    pub segment_count: usize,
    /// Total leg length when fully extended
    pub length: f32,
    /// Desired body height above ground (clamped by what stance allows)
    pub off_ground_height: f32,
    /// Horizontal side offset from body center (x axis)
    pub stance_width: f32,
    /// Horizontal front/back offset from body center (z axis)
    pub stance_length: f32,
}

impl Default for LegConfig {
    fn default() -> Self {
        Self {
            segment_count: 2,
            length: 2.2,
            off_ground_height: 1.5,
            stance_width: 1.4,
            stance_length: 1.2,
        }
    }
}

impl LegConfig {
    pub fn segment_length(&self) -> f32 {
        self.length / self.segment_count as f32
    }

    /// The tallest the body can sit given body dimensions, stance, and leg length.
    pub fn max_achievable_height(&self, body: &BodyConfig) -> f32 {
        let dx = (self.stance_width - body.width * 0.5).abs();
        let dz = (self.stance_length - body.length * 0.5).abs();
        let horizontal = (dx * dx + dz * dz).sqrt();
        let l = self.length;
        if horizontal >= l {
            0.0
        } else {
            (l * l - horizontal * horizontal).sqrt()
        }
    }

    /// Effective body height after clamping to what the stance geometry allows.
    pub fn effective_height(&self, body: &BodyConfig) -> f32 {
        self.off_ground_height.min(self.max_achievable_height(body))
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct CreatureConfig {
    pub body: BodyConfig,
    pub legs: LegConfig,
}

/// One segment of a leg: root joint → tip joint.
#[derive(Debug, Clone, Copy)]
pub struct Segment {
    pub start: Vec3,
    pub end: Vec3,
}

/// Solved state of one leg (segment_count segments, root-to-tip).
#[derive(Debug, Clone)]
pub struct LegState {
    pub segments: Vec<Segment>,
}

/// Full solved creature pose for a given config and ground height.
#[derive(Debug, Clone)]
pub struct CreaturePose {
    pub body_center: Vec3,
    /// [front-left, front-right, back-left, back-right]
    pub legs: [LegState; 4],
}

impl CreaturePose {
    /// Solve the creature pose given flat ground at `ground_y`.
    /// `body_xz` supplies the (x, _, z) horizontal position; its y is ignored.
    pub fn solve(config: &CreatureConfig, body_xz: Vec3, ground_y: f32) -> Self {
        let lc = &config.legs;
        let bc = &config.body;

        let body_y = ground_y + lc.effective_height(bc);
        let body_center = Vec3::new(body_xz.x, body_y, body_xz.z);

        // Hip attachment offsets from body centre
        let half_len = bc.length * 0.5;
        let half_wid = bc.width * 0.5;
        // (x_offset, z_offset): z+ = forward
        let hip_offsets: [(f32, f32); 4] = [
            (-half_wid,  half_len), // front-left
            ( half_wid,  half_len), // front-right
            (-half_wid, -half_len), // back-left
            ( half_wid, -half_len), // back-right
        ];
        let foot_signs: [(f32, f32); 4] = [
            (-1.0, 1.0),
            (1.0, 1.0),
            (-1.0, -1.0),
            (1.0, -1.0),
        ];

        let legs = std::array::from_fn(|i| {
            let (hx, hz) = hip_offsets[i];
            let hip = body_center + Vec3::new(hx, -bc.height * 0.5, hz);
            let (sx, sz) = foot_signs[i];
            let foot = Vec3::new(
                body_center.x + sx * lc.stance_width,
                ground_y,
                body_center.z + sz * lc.stance_length,
            );
            solve_leg_ik(hip, foot, lc.segment_count, lc.segment_length())
        });

        Self { body_center, legs }
    }
}

/// Analytic 2-bone IK with outward knee bend; FABRIK for more segments.
fn solve_leg_ik(hip: Vec3, foot: Vec3, segment_count: usize, seg_len: f32) -> LegState {
    debug_assert!(segment_count >= 2);

    if segment_count == 2 {
        let diff = foot - hip;
        let dist = diff.length().min(seg_len * 2.0 * 0.9999).max(0.001);
        let dir = diff / dist;

        // Law of cosines: angle at hip
        let cos_hip = ((seg_len * seg_len + dist * dist - seg_len * seg_len)
            / (2.0 * seg_len * dist))
            .clamp(-1.0, 1.0);
        let angle_hip = cos_hip.acos();

        // Perpendicular pointing outward (away from body on X)
        let side = Vec3::new(dir.z, 0.0, -dir.x).normalize_or_zero();
        let seg1_dir = dir * angle_hip.cos() + side * angle_hip.sin();
        let knee = hip + seg1_dir * seg_len;

        LegState {
            segments: vec![
                Segment { start: hip,  end: knee },
                Segment { start: knee, end: foot  },
            ],
        }
    } else {
        // FABRIK solver
        let n = segment_count;
        let mut pts: Vec<Vec3> = (0..=n)
            .map(|i| hip.lerp(foot, i as f32 / n as f32))
            .collect();

        for _ in 0..12 {
            pts[n] = foot;
            for i in (0..n).rev() {
                let d = (pts[i] - pts[i + 1]).normalize_or_zero();
                pts[i] = pts[i + 1] + d * seg_len;
            }
            pts[0] = hip;
            for i in 0..n {
                let d = (pts[i + 1] - pts[i]).normalize_or_zero();
                pts[i + 1] = pts[i] + d * seg_len;
            }
        }

        let segments = (0..n)
            .map(|i| Segment { start: pts[i], end: pts[i + 1] })
            .collect();
        LegState { segments }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_height_zero_when_stance_exceeds_leg() {
        let lc = LegConfig { stance_width: 3.0, stance_length: 3.0, length: 2.0, ..Default::default() };
        assert_eq!(lc.max_achievable_height(&BodyConfig::default()), 0.0);
    }

    #[test]
    fn pose_solves_without_panic() {
        let _pose = CreaturePose::solve(&CreatureConfig::default(), Vec3::ZERO, 0.0);
    }

    #[test]
    fn segment_count_propagates() {
        let config = CreatureConfig {
            legs: LegConfig { segment_count: 3, ..Default::default() },
            ..Default::default()
        };
        let pose = CreaturePose::solve(&config, Vec3::ZERO, 0.0);
        for leg in &pose.legs {
            assert_eq!(leg.segments.len(), 3);
        }
    }
}
