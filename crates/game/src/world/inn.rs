//! Inside the tavern: its doors, its peace, and the innkeeper's trade.

use fightworld_protocol::{EntityId, ItemId};

use super::fighter::Fighter;
use super::{SPAWN_PROTECTION_SECONDS, World};
use crate::combat::status::StatusKind;
use crate::crypt;
use crate::items::defs::{ItemDef, item};
use crate::tavern::{in_room, passage};

/// Takes a fighter standing in a doorway through it, dropping whatever it was in the middle of:
/// the tavern's doors, or the way out of a Crypt room. Coming out, it is protected for a moment, as
/// after a respawn. Returns whether it went through. The door into the Crypt is `World::run_crypt`'s.
pub(super) fn use_door(f: &mut Fighter) -> bool {
    let Some(door) = passage(f.x, f.z).or_else(|| crypt::exit_at(f.x, f.z)) else { return false };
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

    /// Buys one `item_id` from the innkeeper: only in the tavern, only what they sell, and only with
    /// the gold for it and the room to carry it.
    pub(super) fn buy(&mut self, id: EntityId, item_id: ItemId) {
        if !self.in_tavern(id) {
            return;
        }
        let Some(price) = item(item_id).and_then(ItemDef::price) else { return };
        let Some(pilot) = self.pilots.get_mut(&id) else { return };
        if pilot.inventory.gold < price {
            return;
        }
        let mut probe = pilot.inventory.clone();
        if probe.add(item_id, 1) > 0 {
            return;
        }
        probe.gold -= price;
        pilot.inventory = probe;
        self.dirty.insert(id);
    }

    /// Sells one of whatever is in bag slot `slot` to the innkeeper, for its value.
    pub(super) fn sell(&mut self, id: EntityId, slot: u8) {
        if !self.in_tavern(id) {
            return;
        }
        let Some(pilot) = self.pilots.get_mut(&id) else { return };
        let Some(sold) = pilot.inventory.take_one(usize::from(slot)) else { return };
        pilot.inventory.add_gold(item(sold).map_or(0, |def| def.value));
        self.dirty.insert(id);
    }
}
