# FightWorld Plan 4: Combat — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Players fight each other: every class has a basic attack, three skills on cooldowns, a resource bar and a dodge roll; melee swings, arrows and spells are resolved by the server and can be dodged; players die, respawn after 5 seconds with 3 seconds of protection, and see it all through attack animations, weapons in hand, projectiles, health bars, damage numbers and a skill bar.

**Architecture:** Skills are data (`crates/game/src/combat/defs.rs`): each is a cost, cooldown, wind-up and one `Effect` from a small set of primitives (arc, nova, shots, dash, teleport, self-status, deploy). `World::tick` steps players, collects the effects that come due, applies them, then steps projectiles and deployables. The server streams state in snapshots (health, flags, the player's own resource and cooldowns) and one-off happenings as reliable `Events`. The client plays animations and effects from events and never decides an outcome.

**Tech Stack:** unchanged.

**Spec:** `docs/superpowers/specs/2026-10-03-fightworld-design.md` (sections "Characters", "Death", "HUD and screens")

## Scope notes

- Levels do not exist until Plan 6, so every character is level 6 here (`STARTING_LEVEL`) and has all three skills. The unlock gate (levels 1/3/6) is implemented and tested; Plan 6 sets the starting level to 1.
- Monsters are Plan 5; here everything that can be hit is a player.
- Death drops nothing yet (gold and items are Plan 6) and gives no XP.
- From the HUD, this plan builds what combat needs: health and resource bars, the skill bar with cooldowns, nameplates with health bars, and damage numbers. Kill feed, leaderboard, minimap and chat stay in Plan 8.
- Weapons are fixed per class; equipment arrives in Plan 6.
- Stealth hides a player from other clients' snapshots; turrets ignore stealthed players.

## Global Constraints

- All earlier Global Constraints still hold.
- The client never decides a hit, damage, death or cooldown. It may only predict its own movement.
- Skill numbers live only in `crates/game/src/combat/defs.rs`; the client learns names, costs and cooldowns from `Welcome.kit`.
- `World` stays deterministic: the same inputs give the same events (its randomness comes from its own seeded `Rng`).
- Events are reliable (never dropped like snapshots); snapshots stay droppable.
- Health sent to clients is a whole number from 0 to `max_hp`.

## Review Focus

1. Acting while dead, stunned, locked, on cooldown or without resource: nothing happens and nothing is charged (Task 3, `actions_are_refused_while_stunned_dead_or_unaffordable`, `cooldowns_gate_actions`).
2. Non-finite aim on an action: the attack goes where the player last validly faced, no `NaN` positions for projectiles (Task 3, `non_finite_aim_uses_the_last_facing`).
3. Two players killing each other in the same tick: both die, both `Died` events appear, no panic (Task 3, `simultaneous_kills_both_count`).
4. A player leaving while their projectile, turret or trap is alive: no panic; deployables disappear; the projectile still resolves (Task 3, `leaving_removes_deployables_and_keeps_shots_harmless`).
5. Damage and healing bounds: health never goes below 0 or above the maximum; the dead and the protected take no damage (Task 3, `health_stays_within_bounds`, `spawn_protection_blocks_damage_until_the_player_attacks`).

---

### Task 1: Protocol — combat messages

**Files:**
- Modify: `crates/protocol/src/lib.rs`, `crates/game/src/world.rs`, `crates/server/src/game_loop.rs`, `crates/server/src/ws.rs`, `crates/server/tests/ws.rs`, `client/src/game/game.ts`
- Generated: `client/src/protocol/*.ts`

**Interfaces:**
- Produces:
  - `Action::{None, Attack, Skill1, Skill2, Skill3, Dodge}` (`Copy`, `Default = None`)
  - `Anim::{Slash, Chop, Spin, Stab, Block, Bow, Gun, Cast, CastLong, Throw, Dodge}` (`Copy`)
  - `ProjectileKind::{Arrow, Pellet, Bolt, Fireball, Thorn, Knife, Bomb, Roots, TurretShot}`, `DeployableKind::{Turret, Trap}` (`Copy`)
  - `SkillInfo { name: String, cost: f32, cooldown: f32 }`, `SelfState { resource: f32, cooldowns: [f32; 5], speed_factor: f32 }`
  - `Event::{Action { id, anim }, Damage { target, amount: u16, x, z }, Died { id, killer: Option<EntityId> }, Respawned { id }, Shot { id: u32, kind, x, z, dir_x, dir_z, speed, range }, ShotEnded { id: u32, x, z, burst: f32 }, Burst { x, z, radius }, Deployed { id: u32, kind, x, z }, Undeployed { id: u32 }}`
  - `FLAG_DEAD = 1, FLAG_STUNNED = 2, FLAG_PROTECTED = 4, FLAG_BLOCKING = 8, FLAG_ENRAGED = 16, FLAG_HINDERED = 32, FLAG_STEALTH = 64` (`u8`)
  - `ClientMsg::Input { seq, move_x, move_z, aim_x, aim_z, action: Action }`
  - `EntityInfo { id, name, appearance, max_hp: u16 }`, `EntityState { id, x, z, facing, moving, hp: u16, flags: u8 }`
  - `ServerMsg::Welcome { your_id, tick_rate, player_speed, max_resource: f32, kit: Vec<SkillInfo> }`, `ServerMsg::Snapshot { tick, last_input_seq, you: SelfState, entities }`, `ServerMsg::Events { events: Vec<Event> }`

- [ ] **Step 1: Write the failing tests**

Add inside `mod tests` in `crates/protocol/src/lib.rs`:

```rust
    #[test]
    fn events_round_trip() {
        let msg = ServerMsg::Events {
            events: vec![
                Event::Action { id: 1, anim: Anim::Slash },
                Event::Damage { target: 2, amount: 14, x: 1.0, z: 2.0 },
                Event::Died { id: 2, killer: Some(1) },
                Event::Died { id: 3, killer: None },
                Event::Shot { id: 9, kind: ProjectileKind::Fireball, x: 0.0, z: 0.0, dir_x: 0.0, dir_z: 1.0, speed: 18.0, range: 26.0 },
                Event::ShotEnded { id: 9, x: 0.0, z: 5.0, burst: 3.0 },
                Event::Deployed { id: 4, kind: DeployableKind::Turret, x: 1.0, z: 1.0 },
            ],
        };
        assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
    }

    #[test]
    fn input_carries_an_action_named_like_the_enum() {
        let msg = ClientMsg::Input { seq: 3, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action: Action::Skill2 };
        let bytes = encode(&msg);
        assert!(String::from_utf8_lossy(&bytes).contains("Skill2"));
        assert_eq!(decode::<ClientMsg>(&bytes).unwrap(), msg);
        assert_eq!(Action::default(), Action::None);
    }

    #[test]
    fn snapshot_carries_the_players_own_state() {
        let msg = ServerMsg::Snapshot {
            tick: 1,
            last_input_seq: 2,
            you: SelfState { resource: 55.5, cooldowns: [0.0, 1.5, 0.0, 9.0, 0.25], speed_factor: 0.5 },
            entities: vec![EntityState { id: 1, x: 0.0, z: 0.0, facing: 0.0, moving: false, hp: 90, flags: FLAG_DEAD | FLAG_PROTECTED }],
        };
        assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
    }
```

Run: `cargo test -p fightworld-protocol`
Expected: compile errors (`Event`, `Action`, `SelfState` not found).

- [ ] **Step 2: Implement the protocol**

In `crates/protocol/src/lib.rs` add (before `ClientMsg`):

```rust
/// What a player asks to do in one input step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Action {
    #[default]
    None,
    Attack,
    Skill1,
    Skill2,
    Skill3,
    Dodge,
}

/// The animation a client plays when an entity starts an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Anim {
    Slash,
    Chop,
    Spin,
    Stab,
    Block,
    Bow,
    Gun,
    Cast,
    CastLong,
    Throw,
    Dodge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum ProjectileKind {
    Arrow,
    Pellet,
    Bolt,
    Fireball,
    Thorn,
    Knife,
    Bomb,
    Roots,
    TurretShot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum DeployableKind {
    Turret,
    Trap,
}

/// One entry of a class's kit, for the skill bar: attack, three skills, dodge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SkillInfo {
    pub name: String,
    pub cost: f32,
    pub cooldown: f32,
}

/// What only the player themself is told each snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SelfState {
    pub resource: f32,
    /// Seconds until each slot is ready: attack, skill 1-3, dodge.
    pub cooldowns: [f32; 5],
    /// Multiplier on movement speed right now: 0 while stunned, rooted, dashing or dead.
    pub speed_factor: f32,
}

pub const FLAG_DEAD: u8 = 1;
pub const FLAG_STUNNED: u8 = 2;
/// Cannot be damaged: spawn protection or mid-dodge.
pub const FLAG_PROTECTED: u8 = 4;
pub const FLAG_BLOCKING: u8 = 8;
pub const FLAG_ENRAGED: u8 = 16;
/// Rooted or slowed.
pub const FLAG_HINDERED: u8 = 32;
/// Only ever sent to the stealthed player; others do not receive the entity at all.
pub const FLAG_STEALTH: u8 = 64;

/// Something that happened once. Events are delivered reliably and in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum Event {
    Action { id: EntityId, anim: Anim },
    Damage { target: EntityId, amount: u16, x: f32, z: f32 },
    Died { id: EntityId, killer: Option<EntityId> },
    Respawned { id: EntityId },
    /// A projectile left (x, z) in a straight line; clients move it themselves.
    Shot { id: u32, kind: ProjectileKind, x: f32, z: f32, dir_x: f32, dir_z: f32, speed: f32, range: f32 },
    /// The projectile stopped at (x, z); `burst` is its explosion radius, 0 for none.
    ShotEnded { id: u32, x: f32, z: f32, burst: f32 },
    /// An area effect went off.
    Burst { x: f32, z: f32, radius: f32 },
    Deployed { id: u32, kind: DeployableKind, x: f32, z: f32 },
    Undeployed { id: u32 },
}
```

and change the existing types to:

```rust
pub enum ClientMsg {
    Input { seq: u32, move_x: f32, move_z: f32, aim_x: f32, aim_z: f32, action: Action },
}
```

```rust
pub struct EntityInfo {
    pub id: EntityId,
    pub name: String,
    pub appearance: Appearance,
    pub max_hp: u16,
}
```

```rust
pub struct EntityState {
    pub id: EntityId,
    pub x: f32,
    pub z: f32,
    pub facing: f32,
    pub moving: bool,
    pub hp: u16,
    /// Bitwise OR of the `FLAG_*` constants.
    pub flags: u8,
}
```

In `ServerMsg`: `Welcome { your_id: EntityId, tick_rate: u32, player_speed: f32, max_resource: f32, kit: Vec<SkillInfo> },`, `Snapshot { tick: u32, last_input_seq: u32, you: SelfState, entities: Vec<EntityState> },` and the new variant `Events { events: Vec<Event> },`.

Update the existing protocol tests for the changed shapes: add `action: Action::None` to every `ClientMsg::Input`, `hp: 1, flags: 0` to every `EntityState`, `you: SelfState { resource: 0.0, cooldowns: [0.0; 5], speed_factor: 1.0 }` to every `Snapshot`, and in `integers_are_accepted_for_float_fields` add the field `action: &'static str` with value `"None"` to `JsInput`.

- [ ] **Step 3: Keep the rest compiling (placeholders replaced in Tasks 3 and 4)**

- `crates/game/src/world.rs`: in `states` add `hp: 0, flags: 0`; in `info`/`infos` add `max_hp: 0`; in the test `info_reports_sanitised_name_and_class` add `max_hp: 0` to the expected value.
- `crates/server/src/game_loop.rs`: `Welcome { …, max_resource: 0.0, kit: Vec::new() }`; `Snapshot { …, you: SelfState { resource: 0.0, cooldowns: [0.0; 5], speed_factor: 1.0 }, … }` (import `SelfState`).
- `crates/server/src/ws.rs`: match `ClientMsg::Input { seq, move_x, move_z, aim_x, aim_z, .. }`.
- `crates/server/tests/ws.rs`: add `action: Action::None` to the `ClientMsg::Input` it sends and import `Action`.
- `client/src/game/game.ts`: add `action: "None"` to the `Input` message so the client still type-checks.

- [ ] **Step 4: Run tests**

Run: `cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && (cd client && npm run typecheck)`
Expected: all pass; `client/src/protocol/` gains `Action.ts`, `Anim.ts`, `Event.ts`, `ProjectileKind.ts`, `DeployableKind.ts`, `SkillInfo.ts`, `SelfState.ts`.

- [ ] **Step 5: Commit**

```bash
git add crates client/src
git commit -m "Add combat messages to the protocol"
```

---

### Task 2: Combat building blocks — geometry, statuses, skill data

**Files:**
- Create: `crates/game/src/combat/mod.rs`, `crates/game/src/combat/geometry.rs`, `crates/game/src/combat/status.rs`, `crates/game/src/combat/defs.rs`
- Modify: `crates/game/src/lib.rs`
- Test: `crates/game/tests/combat_parts.rs`

**Interfaces:**
- Produces:
  - `combat::geometry::in_arc(ox, oz, facing, range, half_angle, tx, tz, target_radius) -> bool` (facing 0 looks along +Z; `facing = atan2(x, z)`)
  - `combat::status::{StatusKind::{Stun, Root, Slow(f32), Block, Enrage, Stealth, Invulnerable, Regen(f32)}, Statuses::{default(), add(kind, secs), tick(dt) -> f32 (health regenerated), has(kind) -> bool (payload ignored), remove(kind), clear(), speed_factor() -> f32}}`
  - `combat::defs::{Effect, Shot, SkillDef { name, cost, cooldown, windup, lock, lock_move, anim, effect }, ClassKit { max_hp, attack, skills: [SkillDef; 3] }, kit(ClassId) -> &'static ClassKit, DODGE: SkillDef, TURRET_SHOT: Shot, MAX_RESOURCE = 100.0, RESOURCE_REGEN = 8.0, SKILL_UNLOCK_LEVELS = [1, 3, 6], STARTING_LEVEL = 6, SLOT_DODGE = 4, BLOCK_FACTOR = 0.3, ENRAGE_FACTOR = 1.4, TURRET_RANGE, TURRET_INTERVAL, TURRET_SECONDS, TRAP_SECONDS, TRAP_RADIUS, TRAP_DAMAGE, TRAP_ROOT}`
  - `Effect::{Arc { range, half_angle, damage, stun }, Nova { radius, damage, slow: Option<(f32, f32)> }, Shots { count: u8, spread, shot: Shot }, Dash { distance, duration, invulnerable, then: Option<&'static Effect> }, Teleport { distance }, SelfStatus { kind: StatusKind, duration }, Deploy { kind: DeployableKind }}`
  - `Shot { kind: ProjectileKind, speed, range, radius, damage, pierce: bool, explode: Option<f32>, root: f32 }`

- [ ] **Step 1: Write the failing tests**

File: `crates/game/tests/combat_parts.rs`

```rust
use std::f32::consts::{FRAC_PI_2, PI};

use fightworld_game::combat::defs::{DODGE, Effect, MAX_RESOURCE, kit};
use fightworld_game::combat::geometry::in_arc;
use fightworld_game::combat::status::{StatusKind, Statuses};
use fightworld_protocol::ClassId;

#[test]
fn arc_hits_in_front_and_misses_behind() {
    // Facing 0 looks along +Z.
    assert!(in_arc(0.0, 0.0, 0.0, 3.0, 0.9, 0.0, 2.0, 0.5));
    assert!(!in_arc(0.0, 0.0, 0.0, 3.0, 0.9, 0.0, -2.0, 0.5));
    // Facing +X.
    assert!(in_arc(0.0, 0.0, FRAC_PI_2, 3.0, 0.9, 2.0, 0.0, 0.5));
    assert!(!in_arc(0.0, 0.0, FRAC_PI_2, 3.0, 0.9, 0.0, 2.0, 0.0));
}

#[test]
fn arc_respects_range_and_the_targets_size() {
    assert!(!in_arc(0.0, 0.0, 0.0, 3.0, 0.9, 0.0, 3.6, 0.5));
    assert!(in_arc(0.0, 0.0, 0.0, 3.0, 0.9, 0.0, 3.4, 0.5));
    // Just outside the cone by angle, but the target's body reaches into it.
    let (x, z) = (2.0 * 1.0f32.sin(), 2.0 * 1.0f32.cos());
    assert!(!in_arc(0.0, 0.0, 0.0, 3.0, 0.9, x, z, 0.0));
    assert!(in_arc(0.0, 0.0, 0.0, 3.0, 0.9, x, z, 0.5));
}

#[test]
fn arc_handles_wrap_around_and_coincident_targets() {
    assert!(in_arc(0.0, 0.0, PI - 0.1, 3.0, 0.5, -0.4, -2.0, 0.0));
    assert!(in_arc(1.0, 1.0, 2.0, 3.0, 0.1, 1.0, 1.0, 0.5));
}

#[test]
fn statuses_expire_and_report_speed() {
    let mut s = Statuses::default();
    assert_eq!(s.speed_factor(), 1.0);
    s.add(StatusKind::Slow(0.5), 2.0);
    assert_eq!(s.speed_factor(), 0.5);
    s.add(StatusKind::Root, 1.0);
    assert_eq!(s.speed_factor(), 0.0);
    assert!(s.has(StatusKind::Root) && s.has(StatusKind::Slow(0.0)) && !s.has(StatusKind::Stun));
    s.tick(1.0);
    assert!(!s.has(StatusKind::Root));
    assert_eq!(s.speed_factor(), 0.5);
    s.tick(1.0);
    assert_eq!(s.speed_factor(), 1.0);
}

#[test]
fn the_same_status_is_not_stacked_and_keeps_the_longer_time() {
    let mut s = Statuses::default();
    s.add(StatusKind::Stun, 2.0);
    s.add(StatusKind::Stun, 0.5);
    s.tick(1.0);
    assert!(s.has(StatusKind::Stun));
    s.add(StatusKind::Stun, 3.0);
    s.tick(2.5);
    assert!(s.has(StatusKind::Stun));
    s.remove(StatusKind::Stun);
    assert!(!s.has(StatusKind::Stun));
}

#[test]
fn regeneration_heals_only_for_its_duration() {
    let mut s = Statuses::default();
    s.add(StatusKind::Regen(10.0), 1.0);
    let healed = s.tick(0.4) + s.tick(0.4) + s.tick(0.4) + s.tick(0.4);
    assert!((healed - 10.0).abs() < 1e-4, "healed {healed}");
    s.add(StatusKind::Enrage, 5.0);
    s.clear();
    assert!(!s.has(StatusKind::Enrage));
}

#[test]
fn every_kit_is_usable() {
    for class in ClassId::ALL {
        let kit = kit(class);
        assert!(kit.max_hp >= 80.0 && kit.max_hp <= 200.0);
        assert_eq!(kit.attack.cost, 0.0, "{class:?} basic attack must be free");
        let mut names = vec![kit.attack.name];
        for skill in kit.skills.iter().chain([&kit.attack, &DODGE]) {
            assert!(!skill.name.is_empty());
            assert!(skill.cost <= MAX_RESOURCE);
            assert!(skill.lock >= skill.windup, "{} would fire after its lock ends", skill.name);
            assert!(skill.cooldown >= skill.lock, "{} cooldown shorter than its lock", skill.name);
            assert!((0.0..=1.0).contains(&skill.lock_move));
        }
        for skill in &kit.skills {
            assert!(skill.cost > 0.0, "{} must cost something", skill.name);
            names.push(skill.name);
        }
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 4, "{class:?} has duplicate skill names");
    }
    assert!(matches!(DODGE.effect, Effect::Dash { invulnerable: true, .. }));
}
```

Add to `crates/game/src/lib.rs`: `pub mod combat;`

Run: `cargo test -p fightworld-game --test combat_parts`
Expected: compile errors, `combat` not found.

- [ ] **Step 2: Implement**

File: `crates/game/src/combat/mod.rs`

```rust
//! Combat rules: who a swing reaches, what a status does, and what each class can do.

pub mod defs;
pub mod geometry;
pub mod status;
```

File: `crates/game/src/combat/geometry.rs`

```rust
use std::f32::consts::{PI, TAU};

/// Whether a target of radius `target_radius` at (tx, tz) is inside the cone that starts at
/// (ox, oz), points along `facing` (0 is +Z, as `atan2(x, z)`), reaches `range` and opens
/// `half_angle` to each side.
#[allow(clippy::too_many_arguments)]
pub fn in_arc(ox: f32, oz: f32, facing: f32, range: f32, half_angle: f32, tx: f32, tz: f32, target_radius: f32) -> bool {
    let (dx, dz) = (tx - ox, tz - oz);
    let distance = dx.hypot(dz);
    if distance > range + target_radius {
        return false;
    }
    if distance <= target_radius {
        return true;
    }
    let mut off = (dx.atan2(dz) - facing).rem_euclid(TAU);
    if off > PI {
        off = TAU - off;
    }
    // The target's body widens the angle at which it can be reached.
    off <= half_angle + (target_radius / distance).asin()
}
```

File: `crates/game/src/combat/status.rs`

```rust
use std::mem::discriminant;

/// A temporary condition on a character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StatusKind {
    /// Cannot move, turn or act.
    Stun,
    /// Cannot move, but can still turn and act.
    Root,
    /// Movement speed is multiplied by this factor.
    Slow(f32),
    /// Damage taken is reduced.
    Block,
    /// Damage dealt is increased.
    Enrage,
    /// Not shown to other players.
    Stealth,
    /// Takes no damage and no harmful statuses.
    Invulnerable,
    /// Heals this much per second.
    Regen(f32),
}

/// The statuses on one character, each with the seconds it has left.
#[derive(Default)]
pub struct Statuses(Vec<(StatusKind, f32)>);

impl Statuses {
    /// Adds a status. A second status of the same kind replaces the first only if it lasts longer.
    pub fn add(&mut self, kind: StatusKind, secs: f32) {
        match self.0.iter_mut().find(|(k, _)| discriminant(k) == discriminant(&kind)) {
            Some(entry) if secs >= entry.1 => *entry = (kind, secs),
            Some(_) => {}
            None => self.0.push((kind, secs)),
        }
    }

    /// Advances time and returns the health regenerated during it.
    pub fn tick(&mut self, dt: f32) -> f32 {
        let mut healed = 0.0;
        for (kind, left) in &mut self.0 {
            if let StatusKind::Regen(rate) = kind {
                healed += *rate * dt.min(*left);
            }
            *left -= dt;
        }
        self.0.retain(|(_, left)| *left > 1e-4);
        healed
    }

    /// Whether a status of this kind is active; the payload of `kind` is ignored.
    pub fn has(&self, kind: StatusKind) -> bool {
        self.0.iter().any(|(k, _)| discriminant(k) == discriminant(&kind))
    }

    pub fn remove(&mut self, kind: StatusKind) {
        self.0.retain(|(k, _)| discriminant(k) != discriminant(&kind));
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// 0 while stunned or rooted, otherwise the strongest slow, otherwise 1.
    pub fn speed_factor(&self) -> f32 {
        if self.has(StatusKind::Stun) || self.has(StatusKind::Root) {
            return 0.0;
        }
        self.0.iter().fold(1.0, |factor, (kind, _)| match kind {
            StatusKind::Slow(slow) => factor.min(*slow),
            _ => factor,
        })
    }
}
```

File: `crates/game/src/combat/defs.rs`

```rust
use fightworld_protocol::{Anim, ClassId, DeployableKind, ProjectileKind};

use super::status::StatusKind;

pub const MAX_RESOURCE: f32 = 100.0;
/// Resource regained per second.
pub const RESOURCE_REGEN: f32 = 8.0;
/// Level at which each of the three skills unlocks.
pub const SKILL_UNLOCK_LEVELS: [u32; 3] = [1, 3, 6];
/// Until levelling exists (Plan 6) every character has all its skills.
pub const STARTING_LEVEL: u32 = 6;
/// Index of the dodge in cooldown arrays: attack is 0, skills are 1-3.
pub const SLOT_DODGE: usize = 4;
/// Share of damage that gets through a block.
pub const BLOCK_FACTOR: f32 = 0.3;
pub const ENRAGE_FACTOR: f32 = 1.4;

pub const TURRET_RANGE: f32 = 14.0;
pub const TURRET_INTERVAL: f32 = 1.0;
pub const TURRET_SECONDS: f32 = 12.0;
pub const TRAP_SECONDS: f32 = 20.0;
pub const TRAP_RADIUS: f32 = 1.6;
pub const TRAP_DAMAGE: f32 = 8.0;
pub const TRAP_ROOT: f32 = 2.5;

/// One projectile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub kind: ProjectileKind,
    pub speed: f32,
    pub range: f32,
    pub radius: f32,
    pub damage: f32,
    /// Keeps flying after a hit.
    pub pierce: bool,
    /// Explodes with this radius on impact or at the end of its range.
    pub explode: Option<f32>,
    /// Seconds a hit target is rooted; 0 for none.
    pub root: f32,
}

/// What an action does once its wind-up is over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effect {
    /// Damages everyone in a cone in front; `stun` seconds, 0 for none.
    Arc { range: f32, half_angle: f32, damage: f32, stun: f32 },
    /// Damages everyone around; `slow` is (factor, seconds).
    Nova { radius: f32, damage: f32, slow: Option<(f32, f32)> },
    /// `count` projectiles fanned evenly from -spread to +spread radians.
    Shots { count: u8, spread: f32, shot: Shot },
    /// Forced movement, optionally untouchable, optionally ending in another effect.
    Dash { distance: f32, duration: f32, invulnerable: bool, then: Option<&'static Effect> },
    Teleport { distance: f32 },
    SelfStatus { kind: StatusKind, duration: f32 },
    Deploy { kind: DeployableKind },
}

pub struct SkillDef {
    pub name: &'static str,
    pub cost: f32,
    pub cooldown: f32,
    /// Seconds from the button press until the effect happens.
    pub windup: f32,
    /// Seconds from the button press until another action can start.
    pub lock: f32,
    /// Movement speed multiplier while locked.
    pub lock_move: f32,
    pub anim: Anim,
    pub effect: Effect,
}

pub struct ClassKit {
    pub max_hp: f32,
    pub attack: SkillDef,
    pub skills: [SkillDef; 3],
}

#[allow(clippy::too_many_arguments)]
const fn skill(name: &'static str, cost: f32, cooldown: f32, windup: f32, lock: f32, lock_move: f32, anim: Anim, effect: Effect) -> SkillDef {
    SkillDef { name, cost, cooldown, windup, lock, lock_move, anim, effect }
}

const fn shot(kind: ProjectileKind, speed: f32, range: f32, radius: f32, damage: f32) -> Shot {
    Shot { kind, speed, range, radius, damage, pierce: false, explode: None, root: 0.0 }
}

const fn one(shot: Shot) -> Effect {
    Effect::Shots { count: 1, spread: 0.0, shot }
}

const fn arc(range: f32, half_angle: f32, damage: f32) -> Effect {
    Effect::Arc { range, half_angle, damage, stun: 0.0 }
}

pub const TURRET_SHOT: Shot = shot(ProjectileKind::TurretShot, 24.0, 16.0, 0.3, 7.0);

pub static DODGE: SkillDef = skill(
    "Dodge",
    20.0,
    1.2,
    0.0,
    0.25,
    0.0,
    Anim::Dodge,
    Effect::Dash { distance: 5.0, duration: 0.25, invulnerable: true, then: None },
);

static KNIGHT: ClassKit = ClassKit {
    max_hp: 140.0,
    attack: skill("Slash", 0.0, 0.7, 0.25, 0.45, 0.4, Anim::Slash, arc(3.0, 0.96, 14.0)),
    skills: [
        skill("Shield Bash", 25.0, 7.0, 0.2, 0.5, 0.3, Anim::Stab, Effect::Arc { range: 2.8, half_angle: 0.87, damage: 10.0, stun: 1.2 }),
        skill("Whirlwind", 35.0, 9.0, 0.3, 0.7, 0.3, Anim::Spin, Effect::Nova { radius: 3.6, damage: 22.0, slow: None }),
        skill("Block", 20.0, 10.0, 0.0, 0.2, 0.6, Anim::Block, Effect::SelfStatus { kind: StatusKind::Block, duration: 2.5 }),
    ],
};

static BARBARIAN: ClassKit = ClassKit {
    max_hp: 150.0,
    attack: skill("Chop", 0.0, 0.9, 0.35, 0.55, 0.4, Anim::Chop, arc(3.2, 1.05, 18.0)),
    skills: [
        skill(
            "Leap Chop",
            30.0,
            8.0,
            0.1,
            0.6,
            0.0,
            Anim::Chop,
            Effect::Dash {
                distance: 7.0,
                duration: 0.3,
                invulnerable: false,
                then: Some(&Effect::Nova { radius: 3.0, damage: 26.0, slow: None }),
            },
        ),
        skill("Spin", 30.0, 7.0, 0.25, 0.7, 0.5, Anim::Spin, Effect::Nova { radius: 3.8, damage: 20.0, slow: None }),
        skill("War Cry", 25.0, 16.0, 0.0, 0.3, 0.5, Anim::CastLong, Effect::SelfStatus { kind: StatusKind::Enrage, duration: 6.0 }),
    ],
};

static ROGUE: ClassKit = ClassKit {
    max_hp: 100.0,
    attack: skill("Stab", 0.0, 0.45, 0.15, 0.3, 0.6, Anim::Stab, arc(2.6, 0.79, 11.0)),
    skills: [
        skill(
            "Dash Stab",
            25.0,
            6.0,
            0.0,
            0.4,
            0.0,
            Anim::Stab,
            Effect::Dash { distance: 6.0, duration: 0.2, invulnerable: false, then: Some(&arc(3.0, 0.7, 24.0)) },
        ),
        skill("Smoke Bomb", 30.0, 14.0, 0.0, 0.2, 1.0, Anim::Throw, Effect::SelfStatus { kind: StatusKind::Stealth, duration: 4.0 }),
        skill(
            "Knife Fan",
            30.0,
            8.0,
            0.15,
            0.4,
            0.5,
            Anim::Throw,
            Effect::Shots { count: 5, spread: 0.44, shot: shot(ProjectileKind::Knife, 24.0, 12.0, 0.3, 9.0) },
        ),
    ],
};

static RANGER: ClassKit = ClassKit {
    max_hp: 100.0,
    attack: skill("Shoot", 0.0, 0.8, 0.3, 0.5, 0.5, Anim::Bow, one(shot(ProjectileKind::Arrow, 30.0, 28.0, 0.3, 13.0))),
    skills: [
        skill(
            "Power Shot",
            30.0,
            7.0,
            0.6,
            0.8,
            0.2,
            Anim::Bow,
            one(Shot { pierce: true, ..shot(ProjectileKind::Arrow, 38.0, 34.0, 0.4, 32.0) }),
        ),
        skill(
            "Multi-shot",
            30.0,
            8.0,
            0.3,
            0.5,
            0.4,
            Anim::Bow,
            Effect::Shots { count: 5, spread: 0.35, shot: shot(ProjectileKind::Arrow, 30.0, 24.0, 0.3, 10.0) },
        ),
        skill("Snare Trap", 25.0, 12.0, 0.2, 0.4, 0.5, Anim::Throw, Effect::Deploy { kind: DeployableKind::Trap }),
    ],
};

static ENGINEER: ClassKit = ClassKit {
    max_hp: 110.0,
    attack: skill(
        "Blast",
        0.0,
        1.0,
        0.25,
        0.5,
        0.5,
        Anim::Gun,
        Effect::Shots { count: 5, spread: 0.21, shot: shot(ProjectileKind::Pellet, 26.0, 12.0, 0.25, 5.0) },
    ),
    skills: [
        skill("Deploy Turret", 40.0, 18.0, 0.3, 0.5, 0.3, Anim::Throw, Effect::Deploy { kind: DeployableKind::Turret }),
        skill(
            "Bomb",
            30.0,
            8.0,
            0.3,
            0.5,
            0.5,
            Anim::Throw,
            one(Shot { explode: Some(3.5), ..shot(ProjectileKind::Bomb, 16.0, 14.0, 0.4, 24.0) }),
        ),
        skill("Field Repair", 35.0, 14.0, 0.0, 0.3, 0.6, Anim::CastLong, Effect::SelfStatus { kind: StatusKind::Regen(10.0), duration: 4.0 }),
    ],
};

static MAGE: ClassKit = ClassKit {
    max_hp: 90.0,
    attack: skill("Arcane Bolt", 0.0, 0.9, 0.3, 0.5, 0.5, Anim::Cast, one(shot(ProjectileKind::Bolt, 22.0, 24.0, 0.5, 15.0))),
    skills: [
        skill(
            "Fireball",
            30.0,
            6.0,
            0.4,
            0.6,
            0.3,
            Anim::Cast,
            one(Shot { explode: Some(3.0), ..shot(ProjectileKind::Fireball, 18.0, 26.0, 0.5, 28.0) }),
        ),
        skill("Frost Nova", 30.0, 10.0, 0.2, 0.5, 0.3, Anim::CastLong, Effect::Nova { radius: 5.0, damage: 12.0, slow: Some((0.5, 3.0)) }),
        skill("Blink", 20.0, 8.0, 0.0, 0.15, 1.0, Anim::Cast, Effect::Teleport { distance: 9.0 }),
    ],
};

static DRUID: ClassKit = ClassKit {
    max_hp: 100.0,
    attack: skill("Thorn", 0.0, 0.8, 0.3, 0.5, 0.5, Anim::Cast, one(shot(ProjectileKind::Thorn, 20.0, 22.0, 0.4, 12.0))),
    skills: [
        skill(
            "Thorn Volley",
            25.0,
            6.0,
            0.3,
            0.5,
            0.4,
            Anim::Cast,
            Effect::Shots { count: 3, spread: 0.18, shot: shot(ProjectileKind::Thorn, 22.0, 22.0, 0.4, 11.0) },
        ),
        skill(
            "Entangling Roots",
            30.0,
            11.0,
            0.35,
            0.55,
            0.3,
            Anim::CastLong,
            one(Shot { explode: Some(2.5), root: 2.5, ..shot(ProjectileKind::Roots, 16.0, 20.0, 0.5, 6.0) }),
        ),
        skill("Healing Bloom", 35.0, 14.0, 0.0, 0.3, 0.6, Anim::CastLong, Effect::SelfStatus { kind: StatusKind::Regen(9.0), duration: 5.0 }),
    ],
};

pub fn kit(class: ClassId) -> &'static ClassKit {
    match class {
        ClassId::Knight => &KNIGHT,
        ClassId::Barbarian => &BARBARIAN,
        ClassId::Rogue => &ROGUE,
        ClassId::Ranger => &RANGER,
        ClassId::Engineer => &ENGINEER,
        ClassId::Mage => &MAGE,
        ClassId::Druid => &DRUID,
    }
}
```

- [ ] **Step 3: Run tests**

Run: `cargo fmt && cargo test -p fightworld-game --test combat_parts && cargo clippy -p fightworld-game --all-targets -- -D warnings`
Expected: 7 pass, no warnings.

- [ ] **Step 4: Commit**

```bash
git add crates/game
git commit -m "Add combat geometry, statuses and class skill data"
```

---

### Task 3: Combat in the world

**Files:**
- Modify: `crates/game/src/world.rs` (rewritten), `crates/game/src/map.rs`
- Test: `crates/game/tests/combat.rs`

**Interfaces:**
- Consumes: Task 1 protocol types; Task 2 `kit`, `Effect`, `Shot`, `Statuses`, `in_arc`.
- Produces:
  - `WorldMap::blocked(x, z, r) -> bool`
  - `world::{RESPAWN_SECONDS = 5.0, SPAWN_PROTECTION_SECONDS = 3.0}`
  - `MoveInput { seq, move_x, move_z, aim_x, aim_z, action: Action }`
  - `World::{tick(), drain_events() -> Vec<Event>, states() -> Vec<EntityState> (everyone), states_for(viewer) -> Vec<EntityState> (stealthed others left out), self_state(id) -> Option<SelfState>, deployed() -> Vec<Event>, kit_info(ClassId) -> Vec<SkillInfo>}`; `info`/`infos` carry the real `max_hp`.
  - Test and tooling support: `World::{place(id, x, z, facing), set_level(id, level), end_protection(id)}`.

- [ ] **Step 1: Write the failing tests**

File: `crates/game/tests/combat.rs`

```rust
use std::f32::consts::{FRAC_PI_2, PI};

use fightworld_game::combat::defs::{MAX_RESOURCE, kit};
use fightworld_game::map::WorldMap;
use fightworld_game::world::{MoveInput, RESPAWN_SECONDS, SPAWN_PROTECTION_SECONDS, World};
use fightworld_protocol::{
    Action, Appearance, ClassId, DeployableKind, EntityId, EntityState, Event, FLAG_BLOCKING, FLAG_DEAD, FLAG_HINDERED,
    FLAG_PROTECTED, FLAG_STEALTH, FLAG_STUNNED,
};

fn world() -> World {
    World::new(WorldMap::empty(200.0))
}

/// A player of `class` at (x, z) facing `facing` (0 is +Z), with spawn protection already over.
fn join(w: &mut World, class: ClassId, x: f32, z: f32, facing: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.place(id, x, z, facing);
    w.end_protection(id);
    id
}

/// An input that keeps the current facing (zero aim) and does not move.
fn input(action: Action) -> MoveInput {
    MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action }
}

fn act(w: &mut World, id: EntityId, action: Action) {
    w.queue_input(id, input(action));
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

fn hp(w: &World, id: EntityId) -> u16 {
    state(w, id).hp
}

fn has(w: &World, id: EntityId, flag: u8) -> bool {
    state(w, id).flags & flag != 0
}

fn max_hp(class: ClassId) -> u16 {
    kit(class).max_hp as u16
}

#[test]
fn melee_hits_what_is_in_front_after_the_windup() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let front = join(&mut w, ClassId::Knight, 0.0, 2.0, 0.0);
    let behind = join(&mut w, ClassId::Knight, 0.0, -2.0, 0.0);
    act(&mut w, knight, Action::Attack);
    assert_eq!(hp(&w, front), 140, "the swing lands only after its wind-up");
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::Action { id, .. } if *id == knight)));
    run(&mut w, 0.3);
    assert_eq!(hp(&w, front), 126);
    assert_eq!(hp(&w, behind), 140);
    assert_eq!(hp(&w, knight), 140);
    let events = w.drain_events();
    assert!(events.contains(&Event::Damage { target: front, amount: 14, x: 0.0, z: 2.0 }));
}

#[test]
fn cooldowns_gate_actions() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 2.0, 0.0);
    // Mashing attack for one second lands exactly two swings (cooldown 0.7 s).
    for _ in 0..20 {
        act(&mut w, knight, Action::Attack);
    }
    run(&mut w, 0.3);
    assert_eq!(hp(&w, target), 140 - 28);
    let me = w.self_state(knight).unwrap();
    assert!(me.cooldowns[0] > 0.0 && me.cooldowns[1] == 0.0);
}

#[test]
fn skills_cost_resource_and_basic_attacks_do_not() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    act(&mut w, knight, Action::Attack);
    assert!((w.self_state(knight).unwrap().resource - MAX_RESOURCE).abs() < 1e-3);
    run(&mut w, 1.0);
    act(&mut w, knight, Action::Skill2);
    let after = w.self_state(knight).unwrap();
    assert!((after.resource - (MAX_RESOURCE - 35.0)).abs() < 1.0, "resource {}", after.resource);
    assert!(after.cooldowns[2] > 8.0);
}

#[test]
fn actions_are_refused_while_stunned_dead_or_unaffordable() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, PI);

    // Shield Bash stuns the mage.
    act(&mut w, knight, Action::Skill1);
    run(&mut w, 0.25);
    assert!(has(&w, mage, FLAG_STUNNED));
    w.drain_events();
    let before = w.self_state(mage).unwrap();
    w.queue_input(mage, MoveInput { seq: 1, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::Attack });
    w.tick();
    let after = w.self_state(mage).unwrap();
    assert_eq!(after.speed_factor, 0.0);
    assert_eq!(state(&w, mage).x, 0.0, "stunned players do not move");
    assert_eq!(state(&w, mage).facing, PI, "stunned players do not turn");
    assert_eq!(after.cooldowns, before.cooldowns.map(|c| (c - 0.05f32).max(0.0)));
    assert!(!w.drain_events().iter().any(|e| matches!(e, Event::Action { id, .. } if *id == mage)));

    // Drain the knight's resource: 100 - 25 already spent; Whirlwind 35 leaves 40ish, Block 20, then nothing for Whirlwind.
    run(&mut w, 0.6);
    act(&mut w, knight, Action::Skill2);
    run(&mut w, 0.8);
    act(&mut w, knight, Action::Skill3);
    run(&mut w, 0.3);
    let poor = w.self_state(knight).unwrap();
    assert!(poor.resource < 40.0);
}

#[test]
fn an_unaffordable_skill_changes_nothing() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    // Three skills in a row cost 80; the Shield Bash cooldown (7 s) is over long before
    // 25 resource has come back, so the fourth press finds the skill ready but unaffordable.
    for action in [Action::Skill1, Action::Skill2, Action::Skill3] {
        act(&mut w, knight, action);
        run(&mut w, 0.8);
    }
    w.set_level(knight, 6);
    let before = w.self_state(knight).unwrap();
    assert!(before.resource < 45.0 && before.cooldowns[1] > 0.0);
    w.drain_events();
    act(&mut w, knight, Action::Skill2);
    assert!(w.drain_events().is_empty(), "Whirlwind is on cooldown");
    assert!(w.self_state(knight).unwrap().resource >= before.resource);
}

#[test]
fn skills_unlock_at_levels_one_three_and_six() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    w.set_level(knight, 1);
    act(&mut w, knight, Action::Skill2);
    act(&mut w, knight, Action::Skill3);
    assert!(w.drain_events().is_empty());
    assert!((w.self_state(knight).unwrap().resource - MAX_RESOURCE).abs() < 1e-3);
    act(&mut w, knight, Action::Skill1);
    assert_eq!(w.drain_events().len(), 1);
    run(&mut w, 1.0);
    w.set_level(knight, 3);
    act(&mut w, knight, Action::Skill3);
    assert!(w.drain_events().is_empty());
    act(&mut w, knight, Action::Skill2);
    assert!(!w.drain_events().is_empty());
}

#[test]
fn arrows_fly_hit_the_first_target_and_stop() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    let near = join(&mut w, ClassId::Knight, 0.0, 10.0, 0.0);
    let far = join(&mut w, ClassId::Knight, 0.0, 14.0, 0.0);
    let aside = join(&mut w, ClassId::Knight, 5.0, 10.0, 0.0);
    act(&mut w, ranger, Action::Attack);
    run(&mut w, 1.0);
    assert_eq!(hp(&w, near), 140 - 13);
    assert_eq!(hp(&w, far), 140);
    assert_eq!(hp(&w, aside), 140);
    let events = w.drain_events();
    let shot_id = events.iter().find_map(|e| match e {
        Event::Shot { id, dir_x, dir_z, .. } => {
            assert!(dir_x.abs() < 1e-5 && (*dir_z - 1.0).abs() < 1e-5);
            Some(*id)
        }
        _ => None,
    });
    let shot_id = shot_id.expect("a Shot event");
    assert!(events.iter().any(|e| matches!(e, Event::ShotEnded { id, burst, .. } if *id == shot_id && *burst == 0.0)));
}

#[test]
fn a_shot_that_hits_nothing_ends_at_its_range() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, FRAC_PI_2);
    act(&mut w, ranger, Action::Attack);
    run(&mut w, 2.0);
    let ended = w.drain_events().into_iter().find_map(|e| match e {
        Event::ShotEnded { x, z, .. } => Some((x, z)),
        _ => None,
    });
    let (x, z) = ended.expect("the arrow must end");
    assert!((x - 28.8).abs() < 0.1 && z.abs() < 1e-3, "ended at {x}, {z}");
}

#[test]
fn power_shot_pierces() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    let near = join(&mut w, ClassId::Knight, 0.0, 10.0, 0.0);
    let far = join(&mut w, ClassId::Knight, 0.0, 14.0, 0.0);
    act(&mut w, ranger, Action::Skill1);
    run(&mut w, 1.5);
    assert_eq!(hp(&w, near), 140 - 32);
    assert_eq!(hp(&w, far), 140 - 32);
}

#[test]
fn fireball_explodes_on_everyone_nearby_but_not_its_caster() {
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    let hit = join(&mut w, ClassId::Knight, 0.0, 3.0, 0.0);
    let beside = join(&mut w, ClassId::Knight, 2.0, 3.0, 0.0);
    let clear = join(&mut w, ClassId::Knight, 9.0, 3.0, 0.0);
    act(&mut w, mage, Action::Skill1);
    run(&mut w, 1.0);
    assert_eq!(hp(&w, hit), 140 - 28);
    assert_eq!(hp(&w, beside), 140 - 28);
    assert_eq!(hp(&w, clear), 140);
    assert_eq!(hp(&w, mage), 90, "the blast is within reach of its caster but must not hurt them");
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::ShotEnded { burst, .. } if *burst == 3.0)));
}

#[test]
fn block_reduces_and_enrage_increases_damage() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    act(&mut w, knight, Action::Skill3);
    assert!(has(&w, knight, FLAG_BLOCKING));
    act(&mut w, barbarian, Action::Attack);
    run(&mut w, 0.5);
    // 18 damage, 30% gets through: 5.4 rounds to 5.
    assert_eq!(hp(&w, knight), 140 - 5);
    run(&mut w, 3.0);
    assert!(!has(&w, knight, FLAG_BLOCKING));
    act(&mut w, barbarian, Action::Skill3);
    run(&mut w, 0.4);
    act(&mut w, barbarian, Action::Attack);
    run(&mut w, 0.5);
    // 18 * 1.4 = 25.2 rounds to 25.
    assert_eq!(hp(&w, knight), 140 - 5 - 25);
}

#[test]
fn dodge_moves_the_player_and_avoids_damage() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let rogue = join(&mut w, ClassId::Rogue, 0.0, 2.0, PI);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.1);
    // The rogue rolls sideways just before the swing lands.
    w.queue_input(rogue, MoveInput { seq: 1, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::Dodge });
    w.tick();
    assert!(has(&w, rogue, FLAG_PROTECTED));
    assert_eq!(w.self_state(rogue).unwrap().speed_factor, 0.0, "no steering during the roll");
    run(&mut w, 0.5);
    assert_eq!(hp(&w, rogue), 100);
    let s = state(&w, rogue);
    assert!((s.x - 5.0).abs() < 0.3 && (s.z - 2.0).abs() < 1e-3, "rolled to {}, {}", s.x, s.z);
    assert!(!has(&w, rogue, FLAG_PROTECTED));
}

#[test]
fn dodge_without_a_direction_goes_where_the_player_faces() {
    let mut w = world();
    let rogue = join(&mut w, ClassId::Rogue, 0.0, 0.0, FRAC_PI_2);
    act(&mut w, rogue, Action::Dodge);
    run(&mut w, 0.5);
    let s = state(&w, rogue);
    assert!((s.x - 5.0).abs() < 0.3 && s.z.abs() < 1e-3);
}

#[test]
fn blink_teleports_and_dash_stab_strikes_where_it_lands() {
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 50.0, 0.0, 0.0);
    act(&mut w, mage, Action::Skill3);
    assert!((state(&w, mage).z - 9.0).abs() < 1e-3);

    let rogue = join(&mut w, ClassId::Rogue, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 8.0, 0.0);
    act(&mut w, rogue, Action::Skill1);
    run(&mut w, 0.4);
    assert!((state(&w, rogue).z - 6.0).abs() < 0.3);
    assert_eq!(hp(&w, target), 140 - 24);
}

#[test]
fn leap_chop_lands_with_an_area_hit() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 1.5, 8.0, 0.0);
    act(&mut w, barbarian, Action::Skill1);
    run(&mut w, 0.6);
    assert!((state(&w, barbarian).z - 7.0).abs() < 0.3);
    assert_eq!(hp(&w, target), 140 - 26);
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::Burst { radius, .. } if *radius == 3.0)));
}

#[test]
fn frost_nova_slows_and_roots_hold_in_place() {
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 3.0, 0.0);
    act(&mut w, mage, Action::Skill2);
    run(&mut w, 0.3);
    assert_eq!(hp(&w, knight), 140 - 12);
    assert!(has(&w, knight, FLAG_HINDERED));
    assert_eq!(w.self_state(knight).unwrap().speed_factor, 0.5);
    let before = state(&w, knight).x;
    w.queue_input(knight, MoveInput { seq: 1, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::None });
    w.tick();
    assert!((state(&w, knight).x - before - 7.0 * 0.05 * 0.5).abs() < 1e-4);

    let druid = join(&mut w, ClassId::Druid, 30.0, 0.0, 0.0);
    let victim = join(&mut w, ClassId::Knight, 30.0, 5.0, PI);
    act(&mut w, druid, Action::Skill2);
    run(&mut w, 1.0);
    assert_eq!(hp(&w, victim), 140 - 6);
    assert_eq!(w.self_state(victim).unwrap().speed_factor, 0.0);
    // Rooted players can still fight back.
    w.drain_events();
    act(&mut w, victim, Action::Attack);
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::Action { id, .. } if *id == victim)));
}

#[test]
fn stealth_hides_from_others_until_the_rogue_attacks() {
    let mut w = world();
    let rogue = join(&mut w, ClassId::Rogue, 0.0, 0.0, 0.0);
    let watcher = join(&mut w, ClassId::Knight, 0.0, 20.0, 0.0);
    act(&mut w, rogue, Action::Skill2);
    assert!(w.states_for(watcher).iter().all(|s| s.id != rogue));
    let own = w.states_for(rogue).into_iter().find(|s| s.id == rogue).unwrap();
    assert!(own.flags & FLAG_STEALTH != 0);
    run(&mut w, 0.3);
    act(&mut w, rogue, Action::Attack);
    assert!(w.states_for(watcher).iter().any(|s| s.id == rogue));
}

#[test]
fn healing_restores_health_but_never_above_the_maximum() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let druid = join(&mut w, ClassId::Druid, 0.0, 2.0, PI);
    for _ in 0..3 {
        act(&mut w, knight, Action::Attack);
        run(&mut w, 0.75);
    }
    assert_eq!(hp(&w, druid), 100 - 42);
    act(&mut w, druid, Action::Skill3);
    run(&mut w, 2.0);
    let healing = hp(&w, druid);
    assert!(healing > 70 && healing < 80, "hp {healing}");
    run(&mut w, 4.0);
    assert_eq!(hp(&w, druid), 100 - 42 + 45);
    // A second bloom much later tops up and stops at the maximum.
    run(&mut w, 10.0);
    act(&mut w, druid, Action::Skill3);
    run(&mut w, 6.0);
    assert_eq!(hp(&w, druid), 100);
}

#[test]
fn health_stays_within_bounds() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, 0.0);
    for _ in 0..8 {
        act(&mut w, barbarian, Action::Attack);
        run(&mut w, 0.95);
        assert!(hp(&w, mage) <= max_hp(ClassId::Mage));
    }
    assert_eq!(hp(&w, mage), 0);
    let damage: u32 = w
        .drain_events()
        .iter()
        .map(|e| match e {
            Event::Damage { target, amount, .. } if *target == mage => u32::from(*amount),
            _ => 0,
        })
        .sum();
    assert_eq!(damage, 90, "the dead take no further damage");
}

#[test]
fn death_and_respawn() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, 0.0);
    for _ in 0..5 {
        act(&mut w, barbarian, Action::Attack);
        run(&mut w, 0.95);
    }
    assert!(has(&w, mage, FLAG_DEAD));
    assert!(w.drain_events().contains(&Event::Died { id: mage, killer: Some(barbarian) }));
    assert_eq!(w.self_state(mage).unwrap().speed_factor, 0.0);

    // The dead neither move nor act.
    let corpse = state(&w, mage);
    w.queue_input(mage, MoveInput { seq: 9, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::Attack });
    w.tick();
    assert_eq!((state(&w, mage).x, state(&w, mage).z), (corpse.x, corpse.z));
    assert!(w.drain_events().is_empty());

    run(&mut w, RESPAWN_SECONDS);
    assert!(!has(&w, mage, FLAG_DEAD));
    assert!(w.drain_events().contains(&Event::Respawned { id: mage }));
    assert_eq!(hp(&w, mage), 90);
    assert!(has(&w, mage, FLAG_PROTECTED));
    let me = w.self_state(mage).unwrap();
    assert!((me.resource - MAX_RESOURCE).abs() < 1e-3 && me.cooldowns == [0.0; 5]);
    let s = state(&w, mage);
    assert!(s.x.hypot(s.z) > 25.0, "respawned next to the killer at {}, {}", s.x, s.z);
}

#[test]
fn spawn_protection_blocks_damage_until_the_player_attacks() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let fresh = w.add_player("New", Appearance { class: ClassId::Mage, color_scheme: 0, show_headgear: true, show_back: true });
    w.place(fresh, 0.0, 2.0, PI);
    assert!(has(&w, fresh, FLAG_PROTECTED));
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.4);
    assert_eq!(hp(&w, fresh), 90);
    // Protection ends by itself…
    run(&mut w, SPAWN_PROTECTION_SECONDS);
    assert!(!has(&w, fresh, FLAG_PROTECTED));

    // …or as soon as the protected player attacks.
    let eager = w.add_player("Eager", Appearance { class: ClassId::Mage, color_scheme: 0, show_headgear: true, show_back: true });
    w.place(eager, 40.0, 0.0, 0.0);
    act(&mut w, eager, Action::Attack);
    assert!(!has(&w, eager, FLAG_PROTECTED));
    // Dodging does not give it up.
    let careful = w.add_player("Careful", Appearance { class: ClassId::Mage, color_scheme: 0, show_headgear: true, show_back: true });
    w.place(careful, 80.0, 0.0, 0.0);
    act(&mut w, careful, Action::Dodge);
    run(&mut w, 0.5);
    assert!(has(&w, careful, FLAG_PROTECTED));
}

#[test]
fn simultaneous_kills_both_count() {
    let mut w = world();
    let a = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let b = join(&mut w, ClassId::Barbarian, 0.0, 2.0, PI);
    // Trade blows in lockstep until both fall on the same tick.
    for _ in 0..9 {
        w.queue_input(a, input(Action::Attack));
        w.queue_input(b, input(Action::Attack));
        w.tick();
        run(&mut w, 0.9);
    }
    assert!(has(&w, a, FLAG_DEAD) && has(&w, b, FLAG_DEAD));
    let events = w.drain_events();
    assert!(events.contains(&Event::Died { id: a, killer: Some(b) }));
    assert!(events.contains(&Event::Died { id: b, killer: Some(a) }));
}

#[test]
fn traps_root_enemies_and_turrets_shoot_them() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    act(&mut w, ranger, Action::Skill3);
    run(&mut w, 0.3);
    let trap = w.drain_events().into_iter().find_map(|e| match e {
        Event::Deployed { id, kind: DeployableKind::Trap, x, z } => Some((id, x, z)),
        _ => None,
    });
    let (trap_id, tx, tz) = trap.expect("a trap");
    assert!((tz - 1.5).abs() < 1e-3 && tx.abs() < 1e-3);
    assert_eq!(w.deployed().len(), 1);
    // The owner can stand on it; an enemy cannot.
    w.place(ranger, tx, tz, 0.0);
    run(&mut w, 0.2);
    assert_eq!(w.deployed().len(), 1);
    let victim = join(&mut w, ClassId::Knight, tx, tz + 1.0, 0.0);
    w.tick();
    assert_eq!(hp(&w, victim), 140 - 8);
    assert_eq!(w.self_state(victim).unwrap().speed_factor, 0.0);
    assert!(w.drain_events().contains(&Event::Undeployed { id: trap_id }));
    assert!(w.deployed().is_empty());

    let engineer = join(&mut w, ClassId::Engineer, 60.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 60.0, 10.0, 0.0);
    act(&mut w, engineer, Action::Skill1);
    run(&mut w, 3.0);
    let hits = (140 - hp(&w, target)) / 7;
    assert!((2..=3).contains(&hits), "turret hit {hits} times in 3 seconds");
    assert_eq!(hp(&w, engineer), 110);
    run(&mut w, 12.0);
    assert!(w.deployed().is_empty(), "turrets expire");
}

#[test]
fn leaving_removes_deployables_and_keeps_shots_harmless() {
    let mut w = world();
    let engineer = join(&mut w, ClassId::Engineer, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 10.0, 0.0);
    act(&mut w, engineer, Action::Skill1);
    run(&mut w, 0.4);
    act(&mut w, engineer, Action::Skill2);
    run(&mut w, 0.35);
    assert_eq!(w.deployed().len(), 1);
    w.drain_events();
    assert!(w.remove_player(engineer));
    assert!(w.deployed().is_empty());
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::Undeployed { .. })));
    // The bomb already in the air still lands; nothing panics and nobody gets credit.
    run(&mut w, 2.0);
    assert!(hp(&w, target) < 140);
}

#[test]
fn non_finite_aim_uses_the_last_facing() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, FRAC_PI_2);
    w.queue_input(ranger, MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: f32::NAN, aim_z: f32::INFINITY, action: Action::Attack });
    w.tick();
    run(&mut w, 0.4);
    let shot = w.drain_events().into_iter().find_map(|e| match e {
        Event::Shot { x, z, dir_x, dir_z, .. } => Some((x, z, dir_x, dir_z)),
        _ => None,
    });
    let (x, z, dx, dz) = shot.expect("the shot still fires");
    assert!(x.is_finite() && z.is_finite());
    assert!((dx - 1.0).abs() < 1e-5 && dz.abs() < 1e-5);
}

#[test]
fn kit_info_lists_attack_three_skills_and_dodge() {
    let info = World::kit_info(ClassId::Mage);
    let names: Vec<&str> = info.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Arcane Bolt", "Fireball", "Frost Nova", "Blink", "Dodge"]);
    assert_eq!(info[1].cost, 30.0);
    assert_eq!(info[1].cooldown, 6.0);
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    assert_eq!(w.info(mage).unwrap().max_hp, 90);
}
```

Run: `cargo test -p fightworld-game --test combat`
Expected: compile errors (`place`, `drain_events`, `MoveInput.action`, … not found).

- [ ] **Step 2: Implement**

Add to `impl WorldMap` in `crates/game/src/map.rs`:

```rust
    /// Whether a circle of radius `r` at (x, z) touches something solid.
    pub fn blocked(&self, x: f32, z: f32, r: f32) -> bool {
        self.colliders.overlaps(x, z, r)
    }
```

File: `crates/game/src/world.rs`

```rust
use std::collections::{BTreeMap, VecDeque};
use std::f32::consts::TAU;

use fightworld_protocol::{
    Action, Appearance, ClassId, DeployableKind, EntityId, EntityInfo, EntityState, Event, FLAG_BLOCKING, FLAG_DEAD,
    FLAG_ENRAGED, FLAG_HINDERED, FLAG_PROTECTED, FLAG_STEALTH, FLAG_STUNNED, SelfState, SkillInfo,
};

use crate::combat::defs::{
    BLOCK_FACTOR, DODGE, ENRAGE_FACTOR, Effect, MAX_RESOURCE, RESOURCE_REGEN, SKILL_UNLOCK_LEVELS, SLOT_DODGE,
    STARTING_LEVEL, Shot, SkillDef, TRAP_DAMAGE, TRAP_RADIUS, TRAP_ROOT, TRAP_SECONDS, TURRET_INTERVAL, TURRET_RANGE,
    TURRET_SECONDS, TURRET_SHOT, kit,
};
use crate::combat::geometry::in_arc;
use crate::combat::status::{StatusKind, Statuses};
use crate::creeks::dist_to_segment;
use crate::map::{PLAYER_RADIUS, WorldMap};
use crate::movement::{PLAYER_SPEED, TICK_DT, sanitize_dir};
use crate::rng::Rng;

pub const MAX_QUEUED_INPUTS: usize = 10;
pub const MAX_INPUTS_PER_TICK: usize = 3;
/// Empty ticks tolerated before a player is shown as standing still.
pub const IDLE_TICKS_BEFORE_STOP: u32 = 3;
pub const RESPAWN_SECONDS: f32 = 5.0;
pub const SPAWN_PROTECTION_SECONDS: f32 = 3.0;
/// Respawns keep this far from every living player when a spot can be found.
const RESPAWN_CLEARANCE: f32 = 25.0;
const MAX_NAME_CHARS: usize = 16;
const SPAWN_RADIUS: f32 = 4.0;
/// How far in front of the character projectiles and deployables appear.
const MUZZLE: f32 = 0.8;
const DEPLOY_DISTANCE: f32 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveInput {
    pub seq: u32,
    pub move_x: f32,
    pub move_z: f32,
    pub aim_x: f32,
    pub aim_z: f32,
    pub action: Action,
}

/// The visible part of a name: letters, digits, single spaces and `-`, `'`, `_`, starting and
/// ending with a letter or digit, at most 16 characters. Everything else is dropped, including
/// invisible and direction-changing characters that would let two names look alike. May be empty.
pub fn clean_name(raw: &str) -> String {
    let mut kept = String::new();
    let mut space_pending = false;
    for c in raw.chars() {
        if c.is_control() {
            continue;
        }
        if c.is_whitespace() {
            space_pending = !kept.is_empty();
        } else if c.is_alphanumeric() || matches!(c, '-' | '\'' | '_') {
            if space_pending {
                kept.push(' ');
                space_pending = false;
            }
            kept.push(c);
        }
    }
    let edge = |c: char| !c.is_alphanumeric();
    let shortened: String = kept.trim_matches(edge).chars().take(MAX_NAME_CHARS).collect();
    shortened.trim_end_matches(edge).to_string()
}

/// Two names with the same key are the same name to players.
pub fn name_key(name: &str) -> String {
    clean_name(name).to_lowercase()
}

pub fn sanitize_name(raw: &str) -> String {
    let name = clean_name(raw);
    if name.is_empty() { "Adventurer".to_string() } else { name }
}

/// Unit vector for a facing angle (0 looks along +Z).
fn direction(facing: f32) -> (f32, f32) {
    (facing.sin(), facing.cos())
}

/// Forced movement in progress.
struct Dash {
    dir_x: f32,
    dir_z: f32,
    speed: f32,
    left: f32,
    then: Option<&'static Effect>,
}

/// An action whose wind-up is still running.
struct Pending {
    left: f32,
    effect: &'static Effect,
}

struct Player {
    name: String,
    appearance: Appearance,
    x: f32,
    z: f32,
    facing: f32,
    moving: bool,
    last_input_seq: u32,
    inputs: VecDeque<MoveInput>,
    /// Inputs this player may still apply; earns one per tick so the average rate is one step per tick.
    input_credit: usize,
    idle_ticks: u32,
    level: u32,
    hp: f32,
    resource: f32,
    /// Seconds until each slot is ready: attack, skill 1-3, dodge.
    cooldowns: [f32; 5],
    /// Seconds until another action may start.
    lock: f32,
    /// Movement multiplier while locked.
    lock_move: f32,
    /// Direction the current action goes in.
    action_facing: f32,
    statuses: Statuses,
    dash: Option<Dash>,
    pending: Option<Pending>,
    /// Seconds until respawn; `None` while alive.
    dead_for: Option<f32>,
}

impl Player {
    fn alive(&self) -> bool {
        self.dead_for.is_none()
    }

    /// Can be damaged or afflicted.
    fn targetable(&self) -> bool {
        self.alive() && !self.statuses.has(StatusKind::Invulnerable)
    }

    fn max_hp(&self) -> f32 {
        kit(self.appearance.class).max_hp
    }

    fn speed_factor(&self) -> f32 {
        if !self.alive() || self.dash.is_some() {
            return 0.0;
        }
        self.statuses.speed_factor() * if self.lock > 0.0 { self.lock_move } else { 1.0 }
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

    fn state(&self, id: EntityId) -> EntityState {
        EntityState {
            id,
            x: self.x,
            z: self.z,
            facing: self.facing,
            moving: self.moving,
            hp: self.hp.ceil().clamp(0.0, self.max_hp()) as u16,
            flags: self.flags(),
        }
    }
}

struct Projectile {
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

struct Deployable {
    id: u32,
    owner: EntityId,
    kind: DeployableKind,
    x: f32,
    z: f32,
    ttl: f32,
    cooldown: f32,
}

/// An effect that has come due, applied once no player is borrowed.
struct Job {
    owner: EntityId,
    effect: &'static Effect,
    x: f32,
    z: f32,
    facing: f32,
    mult: f32,
}

pub struct World {
    map: WorldMap,
    rng: Rng,
    next_id: EntityId,
    next_object_id: u32,
    tick: u32,
    players: BTreeMap<EntityId, Player>,
    projectiles: Vec<Projectile>,
    deployables: Vec<Deployable>,
    events: Vec<Event>,
}

/// Tries to start an action for a player. Refusals are silent and cost nothing.
fn start_action(p: &mut Player, id: EntityId, input: &MoveInput, events: &mut Vec<Event>) {
    let slot = match input.action {
        Action::None => return,
        Action::Attack => 0,
        Action::Skill1 => 1,
        Action::Skill2 => 2,
        Action::Skill3 => 3,
        Action::Dodge => SLOT_DODGE,
    };
    if p.statuses.has(StatusKind::Stun) || p.lock > 0.0 || p.dash.is_some() || p.pending.is_some() || p.cooldowns[slot] > 0.0
    {
        return;
    }
    let kit = kit(p.appearance.class);
    let def: &'static SkillDef = match slot {
        0 => &kit.attack,
        SLOT_DODGE => &DODGE,
        _ if p.level < SKILL_UNLOCK_LEVELS[slot - 1] => return,
        _ => &kit.skills[slot - 1],
    };
    if p.resource < def.cost {
        return;
    }
    p.resource -= def.cost;
    p.cooldowns[slot] = def.cooldown;
    p.lock = def.lock;
    p.lock_move = def.lock_move;
    // Acting gives away a hidden player, and attacking gives up spawn protection.
    p.statuses.remove(StatusKind::Stealth);
    if slot != SLOT_DODGE {
        p.statuses.remove(StatusKind::Invulnerable);
    }
    // The dodge goes where the player is heading; everything else goes where they aim.
    let (mx, mz) = sanitize_dir(input.move_x, input.move_z);
    p.action_facing = if slot == SLOT_DODGE && (mx != 0.0 || mz != 0.0) { mx.atan2(mz) } else { p.facing };
    p.pending = Some(Pending { left: def.windup, effect: &def.effect });
    events.push(Event::Action { id, anim: def.anim });
}

fn job(p: &Player, id: EntityId, effect: &'static Effect) -> Job {
    let mult = if p.statuses.has(StatusKind::Enrage) { ENRAGE_FACTOR } else { 1.0 };
    Job { owner: id, effect, x: p.x, z: p.z, facing: p.action_facing, mult }
}

impl World {
    pub fn new(map: WorldMap) -> Self {
        Self {
            map,
            rng: Rng::new(0x5eed),
            next_id: 1,
            next_object_id: 1,
            tick: 0,
            players: BTreeMap::new(),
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
        // Spread spawns on a small ring so new players do not stack.
        let angle = id as f32 * 2.4;
        let mut statuses = Statuses::default();
        statuses.add(StatusKind::Invulnerable, SPAWN_PROTECTION_SECONDS);
        self.players.insert(
            id,
            Player {
                name: sanitize_name(name),
                appearance,
                x: angle.cos() * SPAWN_RADIUS,
                z: angle.sin() * SPAWN_RADIUS,
                facing: 0.0,
                moving: false,
                last_input_seq: 0,
                inputs: VecDeque::new(),
                input_credit: MAX_INPUTS_PER_TICK,
                idle_ticks: 0,
                level: STARTING_LEVEL,
                hp: kit(appearance.class).max_hp,
                resource: MAX_RESOURCE,
                cooldowns: [0.0; 5],
                lock: 0.0,
                lock_move: 1.0,
                action_facing: 0.0,
                statuses,
                dash: None,
                pending: None,
                dead_for: None,
            },
        );
        id
    }

    /// Removes a player and what they deployed. Their shots already in the air fly on.
    pub fn remove_player(&mut self, id: EntityId) -> bool {
        let events = &mut self.events;
        self.deployables.retain(|d| {
            if d.owner == id {
                events.push(Event::Undeployed { id: d.id });
            }
            d.owner != id
        });
        self.players.remove(&id).is_some()
    }

    pub fn queue_input(&mut self, id: EntityId, input: MoveInput) {
        if let Some(player) = self.players.get_mut(&id)
            && player.inputs.len() < MAX_QUEUED_INPUTS
        {
            player.inputs.push_back(input);
        }
    }

    /// Everything that happened since the last call, in order.
    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        let ids: Vec<EntityId> = self.players.keys().copied().collect();
        let mut jobs = Vec::new();
        for id in ids {
            self.step_player(id, &mut jobs);
        }
        // Everyone's due effects are collected before any is applied, so two players
        // striking on the same tick both land.
        for job in jobs {
            self.apply(job);
        }
        self.step_projectiles();
        self.step_deployables();
        self.respawn_due();
    }

    fn step_player(&mut self, id: EntityId, jobs: &mut Vec<Job>) {
        let World { map, players, events, .. } = self;
        let Some(p) = players.get_mut(&id) else { return };

        if let Some(left) = p.dead_for.as_mut() {
            *left -= TICK_DT;
            p.inputs.clear();
            p.moving = false;
            return;
        }

        for cooldown in &mut p.cooldowns {
            *cooldown = (*cooldown - TICK_DT).max(0.0);
        }
        p.lock = (p.lock - TICK_DT).max(0.0);
        p.hp = (p.hp + p.statuses.tick(TICK_DT)).min(p.max_hp());
        p.resource = (p.resource + RESOURCE_REGEN * TICK_DT).min(MAX_RESOURCE);

        p.input_credit = (p.input_credit + 1).min(MAX_INPUTS_PER_TICK);
        let mut applied = false;
        while p.input_credit > 0 {
            let Some(input) = p.inputs.pop_front() else { break };
            p.input_credit -= 1;
            applied = true;
            let aim_len = (input.aim_x * input.aim_x + input.aim_z * input.aim_z).sqrt();
            if aim_len.is_finite() && aim_len > 1e-4 && !p.statuses.has(StatusKind::Stun) && p.dash.is_none() {
                p.facing = input.aim_x.atan2(input.aim_z);
            }
            let speed = PLAYER_SPEED * p.speed_factor();
            let (x, z) = map.step(p.x, p.z, input.move_x, input.move_z, speed, TICK_DT);
            p.moving = x != p.x || z != p.z;
            p.x = x;
            p.z = z;
            p.last_input_seq = input.seq;
            start_action(p, id, &input, events);
        }
        if applied {
            p.idle_ticks = 0;
        } else {
            p.idle_ticks += 1;
            if p.idle_ticks >= IDLE_TICKS_BEFORE_STOP {
                p.moving = false;
            }
        }

        if let Some(dash) = p.dash.as_mut() {
            let (x, z) = map.step(p.x, p.z, dash.dir_x, dash.dir_z, dash.speed, TICK_DT);
            p.x = x;
            p.z = z;
            dash.left -= TICK_DT;
            if dash.left <= 1e-4 {
                let then = dash.then;
                p.dash = None;
                if let Some(effect) = then {
                    jobs.push(job(p, id, effect));
                }
            }
        }

        if let Some(pending) = p.pending.as_mut() {
            pending.left -= TICK_DT;
            if pending.left <= 1e-4 {
                let effect = pending.effect;
                p.pending = None;
                jobs.push(job(p, id, effect));
            }
        }
    }

    /// Living, damageable players other than `owner` that satisfy `reach`.
    fn targets(&self, owner: EntityId, reach: impl Fn(&Player) -> bool) -> Vec<EntityId> {
        self.players.iter().filter(|(id, p)| **id != owner && p.targetable() && reach(p)).map(|(&id, _)| id).collect()
    }

    fn apply(&mut self, job: Job) {
        let Job { owner, x, z, facing, mult, .. } = job;
        let (dir_x, dir_z) = direction(facing);
        match *job.effect {
            Effect::Arc { range, half_angle, damage, stun } => {
                for target in self.targets(owner, |p| in_arc(x, z, facing, range, half_angle, p.x, p.z, PLAYER_RADIUS)) {
                    self.damage(Some(owner), target, damage * mult);
                    if stun > 0.0 {
                        self.afflict(target, StatusKind::Stun, stun);
                    }
                }
            }
            Effect::Nova { radius, damage, slow } => {
                self.events.push(Event::Burst { x, z, radius });
                for target in self.targets(owner, |p| (p.x - x).hypot(p.z - z) <= radius + PLAYER_RADIUS) {
                    self.damage(Some(owner), target, damage * mult);
                    if let Some((factor, secs)) = slow {
                        self.afflict(target, StatusKind::Slow(factor), secs);
                    }
                }
            }
            Effect::Shots { count, spread, shot } => {
                for i in 0..count {
                    let offset = if count > 1 { -spread + 2.0 * spread * f32::from(i) / f32::from(count - 1) } else { 0.0 };
                    self.fire(owner, shot, x + dir_x * MUZZLE, z + dir_z * MUZZLE, facing + offset, mult);
                }
            }
            Effect::Dash { distance, duration, invulnerable, then } => {
                let Some(p) = self.players.get_mut(&owner) else { return };
                if !p.alive() || p.statuses.has(StatusKind::Root) {
                    return;
                }
                p.dash = Some(Dash { dir_x, dir_z, speed: distance / duration, left: duration, then });
                if invulnerable {
                    p.statuses.add(StatusKind::Invulnerable, duration + 0.1);
                }
            }
            Effect::Teleport { distance } => {
                let map = &self.map;
                let Some(p) = self.players.get_mut(&owner) else { return };
                if !p.alive() || p.statuses.has(StatusKind::Root) {
                    return;
                }
                // Walked in unit steps so walls stop a blink the way they stop a walk.
                let mut left = distance;
                while left > 0.0 {
                    let step = left.min(1.0);
                    (p.x, p.z) = map.step(p.x, p.z, dir_x, dir_z, step, 1.0);
                    left -= step;
                }
            }
            Effect::SelfStatus { kind, duration } => {
                if let Some(p) = self.players.get_mut(&owner)
                    && p.alive()
                {
                    p.statuses.add(kind, duration);
                }
            }
            Effect::Deploy { kind } => {
                if !self.players.get(&owner).is_some_and(Player::alive) {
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
        self.projectiles.push(Projectile { id, owner, shot, x, z, dir_x, dir_z, left: shot.range, mult, hit: Vec::new() });
        self.events.push(Event::Shot { id, kind: shot.kind, x, z, dir_x, dir_z, speed: shot.speed, range: shot.range });
    }

    /// Takes health from a target, honouring blocks, and handles the death that may follow.
    fn damage(&mut self, source: Option<EntityId>, target: EntityId, amount: f32) {
        let Some(p) = self.players.get_mut(&target) else { return };
        if !p.targetable() {
            return;
        }
        let amount = if p.statuses.has(StatusKind::Block) { amount * BLOCK_FACTOR } else { amount };
        let amount = amount.round().max(1.0).min(p.hp.ceil());
        p.hp = (p.hp - amount).max(0.0);
        self.events.push(Event::Damage { target, amount: amount as u16, x: p.x, z: p.z });
        if p.hp <= 0.0 {
            p.dead_for = Some(RESPAWN_SECONDS);
            p.statuses.clear();
            p.dash = None;
            p.pending = None;
            p.moving = false;
            p.inputs.clear();
            // A killer who has left the world gets no credit.
            let killer = source.filter(|s| *s != target && self.players.contains_key(s));
            self.events.push(Event::Died { id: target, killer });
        }
    }

    fn afflict(&mut self, target: EntityId, kind: StatusKind, secs: f32) {
        if let Some(p) = self.players.get_mut(&target)
            && p.targetable()
        {
            p.statuses.add(kind, secs);
        }
    }

    fn explode(&mut self, owner: EntityId, x: f32, z: f32, radius: f32, shot: Shot, mult: f32) {
        for target in self.targets(owner, |p| (p.x - x).hypot(p.z - z) <= radius + PLAYER_RADIUS) {
            self.damage(Some(owner), target, shot.damage * mult);
            if shot.root > 0.0 {
                self.afflict(target, StatusKind::Root, shot.root);
            }
        }
    }

    fn step_projectiles(&mut self) {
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
                .players
                .iter()
                .filter(|(id, p)| **id != owner && p.targetable() && !already.contains(id))
                .filter(|(_, p)| dist_to_segment(p.x, p.z, ax, az, bx, bz) <= shot.radius + PLAYER_RADIUS)
                .map(|(&id, p)| ((p.x - ax).hypot(p.z - az), id, p.x, p.z))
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

    fn step_deployables(&mut self) {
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
                        .players
                        .iter()
                        .filter(|(pid, p)| **pid != owner && p.targetable() && !p.statuses.has(StatusKind::Stealth))
                        .map(|(_, p)| ((p.x - x).hypot(p.z - z), p.x, p.z))
                        .filter(|(distance, _, _)| *distance <= TURRET_RANGE)
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((_, tx, tz)) = target {
                        self.fire(owner, TURRET_SHOT, x, z, (tx - x).atan2(tz - z), 1.0);
                        self.deployables[i].cooldown = TURRET_INTERVAL;
                    }
                }
                DeployableKind::Trap if !gone => {
                    let victim = self.targets(owner, |p| (p.x - x).hypot(p.z - z) <= TRAP_RADIUS + PLAYER_RADIUS).into_iter().next();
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

    /// A free spot away from every living player, or the village plaza if none is found.
    fn respawn_point(&mut self) -> (f32, f32) {
        for _ in 0..40 {
            let angle = self.rng.range(0.0, TAU);
            let distance = self.map.radius * 0.9 * self.rng.unit().sqrt();
            let (x, z) = (angle.cos() * distance, angle.sin() * distance);
            let crowded =
                self.players.values().any(|p| p.alive() && (p.x - x).hypot(p.z - z) < RESPAWN_CLEARANCE);
            if !crowded && !self.map.blocked(x, z, 1.5) && !self.map.in_creek(x, z) {
                return (x, z);
            }
        }
        let angle = self.rng.range(0.0, TAU);
        (angle.cos() * SPAWN_RADIUS, angle.sin() * SPAWN_RADIUS)
    }

    fn respawn_due(&mut self) {
        let due: Vec<EntityId> =
            self.players.iter().filter(|(_, p)| p.dead_for.is_some_and(|left| left <= 1e-4)).map(|(&id, _)| id).collect();
        for id in due {
            let (x, z) = self.respawn_point();
            let Some(p) = self.players.get_mut(&id) else { continue };
            p.x = x;
            p.z = z;
            p.hp = p.max_hp();
            p.resource = MAX_RESOURCE;
            p.cooldowns = [0.0; 5];
            p.lock = 0.0;
            p.dead_for = None;
            p.statuses.add(StatusKind::Invulnerable, SPAWN_PROTECTION_SECONDS);
            self.events.push(Event::Respawned { id });
        }
    }

    pub fn info(&self, id: EntityId) -> Option<EntityInfo> {
        self.players.get(&id).map(|p| EntityInfo {
            id,
            name: p.name.clone(),
            appearance: p.appearance,
            max_hp: p.max_hp() as u16,
        })
    }

    pub fn infos(&self) -> Vec<EntityInfo> {
        self.players.keys().filter_map(|&id| self.info(id)).collect()
    }

    /// Every player, hidden or not.
    pub fn states(&self) -> Vec<EntityState> {
        self.players.iter().map(|(&id, p)| p.state(id)).collect()
    }

    /// What `viewer` may see: everyone except other players in stealth.
    pub fn states_for(&self, viewer: EntityId) -> Vec<EntityState> {
        self.players
            .iter()
            .filter(|(id, p)| **id == viewer || !p.statuses.has(StatusKind::Stealth))
            .map(|(&id, p)| p.state(id))
            .collect()
    }

    pub fn self_state(&self, id: EntityId) -> Option<SelfState> {
        self.players.get(&id).map(|p| SelfState {
            resource: p.resource,
            cooldowns: p.cooldowns,
            speed_factor: p.speed_factor(),
        })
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
        self.players.get(&id).map(|p| p.last_input_seq)
    }

    // --- Test and tooling support -------------------------------------------------------

    /// Puts a player somewhere, facing a direction.
    pub fn place(&mut self, id: EntityId, x: f32, z: f32, facing: f32) {
        if let Some(p) = self.players.get_mut(&id) {
            (p.x, p.z, p.facing) = (x, z, facing);
        }
    }

    pub fn set_level(&mut self, id: EntityId, level: u32) {
        if let Some(p) = self.players.get_mut(&id) {
            p.level = level;
        }
    }

    /// Ends spawn protection now.
    pub fn end_protection(&mut self, id: EntityId) {
        if let Some(p) = self.players.get_mut(&id) {
            p.statuses.remove(StatusKind::Invulnerable);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::{PLAYER_SPEED, TICK_DT};

    fn look(class: ClassId) -> Appearance {
        Appearance { class, color_scheme: 0, show_headgear: true, show_back: true }
    }

    fn input(seq: u32, move_x: f32) -> MoveInput {
        MoveInput { seq, move_x, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::None }
    }

    fn still(seq: u32, aim_x: f32, aim_z: f32) -> MoveInput {
        MoveInput { seq, move_x: 0.0, move_z: 0.0, aim_x, aim_z, action: Action::None }
    }

    fn state(world: &World, id: EntityId) -> EntityState {
        world.states().into_iter().find(|s| s.id == id).unwrap()
    }

    #[test]
    fn players_get_distinct_ids_and_spawn_points() {
        let mut world = World::new(WorldMap::empty(100.0));
        let a = world.add_player("A", look(ClassId::Knight));
        let b = world.add_player("B", look(ClassId::Mage));
        assert_ne!(a, b);
        let (sa, sb) = (state(&world, a), state(&world, b));
        assert!((sa.x - sb.x).abs() + (sa.z - sb.z).abs() > 1.0);
    }

    #[test]
    fn input_moves_player_and_records_seq() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        let start = state(&world, id);
        world.queue_input(id, input(1, 1.0));
        world.tick();
        let after = state(&world, id);
        assert!((after.x - start.x - PLAYER_SPEED * TICK_DT).abs() < 1e-4);
        assert!(after.moving);
        assert_eq!(world.last_input_seq(id), Some(1));
        assert_eq!(world.tick_count(), 1);
    }

    #[test]
    fn facing_follows_aim() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        world.queue_input(id, still(1, 1.0, 0.0));
        world.tick();
        let s = state(&world, id);
        assert!((s.facing - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        assert!(!s.moving);
    }

    #[test]
    fn non_finite_aim_keeps_previous_facing() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        world.queue_input(id, input(1, 0.0));
        world.tick();
        let before = state(&world, id).facing;
        world.queue_input(id, still(2, f32::NAN, 0.0));
        world.tick();
        assert_eq!(state(&world, id).facing, before);
    }

    #[test]
    fn flooding_inputs_does_not_exceed_speed_cap() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        let start = state(&world, id);
        for seq in 1..=50 {
            world.queue_input(id, input(seq, 1.0));
        }
        world.tick();
        let after = state(&world, id);
        let max = MAX_INPUTS_PER_TICK as f32 * PLAYER_SPEED * TICK_DT;
        assert!(after.x - start.x <= max + 1e-4);
        // Only MAX_QUEUED_INPUTS were kept: 3 applied now, 7 left for later ticks.
        for _ in 0..10 {
            world.tick();
        }
        let total = state(&world, id).x - start.x;
        assert!((total - MAX_QUEUED_INPUTS as f32 * PLAYER_SPEED * TICK_DT).abs() < 1e-3);
    }

    #[test]
    fn sustained_flooding_averages_one_input_per_tick() {
        let mut world = World::new(WorldMap::empty(1000.0));
        let id = world.add_player("A", look(ClassId::Knight));
        let start = state(&world, id);
        let mut seq = 0;
        for _ in 0..100 {
            for _ in 0..5 {
                seq += 1;
                world.queue_input(id, input(seq, 1.0));
            }
            world.tick();
        }
        let moved = state(&world, id).x - start.x;
        let max = (100 + MAX_INPUTS_PER_TICK) as f32 * PLAYER_SPEED * TICK_DT;
        assert!(moved <= max + 1e-3, "moved {moved}, max {max}");
    }

    #[test]
    fn late_inputs_catch_up_after_an_empty_tick() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        for seq in 1..=3 {
            world.queue_input(id, input(seq, 1.0));
        }
        world.tick();
        world.tick(); // nothing arrived this tick
        let before = state(&world, id).x;
        world.queue_input(id, input(4, 1.0));
        world.queue_input(id, input(5, 1.0));
        world.tick();
        assert!((state(&world, id).x - before - 2.0 * PLAYER_SPEED * TICK_DT).abs() < 1e-4);
    }

    #[test]
    fn player_stops_running_when_inputs_stop_arriving() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        world.queue_input(id, input(1, 1.0));
        world.tick();
        world.tick();
        assert!(state(&world, id).moving, "one empty tick is network jitter");
        for _ in 0..IDLE_TICKS_BEFORE_STOP {
            world.tick();
        }
        assert!(!state(&world, id).moving);
    }

    #[test]
    fn removed_player_disappears_and_ignores_input() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        assert!(world.remove_player(id));
        assert!(!world.remove_player(id));
        world.queue_input(id, input(1, 1.0));
        world.tick();
        assert!(world.states().is_empty());
        assert_eq!(world.last_input_seq(id), None);
    }

    #[test]
    fn names_are_sanitised() {
        assert_eq!(sanitize_name("  Ada  "), "Ada");
        assert_eq!(sanitize_name(""), "Adventurer");
        assert_eq!(sanitize_name(" \t\n "), "Adventurer");
        assert_eq!(sanitize_name("A\u{0007}d\na"), "Ada");
        assert_eq!(sanitize_name("abcdefghijklmnopqrstuvwxyz"), "abcdefghijklmnop");
        assert_eq!(sanitize_name("ÅÄÖåäö"), "ÅÄÖåäö");
    }

    #[test]
    fn names_keep_only_visible_name_characters() {
        // Zero-width and direction-override characters would make look-alike or blank names.
        assert_eq!(clean_name("Hero\u{200B}"), "Hero");
        assert_eq!(clean_name("\u{200B}\u{200D}\u{2060}"), "");
        assert_eq!(clean_name("\u{202E}Hero"), "Hero");
        assert_eq!(clean_name("So\u{00AD}ft"), "Soft");
        assert_eq!(clean_name("<b>Hi</b>"), "bHib");
        assert_eq!(clean_name("Sir   Jean-Luc  O'Neil_2"), "Sir Jean-Luc O'N");
        assert_eq!(clean_name("  - Åsa -  "), "Åsa");
        assert_eq!(clean_name("--''__"), "");
        assert_eq!(clean_name("李小龙"), "李小龙");
    }

    #[test]
    fn name_keys_ignore_case() {
        assert_eq!(name_key("ÅSA Hero"), name_key("åsa hero"));
        assert_ne!(name_key("Hero"), name_key("Hera"));
    }

    #[test]
    fn info_reports_sanitised_name_look_and_health() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("  Bo ", look(ClassId::Druid));
        let expected = EntityInfo { id, name: "Bo".into(), appearance: look(ClassId::Druid), max_hp: 100 };
        assert_eq!(world.info(id), Some(expected));
        assert_eq!(world.infos().len(), 1);
        assert_eq!(state(&world, id).hp, 100);
    }
}
```

- [ ] **Step 3: Run tests**

Run: `cargo fmt && cargo test -p fightworld-game && cargo clippy -p fightworld-game --all-targets -- -D warnings`
Expected: all game tests pass, including the 25 in `tests/combat.rs`. If a combat test fails on a number, first check the test's arithmetic against `defs.rs`; change `defs.rs` only if the spec's intent (not the test) is violated, and never weaken an assertion about bounds, death or protection.

- [ ] **Step 4: Commit**

```bash
git add crates/game
git commit -m "Resolve attacks, skills, projectiles, deployables, death and respawn in the world"
```

---

### Task 4: Server — events, per-player snapshots and the kit

**Files:**
- Modify: `crates/server/src/game_loop.rs`, `crates/server/src/ws.rs`
- Test: `crates/server/tests/ws.rs`

**Interfaces:**
- Consumes: `World::{drain_events, states_for, self_state, deployed, kit_info}`, `MoveInput.action`.
- Produces: `Welcome` carries `max_resource` and the class's `kit`; each `Snapshot` carries `you` and only what the receiver may see; one `Events` message per tick that had events, sent to everyone through the reliable path; a joiner receives `Events` with the current deployables after `World`.

- [ ] **Step 1: Write the failing tests**

Add to `crates/server/tests/ws.rs`:

```rust
#[tokio::test]
async fn welcome_describes_the_kit() {
    let server = start().await;
    let cookie = dev_login(&server, "ada").await;
    save_character(&server, &cookie, &character("Ada", ClassId::Mage)).await;
    let mut ws = open(&server, Some(&cookie)).await.unwrap();
    match recv(&mut ws).await {
        Some(ServerMsg::Welcome { max_resource, kit, .. }) => {
            assert_eq!(max_resource, 100.0);
            let names: Vec<&str> = kit.iter().map(|s| s.name.as_str()).collect();
            assert_eq!(names, ["Arcane Bolt", "Fireball", "Frost Nova", "Blink", "Dodge"]);
        }
        other => panic!("expected Welcome, got {other:?}"),
    }
}

#[tokio::test]
async fn a_shot_hurts_another_player_and_everyone_hears_about_it() {
    let server = start().await;
    let (mut mage, mage_id, _) = join(&server, "Ada", ClassId::Mage).await;
    let (mut knight, knight_id, _) = join(&server, "Bob", ClassId::Knight).await;

    let (_, entities) = snapshot_where(&mut mage, |_, e| e.len() == 2).await;
    let (me, them) = (find(&entities, mage_id).clone(), find(&entities, knight_id).clone());
    assert_eq!(them.hp, 140);

    // Keep casting at the knight; the first bolts are absorbed by spawn protection.
    let mut seq = 0;
    let mut heard_damage = false;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(10);
    while !heard_damage {
        assert!(tokio::time::Instant::now() < deadline, "no damage within 10 seconds");
        seq += 1;
        let aim = ClientMsg::Input { seq, move_x: 0.0, move_z: 0.0, aim_x: them.x - me.x, aim_z: them.z - me.z, action: Action::Attack };
        send(&mut mage, &aim).await;
        match recv(&mut mage).await {
            Some(ServerMsg::Events { events }) => {
                heard_damage = events.iter().any(|e| matches!(e, Event::Damage { target, amount: 15, .. } if *target == knight_id));
            }
            Some(ServerMsg::Snapshot { you, .. }) => assert!(you.resource > 0.0),
            _ => {}
        }
    }
    // The victim sees its own health drop and hears the same event.
    let (_, seen) = snapshot_where(&mut knight, |_, e| find(e, knight_id).hp < 140).await;
    assert_eq!(find(&seen, knight_id).hp % 15, 140 % 15);
}
```

and import `Action` and `Event` from `fightworld_protocol` (`EntityState` must derive `Clone`, which it does).

Run: `cargo test -p fightworld-server --test ws`
Expected: the two new tests fail (`kit` is empty; no `Events` ever arrive).

- [ ] **Step 2: Implement**

In `crates/server/src/ws.rs`, pass the action through:

```rust
            ClientMsg::Input { seq, move_x, move_z, aim_x, aim_z, action } => {
                let input = MoveInput { seq, move_x, move_z, aim_x, aim_z, action };
```

In `crates/server/src/game_loop.rs`:

1. Import `fightworld_game::combat::defs::MAX_RESOURCE` and drop the `SelfState` import.
2. In the tick branch of `spawn_game`, after `world.tick();`:

```rust
                    world.tick();
                    let events = world.drain_events();
                    if !events.is_empty() {
                        broadcast(&mut world, &mut clients, &ServerMsg::Events { events });
                    }
                    send_snapshots(&mut world, &mut clients);
```

3. In `Command::Join`, build the welcome from the character's class and tell the joiner what is already deployed:

```rust
            let welcome = ServerMsg::Welcome {
                your_id: id,
                tick_rate: TICK_RATE,
                player_speed: PLAYER_SPEED,
                max_resource: MAX_RESOURCE,
                kit: World::kit_info(character.appearance.class),
            };
            let _ = out.try_send(encode(&welcome));
            let _ = out.try_send(world_msg.to_vec());
            let deployed = world.deployed();
            if !deployed.is_empty() {
                let _ = out.try_send(encode(&ServerMsg::Events { events: deployed }));
            }
```

4. In `send_snapshots`, remove the shared `entities` vector and build each client's own view:

```rust
            SnapshotAction::Send => {
                client.starved_ticks = 0;
                let Some(you) = world.self_state(id) else { continue };
                let msg = ServerMsg::Snapshot {
                    tick,
                    last_input_seq: world.last_input_seq(id).unwrap_or(0),
                    you,
                    entities: world.states_for(id),
                };
```

5. `remove` already broadcasts `Despawned`; `World::remove_player` now queues `Undeployed` events, which go out with the next tick's `Events`.

- [ ] **Step 3: Run tests**

Run: `cargo fmt && cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`
Expected: all pass; ws has 14 tests. The combat test takes about 4 seconds (spawn protection).

- [ ] **Step 4: Commit**

```bash
git add crates/server
git commit -m "Send combat events, per-player snapshots and the class kit"
```

---

### Task 5: Client — prediction under statuses, and action input

**Files:**
- Modify: `client/src/game/prediction.ts`, `client/src/game/prediction.test.ts`, `client/src/game/input.ts`
- Create: `client/src/game/actionQueue.ts`
- Test: `client/src/game/actionQueue.test.ts`

**Interfaces:**
- Produces:
  - `Predictor.speedFactor: number` (default 1), applied to local steps and replays; `Predictor.decay(dt)`; `renderPos(alpha)` now includes a smoothing offset: a server correction no longer pops, it eases in over about 0.15 s, and a correction of 6 units or more (teleport, respawn) snaps.
  - `class ActionQueue { press(action: Action): void; holdAttack(held: boolean): void; take(): Action }` — a pressed action waits for the next input step; while attack is held and nothing else is waiting, `take()` returns `"Attack"`.
  - `Input.takeAction(): Action`

- [ ] **Step 1: Write the failing tests**

File: `client/src/game/actionQueue.test.ts`

```ts
import { describe, expect, it } from "vitest";
import { ActionQueue } from "./actionQueue";

describe("ActionQueue", () => {
  it("is empty by default", () => {
    expect(new ActionQueue().take()).toBe("None");
  });

  it("delivers a press exactly once", () => {
    const q = new ActionQueue();
    q.press("Skill2");
    expect(q.take()).toBe("Skill2");
    expect(q.take()).toBe("None");
  });

  it("repeats the attack while it is held", () => {
    const q = new ActionQueue();
    q.holdAttack(true);
    expect(q.take()).toBe("Attack");
    expect(q.take()).toBe("Attack");
    q.holdAttack(false);
    expect(q.take()).toBe("None");
  });

  it("a click shorter than one input step still attacks once", () => {
    const q = new ActionQueue();
    q.holdAttack(true);
    q.holdAttack(false);
    expect(q.take()).toBe("Attack");
    expect(q.take()).toBe("None");
  });

  it("lets a skill pressed during a held attack go first", () => {
    const q = new ActionQueue();
    q.holdAttack(true);
    q.press("Dodge");
    expect(q.take()).toBe("Dodge");
    expect(q.take()).toBe("Attack");
  });

  it("keeps only the latest press", () => {
    const q = new ActionQueue();
    q.press("Skill1");
    q.press("Skill3");
    expect(q.take()).toBe("Skill3");
  });
});
```

Add to `client/src/game/prediction.test.ts`, inside `describe("Predictor", …)`:

```ts
  it("moves at the server's speed factor", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.speedFactor = 0.5;
    p.applyLocal(1, 0);
    expect(p.pos.x).toBeCloseTo(0.175);
    p.speedFactor = 0;
    p.applyLocal(1, 0);
    expect(p.pos.x).toBeCloseTo(0.175);
  });

  it("eases a small server correction in instead of popping", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0);
    const shown = p.renderPos(1).x;
    p.reconcile({ x: 1.35, z: 0 }, 1);
    expect(p.pos.x).toBeCloseTo(1.35);
    expect(p.renderPos(1).x).toBeCloseTo(shown);
    p.decay(0.05);
    const easing = p.renderPos(1).x;
    expect(easing).toBeGreaterThan(shown);
    expect(easing).toBeLessThan(1.35);
    p.decay(2);
    expect(p.renderPos(1).x).toBeCloseTo(1.35, 3);
  });

  it("snaps to a large correction such as a respawn", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0);
    p.reconcile({ x: 60, z: -40 }, 1);
    expect(p.renderPos(1)).toEqual({ x: 60, z: -40 });
    expect(p.renderPos(0)).toEqual({ x: 60, z: -40 });
  });

  it("does not drift when the server agrees", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0);
    p.reconcile({ x: 0.35, z: 0 }, 1);
    expect(p.renderPos(1).x).toBeCloseTo(0.35);
    expect(p.renderPos(0).x).toBeCloseTo(0);
  });
```

Run: `npm --prefix client test`
Expected: FAIL — `./actionQueue` missing; `speedFactor`, `decay` missing.

- [ ] **Step 2: Implement**

File: `client/src/game/actionQueue.ts`

```ts
import type { Action } from "../protocol/Action";

/** Turns key and mouse presses into at most one action per input step. */
export class ActionQueue {
  private pressed: Action = "None";
  private attackHeld = false;

  /** A skill or dodge key went down. */
  press(action: Action): void {
    this.pressed = action;
  }

  /** The attack button went down or up. A click always attacks at least once. */
  holdAttack(held: boolean): void {
    this.attackHeld = held;
    if (held && this.pressed === "None") this.pressed = "Attack";
  }

  /** The action for this input step. */
  take(): Action {
    const action = this.pressed !== "None" ? this.pressed : this.attackHeld ? "Attack" : "None";
    this.pressed = "None";
    return action;
  }
}
```

In `client/src/game/prediction.ts`, replace the `Predictor` class with

```ts
/** Corrections at least this large are teleports: show them at once. */
const SNAP_DISTANCE = 6;
/** How quickly a small correction is eased in, per second. */
const EASE_RATE = 14;

export class Predictor {
  pos: Vec2;
  /** The server's movement speed multiplier for this player (statuses, dashes, death). */
  speedFactor = 1;
  private prev: Vec2;
  /** What is shown minus what is true; shrinks to zero so corrections do not pop. */
  private offset: Vec2 = { x: 0, z: 0 };
  private pending: PendingInput[] = [];
  private seq = 0;
  private env: MoveEnv;
  private speed: number;
  private dt: number;

  constructor(env: MoveEnv, speed: number, dt: number, start: Vec2) {
    this.env = env;
    this.speed = speed;
    this.dt = dt;
    this.pos = start;
    this.prev = start;
  }

  private step(pos: Vec2, moveX: number, moveZ: number): Vec2 {
    return stepPosition(this.env, pos, moveX, moveZ, this.speed * this.speedFactor, this.dt);
  }

  /** Applies one fixed step locally and returns its sequence number. */
  applyLocal(moveX: number, moveZ: number): number {
    this.seq += 1;
    this.pending.push({ seq: this.seq, moveX, moveZ });
    this.prev = this.pos;
    this.pos = this.step(this.pos, moveX, moveZ);
    return this.seq;
  }

  /** Rebases on the server position and replays inputs it has not processed yet. */
  reconcile(serverPos: Vec2, lastSeq: number): void {
    this.pending = this.pending.filter((p) => p.seq > lastSeq);
    let pos = serverPos;
    for (const p of this.pending) pos = this.step(pos, p.moveX, p.moveZ);
    const dx = pos.x - this.pos.x;
    const dz = pos.z - this.pos.z;
    if (Math.hypot(dx, dz) >= SNAP_DISTANCE) {
      this.prev = pos;
      this.offset = { x: 0, z: 0 };
    } else {
      // Shift the interpolation start with the correction and carry the difference as an
      // offset, so the picture stays where it was and eases toward the truth.
      this.prev = { x: this.prev.x + dx, z: this.prev.z + dz };
      this.offset = { x: this.offset.x - dx, z: this.offset.z - dz };
    }
    this.pos = pos;
  }

  /** Call once per frame. */
  decay(dt: number): void {
    const keep = Math.exp(-EASE_RATE * dt);
    this.offset = { x: this.offset.x * keep, z: this.offset.z * keep };
  }

  renderPos(alpha: number): Vec2 {
    return {
      x: this.prev.x + (this.pos.x - this.prev.x) * alpha + this.offset.x,
      z: this.prev.z + (this.pos.z - this.prev.z) * alpha + this.offset.z,
    };
  }
}
```

In `client/src/game/input.ts`:
- import `ActionQueue` and `type { Action }`;
- add the field `private actions = new ActionQueue();`
- in the constructor, add (all with `{ signal }`):

```ts
    window.addEventListener(
      "keydown",
      (e) => {
        if (e.repeat) return;
        if (e.code === "KeyQ") this.actions.press("Skill2");
        else if (e.code === "KeyE") this.actions.press("Skill3");
        else if (e.code === "Space") {
          e.preventDefault();
          this.actions.press("Dodge");
        }
      },
      { signal },
    );
    canvas.addEventListener(
      "mousedown",
      (e) => {
        if (e.button === 0) this.actions.holdAttack(true);
        else if (e.button === 2) this.actions.press("Skill1");
      },
      { signal },
    );
    window.addEventListener("mouseup", (e) => e.button === 0 && this.actions.holdAttack(false), { signal });
    canvas.addEventListener("contextmenu", (e) => e.preventDefault(), { signal });
```

- make the existing `blur` listener also call `this.actions.holdAttack(false)`;
- add the method

```ts
  /** The action for this input step: a pressed skill or dodge, or the held attack. */
  takeAction(): Action {
    return this.actions.take();
  }
```

- [ ] **Step 3: Run tests**

Run: `npm --prefix client test`
Expected: all pass (6 new ActionQueue tests, 4 new Predictor tests).

- [ ] **Step 4: Commit**

```bash
git add client/src
git commit -m "Predict movement under statuses, ease corrections, and queue action input"
```

---

### Task 6: Client — animations, weapons, effects and the combat HUD

**Files:**
- Create: `client/src/render/loadout.ts`, `client/src/render/effects.ts`, `client/src/ui/hud.ts`, `client/src/ui/overlay.ts`
- Modify: `tools/import-assets/import.mjs`, `client/src/assets/load.ts`, `client/src/render/entityView.ts`, `client/src/render/characters.ts`, `client/src/render/scene.ts`, `client/src/game/game.ts`, `client/index.html`, `client/src/style.css`
- Generated: `client/public/assets/animations/Rig_Medium_{CombatMelee,CombatRanged,MovementAdvanced}.glb`, `client/public/assets/models/adventurers/*`, `client/public/assets/manifest.json`

**Interfaces:**
- Consumes: Tasks 1, 4 and 5; `PropLibrary`.
- Produces:
  - `EntityView` gains `playAction(anim: Anim): void` and `setDead(dead: boolean): void`.
  - `LOADOUT: Record<ClassId, { right?: string; left?: string }>` (model names in the manifest).
  - `loadCharacterFactory(manifest, loader, props: PropLibrary)`.
  - `class Effects { constructor(scene, heightAt, props); handle(event: Event): void; update(dt: number): void }`.
  - `createHud(root, kit: SkillInfo[], maxResource): Hud` with `update(hp, maxHp, you: SelfState)`, `setDead(dead)`, `dispose()`.
  - `class Overlay { constructor(root); plate(id, name): void; remove(id): void; place(id, screen, hpFraction): void; damage(amount, screen): void; dispose(): void }`.
  - `GameScene.toScreen(x, y, z): { x: number; y: number; visible: boolean }` (CSS pixels).

This task is rendering and DOM glue; its logic is tested in Tasks 3–5. It is verified by type-check, build and the browser.

- [ ] **Step 1: Import animations and weapon models**

In `tools/import-assets/import.mjs`:
- extend `ANIMATIONS` to `["Rig_Medium_General", "Rig_Medium_MovementBasic", "Rig_Medium_MovementAdvanced", "Rig_Medium_CombatMelee", "Rig_Medium_CombatRanged"]`;
- add to `MODEL_SOURCES`:

```js
  {
    pack: "adventurers",
    dir: "KayKit Adventurers 2.0/Assets/gltf",
    names: [
      "sword_1handed",
      "shield_round",
      "axe_1handed",
      "dagger",
      "bow_withString",
      "shotgun",
      "staff",
      "spellbook_open",
      "druid_staff",
      "turret_base",
    ],
  },
```

Run: `node tools/import-assets/import.mjs`
Expected: no "Missing" list; `client/public/assets/models/adventurers/` holds the ten models with their class textures.

- [ ] **Step 2: Views — actions, death and weapons**

File: `client/src/render/loadout.ts`

```ts
import type { ClassId } from "../protocol/ClassId";

/** The models each class holds, by manifest name. Equipment replaces this in a later plan. */
export const LOADOUT: Record<ClassId, { right?: string; left?: string }> = {
  Knight: { right: "sword_1handed", left: "shield_round" },
  Barbarian: { right: "axe_1handed", left: "axe_1handed" },
  Rogue: { right: "dagger" },
  Ranger: { left: "bow_withString" },
  Engineer: { right: "shotgun" },
  Mage: { right: "staff", left: "spellbook_open" },
  Druid: { right: "druid_staff" },
};
```

File: `client/src/render/entityView.ts`

```ts
import type * as THREE from "three";
import type { Anim } from "../protocol/Anim";
import type { Appearance } from "../protocol/Appearance";

export interface EntityView {
  object: THREE.Object3D;
  setMoving(moving: boolean): void;
  /** Plays a one-off action animation over the idle or run. */
  playAction(anim: Anim): void;
  /** Falls down, or gets back up. */
  setDead(dead: boolean): void;
  update(dt: number): void;
}

export type ViewFactory = (appearance: Appearance) => EntityView;
```

File: `client/src/render/characters.ts`

```ts
import * as THREE from "three";
import type { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { clone as cloneSkinned } from "three/addons/utils/SkeletonUtils.js";
import type { Manifest } from "../assets/manifest";
import type { Anim } from "../protocol/Anim";
import type { ClassId } from "../protocol/ClassId";
import { partVisible } from "./appearance";
import type { EntityView, ViewFactory } from "./entityView";
import { LOADOUT } from "./loadout";
import type { PropLibrary } from "./props";

const IDLE = "Idle_A";
const RUN = "Running_A";
const DEATH = "Death_A";
const FADE = 0.15;
const QUICK_FADE = 0.06;
/** Action clips are sped up so none outlasts the server's lock by much. */
const MAX_ACTION_SECONDS = 0.7;

const ACTION_CLIPS: Record<Anim, string> = {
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

// GLTFLoader strips the dot from the KayKit bone names "handslot.r" / "handslot.l".
const HAND_BONES = { right: "handslotr", left: "handslotl" } as const;

class CharacterView implements EntityView {
  object: THREE.Object3D;
  private mixer: THREE.AnimationMixer;
  private clips: Map<string, THREE.AnimationClip>;
  private idle: THREE.AnimationAction;
  private run: THREE.AnimationAction;
  /** The looping animation wanted right now: idle or run. */
  private base: THREE.AnimationAction;
  /** The action or death animation playing over the base, if any. */
  private overlay: THREE.AnimationAction | null = null;
  private moving = false;
  private dead = false;

  constructor(model: THREE.Object3D, clips: Map<string, THREE.AnimationClip>) {
    this.object = new THREE.Group();
    this.object.add(model);
    this.clips = clips;
    this.mixer = new THREE.AnimationMixer(model);
    this.idle = this.mixer.clipAction(clips.get(IDLE)!);
    this.run = this.mixer.clipAction(clips.get(RUN)!);
    this.base = this.idle;
    this.idle.play();
    this.mixer.addEventListener("finished", (e) => {
      if (e.action !== this.overlay || this.dead) return;
      this.overlay.fadeOut(FADE);
      this.base.reset().fadeIn(FADE).play();
      this.overlay = null;
    });
  }

  setMoving(moving: boolean): void {
    if (moving === this.moving) return;
    this.moving = moving;
    const next = moving ? this.run : this.idle;
    if (!this.overlay) {
      this.base.fadeOut(FADE);
      next.reset().fadeIn(FADE).play();
    }
    this.base = next;
  }

  private overlayWith(name: string, fade: number, seconds: number | null): void {
    const clip = this.clips.get(name);
    if (!clip) return;
    const action = this.mixer.clipAction(clip);
    action.setLoop(THREE.LoopOnce, 1);
    action.clampWhenFinished = true;
    action.timeScale = seconds === null ? 1 : Math.max(1, clip.duration / seconds);
    (this.overlay ?? this.base).fadeOut(fade);
    action.reset().fadeIn(fade).play();
    this.overlay = action;
  }

  playAction(anim: Anim): void {
    if (this.dead) return;
    this.overlayWith(ACTION_CLIPS[anim], QUICK_FADE, MAX_ACTION_SECONDS);
  }

  setDead(dead: boolean): void {
    if (dead === this.dead) return;
    this.dead = dead;
    if (dead) {
      this.overlayWith(DEATH, FADE, null);
    } else {
      this.overlay?.fadeOut(FADE);
      this.overlay = null;
      this.base.reset().fadeIn(FADE).play();
    }
  }

  update(dt: number): void {
    this.mixer.update(dt);
  }
}

/** Loads every class model, its colour schemes and the shared Rig_Medium clips once, then clones per entity. */
export async function loadCharacterFactory(manifest: Manifest, loader: GLTFLoader, props: PropLibrary): Promise<ViewFactory> {
  const clips = new Map<string, THREE.AnimationClip>();
  const classes = Object.keys(manifest.characters) as ClassId[];
  const textureLoader = new THREE.TextureLoader();
  const [animFiles, models, textures] = await Promise.all([
    Promise.all(manifest.animations.map((path) => loader.loadAsync(`/assets/${path}`))),
    Promise.all(classes.map((cls) => loader.loadAsync(`/assets/${manifest.characters[cls]}`))),
    Promise.all(
      classes.map((cls) =>
        Promise.all((manifest.character_textures[cls] ?? []).map((path) => textureLoader.loadAsync(`/assets/${path}`))),
      ),
    ),
  ]);
  for (const file of animFiles) {
    for (const clip of file.animations) clips.set(clip.name, clip);
  }
  for (const name of [IDLE, RUN, DEATH, ...Object.values(ACTION_CLIPS)]) {
    if (!clips.has(name)) throw new Error(`Animation clip ${name} not found in imported assets`);
  }

  const templates = new Map<ClassId, THREE.Object3D>();
  const schemes = new Map<ClassId, THREE.Texture[]>();
  classes.forEach((cls, i) => {
    templates.set(cls, models[i].scene);
    for (const texture of textures[i]) {
      // Match how GLTFLoader sets up the texture inside the model.
      texture.flipY = false;
      texture.colorSpace = THREE.SRGBColorSpace;
    }
    schemes.set(cls, textures[i]);
  });

  // One recoloured material per (original material, scheme), shared by every character using it.
  const recoloured = new Map<string, THREE.Material>();

  return (appearance) => {
    const model = cloneSkinned(templates.get(appearance.class)!);
    const texture = schemes.get(appearance.class)?.[appearance.color_scheme - 1];
    model.traverse((node) => {
      if (!(node instanceof THREE.Mesh)) return;
      node.visible = partVisible(node.name, appearance);
      if (!texture) return;
      const base = node.material as THREE.MeshStandardMaterial;
      const key = `${base.uuid}:${appearance.color_scheme}`;
      let material = recoloured.get(key);
      if (!material) {
        const copy = base.clone();
        copy.map = texture;
        material = copy;
        recoloured.set(key, material);
      }
      node.material = material;
    });
    // Weapons hang on the hand bones and follow every animation.
    const held = LOADOUT[appearance.class];
    for (const hand of ["right", "left"] as const) {
      const weapon = held[hand] ? props.get(held[hand]) : undefined;
      const bone = model.getObjectByName(HAND_BONES[hand]);
      if (weapon && bone) bone.add(weapon.clone());
    }
    return new CharacterView(model, clips);
  };
}
```

In `client/src/assets/load.ts`, load the props first and hand them to the character factory:

```ts
  const props = await loadProps(manifest.models, loader);
  const characters = await loadCharacterFactory(manifest, loader, props);
  return { characters, props };
```

- [ ] **Step 3: Effects**

File: `client/src/render/effects.ts`

```ts
import * as THREE from "three";
import type { Event } from "../protocol/Event";
import type { ProjectileKind } from "../protocol/ProjectileKind";
import type { PropLibrary } from "./props";

/** Height above the ground at which shots fly. */
const SHOT_HEIGHT = 1.3;
const BURST_SECONDS = 0.35;

interface Look {
  color: number;
  /** Width, height, length. */
  size: [number, number, number];
  glow?: boolean;
}

const LOOKS: Record<ProjectileKind, Look> = {
  Arrow: { color: 0x8a5a2b, size: [0.08, 0.08, 1.1] },
  Pellet: { color: 0x444444, size: [0.14, 0.14, 0.14] },
  Bolt: { color: 0x9b6bff, size: [0.35, 0.35, 0.6], glow: true },
  Fireball: { color: 0xff7a1a, size: [0.7, 0.7, 0.7], glow: true },
  Thorn: { color: 0x4f9a3a, size: [0.12, 0.12, 0.7] },
  Knife: { color: 0xcfd6dd, size: [0.06, 0.2, 0.5] },
  Bomb: { color: 0x2b2b2b, size: [0.5, 0.5, 0.5] },
  Roots: { color: 0x7a5230, size: [0.45, 0.45, 0.45] },
  TurretShot: { color: 0xffd166, size: [0.16, 0.16, 0.5], glow: true },
};

interface Flying {
  mesh: THREE.Mesh;
  x: number;
  z: number;
  dirX: number;
  dirZ: number;
  speed: number;
  left: number;
}

interface Ring {
  mesh: THREE.Mesh;
  age: number;
  radius: number;
}

/** Projectiles, bursts and deployables: everything combat adds to the scene besides characters. */
export class Effects {
  private scene: THREE.Scene;
  private heightAt: (x: number, z: number) => number;
  private props: PropLibrary;
  private shots = new Map<number, Flying>();
  private rings: Ring[] = [];
  private deployed = new Map<number, THREE.Object3D>();
  private box = new THREE.BoxGeometry(1, 1, 1);
  private ring = new THREE.RingGeometry(0.82, 1, 40).rotateX(-Math.PI / 2);

  constructor(scene: THREE.Scene, heightAt: (x: number, z: number) => number, props: PropLibrary) {
    this.scene = scene;
    this.heightAt = heightAt;
    this.props = props;
  }

  handle(event: Event): void {
    switch (event.type) {
      case "Shot": {
        const look = LOOKS[event.kind];
        const material = look.glow
          ? new THREE.MeshBasicMaterial({ color: look.color })
          : new THREE.MeshLambertMaterial({ color: look.color });
        const mesh = new THREE.Mesh(this.box, material);
        mesh.scale.set(...look.size);
        mesh.rotation.y = Math.atan2(event.dir_x, event.dir_z);
        this.scene.add(mesh);
        const shot = { mesh, x: event.x, z: event.z, dirX: event.dir_x, dirZ: event.dir_z, speed: event.speed, left: event.range };
        this.shots.set(event.id, shot);
        this.position(shot);
        break;
      }
      case "ShotEnded": {
        const shot = this.shots.get(event.id);
        if (shot) this.scene.remove(shot.mesh);
        this.shots.delete(event.id);
        if (event.burst > 0) this.burst(event.x, event.z, event.burst);
        break;
      }
      case "Burst":
        this.burst(event.x, event.z, event.radius);
        break;
      case "Deployed": {
        const object = event.kind === "Turret" ? this.turret() : this.trap();
        object.position.set(event.x, this.heightAt(event.x, event.z), event.z);
        this.scene.add(object);
        this.deployed.set(event.id, object);
        break;
      }
      case "Undeployed": {
        const object = this.deployed.get(event.id);
        if (object) this.scene.remove(object);
        this.deployed.delete(event.id);
        break;
      }
    }
  }

  private turret(): THREE.Object3D {
    const model = this.props.get("turret_base");
    if (model) return model.clone();
    return new THREE.Mesh(new THREE.CylinderGeometry(0.5, 0.7, 1.2, 8), new THREE.MeshLambertMaterial({ color: 0x8a8f98 }));
  }

  private trap(): THREE.Object3D {
    const mesh = new THREE.Mesh(
      new THREE.CylinderGeometry(0.9, 0.9, 0.12, 16),
      new THREE.MeshLambertMaterial({ color: 0x6b4a2b }),
    );
    mesh.position.y = 0.06;
    const group = new THREE.Group();
    group.add(mesh);
    return group;
  }

  private burst(x: number, z: number, radius: number): void {
    const material = new THREE.MeshBasicMaterial({ color: 0xfff2b0, transparent: true, depthWrite: false });
    const mesh = new THREE.Mesh(this.ring, material);
    mesh.position.set(x, this.heightAt(x, z) + 0.25, z);
    this.scene.add(mesh);
    this.rings.push({ mesh, age: 0, radius });
  }

  private position(shot: Flying): void {
    shot.mesh.position.set(shot.x, this.heightAt(shot.x, shot.z) + SHOT_HEIGHT, shot.z);
  }

  update(dt: number): void {
    for (const [id, shot] of this.shots) {
      const step = Math.min(shot.speed * dt, shot.left);
      shot.x += shot.dirX * step;
      shot.z += shot.dirZ * step;
      shot.left -= step;
      this.position(shot);
      // The server ends every shot; this only covers an end we never heard about.
      if (shot.left <= 0) {
        this.scene.remove(shot.mesh);
        this.shots.delete(id);
      }
    }
    this.rings = this.rings.filter((ring) => {
      ring.age += dt;
      const t = Math.min(1, ring.age / BURST_SECONDS);
      ring.mesh.scale.setScalar(ring.radius * (0.3 + 0.7 * t));
      (ring.mesh.material as THREE.MeshBasicMaterial).opacity = 1 - t;
      if (t < 1) return true;
      this.scene.remove(ring.mesh);
      return false;
    });
  }
}
```

In `client/src/render/scene.ts`, add `toScreen(x: number, y: number, z: number): { x: number; y: number; visible: boolean };` to `GameScene`, a scratch vector `const projected = new THREE.Vector3();`, and the implementation

```ts
    toScreen: (x, y, z) => {
      projected.set(x, y, z).project(camera);
      return {
        x: ((projected.x + 1) / 2) * window.innerWidth,
        y: ((1 - projected.y) / 2) * window.innerHeight,
        visible: projected.z < 1 && Math.abs(projected.x) < 1.2 && Math.abs(projected.y) < 1.2,
      };
    },
```

- [ ] **Step 4: HUD and overlay**

File: `client/src/ui/hud.ts`

```ts
import type { SelfState } from "../protocol/SelfState";
import type { SkillInfo } from "../protocol/SkillInfo";

const KEYS = ["LMB", "RMB", "Q", "E", "Space"];

export interface Hud {
  update(hp: number, maxHp: number, you: SelfState): void;
  setDead(dead: boolean): void;
  dispose(): void;
}

function element(tag: string, className: string, parent: HTMLElement, text = ""): HTMLElement {
  const el = document.createElement(tag);
  el.className = className;
  el.textContent = text;
  parent.append(el);
  return el;
}

/** Health and resource bars and the skill bar, at the bottom of the screen. */
export function createHud(root: HTMLElement, kit: SkillInfo[], maxResource: number): Hud {
  const panel = element("div", "hud-panel", root);
  const bars = element("div", "hud-bars", panel);
  const health = element("i", "", element("div", "hud-bar health", bars));
  const healthText = element("span", "", health.parentElement!);
  const resource = element("i", "", element("div", "hud-bar resource", bars));
  const skills = element("div", "hud-skills", panel);
  const slots = kit.map((skill, i) => {
    const slot = element("div", "hud-skill", skills);
    slot.title = skill.cost > 0 ? `${skill.name} (${skill.cost})` : skill.name;
    const shade = element("i", "", slot);
    element("b", "", slot, KEYS[i] ?? "");
    element("span", "", slot, skill.name);
    return { slot, shade, skill };
  });
  const died = element("div", "hud-died", root, "You died. Respawning…");
  died.hidden = true;

  return {
    update: (hp, maxHp, you) => {
      health.style.width = `${(hp / Math.max(1, maxHp)) * 100}%`;
      healthText.textContent = `${hp} / ${maxHp}`;
      resource.style.width = `${(you.resource / maxResource) * 100}%`;
      slots.forEach(({ slot, shade, skill }, i) => {
        const left = you.cooldowns[i] ?? 0;
        shade.style.height = `${Math.min(1, left / Math.max(0.01, skill.cooldown)) * 100}%`;
        slot.classList.toggle("unaffordable", you.resource < skill.cost);
      });
    },
    setDead: (dead) => {
      died.hidden = !dead;
    },
    dispose: () => {
      panel.remove();
      died.remove();
    },
  };
}
```

File: `client/src/ui/overlay.ts`

```ts
export interface ScreenPoint {
  x: number;
  y: number;
  visible: boolean;
}

interface Plate {
  root: HTMLElement;
  fill: HTMLElement;
}

/** Things drawn over the 3D view at world positions: nameplates and damage numbers. */
export class Overlay {
  private layer: HTMLElement;
  private plates = new Map<number, Plate>();

  constructor(root: HTMLElement) {
    this.layer = document.createElement("div");
    this.layer.className = "overlay";
    root.append(this.layer);
  }

  plate(id: number, name: string): void {
    const root = document.createElement("div");
    root.className = "plate";
    const label = document.createElement("span");
    label.textContent = name;
    const bar = document.createElement("div");
    const fill = document.createElement("i");
    bar.append(fill);
    root.append(label, bar);
    this.layer.append(root);
    this.plates.set(id, { root, fill });
  }

  remove(id: number): void {
    this.plates.get(id)?.root.remove();
    this.plates.delete(id);
  }

  place(id: number, at: ScreenPoint, hpFraction: number): void {
    const plate = this.plates.get(id);
    if (!plate) return;
    plate.root.hidden = !at.visible;
    plate.root.style.transform = `translate(${at.x}px, ${at.y}px) translate(-50%, -100%)`;
    plate.fill.style.width = `${Math.max(0, Math.min(1, hpFraction)) * 100}%`;
  }

  damage(amount: number, at: ScreenPoint): void {
    if (!at.visible) return;
    const number = document.createElement("span");
    number.className = "damage";
    number.textContent = String(amount);
    number.style.left = `${at.x}px`;
    number.style.top = `${at.y}px`;
    number.addEventListener("animationend", () => number.remove());
    this.layer.append(number);
  }

  dispose(): void {
    this.layer.remove();
  }
}
```

In `client/index.html`, add `<div id="hud"></div>` right after the `<canvas id="game">` line.

Append to `client/src/style.css`:

```css
#hud { position: fixed; inset: 0; pointer-events: none; user-select: none; }
.overlay { position: absolute; inset: 0; overflow: hidden; }
.plate { position: absolute; top: 0; left: 0; text-align: center; white-space: nowrap; }
.plate span { font-size: 13px; font-weight: 700; color: #fff; text-shadow: 0 1px 2px #000, 0 0 3px #000; }
.plate div { width: 64px; height: 6px; margin: 2px auto 0; background: #3b1d1d; border: 1px solid #1c0e0e; border-radius: 4px; overflow: hidden; }
.plate i { display: block; height: 100%; background: #6bbf59; }
.damage {
  position: absolute; transform: translate(-50%, -50%); font-weight: 800; font-size: 18px; color: #ffe08a;
  text-shadow: 0 1px 2px #000, 0 0 3px #000; animation: damage-rise 0.8s ease-out forwards;
}
@keyframes damage-rise { to { transform: translate(-50%, -260%); opacity: 0; } }
.hud-panel {
  position: absolute; left: 50%; bottom: 16px; transform: translateX(-50%);
  display: flex; flex-direction: column; gap: 8px; align-items: center;
}
.hud-bars { display: flex; flex-direction: column; gap: 4px; width: 320px; }
.hud-bar { position: relative; height: 16px; background: #2a1c12; border: 2px solid #7a5230; border-radius: 9px; overflow: hidden; }
.hud-bar i { display: block; height: 100%; }
.hud-bar.health i { background: #d9534f; }
.hud-bar.resource { height: 10px; }
.hud-bar.resource i { background: #4fa3e0; }
.hud-bar span { position: absolute; inset: 0; font-size: 11px; line-height: 16px; text-align: center; color: #fff; font-weight: 700; text-shadow: 0 1px 1px #000; }
.hud-skills { display: flex; gap: 6px; }
.hud-skill {
  position: relative; width: 62px; height: 62px; box-sizing: border-box; overflow: hidden;
  background: #fff8e7; border: 2px solid #7a5230; border-radius: 10px; color: #4a3520;
  display: flex; flex-direction: column; justify-content: space-between; padding: 4px; font-size: 10px; line-height: 1.1;
}
.hud-skill b { font-size: 11px; color: #7a5230; z-index: 1; }
.hud-skill span { z-index: 1; font-weight: 600; }
.hud-skill i { position: absolute; left: 0; right: 0; bottom: 0; background: rgba(40, 28, 18, 0.62); }
.hud-skill.unaffordable { border-color: #4fa3e0; opacity: 0.75; }
.hud-died {
  position: absolute; top: 38%; left: 50%; transform: translate(-50%, -50%);
  padding: 14px 22px; background: rgba(42, 28, 18, 0.85); color: #fff8e7; border-radius: 12px; font-size: 20px; font-weight: 700;
}
.hud-died[hidden] { display: none; }
```

- [ ] **Step 5: Game wiring**

File: `client/src/game/game.ts`

```ts
import type { Assets } from "../assets/load";
import { Connection } from "../net/connection";
import type { EntityInfo } from "../protocol/EntityInfo";
import type { Event } from "../protocol/Event";
import type { ServerMsg } from "../protocol/ServerMsg";
import type { SkillInfo } from "../protocol/SkillInfo";
import { Effects } from "../render/effects";
import type { EntityView } from "../render/entityView";
import { type GameScene, createScene } from "../render/scene";
import { type Hud, createHud } from "../ui/hud";
import { Overlay } from "../ui/overlay";
import { firstOnly } from "./firstOnly";
import { consumeSteps } from "./fixedStep";
import { Input } from "./input";
import { SnapshotBuffer } from "./interpolation";
import { type MoveEnv, Predictor, moveEnvFromWorld } from "./prediction";

const INTERP_DELAY_MS = 100;
const MAX_STEPS_PER_FRAME = 5;
// Mirrors FLAG_DEAD in crates/protocol.
const FLAG_DEAD = 1;
/** Where nameplates and damage numbers sit above the ground. */
const PLATE_HEIGHT = 3.3;
const DAMAGE_HEIGHT = 2.4;

interface Entity {
  info: EntityInfo;
  view: EntityView;
  buffer: SnapshotBuffer;
  hp: number;
  flags: number;
  /** The last snapshot this entity appeared in; players in stealth drop out of ours. */
  seen: number;
  x: number;
  z: number;
}

export function startGame(canvas: HTMLCanvasElement, assets: Assets, onEnded: (reason: string) => void): void {
  const hudRoot = document.getElementById("hud") as HTMLElement;
  const input = new Input(canvas);
  const overlay = new Overlay(hudRoot);
  let hud: Hud | null = null;
  let stopped = false;
  // The server closes the socket right after a rejection; keep the first reason.
  // Tear everything down so a later login starts from a clean canvas.
  const end = firstOnly((reason: string) => {
    stopped = true;
    input.dispose();
    overlay.dispose();
    hud?.dispose();
    world?.dispose();
    onEnded(reason);
  });
  const conn = new Connection();

  let world: GameScene | null = null;
  let effects: Effects | null = null;
  let env: MoveEnv | null = null;
  let myId = 0;
  let dt = 0.05;
  let speed = 0;
  let kit: SkillInfo[] = [];
  let maxResource = 100;
  let predictor: Predictor | null = null;
  let snapshots = 0;
  const entities = new Map<number, Entity>();

  const handleEvent = (event: Event) => {
    switch (event.type) {
      case "Action":
        entities.get(event.id)?.view.playAction(event.anim);
        break;
      case "Damage":
        if (world) {
          const y = world.heightAt(event.x, event.z) + DAMAGE_HEIGHT;
          overlay.damage(event.amount, world.toScreen(event.x, y, event.z));
        }
        break;
      case "Died":
      case "Respawned":
        // Snapshots carry the dead flag; nothing else to do yet.
        break;
      default:
        effects?.handle(event);
    }
  };

  conn.onMessage = (msg: ServerMsg) => {
    switch (msg.type) {
      case "Welcome":
        myId = msg.your_id;
        dt = 1 / msg.tick_rate;
        speed = msg.player_speed;
        kit = msg.kit;
        maxResource = msg.max_resource;
        break;
      case "World":
        env = moveEnvFromWorld(msg.world);
        world = createScene(canvas, msg.world, assets.props);
        effects = new Effects(world.scene, world.heightAt, assets.props);
        hud = createHud(hudRoot, kit, maxResource);
        break;
      case "Rejected":
        end(msg.reason);
        break;
      case "Spawned": {
        if (!world) break;
        const view = assets.characters(msg.info.appearance);
        world.scene.add(view.object);
        overlay.plate(msg.info.id, msg.info.name);
        entities.set(msg.info.id, {
          info: msg.info,
          view,
          buffer: new SnapshotBuffer(),
          hp: msg.info.max_hp,
          flags: 0,
          seen: snapshots,
          x: 0,
          z: 0,
        });
        break;
      }
      case "Despawned": {
        const entity = entities.get(msg.id);
        if (entity && world) world.scene.remove(entity.view.object);
        overlay.remove(msg.id);
        entities.delete(msg.id);
        break;
      }
      case "Events":
        for (const event of msg.events) handleEvent(event);
        break;
      case "Snapshot": {
        if (!env) break;
        snapshots += 1;
        const now = performance.now();
        for (const e of msg.entities) {
          const entity = entities.get(e.id);
          if (!entity) continue;
          entity.hp = e.hp;
          entity.flags = e.flags;
          entity.seen = snapshots;
          if (e.id === myId) {
            if (!predictor) predictor = new Predictor(env, speed, dt, { x: e.x, z: e.z });
            predictor.speedFactor = msg.you.speed_factor;
            predictor.reconcile({ x: e.x, z: e.z }, msg.last_input_seq);
            hud?.update(e.hp, entity.info.max_hp, msg.you);
            hud?.setDead((e.flags & FLAG_DEAD) !== 0);
          } else {
            entity.buffer.push({ t: now, x: e.x, z: e.z, facing: e.facing, moving: e.moving });
          }
        }
        break;
      }
    }
  };
  conn.onClose = () => end("Disconnected from the server.");

  let last = performance.now();
  let acc = 0;
  let aim = { x: 0, z: 1 };

  const frame = (now: number) => {
    if (stopped) return;
    requestAnimationFrame(frame);
    const frameDt = (now - last) / 1000;
    last = now;
    const me = entities.get(myId);
    // Nothing to frame until the first snapshot has placed our own character.
    if (!world || !predictor || !me) return;
    const dead = (me.flags & FLAG_DEAD) !== 0;

    const r = consumeSteps(acc + frameDt, dt, MAX_STEPS_PER_FRAME);
    acc = r.remainder;
    for (let i = 0; i < r.steps; i++) {
      const move = input.moveDir();
      aim = input.aimDir(world.camera, predictor.pos, world.heightAt(predictor.pos.x, predictor.pos.z));
      const seq = predictor.applyLocal(move.x, move.z);
      const action = input.takeAction();
      conn.send({ type: "Input", seq, move_x: move.x, move_z: move.z, aim_x: aim.x, aim_z: aim.z, action });
    }
    predictor.decay(frameDt);
    const p = predictor.renderPos(acc / dt);
    const move = input.moveDir();
    me.x = p.x;
    me.z = p.z;
    if (!dead) me.view.object.rotation.y = Math.atan2(aim.x, aim.z);
    me.view.setMoving(!dead && predictor.speedFactor > 0 && (move.x !== 0 || move.z !== 0));
    world.follow(p.x, p.z);

    for (const [id, entity] of entities) {
      if (id !== myId) {
        const s = entity.buffer.sample(now - INTERP_DELAY_MS);
        // Not in the latest snapshot means hidden from us (stealth).
        entity.view.object.visible = s !== null && entity.seen === snapshots;
        if (s) {
          entity.x = s.x;
          entity.z = s.z;
          entity.view.object.rotation.y = s.facing;
          entity.view.setMoving(s.moving);
        }
      }
      const y = world.heightAt(entity.x, entity.z);
      entity.view.object.position.set(entity.x, y, entity.z);
      entity.view.setDead((entity.flags & FLAG_DEAD) !== 0);
      entity.view.update(frameDt);
      const plateAt = world.toScreen(entity.x, y + PLATE_HEIGHT, entity.z);
      plateAt.visible &&= entity.view.object.visible;
      overlay.place(id, plateAt, entity.hp / Math.max(1, entity.info.max_hp));
    }

    effects?.update(frameDt);
    world.render(now / 1000);
  };
  requestAnimationFrame(frame);
}
```

- [ ] **Step 6: Verify types, tests and build**

Run: `cd client && npm run typecheck && npm test && npm run build`
Expected: no type errors, all tests pass, build succeeds.

- [ ] **Step 7: Verify in the browser**

Start the `fightworld` preview and sign in from two tabs with two different dev names, a Knight and a Mage (the second tab's session replaces the first tab's cookie, so sign in and enter the world in one tab before signing in in the other). Check, with screenshots:

1. Characters hold their weapons; the skill bar shows five slots with the right names; health and resource bars are full; each character has a nameplate with a health bar.
2. Left click plays an attack animation; the Mage's bolt flies out and ends where it hits or at its range.
3. After spawn protection (3 s), a bolt that hits the Knight shows a damage number, and the Knight's health bar drops in both tabs.
4. Right click, Q and E trigger the three skills: cooldown shades appear and drain, the resource bar drops and refills.
5. Space rolls the character about 5 units; the roll looks smooth (no snapping back).
6. Killing the other character: it falls, its tab shows "You died. Respawning…", and after 5 seconds it stands somewhere else with full health.
7. The console has no errors and no warnings about animation tracks.

Weapons that sit wrongly in the hand are fixed by a per-model rotation in `loadout.ts`, not by editing assets.

- [ ] **Step 8: Commit**

```bash
git add tools client
git commit -m "Show combat: action animations, weapons, projectiles, health bars and the skill bar"
```

---

### Task 7: README and full check

**Files:**
- Modify: `README.md`

- [ ] **Step 1: Document the controls**

In `README.md`, add after "Accounts and characters":

```markdown
## Playing

| Input | Action |
|---|---|
| W A S D | Move |
| Mouse | Aim |
| Left click (hold) | Basic attack |
| Right click, Q, E | The three class skills |
| Space | Dodge roll (brief invulnerability) |
| Mouse wheel | Zoom |

Skills cost the blue resource, which refills by itself. Dying costs nothing yet; you respawn after 5 seconds with 3 seconds of protection that ends when you attack. Every skill's numbers live in `crates/game/src/combat/defs.rs`.
```

- [ ] **Step 2: Full check**

Run: `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo fmt --check && (cd client && npm run typecheck && npm test)`
Expected: everything passes.

- [ ] **Step 3: Container check**

Run: `docker compose up --build -d && curl -s --retry 25 --retry-all-errors --retry-delay 2 localhost:8080/healthz`
Expected: `ok`, and `curl -s -o /dev/null -w "%{http_code}" localhost:8080/assets/animations/Rig_Medium_CombatMelee.glb` prints `200`. Then `docker compose down`.

- [ ] **Step 4: Commit**

```bash
git add README.md
git commit -m "Document controls and combat"
```
