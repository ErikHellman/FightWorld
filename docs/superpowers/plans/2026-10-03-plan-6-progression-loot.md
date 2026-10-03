# FightWorld Plan 6: Progression and Loot — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Fighting pays: characters start at level 1 and level up to 30 on XP shared among everyone who hurt the victim; monsters drop gold, potions, valuables and class gear that anyone can pick up for two minutes; players carry 16 slots, wear a weapon, an off-hand and a trinket, drink potions on 1 and 2, and lose half their gold, half their bags and one or two worn items when they die. Disconnecting leaves the character standing, vulnerable, for 10 seconds; coming back resumes it, staying away or signing out kills it. Everything a character earns is saved.

**Architecture:** Items are data (`crates/game/src/items/defs.rs`) with stable keys for saves; an `Inventory` (`items/inventory.rs`) and loot rolls (`items/loot.rs`) are pure and tested on their own. The world gains three focused files: `world/progression.rs` (damage log, XP shares, levels, stats from level and gear), `world/drops.rs` (ground drops, player orders, potions, death losses) and `world/leaving.rs` (joining with saved progress, the disconnect grace, forfeiting, departures). The server loads and saves progress through the store (a migration adds level, XP, gold, kills and an inventory JSON column), saves on death, every 60 seconds, on departure and on shutdown through a single saver task, and lets a reconnecting account take over its still-standing character. The client learns the item catalogue from `Welcome`, gets its own inventory whenever it changes, draws worn gear, ground drops, an XP bar, potions and an inventory panel.

**Tech Stack:** unchanged.

**Spec:** `docs/superpowers/specs/2026-10-03-fightworld-design.md` (sections "Experience", "Loot, inventory, economy", "Death", "Leaving rules", "Sign-in and persistence", "Characters" → controls, "HUD and screens")

## Scope notes

- The tavern (Plan 7) brings the shop, selling, the safe "Leave game" and the save on safe exit. Item values exist now so the shop can use them.
- Kill feed, leaderboard, minimap and chat stay in Plan 8. `kills` (players a character has slain) is tracked and saved now for the leaderboard.
- Health and damage grow with level: +6% health and +4% damage per level above 1. Common gear is the baseline and adds nothing; Rare and Epic gear add damage (weapons), health and resource regeneration (off-hands) or a mix (trinkets).
- Death losses: half the gold (rounded down), half the filled bag slots rounded up (chosen at random), and one or two worn items chosen at random — never the class starter weapon, and a lost weapon is replaced by the starter.
- XP: `share = base(victim) × (own damage ÷ total player damage) × clamp(1 + 0.2 × (victim level − own level), 0, 2)`, with `base = 30 × level` for players and `10 × level × (1, 3 or 12 for common, elite and boss monsters)`. Damage from monsters and from nowhere does not count toward "total player damage". The log of who hurt a fighter is forgotten 30 seconds after it was last hurt.
- Deliberately signing out while in the world counts as quitting: the character dies with normal death drops. Re-rolling the character replaces it without drops (the old one is gone). A second window taking over is a reconnect, not a death.
- Loot falls as separate drops (coin piles and the items themselves); the Dungeon Pack chests are not used.
- Positions are not saved; every session starts in the village. The spec's `dead` column is not needed: a character that died while away has already paid its losses and simply starts afresh.
- One rare race is accepted: a periodic save in flight at the very moment a player re-rolls under the same name can carry the old character's progress over. Saves are matched on account and name, so a re-roll with a new name is safe.

## Global Constraints

- All earlier Global Constraints still hold (the client never decides a hit, damage, death, cooldown, pickup or loot; `World` stays deterministic with its own `Rng`; events are reliable, snapshots droppable).
- Item numbers live only in `crates/game/src/items/defs.rs`; loot odds only in `crates/game/src/items/loot.rs`; levelling numbers only in `crates/game/src/progress.rs`.
- Saved items are stored by `ItemDef::key`, never by index. A key is never renamed or reused; unknown keys in a save are dropped on load.
- Inventory: 16 slots, potions and valuables stack to 5, gear does not stack; gold is separate. Equipment slots: weapon, off-hand, trinket; only class items can be worn (trinkets by anyone).
- World drops last 2 minutes and are free for all. XP to next level: `100 × level^1.5`; level cap 30.
- Disconnect grace: 10 seconds in production (`LINGER_SECONDS`); the server's test configuration shortens it.
- SQL stays runtime-checked `sqlx::query`; the inventory is bound as text and cast to `jsonb` (no new sqlx features).
- Store behaviour is specified once in `crates/server/tests/store.rs` and runs against memory always and PostgreSQL when `TEST_DATABASE_URL` is set.

## Review Focus

1. A player dies while disconnected (killed during the grace, or forfeited at its end): the losses are applied exactly once, the character is saved with them, and the next session starts alive in the village (Task 5, `a_character_killed_while_away_pays_once`; Task 7, `signing_out_in_the_world_costs_the_death_drops`).
2. A full bag: picking up an item that does not fit leaves it on the ground; unequipping into a full bag is refused; death with a full bag still drops correctly (Task 4, `a_full_bag_leaves_items_on_the_ground`, `unequipping_needs_room`).
3. A save that no longer matches the game: unknown item keys, gear of another class in a worn slot, counts above the stack size, a missing weapon, an out-of-range level — the character still loads, wearing what it may and carrying what fits (Task 6, `stored_progress_is_repaired_on_load`).
4. Two connections for one account: the newer one takes over the same character, the older one is told why, and its closing does not start the grace or kill anyone (Task 7, `a_second_connection_takes_over_the_same_character`).
5. Orders from a dead player, an out-of-range slot number, or equipping something unwearable: nothing changes and nothing breaks (Task 4, `orders_that_make_no_sense_change_nothing`).

## File structure

| Path | Responsibility |
|---|---|
| `crates/protocol/src/lib.rs` | Items, inventory view, commands, drop and level-up events, `Changed`, `Inventory` |
| `crates/game/src/items/defs.rs` | The item table, lookups, the catalogue, starter gear |
| `crates/game/src/items/inventory.rs` | Bags, gold and worn gear |
| `crates/game/src/items/loot.rs` | Monster loot and death losses |
| `crates/game/src/progress.rs` | XP curve and shares, level stat factors |
| `crates/game/src/world/progression.rs` | Damage log, XP awards, level-ups, stats from level and gear, kills |
| `crates/game/src/world/drops.rs` | Ground drops, orders (pick up, equip, unequip, drop, drink), death losses |
| `crates/game/src/world/leaving.rs` | `Progress`, joining with it, disconnect grace, forfeit, departures |
| `crates/server/migrations/0003_progress.sql` | Progress columns |
| `crates/server/src/store.rs` | Loading and saving progress |
| `crates/server/src/progress.rs` | Stored progress ↔ game progress by item key |
| `crates/server/src/saver.rs` | The task that writes saves in order |
| `crates/server/src/game_loop.rs` | Takeover and grace, orders, inventory and change messages, save cadence |
| `client/src/render/drops.ts` | Ground drops |
| `client/src/ui/inventory.ts` | The inventory panel |
| `client/src/ui/hud.ts` | XP bar, level, gold, potions, locked skills |

---
### Task 1: Protocol — items, inventory, orders, progression

**Files:**
- Modify: `crates/protocol/src/lib.rs`, `crates/game/src/world/mod.rs`, `crates/game/src/world/fighter.rs`, `crates/server/src/game_loop.rs`, `crates/server/src/ws.rs`
- Generated: `client/src/protocol/*.ts`

**Interfaces:**
- Produces:
  - `type ItemId = u16`; `INVENTORY_SLOTS: usize = 16`
  - `EquipSlot::{Weapon, OffHand, Trinket}`, `Rarity::{Common, Rare, Epic}` (`Ord`), `PotionKind::{Health, Resource}` (all `Copy`)
  - `ItemInfo { id, name, model, rarity, slot: Option<EquipSlot>, class: Option<ClassId>, potion: Option<PotionKind>, max_stack: u8, value: u32, effect: String }`
  - `ItemStack { item: ItemId, count: u8 }` (`Copy`); `InventoryView { gold: u32, slots: Vec<Option<ItemStack>>, weapon, offhand, trinket: Option<ItemId> }`
  - `ClientMsg::{PickUp, Equip { slot: u8 }, Unequip { slot: EquipSlot }, DropItem { slot: u8 }, UsePotion { kind: PotionKind }}` beside `Input`
  - `SkillInfo { …, unlock_level: u32 }`; `SelfState { …, level: u32, xp: u32, xp_next: u32, potion_cooldown: f32 }`; `EntityInfo { …, weapon: Option<ItemId>, offhand: Option<ItemId> }`
  - `Event::{LevelUp { id, level: u32 }, Dropped { id: u32, x, z, gold: u32, item: Option<ItemId>, count: u8 }, DropGone { id: u32 }}`
  - `ServerMsg::Welcome { …, items: Vec<ItemInfo> }`, `ServerMsg::Changed { info: EntityInfo }`, `ServerMsg::Inventory { inventory: InventoryView }`

- [ ] **Step 1: Write the failing tests**

Add inside `mod tests` in `crates/protocol/src/lib.rs`:

```rust
    #[test]
    fn inventory_and_catalogue_round_trip() {
        let sword = ItemInfo {
            id: 3,
            name: "Knight's Blade".into(),
            model: "sword_A".into(),
            rarity: Rarity::Rare,
            slot: Some(EquipSlot::Weapon),
            class: Some(ClassId::Knight),
            potion: None,
            max_stack: 1,
            value: 40,
            effect: "+15% damage".into(),
        };
        let mut slots = vec![None; INVENTORY_SLOTS];
        slots[2] = Some(ItemStack { item: 50, count: 4 });
        let inventory = InventoryView { gold: 1234, slots, weapon: Some(3), offhand: None, trinket: Some(44) };
        for msg in [
            ServerMsg::Inventory { inventory },
            ServerMsg::Welcome {
                your_id: 1,
                tick_rate: 20,
                player_speed: 7.0,
                max_resource: 100.0,
                kit: vec![SkillInfo { name: "Slash".into(), cost: 0.0, cooldown: 0.7, unlock_level: 1 }],
                items: vec![sword],
            },
        ] {
            assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
        }
    }

    #[test]
    fn orders_round_trip_and_are_named_like_the_enum() {
        for msg in [
            ClientMsg::PickUp,
            ClientMsg::Equip { slot: 3 },
            ClientMsg::Unequip { slot: EquipSlot::OffHand },
            ClientMsg::DropItem { slot: 15 },
            ClientMsg::UsePotion { kind: PotionKind::Health },
        ] {
            assert_eq!(decode::<ClientMsg>(&encode(&msg)).unwrap(), msg);
        }
        assert!(String::from_utf8_lossy(&encode(&ClientMsg::PickUp)).contains("PickUp"));
    }

    #[test]
    fn drops_level_ups_and_changes_round_trip() {
        let info = EntityInfo {
            id: 5,
            name: "Ada".into(),
            body: Body::Player {
                appearance: Appearance { class: ClassId::Mage, color_scheme: 0, show_headgear: true, show_back: true },
            },
            level: 7,
            max_hp: 120,
            weapon: Some(30),
            offhand: None,
        };
        for msg in [
            ServerMsg::Events {
                events: vec![
                    Event::LevelUp { id: 5, level: 7 },
                    Event::Dropped { id: 9, x: 1.0, z: 2.0, gold: 37, item: None, count: 0 },
                    Event::Dropped { id: 10, x: 1.5, z: 2.0, gold: 0, item: Some(12), count: 2 },
                    Event::DropGone { id: 9 },
                ],
            },
            ServerMsg::Changed { info },
        ] {
            assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
        }
    }
```

Run: `cargo test -p fightworld-protocol`
Expected: compile errors (`ItemInfo`, `InventoryView`, `EquipSlot` … not found).

- [ ] **Step 2: Implement the protocol**

In `crates/protocol/src/lib.rs`, after `Body`, add:

```rust
/// Index of an item in the catalogue sent in `Welcome`.
pub type ItemId = u16;

/// Bag slots a character has.
pub const INVENTORY_SLOTS: usize = 16;

/// Where an item is worn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum EquipSlot {
    Weapon,
    OffHand,
    Trinket,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Rarity {
    Common,
    Rare,
    Epic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum PotionKind {
    Health,
    Resource,
}

/// One entry of the item catalogue; `id` is its index there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ItemInfo {
    pub id: ItemId,
    pub name: String,
    /// Asset manifest model, drawn in hand and on the ground.
    pub model: String,
    pub rarity: Rarity,
    /// Where it is worn; `None` for potions and valuables.
    pub slot: Option<EquipSlot>,
    /// The only class that may wear it; `None` when anyone may (trinkets) or nobody wears it.
    pub class: Option<ClassId>,
    pub potion: Option<PotionKind>,
    pub max_stack: u8,
    /// Gold an innkeeper pays for one.
    pub value: u32,
    /// What it does, in a few words: "+15% damage", "Restores 50 health".
    pub effect: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ItemStack {
    pub item: ItemId,
    pub count: u8,
}

/// What a player carries. Sent only to them, whole, whenever it changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct InventoryView {
    pub gold: u32,
    /// Always `INVENTORY_SLOTS` long; `None` is an empty slot.
    pub slots: Vec<Option<ItemStack>>,
    pub weapon: Option<ItemId>,
    pub offhand: Option<ItemId>,
    pub trinket: Option<ItemId>,
}
```

Extend the existing types:

- `SkillInfo`: add `/// The level at which it can be used.` `pub unlock_level: u32,`.
- `SelfState`: add
  ```rust
      pub level: u32,
      /// XP earned toward the next level.
      pub xp: u32,
      /// XP the next level needs.
      pub xp_next: u32,
      /// Seconds before another potion may be drunk.
      pub potion_cooldown: f32,
  ```
- `EntityInfo`: add `/// What it holds; monsters hold nothing the catalogue knows.` `pub weapon: Option<ItemId>,` and `pub offhand: Option<ItemId>,`.
- `Event`: add
  ```rust
      LevelUp {
          id: EntityId,
          level: u32,
      },
      /// Something lies on the ground: `gold` coins, or `count` of `item`.
      Dropped {
          id: u32,
          x: f32,
          z: f32,
          gold: u32,
          item: Option<ItemId>,
          count: u8,
      },
      /// It was picked up or crumbled away.
      DropGone {
          id: u32,
      },
  ```
- `ClientMsg`:
  ```rust
  pub enum ClientMsg {
      Input { seq: u32, move_x: f32, move_z: f32, aim_x: f32, aim_z: f32, action: Action },
      /// Picks up the nearest thing on the ground within reach.
      PickUp,
      /// Wears what is in a bag slot, putting what was worn there in its place.
      Equip { slot: u8 },
      /// Moves worn gear into a free bag slot.
      Unequip { slot: EquipSlot },
      /// Drops a whole bag slot on the ground.
      DropItem { slot: u8 },
      UsePotion { kind: PotionKind },
  }
  ```
- `ServerMsg`: `Welcome` gains `items: Vec<ItemInfo>` after `kit`; add
  ```rust
      /// An entity's level or held gear changed.
      Changed { info: EntityInfo },
      Inventory { inventory: InventoryView },
  ```

Update the existing protocol tests that build these types: `SelfState` literals gain `level: 1, xp: 0, xp_next: 100, potion_cooldown: 0.0`.

- [ ] **Step 3: Keep the rest compiling (real values arrive in Tasks 3–7)**

- `crates/game/src/world/fighter.rs`, `Fighter::info`: add `weapon: None, offhand: None`.
- `crates/game/src/world/mod.rs`:
  - `self_state` returns `SelfState { resource: f.resource, cooldowns: f.cooldowns, speed_factor: f.speed_factor(), level: f.level, xp: 0, xp_next: 0, potion_cooldown: 0.0 }`.
  - `kit_info` fills `unlock_level`: attack and dodge `1`, skill `i` `SKILL_UNLOCK_LEVELS[i]` (import it from `combat::defs`):
    ```rust
        pub fn kit_info(class: ClassId) -> Vec<SkillInfo> {
            let kit = kit(class);
            let unlocks = [1, SKILL_UNLOCK_LEVELS[0], SKILL_UNLOCK_LEVELS[1], SKILL_UNLOCK_LEVELS[2], 1];
            [&kit.attack, &kit.skills[0], &kit.skills[1], &kit.skills[2], &DODGE]
                .into_iter()
                .zip(unlocks)
                .map(|(s, unlock_level)| SkillInfo { name: s.name.to_string(), cost: s.cost, cooldown: s.cooldown, unlock_level })
                .collect()
        }
    ```
  - The unit test `info_reports_sanitised_name_look_and_health` expects `weapon: None, offhand: None` in addition.
- `crates/server/src/game_loop.rs`: `Welcome { …, items: Vec::new() }`.
- `crates/server/src/ws.rs`: the `match msg` gets a last arm `_ => {}` (orders are wired in Task 7).

- [ ] **Step 4: Run tests**

Run: `cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && (cd client && npm run typecheck)`
Expected: all pass; `client/src/protocol/` gains `EquipSlot.ts`, `Rarity.ts`, `PotionKind.ts`, `ItemInfo.ts`, `ItemStack.ts`, `InventoryView.ts`, and `ItemId.ts` if ts-rs emits the alias (it may inline it as `number`; either is fine).

- [ ] **Step 5: Commit**

```bash
git add crates client/src
git commit -m "Add items, inventory, orders and progression to the protocol"
```

---
### Task 2: Items, inventory and loot (pure)

**Files:**
- Create: `crates/game/src/items/mod.rs`, `crates/game/src/items/defs.rs`, `crates/game/src/items/inventory.rs`, `crates/game/src/items/loot.rs`
- Modify: `crates/game/src/lib.rs`, `crates/game/src/monsters/defs.rs`
- Test: `crates/game/tests/items.rs` (create)

**Interfaces:**
- Consumes: `ItemId`, `ItemInfo`, `ItemStack`, `InventoryView`, `EquipSlot`, `Rarity`, `PotionKind`, `INVENTORY_SLOTS` (Task 1); `Rng`; `MonsterDef`.
- Produces:
  - `items::defs::{Bonus { damage, health, regen } (+ Bonus::plus), ItemKind::{Gear { slot, class, bonus }, Potion { kind, amount }, Valuable}, ItemDef { key, name, model, rarity, kind, value }, ITEMS, item(id) -> Option<&'static ItemDef>, find(key) -> Option<ItemId>, catalog() -> Vec<ItemInfo>, starter_weapon(class) -> ItemId, starter_offhand(class) -> ItemId, gear(class, slot, rarity) -> Option<ItemId>}`; `ItemDef::{max_stack, slot, bonus, wearable_by, info}`
  - `items::inventory::Inventory { gold, slots: [Option<ItemStack>; 16], weapon, offhand, trinket }` with `empty`, `starter(class)`, `add(item, count) -> u8` (leftover), `take(slot) -> Option<ItemStack>`, `add_gold`, `equipped(slot)`, `equipped_mut(slot)`, `equip(bag_slot, class) -> bool`, `unequip(slot) -> bool`, `take_potion(kind) -> Option<f32>`, `bonus() -> Bonus`, `count(item) -> u32`, `view() -> InventoryView`
  - `items::loot::{Loot { gold, items }, monster_loot(rng, tier, level) -> Loot, roll_item(rng, level, boss) -> ItemId, Losses { gold, items: Vec<ItemStack> }, death_losses(rng, &mut Inventory, class) -> Losses}`
  - `monsters::defs::LootTier::{Common, Elite, Boss}`; `MonsterDef { …, loot: LootTier }`

- [ ] **Step 1: Write the failing tests**

Create `crates/game/tests/items.rs`:

```rust
use std::collections::BTreeSet;

use fightworld_game::items::defs::{
    ITEMS, ItemKind, catalog, find, gear, item, starter_offhand, starter_weapon,
};
use fightworld_game::items::inventory::Inventory;
use fightworld_game::items::loot::{death_losses, monster_loot, roll_item};
use fightworld_game::monsters::defs::LootTier;
use fightworld_game::rng::Rng;
use fightworld_protocol::{ClassId, EquipSlot, INVENTORY_SLOTS, ItemStack, PotionKind, Rarity};

fn id(key: &str) -> u16 {
    find(key).unwrap_or_else(|| panic!("no item {key}"))
}

#[test]
fn the_catalogue_is_complete_and_consistent() {
    let keys: BTreeSet<&str> = ITEMS.iter().map(|d| d.key).collect();
    assert_eq!(keys.len(), ITEMS.len(), "item keys are unique");
    for (i, info) in catalog().iter().enumerate() {
        assert_eq!(info.id as usize, i);
        assert_eq!(find(ITEMS[i].key), Some(info.id));
    }
    for class in ClassId::ALL {
        for slot in [EquipSlot::Weapon, EquipSlot::OffHand] {
            for rarity in [Rarity::Common, Rarity::Rare, Rarity::Epic] {
                let g = gear(class, slot, rarity).unwrap_or_else(|| panic!("{class:?} {slot:?} {rarity:?}"));
                assert!(item(g).unwrap().wearable_by(class));
            }
        }
        let starter = item(starter_weapon(class)).unwrap();
        assert_eq!((starter.rarity, starter.slot()), (Rarity::Common, Some(EquipSlot::Weapon)));
        assert!(starter.wearable_by(class));
        assert_eq!(starter.bonus(), Default::default(), "common gear is the baseline");
        assert!(item(starter_offhand(class)).unwrap().wearable_by(class));
    }
    let potion = item(id("health_potion")).unwrap();
    assert_eq!((potion.max_stack(), item(id("knight_sword")).unwrap().max_stack()), (5, 1));
    assert!(matches!(potion.kind, ItemKind::Potion { kind: PotionKind::Health, .. }));
    assert!(item(id("golden_key")).unwrap().wearable_by(ClassId::Druid), "anyone may wear a trinket");
    assert!(!item(id("knight_sword")).unwrap().wearable_by(ClassId::Mage));
    assert!(!potion.wearable_by(ClassId::Mage));
    assert_eq!(item(9999), None);
    assert_eq!(catalog()[id("knight_blade") as usize].effect, "+15% damage");
}

#[test]
fn bags_fill_stacks_first_and_report_what_does_not_fit() {
    let mut bag = Inventory::empty();
    assert_eq!(bag.add(id("health_potion"), 7), 0);
    assert_eq!(bag.slots[0], Some(ItemStack { item: id("health_potion"), count: 5 }));
    assert_eq!(bag.slots[1], Some(ItemStack { item: id("health_potion"), count: 2 }));
    assert_eq!(bag.add(id("health_potion"), 3), 0);
    assert_eq!(bag.slots[1].unwrap().count, 5);
    for _ in 2..INVENTORY_SLOTS {
        assert_eq!(bag.add(id("fang"), 1), 0);
    }
    assert_eq!(bag.add(id("fang"), 1), 1, "the bag is full");
    assert_eq!(bag.add(id("health_potion"), 1), 1, "and so are the potion stacks");
    assert_eq!(bag.add(9999, 2), 2, "unknown items never fit");
    assert_eq!(bag.count(id("health_potion")), 10);
    assert_eq!(bag.take(0), Some(ItemStack { item: id("health_potion"), count: 5 }));
    assert_eq!(bag.take(0), None);
    assert_eq!(bag.take(99), None);
    bag.add_gold(u32::MAX);
    bag.add_gold(5);
    assert_eq!(bag.gold, u32::MAX, "gold saturates");
}

#[test]
fn equipping_swaps_and_respects_class() {
    let mut bag = Inventory::starter(ClassId::Knight);
    assert_eq!(bag.weapon, Some(starter_weapon(ClassId::Knight)));
    bag.add(id("knight_blade"), 1);
    bag.add(id("oak_staff"), 1);
    bag.add(id("health_potion"), 1);
    assert!(bag.equip(0, ClassId::Knight));
    assert_eq!(bag.weapon, Some(id("knight_blade")));
    assert_eq!(bag.slots[0], Some(ItemStack { item: starter_weapon(ClassId::Knight), count: 1 }), "the old one takes its slot");
    assert!(!bag.equip(1, ClassId::Knight), "a mage's staff");
    assert!(!bag.equip(2, ClassId::Knight), "a potion");
    assert!(!bag.equip(7, ClassId::Knight), "an empty slot");
    assert!(!bag.equip(200, ClassId::Knight), "no such slot");
    assert!((bag.bonus().damage - 0.15).abs() < 1e-6);
    assert!(bag.unequip(EquipSlot::Weapon));
    assert_eq!(bag.weapon, None);
    assert!(!bag.unequip(EquipSlot::Trinket), "nothing worn there");
}

#[test]
fn unequipping_needs_room() {
    let mut bag = Inventory::starter(ClassId::Mage);
    for _ in 0..INVENTORY_SLOTS {
        bag.add(id("copper_bar"), 5);
    }
    assert!(!bag.unequip(EquipSlot::OffHand));
    assert_eq!(bag.offhand, Some(starter_offhand(ClassId::Mage)));
}

#[test]
fn potions_are_drunk_from_the_first_stack_of_their_kind() {
    let mut bag = Inventory::empty();
    bag.add(id("small_resource_potion"), 1);
    bag.add(id("large_health_potion"), 2);
    bag.add(id("small_health_potion"), 1);
    assert_eq!(bag.take_potion(PotionKind::Health), Some(90.0));
    assert_eq!(bag.slots[1].unwrap().count, 1);
    assert_eq!(bag.take_potion(PotionKind::Health), Some(90.0));
    assert_eq!(bag.slots[1], None, "an emptied stack frees its slot");
    assert_eq!(bag.take_potion(PotionKind::Health), Some(25.0));
    assert_eq!(bag.take_potion(PotionKind::Health), None);
    assert_eq!(bag.take_potion(PotionKind::Resource), Some(20.0));
}

#[test]
fn death_costs_half_the_gold_half_the_bags_and_some_gear_but_never_the_starter_weapon() {
    let mut rng = Rng::new(7);
    for round in 0..200 {
        let mut bag = Inventory::starter(ClassId::Knight);
        bag.gold = 7;
        bag.weapon = Some(id("dawnblade"));
        bag.trinket = Some(id("iron_key"));
        for _ in 0..5 {
            bag.add(id("copper_bar"), 1);
            bag.add(id("fang"), 1);
        }
        let filled = bag.slots.iter().filter(|s| s.is_some()).count();
        let losses = death_losses(&mut rng, &mut bag, ClassId::Knight);
        assert_eq!((losses.gold, bag.gold), (3, 4));
        let lost_bags = filled - bag.slots.iter().filter(|s| s.is_some()).count();
        assert_eq!(lost_bags, filled.div_ceil(2), "round {round}");
        let worn_lost = losses.items.len() - lost_bags;
        assert!((1..=2).contains(&worn_lost), "round {round}: {worn_lost} worn items lost");
        assert!(bag.weapon.is_some(), "a lost weapon is replaced");
        if bag.weapon != Some(id("dawnblade")) {
            assert_eq!(bag.weapon, Some(starter_weapon(ClassId::Knight)));
        }
    }
    // Nothing to lose but the starter weapon: nothing is lost.
    let mut bare = Inventory::empty();
    bare.weapon = Some(starter_weapon(ClassId::Rogue));
    let losses = death_losses(&mut rng, &mut bare, ClassId::Rogue);
    assert_eq!((losses.gold, losses.items.len()), (0, 0));
    assert_eq!(bare.weapon, Some(starter_weapon(ClassId::Rogue)));
}

#[test]
fn monsters_drop_gold_by_level_and_bosses_drop_the_most() {
    let mut rng = Rng::new(11);
    for _ in 0..200 {
        let common = monster_loot(&mut rng, LootTier::Common, 10);
        assert!((10..=30).contains(&common.gold), "{}", common.gold);
        assert!(common.items.len() <= 1);
        let boss = monster_loot(&mut rng, LootTier::Boss, 10);
        assert_eq!(boss.items.len(), 4);
        assert!(boss.gold >= 100);
    }
}

#[test]
fn item_rolls_cover_every_category_and_rarity_follows_level() {
    let mut rng = Rng::new(5);
    let mut kinds = BTreeSet::new();
    let mut low_rarities = BTreeSet::new();
    let mut high_rarities = BTreeSet::new();
    for _ in 0..4000 {
        let low = item(roll_item(&mut rng, 1, false)).unwrap();
        kinds.insert(match low.kind {
            ItemKind::Gear { slot: EquipSlot::Trinket, .. } => "trinket",
            ItemKind::Gear { .. } => "gear",
            ItemKind::Potion { .. } => "potion",
            ItemKind::Valuable => "valuable",
        });
        if !matches!(low.kind, ItemKind::Potion { .. }) {
            low_rarities.insert(low.rarity);
        }
        high_rarities.insert(item(roll_item(&mut rng, 25, true)).unwrap().rarity);
    }
    assert_eq!(kinds.len(), 4, "{kinds:?}");
    assert!(!low_rarities.contains(&Rarity::Epic), "level 1 monsters drop no epics");
    assert!(high_rarities.contains(&Rarity::Epic));
}
```

Run: `cargo test -p fightworld-game --test items`
Expected: compile errors (`items` module not found).

- [ ] **Step 2: Give monsters a loot tier**

In `crates/game/src/monsters/defs.rs` add:

```rust
/// How rich a monster's loot is, and how much XP it is worth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LootTier {
    Common,
    Elite,
    Boss,
}
```

and a field `/// How rich its loot is.` `pub loot: LootTier,` on `MonsterDef` (after `roams`). In `MONSTERS` set `loot: LootTier::Common` for SkeletonMinion, SkeletonRogue, SkeletonWarrior, SkeletonMage, OrcRaider and PlantWarrior; `LootTier::Elite` for Necromancer, OrcBrute and Werewolf; `LootTier::Boss` for SkeletonGolem and BlackKnight.

- [ ] **Step 3: The item table**

Create `crates/game/src/items/mod.rs`:

```rust
//! Items: what exists, what a character carries, and what falls from the slain.

pub mod defs;
pub mod inventory;
pub mod loot;
```

Create `crates/game/src/items/defs.rs`:

```rust
use fightworld_protocol::{ClassId, EquipSlot, ItemId, ItemInfo, PotionKind, Rarity};

/// What wearing an item adds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bonus {
    /// Extra share of damage: 0.15 is +15%.
    pub damage: f32,
    pub health: f32,
    /// Extra resource per second.
    pub regen: f32,
}

impl Bonus {
    pub fn plus(self, other: Bonus) -> Bonus {
        Bonus { damage: self.damage + other.damage, health: self.health + other.health, regen: self.regen + other.regen }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ItemKind {
    /// Worn in `slot`; `class` is the only class that may wear it, `None` for anyone.
    Gear { slot: EquipSlot, class: Option<ClassId>, bonus: Bonus },
    /// Restores `amount` health or resource.
    Potion { kind: PotionKind, amount: f32 },
    /// Worth gold and nothing else.
    Valuable,
}

pub struct ItemDef {
    /// Names the item in saves. Never rename or reuse one.
    pub key: &'static str,
    pub name: &'static str,
    /// Asset manifest model.
    pub model: &'static str,
    pub rarity: Rarity,
    pub kind: ItemKind,
    /// Gold an innkeeper pays for one.
    pub value: u32,
}

impl ItemDef {
    pub fn max_stack(&self) -> u8 {
        match self.kind {
            ItemKind::Gear { .. } => 1,
            ItemKind::Potion { .. } | ItemKind::Valuable => 5,
        }
    }

    pub fn slot(&self) -> Option<EquipSlot> {
        match self.kind {
            ItemKind::Gear { slot, .. } => Some(slot),
            _ => None,
        }
    }

    pub fn bonus(&self) -> Bonus {
        match self.kind {
            ItemKind::Gear { bonus, .. } => bonus,
            _ => Bonus::default(),
        }
    }

    pub fn wearable_by(&self, class: ClassId) -> bool {
        matches!(self.kind, ItemKind::Gear { class: allowed, .. } if allowed.is_none_or(|c| c == class))
    }

    /// What it does, in a few words.
    fn effect(&self) -> String {
        match self.kind {
            ItemKind::Gear { bonus, .. } => {
                let mut parts = Vec::new();
                if bonus.damage > 0.0 {
                    parts.push(format!("+{}% damage", (bonus.damage * 100.0).round()));
                }
                if bonus.health > 0.0 {
                    parts.push(format!("+{} health", bonus.health.round()));
                }
                if bonus.regen > 0.0 {
                    parts.push(format!("+{} resource/s", bonus.regen));
                }
                if parts.is_empty() { "Standard issue".to_string() } else { parts.join(", ") }
            }
            ItemKind::Potion { kind: PotionKind::Health, amount } => format!("Restores {amount} health"),
            ItemKind::Potion { kind: PotionKind::Resource, amount } => format!("Restores {amount} resource"),
            ItemKind::Valuable => "Worth selling".to_string(),
        }
    }

    pub fn info(&self, id: ItemId) -> ItemInfo {
        let (slot, class, potion) = match self.kind {
            ItemKind::Gear { slot, class, .. } => (Some(slot), class, None),
            ItemKind::Potion { kind, .. } => (None, None, Some(kind)),
            ItemKind::Valuable => (None, None, None),
        };
        ItemInfo {
            id,
            name: self.name.to_string(),
            model: self.model.to_string(),
            rarity: self.rarity,
            slot,
            class,
            potion,
            max_stack: self.max_stack(),
            value: self.value,
            effect: self.effect(),
        }
    }
}

const fn gear_value(rarity: Rarity) -> u32 {
    match rarity {
        Rarity::Common => 10,
        Rarity::Rare => 40,
        Rarity::Epic => 120,
    }
}

/// A class weapon: Rare and Epic ones hit harder.
const fn weapon(key: &'static str, name: &'static str, model: &'static str, class: ClassId, rarity: Rarity) -> ItemDef {
    let damage = match rarity {
        Rarity::Common => 0.0,
        Rarity::Rare => 0.15,
        Rarity::Epic => 0.3,
    };
    let bonus = Bonus { damage, health: 0.0, regen: 0.0 };
    ItemDef {
        key,
        name,
        model,
        rarity,
        kind: ItemKind::Gear { slot: EquipSlot::Weapon, class: Some(class), bonus },
        value: gear_value(rarity),
    }
}

/// A class off-hand: Rare and Epic ones add health and resource regeneration.
const fn offhand(key: &'static str, name: &'static str, model: &'static str, class: ClassId, rarity: Rarity) -> ItemDef {
    let bonus = match rarity {
        Rarity::Common => Bonus { damage: 0.0, health: 0.0, regen: 0.0 },
        Rarity::Rare => Bonus { damage: 0.0, health: 20.0, regen: 1.0 },
        Rarity::Epic => Bonus { damage: 0.0, health: 40.0, regen: 2.0 },
    };
    ItemDef {
        key,
        name,
        model,
        rarity,
        kind: ItemKind::Gear { slot: EquipSlot::OffHand, class: Some(class), bonus },
        value: gear_value(rarity),
    }
}

const fn trinket(
    key: &'static str,
    name: &'static str,
    model: &'static str,
    rarity: Rarity,
    bonus: Bonus,
    value: u32,
) -> ItemDef {
    ItemDef { key, name, model, rarity, kind: ItemKind::Gear { slot: EquipSlot::Trinket, class: None, bonus }, value }
}

const fn potion(
    key: &'static str,
    name: &'static str,
    model: &'static str,
    kind: PotionKind,
    amount: f32,
    rarity: Rarity,
    value: u32,
) -> ItemDef {
    ItemDef { key, name, model, rarity, kind: ItemKind::Potion { kind, amount }, value }
}

const fn valuable(key: &'static str, name: &'static str, model: &'static str, rarity: Rarity, value: u32) -> ItemDef {
    ItemDef { key, name, model, rarity, kind: ItemKind::Valuable, value }
}

use ClassId::{Barbarian, Druid, Engineer, Knight, Mage, Ranger, Rogue};
use PotionKind::{Health, Resource};
use Rarity::{Common, Epic, Rare};

/// Every item. An item's id is its index here; saves use `key`, so entries may be added anywhere.
pub static ITEMS: [ItemDef; 59] = [
    weapon("knight_sword", "Sword", "sword_1handed", Knight, Common),
    weapon("knight_blade", "Knight's Blade", "sword_A", Knight, Rare),
    weapon("dawnblade", "Dawnblade", "sword_E", Knight, Epic),
    offhand("round_shield", "Round Shield", "shield_round", Knight, Common),
    offhand("tower_shield", "Tower Shield", "shield_square", Knight, Rare),
    offhand("spiked_shield", "Spiked Shield", "shield_spikes", Knight, Epic),
    weapon("barbarian_axe", "Axe", "axe_1handed", Barbarian, Common),
    weapon("war_axe", "War Axe", "axe_A", Barbarian, Rare),
    weapon("skullsplitter", "Skullsplitter", "axe_C", Barbarian, Epic),
    offhand("hand_axe", "Hand Axe", "axe_1handed", Barbarian, Common),
    offhand("twin_axe", "Twin Axe", "axe_B", Barbarian, Rare),
    offhand("raiders_axe", "Raider's Axe", "axe_D", Barbarian, Epic),
    weapon("rogue_dagger", "Dagger", "dagger", Rogue, Common),
    weapon("fang", "Fang", "dagger_A", Rogue, Rare),
    weapon("nightblade", "Nightblade", "dagger_C", Rogue, Epic),
    offhand("smoke_bomb", "Smoke Bomb", "smokebomb", Rogue, Common),
    offhand("thick_smoke_bomb", "Thick Smoke Bomb", "smokebomb", Rogue, Rare),
    offhand("shadow_bomb", "Shadow Bomb", "smokebomb", Rogue, Epic),
    weapon("ranger_bow", "Bow", "bow_withString", Ranger, Common),
    weapon("hunters_bow", "Hunter's Bow", "bow_A_withString", Ranger, Rare),
    weapon("longbow", "Longbow", "bow_C_withString", Ranger, Epic),
    offhand("quiver", "Quiver", "quiver", Ranger, Common),
    offhand("full_quiver", "Full Quiver", "quiver", Ranger, Rare),
    offhand("elven_quiver", "Elven Quiver", "quiver", Ranger, Epic),
    weapon("blunderbuss", "Blunderbuss", "shotgun", Engineer, Common),
    weapon("scattergun", "Scattergun", "shotgun", Engineer, Rare),
    weapon("thunderer", "Thunderer", "shotgun", Engineer, Epic),
    offhand("wrench", "Wrench", "engineer_Wrench", Engineer, Common),
    offhand("hammer", "Hammer", "hammer_A", Engineer, Rare),
    offhand("sledge", "Sledge", "hammer_B", Engineer, Epic),
    weapon("mage_staff", "Staff", "staff", Mage, Common),
    weapon("oak_staff", "Oak Staff", "staff_A", Mage, Rare),
    weapon("archstaff", "Archstaff", "staff_C", Mage, Epic),
    offhand("spellbook", "Spellbook", "spellbook_open", Mage, Common),
    offhand("tome", "Tome", "spellbook_closed", Mage, Rare),
    offhand("grimoire", "Grimoire", "spellbook_open", Mage, Epic),
    weapon("druid_staff", "Druid Staff", "druid_staff", Druid, Common),
    weapon("thornwood_staff", "Thornwood Staff", "staff_B", Druid, Rare),
    weapon("elder_staff", "Elder Staff", "staff_D", Druid, Epic),
    offhand("herb_flask", "Herb Flask", "potion_small_green", Druid, Common),
    offhand("herbal_draught", "Herbal Draught", "potion_medium_green", Druid, Rare),
    offhand("verdant_flask", "Verdant Flask", "potion_large_green", Druid, Epic),
    trinket("iron_key", "Iron Key", "key", Common, Bonus { damage: 0.0, health: 10.0, regen: 0.0 }, 15),
    trinket("lucky_coin", "Lucky Coin", "coin", Rare, Bonus { damage: 0.0, health: 0.0, regen: 2.0 }, 50),
    trinket("golden_key", "Golden Key", "key_gold", Epic, Bonus { damage: 0.1, health: 15.0, regen: 0.0 }, 150),
    potion("small_health_potion", "Small Health Potion", "potion_small_red", Health, 25.0, Common, 5),
    potion("health_potion", "Health Potion", "potion_medium_red", Health, 50.0, Common, 10),
    potion("large_health_potion", "Large Health Potion", "potion_large_red", Health, 90.0, Rare, 20),
    potion("huge_health_potion", "Huge Health Potion", "potion_huge_red", Health, 150.0, Epic, 40),
    potion("small_resource_potion", "Small Resource Potion", "potion_small_blue", Resource, 20.0, Common, 5),
    potion("resource_potion", "Resource Potion", "potion_medium_blue", Resource, 40.0, Common, 10),
    potion("large_resource_potion", "Large Resource Potion", "potion_large_blue", Resource, 70.0, Rare, 20),
    potion("huge_resource_potion", "Huge Resource Potion", "potion_huge_blue", Resource, 100.0, Epic, 40),
    valuable("copper_bar", "Copper Bar", "Copper_Bar", Common, 15),
    valuable("silver_bar", "Silver Bar", "Silver_Bar", Common, 30),
    valuable("small_gem", "Small Gem", "Gem_Small", Common, 25),
    valuable("gold_bar", "Gold Bar", "Gold_Bar", Rare, 60),
    valuable("gem", "Gem", "Gem_Medium", Rare, 50),
    valuable("large_gem", "Large Gem", "Gem_Large", Epic, 100),
];

pub fn item(id: ItemId) -> Option<&'static ItemDef> {
    ITEMS.get(usize::from(id))
}

pub fn find(key: &str) -> Option<ItemId> {
    ITEMS.iter().position(|d| d.key == key).map(|i| i as ItemId)
}

/// Every item as clients see it, in id order.
pub fn catalog() -> Vec<ItemInfo> {
    ITEMS.iter().enumerate().map(|(i, d)| d.info(i as ItemId)).collect()
}

/// The class item for a slot and rarity.
pub fn gear(class: ClassId, slot: EquipSlot, rarity: Rarity) -> Option<ItemId> {
    ITEMS
        .iter()
        .position(|d| d.rarity == rarity && matches!(d.kind, ItemKind::Gear { slot: s, class: Some(c), .. } if s == slot && c == class))
        .map(|i| i as ItemId)
}

/// The weapon a character starts with, and gets back after losing theirs.
pub fn starter_weapon(class: ClassId) -> ItemId {
    gear(class, EquipSlot::Weapon, Rarity::Common).expect("every class has a common weapon")
}

/// The off-hand a character starts with.
pub fn starter_offhand(class: ClassId) -> ItemId {
    gear(class, EquipSlot::OffHand, Rarity::Common).expect("every class has a common off-hand")
}
```

- [ ] **Step 4: The inventory**

Create `crates/game/src/items/inventory.rs`:

```rust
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
        }
    }
}
```

- [ ] **Step 5: Loot**

Create `crates/game/src/items/loot.rs`:

```rust
use fightworld_protocol::{ClassId, EquipSlot, INVENTORY_SLOTS, ItemId, ItemStack, PotionKind, Rarity};

use super::defs::{ITEMS, ItemDef, ItemKind, gear, starter_weapon};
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
pub fn roll_item(rng: &mut Rng, level: u32, boss: bool) -> ItemId {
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
```

`ItemKind` derives `PartialEq`, so `d.kind == ItemKind::Valuable` compiles. In `crates/game/src/lib.rs` add `pub mod items;` (alphabetical).

- [ ] **Step 6: Run tests**

Run: `cargo fmt && cargo test -p fightworld-game && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass.

- [ ] **Step 7: Commit**

```bash
git add crates/game
git commit -m "Add the item table, inventories and loot rolls"
```

---
### Task 3: Levels, XP and kills in the world

**Files:**
- Create: `crates/game/src/progress.rs`, `crates/game/src/world/progression.rs`
- Modify: `crates/game/src/lib.rs`, `crates/game/src/combat/defs.rs`, `crates/game/src/world/mod.rs`, `crates/game/src/world/fighter.rs`, `crates/game/src/world/combat.rs`, `crates/game/tests/combat.rs`, `crates/game/tests/monsters.rs`
- Test: `crates/game/tests/progression.rs` (create); unit tests in `progress.rs`

**Interfaces:**
- Consumes: `Inventory`, `starter_weapon`, `starter_offhand` (Task 2); `LootTier`, `MonsterDef::loot` (Task 2); `World::damage`, `Fighter`, `Brain` (Plan 5).
- Produces:
  - `progress::{LEVEL_CAP = 30, COMBAT_MEMORY = 30.0, xp_to_next(level) -> u32, level_factor(victim, own) -> f32, xp_share(base, own, total, victim_level, own_level) -> u32, player_xp_base(level) -> f32, monster_xp_base(tier, level) -> f32, player_max_hp(class, level) -> f32, player_power(level) -> f32, gain_xp(&mut level, &mut xp, amount) -> u32}`
  - `combat::defs::STARTING_LEVEL = 1`
  - `Fighter::regen: f32` (resource per second; `recover` uses it)
  - `World::grant_xp(id, amount)`, `World::kills(id) -> Option<u32>`, `World::drain_changed() -> Vec<EntityInfo>`, test support `World::hit(source, target, amount)`
  - crate-internal: `World::refresh_stats(id)`, `World::kill(target, source)`, `World::award_xp(victim)`, `World::remember(source, target, amount)`, `World::forget_old_damage()`; `Pilot { …, xp, kills, inventory }`; fields `damage_log`, `changed`
  - `World::info`/`infos` fill `weapon`/`offhand` from the player's inventory; `self_state` fills `xp`, `xp_next`
  - `World::set_level` stays a raw test hook: it sets the level and nothing else

- [ ] **Step 1: Write the failing tests**

Create `crates/game/tests/progression.rs`:

```rust
use std::f32::consts::PI;

use fightworld_game::items::defs::{starter_offhand, starter_weapon};
use fightworld_game::map::WorldMap;
use fightworld_game::monsters::defs::MAX_LEVEL;
use fightworld_game::progress::LEVEL_CAP;
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{Action, Appearance, ClassId, EntityId, EntityState, Event, MonsterKind};

fn world() -> World {
    World::new(WorldMap::empty(250.0))
}

fn join(w: &mut World, class: ClassId, x: f32, z: f32, facing: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.place(id, x, z, facing);
    w.end_protection(id);
    id
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

fn state(w: &World, id: EntityId) -> EntityState {
    w.states().into_iter().find(|s| s.id == id).unwrap()
}

fn xp(w: &World, id: EntityId) -> u32 {
    w.self_state(id).unwrap().xp
}

fn level(w: &World, id: EntityId) -> u32 {
    w.self_state(id).unwrap().level
}

#[test]
fn new_characters_start_at_level_one_with_their_starter_kit() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let info = w.info(knight).unwrap();
    assert_eq!(info.level, 1);
    assert_eq!(info.weapon, Some(starter_weapon(ClassId::Knight)));
    assert_eq!(info.offhand, Some(starter_offhand(ClassId::Knight)));
    assert_eq!(info.max_hp, 140);
    let me = w.self_state(knight).unwrap();
    assert_eq!((me.level, me.xp, me.xp_next), (1, 0, 100));
    // Whirlwind unlocks at level 3.
    w.queue_input(knight, MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::Skill2 });
    w.tick();
    assert!(!w.drain_events().iter().any(|e| matches!(e, Event::Action { id, .. } if *id == knight)));
}

#[test]
fn a_lone_killer_earns_the_victims_full_worth() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    for _ in 0..100 {
        let (k, m) = (state(&w, knight), state(&w, minion));
        let swing = MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: m.x - k.x, aim_z: m.z - k.z, action: Action::Attack };
        w.queue_input(knight, swing);
        w.tick();
        if xp(&w, knight) > 0 {
            break;
        }
    }
    // A level 1 common monster is worth 10 XP to a level 1 player.
    assert_eq!(xp(&w, knight), 10);
    assert_eq!(w.kills(knight), Some(0), "only players count as kills");
}

#[test]
fn xp_is_shared_by_damage_dealt_and_kills_go_to_the_killer() {
    let mut w = world();
    let a = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    let b = join(&mut w, ClassId::Mage, 5.0, 0.0, 0.0);
    let victim = join(&mut w, ClassId::Knight, 10.0, 0.0, 0.0);
    w.hit(a, victim, 60.0);
    w.hit(b, victim, 30.0);
    w.hit(a, victim, 50.0);
    // A level 1 player is worth 30: A dealt 110 of 140, B 30 of 140.
    assert_eq!(xp(&w, a), 24);
    assert_eq!(xp(&w, b), 6);
    assert_eq!(w.kills(a), Some(1));
    assert_eq!(w.kills(b), Some(0));
}

#[test]
fn damage_from_monsters_and_the_world_does_not_dilute_shares() {
    let mut w = world();
    let a = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    let victim = join(&mut w, ClassId::Knight, 10.0, 0.0, 0.0);
    w.hit(a, victim, 40.0);
    w.strike(victim, 60.0);
    w.hit(a, victim, 40.0);
    assert_eq!(xp(&w, a), 30);
}

#[test]
fn level_differences_scale_xp_and_level_ups_are_announced() {
    let mut w = world();
    let a = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    let victim = join(&mut w, ClassId::Knight, 10.0, 0.0, 0.0);
    w.set_level(victim, 6);
    w.drain_changed();
    w.hit(a, victim, 1000.0);
    // 30 × 6 × 2 = 360: level 2 costs 100, and 260 of the 283 for level 3 remain.
    assert_eq!((level(&w, a), xp(&w, a)), (2, 260));
    assert!(w.drain_events().contains(&Event::LevelUp { id: a, level: 2 }));
    let changed = w.drain_changed();
    assert!(changed.iter().any(|info| info.id == a && info.level == 2));
}

#[test]
fn old_damage_is_forgotten_after_thirty_quiet_seconds() {
    let mut w = world();
    let early = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    let late = join(&mut w, ClassId::Mage, 5.0, 0.0, 0.0);
    let forgotten = join(&mut w, ClassId::Knight, 10.0, 0.0, 0.0);
    let remembered = join(&mut w, ClassId::Knight, 20.0, 0.0, 0.0);
    w.hit(early, forgotten, 50.0);
    w.hit(early, remembered, 50.0);
    run(&mut w, 20.0);
    w.hit(late, remembered, 1.0);
    run(&mut w, 11.0);
    w.hit(late, forgotten, 1000.0);
    assert_eq!(xp(&w, early), 0, "the quiet victim forgot its first attacker");
    w.hit(late, remembered, 1000.0);
    assert!(xp(&w, early) > 0, "the other victim was hurt again in time");
}

#[test]
fn levelling_up_makes_a_player_tougher_and_stronger() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let dummy = join(&mut w, ClassId::Knight, 0.0, 2.0, 0.0);
    w.hit(dummy, knight, 30.0);
    w.grant_xp(knight, 100);
    assert_eq!(level(&w, knight), 2);
    let info = w.info(knight).unwrap();
    assert_eq!(info.max_hp, 148);
    assert_eq!(state(&w, knight).hp, 148, "a level-up heals");
    w.drain_events();
    w.queue_input(knight, MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action: Action::Attack });
    run(&mut w, 0.5);
    // Slash does 14 at level 1 and 4% more per level.
    assert!(w.drain_events().contains(&Event::Damage { target: dummy, amount: 15, x: 0.0, z: 2.0 }));

    let fast = join(&mut w, ClassId::Rogue, 40.0, 0.0, 0.0);
    w.grant_xp(fast, 10_000);
    assert_eq!((level(&w, fast), xp(&w, fast)), (9, 1594));
    assert!(w.drain_events().contains(&Event::LevelUp { id: fast, level: 9 }));
}

#[test]
fn the_level_cap_is_thirty_and_xp_keeps_counting() {
    let mut w = world();
    let p = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    w.grant_xp(p, 1_000_000);
    assert_eq!(level(&w, p), LEVEL_CAP);
    let before = xp(&w, p);
    w.grant_xp(p, 500);
    assert_eq!((level(&w, p), xp(&w, p)), (LEVEL_CAP, before + 500));
    assert_eq!(LEVEL_CAP, MAX_LEVEL);
}
```

Add to `crates/game/src/progress.rs` (Step 3) a `#[cfg(test)] mod tests`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_xp_curve_is_one_hundred_times_level_to_the_one_and_a_half() {
        assert_eq!([xp_to_next(1), xp_to_next(2), xp_to_next(4), xp_to_next(9)], [100, 283, 800, 2700]);
        assert_eq!(xp_to_next(30), 16432);
    }

    #[test]
    fn shares_follow_the_spec_formula() {
        assert_eq!(level_factor(5, 5), 1.0);
        assert!((level_factor(4, 5) - 0.8).abs() < 1e-6);
        assert_eq!(level_factor(12, 5), 2.0);
        assert_eq!(level_factor(1, 10), 0.0);
        assert_eq!(xp_share(100.0, 50.0, 100.0, 5, 5), 50);
        assert_eq!(xp_share(100.0, 50.0, 0.0, 5, 5), 0);
        assert_eq!(xp_share(100.0, 150.0, 100.0, 5, 5), 100, "never more than the whole");
        assert_eq!(xp_share(f32::NAN, 1.0, 1.0, 1, 1), 0);
    }

    #[test]
    fn gaining_xp_levels_up_as_far_as_it_goes() {
        let (mut level, mut xp) = (1, 0);
        assert_eq!(gain_xp(&mut level, &mut xp, 250), 1);
        assert_eq!((level, xp), (2, 150));
        assert_eq!(gain_xp(&mut level, &mut xp, 0), 0);
    }

    #[test]
    fn players_grow_with_level() {
        assert_eq!(player_max_hp(ClassId::Knight, 1), 140.0);
        assert!((player_max_hp(ClassId::Knight, 11) - 224.0).abs() < 1e-3);
        assert!((player_power(11) - 1.4).abs() < 1e-6);
        assert_eq!(monster_xp_base(LootTier::Boss, 2), 240.0);
        assert_eq!(player_xp_base(3), 90.0);
    }
}
```

Run: `cargo test -p fightworld-game --test progression`
Expected: compile errors (`progress` module, `grant_xp`, `hit`, `kills`, `drain_changed` not found).

- [ ] **Step 2: Start at level 1, and keep the old combat tests at level 6**

- `crates/game/src/combat/defs.rs`: `pub const STARTING_LEVEL: u32 = 1;` with the doc comment `/// New characters start here; skills unlock at SKILL_UNLOCK_LEVELS.`
- `crates/game/tests/combat.rs` and `crates/game/tests/monsters.rs`: their `join` helpers call `w.set_level(id, 6);` right after `add_player`, so every class still has all three skills. Their asserted numbers do not change: `set_level` touches only the level, and level-1 stats are the old stats.

- [ ] **Step 3: Levelling maths**

Create `crates/game/src/progress.rs`:

```rust
//! Levels and XP: the curve, the shares, and what a level is worth.

use fightworld_protocol::ClassId;

use crate::combat::defs::kit;
use crate::monsters::defs::LootTier;

pub const LEVEL_CAP: u32 = 30;
/// Damage counts toward a kill until its victim has gone this long without being hurt.
pub const COMBAT_MEMORY: f32 = 30.0;
/// Each level above 1 adds this share of a class's base health ...
const HP_PER_LEVEL: f32 = 0.06;
/// ... and this share of its damage.
const DAMAGE_PER_LEVEL: f32 = 0.04;

/// XP needed to go from `level` to the next: `100 × level^1.5`.
pub fn xp_to_next(level: u32) -> u32 {
    (100.0 * (level.max(1) as f32).powf(1.5)).round() as u32
}

/// `clamp(1 + 0.2 × (victim level − own level), 0, 2)`.
pub fn level_factor(victim_level: u32, own_level: u32) -> f32 {
    (1.0 + 0.2 * (victim_level as f32 - own_level as f32)).clamp(0.0, 2.0)
}

/// `base × (own damage ÷ total player damage) × level factor`, rounded.
pub fn xp_share(base: f32, own: f32, total: f32, victim_level: u32, own_level: u32) -> u32 {
    if !(total > 0.0 && own > 0.0 && base > 0.0) {
        return 0;
    }
    (base * (own / total).min(1.0) * level_factor(victim_level, own_level)).round() as u32
}

pub fn player_xp_base(level: u32) -> f32 {
    30.0 * level.max(1) as f32
}

pub fn monster_xp_base(tier: LootTier, level: u32) -> f32 {
    let worth = match tier {
        LootTier::Common => 1.0,
        LootTier::Elite => 3.0,
        LootTier::Boss => 12.0,
    };
    10.0 * level.max(1) as f32 * worth
}

/// A player's health before gear.
pub fn player_max_hp(class: ClassId, level: u32) -> f32 {
    kit(class).max_hp * (1.0 + HP_PER_LEVEL * level.saturating_sub(1) as f32)
}

/// A player's damage multiplier before gear.
pub fn player_power(level: u32) -> f32 {
    1.0 + DAMAGE_PER_LEVEL * level.saturating_sub(1) as f32
}

/// Adds `amount` and levels up as far as it goes; returns the levels gained. XP keeps counting at
/// the cap, where it still orders the leaderboard.
pub fn gain_xp(level: &mut u32, xp: &mut u32, amount: u32) -> u32 {
    *xp = xp.saturating_add(amount);
    let mut gained = 0;
    while *level < LEVEL_CAP && *xp >= xp_to_next(*level) {
        *xp -= xp_to_next(*level);
        *level += 1;
        gained += 1;
    }
    gained
}
```

(plus the tests from Step 1) and add `pub mod progress;` to `crates/game/src/lib.rs`.

- [ ] **Step 4: Progression in the world**

In `crates/game/src/world/fighter.rs`: add the field `/// Resource regained per second.` `pub regen: f32,` initialised to `RESOURCE_REGEN` in `Fighter::new`, and use it in `recover`: `self.resource = (self.resource + self.regen * dt).min(MAX_RESOURCE);`.

Create `crates/game/src/world/progression.rs`:

```rust
//! XP and levels: who hurt whom, who gets what for a kill, and what levels and gear make of a player.

use std::collections::BTreeMap;

use fightworld_protocol::{Body, EntityId, EntityInfo, Event};

use super::World;
use crate::combat::defs::{MAX_RESOURCE, RESOURCE_REGEN};
use crate::movement::TICK_DT;
use crate::progress::{
    COMBAT_MEMORY, gain_xp, monster_xp_base, player_max_hp, player_power, player_xp_base, xp_share,
};

/// Who has hurt a fighter lately, and how much.
#[derive(Default)]
pub(super) struct DamageLog {
    /// Damage dealt by each player.
    pub by: BTreeMap<EntityId, f32>,
    /// Seconds since anyone or anything last hurt the fighter.
    pub quiet: f32,
}

impl World {
    /// Notes damage done to `target`; only damage from players counts toward XP.
    pub(super) fn remember(&mut self, source: Option<EntityId>, target: EntityId, amount: f32) {
        let player = source.filter(|s| *s != target && self.pilots.contains_key(s));
        let log = self.damage_log.entry(target).or_default();
        log.quiet = 0.0;
        if let Some(player) = player {
            *log.by.entry(player).or_default() += amount;
        }
    }

    /// Forgets the attackers of fighters left alone for `COMBAT_MEMORY` seconds, and of the gone.
    pub(super) fn forget_old_damage(&mut self) {
        let fighters = &self.fighters;
        self.damage_log.retain(|id, log| {
            log.quiet += TICK_DT;
            log.quiet < COMBAT_MEMORY && fighters.contains_key(id)
        });
    }

    /// Shares a slain fighter's worth among the players who hurt it.
    pub(super) fn award_xp(&mut self, victim: EntityId) {
        let Some(log) = self.damage_log.remove(&victim) else { return };
        let Some(v) = self.fighters.get(&victim) else { return };
        let base = match self.brains.get(&victim) {
            Some(brain) => monster_xp_base(brain.def.loot, v.level),
            None => player_xp_base(v.level),
        };
        let victim_level = v.level;
        let total: f32 = log.by.values().sum();
        for (&player, &dealt) in &log.by {
            let Some(own_level) = self.fighters.get(&player).map(|f| f.level) else { continue };
            self.grant_xp(player, xp_share(base, dealt, total, victim_level, own_level));
        }
    }

    /// Adds XP to a player, levelling them up as far as it goes. A level-up restores health and resource.
    pub fn grant_xp(&mut self, id: EntityId, amount: u32) {
        let (Some(f), Some(pilot)) = (self.fighters.get_mut(&id), self.pilots.get_mut(&id)) else { return };
        if gain_xp(&mut f.level, &mut pilot.xp, amount) == 0 {
            return;
        }
        let level = f.level;
        self.refresh_stats(id);
        if let Some(f) = self.fighters.get_mut(&id)
            && f.alive()
        {
            f.hp = f.max_hp;
            f.resource = MAX_RESOURCE;
        }
        self.events.push(Event::LevelUp { id, level });
        self.changed.insert(id);
    }

    /// Recomputes a player's health, damage and regeneration from their level and what they wear.
    /// Health gained from a higher maximum is added; a lower maximum only caps it.
    pub(super) fn refresh_stats(&mut self, id: EntityId) {
        let (Some(f), Some(pilot)) = (self.fighters.get_mut(&id), self.pilots.get(&id)) else { return };
        let Body::Player { appearance } = f.body else { return };
        let bonus = pilot.inventory.bonus();
        let old_max = f.max_hp;
        f.max_hp = (player_max_hp(appearance.class, f.level) + bonus.health).max(1.0);
        f.power = player_power(f.level) * (1.0 + bonus.damage);
        f.regen = RESOURCE_REGEN + bonus.regen;
        if f.alive() {
            f.hp = (f.hp + (f.max_hp - old_max).max(0.0)).min(f.max_hp);
        }
    }

    /// A player who slays another player counts a kill.
    pub(super) fn count_kill(&mut self, killer: Option<EntityId>, victim: EntityId) {
        if self.pilots.contains_key(&victim)
            && let Some(killer) = killer
            && let Some(pilot) = self.pilots.get_mut(&killer)
        {
            pilot.kills += 1;
        }
    }

    /// Players whose level or held gear changed since the last call.
    pub fn drain_changed(&mut self) -> Vec<EntityInfo> {
        std::mem::take(&mut self.changed).into_iter().filter_map(|id| self.info(id)).collect()
    }

    /// Players this player has slain.
    pub fn kills(&self, id: EntityId) -> Option<u32> {
        self.pilots.get(&id).map(|p| p.kills)
    }
}
```

In `crates/game/src/world/mod.rs`:

- `mod progression;` and `use progression::DamageLog;`; import `BTreeSet`, `Inventory` (`crate::items::inventory::Inventory`), `xp_to_next` (`crate::progress::xp_to_next`).
- `Pilot` gains:
  ```rust
      xp: u32,
      /// Players this one has slain.
      kills: u32,
      inventory: Inventory,
  ```
- `World` gains (initialised with `BTreeMap::new()` / `BTreeSet::new()`):
  ```rust
      /// Who has hurt each fighter lately.
      damage_log: BTreeMap<EntityId, DamageLog>,
      /// Players whose level or held gear changed since the last `drain_changed`.
      changed: BTreeSet<EntityId>,
  ```
- `add_player` builds the pilot with `xp: 0, kills: 0, inventory: Inventory::starter(appearance.class)` and calls `self.refresh_stats(id);` after inserting both maps.
- `tick` calls `self.forget_old_damage();` after `self.step_deployables();`.
- `info` and `infos` fill held gear from the inventory:
  ```rust
      pub fn info(&self, id: EntityId) -> Option<EntityInfo> {
          let mut info = self.fighters.get(&id)?.info(id);
          if let Some(pilot) = self.pilots.get(&id) {
              info.weapon = pilot.inventory.weapon;
              info.offhand = pilot.inventory.offhand;
          }
          Some(info)
      }

      pub fn infos(&self) -> Vec<EntityInfo> {
          self.fighters.keys().filter_map(|&id| self.info(id)).collect()
      }
  ```
- `self_state` fills progress:
  ```rust
      pub fn self_state(&self, id: EntityId) -> Option<SelfState> {
          let (f, pilot) = (self.fighters.get(&id)?, self.pilots.get(&id)?);
          Some(SelfState {
              resource: f.resource,
              cooldowns: f.cooldowns,
              speed_factor: f.speed_factor(),
              level: f.level,
              xp: pilot.xp,
              xp_next: xp_to_next(f.level),
              potion_cooldown: 0.0,
          })
      }
  ```
- Test support: `set_level` gets the doc comment `/// Sets the level and nothing else: stats stay as they were. For tests.`; add
  ```rust
      /// Damage from `source` as if one of its attacks had landed. For tests.
      pub fn hit(&mut self, source: EntityId, target: EntityId, amount: f32) {
          self.damage(Some(source), target, amount);
      }
  ```
- The unit test `info_reports_sanitised_name_look_and_health` now expects `level: 1, weapon: Some(starter_weapon(ClassId::Druid)), offhand: Some(starter_offhand(ClassId::Druid))` (import both from `crate::items::defs` inside the test module).

In `crates/game/src/world/combat.rs`, `damage` notes the hit and hands deaths to a new `kill`:

```rust
    /// Takes health from a target, honouring blocks, and handles the death that may follow.
    pub(super) fn damage(&mut self, source: Option<EntityId>, target: EntityId, amount: f32) {
        let Some(f) = self.fighters.get_mut(&target) else { return };
        if !f.targetable() {
            return;
        }
        let amount = if f.statuses.has(StatusKind::Block) { amount * BLOCK_FACTOR } else { amount };
        let amount = amount.round().max(1.0).min(f.hp.ceil());
        f.hp = (f.hp - amount).max(0.0);
        let (x, z, died) = (f.x, f.z, f.hp <= 0.0);
        self.events.push(Event::Damage { target, amount: amount as u16, x, z });
        self.remember(source, target, amount);
        if died {
            self.kill(target, source);
        } else if let Some(source) = source
            && self.pilots.contains_key(&source)
            && let Some(brain) = self.brains.get_mut(&target)
            && brain.target.is_none()
        {
            // A monster hit by a player while it fights nobody turns on them, however far away they are.
            brain.target = Some(source);
        }
    }

    /// Everything a death sets off: the fall, the credit and the XP.
    pub(super) fn kill(&mut self, target: EntityId, source: Option<EntityId>) {
        let player = self.pilots.contains_key(&target);
        if let Some(f) = self.fighters.get_mut(&target) {
            f.hp = 0.0;
            f.die(if player { RESPAWN_SECONDS } else { CORPSE_SECONDS });
        }
        if let Some(pilot) = self.pilots.get_mut(&target) {
            pilot.inputs.clear();
        }
        if let Some(brain) = self.brains.get_mut(&target) {
            brain.target = None;
        }
        // A killer who has left the world gets no credit.
        let killer = source.filter(|s| *s != target && self.fighters.contains_key(s));
        self.events.push(Event::Died { id: target, killer });
        self.award_xp(target);
        self.count_kill(killer, target);
    }
```

- [ ] **Step 5: Run tests**

Run: `cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass, including every existing combat, monster and spawning test.

- [ ] **Step 6: Commit**

```bash
git add crates/game
git commit -m "Start at level 1 and level up on XP shared by damage dealt"
```

---
### Task 4: Loot on the ground, orders and potions

**Files:**
- Create: `crates/game/src/world/drops.rs`
- Modify: `crates/game/src/world/mod.rs`, `crates/game/src/world/combat.rs`
- Test: `crates/game/tests/loot.rs` (create)

**Interfaces:**
- Consumes: `Inventory`, `monster_loot`, `death_losses`, `item`, `ItemKind` (Task 2); `World::kill`, `refresh_stats`, `changed` (Task 3).
- Produces:
  - `world::{DROP_SECONDS = 120.0, PICKUP_RANGE = 2.5, POTION_COOLDOWN = 8.0}`; `world::Order::{PickUp, Equip(u8), Unequip(EquipSlot), Drop(u8), UsePotion(PotionKind)}`
  - `World::order(id, Order)`, `World::drop_events() -> Vec<Event>` (a `Dropped` for everything on the ground, for joiners), `World::inventory(id) -> Option<InventoryView>`, `World::drain_inventories() -> Vec<(EntityId, InventoryView)>`
  - test support `World::give(id, item, count) -> u8` (leftover), `World::give_gold(id, gold)`
  - `self_state().potion_cooldown` is real; `Pilot::potion_cooldown`
  - crate-internal: `World::drop_loot(victim)` (called from `kill`), `World::step_drops()`, fields `drops`, `dirty`

- [ ] **Step 1: Write the failing tests**

Create `crates/game/tests/loot.rs`:

```rust
use fightworld_game::items::defs::{find, starter_offhand, starter_weapon};
use fightworld_game::map::WorldMap;
use fightworld_game::world::{DROP_SECONDS, MoveInput, Order, POTION_COOLDOWN, World};
use fightworld_protocol::{
    Action, Appearance, ClassId, EntityId, EntityState, EquipSlot, Event, INVENTORY_SLOTS, InventoryView, ItemStack,
    MonsterKind, PotionKind,
};

fn world() -> World {
    World::new(WorldMap::empty(250.0))
}

fn join(w: &mut World, class: ClassId, x: f32, z: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.place(id, x, z, 0.0);
    w.end_protection(id);
    id
}

fn id(key: &str) -> u16 {
    find(key).unwrap()
}

fn state(w: &World, id: EntityId) -> EntityState {
    w.states().into_iter().find(|s| s.id == id).unwrap()
}

fn bag(w: &World, id: EntityId) -> InventoryView {
    w.inventory(id).unwrap()
}

/// (drop id, x, z, gold, item, count) of every `Dropped` event.
fn dropped(events: &[Event]) -> Vec<(u32, f32, f32, u32, Option<u16>, u8)> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Dropped { id, x, z, gold, item, count } => Some((id, x, z, gold, item, count)),
            _ => None,
        })
        .collect()
}

#[test]
fn slain_monsters_leave_gold_at_the_body_and_bosses_leave_more() {
    let mut w = world();
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 10.0, 0.0, 5);
    let golem = w.add_monster(MonsterKind::SkeletonGolem, 40.0, 0.0, 5);
    w.drain_events();
    w.strike(minion, 1e6);
    let drops = dropped(&w.drain_events());
    let gold: Vec<_> = drops.iter().filter(|d| d.3 > 0).collect();
    assert_eq!(gold.len(), 1);
    assert_eq!((gold[0].1, gold[0].2), (10.0, 0.0));
    w.strike(golem, 1e6);
    let boss = dropped(&w.drain_events());
    assert_eq!(boss.iter().filter(|d| d.4.is_some()).count(), 4);
    for d in boss.iter().filter(|d| d.4.is_some()) {
        assert!((d.1 - 40.0).hypot(d.2) <= 1.5, "items lie around the body");
    }
    assert_eq!(dropped(&w.drop_events()).len(), drops.len() + boss.len(), "joiners are told what lies about");
}

#[test]
fn picking_up_takes_the_nearest_drop_within_reach() {
    let mut w = world();
    let me = join(&mut w, ClassId::Knight, 0.0, 0.0);
    let them = join(&mut w, ClassId::Knight, 30.0, 0.0);
    w.give_gold(them, 41);
    w.give(them, id("gem"), 1);
    w.order(them, Order::Drop(0));
    w.drain_events();
    w.order(me, Order::PickUp);
    assert_eq!(bag(&w, me).slots[0], None, "too far away");
    w.place(me, 29.0, 0.0, 0.0);
    w.order(me, Order::PickUp);
    assert_eq!(bag(&w, me).slots[0], Some(ItemStack { item: id("gem"), count: 1 }));
    assert_eq!(bag(&w, them).slots[0], None);
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::DropGone { .. })));
    let changed: Vec<EntityId> = w.drain_inventories().into_iter().map(|(id, _)| id).collect();
    assert!(changed.contains(&me) && changed.contains(&them));
}

#[test]
fn a_full_bag_leaves_items_on_the_ground() {
    let mut w = world();
    let me = join(&mut w, ClassId::Rogue, 0.0, 0.0);
    w.give(me, id("small_gem"), 1);
    w.order(me, Order::Drop(0));
    for _ in 0..INVENTORY_SLOTS {
        w.give(me, id("copper_bar"), 5);
    }
    w.drain_events();
    w.order(me, Order::PickUp);
    assert!(!w.drain_events().iter().any(|e| matches!(e, Event::DropGone { .. })));
    assert_eq!(dropped(&w.drop_events()).len(), 1);
}

#[test]
fn drops_crumble_after_two_minutes() {
    let mut w = world();
    let me = join(&mut w, ClassId::Mage, 0.0, 0.0);
    w.give(me, id("gem"), 1);
    w.order(me, Order::Drop(0));
    for _ in 0..((DROP_SECONDS - 1.0) * 20.0) as u32 {
        w.tick();
    }
    assert_eq!(w.drop_events().len(), 1);
    w.drain_events();
    for _ in 0..40 {
        w.tick();
    }
    assert!(w.drop_events().is_empty());
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::DropGone { .. })));
}

#[test]
fn wearing_better_gear_shows_and_hits_harder() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0);
    let dummy = join(&mut w, ClassId::Knight, 0.0, 2.0);
    w.give(knight, id("knight_blade"), 1);
    w.drain_changed();
    w.order(knight, Order::Equip(0));
    assert_eq!(w.info(knight).unwrap().weapon, Some(id("knight_blade")));
    assert_eq!(bag(&w, knight).slots[0], Some(ItemStack { item: starter_weapon(ClassId::Knight), count: 1 }));
    assert!(w.drain_changed().iter().any(|info| info.id == knight));
    w.drain_events();
    w.queue_input(knight, MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action: Action::Attack });
    for _ in 0..10 {
        w.tick();
    }
    // Slash does 14; a Rare weapon adds 15%.
    assert!(w.drain_events().contains(&Event::Damage { target: dummy, amount: 16, x: 0.0, z: 2.0 }));
    w.give(knight, id("tower_shield"), 1);
    let before = w.info(knight).unwrap().max_hp;
    w.order(knight, Order::Equip(1));
    assert_eq!(w.info(knight).unwrap().max_hp, before + 20);
}

#[test]
fn orders_that_make_no_sense_change_nothing() {
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 0.0, 0.0);
    w.give(mage, id("knight_blade"), 1);
    w.give(mage, id("health_potion"), 1);
    let before = bag(&w, mage);
    for order in [
        Order::Equip(0),
        Order::Equip(1),
        Order::Equip(9),
        Order::Equip(200),
        Order::Drop(9),
        Order::Drop(255),
        Order::Unequip(EquipSlot::Trinket),
        Order::PickUp,
    ] {
        w.order(mage, order);
    }
    assert_eq!(bag(&w, mage), before);
    w.order(999, Order::PickUp);
    w.strike(mage, 1e6);
    w.order(mage, Order::Drop(0));
    w.order(mage, Order::UsePotion(PotionKind::Health));
    assert!(bag(&w, mage).slots.iter().flatten().count() <= before.slots.iter().flatten().count());
    assert_eq!(w.self_state(mage).unwrap().potion_cooldown, 0.0, "the dead drink nothing");
}

#[test]
fn potions_heal_and_share_a_cooldown() {
    let mut w = world();
    let me = join(&mut w, ClassId::Knight, 0.0, 0.0);
    w.give(me, id("health_potion"), 2);
    w.give(me, id("resource_potion"), 1);
    w.strike(me, 80.0);
    w.order(me, Order::UsePotion(PotionKind::Health));
    assert_eq!(state(&w, me).hp, 110);
    assert_eq!(w.self_state(me).unwrap().potion_cooldown, POTION_COOLDOWN);
    w.order(me, Order::UsePotion(PotionKind::Health));
    assert_eq!(state(&w, me).hp, 110, "not again so soon");
    w.order(me, Order::UsePotion(PotionKind::Resource));
    assert_eq!(bag(&w, me).slots[1], Some(ItemStack { item: id("resource_potion"), count: 1 }), "nor another kind");
    // One tick more than the cooldown, so rounding cannot leave a sliver of it.
    for _ in 0..=(POTION_COOLDOWN * 20.0) as u32 {
        w.tick();
    }
    w.order(me, Order::UsePotion(PotionKind::Health));
    assert_eq!(state(&w, me).hp, 140, "never above the maximum");
    assert_eq!(bag(&w, me).slots[0], None);
}

#[test]
fn unequipping_needs_room() {
    let mut w = world();
    let me = join(&mut w, ClassId::Druid, 0.0, 0.0);
    for _ in 0..INVENTORY_SLOTS {
        w.give(me, id("silver_bar"), 5);
    }
    w.order(me, Order::Unequip(EquipSlot::OffHand));
    assert_eq!(bag(&w, me).offhand, Some(starter_offhand(ClassId::Druid)));
}

#[test]
fn dying_players_drop_half_their_gold_half_their_bags_and_some_gear() {
    let mut w = world();
    let victim = join(&mut w, ClassId::Knight, 0.0, 0.0);
    w.give_gold(victim, 101);
    for key in ["gem", "fang", "copper_bar", "lucky_coin"] {
        w.give(victim, id(key), 1);
    }
    w.give(victim, id("dawnblade"), 1);
    w.order(victim, Order::Equip(4));
    w.drain_events();
    w.drain_inventories();
    w.strike(victim, 1e6);
    let drops = dropped(&w.drain_events());
    assert!(drops.contains(&(drops[0].0, 0.0, 0.0, 50, None, 0)), "half the gold, where they fell");
    let after = bag(&w, victim);
    assert_eq!(after.gold, 51);
    let bags_left = after.slots.iter().flatten().count();
    let worn_lost = drops.iter().filter(|d| d.4.is_some()).count() - (5 - bags_left);
    assert_eq!(bags_left, 2, "five filled slots: three lost");
    assert!((1..=2).contains(&worn_lost));
    assert!(after.weapon.is_some());
    assert!(w.drain_inventories().iter().any(|(id, _)| *id == victim));
}
```

Run: `cargo test -p fightworld-game --test loot`
Expected: compile errors (`Order`, `DROP_SECONDS`, `give` … not found).

- [ ] **Step 2: Implement drops and orders**

Create `crates/game/src/world/drops.rs`:

```rust
//! Things on the ground and what players do with their belongings: pick up, wear, drop, drink.

use std::f32::consts::TAU;

use fightworld_protocol::{Body, EntityId, EquipSlot, Event, InventoryView, ItemId, ItemStack, PotionKind};

use super::World;
use crate::combat::defs::MAX_RESOURCE;
use crate::items::loot::{death_losses, monster_loot};
use crate::movement::TICK_DT;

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

/// What a player asks to do with their belongings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Order {
    PickUp,
    Equip(u8),
    Unequip(EquipSlot),
    Drop(u8),
    UsePotion(PotionKind),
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
    fn scatter(&mut self, x: f32, z: f32, gold: u32, stacks: Vec<ItemStack>) {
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
        let losses = death_losses(&mut self.rng, &mut pilot.inventory, appearance.class);
        if held != (pilot.inventory.weapon, pilot.inventory.offhand) {
            self.changed.insert(victim);
        }
        self.dirty.insert(victim);
        self.refresh_stats(victim);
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
        let (x, z) = (f.x, f.z);
        let Some(pilot) = self.pilots.get_mut(&id) else { return };
        let held = (pilot.inventory.weapon, pilot.inventory.offhand);
        let changed = match order {
            Order::PickUp => return self.pick_up(id, x, z),
            Order::Equip(slot) => pilot.inventory.equip(usize::from(slot), appearance.class),
            Order::Unequip(slot) => pilot.inventory.unequip(slot),
            Order::Drop(slot) => match pilot.inventory.take(usize::from(slot)) {
                Some(stack) => {
                    self.put_on_ground(x, z, 0, Some(stack));
                    true
                }
                None => false,
            },
            Order::UsePotion(kind) => return self.drink(id, kind),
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
        self.refresh_stats(id);
    }

    /// Takes the nearest drop within reach, if it fits.
    fn pick_up(&mut self, id: EntityId, x: f32, z: f32) {
        let nearest = self
            .drops
            .iter()
            .enumerate()
            .map(|(i, d)| ((d.x - x).hypot(d.z - z), i))
            .filter(|(distance, _)| *distance <= PICKUP_RANGE)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let (Some((_, i)), Some(pilot)) = (nearest, self.pilots.get_mut(&id)) else { return };
        let drop = &self.drops[i];
        if let Some(stack) = drop.stack {
            let mut probe = pilot.inventory.clone();
            if probe.add(stack.item, stack.count) > 0 {
                return;
            }
            pilot.inventory = probe;
        }
        pilot.inventory.add_gold(drop.gold);
        let gone = self.drops.swap_remove(i);
        self.events.push(Event::DropGone { id: gone.id });
        self.dirty.insert(id);
    }

    fn drink(&mut self, id: EntityId, kind: PotionKind) {
        let (Some(f), Some(pilot)) = (self.fighters.get_mut(&id), self.pilots.get_mut(&id)) else { return };
        if pilot.potion_cooldown > 0.0 {
            return;
        }
        let Some(amount) = pilot.inventory.take_potion(kind) else { return };
        match kind {
            PotionKind::Health => f.hp = (f.hp + amount).min(f.max_hp),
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
        self.pilots.get(&id).map(|p| p.inventory.view())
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
```

In `crates/game/src/world/mod.rs`:

- `mod drops;`, `use drops::GroundDrop;`, `pub use drops::{DROP_SECONDS, Order, PICKUP_RANGE, POTION_COOLDOWN};`.
- `Pilot` gains `/// Seconds before another potion may be drunk.` `potion_cooldown: f32,` (0.0 in `add_player`).
- `World` gains `drops: Vec<GroundDrop>,` and `/// Players whose belongings changed since the last drain_inventories.` `dirty: BTreeSet<EntityId>,` (empty in `new`).
- `step_player`, right after `f.recover(TICK_DT);`: `pilot.potion_cooldown = (pilot.potion_cooldown - TICK_DT).max(0.0);`.
- `tick` calls `self.step_drops();` after `self.step_deployables();`.
- `self_state` sets `potion_cooldown: pilot.potion_cooldown`.

In `crates/game/src/world/combat.rs`, `kill` ends with `self.drop_loot(target);` after `count_kill`.

- [ ] **Step 3: Run tests**

Run: `cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass.

- [ ] **Step 4: Commit**

```bash
git add crates/game
git commit -m "Drop loot on death, and let players pick up, wear, drop and drink"
```

---
### Task 5: Saved progress, the disconnect grace and forfeits

**Files:**
- Create: `crates/game/src/world/leaving.rs`
- Modify: `crates/game/src/world/mod.rs`, `crates/game/src/world/combat.rs`
- Test: `crates/game/tests/leaving.rs` (create)

**Interfaces:**
- Consumes: `Inventory` (Task 2); `LEVEL_CAP` (Task 3); `World::kill`, `refresh_stats`, `damage_log` (Task 3); `drop_loot` (Task 4).
- Produces:
  - `world::Progress { level: u32, xp: u32, kills: u32, inventory: Inventory }` with `Progress::new(class)`
  - `world::{LINGER_SECONDS = 10.0, LOW_HEALTH = 0.2}`
  - `World::join(name, appearance, progress) -> EntityId` (level clamped to `1..=LEVEL_CAP`); `add_player(name, appearance)` is `join(…, Progress::new(class))`
  - `World::progress(id) -> Option<Progress>`, `World::set_linger(secs)`, `World::disconnect(id)`, `World::reconnect(id) -> bool`, `World::lingering(id) -> bool`, `World::leave(id)`, `World::drain_departed() -> Vec<(EntityId, Progress)>` (removes them from the world)

- [ ] **Step 1: Write the failing tests**

Create `crates/game/tests/leaving.rs`:

```rust
use fightworld_game::items::defs::find;
use fightworld_game::items::inventory::Inventory;
use fightworld_game::map::WorldMap;
use fightworld_game::progress::LEVEL_CAP;
use fightworld_game::world::{LINGER_SECONDS, MoveInput, Progress, World};
use fightworld_protocol::{Action, Appearance, ClassId, EntityId, Event, FLAG_DEAD};

fn world() -> World {
    World::new(WorldMap::empty(250.0))
}

fn look(class: ClassId) -> Appearance {
    Appearance { class, color_scheme: 0, show_headgear: true, show_back: true }
}

fn join(w: &mut World, class: ClassId) -> EntityId {
    let id = w.add_player("P", look(class));
    w.end_protection(id);
    id
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

fn dead(w: &World, id: EntityId) -> bool {
    w.states().iter().any(|s| s.id == id && s.flags & FLAG_DEAD != 0)
}

fn rich_progress() -> Progress {
    let mut inventory = Inventory::starter(ClassId::Knight);
    inventory.gold = 500;
    inventory.add(find("gem").unwrap(), 3);
    inventory.weapon = find("dawnblade");
    Progress { level: 7, xp: 120, kills: 4, inventory }
}

#[test]
fn joining_restores_saved_progress() {
    let mut w = world();
    let id = w.join("Ada", look(ClassId::Knight), rich_progress());
    let info = w.info(id).unwrap();
    assert_eq!(info.level, 7);
    assert_eq!(info.weapon, find("dawnblade"));
    // 140 × (1 + 0.06 × 6) = 190.4
    assert_eq!(info.max_hp, 190);
    assert_eq!(w.self_state(id).unwrap().xp, 120);
    assert_eq!(w.kills(id), Some(4));
    assert_eq!(w.progress(id), Some(rich_progress()));
    let silly = w.join("Bo", look(ClassId::Mage), Progress { level: 999, ..Progress::new(ClassId::Mage) });
    assert_eq!(w.info(silly).unwrap().level, LEVEL_CAP);
    let zero = w.join("Cy", look(ClassId::Mage), Progress { level: 0, ..Progress::new(ClassId::Mage) });
    assert_eq!(w.info(zero).unwrap().level, 1);
}

#[test]
fn a_disconnected_character_stands_vulnerable_then_dies_and_departs() {
    let mut w = world();
    let id = w.join("Ada", look(ClassId::Knight), rich_progress());
    w.end_protection(id);
    w.disconnect(id);
    assert!(w.lingering(id));
    w.strike(id, 10.0);
    assert!(w.states().iter().any(|s| s.id == id && s.hp == 181), "it can still be hurt");
    run(&mut w, LINGER_SECONDS - 1.0);
    assert!(w.drain_departed().is_empty());
    w.drain_events();
    run(&mut w, 1.5);
    let events = w.drain_events();
    assert!(events.contains(&Event::Died { id, killer: None }));
    assert!(events.iter().any(|e| matches!(e, Event::Dropped { gold: 250, .. })));
    let departed = w.drain_departed();
    assert_eq!(departed.len(), 1);
    let (gone, progress) = &departed[0];
    assert_eq!(*gone, id);
    assert_eq!(progress.inventory.gold, 250, "saved with its losses");
    assert_eq!(progress.level, 7);
    assert!(w.info(id).is_none(), "and gone from the world");
    assert!(w.drain_departed().is_empty());
}

#[test]
fn reconnecting_in_time_resumes_the_character() {
    let mut w = world();
    let id = join(&mut w, ClassId::Rogue);
    for seq in 1..=5 {
        w.queue_input(id, MoveInput { seq, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::None });
    }
    run(&mut w, 1.0);
    assert_eq!(w.last_input_seq(id), Some(5));
    w.disconnect(id);
    run(&mut w, LINGER_SECONDS - 2.0);
    assert!(w.reconnect(id));
    assert!(!w.lingering(id));
    assert_eq!(w.last_input_seq(id), Some(0), "the new connection counts its inputs from the start");
    run(&mut w, 5.0);
    assert!(w.drain_departed().is_empty());
    assert!(!dead(&w, id));
    assert!(!w.reconnect(id), "nothing to resume when it never left");
}

#[test]
fn leaving_with_health_to_spare_pays_attackers_nothing() {
    let mut w = world();
    let attacker = join(&mut w, ClassId::Mage);
    let healthy = join(&mut w, ClassId::Knight);
    let wounded = join(&mut w, ClassId::Knight);
    w.hit(attacker, healthy, 100.0);
    w.leave(healthy);
    w.tick();
    assert_eq!(w.self_state(attacker).unwrap().xp, 0, "40 of 140 is more than a fifth");
    w.hit(attacker, wounded, 115.0);
    w.leave(wounded);
    w.tick();
    assert_eq!(w.self_state(attacker).unwrap().xp, 30, "25 of 140 is less than a fifth");
    assert_eq!(w.drain_departed().len(), 2);
}

#[test]
fn a_character_killed_while_away_pays_once() {
    let mut w = world();
    let killer = join(&mut w, ClassId::Mage);
    let id = w.join("Ada", look(ClassId::Knight), rich_progress());
    w.end_protection(id);
    w.disconnect(id);
    w.hit(killer, id, 1000.0);
    let first_drops = w.drain_events().iter().filter(|e| matches!(e, Event::Dropped { .. })).count();
    assert!(first_drops > 0);
    // It stays down while away, and is not killed again when the grace runs out.
    run(&mut w, LINGER_SECONDS + 1.0);
    let events = w.drain_events();
    assert!(!events.iter().any(|e| matches!(e, Event::Dropped { .. } | Event::Died { .. } | Event::Respawned { .. })));
    let departed = w.drain_departed();
    assert_eq!(departed[0].1.inventory.gold, 250);
}
```

Run: `cargo test -p fightworld-game --test leaving`
Expected: compile errors (`Progress`, `join`, `disconnect` … not found).

- [ ] **Step 2: Implement leaving**

Create `crates/game/src/world/leaving.rs`:

```rust
//! Coming and going: joining with saved progress, the grace after a disconnect, and forfeits.

use std::collections::VecDeque;

use fightworld_protocol::{Appearance, Body, ClassId, EntityId};

use super::fighter::Fighter;
use super::{MAX_INPUTS_PER_TICK, Pilot, SPAWN_PROTECTION_SECONDS, SPAWN_RADIUS, World, sanitize_name};
use crate::combat::status::StatusKind;
use crate::items::inventory::Inventory;
use crate::map::PLAYER_RADIUS;
use crate::movement::TICK_DT;
use crate::progress::{LEVEL_CAP, player_max_hp};

/// Seconds a disconnected character stays in the world before it is forfeited.
pub const LINGER_SECONDS: f32 = 10.0;
/// A character that leaves the world with no more than this share of its health pays XP to
/// whoever hurt it; with more, they get nothing.
pub const LOW_HEALTH: f32 = 0.2;

/// What lasts of a character between sessions.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub level: u32,
    pub xp: u32,
    pub kills: u32,
    pub inventory: Inventory,
}

impl Progress {
    /// A brand new character of `class`.
    pub fn new(class: ClassId) -> Self {
        Self { level: 1, xp: 0, kills: 0, inventory: Inventory::starter(class) }
    }
}

impl World {
    /// Puts a character into the world with its saved progress.
    pub fn join(&mut self, name: &str, appearance: Appearance, progress: Progress) -> EntityId {
        let id = self.next_id;
        self.next_id += 1;
        let level = progress.level.clamp(1, LEVEL_CAP);
        let mut f = Fighter::new(
            sanitize_name(name),
            Body::Player { appearance },
            level,
            player_max_hp(appearance.class, level),
            PLAYER_RADIUS,
        );
        // Spread arrivals on a small ring so new players do not stack.
        let angle = id as f32 * 2.4;
        (f.x, f.z) = (angle.cos() * SPAWN_RADIUS, angle.sin() * SPAWN_RADIUS);
        f.statuses.add(StatusKind::Invulnerable, SPAWN_PROTECTION_SECONDS);
        self.fighters.insert(id, f);
        self.pilots.insert(
            id,
            Pilot {
                inputs: VecDeque::new(),
                input_credit: MAX_INPUTS_PER_TICK,
                idle_ticks: 0,
                last_input_seq: 0,
                xp: progress.xp,
                kills: progress.kills,
                inventory: progress.inventory,
                potion_cooldown: 0.0,
                linger: None,
            },
        );
        self.refresh_stats(id);
        if let Some(f) = self.fighters.get_mut(&id) {
            f.hp = f.max_hp;
        }
        id
    }

    /// A player's progress as it would be saved now.
    pub fn progress(&self, id: EntityId) -> Option<Progress> {
        let (f, pilot) = (self.fighters.get(&id)?, self.pilots.get(&id)?);
        Some(Progress { level: f.level, xp: pilot.xp, kills: pilot.kills, inventory: pilot.inventory.clone() })
    }

    /// How long disconnected characters stay. Tests shorten it.
    pub fn set_linger(&mut self, secs: f32) {
        self.linger_seconds = secs;
    }

    /// The player's connection is gone; the character stays, standing and vulnerable, for a while.
    pub fn disconnect(&mut self, id: EntityId) {
        let linger = self.linger_seconds;
        if let Some(pilot) = self.pilots.get_mut(&id)
            && pilot.linger.is_none()
        {
            pilot.linger = Some(linger);
            pilot.inputs.clear();
        }
        if let Some(f) = self.fighters.get_mut(&id) {
            f.buffered = None;
            f.moving = false;
        }
    }

    /// The player is back in time: the character is theirs again. Returns false when it was not waiting.
    pub fn reconnect(&mut self, id: EntityId) -> bool {
        let Some(pilot) = self.pilots.get_mut(&id) else { return false };
        if pilot.linger.take().is_none() {
            return false;
        }
        // The new connection numbers its inputs from 1.
        pilot.last_input_seq = 0;
        pilot.inputs.clear();
        true
    }

    pub fn lingering(&self, id: EntityId) -> bool {
        self.pilots.get(&id).is_some_and(|p| p.linger.is_some())
    }

    /// The player quits while in the world: the character dies where it stands and departs.
    pub fn leave(&mut self, id: EntityId) {
        if self.pilots.contains_key(&id) {
            self.forfeit(id);
        }
    }

    /// Counts down disconnected characters and forfeits those whose grace has run out.
    pub(super) fn step_lingering(&mut self) {
        let mut due = Vec::new();
        for (&id, pilot) in &mut self.pilots {
            if let Some(left) = pilot.linger.as_mut() {
                *left -= TICK_DT;
                if *left <= 1e-4 {
                    due.push(id);
                }
            }
        }
        for id in due {
            self.forfeit(id);
        }
    }

    /// Ends a character's session: one still alive dies with the usual losses, and pays XP to its
    /// attackers only if it was nearly dead anyway. It departs at the end of the tick.
    fn forfeit(&mut self, id: EntityId) {
        if let Some(pilot) = self.pilots.get_mut(&id) {
            pilot.linger = None;
        }
        if let Some(f) = self.fighters.get(&id)
            && f.alive()
        {
            if f.hp > LOW_HEALTH * f.max_hp {
                self.damage_log.remove(&id);
            }
            self.kill(id, None);
        }
        if !self.departed.contains(&id) {
            self.departed.push(id);
        }
    }

    /// Characters whose session ended, with their progress to save. They are removed from the world.
    pub fn drain_departed(&mut self) -> Vec<(EntityId, Progress)> {
        let departed = std::mem::take(&mut self.departed);
        departed
            .into_iter()
            .filter_map(|id| {
                let progress = self.progress(id)?;
                self.remove_player(id);
                Some((id, progress))
            })
            .collect()
    }
}
```

In `crates/game/src/world/mod.rs`:

- `mod leaving;` and `pub use leaving::{LINGER_SECONDS, LOW_HEALTH, Progress};`.
- `Pilot` gains `/// Seconds left before a disconnected player's character is forfeited; None while connected.` `linger: Option<f32>,`.
- `World` gains `/// Characters whose session ended this tick.` `departed: Vec<EntityId>,` and `linger_seconds: f32,` (`Vec::new()` and `LINGER_SECONDS` in `new`).
- `add_player` becomes a one-liner (delete its old body):
  ```rust
      /// A brand new character, for tests and tools.
      pub fn add_player(&mut self, name: &str, appearance: Appearance) -> EntityId {
          self.join(name, appearance, Progress::new(appearance.class))
      }
  ```
- `step_player` returns early for a disconnected character, after its death timer: in the dead branch keep counting `dead_for` as now; and before `f.recover(TICK_DT);` add `if pilot.linger.is_some() { f.moving = false; return; }` so it stands still (statuses and cooldowns are frozen with it, which is harmless).
- `tick` calls `self.step_lingering();` after `self.respawn_due();`.
- `remove_player` also clears `self.dirty` and `self.changed` of the id.

In `crates/game/src/world/combat.rs`, `respawn_due` skips characters that are away: in the `due` filter add `&& self.pilots.get(id).is_some_and(|p| p.linger.is_none())` (a character killed while disconnected stays down until it departs).

- [ ] **Step 3: Run tests**

Run: `cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass.

- [ ] **Step 4: Commit**

```bash
git add crates/game
git commit -m "Join with saved progress, linger after a disconnect, and forfeit on quitting"
```

---
### Task 6: Saving progress

**Files:**
- Create: `crates/server/migrations/0003_progress.sql`, `crates/server/src/progress.rs`, `crates/server/src/saver.rs`
- Modify: `crates/server/src/store.rs`, `crates/server/src/lib.rs`
- Test: `crates/server/tests/store.rs`; unit tests in `progress.rs` and `saver.rs`

**Interfaces:**
- Consumes: `Progress`, `Inventory`, `find`, `item`, `starter_weapon`, `LEVEL_CAP` (Tasks 2–5); `name_key`.
- Produces:
  - `store::{StoredItems { slots: Vec<Option<(String, u8)>>, weapon, offhand, trinket: Option<String> }, StoredProgress { level, xp, gold, kills: u32, items: Option<StoredItems> }}` with `StoredProgress::fresh()`
  - `Store::progress(account_id) -> Result<Option<StoredProgress>, StoreError>` (`None` when the account has no character)
  - `Store::save_progress(account_id, name_key: &str, &StoredProgress)` — writes only if the account's character still has that name key
  - `Store::save_character` resets progress
  - `progress::{to_game(&StoredProgress, ClassId) -> Progress, from_game(&Progress) -> StoredProgress}`
  - `saver::{SaveJob::{Save { account_id, name_key, progress }, Flush(oneshot::Sender<()>)}, spawn_saver(Store) -> mpsc::Sender<SaveJob>}`

- [ ] **Step 1: Write the failing tests**

Add to `crates/server/tests/store.rs` (import `fightworld_server::store::{StoredItems, StoredProgress}` and `fightworld_game::world::name_key`):

```rust
#[tokio::test]
async fn progress_is_saved_loaded_and_reset_by_a_new_character() {
    for store in stores().await {
        let account = store.upsert_account("dev", &unique("sub"), "Ada").await.unwrap();
        assert_eq!(store.progress(account.id).await.unwrap(), None, "no character, no progress");
        let name = unique("Hero");
        store.save_character(account.id, &character(&name)).await.unwrap();
        assert_eq!(store.progress(account.id).await.unwrap(), Some(StoredProgress::fresh()));

        let saved = StoredProgress {
            level: 9,
            xp: 77,
            gold: 1234,
            kills: 3,
            items: Some(StoredItems {
                slots: vec![Some(("gem".into(), 2)), None],
                weapon: Some("hunters_bow".into()),
                offhand: None,
                trinket: Some("lucky_coin".into()),
            }),
        };
        store.save_progress(account.id, &name_key(&name), &saved).await.unwrap();
        assert_eq!(store.progress(account.id).await.unwrap(), Some(saved.clone()));

        store.save_character(account.id, &character(&unique("Other"))).await.unwrap();
        assert_eq!(store.progress(account.id).await.unwrap(), Some(StoredProgress::fresh()), "a new character starts afresh");
        // A late save for the replaced character changes nothing.
        store.save_progress(account.id, &name_key(&name), &saved).await.unwrap();
        assert_eq!(store.progress(account.id).await.unwrap(), Some(StoredProgress::fresh()));
    }
}
```

Create `crates/server/src/progress.rs` with the tests below at the end (implementation in Step 3):

```rust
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
        let progress = Progress { level: 12, xp: 345, kills: 6, inventory };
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
        let mut slots: Vec<Option<(String, u8)>> = vec![
            Some(("no_such_item".into(), 1)),
            Some(("health_potion".into(), 9)),
            Some(("gem".into(), 0)),
        ];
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
            }),
        };
        let progress = to_game(&stored, ClassId::Knight);
        let bags = &progress.inventory.slots;
        assert_eq!(progress.level, 30);
        assert_eq!(bags.len(), 16, "only 16 slots are read");
        assert_eq!(bags[1], Some(ItemStack { item: id("health_potion"), count: 5 }), "stacks are cut to size");
        // The unknown item and the empty stack left slots 0 and 2 free; what could not be worn went there.
        assert_eq!(bags[0], Some(ItemStack { item: id("oak_staff"), count: 1 }), "a mage's staff is not a knight's weapon");
        assert_eq!(bags[2], Some(ItemStack { item: id("health_potion"), count: 1 }), "nor is a potion an off-hand");
        assert_eq!(progress.inventory.weapon, Some(starter_weapon(ClassId::Knight)), "a missing weapon is replaced");
        assert_eq!((progress.inventory.offhand, progress.inventory.trinket), (None, None), "unknown items are dropped");
    }
}
```

Run: `cargo test -p fightworld-server`
Expected: compile errors (`StoredProgress`, `progress`, `to_game` … not found).

- [ ] **Step 2: The migration and the store**

Create `crates/server/migrations/0003_progress.sql`:

```sql
-- What a character has earned. A NULL inventory means it still carries the starter kit.
ALTER TABLE characters
    ADD COLUMN level INTEGER NOT NULL DEFAULT 1,
    ADD COLUMN xp BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN gold BIGINT NOT NULL DEFAULT 0,
    ADD COLUMN kills INTEGER NOT NULL DEFAULT 0,
    ADD COLUMN inventory JSONB;
```

In `crates/server/src/store.rs` (add `use serde::{Deserialize, Serialize};`):

```rust
/// The items a character carries, by item key.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct StoredItems {
    /// One entry per bag slot: (item key, count), or null for an empty slot.
    pub slots: Vec<Option<(String, u8)>>,
    pub weapon: Option<String>,
    pub offhand: Option<String>,
    pub trinket: Option<String>,
}

/// A character's earnings as stored.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredProgress {
    pub level: u32,
    pub xp: u32,
    pub gold: u32,
    pub kills: u32,
    /// `None` until the character is first saved: it still carries the starter kit.
    pub items: Option<StoredItems>,
}

impl StoredProgress {
    pub fn fresh() -> Self {
        Self { level: 1, xp: 0, gold: 0, kills: 0, items: None }
    }
}

type ProgressRow = (i32, i64, i64, i32, Option<String>);

/// Reads numbers back defensively: a negative or oversized value becomes 0 or the maximum.
fn progress_from_row((level, xp, gold, kills, inventory): ProgressRow) -> StoredProgress {
    let items = inventory.and_then(|json| match serde_json::from_str(&json) {
        Ok(items) => Some(items),
        Err(error) => {
            // A broken inventory must not lock a player out; they get the starter kit instead.
            tracing::error!("unreadable inventory: {error}");
            None
        }
    });
    StoredProgress {
        level: u32::try_from(level).unwrap_or(1),
        xp: u32::try_from(xp.max(0)).unwrap_or(u32::MAX),
        gold: u32::try_from(gold.max(0)).unwrap_or(u32::MAX),
        kills: u32::try_from(kills).unwrap_or(0),
        items,
    }
}
```

`Memory` gains `progress: HashMap<i64, StoredProgress>`. Add to `impl Store`:

```rust
    /// The progress of the account's character; `None` when it has no character.
    pub async fn progress(&self, account_id: i64) -> Result<Option<StoredProgress>, StoreError> {
        match self {
            Store::Memory(memory) => {
                let memory = memory.lock().unwrap();
                if !memory.characters.contains_key(&account_id) {
                    return Ok(None);
                }
                Ok(Some(memory.progress.get(&account_id).cloned().unwrap_or_else(StoredProgress::fresh)))
            }
            Store::Postgres(pool) => {
                let row: Option<ProgressRow> = sqlx::query_as(
                    "SELECT level, xp, gold, kills, inventory::text FROM characters WHERE account_id = $1",
                )
                .bind(account_id)
                .fetch_optional(pool)
                .await?;
                Ok(row.map(progress_from_row))
            }
        }
    }

    /// Saves progress for the account's character, if that character still goes by `name_key`
    /// (a character replaced in the meantime is left alone).
    pub async fn save_progress(
        &self,
        account_id: i64,
        name_key: &str,
        progress: &StoredProgress,
    ) -> Result<(), StoreError> {
        match self {
            Store::Memory(memory) => {
                let mut memory = memory.lock().unwrap();
                let current = memory.characters.get(&account_id).map(|c| name_key(&c.name));
                if current.as_deref() == Some(name_key) {
                    memory.progress.insert(account_id, progress.clone());
                }
                Ok(())
            }
            Store::Postgres(pool) => {
                let inventory = progress.items.as_ref().map(|items| serde_json::to_string(items).expect("items serialise"));
                sqlx::query(
                    "UPDATE characters SET level = $3, xp = $4, gold = $5, kills = $6, inventory = $7::jsonb, \
                     updated_at = now() WHERE account_id = $1 AND name_key = $2",
                )
                .bind(account_id)
                .bind(name_key)
                .bind(i32::try_from(progress.level).unwrap_or(i32::MAX))
                .bind(i64::from(progress.xp))
                .bind(i64::from(progress.gold))
                .bind(i32::try_from(progress.kills).unwrap_or(i32::MAX))
                .bind(inventory)
                .execute(pool)
                .await?;
                Ok(())
            }
        }
    }
```

`save_character` resets progress: the memory branch calls `memory.progress.remove(&account_id);` after inserting the character; the PostgreSQL `ON CONFLICT … DO UPDATE SET` list gains `level = 1, xp = 0, gold = 0, kills = 0, inventory = NULL,`.

- [ ] **Step 3: Converting progress**

`crates/server/src/progress.rs` (above its tests):

```rust
//! Saved progress names items by key; the game counts them by id. This converts between the two
//! and repairs saves that no longer fit the game.

use fightworld_game::items::defs::{find, item, starter_weapon};
use fightworld_game::items::inventory::Inventory;
use fightworld_game::progress::LEVEL_CAP;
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
                let Some(id) = key.as_deref().and_then(find) else { continue };
                let fits = item(id).is_some_and(|d| d.slot() == Some(slot) && d.wearable_by(class));
                if fits {
                    *inventory.equipped_mut(slot) = Some(id);
                } else {
                    inventory.add(id, 1);
                }
            }
            if inventory.weapon.is_none() {
                inventory.weapon = Some(starter_weapon(class));
            }
            inventory
        }
    };
    inventory.gold = stored.gold;
    Progress { level: stored.level.clamp(1, LEVEL_CAP), xp: stored.xp, kills: stored.kills, inventory }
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
        }),
    }
}
```

- [ ] **Step 4: The saver**

Create `crates/server/src/saver.rs`:

```rust
//! One task writes every save, in the order the game asked for them.

use tokio::sync::{mpsc, oneshot};

use crate::store::{Store, StoredProgress};

pub enum SaveJob {
    Save { account_id: i64, name_key: String, progress: StoredProgress },
    /// Answered once every save sent before it is written.
    Flush(oneshot::Sender<()>),
}

/// Starts the saver. It runs until every sender is dropped.
pub fn spawn_saver(store: Store) -> mpsc::Sender<SaveJob> {
    let (tx, mut rx) = mpsc::channel(1024);
    tokio::spawn(async move {
        while let Some(job) = rx.recv().await {
            match job {
                SaveJob::Save { account_id, name_key, progress } => {
                    if let Err(error) = store.save_progress(account_id, &name_key, &progress).await {
                        tracing::error!("saving account {account_id} failed: {error:?}");
                    }
                }
                SaveJob::Flush(done) => {
                    let _ = done.send(());
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use fightworld_game::world::name_key;
    use fightworld_protocol::{Appearance, Character, ClassId, Gender};

    use super::*;

    #[tokio::test]
    async fn saves_are_written_before_a_flush_is_answered() {
        let store = Store::memory();
        let account = store.upsert_account("dev", "s", "Ada").await.unwrap();
        let look = Appearance { class: ClassId::Mage, color_scheme: 0, show_headgear: true, show_back: true };
        let character = Character { name: "Ada".into(), gender: Gender::They, appearance: look };
        store.save_character(account.id, &character).await.unwrap();
        let saver = spawn_saver(store.clone());
        let progress = StoredProgress { level: 4, ..StoredProgress::fresh() };
        let job = SaveJob::Save { account_id: account.id, name_key: name_key("Ada"), progress: progress.clone() };
        saver.send(job).await.unwrap();
        let (done, flushed) = oneshot::channel();
        saver.send(SaveJob::Flush(done)).await.unwrap();
        flushed.await.unwrap();
        assert_eq!(store.progress(account.id).await.unwrap(), Some(progress));
    }
}
```

In `crates/server/src/lib.rs` add `pub mod progress;` and `pub mod saver;`.

- [ ] **Step 5: Run tests**

Run: `cargo fmt && cargo test -p fightworld-server && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass. Then run the store tests against a real PostgreSQL too: `docker run --rm -d --name fw-test-db -p 5433:5432 -e POSTGRES_PASSWORD=test postgres:17`, wait a few seconds, `TEST_DATABASE_URL=postgres://postgres:test@localhost:5433/postgres cargo test -p fightworld-server --test store`, then `docker stop fw-test-db`. If Docker is unavailable, say so in the report.

- [ ] **Step 6: Commit**

```bash
git add crates/server
git commit -m "Save and load level, XP, gold, kills and items"
```

---
### Task 7: Server — takeovers, the grace, orders and saves

**Files:**
- Modify: `crates/server/src/game_loop.rs` (rewritten), `crates/server/src/ws.rs`, `crates/server/src/lib.rs`, `crates/server/src/main.rs`, `crates/server/src/config.rs`, `crates/server/src/auth.rs`, `crates/server/src/api.rs`
- Test: `crates/server/tests/ws.rs`

**Interfaces:**
- Consumes: `World::{join, order, disconnect, reconnect, leave, drain_departed, drain_changed, drain_inventories, drop_events, inventory, progress, set_linger}`, `Order`, `Progress` (Tasks 3–5); `catalog()` (Task 2); `to_game`, `from_game`, `SaveJob`, `spawn_saver`, `Store::progress` (Task 6).
- Produces:
  - `game_loop::{Command::{Join { account_id, character, progress, out, reply: oneshot::Sender<Joined> }, Input { conn, input }, Order { conn, order }, Leave { conn }, Kick { account_id, reason, forfeit: bool }, SaveAll { reply }}, Joined { id, conn }, GameOptions { monsters, linger_seconds }, spawn_game(map, GameOptions, saves) -> mpsc::Sender<Command>}`
  - `config::Config::linger_seconds: f32` (`LINGER_SECONDS` from the environment; `1.0` in `for_tests`)
  - `lib::{App { router, game }, build(config) -> Result<App, String>}`; `app(config)` still returns the router
  - Behaviour: a second connection takes over the account's character (the old one is told "You signed in from another window."); a closed connection leaves its character lingering; signing out forfeits it; re-rolling removes it without drops; after each tick the loop sends `Spawned`, `Events`, `Despawned` (monsters), `Changed`, each owner's `Inventory`, departures' `Despawned`, then snapshots; it saves a player on death, on departure, every 60 s and on `SaveAll`.

- [ ] **Step 1: Write the failing tests**

In `crates/server/tests/ws.rs`, import `FLAG_DEAD`, and replace `a_second_connection_replaces_the_first` with:

```rust
#[tokio::test]
async fn a_second_connection_takes_over_the_same_character() {
    let server = start().await;
    let (mut first, first_id, cookie) = join(&server, "Ada", ClassId::Knight).await;
    let (mut second, second_id) = connect(&server, &cookie).await;
    assert_eq!(first_id, second_id, "the same character, not a new one");

    let mut told = false;
    while let Some(msg) = recv(&mut first).await {
        if let ServerMsg::Rejected { reason } = msg {
            assert_eq!(reason, "You signed in from another window.");
            told = true;
        }
    }
    assert!(told, "the first connection was closed without an explanation");
    // The first connection closing does not start the grace: well after it would have run out,
    // the character is still there and alive.
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let (_, entities) = snapshot_where(&mut second, |_, e| e.len() == 1).await;
    assert_eq!(entities[0].id, second_id);
    assert_eq!(entities[0].flags & FLAG_DEAD, 0);
}
```

Add:

```rust
/// Reads until the server sends the player's inventory.
async fn inventory(ws: &mut Ws) -> InventoryView {
    loop {
        if let Some(ServerMsg::Inventory { inventory }) = recv(ws).await {
            return inventory;
        }
    }
}

#[tokio::test]
async fn the_catalogue_and_the_starter_kit_arrive_on_joining() {
    let server = start().await;
    let cookie = dev_login(&server, "ada").await;
    save_character(&server, &cookie, &character("Ada", ClassId::Knight)).await;
    let mut ws = open(&server, Some(&cookie)).await.unwrap();
    let Some(ServerMsg::Welcome { items, kit, .. }) = recv(&mut ws).await else { panic!("expected Welcome") };
    assert!(items.len() > 40);
    assert!(items.iter().enumerate().all(|(i, item)| usize::from(item.id) == i));
    assert_eq!(kit.iter().map(|s| s.unlock_level).collect::<Vec<_>>(), [1, 1, 3, 6, 1]);
    let bag = inventory(&mut ws).await;
    assert_eq!(bag.slots.len(), 16);
    let weapon = bag.weapon.expect("a starter weapon");
    assert_eq!(items[usize::from(weapon)].name, "Sword");
}

#[tokio::test]
async fn reconnecting_within_the_grace_resumes_the_same_character() {
    let server = start().await;
    let (ws, id, cookie) = join(&server, "Ada", ClassId::Mage).await;
    drop(ws);
    let (mut again, again_id) = connect(&server, &cookie).await;
    assert_eq!(again_id, id);
    tokio::time::sleep(Duration::from_millis(1500)).await;
    let (_, entities) = snapshot_where(&mut again, |_, e| !e.is_empty()).await;
    assert_eq!(find(&entities, id).flags & FLAG_DEAD, 0, "it did not die at the end of the grace");
}

#[tokio::test]
async fn signing_out_in_the_world_costs_the_death_drops() {
    let server = start().await;
    let (mut ws, _, cookie) = join(&server, "Ada", ClassId::Knight).await;
    assert!(inventory(&mut ws).await.offhand.is_some());
    let response =
        common::client().post(format!("{}/auth/logout", server.http)).header("cookie", &cookie).send().await.unwrap();
    assert_eq!(response.status(), 204);
    expect_closed(&mut ws).await;
    tokio::time::sleep(Duration::from_millis(500)).await;

    // The same dev account signs in again and finds its character poorer: the shield was the only
    // worn item it could lose (a starter weapon is never lost).
    let cookie = dev_login(&server, "Ada").await;
    let (mut ws, _) = connect(&server, &cookie).await;
    let bag = inventory(&mut ws).await;
    assert_eq!(bag.offhand, None);
    assert!(bag.weapon.is_some());
}
```

(Import `InventoryView` from `fightworld_protocol`.) The existing `joiner_is_told_about_existing_players_and_leavers` and `garbage_frame_disconnects_only_that_client` keep their assertions; a dropped player now lingers for the test configuration's 1 second before its `Despawned`, which they wait for.

Run: `cargo test -p fightworld-server --test ws`
Expected: the new tests fail (different ids on takeover, no `Inventory` messages, an empty catalogue).

- [ ] **Step 2: Configuration and app wiring**

`crates/server/src/config.rs`: `Config` gains

```rust
    /// Seconds a disconnected character stays in the world.
    pub linger_seconds: f32,
```

set to `fightworld_game::world::LINGER_SECONDS` in `from_env` and `1.0` in `for_tests`.

`crates/server/src/lib.rs`: replace `app` with

```rust
/// The running server: its routes, and the game loop's command channel.
pub struct App {
    pub router: Router,
    pub game: mpsc::Sender<game_loop::Command>,
}

/// Connects the store, starts the saver and the game loop, and builds the router.
pub async fn build(config: Config) -> Result<App, String> {
    let store = match &config.database_url {
        Some(url) => Store::postgres(url).await.map_err(|error| format!("database: {error:?}"))?,
        None => {
            tracing::warn!("DATABASE_URL is not set: accounts and characters live in memory and are lost on restart");
            Store::memory()
        }
    };
    let map = match config.world_seed {
        Some(seed) => WorldMap::generate(seed),
        None => WorldMap::empty(WORLD_RADIUS),
    };
    let options = GameOptions { monsters: config.world_seed.is_some(), linger_seconds: config.linger_seconds };
    let game = game_loop::spawn_game(map, options, saver::spawn_saver(store.clone()));
    let http = reqwest::Client::builder().build().map_err(|error| format!("http client: {error}"))?;
    let state = AppState {
        game: game.clone(),
        store,
        dev_login: config.dev_login,
        providers: Arc::new(config.providers),
        secure_cookies: config.public_url.starts_with("https://"),
        public_url: config.public_url,
        http,
    };
    let index = config.static_dir.join("index.html");
    let router = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/ws", get(ws::ws_handler))
        .merge(auth::routes(config.dev_login))
        .merge(api::routes())
        .fallback_service(ServeDir::new(&config.static_dir).fallback(ServeFile::new(index)))
        .with_state(state);
    Ok(App { router, game })
}

/// The router alone, for tests.
pub async fn app(config: Config) -> Result<Router, String> {
    Ok(build(config).await?.router)
}
```

(import `game_loop::GameOptions`).

`crates/server/src/main.rs`: use `build`; after `axum::serve(…).with_graceful_shutdown(…).await`, save everyone before exiting:

```rust
    let App { router, game } = match build(config).await {
        Ok(app) => app,
        Err(error) => {
            tracing::error!("could not start: {error}");
            std::process::exit(1);
        }
    };
    // … bind and serve `router` exactly as before …
    let (reply, saved) = tokio::sync::oneshot::channel();
    if game.send(Command::SaveAll { reply }).await.is_ok()
        && tokio::time::timeout(std::time::Duration::from_secs(5), saved).await.is_err()
    {
        tracing::error!("saving everyone at shutdown took too long");
    }
    tracing::info!("saved and stopped");
```

`crates/server/src/auth.rs` (logout): `Command::Kick { account_id: account.id, reason: "You signed out.", forfeit: true }`.
`crates/server/src/api.rs` (save_character): `Command::Kick { account_id: account.id, reason: "Your character changed. Enter the world again.", forfeit: false }`.

- [ ] **Step 3: The game loop**

Replace `crates/server/src/game_loop.rs` with (the `SnapshotAction` logic and its unit tests are unchanged):

```rust
use std::collections::HashMap;
use std::time::Duration;

use fightworld_game::combat::defs::MAX_RESOURCE;
use fightworld_game::items::defs::catalog;
use fightworld_game::map::WorldMap;
use fightworld_game::movement::{PLAYER_SPEED, TICK_DT, TICK_RATE};
use fightworld_game::world::{MoveInput, Order, Progress, World, name_key};
use fightworld_protocol::{Character, EntityId, Event, ItemInfo, ServerMsg, encode};
use tokio::sync::{mpsc, oneshot};
use tokio::time::MissedTickBehavior;

use crate::progress::from_game;
use crate::saver::SaveJob;

pub enum Command {
    Join {
        account_id: i64,
        character: Character,
        progress: Progress,
        out: mpsc::Sender<Vec<u8>>,
        reply: oneshot::Sender<Joined>,
    },
    Input {
        conn: u64,
        input: MoveInput,
    },
    Order {
        conn: u64,
        order: Order,
    },
    /// The connection closed.
    Leave {
        conn: u64,
    },
    /// Ends the account's session, telling its connection why. With `forfeit` the character dies
    /// with the usual losses (signing out); without, it simply goes (it is being replaced).
    Kick {
        account_id: i64,
        reason: &'static str,
        forfeit: bool,
    },
    /// Saves everyone now and answers once the saves are written.
    SaveAll {
        reply: oneshot::Sender<()>,
    },
}

/// What a connection learns on joining: whom it plays, and its own number.
pub struct Joined {
    pub id: EntityId,
    pub conn: u64,
}

pub struct GameOptions {
    /// Whether the world fills itself with monsters.
    pub monsters: bool,
    pub linger_seconds: f32,
}

/// Capacity of each client's outgoing queue.
pub const OUT_QUEUE: usize = 512;
/// Slots kept free for messages that must arrive (world, spawns, combat events); snapshots
/// never use them. Sized so a fight's per-tick events fit for the whole starvation grace.
const SNAPSHOT_RESERVE: usize = 448;
/// Ticks a client may go without room for a snapshot before it is dropped (10 seconds).
const MAX_STARVED_TICKS: u32 = 200;
/// Ticks between saves of everyone online (one minute).
const SAVE_EVERY_TICKS: u32 = 60 * TICK_RATE;

struct Client {
    /// `None` while the player is away and the character lingers.
    out: Option<mpsc::Sender<Vec<u8>>>,
    /// The connection now playing this character; 0 for none.
    conn: u64,
    account_id: i64,
    name_key: String,
    /// Consecutive ticks on which there was no room for a snapshot.
    starved_ticks: u32,
    /// Signed out: the character is dying and departs with the next tick; nobody may take it over.
    leaving: bool,
}

#[derive(Debug, PartialEq)]
enum SnapshotAction {
    Send,
    Skip,
    Drop,
}

/// Snapshots are replaceable, so a client that is still receiving the world or is on a slow
/// link simply misses some; only one that stays behind for a long time is dropped.
fn snapshot_action(free_slots: usize, starved_ticks: u32) -> SnapshotAction {
    if free_slots > SNAPSHOT_RESERVE {
        SnapshotAction::Send
    } else if starved_ticks >= MAX_STARVED_TICKS {
        SnapshotAction::Drop
    } else {
        SnapshotAction::Skip
    }
}

struct Game {
    world: World,
    clients: HashMap<EntityId, Client>,
    next_conn: u64,
    saves: mpsc::Sender<SaveJob>,
    /// The map never changes, so every joiner gets the same bytes.
    world_msg: Vec<u8>,
    items: Vec<ItemInfo>,
}

/// Starts the task that owns the world. Dropping every sender stops it.
pub fn spawn_game(map: WorldMap, options: GameOptions, saves: mpsc::Sender<SaveJob>) -> mpsc::Sender<Command> {
    let (tx, mut rx) = mpsc::channel(1024);
    let world_msg = encode(&ServerMsg::World { world: map.to_world_data() });
    tokio::spawn(async move {
        let mut world = World::new(map);
        world.set_spawning(options.monsters);
        world.set_linger(options.linger_seconds);
        let mut game = Game { world, clients: HashMap::new(), next_conn: 1, saves, world_msg, items: catalog() };
        let mut interval = tokio::time::interval(Duration::from_secs_f32(TICK_DT));
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                cmd = rx.recv() => match cmd {
                    Some(cmd) => game.handle(cmd),
                    None => break,
                },
                _ = interval.tick() => game.step(),
            }
        }
    });
    tx
}

impl Game {
    fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::Join { account_id, character, progress, out, reply } => {
                let joined = self.join(account_id, &character, progress, out);
                let _ = reply.send(joined);
            }
            Command::Input { conn, input } => {
                if let Some(id) = self.playing(conn) {
                    self.world.queue_input(id, input);
                }
            }
            Command::Order { conn, order } => {
                if let Some(id) = self.playing(conn) {
                    self.world.order(id, order);
                }
            }
            Command::Leave { conn } => {
                if let Some(id) = self.playing(conn) {
                    self.disconnect(id);
                }
            }
            Command::Kick { account_id, reason, forfeit } => self.kick(account_id, reason, forfeit),
            Command::SaveAll { reply } => {
                for id in self.clients.keys().copied().collect::<Vec<_>>() {
                    self.save(id);
                }
                let _ = self.saves.try_send(SaveJob::Flush(reply));
            }
        }
    }

    /// The character a connection is playing, if it still is.
    fn playing(&self, conn: u64) -> Option<EntityId> {
        self.clients.iter().find(|(_, c)| c.conn == conn && c.out.is_some()).map(|(&id, _)| id)
    }

    fn character_of(&self, account_id: i64) -> Option<EntityId> {
        self.clients.iter().find(|(_, c)| c.account_id == account_id && !c.leaving).map(|(&id, _)| id)
    }

    fn join(&mut self, account_id: i64, character: &Character, progress: Progress, out: mpsc::Sender<Vec<u8>>) -> Joined {
        let conn = self.next_conn;
        self.next_conn += 1;
        // An account already in the world takes its character over: a second window, or coming
        // back within the grace.
        if let Some(id) = self.character_of(account_id) {
            let client = self.clients.get_mut(&id).expect("found above");
            if let Some(old) = client.out.replace(out) {
                let _ = old.try_send(encode(&ServerMsg::Rejected { reason: "You signed in from another window.".into() }));
            }
            client.conn = conn;
            client.starved_ticks = 0;
            self.world.reconnect(id);
            self.welcome(id, character);
            return Joined { id, conn };
        }
        let id = self.world.join(&character.name, character.appearance, progress);
        let client =
            Client { out: Some(out), conn, account_id, name_key: name_key(&character.name), starved_ticks: 0, leaving: false };
        self.clients.insert(id, client);
        self.welcome(id, character);
        let info = self.world.info(id).expect("player was just added");
        self.broadcast_except(id, &ServerMsg::Spawned { info });
        Joined { id, conn }
    }

    /// Everything a connection needs to start playing `id`.
    fn welcome(&mut self, id: EntityId, character: &Character) {
        let welcome = ServerMsg::Welcome {
            your_id: id,
            tick_rate: TICK_RATE,
            player_speed: PLAYER_SPEED,
            max_resource: MAX_RESOURCE,
            kit: World::kit_info(character.appearance.class),
            items: self.items.clone(),
        };
        let mut messages = vec![encode(&welcome), self.world_msg.clone()];
        let standing: Vec<Event> = self.world.deployed().into_iter().chain(self.world.drop_events()).collect();
        if !standing.is_empty() {
            messages.push(encode(&ServerMsg::Events { events: standing }));
        }
        messages.extend(self.world.infos().into_iter().map(|info| encode(&ServerMsg::Spawned { info })));
        if let Some(inventory) = self.world.inventory(id) {
            messages.push(encode(&ServerMsg::Inventory { inventory }));
        }
        if let Some(out) = self.clients.get(&id).and_then(|c| c.out.as_ref()) {
            for message in messages {
                let _ = out.try_send(message);
            }
        }
    }

    /// The player's connection is gone; their character lingers.
    fn disconnect(&mut self, id: EntityId) {
        if let Some(client) = self.clients.get_mut(&id) {
            client.out = None;
            client.conn = 0;
        }
        self.world.disconnect(id);
    }

    fn kick(&mut self, account_id: i64, reason: &str, forfeit: bool) {
        let Some(id) = self.character_of(account_id) else { return };
        if let Some(client) = self.clients.get_mut(&id) {
            if let Some(out) = client.out.take() {
                let _ = out.try_send(encode(&ServerMsg::Rejected { reason: reason.to_string() }));
            }
            client.conn = 0;
            client.leaving = forfeit;
        }
        if forfeit {
            // It dies where it stands and departs with the next tick, which saves it.
            self.world.leave(id);
        } else {
            self.clients.remove(&id);
            if self.world.remove_player(id) {
                self.broadcast(&ServerMsg::Despawned { id });
            }
        }
    }

    fn step(&mut self) {
        self.world.tick();
        let roster = self.world.drain_roster();
        for info in roster.spawned {
            self.broadcast(&ServerMsg::Spawned { info });
        }
        let events = self.world.drain_events();
        let deaths: Vec<EntityId> = events
            .iter()
            .filter_map(|e| match e {
                Event::Died { id, .. } if self.clients.contains_key(id) => Some(*id),
                _ => None,
            })
            .collect();
        if !events.is_empty() {
            self.broadcast(&ServerMsg::Events { events });
        }
        // After the events, so a monster's death is heard before it goes.
        for id in roster.despawned {
            self.broadcast(&ServerMsg::Despawned { id });
        }
        for info in self.world.drain_changed() {
            self.broadcast(&ServerMsg::Changed { info });
        }
        for (id, inventory) in self.world.drain_inventories() {
            self.send_to(id, &ServerMsg::Inventory { inventory });
        }
        for (id, progress) in self.world.drain_departed() {
            if let Some(client) = self.clients.remove(&id) {
                self.queue_save(&client, &progress);
            }
            self.broadcast(&ServerMsg::Despawned { id });
        }
        for id in deaths {
            self.save(id);
        }
        if self.world.tick_count() % SAVE_EVERY_TICKS == 0 {
            for id in self.clients.keys().copied().collect::<Vec<_>>() {
                self.save(id);
            }
        }
        self.send_snapshots();
    }

    fn save(&self, id: EntityId) {
        if let (Some(client), Some(progress)) = (self.clients.get(&id), self.world.progress(id)) {
            self.queue_save(client, &progress);
        }
    }

    fn queue_save(&self, client: &Client, progress: &Progress) {
        let job = SaveJob::Save {
            account_id: client.account_id,
            name_key: client.name_key.clone(),
            progress: from_game(progress),
        };
        if self.saves.try_send(job).is_err() {
            tracing::error!("save queue full; account {} not saved this time", client.account_id);
        }
    }

    fn send_to(&mut self, id: EntityId, msg: &ServerMsg) {
        let failed = self
            .clients
            .get(&id)
            .and_then(|c| c.out.as_ref())
            .is_some_and(|out| out.try_send(encode(msg)).is_err());
        if failed {
            self.disconnect(id);
        }
    }

    fn broadcast(&mut self, msg: &ServerMsg) {
        self.broadcast_except(0, msg);
    }

    /// Sends to every connected player but `except`; a full or closed queue counts as a disconnect.
    fn broadcast_except(&mut self, except: EntityId, msg: &ServerMsg) {
        let bytes = encode(msg);
        let failed: Vec<EntityId> = self
            .clients
            .iter()
            .filter(|(id, _)| **id != except)
            .filter(|(_, c)| c.out.as_ref().is_some_and(|out| out.try_send(bytes.clone()).is_err()))
            .map(|(&id, _)| id)
            .collect();
        for id in failed {
            self.disconnect(id);
        }
    }

    fn send_snapshots(&mut self) {
        let tick = self.world.tick_count();
        let mut failed = vec![];
        for (&id, client) in self.clients.iter_mut() {
            let Some(out) = client.out.as_ref() else { continue };
            match snapshot_action(out.capacity(), client.starved_ticks) {
                SnapshotAction::Send => {
                    client.starved_ticks = 0;
                    let Some(you) = self.world.self_state(id) else { continue };
                    let msg = ServerMsg::Snapshot {
                        tick,
                        last_input_seq: self.world.last_input_seq(id).unwrap_or(0),
                        you,
                        entities: self.world.states_for(id),
                    };
                    if out.try_send(encode(&msg)).is_err() {
                        failed.push(id);
                    }
                }
                SnapshotAction::Skip => client.starved_ticks += 1,
                SnapshotAction::Drop => failed.push(id),
            }
        }
        for id in failed {
            self.disconnect(id);
        }
    }
}
```

followed by the existing `#[cfg(test)] mod tests` for `snapshot_action`, unchanged.

- [ ] **Step 4: The socket**

In `crates/server/src/ws.rs`:

- `ws_handler` also loads the progress (after the character):
  ```rust
      let stored = match state.store.progress(account.id).await {
          Ok(stored) => stored.unwrap_or_else(StoredProgress::fresh),
          Err(error) => {
              tracing::error!("progress lookup failed: {error:?}");
              return StatusCode::INTERNAL_SERVER_ERROR.into_response();
          }
      };
      let progress = to_game(&stored, character.appearance.class);
  ```
  and passes `progress` on to `handle_socket` and `Command::Join`.
- `handle_socket` keeps the connection number from the reply (`let Ok(Joined { conn, .. }) = reply_rx.await else { return };`) and maps messages:
  ```rust
      while let Some(msg) = next_client_msg(&mut stream).await {
          let cmd = match msg {
              ClientMsg::Input { seq, move_x, move_z, aim_x, aim_z, action } => {
                  Command::Input { conn, input: MoveInput { seq, move_x, move_z, aim_x, aim_z, action } }
              }
              ClientMsg::PickUp => Command::Order { conn, order: Order::PickUp },
              ClientMsg::Equip { slot } => Command::Order { conn, order: Order::Equip(slot) },
              ClientMsg::Unequip { slot } => Command::Order { conn, order: Order::Unequip(slot) },
              ClientMsg::DropItem { slot } => Command::Order { conn, order: Order::Drop(slot) },
              ClientMsg::UsePotion { kind } => Command::Order { conn, order: Order::UsePotion(kind) },
          };
          if state.game.send(cmd).await.is_err() {
              break;
          }
      }

      let _ = state.game.send(Command::Leave { conn }).await;
      let _ = writer.await;
  ```

- [ ] **Step 5: Run tests**

Run: `cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass. The server test suite takes a few seconds longer: leavers now linger for 1 second.

- [ ] **Step 6: Commit**

```bash
git add crates/server
git commit -m "Let reconnects take over, linger after disconnects, carry out orders and save progress"
```

---
### Task 8: Client — worn gear, levels and the progress HUD

**Files:**
- Create: `client/src/ui/items.ts`, `client/src/ui/items.test.ts`
- Modify: `tools/import-assets/import.mjs`, `client/src/render/characters.ts`, `client/src/render/entityView.ts`, `client/src/render/loadout.ts`, `client/src/ui/hud.ts`, `client/src/ui/overlay.ts`, `client/src/game/game.ts`, `client/src/style.css`, `crates/game/tests/items.rs`
- Generated: `client/public/assets/models/{adventurers,weapons,resources,dungeon}/*`, `client/public/assets/manifest.json`

**Interfaces:**
- Consumes: `Welcome.items`, `SkillInfo.unlock_level`, `SelfState.{level, xp, xp_next, potion_cooldown}`, `EntityInfo.{weapon, offhand}`, `ServerMsg::{Changed, Inventory}`, `Event::LevelUp` (Task 1; sent from Task 7).
- Produces:
  - `ui/items.ts`: `RARITY_COLORS: Record<Rarity, string>`, `potionCount(inventory, items, kind) -> number`, `slotAction(item, cls) -> "Equip" | "Drink" | null`, `coinModel(gold) -> string`, `itemLabel(item, count) -> string`
  - `type Held = { weapon?: string; offhand?: string }` (model names); `ViewFactory = (appearance, held?: Held) => EntityView` (no `held` → the class preview loadout)
  - `loadout.ts`: `HANDS: Record<ClassId, { weapon: "right" | "left"; offhand: "right" | "left" | null }>`
  - `Overlay.rename(id, name)`, `Overlay.float(text, at, className)` (`damage` uses it)
  - `Hud.update(hp, maxHp, you)` also draws level, XP and potion cooldown and greys locked skills; `Hud.setInventory(inventory, items)` draws gold and potion counts

- [ ] **Step 1: Write the failing tests**

Add to `crates/game/tests/items.rs`:

```rust
#[test]
fn every_item_model_is_in_the_client_manifest() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../client/public/assets/manifest.json");
    let manifest = std::fs::read_to_string(path).expect("run node tools/import-assets/import.mjs");
    for model in ITEMS.iter().map(|d| d.model).chain(["coin_stack_small", "coin_stack_medium", "coin_stack_large"]) {
        assert!(manifest.contains(&format!("\"{model}\":")), "{model} missing from manifest");
    }
}
```

Create `client/src/ui/items.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import { coinModel, itemLabel, potionCount, slotAction } from "./items";

const item = (id: number, over: Partial<ItemInfo>): ItemInfo => ({
  id,
  name: `Item ${id}`,
  model: "m",
  rarity: "Common",
  slot: null,
  class: null,
  potion: null,
  max_stack: 1,
  value: 1,
  effect: "",
  ...over,
});

const items = [
  item(0, { name: "Sword", slot: "Weapon", class: "Knight" }),
  item(1, { name: "Health Potion", potion: "Health", max_stack: 5 }),
  item(2, { name: "Gem", max_stack: 5 }),
  item(3, { name: "Lucky Coin", slot: "Trinket" }),
];

describe("items", () => {
  it("counts potions of a kind across stacks", () => {
    const slots: InventoryView["slots"] = Array(16).fill(null);
    slots[0] = { item: 1, count: 5 };
    slots[4] = { item: 1, count: 2 };
    slots[5] = { item: 2, count: 3 };
    const bag: InventoryView = { gold: 0, slots, weapon: null, offhand: null, trinket: null };
    expect(potionCount(bag, items, "Health")).toBe(7);
    expect(potionCount(bag, items, "Resource")).toBe(0);
  });

  it("knows what clicking an item does", () => {
    expect(slotAction(items[0], "Knight")).toBe("Equip");
    expect(slotAction(items[0], "Mage")).toBeNull();
    expect(slotAction(items[1], "Mage")).toBe("Drink");
    expect(slotAction(items[2], "Mage")).toBeNull();
    expect(slotAction(items[3], "Rogue")).toBe("Equip");
  });

  it("picks a coin pile by amount and labels stacks", () => {
    expect(coinModel(5)).toBe("coin_stack_small");
    expect(coinModel(50)).toBe("coin_stack_medium");
    expect(coinModel(500)).toBe("coin_stack_large");
    expect(itemLabel(items[1], 3)).toBe("Health Potion ×3");
    expect(itemLabel(items[0], 1)).toBe("Sword");
  });
});
```

Run: `cargo test -p fightworld-game --test items every_item_model && (cd client && npm test)`
Expected: the Rust test fails (`sword_A missing from manifest`); the vitest file fails (`./items` not found).

- [ ] **Step 2: Import the item models**

In `tools/import-assets/import.mjs`:

- The `adventurers` entry of `MODEL_SOURCES` gains `"shield_square"`, `"shield_spikes"`, `"smokebomb"`, `"quiver"`, `"engineer_Wrench"`, `"spellbook_closed"`, and every `potion_<size>_<colour>` the items use: `potion_small_red`, `potion_medium_red`, `potion_large_red`, `potion_huge_red`, `potion_small_blue`, `potion_medium_blue`, `potion_large_blue`, `potion_huge_blue`, `potion_small_green`, `potion_medium_green`, `potion_large_green`.
- New entries:
  ```js
    {
      pack: "weapons",
      dir: "KayKit Fantasy Weapons Bits 1.0/Assets/gltf",
      names: [
        "sword_A",
        "sword_E",
        "axe_A",
        "axe_B",
        "axe_C",
        "axe_D",
        "dagger_A",
        "dagger_C",
        "bow_A_withString",
        "bow_C_withString",
        "hammer_A",
        "hammer_B",
        "staff_A",
        "staff_B",
        "staff_C",
        "staff_D",
      ],
    },
    {
      pack: "resources",
      dir: "KayKit Resource Bits 1.0/Assets/gltf",
      names: ["Copper_Bar", "Silver_Bar", "Gold_Bar", "Gem_Small", "Gem_Medium", "Gem_Large"],
    },
    {
      pack: "dungeon",
      dir: "KayKit Dungeon Pack 1.1/Assets/gltf",
      names: ["key", "key_gold", "coin", "coin_stack_small", "coin_stack_medium", "coin_stack_large"],
    },
  ```
- The comment above `MODEL_SOURCES` mentions the items: `// World models and item models. Names must match crates/game/src/models.rs and items/defs.rs (Rust tests check the manifest).`

Run: `node tools/import-assets/import.mjs`, then `cargo test -p fightworld-game --test items`
Expected: copied with no "Missing in" error; the Rust tests pass.

- [ ] **Step 3: Item helpers**

Create `client/src/ui/items.ts`:

```ts
import type { ClassId } from "../protocol/ClassId";
import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import type { PotionKind } from "../protocol/PotionKind";
import type { Rarity } from "../protocol/Rarity";

export const RARITY_COLORS: Record<Rarity, string> = { Common: "#c9a36b", Rare: "#4fa3e0", Epic: "#b56be0" };

/** How many potions of `kind` the bags hold. */
export function potionCount(inventory: InventoryView, items: ItemInfo[], kind: PotionKind): number {
  return inventory.slots.reduce((sum, stack) => (stack && items[stack.item]?.potion === kind ? sum + stack.count : sum), 0);
}

/** What clicking an item in the bags does for a character of `cls`, if anything. */
export function slotAction(item: ItemInfo, cls: ClassId): "Equip" | "Drink" | null {
  if (item.potion) return "Drink";
  if (item.slot && (item.class === null || item.class === cls)) return "Equip";
  return null;
}

/** The coin pile drawn for gold on the ground. */
export function coinModel(gold: number): string {
  return gold < 20 ? "coin_stack_small" : gold < 100 ? "coin_stack_medium" : "coin_stack_large";
}

export function itemLabel(item: ItemInfo, count: number): string {
  return count > 1 ? `${item.name} ×${count}` : item.name;
}
```

- [ ] **Step 4: Worn gear on characters**

`client/src/render/loadout.ts`: change the doc of `LOADOUT` to `/** What each class holds in the character preview, by manifest name. */` and add:

```ts
/** Which hand each class holds its weapon and off-hand in; `null` is not drawn (the ranger's quiver). */
export const HANDS: Record<ClassId, { weapon: "right" | "left"; offhand: "right" | "left" | null }> = {
  Knight: { weapon: "right", offhand: "left" },
  Barbarian: { weapon: "right", offhand: "left" },
  Rogue: { weapon: "right", offhand: "left" },
  Ranger: { weapon: "left", offhand: null },
  Engineer: { weapon: "right", offhand: "left" },
  Mage: { weapon: "right", offhand: "left" },
  Druid: { weapon: "right", offhand: "left" },
};
```

`client/src/render/entityView.ts`:

```ts
/** What a player holds, by manifest model name. */
export interface Held {
  weapon?: string;
  offhand?: string;
}

/** Without `held`, a character holds what the class preview shows. */
export type ViewFactory = (appearance: Appearance, held?: Held) => EntityView;
```

`client/src/render/characters.ts`: the factory's returned function becomes `(appearance, held) => { … }` and replaces `attachHeld(model, LOADOUT[appearance.class], props);` with:

```ts
    const hands = HANDS[appearance.class];
    const inHands: { right?: string; left?: string } = held ? {} : LOADOUT[appearance.class];
    if (held) {
      inHands[hands.weapon] = held.weapon;
      if (hands.offhand) inHands[hands.offhand] = held.offhand;
    }
    attachHeld(model, inHands, props);
```

- [ ] **Step 5: Overlay and HUD**

`client/src/ui/overlay.ts`:

```ts
  rename(id: number, name: string): void {
    const label = this.plates.get(id)?.root.querySelector("span");
    if (label) label.textContent = name;
  }

  /** Text that rises and fades over a world position: damage numbers, XP, level-ups. */
  float(text: string, at: ScreenPoint, className: string): void {
    if (!at.visible) return;
    const el = document.createElement("span");
    el.className = className;
    el.textContent = text;
    el.style.left = `${at.x}px`;
    el.style.top = `${at.y}px`;
    el.addEventListener("animationend", () => el.remove());
    this.layer.append(el);
  }

  damage(amount: number, at: ScreenPoint): void {
    this.float(String(amount), at, "damage");
  }
```

Replace `client/src/ui/hud.ts`:

```ts
import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import type { SelfState } from "../protocol/SelfState";
import type { SkillInfo } from "../protocol/SkillInfo";
import { potionCount } from "./items";

const KEYS = ["LMB", "RMB", "Q", "E", "Space"];
/** Mirrors POTION_COOLDOWN in crates/game/src/world/drops.rs, for the shade only. */
const POTION_COOLDOWN = 8;

export interface Hud {
  update(hp: number, maxHp: number, you: SelfState): void;
  setInventory(inventory: InventoryView, items: ItemInfo[]): void;
  setDead(dead: boolean): void;
  /** A line near the bottom of the screen, such as "F  Pick up Gem"; empty hides it. */
  setPrompt(text: string): void;
  dispose(): void;
}

function element(tag: string, className: string, parent: HTMLElement, text = ""): HTMLElement {
  const el = document.createElement(tag);
  el.className = className;
  el.textContent = text;
  parent.append(el);
  return el;
}

/** Bars, level, gold, potions and the skill bar, at the bottom of the screen. */
export function createHud(root: HTMLElement, kit: SkillInfo[], maxResource: number): Hud {
  const panel = element("div", "hud-panel", root);
  const prompt = element("div", "hud-prompt", panel);
  prompt.hidden = true;
  const top = element("div", "hud-top", panel);
  const level = element("div", "hud-level", top, "1");
  const bars = element("div", "hud-bars", top);
  const health = element("i", "", element("div", "hud-bar health", bars));
  const healthText = element("span", "", health.parentElement!);
  const resource = element("i", "", element("div", "hud-bar resource", bars));
  const xp = element("i", "", element("div", "hud-bar xp", bars));
  const gold = element("div", "hud-gold", top, "0 gold");
  const row = element("div", "hud-skills", panel);
  const slots = kit.map((skill, i) => {
    const slot = element("div", "hud-skill", row);
    slot.title = skill.cost > 0 ? `${skill.name} (${skill.cost})` : skill.name;
    const shade = element("i", "", slot);
    element("b", "", slot, KEYS[i] ?? "");
    element("span", "", slot, skill.name);
    const lock = element("em", "", slot, `Lv ${skill.unlock_level}`);
    return { slot, shade, skill, lock };
  });
  const potions = (["Health", "Resource"] as const).map((kind, i) => {
    const slot = element("div", `hud-skill potion ${kind.toLowerCase()}`, row);
    const shade = element("i", "", slot);
    element("b", "", slot, String(i + 1));
    const count = element("span", "", slot, `${kind} ×0`);
    return { kind, slot, shade, count };
  });
  const died = element("div", "hud-died", root, "You died. Respawning…");
  died.hidden = true;

  return {
    update: (hp, maxHp, you) => {
      health.style.width = `${(hp / Math.max(1, maxHp)) * 100}%`;
      healthText.textContent = `${hp} / ${maxHp}`;
      resource.style.width = `${(you.resource / maxResource) * 100}%`;
      xp.style.width = `${Math.min(1, you.xp / Math.max(1, you.xp_next)) * 100}%`;
      level.textContent = String(you.level);
      level.title = `Level ${you.level}: ${you.xp} / ${you.xp_next} XP`;
      slots.forEach(({ slot, shade, skill, lock }, i) => {
        const left = you.cooldowns[i] ?? 0;
        shade.style.height = `${Math.min(1, left / Math.max(0.01, skill.cooldown)) * 100}%`;
        slot.classList.toggle("unaffordable", you.resource < skill.cost);
        const locked = you.level < skill.unlock_level;
        slot.classList.toggle("locked", locked);
        lock.hidden = !locked;
      });
      for (const p of potions) {
        p.shade.style.height = `${Math.min(1, you.potion_cooldown / POTION_COOLDOWN) * 100}%`;
      }
    },
    setInventory: (inventory, items) => {
      gold.textContent = `${inventory.gold} gold`;
      for (const p of potions) {
        const n = potionCount(inventory, items, p.kind);
        p.count.textContent = `${p.kind} ×${n}`;
        p.slot.classList.toggle("empty", n === 0);
      }
    },
    setDead: (dead) => {
      died.hidden = !dead;
    },
    setPrompt: (text) => {
      prompt.hidden = text === "";
      if (prompt.textContent !== text) prompt.textContent = text;
    },
    dispose: () => {
      panel.remove();
      died.remove();
    },
  };
}
```

`client/src/style.css` additions:

```css
.hud-top { display: flex; align-items: center; gap: 10px; }
.hud-level {
  width: 34px; height: 34px; border-radius: 50%; background: #fff8e7; border: 2px solid #7a5230;
  color: #7a5230; font-weight: 800; display: flex; align-items: center; justify-content: center;
}
.hud-bar.xp { height: 6px; }
.hud-bar.xp i { background: #e8c547; }
.hud-gold { color: #ffe08a; font-weight: 800; text-shadow: 0 1px 2px #000; min-width: 70px; }
.hud-skill em { position: absolute; inset: 0; display: flex; align-items: center; justify-content: center;
  font-style: normal; font-weight: 800; color: #fff8e7; background: rgba(40, 28, 18, 0.72); z-index: 2; }
.hud-skill em[hidden] { display: none; }
.hud-skill.potion.empty { opacity: 0.5; }
.hud-skill.potion.health { border-color: #d9534f; }
.hud-skill.potion.resource { border-color: #4fa3e0; }
.hud-prompt { padding: 4px 12px; background: rgba(42, 28, 18, 0.8); color: #fff8e7; border-radius: 8px; font-weight: 700; }
.hud-prompt[hidden] { display: none; }
.xp-gain, .level-up {
  position: absolute; transform: translate(-50%, -50%); font-weight: 800; text-shadow: 0 1px 2px #000, 0 0 3px #000;
  animation: damage-rise 1.2s ease-out forwards;
}
.xp-gain { color: #e8c547; font-size: 15px; }
.level-up { color: #fff3a8; font-size: 24px; }
```

- [ ] **Step 6: Game wiring**

In `client/src/game/game.ts`:

- State: `let items: ItemInfo[] = [];`, `let lastLevel = 0;`, `let lastXp = 0;`.
- `Welcome`: `items = msg.items;`.
- A helper, next to `handleEvent`:
  ```ts
    /** The models a player's info says it holds. */
    const heldFor = (info: EntityInfo): Held => ({
      weapon: info.weapon === null ? undefined : items[info.weapon]?.model,
      offhand: info.offhand === null ? undefined : items[info.offhand]?.model,
    });
  ```
- `Spawned`: players are built with `assets.characters(info.body.appearance, heldFor(info))`.
- New cases:
  ```ts
      case "Changed": {
        const entity = entities.get(msg.info.id);
        if (!entity || !world) break;
        entity.info = msg.info;
        overlay.rename(msg.info.id, plateName(msg.info.name, msg.info.level));
        if (msg.info.body.type === "Player") {
          // New gear in hand: a fresh view is simplest; it picks up where the old one stood.
          world.scene.remove(entity.view.object);
          entity.view = assets.characters(msg.info.body.appearance, heldFor(msg.info));
          world.scene.add(entity.view.object);
        }
        break;
      }
      case "Inventory":
        hud?.setInventory(msg.inventory, items);
        break;
  ```
- `handleEvent` gains:
  ```ts
      case "LevelUp": {
        const entity = entities.get(event.id);
        if (entity && world) {
          effects?.handle({ type: "Burst", x: entity.x, z: entity.z, radius: 2.5 });
          const at = world.toScreen(entity.x, world.heightAt(entity.x, entity.z) + PLATE_HEIGHT + 0.6, entity.z);
          overlay.float(`Level ${event.level}!`, at, "level-up");
        }
        break;
      }
  ```
  (`Dropped` and `DropGone` keep going to `effects?.handle`, which ignores them until Task 9.)
- In the snapshot branch for `myId`, after `hud?.update(…)`, show XP gains:
  ```ts
            if (lastLevel === msg.you.level && msg.you.xp > lastXp && world) {
              const at = world.toScreen(e.x, world.heightAt(e.x, e.z) + DAMAGE_HEIGHT + 0.6, e.z);
              overlay.float(`+${msg.you.xp - lastXp} XP`, at, "xp-gain");
            }
            lastLevel = msg.you.level;
            lastXp = msg.you.xp;
  ```
- Imports: `EntityInfo` is already imported; add `Held` from `../render/entityView` and `ItemInfo` from `../protocol/ItemInfo`.

- [ ] **Step 7: Verify types, tests and build**

Run: `(cd client && npm run typecheck && npm test && npm run build) && cargo test -p fightworld-game --test items`
Expected: all pass.

- [ ] **Step 8: Commit**

```bash
git add tools client crates/game/tests/items.rs
git commit -m "Show worn gear, levels, XP, gold and potions"
```

---

### Task 9: Client — drops, picking up, the inventory panel and potion keys

**Files:**
- Create: `client/src/render/drops.ts`, `client/src/ui/inventory.ts`
- Modify: `client/src/game/input.ts`, `client/src/game/game.ts`, `client/src/style.css`, `client/src/ui/items.test.ts`

**Interfaces:**
- Consumes: `Event::{Dropped, DropGone}`, `ClientMsg::{PickUp, Equip, Unequip, DropItem, UsePotion}`, `InventoryView` (Task 1); `coinModel`, `itemLabel`, `slotAction`, `RARITY_COLORS` (Task 8); `PropLibrary`.
- Produces:
  - `Drops` (`render/drops.ts`): `handle(event)`, `update(dt)`, `nearest(x, z) -> { id, label } | null` (within `PICKUP_RANGE`, which mirrors the server's 2.5), `dispose()`
  - `createInventoryPanel(root, send) -> InventoryPanel { render(view, items, cls), toggle(), dispose() }`
  - `Input.onKey: (code: string) => void` for `KeyF`, `KeyI`, `Digit1`, `Digit2`

- [ ] **Step 1: Write the failing test**

Add to `client/src/ui/items.test.ts`:

```ts
import { nearestDrop } from "../render/drops";

describe("nearestDrop", () => {
  it("finds the closest drop within reach", () => {
    const drops = [
      { id: 1, x: 0, z: 2, label: "Gem" },
      { id: 2, x: 0, z: 1, label: "Sword" },
      { id: 3, x: 10, z: 0, label: "Far" },
    ];
    expect(nearestDrop(drops, 0, 0)?.id).toBe(2);
    expect(nearestDrop(drops, 10, 3)).toBeNull();
    expect(nearestDrop([], 0, 0)).toBeNull();
  });
});
```

Run: `cd client && npm test`
Expected: FAIL (`../render/drops` not found).

- [ ] **Step 2: Drops on the ground**

Create `client/src/render/drops.ts`:

```ts
import * as THREE from "three";
import type { Event } from "../protocol/Event";
import type { ItemInfo } from "../protocol/ItemInfo";
import { coinModel, itemLabel } from "../ui/items";
import type { PropLibrary } from "./props";

/** Mirrors PICKUP_RANGE in crates/game/src/world/drops.rs. */
export const PICKUP_RANGE = 2.5;
/** Every drop is drawn about this big, whatever its model's size. */
const DROP_SIZE = 0.7;

interface Spot {
  id: number;
  x: number;
  z: number;
  label: string;
}

/** The closest of `drops` within `PICKUP_RANGE` of (x, z). */
export function nearestDrop<T extends Spot>(drops: Iterable<T>, x: number, z: number): T | null {
  let best: T | null = null;
  let bestDistance = PICKUP_RANGE;
  for (const d of drops) {
    const distance = Math.hypot(d.x - x, d.z - z);
    if (distance <= bestDistance) {
      best = d;
      bestDistance = distance;
    }
  }
  return best;
}

interface Drop extends Spot {
  object: THREE.Object3D;
  age: number;
}

/** Gold and items lying on the ground, bobbing and turning so they catch the eye. */
export class Drops {
  private drops = new Map<number, Drop>();

  constructor(
    private scene: THREE.Scene,
    private heightAt: (x: number, z: number) => number,
    private props: PropLibrary,
    private items: () => ItemInfo[],
  ) {}

  handle(event: Event): void {
    if (event.type === "DropGone") {
      const drop = this.drops.get(event.id);
      if (drop) this.scene.remove(drop.object);
      this.drops.delete(event.id);
      return;
    }
    if (event.type !== "Dropped") return;
    const item = event.item === null ? undefined : this.items()[event.item];
    const model = item ? item.model : coinModel(event.gold);
    const label = item ? itemLabel(item, event.count) : `${event.gold} gold`;
    const template = this.props.get(model);
    const object = new THREE.Group();
    if (template) {
      const copy = template.clone();
      const size = new THREE.Box3().setFromObject(copy).getSize(new THREE.Vector3());
      copy.scale.setScalar(DROP_SIZE / Math.max(0.01, size.x, size.y, size.z));
      object.add(copy);
    }
    this.scene.add(object);
    const drop = { id: event.id, x: event.x, z: event.z, label, object, age: Math.random() * 3 };
    this.drops.set(event.id, drop);
    this.place(drop);
  }

  private place(drop: Drop): void {
    const y = this.heightAt(drop.x, drop.z) + 0.25 + Math.sin(drop.age * 2.5) * 0.08;
    drop.object.position.set(drop.x, y, drop.z);
    drop.object.rotation.y = drop.age * 0.9;
  }

  update(dt: number): void {
    for (const drop of this.drops.values()) {
      drop.age += dt;
      this.place(drop);
    }
  }

  nearest(x: number, z: number): Spot | null {
    return nearestDrop(this.drops.values(), x, z);
  }

  dispose(): void {
    for (const drop of this.drops.values()) this.scene.remove(drop.object);
    this.drops.clear();
  }
}
```

- [ ] **Step 3: The inventory panel**

Create `client/src/ui/inventory.ts`:

```ts
import type { ClassId } from "../protocol/ClassId";
import type { ClientMsg } from "../protocol/ClientMsg";
import type { EquipSlot } from "../protocol/EquipSlot";
import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import { RARITY_COLORS, slotAction } from "./items";

export interface InventoryPanel {
  render(view: InventoryView, items: ItemInfo[], cls: ClassId): void;
  toggle(): void;
  dispose(): void;
}

const WORN: [EquipSlot, keyof Pick<InventoryView, "weapon" | "offhand" | "trinket">, string][] = [
  ["Weapon", "weapon", "Weapon"],
  ["OffHand", "offhand", "Off-hand"],
  ["Trinket", "trinket", "Trinket"],
];

/** A cell showing an item, or an empty one. */
function cell(parent: HTMLElement, item: ItemInfo | undefined, count: number, caption: string): HTMLElement {
  const el = document.createElement("button");
  el.className = "inv-cell";
  el.type = "button";
  if (item) {
    el.style.borderColor = RARITY_COLORS[item.rarity];
    el.title = `${item.name} (${item.rarity})\n${item.effect}\nWorth ${item.value} gold`;
    el.textContent = item.name;
    if (count > 1) {
      const n = document.createElement("b");
      n.textContent = String(count);
      el.append(n);
    }
  } else {
    el.classList.add("empty");
    el.textContent = caption;
  }
  parent.append(el);
  return el;
}

/** Bags, worn gear and gold. Click to wear or drink, right-click to drop, click worn gear to take it off. */
export function createInventoryPanel(root: HTMLElement, send: (msg: ClientMsg) => void): InventoryPanel {
  const panel = document.createElement("div");
  panel.className = "inv-panel";
  panel.hidden = true;
  root.append(panel);

  return {
    render: (view, items, cls) => {
      panel.replaceChildren();
      const title = document.createElement("h2");
      title.textContent = `Inventory — ${view.gold} gold`;
      panel.append(title);
      const worn = document.createElement("div");
      worn.className = "inv-worn";
      panel.append(worn);
      for (const [slot, field, caption] of WORN) {
        const id = view[field];
        const el = cell(worn, id === null ? undefined : items[id], 1, caption);
        if (id !== null) el.onclick = () => send({ type: "Unequip", slot });
      }
      const bags = document.createElement("div");
      bags.className = "inv-bags";
      panel.append(bags);
      view.slots.forEach((stack, i) => {
        const item = stack ? items[stack.item] : undefined;
        const el = cell(bags, item, stack?.count ?? 0, "");
        if (!item) return;
        const action = slotAction(item, cls);
        el.onclick = () => {
          if (action === "Equip") send({ type: "Equip", slot: i });
          else if (action === "Drink" && item.potion) send({ type: "UsePotion", kind: item.potion });
        };
        el.oncontextmenu = (e) => {
          e.preventDefault();
          send({ type: "DropItem", slot: i });
        };
      });
      const help = document.createElement("p");
      help.textContent = "Click: wear or drink · Right-click: drop · I: close";
      panel.append(help);
    },
    toggle: () => {
      panel.hidden = !panel.hidden;
    },
    dispose: () => panel.remove(),
  };
}
```

`client/src/style.css` additions:

```css
.inv-panel {
  position: absolute; right: 16px; top: 50%; transform: translateY(-50%); pointer-events: auto;
  background: #fff8e7; border: 3px solid #7a5230; border-radius: 14px; padding: 12px; color: #4a3520; width: 292px;
}
.inv-panel[hidden] { display: none; }
.inv-panel h2 { margin: 0 0 8px; font-size: 16px; color: #7a5230; }
.inv-panel p { margin: 8px 0 0; font-size: 11px; color: #7a5230; }
.inv-worn, .inv-bags { display: grid; grid-template-columns: repeat(4, 64px); gap: 6px; margin-bottom: 8px; }
.inv-worn { grid-template-columns: repeat(3, 64px); }
.inv-cell {
  position: relative; width: 64px; height: 52px; padding: 3px; font: inherit; font-size: 10px; line-height: 1.1;
  background: #fff; border: 2px solid #c9a36b; border-radius: 8px; color: #4a3520; cursor: pointer; overflow: hidden;
}
.inv-cell.empty { background: #f3e6c8; color: #b09060; cursor: default; }
.inv-cell b { position: absolute; right: 3px; bottom: 2px; font-size: 11px; }
```

- [ ] **Step 4: Keys and wiring**

`client/src/game/input.ts`: add a public `onKey: (code: string) => void = () => {};` and, in the existing non-repeating `keydown` handler, before the Shift check:

```ts
        if (["KeyF", "KeyI", "Digit1", "Digit2"].includes(e.code)) this.onKey(e.code);
```

`client/src/game/game.ts`:

- Create `let drops: Drops | null = null;` (built with `effects` in `World`: `drops = new Drops(world.scene, world.heightAt, assets.props, () => items);`) and `const panel = createInventoryPanel(hudRoot, (msg) => conn.send(msg));` (disposed in `end`, as is `drops`).
- `handleEvent`: `case "Dropped": case "DropGone": drops?.handle(event); break;`.
- `Inventory`: also `panel.render(msg.inventory, items, myClass)` where `myClass` is the class from our own `Spawned` info (`entities.get(myId)?.info.body`), falling back to doing nothing until it is known.
- Keys:
  ```ts
  input.onKey = (code) => {
    if (code === "KeyF") conn.send({ type: "PickUp" });
    else if (code === "KeyI") panel.toggle();
    else if (code === "Digit1") conn.send({ type: "UsePotion", kind: "Health" });
    else if (code === "Digit2") conn.send({ type: "UsePotion", kind: "Resource" });
  };
  ```
- In the frame loop, after `effects?.update(frameDt);`: `drops?.update(frameDt);` and the pickup prompt:
  ```ts
    const near = dead ? null : drops?.nearest(p.x, p.z);
    hud?.setPrompt(near ? `F  Pick up ${near.label}` : "");
  ```

- [ ] **Step 5: Verify types, tests and build**

Run: `cd client && npm run typecheck && npm test && npm run build`
Expected: all pass.

- [ ] **Step 6: Verify in the browser**

Start the server on the generated world with the dev login (`WORLD_SEED=1 DEV_LOGIN=true`, `STATIC_DIR` at this checkout's `client/dist`; a `.claude/launch.json` entry pointing at the worktree if needed). Sign in with a fresh dev name, create a Knight, enter and check:

1. The HUD shows level 1, an empty XP bar, "0 gold", potion slots 1 and 2 at ×0, and Q and E greyed with "Lv 3" and "Lv 6". The Knight holds a sword and a round shield.
2. Killing monsters near the village edge: "+N XP" rises, the XP bar fills; at 100 XP "Level 2!" appears with a burst, the nameplate reads "Lv 2 …", the health bar maximum grows.
3. Gold and items appear where monsters fall, bobbing and turning; standing on one shows "F  Pick up …"; F takes it (gold count rises; the item shows up in the panel). Drops vanish after two minutes.
4. I opens the panel; clicking a Knight item wears it (the model in hand changes for this and the other tab); clicking a potion drinks it; right-clicking drops it; clicking worn gear takes it off.
5. Pressing 1 with a health potion heals and shades both potion slots for 8 seconds.
6. Dying drops a gold pile and some items; the panel shows half the gold left and the starter sword back in hand if the weapon was lost.
7. Closing the tab and reopening within 10 seconds resumes the same character in place; waiting longer shows it fall in the other tab, and the next session starts in the village with its losses applied.
8. The console shows no errors.

Item models that sit wrongly in a hand get a rotation in `loadout.ts`, not an asset edit. Take a screenshot with the panel open.

- [ ] **Step 7: Commit**

```bash
git add client
git commit -m "Draw drops, pick them up with F, and manage gear in an inventory panel"
```

---

### Task 10: README and full check

**Files:**
- Modify: `README.md`

- [ ] **Step 1: Document progression and loot**

In `README.md`, extend the controls table in "Playing" with:

```markdown
| F | Pick up what lies at your feet |
| I | Inventory: click to wear or drink, right-click to drop |
| 1, 2 | Drink a health or resource potion |
```

replace the paragraph under the table with:

```markdown
Skills cost the blue resource, which refills by itself, and unlock at levels 1, 3 and 6. Levels go to 30; XP from a kill is shared by everyone who hurt the victim, by damage dealt and by level difference. Monsters drop gold, potions, valuables and class gear; anything on the ground is free for all for two minutes. Dying costs half your gold, half your bag slots and one or two worn items (never your starter weapon); you respawn after 5 seconds with 3 seconds of protection that ends when you attack. If your connection drops, your character stands where it was for 10 seconds; come back in time and you carry on, otherwise it dies with the usual losses. Signing out in the world counts as quitting. Level, XP, gold, kills and items are saved on death, every minute, when you leave and when the server stops. Numbers live in `crates/game/src/combat/defs.rs` (skills), `crates/game/src/items/` (items and loot) and `crates/game/src/progress.rs` (levels).
```

- [ ] **Step 2: Full check**

Run: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check && (cd client && npm run typecheck && npm test)`
Expected: everything passes.

- [ ] **Step 3: Container check**

Run: `docker compose up --build -d && curl -s --retry 25 --retry-all-errors --retry-delay 2 localhost:8080/healthz`
Expected: `ok`; `docker compose logs server | grep -i migrat` shows no error (the new migration applied to PostgreSQL); `curl -s -o /dev/null -w "%{http_code}" localhost:8080/assets/models/weapons/sword_A.gltf` prints `200`. Then `docker compose down`.

- [ ] **Step 4: Commit**

```bash
git add README.md
git commit -m "Document progression, loot and leaving"
```
