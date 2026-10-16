//! Things on the ground and what players do with their belongings: pick up, wear, drop, drink.

use std::f32::consts::TAU;

use fightworld_protocol::{Body, EntityId, EquipSlot, Event, InventoryView, ItemId, ItemStack, PotionKind, Talent};

use super::World;
use crate::combat::defs::MAX_RESOURCE;
use crate::items::inventory::Inventory;
use crate::items::loot::{death_losses, monster_loot};
use crate::movement::TICK_DT;
use crate::talents;
use crate::tavern::in_room;

/// Seconds a drop lies before it crumbles away.
pub const DROP_SECONDS: f32 = 120.0;
/// How close a player must stand to pick something up.
pub const PICKUP_RANGE: f32 = 2.5;
/// Seconds between potions.
pub const POTION_COOLDOWN: f32 = 8.0;
/// Items fall this far from where their owner fell.
const SCATTER: f32 = 1.2;

/// Something lying on the ground: gold, or a stack of an item.
pub(super) struct GroundDrop {
    pub id: u32,
    pub x: f32,
    pub z: f32,
    pub gold: u32,
    pub stack: Option<ItemStack>,
    /// Seconds before it crumbles away.
    pub left: f32,
}

impl GroundDrop {
    fn event(&self) -> Event {
        Event::Dropped {
            id: self.id,
            x: self.x,
            z: self.z,
            gold: self.gold,
            item: self.stack.map(|s| s.item),
            count: self.stack.map_or(0, |s| s.count),
        }
    }
}

/// Whether changing from `before` to `after` gear would take away at least the health `hp` left.
fn would_kill(before: &Inventory, after: &Inventory, hp: f32) -> bool {
    hp + (after.bonus().health - before.bonus().health) < 1.0
}

/// What a player asks to do with their belongings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    PickUp,
    Equip(u8),
    Unequip(EquipSlot),
    Drop(u8),
    UsePotion(PotionKind),
    Buy(ItemId),
    Sell(u8),
    /// Sets a talent tier.
    ChooseTalent(u8, Talent),
}

impl World {
    fn put_on_ground(&mut self, x: f32, z: f32, gold: u32, stack: Option<ItemStack>) {
        let id = self.next_object_id;
        self.next_object_id += 1;
        let drop = GroundDrop { id, x, z, gold, stack, left: DROP_SECONDS };
        self.events.push(drop.event());
        self.drops.push(drop);
    }

    /// Gold where a body fell, items scattered around it.
    pub(super) fn scatter(&mut self, x: f32, z: f32, gold: u32, stacks: Vec<ItemStack>) {
        if gold > 0 {
            self.put_on_ground(x, z, gold, None);
        }
        for stack in stacks {
            let angle = self.rng.range(0.0, TAU);
            self.put_on_ground(x + angle.cos() * SCATTER, z + angle.sin() * SCATTER, 0, Some(stack));
        }
    }

    /// What a death leaves on the ground: a monster's loot, or a player's losses.
    pub(super) fn drop_loot(&mut self, victim: EntityId) {
        let Some(f) = self.fighters.get(&victim) else { return };
        let (x, z, level, body) = (f.x, f.z, f.level, f.body);
        if let Some(brain) = self.brains.get(&victim) {
            let loot = monster_loot(&mut self.rng, brain.def.loot, level);
            let stacks = loot.items.into_iter().map(|item| ItemStack { item, count: 1 }).collect();
            self.scatter(x, z, loot.gold, stacks);
            return;
        }
        let (Body::Player { appearance }, Some(pilot)) = (body, self.pilots.get_mut(&victim)) else { return };
        let held = (pilot.inventory.weapon, pilot.inventory.offhand);
        let bonus = pilot.inventory.bonus();
        let losses = death_losses(&mut self.rng, &mut pilot.inventory, appearance.class);
        if held != (pilot.inventory.weapon, pilot.inventory.offhand) {
            self.changed.insert(victim);
        }
        self.dirty.insert(victim);
        // Only when the gear's worth changed: stats are otherwise already right.
        if bonus != pilot.inventory.bonus() && self.refresh_stats(victim) {
            self.changed.insert(victim);
        }
        self.scatter(x, z, losses.gold, losses.items);
    }

    pub(super) fn step_drops(&mut self) {
        let events = &mut self.events;
        self.drops.retain_mut(|drop| {
            drop.left -= TICK_DT;
            let keep = drop.left > 0.0;
            if !keep {
                events.push(Event::DropGone { id: drop.id });
            }
            keep
        });
    }

    /// Carries out a player's order. Orders from the dead, or that make no sense, change nothing.
    pub fn order(&mut self, id: EntityId, order: Order) {
        let Some(f) = self.fighters.get(&id) else { return };
        let Body::Player { appearance } = f.body else { return };
        if !f.alive() {
            return;
        }
        let (x, z, hp, level) = (f.x, f.z, f.hp, f.level);
        let Some(pilot) = self.pilots.get_mut(&id) else { return };
        let held = (pilot.inventory.weapon, pilot.inventory.offhand);
        let class = appearance.class;
        let changed = match order {
            Order::PickUp => return self.pick_up(id, x, z),
            Order::Equip(slot) => {
                let slot = usize::from(slot);
                let mut probe = pilot.inventory.clone();
                // Gear that holds a hurt player up cannot be swapped for worse: the lost health is
                // never made up, and flooring at 1 hp would make toggling an endless heal.
                if !probe.equip(slot, class) || would_kill(&pilot.inventory, &probe, hp) {
                    return;
                }
                pilot.inventory = probe;
                true
            }
            // A character always holds a weapon; swapping one for another goes through Equip.
            Order::Unequip(EquipSlot::Weapon) => false,
            Order::Unequip(slot) => {
                let mut probe = pilot.inventory.clone();
                if !probe.unequip(slot) || would_kill(&pilot.inventory, &probe, hp) {
                    return;
                }
                pilot.inventory = probe;
                true
            }
            Order::Drop(slot) => match pilot.inventory.take(usize::from(slot)) {
                Some(stack) => {
                    self.put_on_ground(x, z, 0, Some(stack));
                    true
                }
                None => false,
            },
            Order::UsePotion(kind) => return self.drink(id, kind),
            Order::Buy(item) => return self.buy(id, item),
            Order::Sell(slot) => return self.sell(id, slot),
            Order::ChooseTalent(tier, talent) => {
                let tier = usize::from(tier);
                if !talents::may_choose(&pilot.talents, level, tier, in_room(x, z))
                    || pilot.talents[tier] == Some(talent)
                {
                    return;
                }
                pilot.talents[tier] = Some(talent);
                true
            }
        };
        if !changed {
            return;
        }
        self.dirty.insert(id);
        if let Some(pilot) = self.pilots.get(&id)
            && held != (pilot.inventory.weapon, pilot.inventory.offhand)
        {
            self.changed.insert(id);
        }
        if self.refresh_stats(id) {
            self.changed.insert(id);
        }
    }

    /// Takes the nearest drop within reach that fits: gold always does, an item if the bags take all of it.
    fn pick_up(&mut self, id: EntityId, x: f32, z: f32) {
        let Some(pilot) = self.pilots.get_mut(&id) else { return };
        let mut candidates: Vec<(f32, usize)> = self
            .drops
            .iter()
            .enumerate()
            .map(|(i, d)| ((d.x - x).hypot(d.z - z), i))
            .filter(|(distance, _)| *distance <= PICKUP_RANGE)
            .collect();
        candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, i) in candidates {
            let drop = &self.drops[i];
            if let Some(stack) = drop.stack {
                let mut probe = pilot.inventory.clone();
                if probe.add(stack.item, stack.count) > 0 {
                    continue;
                }
                pilot.inventory = probe;
            }
            pilot.inventory.add_gold(drop.gold);
            let gone = self.drops.swap_remove(i);
            self.events.push(Event::DropGone { id: gone.id });
            self.dirty.insert(id);
            return;
        }
    }

    fn drink(&mut self, id: EntityId, kind: PotionKind) {
        let (Some(f), Some(pilot)) = (self.fighters.get_mut(&id), self.pilots.get_mut(&id)) else { return };
        if pilot.potion_cooldown > 0.0 {
            return;
        }
        // A potion drunk at a full bar would be wasted: keep it, and start no cooldown.
        let full = match kind {
            PotionKind::Health => f.hp >= f.max_hp,
            PotionKind::Resource => f.resource >= MAX_RESOURCE,
        };
        if full {
            return;
        }
        let Some(amount) = pilot.inventory.take_potion(kind) else { return };
        match kind {
            PotionKind::Health => {
                let before = f.hp;
                f.hp = (f.hp + amount).min(f.max_hp);
                let healed = (f.hp - before).round();
                if healed >= 1.0 {
                    self.events.push(Event::Healed { target: id, amount: healed as u16, x: f.x, z: f.z });
                }
            }
            PotionKind::Resource => f.resource = (f.resource + amount).min(MAX_RESOURCE),
        }
        pilot.potion_cooldown = POTION_COOLDOWN;
        self.dirty.insert(id);
    }

    /// A `Dropped` for everything on the ground, for a client that just joined.
    pub fn drop_events(&self) -> Vec<Event> {
        self.drops.iter().map(GroundDrop::event).collect()
    }

    pub fn inventory(&self, id: EntityId) -> Option<InventoryView> {
        self.pilots.get(&id).map(|p| InventoryView { talents: p.talents.to_vec(), ..p.inventory.view() })
    }

    /// Players whose belongings changed since the last call, with what they hold now.
    pub fn drain_inventories(&mut self) -> Vec<(EntityId, InventoryView)> {
        std::mem::take(&mut self.dirty).into_iter().filter_map(|id| Some((id, self.inventory(id)?))).collect()
    }

    // --- Test and tooling support -------------------------------------------------------

    /// Puts items straight into a player's bags; returns how many did not fit.
    pub fn give(&mut self, id: EntityId, item: ItemId, count: u8) -> u8 {
        let Some(pilot) = self.pilots.get_mut(&id) else { return count };
        self.dirty.insert(id);
        pilot.inventory.add(item, count)
    }

    pub fn give_gold(&mut self, id: EntityId, gold: u32) {
        if let Some(pilot) = self.pilots.get_mut(&id) {
            pilot.inventory.add_gold(gold);
            self.dirty.insert(id);
        }
    }
}
