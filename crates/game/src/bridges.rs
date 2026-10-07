//! Bridges over the creeks. A bridge's deck is a rectangle in which nobody wades, whose sides
//! nobody crosses; its height is the client's business.

use std::f32::consts::FRAC_PI_6;

use fightworld_protocol::Bridge;

use crate::creeks::{CREEK_POINTS, Creek, dist_to_creeks};
use crate::models::{MODELS, model_index};
use crate::terrain::{CREEK_OUTER, Heightmap};
use crate::zones::{VILLAGE, ZONES};

pub const BRIDGE_MODEL: &str = "building_bridge_A";
// The deck of the hexagon-pack bridge joins two edges of a hexagon, so it runs diagonally through
// the model, 30 degrees off its Z axis. The figures below were read off the model's mesh.
/// The way the deck runs through the model at rest, measured as a `Bridge::rot`.
const MODEL_DECK_YAW: f32 = FRAC_PI_6;
/// The deck at size 1 runs this far from its middle to where it meets the ground.
const MODEL_HALF_LENGTH: f32 = 0.9;
/// Half the width of the deck between its kerbs, at size 1.
const MODEL_HALF_WIDTH: f32 = 0.1125;
/// How far the middle of the deck stands above its ends, at size 1.
const MODEL_RISE: f32 = 0.2;
/// Nothing is placed this close to a bridge's ends, so the way on and off is open.
pub const BRIDGE_CLEARANCE: f32 = 3.0;
/// Bridges keep this far inside the world's edge, clear of the forest.
const FOREST_MARGIN: f32 = 25.0;

/// Where (x, z) lies on a bridge: how far along it from the middle, and how far to the side.
fn local(b: &Bridge, x: f32, z: f32) -> (f32, f32) {
    let (dx, dz) = (b.rot.sin(), b.rot.cos());
    let (px, pz) = (x - b.x, z - b.z);
    (px * dx + pz * dz, px * dz - pz * dx)
}

/// The point `along` a bridge from its middle and `across` to its side.
fn world(b: &Bridge, along: f32, across: f32) -> (f32, f32) {
    let (dx, dz) = (b.rot.sin(), b.rot.cos());
    (b.x + along * dx + across * dz, b.z + along * dz - across * dx)
}

fn covers(b: &Bridge, x: f32, z: f32) -> bool {
    let (along, across) = local(b, x, z);
    along.abs() <= b.half_length && across.abs() <= b.half_width
}

/// Whether (x, z) is on a bridge. Mirrored by `onBridge` in client/src/world/bridges.ts.
pub fn on_bridge(bridges: &[Bridge], x: f32, z: f32) -> bool {
    bridges.iter().any(|b| covers(b, x, z))
}

/// The height of the deck under (x, z), or None off every bridge.
pub fn height_on(bridges: &[Bridge], x: f32, z: f32) -> Option<f32> {
    let b = bridges.iter().find(|b| covers(b, x, z))?;
    let t = local(b, x, z).0 / b.half_length;
    // Nearly level over the water, falling away to the banks.
    Some(b.base + b.rise * (1.0 - t.powi(4)))
}

/// Where a body of radius `r` moving from (x, z) to (nx, nz) ends up, kept off the sides of every
/// bridge: whoever is on a deck, or in line with it, stays between its kerbs, and whoever is
/// beside it stops against its side. The ends are open. Mirrored by `keepOffSides` in
/// client/src/world/bridges.ts.
pub fn keep_off_sides(bridges: &[Bridge], x: f32, z: f32, nx: f32, nz: f32, r: f32) -> (f32, f32) {
    for b in bridges {
        let (along, across) = local(b, nx, nz);
        if along.abs() >= b.half_length {
            continue;
        }
        let was = local(b, x, z).1;
        if was.abs() <= b.half_width {
            if across.abs() > b.half_width {
                return world(b, along, b.half_width.copysign(across));
            }
        } else if across.abs() < b.half_width + r {
            return world(b, along, (b.half_width + r).copysign(was));
        }
    }
    (nx, nz)
}

/// Whether a circle of radius `r` at (x, z) would crowd a bridge or the way onto it.
pub fn crowds(bridges: &[Bridge], x: f32, z: f32, r: f32) -> bool {
    bridges.iter().any(|b| (x - b.x).hypot(z - b.z) < b.half_length + BRIDGE_CLEARANCE + r)
}

/// One bridge across each creek, as near the village as the creek allows. A creek with no spot
/// where both ends reach dry land clear of the other creeks gets none.
pub fn place(creeks: &[Creek], terrain: &Heightmap, radius: f32) -> Vec<Bridge> {
    let model = model_index(BRIDGE_MODEL);
    let scale = MODELS[model as usize].scale;
    let half_length = MODEL_HALF_LENGTH * scale;
    let (vx, vz) = (ZONES[VILLAGE].x, ZONES[VILLAGE].z);
    let mut bridges = Vec::new();
    for (index, creek) in creeks.iter().enumerate() {
        let others: Vec<Creek> =
            creeks.iter().enumerate().filter(|(i, _)| *i != index).map(|(_, c)| c.clone()).collect();
        let mut order: Vec<usize> = (10..CREEK_POINTS - 10).collect();
        order.sort_by(|&a, &b| {
            let da = (creek[a].0 - vx).hypot(creek[a].1 - vz);
            let db = (creek[b].0 - vx).hypot(creek[b].1 - vz);
            da.total_cmp(&db)
        });
        let found = order.into_iter().find_map(|i| {
            let (x, z) = creek[i];
            let (tx, tz) = (creek[i + 1].0 - creek[i - 1].0, creek[i + 1].1 - creek[i - 1].1);
            let len = tx.hypot(tz).max(1e-3);
            // Across the creek.
            let (nx, nz) = (-tz / len, tx / len);
            let ends = [(x + nx * half_length, z + nz * half_length), (x - nx * half_length, z - nz * half_length)];
            let reach = half_length + BRIDGE_CLEARANCE;
            let dry = ends.iter().all(|&(ex, ez)| dist_to_creeks(creeks, ex, ez) > CREEK_OUTER - 1.0);
            let alone = dist_to_creeks(&others, x, z) > CREEK_OUTER + reach;
            let open = x.hypot(z) < radius - FOREST_MARGIN
                && ZONES.iter().all(|zone| (x - zone.x).hypot(z - zone.z) > zone.radius + reach);
            let apart = !crowds(&bridges, x, z, reach);
            if !(dry && alone && open && apart) {
                return None;
            }
            let base = ends.iter().map(|&(ex, ez)| terrain.height_at(ex, ez)).fold(f32::NEG_INFINITY, f32::max);
            let rot = nx.atan2(nz);
            Some(Bridge {
                model,
                x,
                z,
                rot,
                model_rot: rot - MODEL_DECK_YAW,
                scale,
                half_length,
                half_width: MODEL_HALF_WIDTH * scale,
                base,
                rise: MODEL_RISE * scale,
            })
        });
        bridges.extend(found);
    }
    bridges
}
