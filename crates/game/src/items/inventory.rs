use fightworld_protocol::{ClassId, EquipSlot, INVENTORY_SLOTS, InventoryView, ItemId, ItemStack, PotionKind};

use super::defs::{Bonus, ItemKind, item, starter_offhand, starter_weapon};

/// A character's bags, gold and worn gear.
#[derive(Debug, Clone, PartialEq)]
pub struct Inventory {
    pub gold: u32,
    pub slots: [Option<ItemStack>; INVENTORY_SLOTS],
    pub weapon: Option<ItemId>,
    pub offhand: Option<ItemId>,
    pub trinket: Option<ItemId>,
}

impl Inventory {
    pub fn empty() -> Self {
        Self { gold: 0, slots: [None; INVENTORY_SLOTS], weapon: None, offhand: None, trinket: None }
    }

    /// What a new character of `class` starts with: its common weapon and off-hand, worn.
    pub fn starter(class: ClassId) -> Self {
        Self { weapon: Some(starter_weapon(class)), offhand: Some(starter_offhand(class)), ..Self::empty() }
    }

    /// Puts up to `count` of `item` into the bags, topping up stacks before using empty slots.
    /// Returns how many did not fit; an unknown item does not fit at all.
    pub fn add(&mut self, item_id: ItemId, count: u8) -> u8 {
        let Some(def) = item(item_id) else { return count };
        let max = def.max_stack();
        let mut left = count;
        for stack in self.slots.iter_mut().flatten().filter(|s| s.item == item_id) {
            let room = max.saturating_sub(stack.count).min(left);
            stack.count += room;
            left -= room;
        }
        for slot in self.slots.iter_mut().filter(|s| s.is_none()) {
            if left == 0 {
                break;
            }
            let put = left.min(max);
            *slot = Some(ItemStack { item: item_id, count: put });
            left -= put;
        }
        left
    }

    /// Takes the whole stack out of a bag slot.
    pub fn take(&mut self, slot: usize) -> Option<ItemStack> {
        self.slots.get_mut(slot)?.take()
    }

    /// Takes one item out of a bag slot.
    pub fn take_one(&mut self, slot: usize) -> Option<ItemId> {
        let held = self.slots.get_mut(slot)?;
        let stack = held.as_mut()?;
        let item = stack.item;
        stack.count -= 1;
        if stack.count == 0 {
            *held = None;
        }
        Some(item)
    }

    pub fn add_gold(&mut self, amount: u32) {
        self.gold = self.gold.saturating_add(amount);
    }

    pub fn equipped(&self, slot: EquipSlot) -> Option<ItemId> {
        match slot {
            EquipSlot::Weapon => self.weapon,
            EquipSlot::OffHand => self.offhand,
            EquipSlot::Trinket => self.trinket,
        }
    }

    pub fn equipped_mut(&mut self, slot: EquipSlot) -> &mut Option<ItemId> {
        match slot {
            EquipSlot::Weapon => &mut self.weapon,
            EquipSlot::OffHand => &mut self.offhand,
            EquipSlot::Trinket => &mut self.trinket,
        }
    }

    /// Wears the gear in bag slot `slot` if `class` may, putting what was worn there in its place.
    /// Returns whether anything changed.
    pub fn equip(&mut self, slot: usize, class: ClassId) -> bool {
        let Some(stack) = self.slots.get(slot).copied().flatten() else { return false };
        let Some(def) = item(stack.item) else { return false };
        let (Some(worn_slot), true) = (def.slot(), def.wearable_by(class)) else { return false };
        let old = self.equipped_mut(worn_slot).replace(stack.item);
        self.slots[slot] = old.map(|id| ItemStack { item: id, count: 1 });
        true
    }

    /// Moves worn gear into the first free bag slot. Returns whether anything changed.
    pub fn unequip(&mut self, slot: EquipSlot) -> bool {
        let Some(free) = self.slots.iter().position(Option::is_none) else { return false };
        let Some(id) = self.equipped_mut(slot).take() else { return false };
        self.slots[free] = Some(ItemStack { item: id, count: 1 });
        true
    }

    /// Takes one potion of `kind` from the first stack holding one and returns what it restores.
    pub fn take_potion(&mut self, kind: PotionKind) -> Option<f32> {
        let (slot, amount) = self.slots.iter().enumerate().find_map(|(i, s)| {
            let def = item(s.as_ref()?.item)?;
            match def.kind {
                ItemKind::Potion { kind: k, amount } if k == kind => Some((i, amount)),
                _ => None,
            }
        })?;
        let stack = self.slots[slot].as_mut()?;
        stack.count -= 1;
        if stack.count == 0 {
            self.slots[slot] = None;
        }
        Some(amount)
    }

    /// What everything worn adds up to.
    pub fn bonus(&self) -> Bonus {
        [self.weapon, self.offhand, self.trinket]
            .into_iter()
            .flatten()
            .filter_map(item)
            .fold(Bonus::default(), |sum, def| sum.plus(def.bonus()))
    }

    /// How many of `item` the bags hold.
    pub fn count(&self, item_id: ItemId) -> u32 {
        self.slots.iter().flatten().filter(|s| s.item == item_id).map(|s| u32::from(s.count)).sum()
    }

    pub fn view(&self) -> InventoryView {
        InventoryView {
            gold: self.gold,
            slots: self.slots.to_vec(),
            weapon: self.weapon,
            offhand: self.offhand,
            trinket: self.trinket,
            talents: Vec::new(),
        }
    }
}
