//! The tavern: a room far beyond the forest, where the door of the tavern in the village leads.
//! It lies so far away that nothing in the world can see, reach or hit anyone in it.

use std::f32::consts::PI;

use fightworld_protocol::{Doorway, TavernData};

/// Where the tavern building stands in the village. Its door faces the plaza (+Z).
pub const BUILDING_X: f32 = 0.0;
pub const BUILDING_Z: f32 = -26.0;

pub const TAVERN: TavernData = TavernData {
    x: 0.0,
    z: 1000.0,
    half_width: 10.0,
    half_depth: 8.0,
    wall: 0.5,
    // Against the front of the building (its collider reaches z = -21.8), and into the room past the exit.
    // The model's door sits at x ≈ -1.1, left of the building's centre as seen from the plaza.
    entrance: Doorway { x: -1.1, z: -21.1, radius: 1.2, to_x: 0.0, to_z: 995.5, to_facing: 0.0 },
    // In the doorway of the south wall, and out onto the plaza clear of the entrance.
    exit: Doorway { x: 0.0, z: 993.2, radius: 1.2, to_x: -1.1, to_z: -18.0, to_facing: 0.0 },
    innkeeper_x: -2.0,
    innkeeper_z: 1006.3,
    innkeeper_facing: PI,
};

/// Whether (x, z) lies within the tavern's walls.
pub fn in_room(x: f32, z: f32) -> bool {
    (x - TAVERN.x).abs() <= TAVERN.half_width && (z - TAVERN.z).abs() <= TAVERN.half_depth
}

/// Keeps a body of radius `r` off the walls. Mirrored by `keepInside` in client/src/world/tavern.ts.
pub fn keep_inside(x: f32, z: f32, r: f32) -> (f32, f32) {
    let reach_x = TAVERN.half_width - TAVERN.wall - r;
    let reach_z = TAVERN.half_depth - TAVERN.wall - r;
    (x.clamp(TAVERN.x - reach_x, TAVERN.x + reach_x), z.clamp(TAVERN.z - reach_z, TAVERN.z + reach_z))
}

/// The doorway someone standing at (x, z) is in, if any. Mirrored by `passage` in client/src/world/tavern.ts.
pub fn passage(x: f32, z: f32) -> Option<Doorway> {
    [TAVERN.entrance, TAVERN.exit].into_iter().find(|d| (x - d.x).hypot(z - d.z) < d.radius)
}
