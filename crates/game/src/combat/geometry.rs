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
/// go before it touches one of `bodies` (x, z, radius), if that is within `reach`. Only a body within
/// `cone` radians of the heading where they touch counts (widened by its size, as `in_arc` does), so a
/// charge never stops for one its blow could not reach; bodies it has passed never stop it, and one it
/// already touches ahead stops it at once.
#[allow(clippy::too_many_arguments)]
pub fn first_contact(
    x: f32,
    z: f32,
    dir_x: f32,
    dir_z: f32,
    reach: f32,
    radius: f32,
    cone: f32,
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
            // Where they touch, how far off the heading the body lies.
            let (ahead, aside) = (along - s, aside_sq.max(0.0).sqrt());
            let distance = ahead.hypot(aside);
            let widen = if distance > br { (br / distance).asin() } else { PI };
            (s <= reach && aside.atan2(ahead) <= cone + widen).then_some(s)
        })
        .min_by(f32::total_cmp)
}
