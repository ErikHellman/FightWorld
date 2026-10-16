use fightworld_protocol::{ClassId, EquipSlot, INVENTORY_SLOTS, ItemId, ItemStack, PotionKind, Rarity};

use super::defs::{ITEMS, ItemDef, ItemKind, LEGENDARY_CHANCE, gear, starter_weapon};
use super::inventory::Inventory;
use crate::monsters::defs::LootTier;
use crate::rng::Rng;

/// What a slain monster leaves.
#[derive(Debug, Clone, PartialEq)]
pub struct Loot {
    pub gold: u32,
    pub items: Vec<ItemId>,
}

/// Gold and item rolls by tier: (gold per level, low and high), item rolls, chance per roll.
fn tier_odds(tier: LootTier) -> ((f32, f32), u32, f32) {
    match tier {
        LootTier::Common => ((1.0, 3.0), 1, 0.25),
        LootTier::Elite => ((3.0, 6.0), 2, 0.6),
        LootTier::Boss => ((10.0, 20.0), 4, 1.0),
    }
}

/// The gold a monster of `tier` and `level` drops on average.
pub fn mean_gold(tier: LootTier, level: u32) -> f32 {
    let ((low, high), _, _) = tier_odds(tier);
    (low + high) / 2.0 * level.max(1) as f32
}

pub fn monster_loot(rng: &mut Rng, tier: LootTier, level: u32) -> Loot {
    let ((low, high), rolls, chance) = tier_odds(tier);
    let gold = (rng.range(low, high) * level.max(1) as f32).round() as u32;
    let boss = tier == LootTier::Boss;
    let mut items = Vec::new();
    for _ in 0..rolls {
        if rng.unit() < chance {
            items.push(roll_item(rng, level, boss));
        }
    }
    Loot { gold, items }
}

/// A rarity for gear and valuables: epics only from level 11 up, and bosses drop better.
fn rarity(rng: &mut Rng, level: u32, boss: bool) -> Rarity {
    let level = level as f32;
    let epic = ((level - 10.0) * 0.04).clamp(0.0, 0.4) + if boss { 0.25 } else { 0.0 };
    let rare = (0.15 + level * 0.03).clamp(0.0, 0.6);
    let roll = rng.unit();
    if roll < epic {
        Rarity::Epic
    } else if roll < epic + rare {
        Rarity::Rare
    } else {
        Rarity::Common
    }
}

/// A uniformly chosen item among those that satisfy `wanted`. The table always has one.
fn pick(rng: &mut Rng, wanted: impl Fn(&ItemDef) -> bool) -> ItemId {
    let matching: Vec<usize> = ITEMS.iter().enumerate().filter(|(_, d)| wanted(d)).map(|(i, _)| i).collect();
    matching[rng.pick(matching.len())] as ItemId
}

/// One item fit for a monster of `level`: potions most often, then valuables, class gear and trinkets.
/// Bosses alone sometimes drop a legendary: a class weapon or the Golem Heart.
pub fn roll_item(rng: &mut Rng, level: u32, boss: bool) -> ItemId {
    if boss && rng.unit() < LEGENDARY_CHANCE {
        return pick(rng, |d| d.rarity == Rarity::Legendary);
    }
    let roll = rng.unit();
    if roll < 0.45 {
        let kind = if rng.unit() < 0.5 { PotionKind::Health } else { PotionKind::Resource };
        // Small, regular, large and huge potions by level.
        let size = match level {
            0..=4 => 0,
            5..=9 => 1,
            10..=17 => 2,
            _ => 3,
        };
        let sizes: Vec<usize> = ITEMS
            .iter()
            .enumerate()
            .filter(|(_, d)| matches!(d.kind, ItemKind::Potion { kind: k, .. } if k == kind))
            .map(|(i, _)| i)
            .collect();
        sizes[size] as ItemId
    } else if roll < 0.70 {
        let rarity = rarity(rng, level, boss);
        pick(rng, |d| d.kind == ItemKind::Valuable && d.rarity == rarity)
    } else if roll < 0.95 {
        let class = ClassId::ALL[rng.pick(ClassId::ALL.len())];
        let slot = if rng.unit() < 0.5 { EquipSlot::Weapon } else { EquipSlot::OffHand };
        gear(class, slot, rarity(rng, level, boss)).expect("every class has gear of every rarity")
    } else {
        let rarity = rarity(rng, level, boss);
        pick(rng, |d| d.rarity == rarity && d.slot() == Some(EquipSlot::Trinket))
    }
}

/// What a dying player leaves behind.
#[derive(Debug, Clone, PartialEq)]
pub struct Losses {
    pub gold: u32,
    pub items: Vec<ItemStack>,
}

/// Takes a dying player's losses out of `inventory`: half the gold, half the filled bag slots
/// (rounded up, at random) and one or two worn items (at random, never the class starter weapon).
/// A lost weapon is replaced by the starter.
pub fn death_losses(rng: &mut Rng, inventory: &mut Inventory, class: ClassId) -> Losses {
    let gold = inventory.gold / 2;
    inventory.gold -= gold;
    let mut items = Vec::new();

    let mut filled: Vec<usize> = (0..INVENTORY_SLOTS).filter(|&s| inventory.slots[s].is_some()).collect();
    for _ in 0..filled.len().div_ceil(2) {
        let slot = filled.swap_remove(rng.pick(filled.len()));
        items.extend(inventory.take(slot));
    }

    let starter = starter_weapon(class);
    let mut worn: Vec<EquipSlot> = [EquipSlot::Weapon, EquipSlot::OffHand, EquipSlot::Trinket]
        .into_iter()
        .filter(|&slot| inventory.equipped(slot).is_some_and(|id| id != starter))
        .collect();
    let lose = (1 + rng.pick(2)).min(worn.len());
    for _ in 0..lose {
        let slot = worn.swap_remove(rng.pick(worn.len()));
        if let Some(id) = inventory.equipped_mut(slot).take() {
            items.push(ItemStack { item: id, count: 1 });
        }
    }
    if inventory.weapon.is_none() {
        inventory.weapon = Some(starter);
    }
    Losses { gold, items }
}
