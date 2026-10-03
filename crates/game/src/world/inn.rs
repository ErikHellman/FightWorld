//! Inside the tavern: its doors, its peace, and the innkeeper's trade.

use fightworld_protocol::EntityId;

use super::fighter::Fighter;
use super::{SPAWN_PROTECTION_SECONDS, World};
use crate::combat::status::StatusKind;
use crate::tavern::{in_room, passage};

/// Takes a fighter standing in a doorway through it, dropping whatever it was in the middle of.
/// Coming out, it is protected for a moment, as after a respawn. Returns whether it went through.
pub(super) fn use_door(f: &mut Fighter) -> bool {
    let Some(door) = passage(f.x, f.z) else { return false };
    (f.x, f.z, f.facing) = (door.to_x, door.to_z, door.to_facing);
    f.interrupt();
    if !in_room(f.x, f.z) {
        f.statuses.add(StatusKind::Invulnerable, SPAWN_PROTECTION_SECONDS);
    }
    true
}

impl World {
    /// Whether a player is in the tavern, where nobody fights.
    pub fn in_tavern(&self, id: EntityId) -> bool {
        self.pilots.contains_key(&id) && self.fighters.get(&id).is_some_and(|f| in_room(f.x, f.z))
    }
}
