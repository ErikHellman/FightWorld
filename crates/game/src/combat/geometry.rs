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

/// How far a body of radius `radius` at (x, z), moving along the unit direction (dir_x, dir_z), can
/// go before it touches one of `bodies` (x, z, radius), if that is within `reach`. Bodies it has
/// passed, or that sit level with it, never stop it; one it already touches ahead stops it at once.
pub fn first_contact(
    x: f32,
    z: f32,
    dir_x: f32,
    dir_z: f32,
    reach: f32,
    radius: f32,
    bodies: &[(f32, f32, f32)],
) -> Option<f32> {
    bodies
        .iter()
        .filter_map(|&(bx, bz, br)| {
            let (ox, oz) = (bx - x, bz - z);
            let along = ox * dir_x + oz * dir_z;
            if along <= 0.0 {
                return None;
            }
            let room = radius + br;
            let aside_sq = ox * ox + oz * oz - along * along;
            if aside_sq > room * room {
                return None;
            }
            let s = (along - (room * room - aside_sq).sqrt()).max(0.0);
            (s <= reach).then_some(s)
        })
        .min_by(f32::total_cmp)
}
