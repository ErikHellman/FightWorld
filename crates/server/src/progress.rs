//! Saved progress names items by key; the game counts them by id. This converts between the two
//! and repairs saves that no longer fit the game.

use fightworld_game::items::defs::{find, item, starter_weapon};
use fightworld_game::items::inventory::Inventory;
use fightworld_game::progress::LEVEL_CAP;
use fightworld_game::talents::{self, Talents};
use fightworld_game::world::Progress;
use fightworld_protocol::{ClassId, EquipSlot, INVENTORY_SLOTS, ItemId, ItemStack};

use crate::store::{StoredItems, StoredProgress};

/// The game's view of a save. Unknown items and empty stacks are dropped, stacks are cut to size,
/// gear the class cannot wear goes into the bags if there is room, and a character without a
/// weapon gets the starter.
pub fn to_game(stored: &StoredProgress, class: ClassId) -> Progress {
    let mut inventory = match &stored.items {
        None => Inventory::starter(class),
        Some(items) => {
            let mut inventory = Inventory::empty();
            for (slot, entry) in items.slots.iter().take(INVENTORY_SLOTS).enumerate() {
                let Some((key, count)) = entry else { continue };
                let (Some(id), true) = (find(key), *count > 0) else { continue };
                let max = item(id).map_or(1, |d| d.max_stack());
                inventory.slots[slot] = Some(ItemStack { item: id, count: (*count).min(max) });
            }
            for (slot, key) in [
                (EquipSlot::Weapon, &items.weapon),
                (EquipSlot::OffHand, &items.offhand),
                (EquipSlot::Trinket, &items.trinket),
            ] {
                let Some(key) = key.as_deref() else { continue };
                let Some(id) = find(key) else { continue };
                let fits = item(id).is_some_and(|d| d.slot() == Some(slot) && d.wearable_by(class));
                if fits {
                    *inventory.equipped_mut(slot) = Some(id);
                } else {
                    // It cannot be worn, so it goes into the bags; with the bags full it is lost.
                    if inventory.add(id, 1) > 0 {
                        tracing::warn!("dropping {key:?}: it cannot be worn by {class:?} and the bags are full");
                    }
                }
            }
            if inventory.weapon.is_none() {
                inventory.weapon = Some(starter_weapon(class));
            }
            inventory
        }
    };
    inventory.gold = stored.gold;
    let mut talents: Talents = [None; 2];
    if let Some(items) = &stored.items {
        for (slot, saved) in talents.iter_mut().zip(&items.talents) {
            *slot = saved.as_deref().and_then(talents::from_key);
        }
    }
    Progress { level: stored.level.clamp(1, LEVEL_CAP), xp: stored.xp, kills: stored.kills, inventory, talents }
}

fn key(id: ItemId) -> Option<String> {
    item(id).map(|d| d.key.to_string())
}

pub fn from_game(progress: &Progress) -> StoredProgress {
    let inventory = &progress.inventory;
    StoredProgress {
        level: progress.level,
        xp: progress.xp,
        gold: inventory.gold,
        kills: progress.kills,
        items: Some(StoredItems {
            slots: inventory.slots.iter().map(|s| s.and_then(|s| Some((key(s.item)?, s.count)))).collect(),
            weapon: inventory.weapon.and_then(key),
            offhand: inventory.offhand.and_then(key),
            trinket: inventory.trinket.and_then(key),
            talents: progress.talents.iter().map(|t| t.map(|t| talents::key(t).to_string())).collect(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use fightworld_game::items::defs::{find, starter_offhand, starter_weapon};
    use fightworld_game::items::inventory::Inventory;
    use fightworld_protocol::{ClassId, ItemStack};

    use super::*;

    fn id(key: &str) -> u16 {
        find(key).unwrap()
    }

    #[test]
    fn progress_survives_a_round_trip() {
        let mut inventory = Inventory::starter(ClassId::Ranger);
        inventory.gold = 99;
        inventory.add(id("gem"), 3);
        inventory.add(id("health_potion"), 2);
        inventory.weapon = Some(id("longbow"));
        inventory.trinket = Some(id("golden_key"));
        let talents = [Some(fightworld_protocol::Talent::Vigor), None];
        let progress = Progress { level: 12, xp: 345, kills: 6, inventory, talents };
        assert_eq!(to_game(&from_game(&progress), ClassId::Ranger), progress);
    }

    #[test]
    fn a_character_never_saved_gets_the_starter_kit() {
        let stored = StoredProgress { gold: 15, ..StoredProgress::fresh() };
        let progress = to_game(&stored, ClassId::Druid);
        assert_eq!(progress.level, 1);
        assert_eq!(progress.inventory.weapon, Some(starter_weapon(ClassId::Druid)));
        assert_eq!(progress.inventory.offhand, Some(starter_offhand(ClassId::Druid)));
        assert_eq!(progress.inventory.gold, 15);
    }

    #[test]
    fn stored_progress_is_repaired_on_load() {
        let mut slots: Vec<Option<(String, u8)>> =
            vec![Some(("no_such_item".into(), 1)), Some(("health_potion".into(), 9)), Some(("gem".into(), 0))];
        slots.extend((0..20).map(|_| Some(("copper_bar".into(), 1))));
        let stored = StoredProgress {
            level: 99,
            xp: 5,
            gold: 1,
            kills: 0,
            items: Some(StoredItems {
                slots,
                weapon: Some("oak_staff".into()),
                offhand: Some("health_potion".into()),
                trinket: Some("no_such_trinket".into()),
                talents: vec![Some("might".into()), Some("luck".into()), Some("focus".into())],
            }),
        };
        let progress = to_game(&stored, ClassId::Knight);
        let bags = &progress.inventory.slots;
        assert_eq!(progress.level, 30);
        assert_eq!(progress.talents, [Some(fightworld_protocol::Talent::Might), None], "unknown talents are dropped");
        assert_eq!(bags.len(), 16, "only 16 slots are read");
        assert_eq!(bags[1], Some(ItemStack { item: id("health_potion"), count: 5 }), "stacks are cut to size");
        // The unknown item and the empty stack left slots 0 and 2 free; what could not be worn went there.
        assert_eq!(
            bags[0],
            Some(ItemStack { item: id("oak_staff"), count: 1 }),
            "a mage's staff is not a knight's weapon"
        );
        assert_eq!(bags[2], Some(ItemStack { item: id("health_potion"), count: 1 }), "nor is a potion an off-hand");
        assert_eq!(progress.inventory.weapon, Some(starter_weapon(ClassId::Knight)), "a missing weapon is replaced");
        assert_eq!((progress.inventory.offhand, progress.inventory.trinket), (None, None), "unknown items are dropped");
    }

    #[test]
    fn gear_that_cannot_be_worn_is_dropped_when_the_bags_are_full() {
        let slots = (0..INVENTORY_SLOTS).map(|_| Some(("copper_bar".to_string(), 1))).collect();
        let stored = StoredProgress {
            items: Some(StoredItems {
                slots,
                weapon: Some("oak_staff".into()),
                offhand: None,
                trinket: None,
                talents: Vec::new(),
            }),
            ..StoredProgress::fresh()
        };
        let progress = to_game(&stored, ClassId::Knight);
        let bags = &progress.inventory.slots;
        assert!(
            bags.iter().all(|slot| *slot == Some(ItemStack { item: id("copper_bar"), count: 1 })),
            "bags are unchanged"
        );
        assert_eq!(progress.inventory.count(id("oak_staff")), 0, "the staff has nowhere to go");
        assert_eq!(progress.inventory.weapon, Some(starter_weapon(ClassId::Knight)));
    }
}
