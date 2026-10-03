# FightWorld Plan 7: The Tavern — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Walking into the village tavern's door takes a player into a warm, furnished room where nobody can fight or be hurt and monsters lose interest. Inside, an innkeeper sells potions and common and rare class gear and buys anything at half its price. A "Leave game" button there saves the character and ends the session with nothing lost. Walking back out gives 3 seconds of protection.

**Architecture:** The room is real space far beyond the forest, centred at (0, 1000). View radius, projectile range, aggro and area effects then keep it apart from the world without any special cases. Its geometry is one constant, `TAVERN: TavernData` in `crates/game/src/tavern.rs`. `WorldData.tavern` sends it to the client, so prediction mirrors the room's walls and the two doorways from the same numbers. The furnishings are ordinary placements and colliders added by `layout::tavern_room()`. A new `world/inn.rs` holds the rules for being inside: taking players through doors, the innkeeper's trade, and `in_tavern`. `Fighter::targetable`, `start_action`, `huntable` and `forfeit` each gain one check against `tavern::in_room`. The server maps a new `ClientMsg::LeaveGame` to `Command::Quit`, which reuses the sign-out path (`kick`). Signing out inside the tavern is safe, so nothing else changes there. On the client, `world/tavern.ts` mirrors the room rules, the scene renders the room on a flat floor with indoor lighting and keeps the camera inside the walls, and a shop panel trades and leaves.

**Tech Stack:** unchanged (Rust: axum, tokio, serde, ts-rs; client: TypeScript, Three.js, Vite, Vitest).

**Spec:** `docs/superpowers/specs/2026-10-03-fightworld-design.md` (sections "World" → tavern, "Leaving rules", "Loot, inventory, economy" → innkeeper, "Death" → protection, "Monsters" → AI retargeting, "HUD and screens" → shop panel)

## Scope notes

- The interior is a single shared room. Everyone inside sees everyone else inside, and nobody outside sees them.
- Every session still starts in the village, as in Plan 6. Positions are not saved.
- Doors are walk-in triggers, as the spec says: stepping within 0.8 units of a doorway takes you through. Each arrival point is outside both triggers, so nobody bounces back and forth.
- Disconnecting inside the tavern still lingers for 10 seconds, so a reconnect resumes in the room. A lingering character is safe in there, and at the end of the grace it departs without dying. Signing out from the lobby while inside is also safe. Both use the same rule: `forfeit` kills only a character outside the tavern.
- The innkeeper sells health and resource potions (small, normal and large; not huge) and every class's Common and Rare weapon and off-hand. The price is twice the item's `value`, and selling pays `value` for one item. That is the spec's "buys anything at 50%". The innkeeper does not sell trinkets, valuables or Epic items. Anything in the bags can be sold, one at a time. Worn gear must be taken off before it can be sold.
- Trading needs the trader to be alive and in the tavern. The server does not check distance to the innkeeper; the client offers the shop within 4 units of them.
- The innkeeper is drawn by the client only (`Farmer_A` from Mystery Series 6, idle). It is not a server entity.
- Raised decorations (candles on tables, bottles on the bar, wall torches) and the room's lights are client-only, because placements have no height. Everything solid or on the floor is a server placement, so colliders and prediction agree.
- A turret or trap left outside keeps working while its owner sits in the tavern. That is accepted for this iteration.
- Leaving shows the menu with the reason "You left the game. Your progress is saved." in the menu's message line.
- Bridges, the clock, lighting, rain, the leaderboard, kill feed, minimap and chat stay in Plan 8.

## Global Constraints

- All earlier Global Constraints still hold. The client never decides a hit, damage, death, cooldown, pickup, loot, purchase or sale. `World` stays deterministic with its own `Rng`. Events are reliable, snapshots droppable.
- Room geometry and doorways live only in `crates/game/src/tavern.rs` (`TAVERN`). The client reads them from `WorldData.tavern` and never hard-codes them.
- Movement rules exist twice: `crates/game/src/map.rs` + `tavern.rs`, and `client/src/game/prediction.ts` + `client/src/world/tavern.ts`. Change them together.
- Item numbers live only in `crates/game/src/items/defs.rs`, shop prices included (`ItemDef::price`).
- Spawn protection is 3 seconds (`SPAWN_PROTECTION_SECONDS`) on respawn and on leaving the tavern, and attacking ends it.
- New world models are appended to the end of `MODELS`, so existing model indices do not change. New assets are copied by `tools/import-assets/import.mjs` and committed with the regenerated `manifest.json`.
- `cargo test -p fightworld-protocol` regenerates `client/src/protocol/*.ts`; commit the result.

## Review Focus

1. **Closing the tab or signing out while in the tavern.** The character lingers safely and then departs, or departs at once, with gold, bags and worn gear untouched, no `Died` event, and the progress saved (Task 3: `a_character_that_drops_or_signs_out_in_the_tavern_departs_unharmed`, `signing_out_in_the_tavern_keeps_everything`).
2. **A fight that follows a player to the door.** A monster chasing them gives up. An attack that was winding up, a shot in flight, or a strike from the world does no damage once they are inside, and they cannot attack from inside (Task 2: `nobody_fights_in_the_tavern`, `monsters_lose_interest_in_a_player_who_enters`, `a_swing_started_outside_lands_on_no_one_inside`).
3. **Trades that make no sense.** Not enough gold, full bags, an item that is not for sale, an unknown item id, an empty or out-of-range slot, a trade from outside the tavern, or a trade from a dead player: nothing changes (Task 4: `the_innkeeper_refuses_what_cannot_be_paid_for_or_carried`, `trading_needs_the_tavern`).
4. **Prediction at the doors.** The client takes the same step through a doorway as the server, so there is no rubber-banding. An arrival point never stands in a doorway, and a jump through a door is never drawn as a streak across the map (Task 1: `arrivals_are_not_doorways`; Task 5: the `passage` and Predictor tests).
5. **"Leave game" sent from outside the tavern, or twice.** It is ignored outside. Inside, the second one finds no character and does nothing (Task 3: `leaving_is_refused_outside_the_tavern`, `leaving_from_the_tavern_saves_without_losses`).

## File structure

| Path | Responsibility |
|---|---|
| `crates/protocol/src/lib.rs` | `Doorway`, `TavernData`, `WorldData.tavern`, `ItemInfo.price`, `ClientMsg::{Buy, Sell, LeaveGame}` |
| `crates/game/src/tavern.rs` | `TAVERN`, where the building stands, `in_room`, `keep_inside`, `passage` |
| `crates/game/src/layout.rs` | Tavern building placed from `tavern.rs`; `tavern_room()` furnishings |
| `crates/game/src/models.rs` | Dungeon-pack models for the room |
| `crates/game/src/map.rs` | Movement inside the room; the empty map has the room too |
| `crates/game/src/world/inn.rs` | Doors, `in_tavern`, buying and selling |
| `crates/game/src/world/{mod,fighter,monsters,leaving,drops}.rs` | Door use while stepping, no combat or hunting inside, safe departure, trade orders |
| `crates/game/src/items/{defs,inventory}.rs` | `ItemDef::price`, `Inventory::take_one` |
| `crates/server/src/{game_loop,ws}.rs` | `Command::Quit`, mapping the new client messages |
| `tools/import-assets/import.mjs`, `client/public/assets/` | Dungeon models, decorations, the innkeeper |
| `client/src/world/tavern.ts` | Mirror of `tavern.rs` |
| `client/src/game/prediction.ts`, `orbit.ts` | Room walls and doors in prediction; camera kept inside the room |
| `client/src/render/{scene,props,flowers,tavern}.ts`, `client/src/assets/*` | Flat floor, indoor look, decorations, lights and the innkeeper |
| `client/src/ui/{shop,items,hud}.ts`, `client/src/game/game.ts` | Shop panel, trade helpers, tavern notice, wiring |

---

### Task 1: The room — geometry, furnishings, movement and assets

**Files:**
- Create: `crates/game/src/tavern.rs`, `crates/game/tests/tavern_room.rs`
- Modify: `crates/protocol/src/lib.rs`, `crates/game/src/lib.rs`, `crates/game/src/layout.rs`, `crates/game/src/models.rs`, `crates/game/src/map.rs`, `tools/import-assets/import.mjs`, `client/src/assets/manifest.ts`
- Generated: `client/src/protocol/{Doorway,TavernData,WorldData}.ts`, `client/public/assets/**`

**Interfaces:**
- Produces:
  - protocol: `Doorway { x, z, radius, to_x, to_z, to_facing: f32 }` and `TavernData { x, z, half_width, half_depth, wall: f32, entrance: Doorway, exit: Doorway, innkeeper_x, innkeeper_z, innkeeper_facing: f32 }` (both `Copy`), `WorldData.tavern: TavernData`
  - `fightworld_game::tavern::{TAVERN, BUILDING_X, BUILDING_Z, in_room(x, z) -> bool, keep_inside(x, z, r) -> (f32, f32), passage(x, z) -> Option<Doorway>}`
  - `fightworld_game::layout::tavern_room() -> (Vec<Placement>, ColliderGrid)`
  - `WorldMap::step_with` keeps a body that starts inside the room within its walls
  - manifest: models `floor_wood_large`, `wall`, `wall_doorway`, `wall_window_closed`, `wall_inset_shelves_decoratedA`, `pillar`, `bar_straight_A`, `keg`, `barrel_large`, `table_round_medium`, `stool_round`, `candle_lit`, `bottle_A_brown`, `torch_mounted`; plus `npcs.Innkeeper`

- [ ] **Step 1: Protocol types.** In `crates/protocol/src/lib.rs`, add these after `Placement`:

```rust
/// A spot that takes whoever steps within `radius` of it to (`to_x`, `to_z`), facing `to_facing`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Doorway {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    pub to_x: f32,
    pub to_z: f32,
    /// 0 looks along +Z.
    pub to_facing: f32,
}

/// The tavern's room, which lies far beyond the forest, and the doors in and out of it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TavernData {
    /// Centre of the room.
    pub x: f32,
    pub z: f32,
    /// From the centre to the middle of the side and end walls.
    pub half_width: f32,
    pub half_depth: f32,
    /// Half a wall's thickness.
    pub wall: f32,
    /// In the village, in front of the tavern's door.
    pub entrance: Doorway,
    /// Inside, at the door.
    pub exit: Doorway,
    pub innkeeper_x: f32,
    pub innkeeper_z: f32,
    pub innkeeper_facing: f32,
}
```

Add `pub tavern: TavernData,` as the last field of `WorldData`. In the protocol test `sample_world()`, add:

```rust
            tavern: TavernData {
                x: 0.0,
                z: 1000.0,
                half_width: 10.0,
                half_depth: 8.0,
                wall: 0.5,
                entrance: Doorway { x: 0.0, z: -21.1, radius: 0.8, to_x: 0.0, to_z: 995.5, to_facing: 0.0 },
                exit: Doorway { x: 0.0, z: 993.2, radius: 0.8, to_x: 0.0, to_z: -18.0, to_facing: 0.0 },
                innkeeper_x: -2.0,
                innkeeper_z: 1006.3,
                innkeeper_facing: 3.14,
            },
```

The tavern adds a few hundred bytes to the sample world, which would push `heights_are_encoded_as_binary_not_as_an_integer_array` past its fixed bound. Change that test to measure only what the heights cost:

```rust
    #[test]
    fn heights_are_encoded_as_binary_not_as_an_integer_array() {
        // 1000 bytes of value 200 take 2000 bytes as an integer array but about 1000 as bin.
        let with = encode(&ServerMsg::World { world: sample_world() }).len();
        let without = encode(&ServerMsg::World { world: WorldData { heights: Vec::new(), ..sample_world() } }).len();
        assert!(with - without < 1100, "the heights took {} bytes", with - without);
    }
```

- [ ] **Step 2: Write the failing tests** in `crates/game/tests/tavern_room.rs`:

```rust
use std::sync::OnceLock;

use fightworld_game::layout;
use fightworld_game::map::{PLAYER_RADIUS, WORLD_RADIUS, WorldMap};
use fightworld_game::models::model_index;
use fightworld_game::tavern::{BUILDING_X, BUILDING_Z, TAVERN, in_room, keep_inside, passage};

fn world() -> &'static WorldMap {
    static MAP: OnceLock<WorldMap> = OnceLock::new();
    MAP.get_or_init(|| WorldMap::generate(1))
}

#[test]
fn the_room_lies_beyond_sight_of_the_world() {
    // Snapshots reach 80 units; nothing in the playable circle may see into the room.
    let nearest = (TAVERN.z - TAVERN.half_depth) - WORLD_RADIUS;
    assert!(nearest > 80.0 + 50.0, "the room is {nearest} units from the world's edge");
    assert!(in_room(TAVERN.x, TAVERN.z));
    assert!(!in_room(0.0, 0.0));
    assert!(!in_room(TAVERN.entrance.x, TAVERN.entrance.z));
    assert!(in_room(TAVERN.exit.x, TAVERN.exit.z));
}

#[test]
fn walls_keep_a_player_inside() {
    let map = WorldMap::empty(WORLD_RADIUS);
    let (mut x, mut z) = (TAVERN.x, TAVERN.z);
    for _ in 0..200 {
        (x, z) = map.step(x, z, 1.0, 1.0, 7.0, 0.05);
    }
    let reach_x = TAVERN.half_width - TAVERN.wall - PLAYER_RADIUS;
    let reach_z = TAVERN.half_depth - TAVERN.wall - PLAYER_RADIUS;
    assert!(x <= TAVERN.x + reach_x + 1e-4 && z <= TAVERN.z + reach_z + 1e-4, "got ({x}, {z})");
    assert!(in_room(x, z));
    assert_eq!(keep_inside(TAVERN.x - 50.0, TAVERN.z, PLAYER_RADIUS), (TAVERN.x - reach_x, TAVERN.z));
}

#[test]
fn doorways_lead_in_and_out() {
    let inside = passage(TAVERN.entrance.x, TAVERN.entrance.z).expect("the entrance");
    assert!(in_room(inside.to_x, inside.to_z));
    let outside = passage(TAVERN.exit.x, TAVERN.exit.z).expect("the exit");
    assert!(!in_room(outside.to_x, outside.to_z));
    assert_eq!(passage(TAVERN.x, TAVERN.z), None);
}

#[test]
fn arrivals_are_not_doorways() {
    for door in [TAVERN.entrance, TAVERN.exit] {
        assert_eq!(passage(door.to_x, door.to_z), None, "arriving at ({}, {})", door.to_x, door.to_z);
    }
}

#[test]
fn the_tavern_stands_where_its_entrance_expects() {
    let map = world();
    let tavern = map.placements.iter().find(|p| p.model == model_index("building_tavern_blue")).unwrap();
    assert_eq!((tavern.x, tavern.z), (BUILDING_X, BUILDING_Z));
    // A player pressed against the front of the building stands in the entrance.
    let closest = tavern.collider + PLAYER_RADIUS;
    let gap = (TAVERN.entrance.x - tavern.x).hypot(TAVERN.entrance.z - tavern.z) - closest;
    assert!(gap >= 0.0 && gap < TAVERN.entrance.radius, "gap {gap}");
    // ...and walking straight at the door gets there.
    let (mut x, mut z) = (TAVERN.entrance.to_x, -16.0);
    assert!(!map.blocked(TAVERN.exit.to_x, TAVERN.exit.to_z, PLAYER_RADIUS + 0.5));
    for _ in 0..100 {
        (x, z) = map.step(x, z, 0.0, -1.0, 7.0, 0.05);
        if passage(x, z).is_some() {
            return;
        }
    }
    panic!("never reached the entrance; stopped at ({x}, {z})");
}

#[test]
fn every_map_has_the_furnished_room() {
    for map in [world(), &WorldMap::empty(100.0)] {
        let inside = map.placements.iter().filter(|p| in_room(p.x, p.z)).count();
        assert!(inside >= 40, "{inside} placements in the room");
        assert!(map.placements.iter().any(|p| p.model == model_index("bar_straight_A")));
        // Nothing solid stands on either side of a doorway.
        for door in [TAVERN.entrance, TAVERN.exit] {
            assert!(!map.blocked(door.to_x, door.to_z, PLAYER_RADIUS));
        }
    }
    let (placements, _) = layout::tavern_room();
    assert!(placements.iter().all(|p| in_room(p.x, p.z)));
}

#[test]
fn the_innkeeper_can_be_reached_across_the_bar() {
    let map = WorldMap::empty(WORLD_RADIUS);
    let (mut x, mut z) = (TAVERN.innkeeper_x, TAVERN.z);
    for _ in 0..100 {
        (x, z) = map.step(x, z, 0.0, 1.0, 7.0, 0.05);
    }
    let distance = (x - TAVERN.innkeeper_x).hypot(z - TAVERN.innkeeper_z);
    assert!(distance < 4.0, "stopped {distance} from the innkeeper at ({x}, {z})");
}
```

- [ ] **Step 3: Run them to see them fail.** Run: `cargo test -p fightworld-game --test tavern_room`. Expected: compile errors because `tavern`, `TAVERN` and `layout::tavern_room` are not found.

- [ ] **Step 4: Write `crates/game/src/tavern.rs`** and add `pub mod tavern;` to `crates/game/src/lib.rs`:

```rust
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
    entrance: Doorway { x: 0.0, z: -21.1, radius: 0.8, to_x: 0.0, to_z: 995.5, to_facing: 0.0 },
    // In the doorway of the south wall, and out onto the plaza clear of the entrance.
    exit: Doorway { x: 0.0, z: 993.2, radius: 0.8, to_x: 0.0, to_z: -18.0, to_facing: 0.0 },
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
```

- [ ] **Step 5: Models.** Append these to the end of `MODELS` in `crates/game/src/models.rs`. Dungeon-pack models are made for these characters, so their scale is 1.

```rust
    // The tavern's room (Dungeon Pack). The room's walls are kept by `tavern::keep_inside`, not colliders.
    model("floor_wood_large", 1.0, 0.0, false),
    model("wall", 1.0, 0.0, true),
    model("wall_doorway", 1.0, 0.0, true),
    model("wall_window_closed", 1.0, 0.0, true),
    model("wall_inset_shelves_decoratedA", 1.0, 0.0, true),
    model("pillar", 1.0, 0.0, true),
    model("bar_straight_A", 1.0, 1.0, false),
    model("keg", 1.0, 1.0, false),
    model("barrel_large", 1.0, 0.9, false),
    model("table_round_medium", 1.0, 1.0, false),
    model("stool_round", 1.0, 0.0, false),
```

- [ ] **Step 6: Layout.** In `crates/game/src/layout.rs`:
  - Remove the `("building_tavern_blue", 270.0, 26.0)` entry from `VILLAGE_RING`, which becomes `[(&str, f32, f32); 8]`.
  - At the start of `village()`, before the ring loop, add `self.add("building_tavern_blue", BUILDING_X, BUILDING_Z, facing(BUILDING_X, BUILDING_Z, cx, cz), 1.0);`. It stays the first placement, and its rotation is still 0.
  - Add `fn tavern_room(&mut self)` to `Builder`, call `b.tavern_room();` at the end of `generate` (after the last scatter, so the RNG sequence is unchanged), and add the public helper. Imports: `use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};` and `use crate::tavern::{BUILDING_X, BUILDING_Z, TAVERN};`.

```rust
    /// Inside the tavern: floor, walls with the door in the south one, the bar along the north
    /// side with kegs behind it, barrels in the corners, and three tables with stools.
    fn tavern_room(&mut self) {
        let (cx, cz) = (TAVERN.x, TAVERN.z);
        let (hw, hd) = (TAVERN.half_width, TAVERN.half_depth);
        for dx in [-8.0, -4.0, 0.0, 4.0, 8.0] {
            for dz in [-6.0, -2.0, 2.0, 6.0] {
                self.add("floor_wood_large", cx + dx, cz + dz, 0.0, 1.0);
            }
        }
        for dx in [-8.0, -4.0, 0.0, 4.0, 8.0] {
            let (south, north) = if dx == 0.0 { ("wall_doorway", "wall_inset_shelves_decoratedA") } else { ("wall", "wall") };
            self.add(south, cx + dx, cz - hd, 0.0, 1.0);
            self.add(north, cx + dx, cz + hd, PI, 1.0);
        }
        for (i, dz) in [-6.0, -2.0, 2.0, 6.0].into_iter().enumerate() {
            let name = if i == 1 || i == 2 { "wall_window_closed" } else { "wall" };
            self.add(name, cx - hw, cz + dz, FRAC_PI_2, 1.0);
            self.add(name, cx + hw, cz + dz, -FRAC_PI_2, 1.0);
        }
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            self.add("pillar", cx + sx * hw, cz + sz * hd, 0.0, 1.0);
        }
        for dx in [-5.0, -3.0, -1.0, 1.0] {
            self.add("bar_straight_A", cx + dx, cz + 4.5, PI, 1.0);
        }
        self.add("keg", cx - 7.0, cz + 6.0, PI, 1.0);
        for (dx, dz) in [(3.2, 6.0), (8.5, 6.5), (-8.5, -6.5)] {
            self.add("barrel_large", cx + dx, cz + dz, 0.0, 1.0);
        }
        for (dx, dz) in [(-5.0, -2.0), (4.0, -3.0), (6.0, 2.0)] {
            let (x, z) = (cx + dx, cz + dz);
            self.add("table_round_medium", x, z, 0.0, 1.0);
            for k in 0..4 {
                let angle = k as f32 * FRAC_PI_2 + FRAC_PI_4;
                self.add("stool_round", x + angle.cos() * 1.6, z + angle.sin() * 1.6, angle, 1.0);
            }
        }
    }
```

```rust
/// Only the tavern's room, for maps without a generated world.
pub fn tavern_room() -> (Vec<Placement>, ColliderGrid) {
    let mut b = Builder { placements: Vec::new(), colliders: ColliderGrid::default(), creeks: &[] };
    b.tavern_room();
    (b.placements, b.colliders)
}
```

- [ ] **Step 7: Map.** In `crates/game/src/map.rs`:
  - `WorldMap::empty` uses `let (placements, colliders) = layout::tavern_room();` in place of the empty vectors.
  - `to_world_data` sets `tavern: TAVERN`.
  - `step_with` keeps a body that starts in the room inside it, before the world-circle clamp. Use `use crate::tavern::{self, TAVERN};`.

```rust
        let (nx, nz) = self.colliders.resolve(x + dx * speed * dt, z + dz * speed * dt, radius);
        // The room's walls hold whoever is in it; the world circle holds everyone else.
        if tavern::in_room(x, z) {
            return tavern::keep_inside(nx, nz, radius);
        }
```

Update the doc comment on `step` to read: "Mirrored by `stepPosition` in client/src/game/prediction.ts (and `keepInside` in client/src/world/tavern.ts)."

- [ ] **Step 8: Assets.** In `tools/import-assets/import.mjs`:
  - Extend the `dungeon` names with `"floor_wood_large", "wall", "wall_doorway", "wall_window_closed", "wall_inset_shelves_decoratedA", "pillar", "bar_straight_A", "keg", "barrel_large", "table_round_medium", "stool_round", "candle_lit", "bottle_A_brown", "torch_mounted"`.
  - Add the innkeeper:

```js
const FARMERS = `${SERIES_6}/12 - June 2026 - Farmers`;
// Characters that are only scenery: drawn by the client, animated with the medium rig's idle.
const NPCS = { Innkeeper: `${FARMERS}/characters/Farmer_A.glb` };
```

After the monsters loop, add:

```js
const npcs = {};
for (const [name, model] of Object.entries(NPCS)) {
  add(model, `npcs/${name}.glb`);
  npcs[name] = `npcs/${name}.glb`;
}
```

Add `npcs` to `manifest`. In `client/src/assets/manifest.ts`, add `/** Scenery characters by name, all on the medium rig. */ npcs: Record<string, string>;`. Then run `node tools/import-assets/import.mjs`. Expected: "Copied N files (…MB)" and no missing files.

- [ ] **Step 9: Run the tests.** Run `cargo test -p fightworld-protocol` (this regenerates the TS types), then `cargo test --workspace`. Expected: all pass, including `tavern_room`, `every_model_is_in_the_client_manifest`, the layout tests and the map tests. If `the_tavern_stands_where_its_entrance_expects` fails because the walk ends in the barrels or crate beside the door, report it rather than moving the entrance. The entrance must stay in front of the building's collider.

- [ ] **Step 10: Commit.** Run `cd client && npm run typecheck` (the new `WorldData.tavern` field must not break anything), then:

```bash
git add crates client/src/protocol client/src/assets/manifest.ts client/public/assets tools/import-assets
git commit -m "Furnish the tavern's room beyond the forest and keep walkers inside its walls"
```

---

### Task 2: Inside the tavern — doors, peace and protection

**Files:**
- Create: `crates/game/src/world/inn.rs`, `crates/game/tests/tavern.rs`
- Modify: `crates/game/src/world/mod.rs`, `crates/game/src/world/fighter.rs`, `crates/game/src/world/monsters.rs`

**Interfaces:**
- Consumes: `tavern::{in_room, passage}` (Task 1), `SPAWN_PROTECTION_SECONDS`
- Produces: `World::in_tavern(&self, id: EntityId) -> bool`; `pub(super) fn use_door(f: &mut Fighter) -> bool` in `world/inn.rs`; `Fighter::targetable` is false in the room; `start_action` refuses in the room; `huntable` is false in the room

- [ ] **Step 1: Write the failing tests** in `crates/game/tests/tavern.rs`. Tasks 3 and 4 add more tests to this file.

```rust
use fightworld_game::map::WorldMap;
use fightworld_game::tavern::TAVERN;
use fightworld_game::world::{MoveInput, SPAWN_PROTECTION_SECONDS, World};
use fightworld_protocol::{Action, Appearance, ClassId, EntityId, EntityState, Event, FLAG_PROTECTED, MonsterKind};

fn world() -> World {
    World::new(WorldMap::empty(250.0))
}

fn look(class: ClassId) -> Appearance {
    Appearance { class, color_scheme: 0, show_headgear: true, show_back: true }
}

/// A knight with its spawn protection over, standing at (x, z).
fn join_at(w: &mut World, x: f32, z: f32) -> EntityId {
    let id = w.add_player("P", look(ClassId::Knight));
    w.place(id, x, z, 0.0);
    w.end_protection(id);
    id
}

/// A knight already in the tavern, a little apart from anyone else put there.
fn join_inside(w: &mut World, dx: f32) -> EntityId {
    join_at(w, TAVERN.x + dx, TAVERN.z)
}

fn walk(w: &mut World, id: EntityId, seq: u32, move_x: f32, move_z: f32) {
    w.queue_input(id, MoveInput { seq, move_x, move_z, aim_x: move_x, aim_z: move_z, action: Action::None });
    w.tick();
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

fn state(w: &World, id: EntityId) -> EntityState {
    w.states().into_iter().find(|s| s.id == id).unwrap()
}

#[test]
fn walking_through_the_door_leads_in_and_back_out_with_protection() {
    let mut w = world();
    let id = join_at(&mut w, TAVERN.entrance.x, TAVERN.entrance.z + 1.0);
    assert!(!w.in_tavern(id));
    walk(&mut w, id, 1, 0.0, -1.0);
    let s = state(&w, id);
    assert_eq!((s.x, s.z), (TAVERN.entrance.to_x, TAVERN.entrance.to_z));
    assert!(w.in_tavern(id));
    assert_eq!(s.flags & FLAG_PROTECTED, 0, "no protection is needed inside");

    w.place(id, TAVERN.exit.x, TAVERN.exit.z + 1.0, 0.0);
    walk(&mut w, id, 2, 0.0, -1.0);
    let s = state(&w, id);
    assert_eq!((s.x, s.z), (TAVERN.exit.to_x, TAVERN.exit.to_z));
    assert!(!w.in_tavern(id));
    assert_ne!(s.flags & FLAG_PROTECTED, 0, "protected on the way out");
    run(&mut w, SPAWN_PROTECTION_SECONDS + 0.1);
    assert_eq!(state(&w, id).flags & FLAG_PROTECTED, 0);
}

#[test]
fn nobody_fights_in_the_tavern() {
    let mut w = world();
    let a = join_inside(&mut w, 0.0);
    let b = join_inside(&mut w, 1.2);
    w.drain_events();
    for seq in 1..=40 {
        w.queue_input(a, MoveInput { seq, move_x: 0.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::Attack });
        w.tick();
    }
    w.hit(a, b, 30.0);
    w.strike(b, 30.0);
    let events = w.drain_events();
    assert!(!events.iter().any(|e| matches!(e, Event::Action { .. } | Event::Damage { .. })), "{events:?}");
    assert_eq!(state(&w, b).hp, w.info(b).unwrap().max_hp);
}

#[test]
fn a_swing_started_outside_lands_on_no_one_inside() {
    let mut w = world();
    let attacker = join_at(&mut w, TAVERN.entrance.x - 1.0, TAVERN.entrance.z + 1.0);
    let victim = join_at(&mut w, TAVERN.entrance.x, TAVERN.entrance.z + 1.0);
    w.queue_input(attacker, MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::Attack });
    w.tick();
    walk(&mut w, victim, 1, 0.0, -1.0);
    assert!(w.in_tavern(victim));
    run(&mut w, 1.0);
    assert_eq!(state(&w, victim).hp, w.info(victim).unwrap().max_hp);
}

#[test]
fn monsters_lose_interest_in_a_player_who_enters() {
    // Out in the wilds, where monsters hunt freely; then the player is moved into the room as if
    // they had walked through the door.
    let mut w = world();
    let id = join_at(&mut w, 100.0, 100.0);
    let orc = w.add_monster(MonsterKind::OrcRaider, 104.0, 100.0, 1);
    run(&mut w, 0.5);
    assert_eq!(w.target_of(orc), Some(id));
    w.place(id, TAVERN.x, TAVERN.z, 0.0);
    assert!(w.in_tavern(id));
    run(&mut w, 0.5);
    assert_eq!(w.target_of(orc), None);
}

#[test]
fn a_player_inside_cannot_dodge_or_use_skills_either() {
    let mut w = world();
    let id = join_inside(&mut w, 0.0);
    w.set_level(id, 6);
    w.drain_events();
    for (seq, action) in [Action::Skill1, Action::Skill2, Action::Skill3, Action::Dodge].into_iter().enumerate() {
        w.queue_input(id, MoveInput { seq: seq as u32 + 1, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action });
        w.tick();
    }
    assert!(!w.drain_events().iter().any(|e| matches!(e, Event::Action { .. })));
    assert_eq!(w.self_state(id).unwrap().cooldowns, [0.0; 5]);
}
```

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p fightworld-game --test tavern`. Expected: compile error because `in_tavern` is not found. `SPAWN_PROTECTION_SECONDS` is already exported from `world`.

- [ ] **Step 3: Implement.**
  - Create `crates/game/src/world/inn.rs`:

```rust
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
```

  - In `world/mod.rs`, add `mod inn;`. In `step_player`, right after `f.z = z;` in the input loop, add `inn::use_door(f);`. After `advance_actions(f, id, map, jobs);`, add a second `inn::use_door(f);` so a dash that ends in a doorway goes through. Monsters never use doors.
  - In `world/fighter.rs`:
    - `targetable` becomes `self.alive() && !self.statuses.has(StatusKind::Invulnerable) && !in_room(self.x, self.z)`, with the doc comment "Can be damaged or afflicted; nobody can be in the tavern."
    - In `start_action`, before the slot match, add `if in_room(f.x, f.z) { return Start::Refused; }` with the comment "// Nobody fights in the tavern."
    - Import `crate::tavern::in_room`.
  - In `world/monsters.rs`, `huntable` becomes `f.alive() && !f.statuses.has(StatusKind::Stealth) && !in_room(f.x, f.z)`. Import `crate::tavern::in_room`.

- [ ] **Step 4: Run the tests.** Run `cargo test -p fightworld-game`. Expected: all pass, including the existing combat and monster suites.

- [ ] **Step 5: Commit.**

```bash
git add crates/game
git commit -m "Lead players through the tavern door into a room where nobody fights, and protect them on the way out"
```

---

### Task 3: Leaving from the tavern

**Files:**
- Modify: `crates/game/src/world/leaving.rs`, `crates/game/tests/tavern.rs`, `crates/protocol/src/lib.rs`, `crates/server/src/game_loop.rs`, `crates/server/src/ws.rs`, `crates/server/tests/ws.rs`
- Generated: `client/src/protocol/ClientMsg.ts`

**Interfaces:**
- Consumes: `World::in_tavern` (Task 2), `TAVERN` (Task 1)
- Produces: `ClientMsg::LeaveGame`; `Command::Quit { conn: u64 }`; `World::leave` and the end of the grace are safe in the tavern; the server's reply is `Rejected { reason: "You left the game. Your progress is saved." }` and then the connection closes

- [ ] **Step 1: Write the failing game tests.** Add to `crates/game/tests/tavern.rs`. Add `LINGER_SECONDS` to the `world` import and `items::defs::find` to the crate imports.

```rust
#[test]
fn a_character_that_drops_or_signs_out_in_the_tavern_departs_unharmed() {
    for sign_out in [false, true] {
        let mut w = world();
        let id = join_inside(&mut w, 0.0);
        w.give_gold(id, 200);
        w.give(id, find("gem").unwrap(), 3);
        let before = w.progress(id).unwrap();
        if sign_out {
            w.leave(id);
        } else {
            w.disconnect(id);
            run(&mut w, LINGER_SECONDS + 0.5);
        }
        let departed = w.drain_departed();
        assert_eq!(departed, vec![(id, before)], "sign_out = {sign_out}");
        assert!(!w.drain_events().iter().any(|e| matches!(e, Event::Died { .. })));
    }
}

#[test]
fn signing_out_outside_still_costs_the_death_drops() {
    let mut w = world();
    let id = join_at(&mut w, 0.0, 0.0);
    w.give_gold(id, 200);
    w.leave(id);
    let (_, progress) = w.drain_departed().pop().unwrap();
    assert_eq!(progress.inventory.gold, 100);
}
```

- [ ] **Step 2: Run them to see them fail.** Run: `cargo test -p fightworld-game --test tavern departs_unharmed`. Expected: FAIL, because the character dies, its gold is halved and `Died` is sent.

- [ ] **Step 3: Make departure from the tavern safe.** In `world/leaving.rs`, `forfeit` kills only a character outside the room (import `crate::tavern::in_room`):

```rust
    /// Ends a character's session. One still alive outside the tavern dies with the usual losses, and
    /// pays XP to its attackers only if it was nearly dead anyway; in the tavern it simply goes. It
    /// departs at the end of the tick.
    fn forfeit(&mut self, id: EntityId) {
        if let Some(pilot) = self.pilots.get_mut(&id) {
            pilot.linger = None;
        }
        if let Some(f) = self.fighters.get(&id)
            && f.alive()
            && !in_room(f.x, f.z)
        {
```

Update the doc comment on `leave` to: "The player quits: outside the tavern the character dies where it stands; either way it departs." Run `cargo test -p fightworld-game`. Expected: all pass.

- [ ] **Step 4: Protocol.** Add `/// Saves and leaves the world; only heeded in the tavern.\n    LeaveGame,` to `ClientMsg`. Extend `orders_round_trip_and_are_named_like_the_enum` with `ClientMsg::LeaveGame`.

- [ ] **Step 5: Write the failing server tests.** Add to the `tests` module in `crates/server/src/game_loop.rs` (with `use fightworld_game::tavern::TAVERN;`):

```rust
    /// Every message waiting on a connection, decoded.
    fn received(kept: &mut mpsc::Receiver<Vec<u8>>) -> Vec<ServerMsg> {
        std::iter::from_fn(|| kept.try_recv().ok()).map(|bytes| fightworld_protocol::decode(&bytes).unwrap()).collect()
    }

    #[test]
    fn leaving_from_the_tavern_saves_without_losses() {
        let mut game = game();
        let (out, mut kept) = mpsc::channel(OUT_QUEUE);
        let joined = game.join(1, &knight(), Progress::new(ClassId::Knight), out);
        game.world.give_gold(joined.id, 300);
        game.world.place(joined.id, TAVERN.x, TAVERN.z, 0.0);
        game.handle(Command::Quit { conn: joined.conn });
        assert!(game.clients.is_empty(), "the character left the world");
        let (_, progress, _) = game.recent.get(&1).expect("its departure is remembered for the next join");
        assert_eq!(progress.inventory.gold, 300);
        assert!(progress.inventory.offhand.is_some());
        let told = received(&mut kept);
        assert!(told.contains(&ServerMsg::Rejected { reason: FAREWELL.into() }), "{told:?}");
        // A second request from the same, now finished, connection does nothing.
        game.handle(Command::Quit { conn: joined.conn });
    }

    #[test]
    fn leaving_is_refused_outside_the_tavern() {
        let mut game = game();
        let (out, _kept) = mpsc::channel(OUT_QUEUE);
        let joined = game.join(1, &knight(), Progress::new(ClassId::Knight), out);
        game.handle(Command::Quit { conn: joined.conn });
        assert!(game.clients.contains_key(&joined.id));
        assert!(shield_worn(&game, joined.id));
    }
```

- [ ] **Step 6: Run them to see them fail.** Run: `cargo test -p fightworld-server --lib game_loop`. Expected: compile errors because `Command::Quit` and `FAREWELL` are not found.

- [ ] **Step 7: Implement in `game_loop.rs` and `ws.rs`.**

```rust
/// What a player who leaves from the tavern is told.
pub const FAREWELL: &str = "You left the game. Your progress is saved.";
```

Add a `Command` variant:

```rust
    /// The player asks to leave. Heeded only in the tavern, where it costs nothing.
    Quit {
        conn: u64,
    },
```

and its handler:

```rust
            Command::Quit { conn } => {
                if let Some(id) = self.playing(conn)
                    && self.world.in_tavern(id)
                    && let Some(account_id) = self.clients.get(&id).map(|c| c.account_id)
                {
                    // Quitting in the tavern is safe: the character departs and is saved untouched.
                    self.kick(account_id, FAREWELL, true);
                }
            }
```

Update the `Kick` doc to: "With `forfeit` the character leaves as if its player quit (dying with the usual losses unless it is in the tavern); without, it simply goes (it is being replaced)." In `ws.rs`, map `ClientMsg::LeaveGame => Command::Quit { conn },`.

- [ ] **Step 8: Write the end-to-end test** in `crates/server/tests/ws.rs`. It walks a real connection into the tavern and leaves, using the flat test map, which has the room and the entrance. Add `use fightworld_game::tavern::TAVERN;`. Integration tests can use the server's normal dependency on `fightworld-game`.

```rust
/// Walks `id` toward the tavern's entrance until a snapshot shows it inside.
async fn walk_into_the_tavern(ws: &mut Ws, id: u32) {
    let mut seq = 0;
    for _ in 0..400 {
        let (_, entities) = snapshot_where(ws, |_, es| es.iter().any(|e| e.id == id)).await;
        let me = find(&entities, id);
        if me.z > TAVERN.z - TAVERN.half_depth {
            return;
        }
        let (dx, dz) = (TAVERN.entrance.x - me.x, TAVERN.entrance.z - me.z);
        let len = dx.hypot(dz).max(1e-3);
        seq += 1;
        let (move_x, move_z) = (dx / len, dz / len);
        send(ws, &ClientMsg::Input { seq, move_x, move_z, aim_x: move_x, aim_z: move_z, action: Action::None }).await;
    }
    panic!("never reached the tavern");
}

#[tokio::test]
async fn a_player_who_leaves_from_the_tavern_keeps_everything() {
    let server = start().await;
    let (mut ws, id, cookie) = join(&server, "Ada", ClassId::Knight).await;
    walk_into_the_tavern(&mut ws, id).await;
    send(&mut ws, &ClientMsg::LeaveGame).await;
    loop {
        match recv(&mut ws).await {
            Some(ServerMsg::Rejected { reason }) => {
                assert!(reason.contains("saved"), "{reason}");
                break;
            }
            Some(ServerMsg::Events { events }) => {
                assert!(!events.iter().any(|e| matches!(e, Event::Died { id: dead, .. } if *dead == id)));
            }
            Some(_) => {}
            None => panic!("closed without a reason"),
        }
    }
    expect_closed(&mut ws).await;
    let (mut again, _) = connect(&server, &cookie).await;
    loop {
        if let Some(ServerMsg::Inventory { inventory }) = recv(&mut again).await {
            assert!(inventory.offhand.is_some(), "the shield was not lost");
            break;
        }
    }
}
```

- [ ] **Step 9: Run everything.** Run `cargo test -p fightworld-protocol && cargo test --workspace`. Expected: all pass.

- [ ] **Step 10: Commit.**

```bash
git add crates client/src/protocol
git commit -m "Let players leave from the tavern without losses, and keep a dropped or signed-out character there safe"
```

---

### Task 4: The innkeeper's trade

**Files:**
- Modify: `crates/game/src/items/defs.rs`, `crates/game/src/items/inventory.rs`, `crates/game/src/world/inn.rs`, `crates/game/src/world/drops.rs`, `crates/game/tests/items.rs`, `crates/game/tests/tavern.rs`, `crates/protocol/src/lib.rs`, `crates/server/src/ws.rs`, `client/src/ui/items.test.ts`
- Generated: `client/src/protocol/{ItemInfo,ClientMsg}.ts`

**Interfaces:**
- Consumes: `World::in_tavern` (Task 2)
- Produces: `ItemDef::price(&self) -> Option<u32>`, `SHOP_MARKUP: u32 = 2`; `ItemInfo.price: Option<u32>`; `Inventory::take_one(&mut self, slot: usize) -> Option<ItemId>`; `Order::{Buy(ItemId), Sell(u8)}`; `ClientMsg::{Buy { item: ItemId }, Sell { slot: u8 }}`

- [ ] **Step 1: Write the failing item tests** in `crates/game/tests/items.rs`. Match the file's existing imports, and add `ITEMS`, `SHOP_MARKUP`, `ItemKind`, `gear` and `catalog` from `items::defs` if they are missing.

```rust
#[test]
fn the_innkeeper_stocks_everyday_potions_and_common_and_rare_class_gear() {
    for def in ITEMS.iter() {
        let stocked = match def.kind {
            ItemKind::Potion { .. } => def.rarity != Rarity::Epic,
            ItemKind::Gear { class: Some(_), .. } => def.rarity != Rarity::Epic,
            _ => false,
        };
        assert_eq!(def.price(), stocked.then_some(def.value * SHOP_MARKUP), "{}", def.key);
    }
    for class in ClassId::ALL {
        for slot in [EquipSlot::Weapon, EquipSlot::OffHand] {
            for rarity in [Rarity::Common, Rarity::Rare] {
                let id = gear(class, slot, rarity).unwrap();
                assert!(catalog()[usize::from(id)].price.is_some(), "{class:?} {slot:?} {rarity:?}");
            }
        }
    }
}

#[test]
fn taking_one_leaves_the_rest_of_the_stack() {
    let mut bags = Inventory::empty();
    let gem = find("gem").unwrap();
    bags.add(gem, 2);
    assert_eq!(bags.take_one(0), Some(gem));
    assert_eq!(bags.count(gem), 1);
    assert_eq!(bags.take_one(0), Some(gem));
    assert_eq!(bags.slots[0], None);
    assert_eq!(bags.take_one(0), None);
    assert_eq!(bags.take_one(99), None);
}
```

- [ ] **Step 2: Write the failing world tests** in `crates/game/tests/tavern.rs`. Add `ItemId` to the protocol imports and `Order` to the `world` imports.

```rust
fn gold(w: &World, id: EntityId) -> u32 {
    w.inventory(id).unwrap().gold
}

fn held(w: &World, id: EntityId, item: ItemId) -> u32 {
    w.inventory(id).unwrap().slots.iter().flatten().filter(|s| s.item == item).map(|s| u32::from(s.count)).sum()
}

#[test]
fn the_innkeeper_sells_what_is_stocked_for_gold() {
    let mut w = world();
    let id = join_inside(&mut w, 0.0);
    let potion = find("health_potion").unwrap();
    w.give_gold(id, 100);
    w.order(id, Order::Buy(potion));
    assert_eq!(gold(&w, id), 80);
    assert_eq!(held(&w, id, potion), 1);
    let blade = find("knight_blade").unwrap();
    w.order(id, Order::Buy(blade));
    assert_eq!(gold(&w, id), 0);
    assert_eq!(held(&w, id, blade), 1);
}

#[test]
fn selling_pays_the_value_one_at_a_time() {
    let mut w = world();
    let id = join_inside(&mut w, 0.0);
    let gem = find("gem").unwrap();
    w.give(id, gem, 3);
    let slot = w.inventory(id).unwrap().slots.iter().position(|s| s.is_some_and(|s| s.item == gem)).unwrap() as u8;
    w.order(id, Order::Sell(slot));
    assert_eq!(gold(&w, id), 50);
    assert_eq!(held(&w, id, gem), 2);
    // Selling and buying back loses half: the innkeeper sells for twice what they pay.
    let potion = find("health_potion").unwrap();
    w.give(id, potion, 1);
    let slot = w.inventory(id).unwrap().slots.iter().position(|s| s.is_some_and(|s| s.item == potion)).unwrap() as u8;
    w.order(id, Order::Sell(slot));
    assert_eq!(gold(&w, id), 60);
    w.order(id, Order::Buy(potion));
    assert_eq!(gold(&w, id), 40);
}

#[test]
fn the_innkeeper_refuses_what_cannot_be_paid_for_or_carried() {
    let mut w = world();
    let id = join_inside(&mut w, 0.0);
    w.give_gold(id, 15);
    let before = w.inventory(id).unwrap();
    for item in [find("health_potion").unwrap(), find("dawnblade").unwrap(), find("gem").unwrap(), find("lucky_coin").unwrap(), 9999] {
        w.order(id, Order::Buy(item));
    }
    for slot in [0, 15, 16, 255] {
        w.order(id, Order::Sell(slot));
    }
    assert_eq!(w.inventory(id).unwrap(), before, "too poor, not for sale, unknown, or nothing to sell");
    // Full bags: sixteen swords leave no room for a potion.
    w.give_gold(id, 1000);
    w.give(id, find("knight_sword").unwrap(), 16);
    let full = w.inventory(id).unwrap();
    w.order(id, Order::Buy(find("health_potion").unwrap()));
    assert_eq!(w.inventory(id).unwrap(), full);
}

#[test]
fn trading_needs_the_tavern() {
    let mut w = world();
    let id = join_at(&mut w, 0.0, 0.0);
    w.give_gold(id, 100);
    w.give(id, find("gem").unwrap(), 1);
    let before = w.inventory(id).unwrap();
    w.order(id, Order::Buy(find("health_potion").unwrap()));
    w.order(id, Order::Sell(0));
    assert_eq!(w.inventory(id).unwrap(), before);
}
```

- [ ] **Step 3: Run them to see them fail.** Run: `cargo test -p fightworld-game --test items --test tavern`. Expected: compile errors because `price`, `SHOP_MARKUP`, `take_one` and `Order::Buy` are not found.

- [ ] **Step 4: Implement the game side.**
  - In `items/defs.rs`:

```rust
/// The innkeeper sells for this many times what they pay.
pub const SHOP_MARKUP: u32 = 2;
```

```rust
    /// What the innkeeper asks for one, if they sell it: potions short of the huge ones, and common
    /// and rare class gear. They pay `value`, half of it, for anything.
    pub fn price(&self) -> Option<u32> {
        let stocked = match self.kind {
            ItemKind::Potion { .. } | ItemKind::Gear { class: Some(_), .. } => self.rarity != Rarity::Epic,
            _ => false,
        };
        stocked.then_some(self.value * SHOP_MARKUP)
    }
```

    `ItemDef::info` sets `price: self.price()`. Update the `value` doc comments on `ItemDef` and `ItemInfo` to "Gold an innkeeper pays for one; they sell for `SHOP_MARKUP` times this."
  - In `items/inventory.rs`:

```rust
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
```

  - In `world/drops.rs`, add `Buy(ItemId)` and `Sell(u8)` to `Order`, and in `order()` add the arms `Order::Buy(item) => return self.buy(id, item),` and `Order::Sell(slot) => return self.sell(id, slot),`. Dead players are already refused at the top of `order`.
  - In `world/inn.rs` (add imports `fightworld_protocol::ItemId` and `crate::items::defs::{ItemDef, item}`):

```rust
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
```

- [ ] **Step 5: Protocol and server.**
  - Add to `ItemInfo`, after `value`: `/// What the innkeeper asks for one; None when they do not sell it.\n    pub price: Option<u32>,`. Set `price: Some(80)` in the `inventory_and_catalogue_round_trip` test's sword.
  - Add to `ClientMsg`, after `UsePotion`:

```rust
    /// Buys one from the innkeeper.
    Buy {
        item: ItemId,
    },
    /// Sells one of what is in a bag slot to the innkeeper.
    Sell {
        slot: u8,
    },
```

    and add `ClientMsg::Buy { item: 4 }` and `ClientMsg::Sell { slot: 2 }` to `orders_round_trip_and_are_named_like_the_enum`.
  - In `ws.rs`, map `ClientMsg::Buy { item } => Command::Order { conn, order: Order::Buy(item) },` and `ClientMsg::Sell { slot } => Command::Order { conn, order: Order::Sell(slot) },`. Trades share the four-orders-per-tick budget.
  - In `client/src/ui/items.test.ts`, add `price: null,` to the `item()` helper's defaults so it still type-checks.

- [ ] **Step 6: Run everything.** Run `cargo test -p fightworld-protocol && cargo test --workspace && (cd client && npm run typecheck && npm test)`. Expected: all pass.

- [ ] **Step 7: Commit.**

```bash
git add crates client/src/protocol client/src/ui/items.test.ts
git commit -m "Let the innkeeper sell potions and class gear for twice what they pay for anything"
```

---

### Task 5: Client movement and camera in the tavern

**Files:**
- Create: `client/src/world/tavern.ts`, `client/src/world/tavern.test.ts`, `client/src/world/tavernFixture.ts`
- Modify: `client/src/game/prediction.ts`, `client/src/game/prediction.test.ts`, `client/src/game/orbit.ts`, `client/src/game/orbit.test.ts`

**Interfaces:**
- Consumes: `TavernData`, `Doorway` (Task 1)
- Produces:
  - `inRoom(t: TavernData, x, z): boolean`, `keepInside(t, x, z, r): { x: number; z: number }`, `passage(t, x, z): Doorway | null`, `arrivalYaw(door: Doorway): number`
  - `MoveEnv.tavern: TavernData`
  - `Predictor` goes through doorways and never draws a door's jump as movement
  - `roomFit(t: TavernData, x, z, ox, oz, margin): number`

- [ ] **Step 1: Write the failing tests.** Create the shared test data in `client/src/world/tavernFixture.ts`. It is a plain module, not a test file, so importing it does not register any test twice.

```ts
import type { TavernData } from "../protocol/TavernData";

/** For tests: the same numbers as TAVERN in crates/game/src/tavern.rs. */
export const TAVERN: TavernData = {
  x: 0,
  z: 1000,
  half_width: 10,
  half_depth: 8,
  wall: 0.5,
  entrance: { x: 0, z: -21.1, radius: 0.8, to_x: 0, to_z: 995.5, to_facing: 0 },
  exit: { x: 0, z: 993.2, radius: 0.8, to_x: 0, to_z: -18, to_facing: 0 },
  innkeeper_x: -2,
  innkeeper_z: 1006.3,
  innkeeper_facing: Math.PI,
};
```

Create `client/src/world/tavern.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { forward } from "../game/orbit";
import { arrivalYaw, inRoom, keepInside, passage } from "./tavern";
import { TAVERN } from "./tavernFixture";

describe("tavern", () => {
  it("knows the room", () => {
    expect(inRoom(TAVERN, 0, 1000)).toBe(true);
    expect(inRoom(TAVERN, 0, 0)).toBe(false);
    expect(inRoom(TAVERN, 10.5, 1000)).toBe(false);
  });

  it("keeps a body off the walls as the server does", () => {
    expect(keepInside(TAVERN, -50, 1000, 0.5)).toEqual({ x: -9, z: 1000 });
    expect(keepInside(TAVERN, 3, 1050, 0.5)).toEqual({ x: 3, z: 1007 });
  });

  it("finds the doorway someone stands in, and never at an arrival", () => {
    expect(passage(TAVERN, 0, -21.3)).toBe(TAVERN.entrance);
    expect(passage(TAVERN, 0.5, 993.2)).toBe(TAVERN.exit);
    expect(passage(TAVERN, 0, 1000)).toBeNull();
    expect(passage(TAVERN, TAVERN.entrance.to_x, TAVERN.entrance.to_z)).toBeNull();
    expect(passage(TAVERN, TAVERN.exit.to_x, TAVERN.exit.to_z)).toBeNull();
  });

  it("turns the camera to look the way a door leads", () => {
    const ahead = forward(arrivalYaw(TAVERN.entrance));
    expect(ahead.x).toBeCloseTo(0);
    expect(ahead.z).toBeCloseTo(1);
  });
});
```

Add to `prediction.test.ts`:
  - Import `TAVERN` from `../world/tavernFixture`.
  - Change `field()` to `return { radius, playerRadius: 0.5, colliders: [], creeks: [], wadeHalfWidth: 3.5, wadeSpeedFactor: 0.55, tavern: TAVERN, ...extra };`.
  - In the `moveEnvFromWorld` test object, add `tavern: TAVERN,`.
  - Add a new `describe`:

```ts
describe("the tavern", () => {
  it("holds a walker in the room instead of the world circle", () => {
    let p = { x: 0, z: 1000 };
    for (let i = 0; i < 100; i++) p = stepPosition(field(250), p, 1, 0, 7, 0.05);
    expect(p).toEqual({ x: 9, z: 1000 });
  });

  it("walks through the entrance and back out, as the server does", () => {
    const p = new Predictor(field(250), 7, 0.05, { x: 0, z: -20.5 });
    p.applyLocal(0, -1);
    expect(p.pos).toEqual({ x: TAVERN.entrance.to_x, z: TAVERN.entrance.to_z });
    const out = new Predictor(field(250), 7, 0.05, { x: 0, z: 994.2 });
    out.applyLocal(0, -1);
    expect(out.pos).toEqual({ x: TAVERN.exit.to_x, z: TAVERN.exit.to_z });
  });

  it("shows a jump through a door at once, not as a streak across the map", () => {
    const p = new Predictor(field(250), 7, 0.05, { x: 0, z: -20.5 });
    p.applyLocal(0, -1);
    expect(p.renderPos(0)).toEqual({ x: TAVERN.entrance.to_x, z: TAVERN.entrance.to_z });
  });

  it("replays a door the server has not seen yet", () => {
    const p = new Predictor(field(250), 7, 0.05, { x: 0, z: -20.5 });
    p.applyLocal(0, -1);
    p.reconcile({ x: 0, z: -20.5 }, 0);
    expect(p.pos).toEqual({ x: TAVERN.entrance.to_x, z: TAVERN.entrance.to_z });
  });
});
```

Add to `orbit.test.ts`. Import `roomFit` from `./orbit` and `TAVERN` from `../world/tavernFixture`.

```ts
describe("roomFit", () => {
  it("leaves the camera alone when it is inside the room", () => {
    expect(roomFit(TAVERN, 0, 1000, 3, 4, 0.8)).toBe(1);
  });

  it("pulls the camera in to stay inside the walls", () => {
    // From x = 5 the wall's reach is at 10 - 0.8 = 9.2: 4.2 of an 8 offset.
    expect(roomFit(TAVERN, 5, 1000, 8, 0, 0.8)).toBeCloseTo(4.2 / 8);
    expect(roomFit(TAVERN, 0, 1004, 0, 8, 0.8)).toBeCloseTo(3.2 / 8);
  });

  it("never pulls the camera all the way into the player", () => {
    expect(roomFit(TAVERN, 9.2, 1000, 8, 0, 0.8)).toBeGreaterThan(0);
  });
});
```

- [ ] **Step 2: Run them to see them fail.** Run: `cd client && npm test`. Expected: failures because `./tavern` and `roomFit` are missing.

- [ ] **Step 3: Implement `client/src/world/tavern.ts`.**

```ts
import type { Doorway } from "../protocol/Doorway";
import type { TavernData } from "../protocol/TavernData";

// Mirrors crates/game/src/tavern.rs. Keep them in step.

export function inRoom(t: TavernData, x: number, z: number): boolean {
  return Math.abs(x - t.x) <= t.half_width && Math.abs(z - t.z) <= t.half_depth;
}

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** Keeps a body of radius `r` off the room's walls. */
export function keepInside(t: TavernData, x: number, z: number, r: number): { x: number; z: number } {
  const reachX = t.half_width - t.wall - r;
  const reachZ = t.half_depth - t.wall - r;
  return { x: clamp(x, t.x - reachX, t.x + reachX), z: clamp(z, t.z - reachZ, t.z + reachZ) };
}

/** The doorway someone standing at (x, z) is in, if any. */
export function passage(t: TavernData, x: number, z: number): Doorway | null {
  for (const door of [t.entrance, t.exit]) {
    if (Math.hypot(x - door.x, z - door.z) < door.radius) return door;
  }
  return null;
}

/** The camera yaw that looks the way a doorway leads (see `forward` in game/orbit.ts). */
export function arrivalYaw(door: Doorway): number {
  return door.to_facing + Math.PI;
}
```

- [ ] **Step 4: Prediction.** In `prediction.ts`:
  - Add `tavern: TavernData;` to `MoveEnv`, and `tavern: world.tavern,` to `moveEnvFromWorld`.
  - In `stepPosition`, after `resolve`, add `if (inRoom(env.tavern, pos.x, pos.z)) return keepInside(env.tavern, p.x, p.z, env.playerRadius);`.
  - In `Predictor`, a step goes through doors the way `step_player` does after `map.step`:

```ts
  private step(pos: Vec2, moveX: number, moveZ: number): Vec2 {
    const next = stepPosition(this.env, pos, moveX, moveZ, this.speed * this.speedFactor, this.dt);
    // Players go through doorways after moving, as on the server.
    const door = passage(this.env.tavern, next.x, next.z);
    return door ? { x: door.to_x, z: door.to_z } : next;
  }
```

  - In `applyLocal`, after `this.pos = this.step(...)`, add:

```ts
    // A door moves us hundreds of units: show the arrival, not a slide across the map.
    if (Math.hypot(this.pos.x - this.prev.x, this.pos.z - this.prev.z) >= SNAP_DISTANCE) {
      this.prev = this.pos;
      this.offset = { x: 0, z: 0 };
    }
```

- [ ] **Step 5: Camera fit.** In `orbit.ts`:

```ts
/** Never pull the camera closer than this share of its distance, even with the player against a wall. */
const MIN_FIT = 0.1;

/**
 * The share of the camera's horizontal offset (ox, oz) from a player at (x, z) that keeps it inside
 * the tavern's walls, `margin` short of them: 1 when it already is.
 */
export function roomFit(t: TavernData, x: number, z: number, ox: number, oz: number, margin: number): number {
  let fit = 1;
  const limit = (pos: number, offset: number, centre: number, half: number) => {
    const reach = half - margin;
    if (offset > 0 && pos + offset > centre + reach) fit = Math.min(fit, (centre + reach - pos) / offset);
    if (offset < 0 && pos + offset < centre - reach) fit = Math.min(fit, (centre - reach - pos) / offset);
  };
  limit(x, ox, t.x, t.half_width);
  limit(z, oz, t.z, t.half_depth);
  return Math.max(MIN_FIT, fit);
}
```

(import `type { TavernData } from "../protocol/TavernData"`).

- [ ] **Step 6: Run the tests.** Run `cd client && npm run typecheck && npm test`. Expected: all pass. `game.ts` still compiles because `moveEnvFromWorld` fills in `tavern`.

- [ ] **Step 7: Commit.**

```bash
git add client/src
git commit -m "Predict walking through the tavern's doors and inside its walls, and fit the camera in the room"
```

---

### Task 6: Drawing the tavern

**Files:**
- Create: `client/src/render/tavern.ts`, `client/src/render/npcs.ts`
- Modify: `client/src/render/scene.ts`, `client/src/render/props.ts`, `client/src/render/flowers.ts`, `client/src/assets/load.ts`, `client/src/game/game.ts`

**Interfaces:**
- Consumes: `inRoom`, `roomFit`, `arrivalYaw` (Task 5); `manifest.npcs` (Task 1)
- Produces:
  - `Assets.npc(name: string): EntityView`
  - `GameScene.setIndoors(on: boolean)`, `GameScene.setYaw(yaw: number)`; `GameScene.heightAt` is the flat floor (0) in the room
  - `buildProps(world, heightAt, library)` and `buildFlowers(world, heightAt)` take a height function
  - `Orbit.yaw` is settable through `setYaw`

This task is visual. Its check is the browser walkthrough in Step 6, not unit tests.

- [ ] **Step 1: Ground.** In `scene.ts`:
  - `const heightAt = (x: number, z: number) => (inRoom(world.tavern, x, z) ? FLOOR_Y : hf.heightAt(x, z));` with `/** The tavern's floor is flat, far from any terrain. */ const FLOOR_Y = 0;`.
  - Use `heightAt` everywhere `hf.heightAt` was used: the returned `heightAt`, `follow`, and `aboveGround`.
  - Change `buildProps(world, hf, library)` to `buildProps(world: WorldData, heightAt: (x: number, z: number) => number, library: PropLibrary)`, and replace `hf.heightAt(p.x, p.z)` there with `heightAt(p.x, p.z)`. Do the same in `buildFlowers`. Pass `heightAt` from `createScene`.

- [ ] **Step 2: The innkeeper factory.** Create `client/src/render/npcs.ts`:

```ts
import type * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { clone as cloneSkinned } from "three/addons/utils/SkeletonUtils.js";
import { CharacterView } from "./characters";
import { MEDIUM_ACTIONS } from "./clips";
import type { EntityView } from "./entityView";

/** Scenery characters by manifest name, idling on the medium rig. */
export async function loadNpcFactory(
  npcs: Record<string, string>,
  loader: GLTFLoader,
  clips: Map<string, THREE.AnimationClip>,
): Promise<(name: string) => EntityView> {
  const loaded = await Promise.all(
    Object.entries(npcs).map(async ([name, path]) => [name, (await loader.loadAsync(`/assets/${path}`)).scene] as const),
  );
  const templates = new Map(loaded);
  return (name) => {
    const template = templates.get(name);
    if (!template) throw new Error(`NPC ${name} is not in the asset manifest`);
    return new CharacterView(cloneSkinned(template), clips, MEDIUM_ACTIONS);
  };
}
```

In `load.ts`, add `npc: (name: string) => EntityView` to `Assets`, load it with `loadNpcFactory(manifest.npcs, loader, medium)` in the second `Promise.all`, and return it.

- [ ] **Step 3: Decorations, lights and the innkeeper.** Create `client/src/render/tavern.ts`:

```ts
import * as THREE from "three";
import type { TavernData } from "../protocol/TavernData";
import type { EntityView } from "./entityView";
import type { PropLibrary } from "./props";

/** Tops of the tables and of the bar, from the Dungeon Pack models. */
const TABLE_TOP = 1;
const BAR_TOP = 1;
const TORCH_HEIGHT = 2.6;

export interface TavernView {
  group: THREE.Group;
  update(dt: number): void;
}

function put(group: THREE.Group, props: PropLibrary, name: string, x: number, y: number, z: number, rot = 0): void {
  const template = props.get(name);
  if (!template) return;
  const copy = template.clone();
  copy.position.set(x, y, z);
  copy.rotation.y = rot;
  group.add(copy);
}

/**
 * What the server's placements cannot say: things standing on tables and the bar, torches on the
 * walls, warm light, and the innkeeper behind the bar. Offsets match tavern_room in crates/game/src/layout.rs.
 */
export function buildTavern(t: TavernData, props: PropLibrary, innkeeper: EntityView): TavernView {
  const group = new THREE.Group();
  for (const [dx, dz] of [[-5, -2], [4, -3], [6, 2]]) put(group, props, "candle_lit", t.x + dx, TABLE_TOP, t.z + dz);
  for (const dx of [-4.6, -0.4, 1.3]) put(group, props, "bottle_A_brown", t.x + dx, BAR_TOP, t.z + 4.5);
  const inner = t.wall + 0.05;
  for (const dz of [-4, 4]) {
    put(group, props, "torch_mounted", t.x - t.half_width + inner, TORCH_HEIGHT, t.z + dz, Math.PI / 2);
    put(group, props, "torch_mounted", t.x + t.half_width - inner, TORCH_HEIGHT, t.z + dz, -Math.PI / 2);
  }
  for (const [dx, dz] of [[-5, -2], [4, 0], [-2, 5]]) {
    const light = new THREE.PointLight(0xffb066, 30, 16, 2);
    light.position.set(t.x + dx, 3.2, t.z + dz);
    group.add(light);
  }
  innkeeper.object.position.set(t.innkeeper_x, 0, t.innkeeper_z);
  innkeeper.object.rotation.y = t.innkeeper_facing;
  group.add(innkeeper.object);
  return { group, update: (dt) => innkeeper.update(dt) };
}
```

- [ ] **Step 4: The indoor look and the camera.** In `scene.ts`:
  - `createScene(canvas, world, props, innkeeper: EntityView)` adds `buildTavern(world.tavern, props, innkeeper).group` to the scene and calls its `update` from `render` with the frame time. Add `private`-style state `let lastRender = 0`, and in `render` use `tavern.update(timeSeconds - lastRender || 0); lastRender = timeSeconds;`.
  - Indoors, the sky goes dark and the sun dims, so the room reads as a warm, enclosed space:

```ts
const INDOORS = 0x1d140d;
// ...
    setIndoors: (on) => {
      const color = new THREE.Color(on ? INDOORS : SKY);
      scene.background = color;
      scene.fog = on ? new THREE.Fog(INDOORS, 30, 70) : new THREE.Fog(SKY, 90, 230);
      hemisphere.intensity = on ? 0.45 : 1.2;
      sun.intensity = on ? 0.35 : 1.6;
    },
    setYaw: (yaw) => {
      orbit.yaw = yaw;
    },
```

    (keep `hemisphere` and `sun` in variables).
  - In `follow`, keep the camera inside the walls:

```ts
      const o = orbitOffset(orbit.yaw, orbit.pitch, DISTANCE * zoom);
      const fit = inRoom(world.tavern, x, z) ? roomFit(world.tavern, x, z, o.x, o.z, CAMERA_MARGIN) : 1;
      const cx = x + o.x * fit;
      const cz = z + o.z * fit;
      camera.position.set(cx, aboveGround(look + o.y * fit, heightAt(cx, cz)), cz);
```

    with `/** How far the camera keeps from the tavern's walls. */ const CAMERA_MARGIN = 0.8;`. Add `setIndoors` and `setYaw` to the `GameScene` interface with doc comments.

- [ ] **Step 5: Wire it into the game.** In `game.ts`:
  - `world = createScene(canvas, msg.world, assets.props, assets.npc("Innkeeper"));` and keep `tavern = msg.world.tavern` in a `let tavern: TavernData | null = null;`.
  - In `frame`, after `const p = predictor.renderPos(acc / dt);`:

```ts
    const inside = tavern !== null && inRoom(tavern, p.x, p.z);
    if (inside !== indoors) {
      indoors = inside;
      world.setIndoors(inside);
      // Look the way the door leads, so the room (or the plaza) opens up in front of the player.
      if (tavern) world.setYaw(arrivalYaw(inside ? tavern.entrance : tavern.exit));
      aim = forward(world.yaw);
    }
```

    with `let indoors = false;` next to `aim`.

- [ ] **Step 6: Look at it.** Run `cd client && npm run typecheck && npm test && npm run build`, then start the server with preview_start `{name: "fightworld"}` (it serves `client/dist`). Sign in with the dev login, press Play, walk to the tavern's door south of the plaza, and step in. Check:
  - (a) The tavern building's door faces the plaza and the entrance trigger is in front of it. If the model's door faces another way, change the building's rotation in `layout.rs`, not the trigger, and re-run Task 1's tests.
  - (b) Inside: wooden floor, walls with the doorway behind you, the bar with shelves and kegs, the innkeeper idling behind the bar, candles and torches, warm light, dark background, no terrain or sky visible.
  - (c) The camera stays inside the walls as you turn and walk to the corners. Walls that hide the player dissolve.
  - (d) Walls and furniture block walking with no visible rubber-banding.
  - (e) Walking back out lands on the plaza facing away from the tavern, with daylight restored and a "Protected" plate briefly.
  - (f) The console shows no errors and no missing-model warnings.

  Tune light intensities, decoration offsets, wall rotations or the innkeeper's facing until it looks right. If a wall's inner face points outward, rotate it by π. Take a screenshot inside the room for the summary.

- [ ] **Step 7: Commit.**

```bash
git add client/src
git commit -m "Draw the tavern's room warm and lit, with the innkeeper behind the bar, and keep the camera inside"
```

---

### Task 7: The shop panel and leaving the game

**Files:**
- Create: `client/src/ui/shop.ts`
- Modify: `client/src/ui/items.ts`, `client/src/ui/items.test.ts`, `client/src/ui/hud.ts`, `client/src/game/game.ts`, `client/src/style.css`

**Interfaces:**
- Consumes: `ItemInfo.price`, `ClientMsg::{Buy, Sell, LeaveGame}` (Tasks 3–4), `inRoom` (Task 5), `TavernData.innkeeper_*`
- Produces: `forSale(items, cls): ItemInfo[]`, `buyable(item, inventory, items): "ok" | "gold" | "room"`; `createShopPanel(root, send): ShopPanel`; `Hud.setNotice(text)`

- [ ] **Step 1: Write the failing tests** in `client/src/ui/items.test.ts`. Extend the imports with `buyable` and `forSale`.

```ts
describe("the innkeeper's shop", () => {
  const stock = [
    item(0, { name: "Sword", slot: "Weapon", class: "Knight", price: 20 }),
    item(1, { name: "Health Potion", potion: "Health", max_stack: 5, price: 20 }),
    item(2, { name: "Staff", slot: "Weapon", class: "Mage", price: 20 }),
    item(3, { name: "Gem", max_stack: 5 }),
  ];
  const bags = (gold: number, filled: number, stack: { item: number; count: number } | null = null): InventoryView => {
    const slots: InventoryView["slots"] = Array(16).fill(null);
    for (let i = 0; i < filled; i++) slots[i] = { item: 3, count: 5 };
    if (stack) slots[15] = stack;
    return { gold, slots, weapon: null, offhand: null, trinket: null };
  };

  it("offers potions and the buyer's own class gear", () => {
    expect(forSale(stock, "Knight").map((i) => i.name)).toEqual(["Sword", "Health Potion"]);
  });

  it("knows when the gold or the room is missing", () => {
    expect(buyable(stock[1], bags(20, 0), stock)).toBe("ok");
    expect(buyable(stock[1], bags(19, 0), stock)).toBe("gold");
    expect(buyable(stock[0], bags(100, 16), stock)).toBe("room");
    // A full bag still takes a potion that tops up a stack.
    expect(buyable(stock[1], bags(100, 15, { item: 1, count: 4 }), stock)).toBe("ok");
    expect(buyable(stock[1], bags(100, 15, { item: 1, count: 5 }), stock)).toBe("room");
  });
});
```

- [ ] **Step 2: Run them to see them fail.** Run `cd client && npm test`. Expected: failures because `forSale` and `buyable` are not exported.

- [ ] **Step 3: Helpers** in `ui/items.ts`:

```ts
/** What the innkeeper offers a character of `cls`: potions, and gear that class wears. */
export function forSale(items: ItemInfo[], cls: ClassId): ItemInfo[] {
  return items.filter((i) => i.price !== null && (i.class === null || i.class === cls));
}

/** Whether buying one `item` would go through, or what stops it. Mirrors `buy` in crates/game/src/world/inn.rs. */
export function buyable(item: ItemInfo, inventory: InventoryView, items: ItemInfo[]): "ok" | "gold" | "room" {
  if (item.price === null || inventory.gold < item.price) return "gold";
  const room = inventory.slots.some(
    (s) => s === null || (s.item === item.id && s.count < (items[s.item]?.max_stack ?? 1)),
  );
  return room ? "ok" : "room";
}
```

- [ ] **Step 4: The panel.** Create `ui/shop.ts`. It reuses the inventory panel's look (`inv-panel`, `inv-cell` and `RARITY_COLORS`) and adds a list of wares and a leave button.

```ts
import type { ClassId } from "../protocol/ClassId";
import type { ClientMsg } from "../protocol/ClientMsg";
import type { InventoryView } from "../protocol/InventoryView";
import type { ItemInfo } from "../protocol/ItemInfo";
import { RARITY_COLORS, buyable, forSale } from "./items";

export interface ShopPanel {
  render(view: InventoryView, items: ItemInfo[], cls: ClassId): void;
  /** Opens or closes the panel; returns whether it is now open. */
  toggle(): boolean;
  close(): void;
  readonly open: boolean;
  dispose(): void;
}

const REFUSED = { gold: "Not enough gold", room: "No room in your bags" };

function button(parent: HTMLElement, className: string, text: string): HTMLButtonElement {
  const el = document.createElement("button");
  el.className = className;
  el.type = "button";
  // A clicked button must not keep focus, or the next Space (dodge) would click it again.
  el.tabIndex = -1;
  el.onmousedown = (e) => e.preventDefault();
  el.textContent = text;
  parent.append(el);
  return el;
}

/** The innkeeper: buy wares, sell what is in the bags one at a time, or leave the game safely. */
export function createShopPanel(root: HTMLElement, send: (msg: ClientMsg) => void): ShopPanel {
  const panel = document.createElement("div");
  panel.className = "inv-panel shop-panel";
  panel.hidden = true;
  root.append(panel);

  return {
    render: (view, items, cls) => {
      panel.replaceChildren();
      const title = document.createElement("h2");
      title.textContent = `The innkeeper — you have ${view.gold} gold`;
      panel.append(title);
      const wares = document.createElement("div");
      wares.className = "shop-wares";
      panel.append(wares);
      for (const item of forSale(items, cls)) {
        const el = button(wares, "shop-ware", `${item.name} — ${item.price} gold`);
        el.style.borderColor = RARITY_COLORS[item.rarity];
        const verdict = buyable(item, view, items);
        el.disabled = verdict !== "ok";
        el.title = verdict === "ok" ? `${item.effect}\nClick to buy` : REFUSED[verdict];
        el.onclick = () => send({ type: "Buy", item: item.id });
      }
      const sell = document.createElement("h3");
      sell.textContent = "Sell (click an item, one at a time)";
      panel.append(sell);
      const bags = document.createElement("div");
      bags.className = "inv-bags";
      panel.append(bags);
      view.slots.forEach((stack, i) => {
        const item = stack ? items[stack.item] : undefined;
        const el = button(bags, item ? "inv-cell" : "inv-cell empty", item ? item.name : "");
        if (!item || !stack) return;
        el.style.borderColor = RARITY_COLORS[item.rarity];
        el.title = `Sell ${item.name} for ${item.value} gold`;
        if (stack.count > 1) {
          const n = document.createElement("b");
          n.textContent = String(stack.count);
          el.append(n);
        }
        el.onclick = () => send({ type: "Sell", slot: i });
      });
      const leave = button(panel, "shop-leave", "Leave the game");
      leave.title = "Your character rests here; everything you carry is saved.";
      leave.onclick = () => send({ type: "LeaveGame" });
      const help = document.createElement("p");
      help.textContent = "F or click the world: close";
      panel.append(help);
    },
    toggle: () => {
      panel.hidden = !panel.hidden;
      return !panel.hidden;
    },
    close: () => {
      panel.hidden = true;
    },
    get open() {
      return !panel.hidden;
    },
    dispose: () => panel.remove(),
  };
}
```

CSS in `style.css`:

```css
.shop-panel h3 { margin: 8px 0 6px; font-size: 13px; color: #7a5230; }
.shop-wares { display: flex; flex-direction: column; gap: 4px; max-height: 220px; overflow-y: auto; }
.shop-ware, .shop-leave {
  font: inherit; font-size: 12px; text-align: left; padding: 5px 8px; background: #fff; color: #4a3520;
  border: 2px solid #c9a36b; border-radius: 8px; cursor: pointer;
}
.shop-ware:disabled { opacity: 0.45; cursor: default; }
.shop-leave { margin-top: 10px; width: 100%; text-align: center; font-weight: 800; background: #7a5230; color: #fff8e7; border-color: #7a5230; }
.hud-notice { position: absolute; top: 16px; left: 50%; transform: translateX(-50%); padding: 4px 14px;
  background: rgba(42, 28, 18, 0.8); color: #ffe08a; border-radius: 8px; font-weight: 700; pointer-events: none; }
.hud-notice[hidden] { display: none; }
```

- [ ] **Step 5: HUD notice.** In `hud.ts`:
  - Add `/** A line at the top of the screen, such as where the player is; empty hides it. */ setNotice(text: string): void;` to `Hud`.
  - Create `const notice = element("div", "hud-notice", root); notice.hidden = true;`. Implement `setNotice` like `setPrompt`, and remove `notice` in `dispose`.

- [ ] **Step 6: Wire it in `game.ts`.**
  - `const shop = createShopPanel(hudRoot, (msg) => conn.send(msg));`, disposed in `end`.
  - `renderPanel` renders both: `if (inventory && cls) { panel.render(inventory, items, cls); shop.render(inventory, items, cls); }`.
  - Add `/** How close to the innkeeper the shop can be opened. */ const SHOP_RANGE = 4;` and `const nearInnkeeper = (x: number, z: number) => tavern !== null && inRoom(tavern, x, z) && Math.hypot(x - tavern.innkeeper_x, z - tavern.innkeeper_z) <= SHOP_RANGE;`. Track the last rendered position in `let here = { x: 0, z: 0 };`, set in `frame` from `p`.
  - `input.onKey`:

```ts
    if (code === "KeyF") {
      if (nearInnkeeper(here.x, here.z)) {
        panel.close();
        if (shop.toggle()) input.release();
        else input.capture();
      } else conn.send({ type: "PickUp" });
    } else if (code === "KeyI") {
      shop.close();
      // The bags need the cursor; closing them hands the mouse back to the game.
      if (panel.toggle()) input.release();
      else input.capture();
    }
```

    with the potion keys unchanged.
  - `input.onCaptureClick = () => { panel.close(); shop.close(); };`
  - `hud?.setCaptured(input.captured, panel.open || shop.open);`
  - When `inside` changes to false (Task 6's block), also call `shop.close()`.
  - Prompt and notice:

```ts
    const near = dead ? null : drops?.nearest(p.x, p.z);
    hud?.setPrompt(nearInnkeeper(p.x, p.z) ? "F  Trade with the innkeeper" : near ? `F  Pick up ${near.label}` : "");
    hud?.setNotice(indoors ? "The Tavern — no fighting here. The innkeeper trades, and lets you leave the game safely." : "");
```

- [ ] **Step 7: Run tests and try it.** Run `cd client && npm run typecheck && npm test && npm run build`, then restart the `fightworld` preview. In the browser:
  - (a) Inside, the notice shows. At the bar the prompt reads "F  Trade with the innkeeper", and F opens the shop and frees the mouse.
  - (b) Wares show the Knight's gear and potions. Unaffordable wares are greyed out with "Not enough gold".
  - (c) Pick up gold outside first, or kill a monster for some, then buy a Health Potion. Gold drops by 20 and the potion count on the HUD rises.
  - (d) Selling a bag item raises gold by its value and decrements the stack.
  - (e) F again or a click on the world closes the shop. I and F do not both stay open.
  - (f) "Leave the game" returns to the menu with "You left the game. Your progress is saved." Pressing Play again shows the same gold, bags and gear.
  - (g) Outside, the notice is gone and F still picks things up.

  Take a screenshot of the open shop.

- [ ] **Step 8: Commit.**

```bash
git add client/src
git commit -m "Trade with the innkeeper and leave the game safely from the tavern"
```

---

### Task 8: Document and verify

**Files:**
- Modify: `README.md`

- [ ] **Step 1: README.** Under "Playing", add a row `| F (at the innkeeper) | Trade, or leave the game safely |` and change the F row to "Pick up what lies at your feet". After the paragraph on dying and disconnecting, add:

  > The tavern on the south side of the village plaza is a safe place: walk in through its door and nobody can fight or be hurt, and monsters lose interest. The innkeeper behind the bar sells potions and common and rare gear for your class, and buys anything you carry for half of what they sell it for. **Leave the game** in the innkeeper's panel saves your character and ends the session with nothing lost; that is the only way to leave without paying the death losses. Closing the tab or signing out while in the tavern is just as safe. Walking back out gives 3 seconds of protection. The room's layout lives in `crates/game/src/tavern.rs` and `layout.rs`; shop prices in `crates/game/src/items/defs.rs` (`ItemDef::price`).

  Replace the sentence "Signing out in the world counts as quitting." with "Signing out outside the tavern counts as quitting."

- [ ] **Step 2: Full verification.**
  - `cargo fmt --check`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo test --workspace`
  - `cd client && npm run typecheck && npm test && npm run build`

  Expected: everything passes with no warnings. Then, with the `fightworld` preview running, open two tabs signed in as different dev accounts.
  - (a) Player A waits inside while player B stays outside. Neither sees the other.
  - (b) Player B follows A in. They see each other, and B's attacks do nothing.
  - (c) Player A closes their tab while inside. After 10 seconds A's plate disappears for B with no death. A signs back in and finds their gold and gear intact.
  - (d) With `WORLD_SEED` set, so monsters spawn, a monster chasing a player to the door gives up once they are inside.

- [ ] **Step 3: Commit.**

```bash
git add README.md
git commit -m "Document the tavern, its shop and leaving safely"
```

---

## Verification (whole plan)

- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`, which covers new `tavern_room`, `tavern` and `items` tests, `game_loop` unit tests and the `ws` end-to-end leave test.
- `cd client && npm run typecheck && npm test && npm run build`
- Browser walkthrough with the `fightworld` preview (Tasks 6–8): enter and leave the tavern, check the room renders and the camera stays inside, trade, and leave the game and come back with everything intact. Screenshots of the room and the shop go in the final summary.
