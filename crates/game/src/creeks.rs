use std::f32::consts::{PI, TAU};

use crate::rng::Rng;

/// A creek is a polyline of (x, z) points crossing the world from forest to forest.
pub type Creek = Vec<(f32, f32)>;

pub const CREEK_POINTS: usize = 80;
const CREEK_COUNT: usize = 2;
const MAX_TRIES: usize = 200;

pub fn dist_to_segment(px: f32, pz: f32, ax: f32, az: f32, bx: f32, bz: f32) -> f32 {
    let (dx, dz) = (bx - ax, bz - az);
    let len2 = dx * dx + dz * dz;
    let t = if len2 < 1e-12 { 0.0 } else { (((px - ax) * dx + (pz - az) * dz) / len2).clamp(0.0, 1.0) };
    (px - (ax + dx * t)).hypot(pz - (az + dz * t))
}

/// Distance to the nearest creek centreline, or infinity when there are none.
pub fn dist_to_creeks(creeks: &[Creek], x: f32, z: f32) -> f32 {
    let mut best = f32::INFINITY;
    for creek in creeks {
        for pair in creek.windows(2) {
            best = best.min(dist_to_segment(x, z, pair[0].0, pair[0].1, pair[1].0, pair[1].1));
        }
    }
    best
}

fn candidate(rng: &mut Rng, outer_radius: f32) -> Creek {
    let start = rng.range(0.0, TAU);
    let side = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
    let end = start + PI + side * rng.range(0.5, 1.1);
    let (sx, sz) = (start.cos() * outer_radius, start.sin() * outer_radius);
    let (ex, ez) = (end.cos() * outer_radius, end.sin() * outer_radius);
    let (dx, dz) = (ex - sx, ez - sz);
    let len = dx.hypot(dz);
    let (nx, nz) = (-dz / len, dx / len);
    let (a1, f1, p1) = (rng.range(15.0, 30.0), rng.range(1.5, 3.0), rng.range(0.0, TAU));
    let (a2, f2, p2) = (rng.range(5.0, 10.0), rng.range(4.0, 7.0), rng.range(0.0, TAU));
    (0..CREEK_POINTS)
        .map(|i| {
            let t = i as f32 / (CREEK_POINTS - 1) as f32;
            // The envelope pins both ends so the creek always starts and ends in the forest.
            let offset = (PI * t).sin() * (a1 * (TAU * f1 * t + p1).sin() + a2 * (TAU * f2 * t + p2).sin());
            (sx + dx * t + nx * offset, sz + dz * t + nz * offset)
        })
        .collect()
}

/// Up to two meandering creeks that stay out of every `avoid` circle (x, z, radius).
/// A creek that cannot be fitted after a bounded number of tries is left out.
pub fn generate(rng: &mut Rng, outer_radius: f32, avoid: &[(f32, f32, f32)]) -> Vec<Creek> {
    let mut creeks = Vec::new();
    for _ in 0..CREEK_COUNT {
        for _ in 0..MAX_TRIES {
            let creek = candidate(rng, outer_radius);
            let clear = creek.iter().all(|&(x, z)| avoid.iter().all(|&(ax, az, r)| (x - ax).hypot(z - az) > r));
            if clear {
                creeks.push(creek);
                break;
            }
        }
    }
    creeks
}
