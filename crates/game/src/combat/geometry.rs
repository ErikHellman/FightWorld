use std::f32::consts::{PI, TAU};

/// Whether a target of radius `target_radius` at (tx, tz) is inside the cone that starts at
/// (ox, oz), points along `facing` (0 is +Z, as `atan2(x, z)`), reaches `range` and opens
/// `half_angle` to each side.
#[allow(clippy::too_many_arguments)]
pub fn in_arc(
    ox: f32,
    oz: f32,
    facing: f32,
    range: f32,
    half_angle: f32,
    tx: f32,
    tz: f32,
    target_radius: f32,
) -> bool {
    let (dx, dz) = (tx - ox, tz - oz);
    let distance = dx.hypot(dz);
    if distance > range + target_radius {
        return false;
    }
    if distance <= target_radius {
        return true;
    }
    let mut off = (dx.atan2(dz) - facing).rem_euclid(TAU);
    if off > PI {
        off = TAU - off;
    }
    // The target's body widens the angle at which it can be reached.
    off <= half_angle + (target_radius / distance).asin()
}
