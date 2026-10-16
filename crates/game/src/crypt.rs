//! The Crypt: a door in the graveyard leads into a dungeon, and each party (or lone player) that
//! goes in gets a room of its own. The rooms lie in a grid far beyond the world and the tavern, so
//! nothing in one can see, reach or hit anything in another. This file holds the rooms' geometry
//! and every number of a run; `world/dungeon.rs` runs them.

use fightworld_protocol::{CryptData, Doorway, MonsterKind};

/// Where the door in the graveyard leads out to: in front of the western crypt, facing away from it.
const OUT_X: f32 = 105.0;
const OUT_Z: f32 = -106.0;

pub const CRYPT: CryptData = CryptData {
    x: 2000.0,
    z: 0.0,
    spacing: 200.0,
    columns: 4,
    rooms: 8,
    half_width: 10.0,
    half_depth: 14.0,
    wall: 0.5,
    // Against the front of the western crypt in the graveyard (layout.rs puts it at (105, -114),
    // its collider reaching z = -109.8; a player pressed against it stands at -109.3).
    entrance: Doorway { x: 105.0, z: -109.2, radius: 1.2, to_x: OUT_X, to_z: OUT_Z, to_facing: 0.0 },
    // In the doorway of the first room's south wall; out into the graveyard clear of the entrance.
    exit: Doorway { x: 2000.0, z: -12.8, radius: 1.2, to_x: OUT_X, to_z: OUT_Z, to_facing: 0.0 },
};

/// How many rooms there are, and so how many groups can be inside at once.
pub const ROOMS: usize = CRYPT.rooms as usize;
/// Where someone entering a room arrives, from its centre, facing into it (+Z).
pub const ARRIVAL_DZ: f32 = -10.5;

/// The waves of a run, in order; the boss comes after the last.
pub const WAVES: [&[MonsterKind]; 3] = {
    use MonsterKind::{Necromancer, SkeletonMage, SkeletonMinion, SkeletonRogue, SkeletonWarrior};
    [
        &[SkeletonMinion, SkeletonMinion, SkeletonMinion, SkeletonRogue],
        &[SkeletonWarrior, SkeletonWarrior, SkeletonRogue, SkeletonMage],
        &[SkeletonWarrior, SkeletonMage, SkeletonMage, Necromancer],
    ]
};
/// The boss at the end of a run.
pub const BOSS: MonsterKind = MonsterKind::SkeletonGolem;
pub const BOSS_NAME: &str = "Crypt Golem";
/// Levels the boss has above the highest player in the room; waves come at that player's level.
pub const BOSS_LEVELS: u32 = 2;
/// Each player in the room beyond the first adds this share of the boss's health ...
pub const BOSS_HEALTH_PER_PLAYER: f32 = 0.5;
/// ... and one more of each wave's first kind to every wave.
pub const EXTRA_PER_PLAYER: usize = 1;
/// Seconds from the first step inside to the first wave, and from a wave's end to the next.
pub const FIRST_WAVE_SECONDS: f32 = 4.0;
pub const WAVE_GAP_SECONDS: f32 = 5.0;
/// Seconds a room stands empty before it is shut and given to the next group.
pub const EMPTY_SECONDS: f32 = 30.0;
/// Seconds after entering a room before the same character may enter another.
pub const COOLDOWN_SECONDS: f32 = 600.0;
/// Seconds between two "the door will not open" notices to the same player.
pub const REFUSAL_NOTICE_SECONDS: f32 = 5.0;

/// The centre of room `slot`.
pub fn room_center(slot: usize) -> (f32, f32) {
    let columns = CRYPT.columns as usize;
    (CRYPT.x + (slot % columns) as f32 * CRYPT.spacing, CRYPT.z + (slot / columns) as f32 * CRYPT.spacing)
}

/// The room (x, z) lies in, if any. Mirrored by `cryptRoom` in client/src/world/crypt.ts.
pub fn room_of(x: f32, z: f32) -> Option<usize> {
    let col = ((x - CRYPT.x) / CRYPT.spacing).round();
    let row = ((z - CRYPT.z) / CRYPT.spacing).round();
    if !(col >= 0.0 && col < CRYPT.columns as f32 && row >= 0.0) {
        return None;
    }
    let slot = row as usize * CRYPT.columns as usize + col as usize;
    if slot >= ROOMS {
        return None;
    }
    let (cx, cz) = room_center(slot);
    ((x - cx).abs() <= CRYPT.half_width && (z - cz).abs() <= CRYPT.half_depth).then_some(slot)
}

/// Keeps a body of radius `r` off the walls of room `slot`. Mirrored by `keepInCrypt` in client/src/world/crypt.ts.
pub fn keep_inside(slot: usize, x: f32, z: f32, r: f32) -> (f32, f32) {
    let (cx, cz) = room_center(slot);
    let reach_x = CRYPT.half_width - CRYPT.wall - r;
    let reach_z = CRYPT.half_depth - CRYPT.wall - r;
    (x.clamp(cx - reach_x, cx + reach_x), z.clamp(cz - reach_z, cz + reach_z))
}

/// The way out someone standing at (x, z) is in, if any. Mirrored by `cryptExit` in client/src/world/crypt.ts.
pub fn exit_at(x: f32, z: f32) -> Option<Doorway> {
    let slot = room_of(x, z)?;
    let (cx, cz) = room_center(slot);
    let (ox, oz) = (CRYPT.exit.x - CRYPT.x, CRYPT.exit.z - CRYPT.z);
    ((x - cx - ox).hypot(z - cz - oz) < CRYPT.exit.radius).then_some(CRYPT.exit)
}

/// Whether (x, z) is at the crypt's door in the graveyard.
pub fn at_entrance(x: f32, z: f32) -> bool {
    (x - CRYPT.entrance.x).hypot(z - CRYPT.entrance.z) < CRYPT.entrance.radius
}

/// Where someone entering room `slot` arrives.
pub fn arrival(slot: usize) -> (f32, f32) {
    let (cx, cz) = room_center(slot);
    (cx, cz + ARRIVAL_DZ)
}

/// Where the `i`th monster of a wave of `count` stands up: rows of five across the far end of the room.
pub fn spawn_spot(slot: usize, i: usize) -> (f32, f32) {
    let (cx, cz) = room_center(slot);
    let (row, col) = (i / 5, i % 5);
    (cx + (col as f32 - 2.0) * 3.0, cz + CRYPT.half_depth - 4.0 - row as f32 * 3.0)
}

/// Where the boss stands up, and its hoard lies once it falls.
pub fn boss_spot(slot: usize) -> (f32, f32) {
    let (cx, cz) = room_center(slot);
    (cx, cz + CRYPT.half_depth - 6.0)
}
