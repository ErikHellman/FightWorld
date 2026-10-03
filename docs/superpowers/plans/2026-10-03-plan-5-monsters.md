# FightWorld Plan 5: Monsters — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The world fills with monsters while people play: skeletons around the graveyard, orcs in the wilds, plant warriors along the forest edge, werewolves at night and two rare bosses. They notice players who come close, chase and fight them with the same attacks, projectiles and statuses players use, grow stronger with distance from the village, die, and are replaced.

**Architecture:** `World` stops being a map of players and becomes a map of *fighters* (`world/fighter.rs`): everything combat touches — health, statuses, cooldowns, actions — lives there, and only the steering differs: players have a `Pilot` (queued inputs), monsters a `Brain` (target, home, stroll). Monster kinds are data (`monsters/defs.rs`): health, speed, size, aggro range and two `SkillDef`s built from the existing combat `Effect` primitives. A spawner keeps the population at a target that grows with players online and rises at night, using a server-side `Clock`. The server announces monsters with the existing `Spawned`/`Despawned` messages and limits snapshots to an area of interest; the client draws monsters with their own models, Rig_Large animations where needed, weapons in hand and red nameplates.

**Tech Stack:** unchanged.

**Spec:** `docs/superpowers/specs/2026-10-03-fightworld-design.md` (sections "Monsters", "World" → Clock, "Characters" → models and animations, "Networking" → area of interest)

## Scope notes

- Killing a monster gives nothing yet: XP and loot are Plan 6. `Died { killer }` already names who did it.
- The tavern is Plan 7. A monster drops its target when the target dies, leaves the world or hides in stealth; Plan 7 adds "entered the tavern" to the same check (`huntable` in `world/monsters.rs`).
- The clock runs on the server only. Night already matters (werewolves, faster spawns, +1 level) but the client shows no day/night until Plan 8.
- Free-for-all: monster attacks hurt anything in reach, other monsters included. Monsters only ever *hunt* players.
- One rule the spec does not spell out: a monster with no target that is hit by a player turns on that player, however far away. Without it a ranger could shoot monsters from beyond their aggro range for free.
- Every monster is slower than a player, so a player can always walk away from a fight.
- Snapshots now carry only entities within 80 units of the viewer (`VIEW_RADIUS`); `Spawned` still goes to everyone.
- Nameplates show levels for everyone (players are level 6 until Plan 6).

## Global Constraints

- All earlier Global Constraints still hold (the client never decides a hit, damage, death or cooldown; `World` stays deterministic; events are reliable and snapshots droppable; health on the wire is a whole number from 0 to `max_hp`).
- Monster numbers live only in `crates/game/src/monsters/defs.rs`; spawning numbers only in `crates/game/src/monsters/spawn.rs`.
- `World::new` never spawns monsters by itself; only `set_spawning(true)` does. The server turns it on for generated worlds (`WORLD_SEED` set) and leaves it off for the flat test world, so existing tests keep their exact entity counts.
- Monster AI and spawning use only the world's own `Rng`.
- Monster kinds are named the same in Rust (`MonsterKind`), on the wire and in `client/public/assets/manifest.json`.
- Day: 24 real minutes — dawn 3, day 12, dusk 3, night 6 — owned by the server.

## Review Focus

1. A monster's target disconnects, dies or turns invisible mid-chase: the monster picks the nearest other player in range or goes back to strolling, never chases a ghost and never panics (Task 4, `a_monster_sticks_to_its_target_until_the_target_is_gone`, `a_dead_or_hidden_target_frees_the_monster`).
2. A player hits a monster from beyond its aggro range: the monster turns on them instead of standing there taking it (Task 4, `hitting_a_monster_from_afar_makes_it_fight_back`).
3. Spawning: never within sight of a player, never inside a building, a crypt or a creek, never outside its habitat (Task 5, `spawns_keep_to_habitats_and_away_from_players_and_obstacles`).
4. Population bounds: nobody online means no spawning; the count never passes the target; limited kinds and bosses never exceed their limit, and a slain boss stays away for its delay (Task 5, `nobody_online_means_no_monsters`, `limits_hold_and_a_slain_boss_stays_away_for_its_delay`).
5. An entity that leaves a player's view and comes back far away appears at its new spot rather than gliding across the map from the old one (Task 7, `clear forgets old samples`, plus the game wiring that calls it).

## File structure

| Path | Responsibility |
|---|---|
| `crates/protocol/src/lib.rs` | `MonsterKind`, `Body`, `EntityInfo { body, level }` |
| `crates/game/src/world/mod.rs` | `World`: public API, tick order, players' input stepping, snapshots |
| `crates/game/src/world/fighter.rs` | `Fighter` (shared combat state), starting actions, running wind-ups and dashes |
| `crates/game/src/world/combat.rs` | Effects coming due: hits, shots, deployables, death, player respawn |
| `crates/game/src/world/monsters.rs` | `Brain`, monster AI, corpses, the roster of monsters coming and going |
| `crates/game/src/world/spawner.rs` | Keeping the population up; night-only monsters leaving at dawn |
| `crates/game/src/monsters/defs.rs` | The monster table, levels and level scaling |
| `crates/game/src/monsters/spawn.rs` | Population target, spawn pace, choosing a kind, habitat geometry |
| `crates/game/src/clock.rs` | Time of day |
| `crates/server/src/game_loop.rs` | Spawning on for generated worlds; broadcasting the roster |
| `tools/import-assets/import.mjs` | Monster models, Rig_Large clips, monster weapons |
| `client/src/render/clips.ts` | Clip names per rig; loading clips |
| `client/src/render/monsters.ts` | Monster views |
| `client/src/game/game.ts` | Drawing monsters; area-of-interest re-entry |

---

### Task 1: Protocol — monsters on the wire

**Files:**
- Modify: `crates/protocol/src/lib.rs`, `crates/game/src/world.rs`, `crates/server/tests/ws.rs`, `client/src/game/game.ts`
- Generated: `client/src/protocol/MonsterKind.ts`, `client/src/protocol/Body.ts`, `client/src/protocol/EntityInfo.ts`

**Interfaces:**
- Produces:
  - `MonsterKind::{SkeletonMinion, SkeletonRogue, SkeletonWarrior, SkeletonMage, Necromancer, SkeletonGolem, OrcRaider, OrcBrute, PlantWarrior, Werewolf, BlackKnight}` (`Copy`, `Ord`, `Hash`), `MonsterKind::ALL: [MonsterKind; 11]` in that order
  - `Body::{Player { appearance: Appearance }, Monster { kind: MonsterKind }}` (`Copy`, serde-tagged by `type`)
  - `EntityInfo { id: EntityId, name: String, body: Body, level: u32, max_hp: u16 }` (replaces the `appearance` field)

- [ ] **Step 1: Write the failing tests**

Add inside `mod tests` in `crates/protocol/src/lib.rs`:

```rust
    #[test]
    fn spawned_monsters_and_players_round_trip() {
        let rogue = Appearance { class: ClassId::Rogue, color_scheme: 1, show_headgear: false, show_back: true };
        for body in [Body::Monster { kind: MonsterKind::SkeletonGolem }, Body::Player { appearance: rogue }] {
            let info = EntityInfo { id: 9, name: "Skeleton Golem".into(), body, level: 12, max_hp: 1060 };
            let msg = ServerMsg::Spawned { info };
            assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
        }
    }

    #[test]
    fn bodies_are_tagged_by_type_and_monsters_go_by_name() {
        let bytes = encode(&Body::Monster { kind: MonsterKind::OrcBrute });
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("type") && text.contains("Monster") && text.contains("OrcBrute"));
        assert_eq!(MonsterKind::ALL.len(), 11);
        assert_eq!(MonsterKind::ALL[0], MonsterKind::SkeletonMinion);
        assert_eq!(MonsterKind::ALL[10], MonsterKind::BlackKnight);
    }
```

Run: `cargo test -p fightworld-protocol`
Expected: compile errors (`Body`, `MonsterKind` not found; `EntityInfo` has no field `body`).

- [ ] **Step 2: Implement the protocol**

In `crates/protocol/src/lib.rs`, after `struct Appearance`, add:

```rust
/// Every kind of monster. The names are also the keys of `monsters` in the client's asset manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum MonsterKind {
    SkeletonMinion,
    SkeletonRogue,
    SkeletonWarrior,
    SkeletonMage,
    Necromancer,
    SkeletonGolem,
    OrcRaider,
    OrcBrute,
    PlantWarrior,
    Werewolf,
    BlackKnight,
}

impl MonsterKind {
    pub const ALL: [MonsterKind; 11] = [
        MonsterKind::SkeletonMinion,
        MonsterKind::SkeletonRogue,
        MonsterKind::SkeletonWarrior,
        MonsterKind::SkeletonMage,
        MonsterKind::Necromancer,
        MonsterKind::SkeletonGolem,
        MonsterKind::OrcRaider,
        MonsterKind::OrcBrute,
        MonsterKind::PlantWarrior,
        MonsterKind::Werewolf,
        MonsterKind::BlackKnight,
    ];
}

/// What an entity is, which decides how it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum Body {
    Player { appearance: Appearance },
    Monster { kind: MonsterKind },
}
```

Replace `EntityInfo` with:

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EntityInfo {
    pub id: EntityId,
    pub name: String,
    pub body: Body,
    pub level: u32,
    pub max_hp: u16,
}
```

- [ ] **Step 3: Keep the rest compiling**

- `crates/game/src/world.rs`: import `Body`; `info` returns
  ```rust
  EntityInfo { id, name: p.name.clone(), body: Body::Player { appearance: p.appearance }, level: p.level, max_hp: p.max_hp() as u16 }
  ```
  and the test `info_reports_sanitised_name_look_and_health` expects
  ```rust
  let expected = EntityInfo {
      id,
      name: "Bo".into(),
      body: Body::Player { appearance: look(ClassId::Druid) },
      level: STARTING_LEVEL,
      max_hp: 100,
  };
  ```
- `crates/server/tests/ws.rs`: in `players_join_as_their_stored_character` replace `assert_eq!(info.appearance, look.appearance);` with `assert_eq!(info.body, Body::Player { appearance: look.appearance });` and import `Body`.
- `client/src/game/game.ts`, in `case "Spawned"`, replace `const view = assets.characters(msg.info.appearance);` with:
  ```ts
        const body = msg.info.body;
        // Monsters are drawn from Task 7 on.
        if (body.type !== "Player") break;
        const view = assets.characters(body.appearance);
  ```

- [ ] **Step 4: Run tests**

Run: `cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && (cd client && npm run typecheck)`
Expected: all pass; `client/src/protocol/` gains `MonsterKind.ts` and `Body.ts`, and `EntityInfo.ts` has `body` and `level`.

- [ ] **Step 5: Commit**

```bash
git add crates client/src
git commit -m "Add monster kinds and entity bodies to the protocol"
```

---
### Task 2: World of fighters (refactor, no behaviour change)

Monsters need every rule players already have — damage, statuses, wind-ups, dashes, being hit by arcs and shots — so the shared part of `Player` becomes `Fighter`, and what only a player has (the input queue) moves into a `Pilot` kept in a separate map. `world.rs` is split into a module directory because monsters would push it past 1500 lines. Hit tests use each fighter's own radius instead of `PLAYER_RADIUS` (players keep 0.5, so nothing changes yet).

**Files:**
- Delete: `crates/game/src/world.rs`
- Create: `crates/game/src/world/mod.rs`, `crates/game/src/world/fighter.rs`, `crates/game/src/world/combat.rs`
- Modify: `crates/game/src/map.rs`
- Test: `crates/game/tests/map.rs` (the whole existing suite — `crates/game/tests/combat.rs` above all — must pass unchanged)

**Interfaces:**
- Consumes: `EntityInfo { body, level }` and `Body` from Task 1.
- Produces (crate-internal, used by Tasks 4 and 5):
  - `WorldMap::step_with(&self, x, z, dir_x, dir_z, speed, dt, radius: f32) -> (f32, f32)`; `step` is `step_with(…, PLAYER_RADIUS)`
  - `world::fighter::Fighter` with pub fields `name, body, level, max_hp, radius, power, x, z, facing, moving, hp, resource, cooldowns, lock, lock_move, action_facing, statuses, dash, pending, buffered, dead_for`; `Fighter::new(name: String, body: Body, level: u32, max_hp: f32, radius: f32) -> Fighter`; methods `alive`, `targetable`, `speed_factor`, `recover(dt)`, `interrupt()`, `die(secs)`, `state(id)`, `info(id)`
  - `world::fighter::{Start, begin(f, id, slot, def: &'static SkillDef, facing, events) -> Start, start_action(f, id, &MoveInput, events) -> Start, Job, job(f, id, effect) -> Job, advance_actions(f, id, &WorldMap, &mut Vec<Job>)}`
  - `World` private fields `fighters: BTreeMap<EntityId, Fighter>`, `pilots: BTreeMap<EntityId, Pilot>`; `World::damage(&mut self, source: Option<EntityId>, target: EntityId, amount: f32)` (`pub(super)`)
  - Public `World` API unchanged.

- [ ] **Step 1: Write the failing test**

Add to `crates/game/tests/map.rs`:

```rust
#[test]
fn wider_bodies_stop_further_from_obstacles() {
    let map = world();
    let tavern = map.placements.iter().find(|p| p.model == model_index("building_tavern_blue")).unwrap();
    let stop = |radius: f32| {
        let (mut x, mut z) = (tavern.x, tavern.z + tavern.collider + 4.0);
        for _ in 0..60 {
            (x, z) = map.step_with(x, z, 0.0, -1.0, 7.0, 0.05, radius);
        }
        (x - tavern.x).hypot(z - tavern.z)
    };
    assert!(stop(PLAYER_RADIUS) >= tavern.collider + PLAYER_RADIUS - 1e-3);
    assert!(stop(1.1) >= tavern.collider + 1.1 - 1e-3);
    assert!(stop(1.1) > stop(PLAYER_RADIUS) + 0.5);
    // A player-sized body moves exactly as before.
    assert_eq!(map.step_with(1.0, 2.0, 0.3, 0.4, 7.0, 0.05, PLAYER_RADIUS), map.step(1.0, 2.0, 0.3, 0.4, 7.0, 0.05));
}
```

Run: `cargo test -p fightworld-game --test map wider_bodies`
Expected: compile error, `step_with` not found.

- [ ] **Step 2: Give movement a body radius**

In `crates/game/src/map.rs` replace `step` with:

```rust
    /// One movement step for a player. Mirrored by `stepPosition` in client/src/game/prediction.ts.
    pub fn step(&self, x: f32, z: f32, dir_x: f32, dir_z: f32, speed: f32, dt: f32) -> (f32, f32) {
        self.step_with(x, z, dir_x, dir_z, speed, dt, PLAYER_RADIUS)
    }

    /// One movement step for a body of radius `radius`.
    #[allow(clippy::too_many_arguments)]
    pub fn step_with(&self, x: f32, z: f32, dir_x: f32, dir_z: f32, speed: f32, dt: f32, radius: f32) -> (f32, f32) {
        let (dx, dz) = sanitize_dir(dir_x, dir_z);
        let speed = if self.in_creek(x, z) { speed * WADE_SPEED_FACTOR } else { speed };
        let (nx, nz) = self.colliders.resolve(x + dx * speed * dt, z + dz * speed * dt, radius);
        let distance = nx.hypot(nz);
        if distance > self.radius { (nx / distance * self.radius, nz / distance * self.radius) } else { (nx, nz) }
    }
```

The arithmetic is unchanged for players, so client prediction still mirrors it exactly.

Run: `cargo test -p fightworld-game --test map`
Expected: PASS.

- [ ] **Step 3: Split the world into fighters**

`git rm crates/game/src/world.rs` and create the three files below. Every rule is carried over as it was; what changes is where state lives (`Fighter` / `Pilot`), `p.` becoming `f.`, and hit tests using `f.radius`.

`crates/game/src/world/fighter.rs`:

```rust
//! One fighter: the state players and monsters share, and how their actions start and run.

use fightworld_protocol::{
    Action, Body, EntityId, EntityInfo, EntityState, Event, FLAG_BLOCKING, FLAG_DEAD, FLAG_ENRAGED, FLAG_HINDERED,
    FLAG_PROTECTED, FLAG_STEALTH, FLAG_STUNNED,
};

use super::MoveInput;
use crate::combat::defs::{
    DODGE, ENRAGE_FACTOR, Effect, MAX_RESOURCE, RESOURCE_REGEN, SKILL_UNLOCK_LEVELS, SLOT_DODGE, SkillDef, kit,
};
use crate::combat::status::{StatusKind, Statuses};
use crate::map::WorldMap;
use crate::movement::{TICK_DT, sanitize_dir};

/// Forced movement in progress.
pub(super) struct Dash {
    pub dir_x: f32,
    pub dir_z: f32,
    pub speed: f32,
    pub left: f32,
    pub then: Option<&'static Effect>,
}

/// An action whose wind-up is still running.
pub(super) struct Pending {
    pub left: f32,
    pub effect: &'static Effect,
}

/// Anything that fights: a player or a monster.
pub(super) struct Fighter {
    pub name: String,
    pub body: Body,
    pub level: u32,
    pub max_hp: f32,
    /// How wide the body is, for walking into things and for being hit.
    pub radius: f32,
    /// Multiplier on the damage its actions deal.
    pub power: f32,
    pub x: f32,
    pub z: f32,
    pub facing: f32,
    pub moving: bool,
    pub hp: f32,
    pub resource: f32,
    /// Seconds until each slot is ready: attack, skill 1-3, dodge.
    pub cooldowns: [f32; 5],
    /// Seconds until another action may start.
    pub lock: f32,
    /// Movement multiplier while locked.
    pub lock_move: f32,
    /// Direction the current action goes in.
    pub action_facing: f32,
    pub statuses: Statuses,
    pub dash: Option<Dash>,
    pub pending: Option<Pending>,
    /// A skill or dodge pressed while busy, and the seconds it stays remembered.
    pub buffered: Option<(MoveInput, f32)>,
    /// Seconds until a dead player respawns or a dead monster is taken away; `None` while alive.
    pub dead_for: Option<f32>,
}

impl Fighter {
    pub fn new(name: String, body: Body, level: u32, max_hp: f32, radius: f32) -> Self {
        Self {
            name,
            body,
            level,
            max_hp,
            radius,
            power: 1.0,
            x: 0.0,
            z: 0.0,
            facing: 0.0,
            moving: false,
            hp: max_hp,
            resource: MAX_RESOURCE,
            cooldowns: [0.0; 5],
            lock: 0.0,
            lock_move: 1.0,
            action_facing: 0.0,
            statuses: Statuses::default(),
            dash: None,
            pending: None,
            buffered: None,
            dead_for: None,
        }
    }

    pub fn alive(&self) -> bool {
        self.dead_for.is_none()
    }

    /// Can be damaged or afflicted.
    pub fn targetable(&self) -> bool {
        self.alive() && !self.statuses.has(StatusKind::Invulnerable)
    }

    pub fn speed_factor(&self) -> f32 {
        if !self.alive() || self.dash.is_some() {
            return 0.0;
        }
        self.statuses.speed_factor() * if self.lock > 0.0 { self.lock_move } else { 1.0 }
    }

    /// Time passing: cooldowns, the action lock, statuses (and the healing they give) and resource.
    pub fn recover(&mut self, dt: f32) {
        for cooldown in &mut self.cooldowns {
            *cooldown = (*cooldown - dt).max(0.0);
        }
        self.lock = (self.lock - dt).max(0.0);
        self.hp = (self.hp + self.statuses.tick(dt)).min(self.max_hp);
        self.resource = (self.resource + RESOURCE_REGEN * dt).min(MAX_RESOURCE);
    }

    /// Loses the swing being wound up, the leap in progress and any remembered press.
    pub fn interrupt(&mut self) {
        self.pending = None;
        self.dash = None;
        self.buffered = None;
    }

    /// Falls dead for `secs` seconds.
    pub fn die(&mut self, secs: f32) {
        self.dead_for = Some(secs);
        self.statuses.clear();
        self.interrupt();
        self.moving = false;
    }

    fn flags(&self) -> u8 {
        let s = &self.statuses;
        let mut flags = 0;
        for (on, flag) in [
            (!self.alive(), FLAG_DEAD),
            (s.has(StatusKind::Stun), FLAG_STUNNED),
            (s.has(StatusKind::Invulnerable), FLAG_PROTECTED),
            (s.has(StatusKind::Block), FLAG_BLOCKING),
            (s.has(StatusKind::Enrage), FLAG_ENRAGED),
            (s.has(StatusKind::Root) || s.has(StatusKind::Slow(0.0)), FLAG_HINDERED),
            (s.has(StatusKind::Stealth), FLAG_STEALTH),
        ] {
            if on {
                flags |= flag;
            }
        }
        flags
    }

    pub fn state(&self, id: EntityId) -> EntityState {
        EntityState {
            id,
            x: self.x,
            z: self.z,
            facing: self.facing,
            moving: self.moving,
            hp: self.hp.ceil().clamp(0.0, self.max_hp) as u16,
            flags: self.flags(),
        }
    }

    pub fn info(&self, id: EntityId) -> EntityInfo {
        EntityInfo { id, name: self.name.clone(), body: self.body, level: self.level, max_hp: self.max_hp.round() as u16 }
    }
}

#[derive(PartialEq)]
pub(super) enum Start {
    Started,
    /// Another action is still running; the press may be worth remembering.
    Busy,
    Refused,
}

/// Starts `def` in cooldown slot `slot`, going along `facing`. Refusals are silent and cost nothing.
pub(super) fn begin(
    f: &mut Fighter,
    id: EntityId,
    slot: usize,
    def: &'static SkillDef,
    facing: f32,
    events: &mut Vec<Event>,
) -> Start {
    if f.statuses.has(StatusKind::Stun) {
        return Start::Refused;
    }
    // A rooted fighter cannot roll, leap or blink, so it is not charged for trying.
    let moves = matches!(def.effect, Effect::Dash { .. } | Effect::Teleport { .. });
    if (moves && f.statuses.has(StatusKind::Root)) || f.cooldowns[slot] > 0.0 || f.resource < def.cost {
        return Start::Refused;
    }
    if f.lock > 0.0 || f.dash.is_some() || f.pending.is_some() {
        return Start::Busy;
    }
    f.resource -= def.cost;
    f.cooldowns[slot] = def.cooldown;
    f.lock = def.lock;
    f.lock_move = def.lock_move;
    // Acting gives away a hidden fighter, and attacking gives up spawn protection.
    f.statuses.remove(StatusKind::Stealth);
    if slot != SLOT_DODGE {
        f.statuses.remove(StatusKind::Invulnerable);
    }
    f.action_facing = facing;
    f.pending = Some(Pending { left: def.windup, effect: &def.effect });
    events.push(Event::Action { id, anim: def.anim });
    Start::Started
}

/// A player's button press: the class skill in that slot where they aim, or a dodge where they head.
pub(super) fn start_action(f: &mut Fighter, id: EntityId, input: &MoveInput, events: &mut Vec<Event>) -> Start {
    let slot = match input.action {
        Action::None => return Start::Refused,
        Action::Attack => 0,
        Action::Skill1 => 1,
        Action::Skill2 => 2,
        Action::Skill3 => 3,
        Action::Dodge => SLOT_DODGE,
    };
    let Body::Player { appearance } = f.body else { return Start::Refused };
    let kit = kit(appearance.class);
    let def: &'static SkillDef = match slot {
        0 => &kit.attack,
        SLOT_DODGE => &DODGE,
        _ if f.level < SKILL_UNLOCK_LEVELS[slot - 1] => return Start::Refused,
        _ => &kit.skills[slot - 1],
    };
    let (mx, mz) = sanitize_dir(input.move_x, input.move_z);
    let facing = if slot == SLOT_DODGE && (mx != 0.0 || mz != 0.0) { mx.atan2(mz) } else { f.facing };
    begin(f, id, slot, def, facing, events)
}

/// An effect that has come due, applied once no fighter is borrowed.
pub(super) struct Job {
    pub owner: EntityId,
    pub effect: &'static Effect,
    pub x: f32,
    pub z: f32,
    pub facing: f32,
    pub mult: f32,
}

pub(super) fn job(f: &Fighter, id: EntityId, effect: &'static Effect) -> Job {
    let enrage = if f.statuses.has(StatusKind::Enrage) { ENRAGE_FACTOR } else { 1.0 };
    Job { owner: id, effect, x: f.x, z: f.z, facing: f.action_facing, mult: f.power * enrage }
}

/// Carries a dash along and lets a finished wind-up go off.
pub(super) fn advance_actions(f: &mut Fighter, id: EntityId, map: &WorldMap, jobs: &mut Vec<Job>) {
    if let Some(dash) = f.dash.as_mut() {
        let (x, z) = map.step_with(f.x, f.z, dash.dir_x, dash.dir_z, dash.speed, TICK_DT, f.radius);
        f.x = x;
        f.z = z;
        dash.left -= TICK_DT;
        if dash.left <= 1e-4 {
            let then = dash.then;
            f.dash = None;
            if let Some(effect) = then {
                jobs.push(job(f, id, effect));
            }
        }
    }
    if let Some(pending) = f.pending.as_mut() {
        pending.left -= TICK_DT;
        if pending.left <= 1e-4 {
            let effect = pending.effect;
            f.pending = None;
            jobs.push(job(f, id, effect));
        }
    }
}
```

`crates/game/src/world/combat.rs`:

```rust
//! What actions do once they come due: hits, shots, deployables, death and respawn.

use std::f32::consts::TAU;

use fightworld_protocol::{DeployableKind, EntityId, Event};

use super::fighter::{Dash, Fighter, Job};
use super::{RESPAWN_SECONDS, SPAWN_PROTECTION_SECONDS, SPAWN_RADIUS, World};
use crate::combat::defs::{
    BLOCK_FACTOR, Effect, MAX_RESOURCE, Shot, TRAP_DAMAGE, TRAP_RADIUS, TRAP_ROOT, TRAP_SECONDS, TURRET_INTERVAL,
    TURRET_RANGE, TURRET_SECONDS, TURRET_SHOT,
};
use crate::combat::geometry::in_arc;
use crate::combat::status::StatusKind;
use crate::creeks::dist_to_segment;
use crate::movement::TICK_DT;

/// Respawns keep this far from every living fighter when a spot can be found.
const RESPAWN_CLEARANCE: f32 = 25.0;
/// How far in front of the character projectiles and deployables appear.
const MUZZLE: f32 = 0.8;
const DEPLOY_DISTANCE: f32 = 1.5;

/// Unit vector for a facing angle (0 looks along +Z).
fn direction(facing: f32) -> (f32, f32) {
    (facing.sin(), facing.cos())
}

pub(super) struct Projectile {
    id: u32,
    /// May have left the world since firing.
    owner: EntityId,
    shot: Shot,
    x: f32,
    z: f32,
    dir_x: f32,
    dir_z: f32,
    /// Distance it may still travel.
    left: f32,
    /// Damage multiplier fixed when it was fired.
    mult: f32,
    /// Who a piercing shot has already hit.
    hit: Vec<EntityId>,
}

pub(super) struct Deployable {
    pub id: u32,
    pub owner: EntityId,
    pub kind: DeployableKind,
    pub x: f32,
    pub z: f32,
    pub ttl: f32,
    pub cooldown: f32,
}

impl World {
    /// Living, damageable fighters other than `owner` that satisfy `reach`.
    fn targets(&self, owner: EntityId, reach: impl Fn(&Fighter) -> bool) -> Vec<EntityId> {
        self.fighters.iter().filter(|(id, f)| **id != owner && f.targetable() && reach(f)).map(|(&id, _)| id).collect()
    }

    pub(super) fn apply(&mut self, job: Job) {
        let Job { owner, x, z, facing, mult, .. } = job;
        let (dir_x, dir_z) = direction(facing);
        match *job.effect {
            Effect::Arc { range, half_angle, damage, stun } => {
                for target in self.targets(owner, |f| in_arc(x, z, facing, range, half_angle, f.x, f.z, f.radius)) {
                    self.damage(Some(owner), target, damage * mult);
                    if stun > 0.0 {
                        self.afflict(target, StatusKind::Stun, stun);
                    }
                }
            }
            Effect::Nova { radius, damage, slow } => {
                self.events.push(Event::Burst { x, z, radius });
                for target in self.targets(owner, |f| (f.x - x).hypot(f.z - z) <= radius + f.radius) {
                    self.damage(Some(owner), target, damage * mult);
                    if let Some((factor, secs)) = slow {
                        self.afflict(target, StatusKind::Slow(factor), secs);
                    }
                }
            }
            Effect::Shots { count, spread, shot } => {
                for i in 0..count {
                    let offset =
                        if count > 1 { -spread + 2.0 * spread * f32::from(i) / f32::from(count - 1) } else { 0.0 };
                    self.fire(owner, shot, x + dir_x * MUZZLE, z + dir_z * MUZZLE, facing + offset, mult);
                }
            }
            Effect::Dash { distance, duration, invulnerable, then } => {
                let Some(f) = self.fighters.get_mut(&owner) else { return };
                if !f.alive() || f.statuses.has(StatusKind::Root) {
                    return;
                }
                f.dash = Some(Dash { dir_x, dir_z, speed: distance / duration, left: duration, then });
                if invulnerable {
                    f.statuses.add(StatusKind::Invulnerable, duration + 0.1);
                }
            }
            Effect::Teleport { distance } => {
                let map = &self.map;
                let Some(f) = self.fighters.get_mut(&owner) else { return };
                if !f.alive() || f.statuses.has(StatusKind::Root) {
                    return;
                }
                // Walked in unit steps so walls stop a blink the way they stop a walk.
                let mut left = distance;
                while left > 0.0 {
                    let step = left.min(1.0);
                    (f.x, f.z) = map.step_with(f.x, f.z, dir_x, dir_z, step, 1.0, f.radius);
                    left -= step;
                }
            }
            Effect::SelfStatus { kind, duration } => {
                if let Some(f) = self.fighters.get_mut(&owner)
                    && f.alive()
                {
                    f.statuses.add(kind, duration);
                }
            }
            Effect::Deploy { kind } => {
                if !self.fighters.get(&owner).is_some_and(Fighter::alive) {
                    return;
                }
                let id = self.next_object_id;
                self.next_object_id += 1;
                let (dx, dz) = (x + dir_x * DEPLOY_DISTANCE, z + dir_z * DEPLOY_DISTANCE);
                let ttl = match kind {
                    DeployableKind::Turret => TURRET_SECONDS,
                    DeployableKind::Trap => TRAP_SECONDS,
                };
                self.deployables.push(Deployable { id, owner, kind, x: dx, z: dz, ttl, cooldown: TURRET_INTERVAL });
                self.events.push(Event::Deployed { id, kind, x: dx, z: dz });
            }
        }
    }

    fn fire(&mut self, owner: EntityId, shot: Shot, x: f32, z: f32, facing: f32, mult: f32) {
        let id = self.next_object_id;
        self.next_object_id += 1;
        let (dir_x, dir_z) = direction(facing);
        self.projectiles.push(Projectile {
            id,
            owner,
            shot,
            x,
            z,
            dir_x,
            dir_z,
            left: shot.range,
            mult,
            hit: Vec::new(),
        });
        self.events.push(Event::Shot { id, kind: shot.kind, x, z, dir_x, dir_z, speed: shot.speed, range: shot.range });
    }

    /// Takes health from a target, honouring blocks, and handles the death that may follow.
    pub(super) fn damage(&mut self, source: Option<EntityId>, target: EntityId, amount: f32) {
        let Some(f) = self.fighters.get_mut(&target) else { return };
        if !f.targetable() {
            return;
        }
        let amount = if f.statuses.has(StatusKind::Block) { amount * BLOCK_FACTOR } else { amount };
        let amount = amount.round().max(1.0).min(f.hp.ceil());
        f.hp = (f.hp - amount).max(0.0);
        self.events.push(Event::Damage { target, amount: amount as u16, x: f.x, z: f.z });
        if f.hp <= 0.0 {
            f.die(RESPAWN_SECONDS);
            if let Some(pilot) = self.pilots.get_mut(&target) {
                pilot.inputs.clear();
            }
            // A killer who has left the world gets no credit.
            let killer = source.filter(|s| *s != target && self.fighters.contains_key(s));
            self.events.push(Event::Died { id: target, killer });
        }
    }

    fn afflict(&mut self, target: EntityId, kind: StatusKind, secs: f32) {
        if let Some(f) = self.fighters.get_mut(&target)
            && f.targetable()
        {
            f.statuses.add(kind, secs);
            if kind == StatusKind::Stun {
                f.interrupt();
            }
        }
    }

    fn explode(&mut self, owner: EntityId, x: f32, z: f32, radius: f32, shot: Shot, mult: f32) {
        for target in self.targets(owner, |f| (f.x - x).hypot(f.z - z) <= radius + f.radius) {
            self.damage(Some(owner), target, shot.damage * mult);
            if shot.root > 0.0 {
                self.afflict(target, StatusKind::Root, shot.root);
            }
        }
    }

    pub(super) fn step_projectiles(&mut self) {
        let mut i = 0;
        while i < self.projectiles.len() {
            let (owner, shot, mult, ax, az, bx, bz, spent) = {
                let p = &mut self.projectiles[i];
                let step = (p.shot.speed * TICK_DT).min(p.left);
                let (ax, az) = (p.x, p.z);
                p.x += p.dir_x * step;
                p.z += p.dir_z * step;
                p.left -= step;
                (p.owner, p.shot, p.mult, ax, az, p.x, p.z, p.left <= 1e-4)
            };

            // Everyone the shot passed through this step, nearest first.
            let already = &self.projectiles[i].hit;
            let mut crossed: Vec<(f32, EntityId, f32, f32)> = self
                .fighters
                .iter()
                .filter(|(id, f)| **id != owner && f.targetable() && !already.contains(id))
                .filter(|(_, f)| dist_to_segment(f.x, f.z, ax, az, bx, bz) <= shot.radius + f.radius)
                .map(|(&id, f)| ((f.x - ax).hypot(f.z - az), id, f.x, f.z))
                .collect();
            crossed.sort_by(|a, b| a.0.total_cmp(&b.0));

            let mut end = None;
            for (_, victim, vx, vz) in crossed {
                self.projectiles[i].hit.push(victim);
                if let Some(radius) = shot.explode {
                    self.explode(owner, vx, vz, radius, shot, mult);
                    end = Some((vx, vz));
                    break;
                }
                self.damage(Some(owner), victim, shot.damage * mult);
                if shot.root > 0.0 {
                    self.afflict(victim, StatusKind::Root, shot.root);
                }
                if !shot.pierce {
                    end = Some((vx, vz));
                    break;
                }
            }
            if end.is_none() && (spent || self.map.blocked(bx, bz, shot.radius)) {
                if let Some(radius) = shot.explode {
                    self.explode(owner, bx, bz, radius, shot, mult);
                }
                end = Some((bx, bz));
            }

            match end {
                Some((x, z)) => {
                    let projectile = self.projectiles.swap_remove(i);
                    self.events.push(Event::ShotEnded { id: projectile.id, x, z, burst: shot.explode.unwrap_or(0.0) });
                }
                None => i += 1,
            }
        }
    }

    pub(super) fn step_deployables(&mut self) {
        let mut i = 0;
        while i < self.deployables.len() {
            let (id, owner, kind, x, z, mut gone, ready) = {
                let d = &mut self.deployables[i];
                d.ttl -= TICK_DT;
                d.cooldown -= TICK_DT;
                (d.id, d.owner, d.kind, d.x, d.z, d.ttl <= 0.0, d.cooldown <= 0.0)
            };
            match kind {
                DeployableKind::Turret if ready && !gone => {
                    // The nearest enemy it can see; the hidden are safe from it.
                    let target = self
                        .fighters
                        .iter()
                        .filter(|(fid, f)| **fid != owner && f.targetable() && !f.statuses.has(StatusKind::Stealth))
                        .map(|(_, f)| ((f.x - x).hypot(f.z - z), f.x, f.z))
                        .filter(|(distance, _, _)| *distance <= TURRET_RANGE)
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((_, tx, tz)) = target {
                        self.fire(owner, TURRET_SHOT, x, z, (tx - x).atan2(tz - z), 1.0);
                        self.deployables[i].cooldown = TURRET_INTERVAL;
                    }
                }
                DeployableKind::Trap if !gone => {
                    let victim = self
                        .targets(owner, |f| (f.x - x).hypot(f.z - z) <= TRAP_RADIUS + f.radius)
                        .into_iter()
                        .next();
                    if let Some(victim) = victim {
                        self.damage(Some(owner), victim, TRAP_DAMAGE);
                        self.afflict(victim, StatusKind::Root, TRAP_ROOT);
                        self.events.push(Event::Burst { x, z, radius: TRAP_RADIUS });
                        gone = true;
                    }
                }
                _ => {}
            }
            if gone {
                self.deployables.swap_remove(i);
                self.events.push(Event::Undeployed { id });
            } else {
                i += 1;
            }
        }
    }

    /// A free spot away from every living fighter, or the village plaza if none is found.
    fn respawn_point(&mut self) -> (f32, f32) {
        for _ in 0..40 {
            let angle = self.rng.range(0.0, TAU);
            let distance = self.map.radius * 0.9 * self.rng.unit().sqrt();
            let (x, z) = (angle.cos() * distance, angle.sin() * distance);
            let crowded = self.fighters.values().any(|f| f.alive() && (f.x - x).hypot(f.z - z) < RESPAWN_CLEARANCE);
            if !crowded && !self.map.blocked(x, z, 1.5) && !self.map.in_creek(x, z) {
                return (x, z);
            }
        }
        let angle = self.rng.range(0.0, TAU);
        (angle.cos() * SPAWN_RADIUS, angle.sin() * SPAWN_RADIUS)
    }

    /// Players whose death has run its course stand up somewhere new.
    pub(super) fn respawn_due(&mut self) {
        let due: Vec<EntityId> = self
            .pilots
            .keys()
            .copied()
            .filter(|id| self.fighters.get(id).is_some_and(|f| f.dead_for.is_some_and(|left| left <= 1e-4)))
            .collect();
        for id in due {
            let (x, z) = self.respawn_point();
            let Some(f) = self.fighters.get_mut(&id) else { continue };
            f.x = x;
            f.z = z;
            f.hp = f.max_hp;
            f.resource = MAX_RESOURCE;
            f.cooldowns = [0.0; 5];
            f.lock = 0.0;
            f.dead_for = None;
            f.statuses.add(StatusKind::Invulnerable, SPAWN_PROTECTION_SECONDS);
            self.events.push(Event::Respawned { id });
        }
    }
}
```

`crates/game/src/world/mod.rs` — the public API. Copy `MoveInput`, `clean_name`, `name_key`, `sanitize_name` and the whole `#[cfg(test)] mod tests` block (as updated in Task 1) from the old `world.rs` unchanged into the places marked below:

```rust
//! The simulation: players and everything they fight, their actions, shots and deployables.

mod combat;
mod fighter;

use std::collections::{BTreeMap, VecDeque};

use fightworld_protocol::{
    Action, Appearance, Body, ClassId, EntityId, EntityInfo, EntityState, Event, SelfState, SkillInfo,
};

use crate::combat::defs::{DODGE, STARTING_LEVEL, kit};
use crate::combat::status::StatusKind;
use crate::map::{PLAYER_RADIUS, WorldMap};
use crate::movement::{PLAYER_SPEED, TICK_DT};
use crate::rng::Rng;
use combat::{Deployable, Projectile};
use fighter::{Fighter, Job, Start, advance_actions, start_action};

pub const MAX_QUEUED_INPUTS: usize = 10;
pub const MAX_INPUTS_PER_TICK: usize = 3;
/// Empty ticks tolerated before a player is shown as standing still.
pub const IDLE_TICKS_BEFORE_STOP: u32 = 3;
pub const RESPAWN_SECONDS: f32 = 5.0;
pub const SPAWN_PROTECTION_SECONDS: f32 = 3.0;
const MAX_NAME_CHARS: usize = 16;
const SPAWN_RADIUS: f32 = 4.0;
/// How long a skill or dodge pressed during another action is remembered.
const ACTION_BUFFER_SECONDS: f32 = 0.3;

// [MoveInput, clean_name, name_key, sanitize_name: unchanged from the old world.rs]

/// What only a player has: the inputs that steer them.
struct Pilot {
    inputs: VecDeque<MoveInput>,
    /// Inputs this player may still apply; earns one per tick so the average rate is one step per tick.
    input_credit: usize,
    idle_ticks: u32,
    last_input_seq: u32,
}

pub struct World {
    map: WorldMap,
    rng: Rng,
    next_id: EntityId,
    next_object_id: u32,
    tick: u32,
    /// Everyone who fights, players and monsters alike.
    fighters: BTreeMap<EntityId, Fighter>,
    /// The players among the fighters.
    pilots: BTreeMap<EntityId, Pilot>,
    projectiles: Vec<Projectile>,
    deployables: Vec<Deployable>,
    events: Vec<Event>,
}

impl World {
    pub fn new(map: WorldMap) -> Self {
        Self {
            map,
            rng: Rng::new(0x5eed),
            next_id: 1,
            next_object_id: 1,
            tick: 0,
            fighters: BTreeMap::new(),
            pilots: BTreeMap::new(),
            projectiles: Vec::new(),
            deployables: Vec::new(),
            events: Vec::new(),
        }
    }

    pub fn map(&self) -> &WorldMap {
        &self.map
    }

    pub fn tick_count(&self) -> u32 {
        self.tick
    }

    pub fn add_player(&mut self, name: &str, appearance: Appearance) -> EntityId {
        let id = self.next_id;
        self.next_id += 1;
        let max_hp = kit(appearance.class).max_hp;
        let mut f = Fighter::new(sanitize_name(name), Body::Player { appearance }, STARTING_LEVEL, max_hp, PLAYER_RADIUS);
        // Spread spawns on a small ring so new players do not stack.
        let angle = id as f32 * 2.4;
        (f.x, f.z) = (angle.cos() * SPAWN_RADIUS, angle.sin() * SPAWN_RADIUS);
        f.statuses.add(StatusKind::Invulnerable, SPAWN_PROTECTION_SECONDS);
        self.fighters.insert(id, f);
        let pilot =
            Pilot { inputs: VecDeque::new(), input_credit: MAX_INPUTS_PER_TICK, idle_ticks: 0, last_input_seq: 0 };
        self.pilots.insert(id, pilot);
        id
    }

    /// Removes a player and what they deployed. Their shots already in the air fly on.
    pub fn remove_player(&mut self, id: EntityId) -> bool {
        if self.pilots.remove(&id).is_none() {
            return false;
        }
        let events = &mut self.events;
        self.deployables.retain(|d| {
            if d.owner == id {
                events.push(Event::Undeployed { id: d.id });
            }
            d.owner != id
        });
        self.fighters.remove(&id);
        true
    }

    pub fn queue_input(&mut self, id: EntityId, input: MoveInput) {
        if let Some(pilot) = self.pilots.get_mut(&id)
            && pilot.inputs.len() < MAX_QUEUED_INPUTS
        {
            pilot.inputs.push_back(input);
        }
    }

    /// Everything that happened since the last call, in order.
    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        let ids: Vec<EntityId> = self.pilots.keys().copied().collect();
        let mut jobs = Vec::new();
        for id in ids {
            self.step_player(id, &mut jobs);
        }
        // Everyone's due effects are collected before any is applied, so two fighters
        // striking on the same tick both land.
        for job in jobs {
            self.apply(job);
        }
        self.step_projectiles();
        self.step_deployables();
        self.respawn_due();
    }

    fn step_player(&mut self, id: EntityId, jobs: &mut Vec<Job>) {
        let World { map, fighters, pilots, events, .. } = self;
        let (Some(f), Some(pilot)) = (fighters.get_mut(&id), pilots.get_mut(&id)) else { return };

        if let Some(left) = f.dead_for.as_mut() {
            *left -= TICK_DT;
            // Acknowledge what arrives while dead so the client does not replay it after respawn.
            if let Some(last) = pilot.inputs.back() {
                pilot.last_input_seq = last.seq;
            }
            pilot.inputs.clear();
            f.moving = false;
            return;
        }
        f.recover(TICK_DT);

        pilot.input_credit = (pilot.input_credit + 1).min(MAX_INPUTS_PER_TICK);
        let mut applied = false;
        while pilot.input_credit > 0 {
            let Some(input) = pilot.inputs.pop_front() else { break };
            pilot.input_credit -= 1;
            applied = true;
            let aim_len = (input.aim_x * input.aim_x + input.aim_z * input.aim_z).sqrt();
            if aim_len.is_finite() && aim_len > 1e-4 && !f.statuses.has(StatusKind::Stun) && f.dash.is_none() {
                f.facing = input.aim_x.atan2(input.aim_z);
            }
            let speed = PLAYER_SPEED * f.speed_factor();
            let (x, z) = map.step(f.x, f.z, input.move_x, input.move_z, speed, TICK_DT);
            f.moving = x != f.x || z != f.z;
            f.x = x;
            f.z = z;
            pilot.last_input_seq = input.seq;
            match start_action(f, id, &input, events) {
                Start::Started => f.buffered = None,
                // A held attack repeats by itself; only skills and the dodge are worth remembering.
                Start::Busy if input.action != Action::Attack => f.buffered = Some((input, ACTION_BUFFER_SECONDS)),
                _ => {}
            }
        }
        // A press made while busy starts as soon as the character is free, if that is soon.
        if let Some((input, left)) = f.buffered.take() {
            let left = left - TICK_DT;
            if left > 0.0 && start_action(f, id, &input, events) == Start::Busy {
                f.buffered = Some((input, left));
            }
        }
        if applied {
            pilot.idle_ticks = 0;
        } else {
            pilot.idle_ticks += 1;
            if pilot.idle_ticks >= IDLE_TICKS_BEFORE_STOP {
                f.moving = false;
            }
        }
        advance_actions(f, id, map, jobs);
    }

    pub fn info(&self, id: EntityId) -> Option<EntityInfo> {
        self.fighters.get(&id).map(|f| f.info(id))
    }

    pub fn infos(&self) -> Vec<EntityInfo> {
        self.fighters.iter().map(|(&id, f)| f.info(id)).collect()
    }

    /// Every fighter, hidden or not.
    pub fn states(&self) -> Vec<EntityState> {
        self.fighters.iter().map(|(&id, f)| f.state(id)).collect()
    }

    /// What `viewer` may see: everyone except others in stealth.
    pub fn states_for(&self, viewer: EntityId) -> Vec<EntityState> {
        self.fighters
            .iter()
            .filter(|(id, f)| **id == viewer || !f.statuses.has(StatusKind::Stealth))
            .map(|(&id, f)| f.state(id))
            .collect()
    }

    /// What only a player is told about themself.
    pub fn self_state(&self, id: EntityId) -> Option<SelfState> {
        let f = self.fighters.get(&id).filter(|_| self.pilots.contains_key(&id))?;
        Some(SelfState { resource: f.resource, cooldowns: f.cooldowns, speed_factor: f.speed_factor() })
    }

    /// `Deployed` events for everything currently standing, for a client that just joined.
    pub fn deployed(&self) -> Vec<Event> {
        self.deployables.iter().map(|d| Event::Deployed { id: d.id, kind: d.kind, x: d.x, z: d.z }).collect()
    }

    /// The skill bar of a class: attack, three skills, dodge.
    pub fn kit_info(class: ClassId) -> Vec<SkillInfo> {
        let kit = kit(class);
        [&kit.attack, &kit.skills[0], &kit.skills[1], &kit.skills[2], &DODGE]
            .into_iter()
            .map(|s| SkillInfo { name: s.name.to_string(), cost: s.cost, cooldown: s.cooldown })
            .collect()
    }

    pub fn last_input_seq(&self, id: EntityId) -> Option<u32> {
        self.pilots.get(&id).map(|p| p.last_input_seq)
    }

    // --- Test and tooling support -------------------------------------------------------

    /// Puts a fighter somewhere, facing a direction.
    pub fn place(&mut self, id: EntityId, x: f32, z: f32, facing: f32) {
        if let Some(f) = self.fighters.get_mut(&id) {
            (f.x, f.z, f.facing) = (x, z, facing);
        }
    }

    pub fn set_level(&mut self, id: EntityId, level: u32) {
        if let Some(f) = self.fighters.get_mut(&id) {
            f.level = level;
        }
    }

    /// Ends spawn protection now.
    pub fn end_protection(&mut self, id: EntityId) {
        if let Some(f) = self.fighters.get_mut(&id) {
            f.statuses.remove(StatusKind::Invulnerable);
        }
    }
}

// [#[cfg(test)] mod tests: unchanged from the old world.rs, as updated in Task 1]
```

`lib.rs` already declares `pub mod world;`, which now resolves to `world/mod.rs`.

- [ ] **Step 4: Run tests**

Run: `cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass, with no test edited besides the new map test. A failure in `tests/combat.rs` means a rule changed in the move; diff the function against `git show HEAD:crates/game/src/world.rs`.

- [ ] **Step 5: Commit**

```bash
git add crates/game
git commit -m "Split the world into fighters and pilots so monsters can share combat"
```

---
### Task 3: Monster data, the clock and spawning maths

Pure data and arithmetic, no `World` yet: the monster table, what a level means, the time of day, how many monsters a world wants, which kind comes next and where each kind lives.

**Files:**
- Create: `crates/game/src/clock.rs`, `crates/game/src/monsters/mod.rs`, `crates/game/src/monsters/defs.rs`, `crates/game/src/monsters/spawn.rs`
- Modify: `crates/game/src/lib.rs`, `crates/game/src/combat/defs.rs`
- Test: `crates/game/tests/monster_data.rs` (create); clock tests inline in `clock.rs`

**Interfaces:**
- Consumes: `MonsterKind` (Task 1); `SkillDef`, `Effect`, `Shot` and the constructor helpers in `combat::defs`.
- Produces:
  - `combat::defs::{skill, shot, one, arc}` become `pub const fn` (same signatures)
  - `clock::{Clock, Phase, DAWN_SECONDS, DAY_SECONDS, DUSK_SECONDS, NIGHT_SECONDS, FULL_DAY_SECONDS, START_SECONDS}`; `Clock::at(seconds) -> Clock`, `Clock::seconds(&self) -> f32`, `Clock::advance(&mut self, dt)`, `Clock::phase(&self) -> Phase`, `Clock::is_night(&self) -> bool`
  - `monsters::defs::{Habitat, Special { skill, min_range, max_range }, MonsterDef { kind, name, max_hp, speed, radius, aggro, reach, level_bonus, attack, special, habitat, weight, limit, respawn_delay, night_only, roams }, MONSTERS: [MonsterDef; 11], monster(kind) -> &'static MonsterDef, level_at(def, x, z, night) -> u32, max_hp_at(def, level) -> f32, damage_factor(level) -> f32, MAX_LEVEL, LEVEL_DISTANCE, NIGHT_LEVEL_BONUS}`
  - `monsters::spawn::{population_target(players, night) -> usize, spawn_interval(night) -> f32, choose_kind(rng, night, present: impl Fn(MonsterKind) -> u32, waiting: impl Fn(MonsterKind) -> bool) -> Option<MonsterKind>, habitat_point(rng, Habitat, world_radius) -> (f32, f32), in_habitat(Habitat, x, z, world_radius) -> bool, MIN_POPULATION, MAX_POPULATION, SPAWN_INTERVAL, NIGHT_SPAWN_INTERVAL, SPAWN_CLEARANCE, WILDS_INNER, FOREST_EDGE_DEPTH}`

- [ ] **Step 1: Write the failing tests**

Create `crates/game/tests/monster_data.rs`:

```rust
use fightworld_game::combat::defs::Effect;
use fightworld_game::map::WORLD_RADIUS;
use fightworld_game::monsters::defs::{
    Habitat, LEVEL_DISTANCE, MAX_LEVEL, MONSTERS, damage_factor, level_at, max_hp_at, monster,
};
use fightworld_game::monsters::spawn::{
    FOREST_EDGE_DEPTH, MAX_POPULATION, MIN_POPULATION, WILDS_INNER, choose_kind, habitat_point, in_habitat,
    population_target, spawn_interval,
};
use fightworld_game::movement::PLAYER_SPEED;
use fightworld_game::rng::Rng;
use fightworld_game::zones::{FARM, GRAVEYARD, ZONES};
use fightworld_protocol::MonsterKind;

#[test]
fn the_table_has_one_entry_per_kind_in_order() {
    for (i, kind) in MonsterKind::ALL.into_iter().enumerate() {
        assert_eq!(MONSTERS[i].kind, kind);
        assert_eq!(monster(kind).kind, kind);
    }
}

#[test]
fn every_monster_can_reach_what_it_attacks_and_be_outrun() {
    for def in &MONSTERS {
        assert!(def.max_hp > 0.0 && def.radius > 0.0 && def.radius <= 1.2, "{}", def.name);
        assert!(def.speed > 0.0 && def.speed < PLAYER_SPEED, "{} must be slower than a player", def.name);
        assert!(def.aggro >= def.reach, "{} attacks from beyond where it notices", def.name);
        assert!(def.weight > 0 && def.attack.cooldown > 0.0, "{}", def.name);
        // It stops closing in at `reach`, so its attack must reach at least that far.
        match def.attack.effect {
            Effect::Arc { range, .. } => assert!(range > def.reach, "{} swings short", def.name),
            Effect::Shots { shot, .. } => assert!(shot.range > def.reach + 2.0, "{} shoots short", def.name),
            _ => panic!("{} attacks with something other than a swing or a shot", def.name),
        }
        if let Some(special) = &def.special {
            assert!(special.min_range <= special.max_range && special.skill.cooldown > 0.0, "{}", def.name);
        }
    }
}

#[test]
fn the_kinds_live_where_the_spec_puts_them() {
    use MonsterKind::*;
    for kind in [SkeletonMinion, SkeletonRogue, SkeletonWarrior, SkeletonMage, Necromancer, SkeletonGolem] {
        assert_eq!(monster(kind).habitat, Habitat::Graveyard);
    }
    assert_eq!(monster(OrcRaider).habitat, Habitat::Wilds);
    assert_eq!(monster(OrcBrute).habitat, Habitat::Wilds);
    assert_eq!(monster(PlantWarrior).habitat, Habitat::ForestEdge);
    assert!(monster(Werewolf).night_only);
    assert!(MONSTERS.iter().filter(|d| d.night_only).all(|d| d.kind == Werewolf));
    assert!(monster(BlackKnight).roams && monster(BlackKnight).limit == Some(1));
    assert_eq!(monster(SkeletonGolem).limit, Some(1));
    assert!(monster(SkeletonGolem).respawn_delay > 0.0 && monster(BlackKnight).respawn_delay > 0.0);
}

#[test]
fn levels_rise_with_distance_and_at_night_up_to_the_cap() {
    let minion = monster(MonsterKind::SkeletonMinion);
    assert_eq!(level_at(minion, 0.0, 0.0, false), 1);
    assert_eq!(level_at(minion, 0.0, 0.0, true), 2);
    assert_eq!(level_at(minion, 5.0 * LEVEL_DISTANCE + 1.0, 0.0, false), 6);
    let golem = monster(MonsterKind::SkeletonGolem);
    assert_eq!(level_at(golem, 0.0, 0.0, false), 1 + golem.level_bonus);
    assert_eq!(level_at(minion, 1e9, 0.0, true), MAX_LEVEL);
    assert_eq!(level_at(minion, f32::INFINITY, 0.0, false), MAX_LEVEL);
    assert_eq!(level_at(minion, f32::NAN, 0.0, false), 1);
}

#[test]
fn health_and_damage_grow_with_level() {
    let minion = monster(MonsterKind::SkeletonMinion);
    assert_eq!(max_hp_at(minion, 1), minion.max_hp);
    assert_eq!(max_hp_at(minion, 11), (minion.max_hp * 2.5).round());
    assert_eq!(max_hp_at(minion, 0), minion.max_hp);
    assert_eq!(damage_factor(1), 1.0);
    assert!((damage_factor(11) - 1.6).abs() < 1e-5);
}

#[test]
fn population_follows_players_online_and_night() {
    assert_eq!(population_target(0, false), 0);
    assert_eq!(population_target(0, true), 0);
    assert_eq!(population_target(1, false), MIN_POPULATION);
    assert_eq!(population_target(11, false), MAX_POPULATION);
    assert_eq!(population_target(30, false), MAX_POPULATION);
    assert_eq!(population_target(1, true), 44);
    assert_eq!(population_target(30, true), 66);
    assert!(spawn_interval(true) < spawn_interval(false));
}

#[test]
fn choosing_a_kind_respects_night_limits_and_delays() {
    let mut rng = Rng::new(3);
    let mut by_day = std::collections::BTreeSet::new();
    for _ in 0..3000 {
        by_day.insert(choose_kind(&mut rng, false, |_| 0, |_| false).unwrap());
    }
    assert!(!by_day.contains(&MonsterKind::Werewolf));
    assert_eq!(by_day.len(), MonsterKind::ALL.len() - 1, "every day kind turns up: {by_day:?}");

    let mut at_night = std::collections::BTreeSet::new();
    for _ in 0..3000 {
        at_night.insert(choose_kind(&mut rng, true, |_| 0, |_| false).unwrap());
    }
    assert!(at_night.contains(&MonsterKind::Werewolf));

    for _ in 0..3000 {
        let kind = choose_kind(
            &mut rng,
            false,
            |kind| u32::from(kind == MonsterKind::BlackKnight),
            |kind| kind == MonsterKind::SkeletonGolem,
        );
        assert_ne!(kind, Some(MonsterKind::BlackKnight), "the one Black Knight is already out");
        assert_ne!(kind, Some(MonsterKind::SkeletonGolem), "the golem is still waiting to return");
    }
    assert_eq!(choose_kind(&mut rng, false, |_| 0, |_| true), None);
}

#[test]
fn habitat_points_land_in_their_areas() {
    let mut rng = Rng::new(9);
    let graveyard = &ZONES[GRAVEYARD];
    for _ in 0..500 {
        let (x, z) = habitat_point(&mut rng, Habitat::Graveyard, WORLD_RADIUS);
        assert!((x - graveyard.x).hypot(z - graveyard.z) <= graveyard.radius + 10.0 + 1e-3);
        assert!(in_habitat(Habitat::Graveyard, x, z, WORLD_RADIUS));

        let (x, z) = habitat_point(&mut rng, Habitat::ForestEdge, WORLD_RADIUS);
        let d = x.hypot(z);
        assert!(d >= WORLD_RADIUS - FOREST_EDGE_DEPTH - 1e-3 && d <= WORLD_RADIUS - 6.0 + 1e-3, "{d}");

        for habitat in [Habitat::Wilds, Habitat::Anywhere] {
            let (x, z) = habitat_point(&mut rng, habitat, WORLD_RADIUS);
            assert!(x.hypot(z) >= WILDS_INNER - 1e-3 && x.hypot(z) <= WORLD_RADIUS - 6.0 + 1e-3);
        }
    }
    // The wilds keep out of the village, the farm and the graveyard; the graveyard is its own habitat.
    assert!(!in_habitat(Habitat::Wilds, 0.0, 0.0, WORLD_RADIUS));
    assert!(!in_habitat(Habitat::Wilds, ZONES[FARM].x, ZONES[FARM].z, WORLD_RADIUS));
    assert!(!in_habitat(Habitat::Wilds, graveyard.x, graveyard.z, WORLD_RADIUS));
    assert!(in_habitat(Habitat::Graveyard, graveyard.x, graveyard.z, WORLD_RADIUS));
    assert!(!in_habitat(Habitat::ForestEdge, 0.0, 100.0, WORLD_RADIUS));
}
```

Run: `cargo test -p fightworld-game --test monster_data`
Expected: compile errors (`monsters` module not found).

- [ ] **Step 2: Share the skill helpers**

In `crates/game/src/combat/defs.rs` change `const fn skill`, `const fn shot`, `const fn one` and `const fn arc` to `pub const fn` (the `#[allow(clippy::too_many_arguments)]` stays on `skill`). Nothing else changes.

- [ ] **Step 3: The clock**

Create `crates/game/src/clock.rs`:

```rust
//! The time of day. A day lasts 24 real minutes: dawn 3, day 12, dusk 3, night 6.

pub const DAWN_SECONDS: f32 = 180.0;
pub const DAY_SECONDS: f32 = 720.0;
pub const DUSK_SECONDS: f32 = 180.0;
pub const NIGHT_SECONDS: f32 = 360.0;
pub const FULL_DAY_SECONDS: f32 = DAWN_SECONDS + DAY_SECONDS + DUSK_SECONDS + NIGHT_SECONDS;
/// A new world starts in full daylight.
pub const START_SECONDS: f32 = DAWN_SECONDS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Dawn,
    Day,
    Dusk,
    Night,
}

/// Seconds since the last dawn began.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    seconds: f32,
}

impl Clock {
    /// The clock `seconds` after a dawn began; any value wraps into one day, and a non-finite one is dawn.
    pub fn at(seconds: f32) -> Self {
        let seconds = if seconds.is_finite() { seconds.rem_euclid(FULL_DAY_SECONDS) } else { 0.0 };
        Self { seconds }
    }

    pub fn seconds(&self) -> f32 {
        self.seconds
    }

    pub fn advance(&mut self, dt: f32) {
        *self = Self::at(self.seconds + dt);
    }

    pub fn phase(&self) -> Phase {
        let s = self.seconds;
        if s < DAWN_SECONDS {
            Phase::Dawn
        } else if s < DAWN_SECONDS + DAY_SECONDS {
            Phase::Day
        } else if s < DAWN_SECONDS + DAY_SECONDS + DUSK_SECONDS {
            Phase::Dusk
        } else {
            Phase::Night
        }
    }

    pub fn is_night(&self) -> bool {
        self.phase() == Phase::Night
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_twenty_four_minutes_in_four_phases() {
        assert_eq!(FULL_DAY_SECONDS, 24.0 * 60.0);
        assert_eq!(Clock::at(0.0).phase(), Phase::Dawn);
        assert_eq!(Clock::at(DAWN_SECONDS).phase(), Phase::Day);
        assert_eq!(Clock::at(DAWN_SECONDS + DAY_SECONDS - 0.1).phase(), Phase::Day);
        assert_eq!(Clock::at(DAWN_SECONDS + DAY_SECONDS).phase(), Phase::Dusk);
        assert_eq!(Clock::at(FULL_DAY_SECONDS - NIGHT_SECONDS).phase(), Phase::Night);
        assert!(Clock::at(FULL_DAY_SECONDS - 0.1).is_night());
        assert!(!Clock::at(START_SECONDS).is_night());
    }

    #[test]
    fn time_wraps_into_one_day() {
        let mut clock = Clock::at(FULL_DAY_SECONDS - 1.0);
        clock.advance(3.0);
        assert!((clock.seconds() - 2.0).abs() < 1e-3);
        assert_eq!(clock.phase(), Phase::Dawn);
        assert!((Clock::at(-10.0).seconds() - (FULL_DAY_SECONDS - 10.0)).abs() < 1e-3);
        assert_eq!(Clock::at(f32::NAN).seconds(), 0.0);
        assert_eq!(Clock::at(f32::INFINITY).seconds(), 0.0);
    }
}
```

- [ ] **Step 4: The monster table**

Create `crates/game/src/monsters/mod.rs`:

```rust
//! Monsters: what each kind is like, how strong it is at a level, and where and how many spawn.

pub mod defs;
pub mod spawn;
```

Create `crates/game/src/monsters/defs.rs`:

```rust
use fightworld_protocol::{Anim, MonsterKind, ProjectileKind};

use crate::combat::defs::{Effect, Shot, SkillDef, arc, one, shot, skill};
use crate::zones::{VILLAGE, ZONES};

pub const MAX_LEVEL: u32 = 30;
/// A monster gains a level for every this many units between where it spawns and the village centre.
pub const LEVEL_DISTANCE: f32 = 20.0;
/// Monsters that spawn at night are this many levels higher.
pub const NIGHT_LEVEL_BONUS: u32 = 1;
/// Each level above 1 adds this share of the level-1 health ...
const HP_PER_LEVEL: f32 = 0.15;
/// ... and this share of the level-1 damage.
const DAMAGE_PER_LEVEL: f32 = 0.06;

/// Where a kind of monster spawns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Habitat {
    /// Around the graveyard and its crypts.
    Graveyard,
    /// Open country away from the village and every other zone.
    Wilds,
    /// The band of land just inside the border forest.
    ForestEdge,
    /// Anywhere away from the village.
    Anywhere,
}

/// A second attack, used when the target is between `min_range` and `max_range` away (edge to edge).
pub struct Special {
    pub skill: SkillDef,
    pub min_range: f32,
    pub max_range: f32,
}

pub struct MonsterDef {
    pub kind: MonsterKind,
    pub name: &'static str,
    /// Health at level 1.
    pub max_hp: f32,
    pub speed: f32,
    /// Body radius, for walking into things and for being hit.
    pub radius: f32,
    /// Players this close (centre to centre) are noticed.
    pub aggro: f32,
    /// It stops closing in and attacks once its target's edge is this close.
    pub reach: f32,
    /// Levels above what its spawn point gives.
    pub level_bonus: u32,
    /// Damage is for level 1.
    pub attack: SkillDef,
    pub special: Option<Special>,
    pub habitat: Habitat,
    /// Relative chance of being the next to spawn.
    pub weight: u32,
    /// At most this many in the world at once.
    pub limit: Option<u32>,
    /// Seconds before another can spawn after one dies; 0 for none.
    pub respawn_delay: f32,
    pub night_only: bool,
    /// Wanders the whole map instead of staying near where it spawned.
    pub roams: bool,
}

const fn bolt(speed: f32, range: f32, damage: f32) -> Shot {
    shot(ProjectileKind::Bolt, speed, range, 0.4, damage)
}

/// Indexed by `MonsterKind as usize`; a test checks the order.
pub static MONSTERS: [MonsterDef; 11] = [
    MonsterDef {
        kind: MonsterKind::SkeletonMinion,
        name: "Skeleton Minion",
        max_hp: 30.0,
        speed: 4.2,
        radius: 0.5,
        aggro: 12.0,
        reach: 1.6,
        level_bonus: 0,
        attack: skill("Slash", 0.0, 1.3, 0.4, 0.8, 0.0, Anim::Slash, arc(2.4, 0.9, 6.0)),
        special: None,
        habitat: Habitat::Graveyard,
        weight: 5,
        limit: None,
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
    },
    MonsterDef {
        kind: MonsterKind::SkeletonRogue,
        name: "Skeleton Rogue",
        max_hp: 26.0,
        speed: 5.0,
        radius: 0.5,
        aggro: 14.0,
        reach: 1.4,
        level_bonus: 0,
        attack: skill("Stab", 0.0, 0.9, 0.25, 0.5, 0.0, Anim::Stab, arc(2.2, 0.7, 5.0)),
        special: None,
        habitat: Habitat::Graveyard,
        weight: 3,
        limit: None,
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
    },
    MonsterDef {
        kind: MonsterKind::SkeletonWarrior,
        name: "Skeleton Warrior",
        max_hp: 50.0,
        speed: 3.8,
        radius: 0.55,
        aggro: 12.0,
        reach: 1.8,
        level_bonus: 0,
        attack: skill("Chop", 0.0, 1.6, 0.5, 0.9, 0.0, Anim::Chop, arc(2.8, 1.0, 9.0)),
        special: Some(Special {
            skill: skill(
                "Shield Bash",
                0.0,
                8.0,
                0.35,
                0.7,
                0.0,
                Anim::Stab,
                Effect::Arc { range: 2.6, half_angle: 0.8, damage: 5.0, stun: 0.8 },
            ),
            min_range: 0.0,
            max_range: 1.8,
        }),
        habitat: Habitat::Graveyard,
        weight: 3,
        limit: None,
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
    },
    MonsterDef {
        kind: MonsterKind::SkeletonMage,
        name: "Skeleton Mage",
        max_hp: 24.0,
        speed: 3.6,
        radius: 0.5,
        aggro: 18.0,
        reach: 12.0,
        level_bonus: 0,
        attack: skill("Bolt", 0.0, 2.2, 0.6, 0.9, 0.0, Anim::Cast, one(bolt(14.0, 18.0, 7.0))),
        special: None,
        habitat: Habitat::Graveyard,
        weight: 2,
        limit: None,
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
    },
    MonsterDef {
        kind: MonsterKind::Necromancer,
        name: "Necromancer",
        max_hp: 110.0,
        speed: 3.6,
        radius: 0.55,
        aggro: 18.0,
        reach: 11.0,
        level_bonus: 2,
        attack: skill(
            "Dark Bolts",
            0.0,
            1.6,
            0.5,
            0.8,
            0.0,
            Anim::Cast,
            Effect::Shots { count: 3, spread: 0.25, shot: bolt(15.0, 18.0, 6.0) },
        ),
        special: Some(Special {
            skill: skill(
                "Chill",
                0.0,
                9.0,
                0.5,
                0.9,
                0.0,
                Anim::CastLong,
                Effect::Nova { radius: 4.5, damage: 8.0, slow: Some((0.5, 2.5)) },
            ),
            min_range: 0.0,
            max_range: 4.0,
        }),
        habitat: Habitat::Graveyard,
        weight: 1,
        limit: Some(2),
        respawn_delay: 60.0,
        night_only: false,
        roams: false,
    },
    MonsterDef {
        kind: MonsterKind::SkeletonGolem,
        name: "Skeleton Golem",
        max_hp: 400.0,
        speed: 3.4,
        radius: 1.1,
        aggro: 14.0,
        reach: 2.2,
        level_bonus: 4,
        attack: skill("Smash", 0.0, 2.0, 0.7, 1.2, 0.0, Anim::Chop, arc(3.8, 1.0, 16.0)),
        special: Some(Special {
            skill: skill(
                "Slam",
                0.0,
                10.0,
                0.8,
                1.4,
                0.0,
                Anim::Spin,
                Effect::Nova { radius: 5.0, damage: 20.0, slow: None },
            ),
            min_range: 0.0,
            max_range: 4.0,
        }),
        habitat: Habitat::Graveyard,
        weight: 1,
        limit: Some(1),
        respawn_delay: 300.0,
        night_only: false,
        roams: false,
    },
    MonsterDef {
        kind: MonsterKind::OrcRaider,
        name: "Orc Raider",
        max_hp: 44.0,
        speed: 4.6,
        radius: 0.5,
        aggro: 13.0,
        reach: 1.6,
        level_bonus: 0,
        attack: skill("Chop", 0.0, 1.2, 0.4, 0.75, 0.0, Anim::Chop, arc(2.6, 0.9, 8.0)),
        special: None,
        habitat: Habitat::Wilds,
        weight: 6,
        limit: None,
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
    },
    MonsterDef {
        kind: MonsterKind::OrcBrute,
        name: "Orc Brute",
        max_hp: 110.0,
        speed: 3.6,
        radius: 0.9,
        aggro: 12.0,
        reach: 2.0,
        level_bonus: 1,
        attack: skill("Cleave", 0.0, 2.0, 0.65, 1.1, 0.0, Anim::Chop, arc(3.4, 1.0, 14.0)),
        special: Some(Special {
            skill: skill(
                "Stomp",
                0.0,
                9.0,
                0.5,
                1.0,
                0.0,
                Anim::Spin,
                Effect::Arc { range: 3.2, half_angle: 1.2, damage: 8.0, stun: 1.0 },
            ),
            min_range: 0.0,
            max_range: 2.5,
        }),
        habitat: Habitat::Wilds,
        weight: 2,
        limit: Some(6),
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
    },
    MonsterDef {
        kind: MonsterKind::PlantWarrior,
        name: "Plant Warrior",
        max_hp: 36.0,
        speed: 4.0,
        radius: 0.5,
        aggro: 15.0,
        reach: 2.0,
        level_bonus: 0,
        attack: skill("Spear", 0.0, 1.3, 0.4, 0.8, 0.0, Anim::Stab, arc(3.0, 0.5, 7.0)),
        special: Some(Special {
            skill: skill(
                "Thorn Shot",
                0.0,
                4.0,
                0.45,
                0.8,
                0.0,
                Anim::Throw,
                one(shot(ProjectileKind::Thorn, 18.0, 16.0, 0.4, 6.0)),
            ),
            min_range: 4.0,
            max_range: 14.0,
        }),
        habitat: Habitat::ForestEdge,
        weight: 5,
        limit: None,
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
    },
    MonsterDef {
        kind: MonsterKind::Werewolf,
        name: "Werewolf",
        max_hp: 70.0,
        speed: 6.0,
        radius: 0.6,
        aggro: 18.0,
        reach: 1.5,
        level_bonus: 1,
        attack: skill("Claw", 0.0, 0.9, 0.25, 0.55, 0.0, Anim::Slash, arc(2.4, 1.0, 9.0)),
        special: Some(Special {
            skill: skill(
                "Pounce",
                0.0,
                7.0,
                0.1,
                0.5,
                0.0,
                Anim::Chop,
                Effect::Dash { distance: 6.0, duration: 0.3, invulnerable: false, then: Some(&arc(2.6, 0.9, 12.0)) },
            ),
            min_range: 4.0,
            max_range: 8.0,
        }),
        habitat: Habitat::Wilds,
        weight: 4,
        limit: Some(8),
        respawn_delay: 0.0,
        night_only: true,
        roams: false,
    },
    MonsterDef {
        kind: MonsterKind::BlackKnight,
        name: "Black Knight",
        max_hp: 600.0,
        speed: 4.4,
        radius: 1.0,
        aggro: 16.0,
        reach: 2.2,
        level_bonus: 5,
        attack: skill("Dark Slash", 0.0, 1.5, 0.5, 0.9, 0.0, Anim::Slash, arc(3.6, 1.0, 18.0)),
        special: Some(Special {
            skill: skill(
                "Whirlwind",
                0.0,
                9.0,
                0.4,
                1.0,
                0.0,
                Anim::Spin,
                Effect::Nova { radius: 4.5, damage: 22.0, slow: None },
            ),
            min_range: 0.0,
            max_range: 3.5,
        }),
        habitat: Habitat::Anywhere,
        weight: 1,
        limit: Some(1),
        respawn_delay: 900.0,
        night_only: false,
        roams: true,
    },
];

pub fn monster(kind: MonsterKind) -> &'static MonsterDef {
    &MONSTERS[kind as usize]
}

/// The level a monster of this kind has when it spawns at (x, z).
pub fn level_at(def: &MonsterDef, x: f32, z: f32, night: bool) -> u32 {
    let village = &ZONES[VILLAGE];
    let distance = (x - village.x).hypot(z - village.z);
    // `as` maps NaN to 0 and saturates huge values; the cap keeps the sum from overflowing.
    let by_distance = ((distance / LEVEL_DISTANCE) as u32).min(MAX_LEVEL);
    let night = if night { NIGHT_LEVEL_BONUS } else { 0 };
    (1 + by_distance + def.level_bonus + night).min(MAX_LEVEL)
}

pub fn max_hp_at(def: &MonsterDef, level: u32) -> f32 {
    (def.max_hp * (1.0 + HP_PER_LEVEL * level.saturating_sub(1) as f32)).round()
}

/// Multiplier on a monster's level-1 damage.
pub fn damage_factor(level: u32) -> f32 {
    1.0 + DAMAGE_PER_LEVEL * level.saturating_sub(1) as f32
}
```

- [ ] **Step 5: Spawning maths**

Create `crates/game/src/monsters/spawn.rs`:

```rust
use std::f32::consts::TAU;

use fightworld_protocol::MonsterKind;

use super::defs::{Habitat, MONSTERS};
use crate::rng::Rng;
use crate::zones::{GRAVEYARD, VILLAGE, ZONES};

pub const MIN_POPULATION: usize = 40;
pub const MAX_POPULATION: usize = 60;
/// Each player online beyond the first adds this many monsters, up to the maximum.
const PER_PLAYER: usize = 2;
/// Seconds between spawns while the world is below its population.
pub const SPAWN_INTERVAL: f32 = 1.0;
pub const NIGHT_SPAWN_INTERVAL: f32 = 0.6;
/// No monster appears closer than this to a living player.
pub const SPAWN_CLEARANCE: f32 = 35.0;
/// The wilds, and the ground roaming bosses cover, start this far from the village centre.
pub const WILDS_INNER: f32 = 70.0;
/// Depth of the forest-edge band inside the playable radius.
pub const FOREST_EDGE_DEPTH: f32 = 40.0;
/// Spawns keep this far inside the playable radius ...
const BORDER_MARGIN: f32 = 6.0;
/// ... and, outside the graveyard, this far from every zone.
const ZONE_MARGIN: f32 = 6.0;
/// The graveyard habitat reaches this far beyond the graveyard zone.
const GRAVEYARD_SPREAD: f32 = 10.0;

/// How many living monsters the world wants. Nobody online, nobody to fight: none.
pub fn population_target(players: usize, night: bool) -> usize {
    if players == 0 {
        return 0;
    }
    let base = (MIN_POPULATION + PER_PLAYER * (players - 1)).min(MAX_POPULATION);
    if night { base + base / 10 } else { base }
}

pub fn spawn_interval(night: bool) -> f32 {
    if night { NIGHT_SPAWN_INTERVAL } else { SPAWN_INTERVAL }
}

/// The next kind to spawn, by weight among those allowed now: night-only kinds only at night, kinds
/// with a limit only below it (`present` counts those in the world, corpses included), and none
/// whose respawn delay is running (`waiting`).
pub fn choose_kind(
    rng: &mut Rng,
    night: bool,
    present: impl Fn(MonsterKind) -> u32,
    waiting: impl Fn(MonsterKind) -> bool,
) -> Option<MonsterKind> {
    let allowed: Vec<(MonsterKind, u32)> = MONSTERS
        .iter()
        .filter(|d| night || !d.night_only)
        .filter(|d| d.limit.is_none_or(|limit| present(d.kind) < limit))
        .filter(|d| !waiting(d.kind))
        .map(|d| (d.kind, d.weight))
        .collect();
    let total: u32 = allowed.iter().map(|(_, weight)| weight).sum();
    if total == 0 {
        return None;
    }
    let mut roll = (rng.next_u64() % u64::from(total)) as u32;
    for (kind, weight) in allowed {
        if roll < weight {
            return Some(kind);
        }
        roll -= weight;
    }
    None
}

/// Centre, inner radius and outer radius of the ring a habitat covers.
fn area(habitat: Habitat, world_radius: f32) -> (f32, f32, f32, f32) {
    let village = &ZONES[VILLAGE];
    let edge = world_radius - BORDER_MARGIN;
    match habitat {
        Habitat::Graveyard => {
            let graveyard = &ZONES[GRAVEYARD];
            (graveyard.x, graveyard.z, 0.0, graveyard.radius + GRAVEYARD_SPREAD)
        }
        Habitat::Wilds => (village.x, village.z, WILDS_INNER, world_radius - FOREST_EDGE_DEPTH),
        Habitat::ForestEdge => (village.x, village.z, world_radius - FOREST_EDGE_DEPTH, edge),
        Habitat::Anywhere => (village.x, village.z, WILDS_INNER, edge),
    }
}

/// A random spot in a habitat's ring, evenly spread over its area. It may still lie in a zone the
/// habitat avoids; `in_habitat` says.
pub fn habitat_point(rng: &mut Rng, habitat: Habitat, world_radius: f32) -> (f32, f32) {
    let (cx, cz, inner, outer) = area(habitat, world_radius);
    let angle = rng.range(0.0, TAU);
    let distance = (inner * inner + rng.unit() * (outer * outer - inner * inner)).sqrt();
    (cx + angle.cos() * distance, cz + angle.sin() * distance)
}

pub fn in_habitat(habitat: Habitat, x: f32, z: f32, world_radius: f32) -> bool {
    let (cx, cz, inner, outer) = area(habitat, world_radius);
    let distance = (x - cx).hypot(z - cz);
    if !(inner..=outer).contains(&distance) {
        return false;
    }
    // Outside the graveyard, monsters keep out of every zone: nobody's yard is a spawn point.
    habitat == Habitat::Graveyard
        || ZONES.iter().all(|zone| (x - zone.x).hypot(z - zone.z) >= zone.radius + ZONE_MARGIN)
}
```

In `crates/game/src/lib.rs` add `pub mod clock;` and `pub mod monsters;` (alphabetical order).

- [ ] **Step 6: Run tests**

Run: `cargo fmt && cargo test -p fightworld-game && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass.

- [ ] **Step 7: Commit**

```bash
git add crates/game
git commit -m "Add the monster table, levels, the clock and spawning maths"
```

---
### Task 4: Monsters in the world

Monsters join the fight: they are added with a level, notice the nearest player in range, chase, use their special and their attack, stroll near home when idle, lie dead for four seconds and are taken away. Snapshots shrink to the area around each viewer.

**Files:**
- Create: `crates/game/src/world/monsters.rs`
- Modify: `crates/game/src/world/mod.rs`, `crates/game/src/world/combat.rs`
- Test: `crates/game/tests/monsters.rs` (create)

**Interfaces:**
- Consumes: `Fighter`, `begin`, `advance_actions`, `Job`, `World::damage` (Task 2); `monster`, `max_hp_at`, `damage_factor`, `MAX_LEVEL`, `habitat_point`, `Habitat` (Task 3).
- Produces:
  - `World::add_monster(&mut self, kind: MonsterKind, x: f32, z: f32, level: u32) -> EntityId` (level clamped to `1..=MAX_LEVEL`)
  - `World::target_of(&self, id: EntityId) -> Option<EntityId>`
  - `World::drain_roster(&mut self) -> Roster`; `pub struct Roster { pub spawned: Vec<EntityInfo>, pub despawned: Vec<EntityId> }` (monsters only; players are announced by whoever adds and removes them)
  - `World::strike(&mut self, id: EntityId, amount: f32)` — test and tooling support: damage from nowhere
  - `world::{VIEW_RADIUS = 80.0, CORPSE_SECONDS = 4.0, WANDER_RADIUS = 10.0}`
  - `World::states_for(viewer)` now leaves out everything farther than `VIEW_RADIUS` from the viewer
  - crate-internal for Task 5: `Brain { def, home, target, stroll, rest }`, `World::remove_monster(id)`, `World::remove_corpses()`, fields `brains`, `spawned`, `despawned`

- [ ] **Step 1: Write the failing tests**

Create `crates/game/tests/monsters.rs`:

```rust
use std::f32::consts::PI;

use fightworld_game::map::WorldMap;
use fightworld_game::monsters::defs::MAX_LEVEL;
use fightworld_game::world::{CORPSE_SECONDS, MoveInput, WANDER_RADIUS, World};
use fightworld_protocol::{
    Action, Anim, Appearance, Body, ClassId, EntityId, EntityState, Event, FLAG_DEAD, FLAG_STUNNED, MonsterKind,
    ProjectileKind,
};

fn world() -> World {
    World::new(WorldMap::empty(250.0))
}

/// A player of `class` at (x, z) facing `facing` (0 is +Z), with spawn protection already over.
fn join(w: &mut World, class: ClassId, x: f32, z: f32, facing: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.place(id, x, z, facing);
    w.end_protection(id);
    id
}

/// An input that keeps the current facing and does not move.
fn input(action: Action) -> MoveInput {
    MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action }
}

/// An attack aimed from `from` at wherever `at` stands now.
fn attack_at(w: &World, from: EntityId, at: EntityId, action: Action) -> MoveInput {
    let (a, b) = (state(w, from).unwrap(), state(w, at).unwrap());
    MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: b.x - a.x, aim_z: b.z - a.z, action }
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

fn state(w: &World, id: EntityId) -> Option<EntityState> {
    w.states().into_iter().find(|s| s.id == id)
}

fn hp(w: &World, id: EntityId) -> u16 {
    state(w, id).unwrap().hp
}

fn dead(w: &World, id: EntityId) -> bool {
    state(w, id).is_some_and(|s| s.flags & FLAG_DEAD != 0)
}

fn distance(w: &World, a: EntityId, b: EntityId) -> f32 {
    let (a, b) = (state(w, a).unwrap(), state(w, b).unwrap());
    (a.x - b.x).hypot(a.z - b.z)
}

fn acted(events: &[Event], who: EntityId) -> bool {
    events.iter().any(|e| matches!(e, Event::Action { id, .. } if *id == who))
}

#[test]
fn a_monster_attacks_the_nearest_player_it_notices() {
    let mut w = world();
    let near = join(&mut w, ClassId::Knight, 0.0, 6.0, 0.0);
    let far = join(&mut w, ClassId::Knight, 0.0, -10.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    w.tick();
    assert_eq!(w.target_of(minion), Some(near));
    run(&mut w, 3.0);
    assert!(distance(&w, minion, near) < 2.5, "it closed in");
    assert!(hp(&w, near) < 140, "and hit");
    assert_eq!(hp(&w, far), 140);
    let events = w.drain_events();
    assert!(events.iter().any(|e| matches!(e, Event::Action { id, anim: Anim::Slash } if *id == minion)));
}

#[test]
fn players_beyond_aggro_range_are_left_alone() {
    let mut w = world();
    let player = join(&mut w, ClassId::Knight, 30.0, 0.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    let mut strolled = false;
    for _ in 0..400 {
        w.tick();
        let s = state(&w, minion).unwrap();
        assert!(s.x.hypot(s.z) <= WANDER_RADIUS + 0.5, "it keeps near home");
        strolled |= s.moving;
    }
    assert!(strolled, "it strolls about");
    assert_eq!(w.target_of(minion), None);
    assert_eq!(hp(&w, player), 140);
}

#[test]
fn a_monster_sticks_to_its_target_until_the_target_is_gone() {
    let mut w = world();
    let first = join(&mut w, ClassId::Knight, 0.0, 6.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    w.tick();
    assert_eq!(w.target_of(minion), Some(first));
    let second = join(&mut w, ClassId::Knight, 0.0, -1.0, 0.0);
    run(&mut w, 1.0);
    assert_eq!(w.target_of(minion), Some(first), "a closer player does not distract it");
    assert!(w.remove_player(first));
    w.tick();
    assert_eq!(w.target_of(minion), Some(second));
}

#[test]
fn a_dead_or_hidden_target_frees_the_monster() {
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 0.0, 6.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    w.tick();
    assert_eq!(w.target_of(minion), Some(mage));
    w.strike(mage, 1000.0);
    w.tick();
    assert_eq!(w.target_of(minion), None);

    let rogue = join(&mut w, ClassId::Rogue, 0.0, 6.0, 0.0);
    let wolf = w.add_monster(MonsterKind::Werewolf, 0.0, 0.0, 1);
    w.tick();
    assert_eq!(w.target_of(wolf), Some(rogue));
    // Smoke Bomb hides the rogue at once.
    w.queue_input(rogue, input(Action::Skill2));
    w.tick();
    w.tick();
    assert_eq!(w.target_of(wolf), None);
}

#[test]
fn hitting_a_monster_from_afar_makes_it_fight_back() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 25.0, PI);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    w.tick();
    assert_eq!(w.target_of(minion), None, "the ranger is out of its aggro range");
    // Keep shooting at it; it strolls, so some arrows may miss.
    for _ in 0..160 {
        let shot = attack_at(&w, ranger, minion, Action::Attack);
        w.queue_input(ranger, shot);
        w.tick();
        if w.target_of(minion).is_some() {
            break;
        }
    }
    assert_eq!(w.target_of(minion), Some(ranger));
    let before = distance(&w, minion, ranger);
    run(&mut w, 2.0);
    assert!(distance(&w, minion, ranger) < before - 3.0, "and comes for them");
}

#[test]
fn dead_monsters_lie_still_then_disappear() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    let roster = w.drain_roster();
    assert_eq!(roster.spawned.len(), 1);
    let info = &roster.spawned[0];
    assert_eq!(info.id, minion);
    assert_eq!(info.name, "Skeleton Minion");
    assert_eq!(info.body, Body::Monster { kind: MonsterKind::SkeletonMinion });
    assert_eq!((info.level, info.max_hp), (1, 30));
    assert!(roster.despawned.is_empty());

    for _ in 0..100 {
        let swing = attack_at(&w, knight, minion, Action::Attack);
        w.queue_input(knight, swing);
        w.tick();
        if dead(&w, minion) {
            break;
        }
    }
    assert!(dead(&w, minion));
    let events = w.drain_events();
    assert!(events.contains(&Event::Died { id: minion, killer: Some(knight) }));
    run(&mut w, CORPSE_SECONDS - 0.5);
    assert!(dead(&w, minion), "the body stays a while");
    assert!(w.drain_roster().despawned.is_empty());
    run(&mut w, 1.0);
    assert!(state(&w, minion).is_none());
    assert_eq!(w.drain_roster(), fightworld_game::world::Roster { spawned: vec![], despawned: vec![minion] });
    assert_eq!(w.target_of(minion), None);
}

#[test]
fn monster_strength_grows_with_level() {
    let mut w = world();
    let low = join(&mut w, ClassId::Knight, 0.0, 2.0, 0.0);
    let high = join(&mut w, ClassId::Knight, 100.0, 2.0, 0.0);
    let weak = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    let strong = w.add_monster(MonsterKind::SkeletonMinion, 100.0, 0.0, 11);
    assert_eq!(w.info(weak).unwrap().max_hp, 30);
    assert_eq!(w.info(strong).unwrap().max_hp, 75);
    assert_eq!(w.info(strong).unwrap().level, 11);
    assert_eq!(w.info(w.add_monster(MonsterKind::SkeletonMinion, 50.0, 50.0, 99)).unwrap().level, MAX_LEVEL);
    run(&mut w, 1.0);
    let hits: Vec<(EntityId, u16)> = w
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Damage { target, amount, .. } => Some((target, amount)),
            _ => None,
        })
        .collect();
    assert!(hits.contains(&(low, 6)), "{hits:?}");
    assert!(hits.contains(&(high, 10)), "{hits:?}");
}

#[test]
fn monster_attacks_hurt_everyone_in_reach() {
    let mut w = world();
    let player = join(&mut w, ClassId::Knight, 0.0, 3.0, 0.0);
    let golem = w.add_monster(MonsterKind::SkeletonGolem, 0.0, 0.0, 1);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 1.0, 2.2, 1);
    run(&mut w, 2.0);
    assert!(hp(&w, player) < 140);
    assert!(hp(&w, minion) < 30, "the golem's blow caught the minion too");
    assert_eq!(w.target_of(minion), Some(player), "but monsters only hunt players");
    assert_eq!(w.target_of(golem), Some(player));
}

#[test]
fn stunned_monsters_stand_still_and_lose_their_swing() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    // The minion starts its swing at once; Shield Bash lands first and interrupts it.
    w.queue_input(knight, input(Action::Skill1));
    run(&mut w, 0.3);
    assert!(state(&w, minion).unwrap().flags & FLAG_STUNNED != 0);
    w.drain_events();
    let before = state(&w, minion).unwrap();
    run(&mut w, 0.8);
    let after = state(&w, minion).unwrap();
    assert_eq!((after.x, after.z), (before.x, before.z));
    assert!(!acted(&w.drain_events(), minion));
    assert_eq!(hp(&w, knight), 140, "the interrupted swing never lands");
}

#[test]
fn ranged_monsters_keep_their_distance_and_shoot() {
    let mut w = world();
    let player = join(&mut w, ClassId::Knight, 0.0, 15.0, 0.0);
    let mage = w.add_monster(MonsterKind::SkeletonMage, 0.0, 0.0, 1);
    run(&mut w, 3.0);
    let events = w.drain_events();
    assert!(events.iter().any(|e| matches!(e, Event::Action { id, anim: Anim::Cast } if *id == mage)));
    assert!(events.iter().any(|e| matches!(e, Event::Shot { kind: ProjectileKind::Bolt, .. })));
    let d = distance(&w, mage, player);
    assert!((11.0..13.0).contains(&d), "it stopped at casting range, {d}");
}

#[test]
fn specials_are_used_at_their_range() {
    let mut w = world();
    join(&mut w, ClassId::Knight, 0.0, 9.0, 0.0);
    w.add_monster(MonsterKind::PlantWarrior, 0.0, 0.0, 1);
    run(&mut w, 1.0);
    let events = w.drain_events();
    assert!(events.iter().any(|e| matches!(e, Event::Shot { kind: ProjectileKind::Thorn, .. })));
}

#[test]
fn views_cover_only_what_is_near() {
    let mut w = world();
    let me = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let near = join(&mut w, ClassId::Knight, 50.0, 0.0, 0.0);
    let far = join(&mut w, ClassId::Knight, 120.0, 0.0, 0.0);
    let monster = w.add_monster(MonsterKind::SkeletonMinion, -60.0, 0.0, 1);
    let seen: Vec<EntityId> = w.states_for(me).iter().map(|s| s.id).collect();
    assert!(seen.contains(&me) && seen.contains(&near) && seen.contains(&monster));
    assert!(!seen.contains(&far));
    assert_eq!(w.states().len(), 4, "the full list still has everyone");
    assert!(w.states_for(999).is_empty());
}

#[test]
fn wide_monsters_are_hit_at_their_edge() {
    // Held 3.9 in front of a knight whose Slash reaches 3.0: only a body wider than a player's is touched.
    let edge_hit = |kind: MonsterKind| {
        let mut w = world();
        let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
        let m = w.add_monster(kind, 0.0, 3.9, 1);
        w.queue_input(knight, input(Action::Attack));
        for _ in 0..8 {
            w.place(m, 0.0, 3.9, PI);
            w.tick();
        }
        w.drain_events().iter().any(|e| matches!(e, Event::Damage { target, .. } if *target == m))
    };
    assert!(edge_hit(MonsterKind::SkeletonGolem));
    assert!(!edge_hit(MonsterKind::SkeletonMinion));
}

#[test]
fn a_crowd_of_monsters_spreads_out() {
    let mut w = world();
    join(&mut w, ClassId::Knight, 0.0, 8.0, 0.0);
    let crowd: Vec<EntityId> = (0..3).map(|_| w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1)).collect();
    run(&mut w, 4.0);
    for (i, a) in crowd.iter().enumerate() {
        for b in &crowd[i + 1..] {
            assert!(distance(&w, *a, *b) >= 0.8, "{a} and {b} overlap");
        }
    }
}
```

Run: `cargo test -p fightworld-game --test monsters`
Expected: compile errors (`add_monster`, `target_of`, `CORPSE_SECONDS` … not found).

- [ ] **Step 2: Monster brains**

Create `crates/game/src/world/monsters.rs`:

```rust
//! Monsters in the world: whom they fight, how they move and attack, and when they go.

use std::f32::consts::TAU;

use fightworld_protocol::{Body, EntityId, MonsterKind};

use super::fighter::{Fighter, Job, Start, advance_actions, begin};
use super::{Roster, World};
use crate::combat::status::StatusKind;
use crate::map::WorldMap;
use crate::monsters::defs::{Habitat, MAX_LEVEL, MonsterDef, damage_factor, max_hp_at, monster};
use crate::monsters::spawn::habitat_point;
use crate::movement::TICK_DT;
use crate::rng::Rng;

/// Strolls stay within this distance of home.
pub const WANDER_RADIUS: f32 = 10.0;
/// Strolling is slower than chasing.
const WANDER_SPEED_FACTOR: f32 = 0.5;
/// Seconds a monster stands about between strolls, at least and at most.
const REST_SECONDS: (f32, f32) = (2.0, 6.0);
/// Monsters closer than their two radii plus this push each other apart.
const PERSONAL_SPACE: f32 = 0.3;

/// What a monster has in mind.
pub(super) struct Brain {
    pub def: &'static MonsterDef,
    /// Where it spawned; it strolls around here when it has nobody to fight.
    pub home: (f32, f32),
    pub target: Option<EntityId>,
    /// Where it is strolling to.
    pub stroll: Option<(f32, f32)>,
    /// Seconds before it strolls again.
    pub rest: f32,
}

/// Whether a monster can hunt this player: alive and not hidden.
fn huntable(f: &Fighter) -> bool {
    f.alive() && !f.statuses.has(StatusKind::Stealth)
}

/// Steps toward `goal` (if any) at `speed`, plus `push` away from crowding monsters. Returns how far it moved.
fn walk(f: &mut Fighter, map: &WorldMap, goal: Option<(f32, f32)>, push: (f32, f32), speed: f32) -> (f32, f32) {
    let (mut dx, mut dz) = push;
    if let Some((gx, gz)) = goal {
        let (ox, oz) = (gx - f.x, gz - f.z);
        let distance = ox.hypot(oz);
        if distance > 1e-3 {
            // Slow down on arrival instead of stepping past the goal.
            let share = (distance / (speed * TICK_DT).max(1e-3)).min(1.0);
            dx += ox / distance * share;
            dz += oz / distance * share;
        }
    }
    let (x, z) = map.step_with(f.x, f.z, dx, dz, speed * f.speed_factor(), TICK_DT, f.radius);
    let moved = (x - f.x, z - f.z);
    f.moving = moved.0.abs() + moved.1.abs() > 1e-4;
    (f.x, f.z) = (x, z);
    moved
}

/// Where an idle monster heads: on with its stroll until it arrives, then a rest, then a new spot near
/// home (anywhere, for roamers). `None` while resting.
fn stroll(brain: &mut Brain, rng: &mut Rng, map: &WorldMap, x: f32, z: f32) -> Option<(f32, f32)> {
    if let Some((sx, sz)) = brain.stroll {
        if (sx - x).hypot(sz - z) > 0.5 {
            return Some((sx, sz));
        }
        brain.stroll = None;
        brain.rest = rng.range(REST_SECONDS.0, REST_SECONDS.1);
    }
    brain.rest -= TICK_DT;
    if brain.rest > 0.0 {
        return None;
    }
    let spot = if brain.def.roams {
        habitat_point(rng, Habitat::Anywhere, map.radius)
    } else {
        let (angle, distance) = (rng.range(0.0, TAU), WANDER_RADIUS * rng.unit().sqrt());
        (brain.home.0 + angle.cos() * distance, brain.home.1 + angle.sin() * distance)
    };
    if map.blocked(spot.0, spot.1, brain.def.radius) {
        brain.rest = 1.0;
        return None;
    }
    brain.stroll = Some(spot);
    Some(spot)
}

impl World {
    /// Puts a monster of `kind` at (x, z), ready to fight.
    pub fn add_monster(&mut self, kind: MonsterKind, x: f32, z: f32, level: u32) -> EntityId {
        let def = monster(kind);
        let level = level.clamp(1, MAX_LEVEL);
        let id = self.next_id;
        self.next_id += 1;
        let mut f = Fighter::new(def.name.to_string(), Body::Monster { kind }, level, max_hp_at(def, level), def.radius);
        (f.x, f.z, f.power) = (x, z, damage_factor(level));
        self.fighters.insert(id, f);
        self.brains.insert(id, Brain { def, home: (x, z), target: None, stroll: None, rest: 0.0 });
        self.spawned.push(id);
        id
    }

    /// Whom a monster is fighting.
    pub fn target_of(&self, id: EntityId) -> Option<EntityId> {
        self.brains.get(&id)?.target
    }

    /// Monsters that appeared or went away since the last call. Players are announced by whoever
    /// adds and removes them.
    pub fn drain_roster(&mut self) -> Roster {
        let mut spawned = std::mem::take(&mut self.spawned);
        let mut despawned = std::mem::take(&mut self.despawned);
        // One that came and went between two calls was never seen, so it is not mentioned at all.
        let fleeting: Vec<EntityId> = spawned.iter().copied().filter(|id| despawned.contains(id)).collect();
        spawned.retain(|id| !fleeting.contains(id));
        despawned.retain(|id| !fleeting.contains(id));
        Roster { spawned: spawned.into_iter().filter_map(|id| self.info(id)).collect(), despawned }
    }

    /// The target a monster keeps while there is still someone to hunt, or else the nearest
    /// huntable player within its aggro range.
    fn choose_target(&self, id: EntityId) -> Option<EntityId> {
        let brain = self.brains.get(&id)?;
        let me = self.fighters.get(&id)?;
        if let Some(target) = brain.target
            && self.fighters.get(&target).is_some_and(huntable)
        {
            return Some(target);
        }
        self.pilots
            .keys()
            .filter_map(|pid| Some((*pid, self.fighters.get(pid)?)))
            .filter(|(_, f)| huntable(f))
            .map(|(pid, f)| ((f.x - me.x).hypot(f.z - me.z), pid))
            .filter(|(distance, _)| *distance <= brain.def.aggro)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, pid)| pid)
    }

    /// Which way other monsters standing too close push this one.
    fn crowding(&self, id: EntityId, x: f32, z: f32, radius: f32) -> (f32, f32) {
        let mut push = (0.0, 0.0);
        for other in self.brains.keys().copied().filter(|other| *other != id) {
            let Some(o) = self.fighters.get(&other).filter(|o| o.alive()) else { continue };
            let (dx, dz) = (x - o.x, z - o.z);
            let distance = dx.hypot(dz);
            let room = radius + o.radius + PERSONAL_SPACE;
            if distance >= room {
                continue;
            }
            // Two on the very same spot part along a fixed line, in opposite directions.
            let (nx, nz) = if distance > 1e-4 {
                (dx / distance, dz / distance)
            } else if id < other {
                (1.0, 0.0)
            } else {
                (-1.0, 0.0)
            };
            let overlap = (room - distance) / room;
            push.0 += nx * overlap;
            push.1 += nz * overlap;
        }
        push
    }

    pub(super) fn step_monster(&mut self, id: EntityId, jobs: &mut Vec<Job>) {
        let Some(f) = self.fighters.get_mut(&id) else { return };
        if let Some(left) = f.dead_for.as_mut() {
            *left -= TICK_DT;
            return;
        }
        f.recover(TICK_DT);
        let (x, z, radius) = (f.x, f.z, f.radius);
        let target = self.choose_target(id);
        // Where the target stands and how far its edge is.
        let aim = target.and_then(|t| self.fighters.get(&t)).map(|t| (t.x, t.z, (t.x - x).hypot(t.z - z) - t.radius));
        let push = self.crowding(id, x, z, radius);

        let World { map, fighters, brains, events, rng, .. } = self;
        let (Some(f), Some(brain)) = (fighters.get_mut(&id), brains.get_mut(&id)) else { return };
        brain.target = target;
        let def = brain.def;
        match aim {
            Some((tx, tz, gap)) => {
                if !f.statuses.has(StatusKind::Stun) && f.dash.is_none() {
                    f.facing = (tx - x).atan2(tz - z);
                }
                let goal = (gap > def.reach).then_some((tx, tz));
                walk(f, map, goal, push, def.speed);
                let facing = f.facing;
                let special = def.special.as_ref().filter(|s| (s.min_range..=s.max_range).contains(&gap));
                let used_special = special.is_some_and(|s| begin(f, id, 1, &s.skill, facing, events) == Start::Started);
                if !used_special && gap <= def.reach {
                    begin(f, id, 0, &def.attack, facing, events);
                }
            }
            None => {
                let goal = stroll(brain, rng, map, x, z);
                let (mx, mz) = walk(f, map, goal, push, def.speed * WANDER_SPEED_FACTOR);
                if f.moving {
                    f.facing = mx.atan2(mz);
                } else if goal.is_some() {
                    // Stuck against something: pick another spot.
                    brain.stroll = None;
                }
            }
        }
        advance_actions(f, id, map, jobs);
    }

    /// Takes away monsters that have lain dead long enough.
    pub(super) fn remove_corpses(&mut self) {
        let gone: Vec<EntityId> = self
            .brains
            .keys()
            .copied()
            .filter(|id| self.fighters.get(id).is_some_and(|f| f.dead_for.is_some_and(|left| left <= 1e-4)))
            .collect();
        for id in gone {
            self.remove_monster(id);
        }
    }

    pub(super) fn remove_monster(&mut self, id: EntityId) {
        self.fighters.remove(&id);
        self.brains.remove(&id);
        self.despawned.push(id);
    }
}
```

- [ ] **Step 3: Wire monsters into the world**

In `crates/game/src/world/mod.rs`:

- Add `mod monsters;` next to the other modules, `use monsters::Brain;`, and `pub use monsters::WANDER_RADIUS;`.
- Add constants:
  ```rust
  /// Snapshots carry only what is this close to the viewer.
  pub const VIEW_RADIUS: f32 = 80.0;
  /// Seconds a dead monster lies before it is taken away.
  pub const CORPSE_SECONDS: f32 = 4.0;
  ```
- Add the roster type:
  ```rust
  /// Monsters that came and went, for clients to be told about.
  #[derive(Debug, Default, PartialEq)]
  pub struct Roster {
      pub spawned: Vec<EntityInfo>,
      pub despawned: Vec<EntityId>,
  }
  ```
- Add fields to `World` (and `BTreeMap::new()` / `Vec::new()` in `new`):
  ```rust
      /// The monsters among the fighters.
      brains: BTreeMap<EntityId, Brain>,
      /// Monsters added and removed since the last `drain_roster`.
      spawned: Vec<EntityId>,
      despawned: Vec<EntityId>,
  ```
- In `tick`, step every fighter and take away corpses:
  ```rust
          let ids: Vec<EntityId> = self.fighters.keys().copied().collect();
          let mut jobs = Vec::new();
          for id in ids {
              if self.pilots.contains_key(&id) {
                  self.step_player(id, &mut jobs);
              } else {
                  self.step_monster(id, &mut jobs);
              }
          }
  ```
  and after `self.respawn_due();` add `self.remove_corpses();`.
- Replace `states_for`:
  ```rust
      /// What `viewer` may see: itself, and everyone within `VIEW_RADIUS` who is not hidden.
      pub fn states_for(&self, viewer: EntityId) -> Vec<EntityState> {
          let Some(me) = self.fighters.get(&viewer) else { return Vec::new() };
          self.fighters
              .iter()
              .filter(|(id, f)| {
                  **id == viewer
                      || (!f.statuses.has(StatusKind::Stealth) && (f.x - me.x).hypot(f.z - me.z) <= VIEW_RADIUS)
              })
              .map(|(&id, f)| f.state(id))
              .collect()
      }
  ```
- Under "Test and tooling support" add:
  ```rust
      /// Damage from nowhere, as if the world itself struck.
      pub fn strike(&mut self, id: EntityId, amount: f32) {
          self.damage(None, id, amount);
      }
  ```

In `crates/game/src/world/combat.rs`, `damage` gives monsters a corpse instead of a respawn and lets a hit provoke an idle monster:

```rust
        if f.hp <= 0.0 {
            let player = self.pilots.contains_key(&target);
            f.die(if player { RESPAWN_SECONDS } else { CORPSE_SECONDS });
            if let Some(pilot) = self.pilots.get_mut(&target) {
                pilot.inputs.clear();
            }
            // A killer who has left the world gets no credit.
            let killer = source.filter(|s| *s != target && self.fighters.contains_key(s));
            self.events.push(Event::Died { id: target, killer });
        } else if let Some(source) = source
            && self.pilots.contains_key(&source)
            && let Some(brain) = self.brains.get_mut(&target)
            && brain.target.is_none()
        {
            // A monster hit by a player while it fights nobody turns on them, however far away they are.
            brain.target = Some(source);
        }
```

and import `CORPSE_SECONDS` from `super`.

- [ ] **Step 4: Run tests**

Run: `cargo fmt && cargo test -p fightworld-game && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass, including every test in `tests/combat.rs`.

- [ ] **Step 5: Commit**

```bash
git add crates/game
git commit -m "Let monsters hunt, fight, stroll and die, and limit views to what is near"
```

---
### Task 5: The spawner and the clock in the world

The world keeps time and, once spawning is turned on, keeps itself populated: one monster per spawn interval while below the target, in its habitat, out of sight of players, at the level its spot and the hour give. Limits and boss delays hold; werewolves that are not fighting leave at daybreak.

**Files:**
- Create: `crates/game/src/world/spawner.rs`
- Modify: `crates/game/src/world/mod.rs`, `crates/game/src/world/monsters.rs`
- Test: `crates/game/tests/spawning.rs` (create)

**Interfaces:**
- Consumes: `Clock`, `START_SECONDS` (Task 3); `population_target`, `spawn_interval`, `choose_kind`, `habitat_point`, `in_habitat`, `SPAWN_CLEARANCE`, `level_at`, `monster` (Task 3); `add_monster`, `remove_monster`, `brains` (Task 4).
- Produces:
  - `World::set_spawning(&mut self, on: bool)` — off by default
  - `World::clock(&self) -> Clock`, `World::set_clock(&mut self, seconds: f32)`; the clock starts at `START_SECONDS` and advances one tick per `tick()`

- [ ] **Step 1: Write the failing tests**

Create `crates/game/tests/spawning.rs`:

```rust
use std::collections::BTreeMap;

use fightworld_game::clock::{DAWN_SECONDS, DAY_SECONDS, DUSK_SECONDS, START_SECONDS};
use fightworld_game::map::WorldMap;
use fightworld_game::monsters::defs::{level_at, monster};
use fightworld_game::monsters::spawn::{SPAWN_CLEARANCE, in_habitat, population_target};
use fightworld_game::movement::TICK_DT;
use fightworld_game::world::World;
use fightworld_protocol::{Appearance, Body, ClassId, EntityId, EntityInfo, EntityState, FLAG_DEAD, MonsterKind};

const NIGHT: f32 = DAWN_SECONDS + DAY_SECONDS + DUSK_SECONDS + 1.0;

fn world(map: WorldMap) -> World {
    let mut w = World::new(map);
    w.set_spawning(true);
    w
}

fn join(w: &mut World, x: f32, z: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class: ClassId::Knight, color_scheme: 0, show_headgear: true, show_back: true });
    w.place(id, x, z, 0.0);
    id
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

fn kind_of(info: &EntityInfo) -> Option<MonsterKind> {
    match info.body {
        Body::Monster { kind } => Some(kind),
        Body::Player { .. } => None,
    }
}

fn state(w: &World, id: EntityId) -> EntityState {
    w.states().into_iter().find(|s| s.id == id).unwrap()
}

/// Living monsters by kind.
fn census(w: &World) -> BTreeMap<MonsterKind, usize> {
    let mut count = BTreeMap::new();
    for info in w.infos() {
        if let Some(kind) = kind_of(&info)
            && state(w, info.id).flags & FLAG_DEAD == 0
        {
            *count.entry(kind).or_default() += 1;
        }
    }
    count
}

fn living(w: &World) -> usize {
    census(w).values().sum()
}

#[test]
fn the_clock_runs_with_the_world() {
    let mut w = World::new(WorldMap::empty(100.0));
    assert_eq!(w.clock().seconds(), START_SECONDS);
    run(&mut w, 1.0);
    assert!((w.clock().seconds() - START_SECONDS - 1.0).abs() < 1e-3);
    w.set_clock(NIGHT);
    assert!(w.clock().is_night());
}

#[test]
fn nobody_online_means_no_monsters() {
    let mut w = world(WorldMap::empty(250.0));
    run(&mut w, 10.0);
    assert!(w.infos().is_empty());
    // Spawning is something a world is asked to do.
    let mut quiet = World::new(WorldMap::empty(250.0));
    join(&mut quiet, 0.0, 0.0);
    run(&mut quiet, 10.0);
    assert_eq!(quiet.infos().len(), 1);
}

#[test]
fn monsters_come_until_the_population_target_is_reached() {
    let mut w = world(WorldMap::empty(250.0));
    join(&mut w, 0.0, 0.0);
    run(&mut w, 20.0);
    let early = living(&w);
    assert!(early > 5 && early <= 21, "about one a second, got {early}");
    run(&mut w, 50.0);
    assert_eq!(living(&w), population_target(1, false));
    run(&mut w, 10.0);
    assert_eq!(living(&w), population_target(1, false), "and no more");
}

#[test]
fn spawns_keep_to_habitats_and_away_from_players_and_obstacles() {
    let mut w = world(WorldMap::generate(1));
    let players: Vec<EntityId> =
        [(0.0, 0.0), (115.0, -105.0), (150.0, 0.0), (-150.0, 0.0), (0.0, 220.0)].map(|(x, z)| join(&mut w, x, z)).into();
    let mut seen = 0;
    for _ in 0..(90.0 / TICK_DT) as u32 {
        w.tick();
        for info in w.drain_roster().spawned {
            let kind = kind_of(&info).unwrap();
            let def = monster(kind);
            let at = state(&w, info.id);
            let map = w.map();
            assert!(in_habitat(def.habitat, at.x, at.z, map.radius), "{kind:?} outside its habitat at {at:?}");
            assert!(!map.blocked(at.x, at.z, def.radius), "{kind:?} inside something at {at:?}");
            assert!(!map.in_creek(at.x, at.z), "{kind:?} in a creek at {at:?}");
            for &p in &players {
                let p = state(&w, p);
                if p.flags & FLAG_DEAD == 0 {
                    assert!((p.x - at.x).hypot(p.z - at.z) >= SPAWN_CLEARANCE, "{kind:?} spawned in sight");
                }
            }
            assert_eq!(info.level, level_at(def, at.x, at.z, false));
            seen += 1;
        }
    }
    assert!(seen >= population_target(players.len(), false), "only {seen} spawned");
}

#[test]
fn limits_hold_and_a_slain_boss_stays_away_for_its_delay() {
    let mut w = world(WorldMap::empty(250.0));
    for i in 0..11 {
        join(&mut w, i as f32 * 2.0, 0.0);
    }
    let golem = w.add_monster(MonsterKind::SkeletonGolem, 115.0, -105.0, 9);
    w.strike(golem, 1e6);
    let mut golem_back = None;
    for second in 0..700 {
        run(&mut w, 1.0);
        let census = census(&w);
        for (kind, count) in &census {
            if let Some(limit) = monster(*kind).limit {
                assert!(*count as u32 <= limit, "{count} {kind:?} at once");
            }
        }
        if census.contains_key(&MonsterKind::SkeletonGolem) {
            assert!(second >= 295, "the golem came back after {second} s");
            golem_back = Some(second);
            break;
        }
        // Keep the spawner busy by slaying a monster every second.
        let victim = w.infos().into_iter().find(|i| kind_of(i).is_some() && state(&w, i.id).flags & FLAG_DEAD == 0);
        if let Some(victim) = victim {
            w.strike(victim.id, 1e6);
        }
    }
    assert!(golem_back.is_some(), "the golem never came back");
}

#[test]
fn night_brings_werewolves_and_stronger_monsters_and_dawn_sends_wolves_home() {
    let mut w = world(WorldMap::empty(250.0));
    for i in 0..11 {
        join(&mut w, i as f32 * 2.0, 0.0);
    }
    w.set_clock(NIGHT);
    for _ in 0..(90.0 / TICK_DT) as u32 {
        w.tick();
        for info in w.drain_roster().spawned {
            let at = state(&w, info.id);
            assert_eq!(info.level, level_at(monster(kind_of(&info).unwrap()), at.x, at.z, true));
        }
    }
    assert!(w.clock().is_night());
    assert_eq!(living(&w), population_target(11, true));
    let wolves: Vec<EntityId> = w
        .infos()
        .into_iter()
        .filter(|i| kind_of(i) == Some(MonsterKind::Werewolf))
        .map(|i| i.id)
        .collect();
    assert!(!wolves.is_empty(), "no werewolves came out");

    w.set_clock(DAWN_SECONDS + 1.0);
    w.tick();
    assert!(!census(&w).contains_key(&MonsterKind::Werewolf), "werewolves linger by day");
    let gone = w.drain_roster().despawned;
    assert!(wolves.iter().all(|id| gone.contains(id)));
}
```

Run: `cargo test -p fightworld-game --test spawning`
Expected: compile errors (`set_spawning`, `clock`, `set_clock` not found).

- [ ] **Step 2: Implement the spawner**

Create `crates/game/src/world/spawner.rs`:

```rust
//! Keeps the world populated: monsters come while players are online, faster and stronger at night.

use fightworld_protocol::{EntityId, MonsterKind};

use super::World;
use super::fighter::Fighter;
use crate::monsters::defs::{level_at, monster};
use crate::monsters::spawn::{
    SPAWN_CLEARANCE, choose_kind, habitat_point, in_habitat, population_target, spawn_interval,
};
use crate::movement::TICK_DT;

/// Random spots tried before a spawn is given up until the next interval.
const SPAWN_TRIES: usize = 20;

impl World {
    pub(super) fn spawn_monsters(&mut self) {
        if !self.spawning {
            return;
        }
        for left in self.respawn_delays.values_mut() {
            *left -= TICK_DT;
        }
        self.respawn_delays.retain(|_, left| *left > 0.0);
        let night = self.clock.is_night();
        if !night {
            self.send_night_monsters_away();
        }
        self.spawn_cooldown -= TICK_DT;
        if self.spawn_cooldown > 0.0 {
            return;
        }
        let living = self.brains.keys().filter(|id| self.fighters.get(id).is_some_and(Fighter::alive)).count();
        if living >= population_target(self.pilots.len(), night) {
            return;
        }
        self.spawn_cooldown = spawn_interval(night);
        let World { rng, brains, respawn_delays, .. } = self;
        let present = |kind: MonsterKind| brains.values().filter(|b| b.def.kind == kind).count() as u32;
        let Some(kind) = choose_kind(rng, night, present, |kind| respawn_delays.contains_key(&kind)) else { return };
        if let Some((x, z)) = self.spawn_point(kind) {
            let level = level_at(monster(kind), x, z, night);
            self.add_monster(kind, x, z, level);
        }
    }

    /// A free spot in the kind's habitat out of sight of every living player, if one turns up.
    fn spawn_point(&mut self, kind: MonsterKind) -> Option<(f32, f32)> {
        let def = monster(kind);
        let radius = self.map.radius;
        for _ in 0..SPAWN_TRIES {
            let (x, z) = habitat_point(&mut self.rng, def.habitat, radius);
            let watched = self
                .pilots
                .keys()
                .filter_map(|id| self.fighters.get(id))
                .any(|f| f.alive() && (f.x - x).hypot(f.z - z) < SPAWN_CLEARANCE);
            if in_habitat(def.habitat, x, z, radius)
                && !watched
                && !self.map.blocked(x, z, def.radius + 0.5)
                && !self.map.in_creek(x, z)
            {
                return Some((x, z));
            }
        }
        None
    }

    /// By day, night-only monsters that are not fighting slip away.
    fn send_night_monsters_away(&mut self) {
        let leaving: Vec<EntityId> = self
            .brains
            .iter()
            .filter(|(id, b)| b.def.night_only && b.target.is_none() && self.fighters.get(id).is_some_and(Fighter::alive))
            .map(|(&id, _)| id)
            .collect();
        for id in leaving {
            self.remove_monster(id);
        }
    }
}
```

- [ ] **Step 3: Wire it in**

In `crates/game/src/world/mod.rs`:

- Add `mod spawner;`, `use crate::clock::{Clock, START_SECONDS};` and `use fightworld_protocol::MonsterKind;` (merge into the existing protocol import).
- Add fields to `World`, initialised in `new` as shown in the comments:
  ```rust
      clock: Clock,                                // Clock::at(START_SECONDS)
      /// Whether the world fills itself with monsters.
      spawning: bool,                              // false
      /// Seconds until the next spawn may happen.
      spawn_cooldown: f32,                         // 0.0
      /// Kinds that may not spawn yet, with the seconds left.
      respawn_delays: BTreeMap<MonsterKind, f32>,  // BTreeMap::new()
  ```
- In `tick`, advance the clock first and spawn last:
  ```rust
          self.tick = self.tick.wrapping_add(1);
          self.clock.advance(TICK_DT);
          …
          self.respawn_due();
          self.remove_corpses();
          self.spawn_monsters();
  ```
- Public API, next to `tick_count`:
  ```rust
      /// Lets the world fill itself with monsters. Off by default.
      pub fn set_spawning(&mut self, on: bool) {
          self.spawning = on;
      }

      pub fn clock(&self) -> Clock {
          self.clock
      }

      pub fn set_clock(&mut self, seconds: f32) {
          self.clock = Clock::at(seconds);
      }
  ```

In `crates/game/src/world/monsters.rs`, `remove_corpses` starts the respawn delay of a kind that has one:

```rust
        for id in gone {
            if let Some(brain) = self.brains.get(&id)
                && brain.def.respawn_delay > 0.0
            {
                self.respawn_delays.insert(brain.def.kind, brain.def.respawn_delay);
            }
            self.remove_monster(id);
        }
```

- [ ] **Step 4: Run tests**

Run: `cargo fmt && cargo test -p fightworld-game && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass. `limits_hold_…` simulates about 12 minutes of a full world; it should take seconds, not minutes (the game crate builds at `opt-level = 2` in dev). If it is slow, profile `crowding` and `choose_target` before touching the test.

- [ ] **Step 5: Commit**

```bash
git add crates/game
git commit -m "Spawn monsters by population, habitat and time of day"
```

---
### Task 6: Server — monsters come and go on the wire

**Files:**
- Modify: `crates/server/src/game_loop.rs`, `crates/server/src/lib.rs`
- Test: `crates/server/tests/ws.rs`

**Interfaces:**
- Consumes: `World::set_spawning`, `World::drain_roster`, `Roster` (Tasks 4–5).
- Produces: `game_loop::spawn_game(map: WorldMap, monsters: bool) -> mpsc::Sender<Command>`. After each tick the loop sends, in order: `Spawned` for each new monster, the tick's `Events`, `Despawned` for each monster taken away, then snapshots. A `Died` therefore always reaches clients before the `Despawned` of the same monster.

- [ ] **Step 1: Write the failing test**

Add to `crates/server/tests/ws.rs` (import `Body` is already there from Task 1):

```rust
#[tokio::test]
async fn monsters_appear_in_a_generated_world() {
    let server = common::start(Config { world_seed: Some(7), ..Config::for_tests() }).await;
    let (mut ws, _, _) = join(&server, "Ada", ClassId::Knight).await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        assert!(tokio::time::Instant::now() < deadline, "no monster appeared within 5 seconds");
        if let Some(ServerMsg::Spawned { info }) = recv(&mut ws).await
            && let Body::Monster { .. } = info.body
        {
            assert!(info.level >= 1 && info.max_hp > 0 && !info.name.is_empty());
            break;
        }
    }
}
```

The flat test world (`world_seed: None`) keeps spawning off, which the existing tests that count entities (`e.len() == 2` and friends) go on checking.

Run: `cargo test -p fightworld-server --test ws monsters_appear`
Expected: FAIL with "no monster appeared within 5 seconds".

- [ ] **Step 2: Implement**

In `crates/server/src/game_loop.rs`:

```rust
/// Starts the task that owns the world. Dropping every sender stops it. `monsters` lets the world
/// fill itself with monsters.
pub fn spawn_game(map: WorldMap, monsters: bool) -> mpsc::Sender<Command> {
    let (tx, mut rx) = mpsc::channel(1024);
    // The map never changes, so every joiner gets the same bytes.
    let world_msg = encode(&ServerMsg::World { world: map.to_world_data() });
    tokio::spawn(async move {
        let mut world = World::new(map);
        world.set_spawning(monsters);
        let mut clients = Clients::new();
        let mut interval = tokio::time::interval(Duration::from_secs_f32(TICK_DT));
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                cmd = rx.recv() => match cmd {
                    Some(cmd) => handle(&mut world, &mut clients, &world_msg, cmd),
                    None => break,
                },
                _ = interval.tick() => {
                    world.tick();
                    let roster = world.drain_roster();
                    for info in roster.spawned {
                        broadcast(&mut world, &mut clients, &ServerMsg::Spawned { info });
                    }
                    let events = world.drain_events();
                    if !events.is_empty() {
                        broadcast(&mut world, &mut clients, &ServerMsg::Events { events });
                    }
                    // After the events, so a monster's death is heard before it goes.
                    for id in roster.despawned {
                        broadcast(&mut world, &mut clients, &ServerMsg::Despawned { id });
                    }
                    send_snapshots(&mut world, &mut clients);
                }
            }
        }
    });
    tx
}
```

`handle(Command::Join)` already sends `world.infos()`, which now includes monsters; the roster is drained right after every tick, so a joiner is never told about a monster twice.

In `crates/server/src/lib.rs`: `game: game_loop::spawn_game(map, config.world_seed.is_some()),`.

- [ ] **Step 3: Run tests**

Run: `cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass.

- [ ] **Step 4: Commit**

```bash
git add crates/server
git commit -m "Spawn monsters in generated worlds and announce them to clients"
```

---

### Task 7: Client — monster models, animations and nameplates

**Files:**
- Modify: `tools/import-assets/import.mjs`, `client/src/assets/manifest.ts`, `client/src/assets/load.ts`, `client/src/render/characters.ts`, `client/src/render/entityView.ts`, `client/src/render/loadout.ts`, `client/src/game/game.ts`, `client/src/game/interpolation.ts`, `client/src/game/interpolation.test.ts`, `client/src/ui/overlay.ts`, `client/src/ui/status.ts`, `client/src/ui/status.test.ts`, `client/src/style.css`, `crates/game/tests/monster_data.rs`
- Create: `client/src/render/clips.ts`, `client/src/render/monsters.ts`
- Generated: `client/public/assets/monsters/*`, `client/public/assets/animations/Rig_Large_*.glb`, `client/public/assets/models/{skeletons,orcs,plants,blackknight}/*`, `client/public/assets/manifest.json`

**Interfaces:**
- Consumes: `Body`, `MonsterKind`, `EntityInfo.level` (Task 1); `Spawned`/`Despawned` for monsters and area-of-interest snapshots (Task 6).
- Produces:
  - manifest: `large_animations: string[]`, `monsters: Record<MonsterKind, { model: string; rig: "medium" | "large"; texture?: string }>`
  - `clips.ts`: `IDLE`, `RUN`, `DEATH`, `MEDIUM_ACTIONS`, `LARGE_ACTIONS: Record<Anim, string>`, `type Rig = "medium" | "large"`, `requiredClips(actions) -> string[]`, `loadClips(paths, loader, required) -> Promise<Map<string, AnimationClip>>`
  - `characters.ts`: `export class CharacterView` (constructor `(model, clips, actions)`), `export function attachHeld(model, held, props)`, `loadCharacterFactory(manifest, loader, props, clips)`
  - `monsters.ts`: `loadMonsterFactory(manifest, loader, props, clips: Record<Rig, Map<string, AnimationClip>>) -> Promise<MonsterFactory>`
  - `entityView.ts`: `type MonsterFactory = (kind: MonsterKind) => EntityView`
  - `Assets { characters, monsters, props }`
  - `SnapshotBuffer.clear()`, `plateName(name, level)`, `Overlay.plate(id, name, hostile = false)`

- [ ] **Step 1: Write the failing tests**

Add to `crates/game/tests/monster_data.rs`:

```rust
#[test]
fn every_monster_is_in_the_client_manifest() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../client/public/assets/manifest.json");
    let manifest = std::fs::read_to_string(path).expect("run node tools/import-assets/import.mjs");
    for kind in MonsterKind::ALL {
        assert!(manifest.contains(&format!("\"{kind:?}\":")), "{kind:?} missing from manifest");
    }
}
```

Add inside `describe("SnapshotBuffer", …)` in `client/src/game/interpolation.test.ts` (the file's helper `s(t, x)` builds a sample):

```ts
  it("clear forgets old samples", () => {
    const buffer = new SnapshotBuffer();
    buffer.push(s(0, 0));
    buffer.push(s(50, 1));
    buffer.clear();
    expect(buffer.sample(1000)).toBeNull();
    buffer.push(s(5000, 90));
    // Back in view far away: it is drawn there, not somewhere between the old and the new spot.
    expect(buffer.sample(4900)?.x).toBe(90);
  });
```

Add to `client/src/ui/status.test.ts`, and add `plateName` to its import from `./status`:

```ts
describe("plateName", () => {
  it("puts the level before the name", () => {
    expect(plateName("Skeleton Minion", 8)).toBe("Lv 8 Skeleton Minion");
    expect(plateName("Ada", 6)).toBe("Lv 6 Ada");
  });
});
```

Run: `cargo test -p fightworld-game --test monster_data every_monster && (cd client && npm test)`
Expected: the Rust test fails ("SkeletonMinion missing from manifest"); the TypeScript tests fail (`clear` and `plateName` do not exist).

- [ ] **Step 2: Import monster assets**

In `tools/import-assets/import.mjs`:

After `ANIMATIONS` add:

```js
const LARGE_ANIMATIONS = ["Rig_Large_General", "Rig_Large_MovementBasic", "Rig_Large_CombatMelee"];

const SKELETONS = "KayKit Skeletons 1.1";
const SERIES_4 = "KayKit Mystery Monthly Series 4 (1.1)";
const SERIES_5 = "KayKit Mystery Monthly Series 5 (1.1)";
const SERIES_6 = "KayKit Mystery Monthly Series 6 (1.1)";
const ORC_RAIDER = `${SERIES_4}/1 - July 2023 - Orc Raider`;
const ORC_BRUTE = `${SERIES_6}/2 - August 2025 - Orc Brute`;
const PLANT_WARRIOR = `${SERIES_6}/5 - November 2025 - Plant Warrior`;
const BLACK_KNIGHT = `${SERIES_5}/3 - September 2024 - Black Knight`;

// Monster models by MonsterKind (crates/protocol); a Rust test checks the manifest has them all.
// Large-rig models are animated with the Rig_Large clips.
const MONSTERS = {
  SkeletonMinion: { model: `${SKELETONS}/characters/gltf/Skeleton_Minion.glb`, rig: "medium" },
  SkeletonRogue: { model: `${SKELETONS}/characters/gltf/Skeleton_Rogue.glb`, rig: "medium" },
  SkeletonWarrior: { model: `${SKELETONS}/characters/gltf/Skeleton_Warrior.glb`, rig: "medium" },
  SkeletonMage: { model: `${SKELETONS}/characters/gltf/Skeleton_Mage.glb`, rig: "medium" },
  Necromancer: { model: `${SKELETONS}/characters/gltf/Necromancer.glb`, rig: "medium" },
  SkeletonGolem: { model: `${SKELETONS}/characters/gltf/Skeleton_Golem.glb`, rig: "large" },
  // The Orc Raider model comes without its texture.
  OrcRaider: {
    model: `${ORC_RAIDER}/character/OrcRaider.glb`,
    rig: "medium",
    texture: `${ORC_RAIDER}/textures/orc_texture_A.png`,
  },
  OrcBrute: { model: `${ORC_BRUTE}/characters/OrcBrute.glb`, rig: "large" },
  PlantWarrior: { model: `${PLANT_WARRIOR}/characters/PlantWarrior.glb`, rig: "medium" },
  Werewolf: { model: `${SERIES_4}/4 - October 2023 - Werewolf/characters/gltf/Werewolf_Wolf.glb`, rig: "medium" },
  BlackKnight: { model: `${BLACK_KNIGHT}/characters/BlackKnight.glb`, rig: "large" },
};
```

Add to `MODEL_SOURCES` (the weapons monsters hold):

```js
  {
    pack: "skeletons",
    dir: `${SKELETONS}/assets/gltf`,
    names: [
      "Skeleton_Blade",
      "Skeleton_Dagger",
      "Skeleton_Axe",
      "Skeleton_Shield_Small_A",
      "Skeleton_Staff",
      "Skeleton_Golem_Axe_Large",
    ],
  },
  { pack: "orcs", dir: `${ORC_BRUTE}/assets/gltf`, names: ["Orc_Axe", "Orc_Axe_Large"] },
  { pack: "plants", dir: `${PLANT_WARRIOR}/assets/gltf`, names: ["PlantWarrior_Spear", "PlantWarrior_Shield"] },
  { pack: "blackknight", dir: `${BLACK_KNIGHT}/assets/gltf`, names: ["BlackKnight_Sword_Large", "BlackKnight_Shield_Large"] },
```

After the loop that adds `ANIMATIONS`:

```js
for (const a of LARGE_ANIMATIONS) {
  add(`KayKit Character Animations 1.1/Animations/gltf/Rig_Large/${a}.glb`, `animations/${a}.glb`);
}
const monsters = {};
for (const [kind, m] of Object.entries(MONSTERS)) {
  add(m.model, `monsters/${kind}.glb`);
  monsters[kind] = { model: `monsters/${kind}.glb`, rig: m.rig };
  if (m.texture) {
    const file = m.texture.split("/").pop();
    add(m.texture, `monsters/${file}`);
    monsters[kind].texture = `monsters/${file}`;
  }
}
```

and in `manifest` add `large_animations: LARGE_ANIMATIONS.map((a) => \`animations/${a}.glb\`),` after `animations`, and `monsters,` after `models`.

Run: `node tools/import-assets/import.mjs`
Expected: "Copied … files" with no "Missing in" error; `client/public/assets/monsters/` holds 11 `.glb` files and `orc_texture_A.png`.

Run: `cargo test -p fightworld-game --test monster_data`
Expected: PASS.

- [ ] **Step 3: Clips per rig**

Create `client/src/render/clips.ts`:

```ts
import type * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import type { Anim } from "../protocol/Anim";

export type Rig = "medium" | "large";

export const IDLE = "Idle_A";
export const RUN = "Running_A";
export const DEATH = "Death_A";

/** Rig_Medium clip for each action: every player and most monsters. */
export const MEDIUM_ACTIONS: Record<Anim, string> = {
  Slash: "Melee_1H_Attack_Slice_Diagonal",
  Chop: "Melee_1H_Attack_Chop",
  Spin: "Melee_2H_Attack_Spin",
  Stab: "Melee_1H_Attack_Stab",
  Block: "Melee_Block",
  Bow: "Ranged_Bow_Release",
  Gun: "Ranged_2H_Shoot",
  Cast: "Ranged_Magic_Shoot",
  CastLong: "Ranged_Magic_Spellcasting",
  Throw: "Throw",
  Dodge: "Dodge_Forward",
};

/** Rig_Large has only melee clips. Large monsters only swing, so the rest borrow the nearest fit. */
export const LARGE_ACTIONS: Record<Anim, string> = {
  Slash: "Melee_1H_Slash",
  Chop: "Melee_2H_Attack",
  Spin: "Melee_2H_Slam",
  Stab: "Melee_1H_Stab",
  Block: "Melee_Block",
  Bow: "Melee_Unarmed_Punch",
  Gun: "Melee_Unarmed_Punch",
  Cast: "Melee_Unarmed_Punch",
  CastLong: "Melee_2H_Slam",
  Throw: "Melee_Unarmed_Punch",
  Dodge: "Melee_Block",
};

/** Every clip a view with these actions plays. */
export function requiredClips(actions: Record<Anim, string>): string[] {
  return [IDLE, RUN, DEATH, ...Object.values(actions)];
}

/** The clips in some animation files, by name. Fails loudly if any of `required` is missing. */
export async function loadClips(
  paths: string[],
  loader: GLTFLoader,
  required: string[],
): Promise<Map<string, THREE.AnimationClip>> {
  const files = await Promise.all(paths.map((path) => loader.loadAsync(`/assets/${path}`)));
  const clips = new Map<string, THREE.AnimationClip>();
  for (const file of files) {
    for (const clip of file.animations) clips.set(clip.name, clip);
  }
  const missing = required.filter((name) => !clips.has(name));
  if (missing.length > 0) throw new Error(`Animation clips not found in imported assets: ${missing.join(", ")}`);
  return clips;
}
```

In `client/src/render/characters.ts`:

- Delete the constants `IDLE`, `RUN`, `DEATH` and `ACTION_CLIPS`; import `IDLE`, `RUN`, `DEATH`, `MEDIUM_ACTIONS` from `./clips`.
- `class CharacterView` becomes `export class CharacterView`, takes the action table, and plays from it:
  ```ts
    private actions: Record<Anim, string>;

    constructor(model: THREE.Object3D, clips: Map<string, THREE.AnimationClip>, actions: Record<Anim, string>) {
      this.actions = actions;
      // …the rest of the constructor as before
    }

    playAction(anim: Anim): void {
      if (this.dead) return;
      this.overlayWith(this.actions[anim], QUICK_FADE, MAX_ACTION_SECONDS);
    }
  ```
- Add the shared weapon helper and use it in the factory instead of the inline loop:
  ```ts
  /** Hangs held models on the hand bones so they follow every animation. */
  export function attachHeld(model: THREE.Object3D, held: { right?: string; left?: string }, props: PropLibrary): void {
    for (const hand of ["right", "left"] as const) {
      const name = held[hand];
      const weapon = name ? props.get(name) : undefined;
      const bone = model.getObjectByName(HAND_BONES[hand]);
      if (weapon && bone) bone.add(weapon.clone());
    }
  }
  ```
- `loadCharacterFactory` no longer loads animations; it receives them:
  ```ts
  /** Loads every class model and its colour schemes once, then clones per entity. */
  export async function loadCharacterFactory(
    manifest: Manifest,
    loader: GLTFLoader,
    props: PropLibrary,
    clips: Map<string, THREE.AnimationClip>,
  ): Promise<ViewFactory> {
    const classes = Object.keys(manifest.characters) as ClassId[];
    const textureLoader = new THREE.TextureLoader();
    const [models, textures] = await Promise.all([
      Promise.all(classes.map((cls) => loader.loadAsync(`/assets/${manifest.characters[cls]}`))),
      Promise.all(
        classes.map((cls) =>
          Promise.all((manifest.character_textures[cls] ?? []).map((path) => textureLoader.loadAsync(`/assets/${path}`))),
        ),
      ),
    ]);
    // …templates, schemes and the recolouring loop exactly as before…
    // and at the end of the returned function:
    //   attachHeld(model, LOADOUT[appearance.class], props);
    //   return new CharacterView(model, clips, MEDIUM_ACTIONS);
  }
  ```

- [ ] **Step 4: Monster views**

In `client/src/render/entityView.ts` add:

```ts
import type { MonsterKind } from "../protocol/MonsterKind";

export type MonsterFactory = (kind: MonsterKind) => EntityView;
```

In `client/src/render/loadout.ts` add:

```ts
import type { MonsterKind } from "../protocol/MonsterKind";

/** The models each monster holds, by manifest name. */
export const MONSTER_LOADOUT: Record<MonsterKind, { right?: string; left?: string }> = {
  SkeletonMinion: { right: "Skeleton_Blade" },
  SkeletonRogue: { right: "Skeleton_Dagger", left: "Skeleton_Dagger" },
  SkeletonWarrior: { right: "Skeleton_Axe", left: "Skeleton_Shield_Small_A" },
  SkeletonMage: { right: "Skeleton_Staff" },
  Necromancer: { right: "Skeleton_Staff" },
  SkeletonGolem: { right: "Skeleton_Golem_Axe_Large" },
  OrcRaider: { right: "Orc_Axe" },
  OrcBrute: { right: "Orc_Axe_Large" },
  PlantWarrior: { right: "PlantWarrior_Spear", left: "PlantWarrior_Shield" },
  Werewolf: {},
  BlackKnight: { right: "BlackKnight_Sword_Large", left: "BlackKnight_Shield_Large" },
};
```

Create `client/src/render/monsters.ts`:

```ts
import * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { clone as cloneSkinned } from "three/addons/utils/SkeletonUtils.js";
import type { Manifest } from "../assets/manifest";
import type { MonsterKind } from "../protocol/MonsterKind";
import { CharacterView, attachHeld } from "./characters";
import { LARGE_ACTIONS, MEDIUM_ACTIONS, type Rig } from "./clips";
import type { MonsterFactory } from "./entityView";
import { MONSTER_LOADOUT } from "./loadout";
import type { PropLibrary } from "./props";

interface Template {
  model: THREE.Object3D;
  rig: Rig;
}

/** Gives every material of a model that shipped without one this texture. */
function applyTexture(model: THREE.Object3D, texture: THREE.Texture): void {
  // Match how GLTFLoader sets up the texture inside a model.
  texture.flipY = false;
  texture.colorSpace = THREE.SRGBColorSpace;
  model.traverse((node) => {
    if (!(node instanceof THREE.Mesh)) return;
    const material = (node.material as THREE.MeshStandardMaterial).clone();
    material.map = texture;
    material.needsUpdate = true;
    node.material = material;
  });
}

/** Loads every monster model once and clones it per monster, animated with its rig's clips. */
export async function loadMonsterFactory(
  manifest: Manifest,
  loader: GLTFLoader,
  props: PropLibrary,
  clips: Record<Rig, Map<string, THREE.AnimationClip>>,
): Promise<MonsterFactory> {
  const textureLoader = new THREE.TextureLoader();
  const kinds = Object.keys(manifest.monsters) as MonsterKind[];
  const loaded = await Promise.all(
    kinds.map(async (kind): Promise<[MonsterKind, Template]> => {
      const asset = manifest.monsters[kind];
      const [gltf, texture] = await Promise.all([
        loader.loadAsync(`/assets/${asset.model}`),
        asset.texture ? textureLoader.loadAsync(`/assets/${asset.texture}`) : Promise.resolve(null),
      ]);
      if (texture) applyTexture(gltf.scene, texture);
      return [kind, { model: gltf.scene, rig: asset.rig }];
    }),
  );
  const templates = new Map(loaded);
  return (kind) => {
    const template = templates.get(kind);
    if (!template) throw new Error(`Monster ${kind} is not in the asset manifest`);
    const model = cloneSkinned(template.model);
    attachHeld(model, MONSTER_LOADOUT[kind], props);
    const actions = template.rig === "large" ? LARGE_ACTIONS : MEDIUM_ACTIONS;
    return new CharacterView(model, clips[template.rig], actions);
  };
}
```

In `client/src/assets/manifest.ts`:

```ts
import type { MonsterKind } from "../protocol/MonsterKind";

export interface MonsterAsset {
  model: string;
  rig: "medium" | "large";
  /** For models that ship without their texture. */
  texture?: string;
}

/** client/public/assets/manifest.json, written by tools/import-assets/import.mjs. */
export interface Manifest {
  characters: Record<ClassId, string>;
  /** Alternate colour schemes 1-3 for each class; scheme 0 is the texture inside the model. */
  character_textures: Record<ClassId, string[]>;
  animations: string[];
  /** Rig_Large clips, for the large monsters. */
  large_animations: string[];
  models: Record<string, string>;
  monsters: Record<MonsterKind, MonsterAsset>;
}
```

Replace `client/src/assets/load.ts`:

```ts
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { loadCharacterFactory } from "../render/characters";
import { LARGE_ACTIONS, MEDIUM_ACTIONS, loadClips, requiredClips } from "../render/clips";
import type { MonsterFactory, ViewFactory } from "../render/entityView";
import { loadMonsterFactory } from "../render/monsters";
import { type PropLibrary, loadProps } from "../render/props";
import type { Manifest } from "./manifest";

export interface Assets {
  characters: ViewFactory;
  monsters: MonsterFactory;
  props: PropLibrary;
}

export async function loadAssets(): Promise<Assets> {
  const manifest = (await (await fetch("/assets/manifest.json")).json()) as Manifest;
  const loader = new GLTFLoader();
  const [props, medium, large] = await Promise.all([
    loadProps(manifest.models, loader),
    loadClips(manifest.animations, loader, requiredClips(MEDIUM_ACTIONS)),
    loadClips(manifest.large_animations, loader, requiredClips(LARGE_ACTIONS)),
  ]);
  const [characters, monsters] = await Promise.all([
    loadCharacterFactory(manifest, loader, props, medium),
    loadMonsterFactory(manifest, loader, props, { medium, large }),
  ]);
  return { characters, monsters, props };
}
```

- [ ] **Step 5: Nameplates and re-entry**

In `client/src/game/interpolation.ts` add to `SnapshotBuffer`:

```ts
  /** Forgets every sample, so the next one is drawn as is rather than blended with stale ones. */
  clear(): void {
    this.samples = [];
  }
```

In `client/src/ui/status.ts` add:

```ts
/** The text on a nameplate, level first: "Lv 8 Skeleton Minion". */
export function plateName(name: string, level: number): string {
  return `Lv ${level} ${name}`;
}
```

In `client/src/ui/overlay.ts`, `plate` takes whether the entity is hostile:

```ts
  plate(id: number, name: string, hostile = false): void {
    const root = document.createElement("div");
    root.className = hostile ? "plate monster" : "plate";
    // …the rest as before
```

In `client/src/style.css` add:

```css
.plate.monster span { color: #ffc2b3; }
.plate.monster i { background: #d9534f; }
```

In `client/src/game/game.ts`:

- Import `plateName` from `../ui/status` (next to `FLAG, statusLabel`).
- `case "Spawned"` creates the view from the body and labels the plate:
  ```ts
      case "Spawned": {
        if (!world) break;
        const { info } = msg;
        const view =
          info.body.type === "Player" ? assets.characters(info.body.appearance) : assets.monsters(info.body.kind);
        world.scene.add(view.object);
        overlay.plate(info.id, plateName(info.name, info.level), info.body.type === "Monster");
        entities.set(info.id, {
          info,
          view,
          buffer: new SnapshotBuffer(),
          hp: info.max_hp,
          flags: 0,
          seen: snapshots,
          x: 0,
          z: 0,
        });
        break;
      }
  ```
- In `case "Snapshot"`, an entity that was missing from the previous snapshot (out of view or hidden) starts its buffer afresh. Replace the body of the `for (const e of msg.entities)` loop's bookkeeping with:
  ```ts
          const entity = entities.get(e.id);
          if (!entity) continue;
          const returning = entity.seen < snapshots - 1;
          entity.hp = e.hp;
          entity.flags = e.flags;
          entity.seen = snapshots;
          if (e.id === myId) {
            // …unchanged
          } else {
            if (returning) entity.buffer.clear();
            entity.buffer.push({ t: now, x: e.x, z: e.z, facing: e.facing, moving: e.moving });
          }
  ```
- In the frame loop, animate only what can be seen: replace `entity.view.update(frameDt);` with `if (entity.view.object.visible) entity.view.update(frameDt);`.

- [ ] **Step 6: Verify types, tests and build**

Run: `(cd client && npm run typecheck && npm test && npm run build) && cargo test -p fightworld-game --test monster_data`
Expected: all pass.

- [ ] **Step 7: Verify in the browser**

Start the server on the generated world with the dev login (`WORLD_SEED=1 DEV_LOGIN=true cargo run -p fightworld-server`, with `STATIC_DIR` pointing at this checkout's `client/dist`; add a `.claude/launch.json` configuration for it if the existing one points elsewhere) and open it in the Browser pane. Sign in, create a Knight, enter the world and check:

1. The console shows no errors and no warnings about missing animation tracks or models.
2. Walking south-east from the village toward the graveyard (around x 115, z -105), skeletons appear with blades, axes, shields and staffs, red nameplates reading "Lv 8 Skeleton Minion" and the like, idling and strolling.
3. Coming within about 12 units, one turns, runs at the Knight and swings; damage numbers appear on both sides; the Skeleton Mage casts bolts from a distance.
4. Killing a skeleton: it falls, stays down for about 4 seconds, then vanishes; a new monster turns up somewhere later.
5. Walking away from a chase works (monsters are slower); walking back after a long way, monsters that left the view reappear in place, without gliding.
6. The orcs in the wilds (an Orc Raider with its texture, not plain white) and Plant Warriors near the forest edge look right; large monsters (Orc Brute, Skeleton Golem) animate with Rig_Large clips, not a stretched T-pose.

Weapons that sit wrongly in a hand get a per-model rotation in `loadout.ts`, not an asset edit. Take a screenshot of a fight for the record.

- [ ] **Step 8: Commit**

```bash
git add tools client crates/game/tests/monster_data.rs
git commit -m "Draw monsters with their own models, rigs, weapons and nameplates"
```

---

### Task 8: README and full check

**Files:**
- Modify: `README.md`

- [ ] **Step 1: Document monsters**

In `README.md`, after the paragraph under the controls table in "Playing", add:

```markdown
## Monsters

While anyone is online the world fills with monsters, about 40 with one player and up to 60 with more:

- **Graveyard:** Skeleton Minions, Rogues, Warriors and Mages, the occasional Necromancer and one Skeleton Golem.
- **Wilds:** Orc Raiders and Orc Brutes; at night, Werewolves.
- **Forest edge:** Plant Warriors.
- **Anywhere:** the Black Knight, rare and roaming.

Monsters are stronger the farther from the village they live and a level higher at night. They notice players who come close, or who hit them, and fight until one side is dead or the player disappears. Every monster is slower than a player. A day lasts 24 minutes, six of them night. Monster numbers live in `crates/game/src/monsters/defs.rs`, spawning numbers in `crates/game/src/monsters/spawn.rs`. The flat test world (no `WORLD_SEED`) has no monsters.
```

- [ ] **Step 2: Full check**

Run: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check && (cd client && npm run typecheck && npm test)`
Expected: everything passes.

- [ ] **Step 3: Container check**

Run: `docker compose up --build -d && curl -s --retry 25 --retry-all-errors --retry-delay 2 localhost:8080/healthz`
Expected: `ok`, and `curl -s -o /dev/null -w "%{http_code}" localhost:8080/assets/monsters/SkeletonGolem.glb` prints `200`. Then `docker compose down`.

- [ ] **Step 4: Commit**

```bash
git add README.md
git commit -m "Document monsters"
```
