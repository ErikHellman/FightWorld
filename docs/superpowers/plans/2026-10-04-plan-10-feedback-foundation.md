# FightWorld Plan 10: Feedback foundation — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every hit is felt and read: the server says who hit whom with what, and the client answers with a flash, a hit reaction, hit-stop, camera shake and damage numbers styled by kind, with a settings panel for shake and numbers.

**Architecture:** The game library gains facts it already knows and sends them in richer events (`Action`, `Damage`, a new `Healed`) and wider snapshot flags. The client gets a `feel/` folder of pure, tested modules (cue table, hit feedback rules, shake, settings) and thin wiring into the existing views, overlay and camera. Rules stay on the server; looks stay on the client.

**Tech Stack:** Rust 2024 (`fightworld-protocol` with `serde`/`ts-rs`, `fightworld-game`), TypeScript + Three.js 0.186 (`AnimationUtils.makeClipAdditive`), Vitest.

**Spec:** `docs/superpowers/specs/2026-10-04-fightworld-iteration-2-fight-feel-design.md` (sections "Protocol", "Cue tables", "Readability → Hits", "Responsiveness → Hit-stop", "Sound → Settings panel"; Implementation order step 10).

## Context

Plans 1–9 are merged. Today `Event::Action { id, anim }` and `Event::Damage { target, amount, x, z }` are all a client hears about a fight. `client/src/game/game.ts` plays a clip on `Action` and floats one yellow number on `Damage` (`client/src/ui/overlay.ts` `damage()`). There is no flash, hit reaction, hit-stop or shake. The rig files already hold `Hit_A`, `Hit_B` (medium only) and `Melee_Block_Hit` (both rigs), unused.

## Scope decisions

- **Protocol split with Plan 11.** This plan makes the event and flag changes (`Action`, `Damage`, `Healed`, `u16` flags). `SkillInfo { windup, lock, lock_move, motion }` and `SelfState.action_seq` are added by Plan 11, which is the first to read them.
- **Heavy is a per-skill fact now.** `SkillDef` gains `heavy: bool` so `HIT_HEAVY` means something before poise exists. Plan 12 adds `poise` and `knockback` beside it. Heavy skills are exactly the spec's list: Shield Bash, Whirlwind, Leap Chop, Spin, Dash Stab, Power Shot, Bomb, Fireball, Frost Nova, and for monsters every special plus the three smashes (Skeleton Golem "Smash", Orc Brute "Cleave", Black Knight "Dark Slash").
- **Flags and hit bits for later rules are defined, not set.** `FLAG_STAGGERED`, `HIT_STAGGER` and `HIT_KNOCKBACK` exist so the client handles them now; Plan 12 sets them. A full-body stagger reaction is wired and unit-tested through `hitFeedback`.
- **Regeneration is reported once a second.** A `Healed` event per tick would be 20 a second per healer. Healing is summed per fighter and reported each second, and once more when the regeneration ends.
- **Damage numbers stay at the server position.** Moving them to the interpolated body is Plan 11 (remote event replay).
- **Per-view materials.** Characters of one colour scheme share materials today, so a flash would light all of them. Each `CharacterView` clones its materials once (textures stay shared).
- **Settings open with O or a HUD button, by mouse.** No pad binding: the panel holds two checkboxes and is rarely opened. The panel is the one Plan 14 extends with volumes.
- **Reduced motion.** Screen shake defaults to off when the browser asks for reduced motion.

## Global Constraints

- Thin client: "Rust owns all game rules; the client renders, interpolates and predicts only its own movement."
- The server sends facts, never art or sound names (spec, Protocol).
- "Game logic in `crates/game` is built test-first."
- `cargo test -p fightworld-protocol` regenerates `client/src/protocol/*.ts`; commit the result.
- Numbers live in one place: kits in `combat/defs.rs`, monsters in `monsters/defs.rs`. No balance number changes in this plan.
- Item `key`s are never renamed.
- Hit-stop is visual only; "the simulation never pauses": 50 ms normal, 90 ms heavy.
- Flash 80 ms, white; grey when blocked.
- Damage numbers only for hits involving the player unless the "all numbers" setting is on: dealt white-gold (larger when heavy), taken red, blocked grey with a shield glyph, healing green.
- Camera shake only on heavy hits the player takes or deals, and on boss slams within 15 m; capped; can be turned off.
- Settings live in `localStorage`; every read and write is wrapped so a blocked store falls back to defaults.
- Checks: `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check`, `cd client && npm run typecheck && npm test && npm run build`.

## Review Focus

1. **A hit from someone the client has never seen.** A stealthed Rogue, a departed bomb thrower or a monster outside the view radius can be the attacker. Feedback must skip what it cannot find, never throw. Pinned by `hitFeedback` tests with an unknown attacker and by game wiring using optional lookups (Task 7, Task 9).
2. **A volley stacking feel.** Multi-shot's five arrows or a turret plus a brawl land in one tick. Shake must stay capped and hit-stop must take the longest, not the sum. Pinned by `Shake` cap test (Task 7) and `consumeFreeze`/`freeze` max test (Task 8).
3. **Healing spam or silence.** Regen must report about once a second and the reported total must equal the health actually gained; regen at full health reports nothing. Pinned by Task 4 tests.
4. **A broken or blocked settings store.** Corrupt JSON, wrong types, or `localStorage` throwing must give defaults, not a crash. Pinned by Task 6 tests.
5. **A death in the same tick as the hit.** The hit reaction must not override the death clip. Pinned by `CharacterView.react` ignoring dead views and the stagger overlay being skipped once dead (Task 8 step 5).

## File Structure

| File | Task | Responsibility |
|---|---|---|
| `crates/protocol/src/lib.rs` | 1–4 | `u16` flags, `SkillRef`, `Area`, `HIT_*`, richer `Action`/`Damage`, new `Healed` |
| `crates/game/src/combat/defs.rs` | 2, 3 | `SkillDef.heavy`, `heavy()`, `area()` |
| `crates/game/src/monsters/defs.rs` | 3 | heavy smashes and specials |
| `crates/game/src/world/fighter.rs` | 1–4 | flags, `Blow`, `begin` takes a `SkillRef`, healing tally |
| `crates/game/src/world/combat.rs` | 3, 4 | `damage` with attacker, source and flags; sources on projectiles and deployables; `report_healing` |
| `crates/game/src/world/monsters.rs` | 2 | monster `SkillRef`s |
| `crates/game/src/world/mod.rs`, `drops.rs` | 3, 4 | test helpers; healing report in the tick; potion `Healed` |
| `crates/game/tests/feedback.rs` (new) | 2–4 | event content tests |
| `crates/game/tests/combat.rs`, `combat_parts.rs` | 1–3 | flag split, heavy list, areas |
| `crates/server/tests/ws.rs` | 3 | `attacker`/`source` over the socket |
| `client/src/ui/status.ts` (+test) | 1 | new flags in nameplates |
| `client/src/feel/settings.ts` (+test) | 6 | settings load/save with defaults |
| `client/src/ui/settings.ts` | 6 | settings panel |
| `client/src/feel/cues.ts` (+test) | 5 | per-move shake and hit-stop |
| `client/src/feel/hits.ts` (+test) | 7 | what a `Damage`/`Healed` event should look like |
| `client/src/feel/shake.ts` (+test) | 7 | trauma-based camera shake |
| `client/src/render/reactions.ts` (+test) | 8 | upper-body additive hit clips, flash and freeze helpers |
| `client/src/render/characters.ts`, `entityView.ts`, `clips.ts` | 8 | `flash`, `freeze`, `react` on views |
| `client/src/render/scene.ts` | 9 | shake offset on the follow camera |
| `client/src/ui/overlay.ts`, `client/src/style.css` | 9 | styled numbers, shield glyph |
| `client/src/game/game.ts`, `client/src/game/input.ts` | 6, 9 | wiring |
| `README.md` | 6 | the O key and the settings |

---

### Task 1: Wider snapshot flags

**Files:**
- Modify: `crates/protocol/src/lib.rs:322-336` (flag constants), `:493-503` (`EntityState.flags`)
- Modify: `crates/game/src/world/fighter.rs:1-7`, `:136-153` (`flags()`)
- Modify: `crates/game/tests/combat.rs:6-9`, `:48-50`, `:424-449`
- Modify: `client/src/ui/status.ts`, `client/src/ui/status.test.ts`
- Regenerate: `client/src/protocol/EntityState.ts`

**Interfaces:**
- Produces: `FLAG_DEAD=1, FLAG_STUNNED=2, FLAG_PROTECTED=4, FLAG_BLOCKING=8, FLAG_ENRAGED=16, FLAG_ROOTED=32, FLAG_STEALTH=64, FLAG_SLOWED=128, FLAG_STAGGERED=256, FLAG_REGEN=512`, all `u16`; `EntityState.flags: u16`. TS `FLAG` in `client/src/ui/status.ts` gains `rooted`, `slowed`, `staggered`, `regen` and loses `hindered`.

- [ ] **Step 1: Write the failing test**

In `crates/game/tests/combat.rs`, change the import list to drop `FLAG_HINDERED` and add `FLAG_REGEN, FLAG_ROOTED, FLAG_SLOWED`, change `has` to take a `u16`, and rewrite the two flag assertions of `frost_nova_slows_and_roots_hold_in_place`:

```rust
use fightworld_protocol::{
    Action, Appearance, ClassId, DeployableKind, EntityId, EntityState, Event, FLAG_BLOCKING, FLAG_DEAD,
    FLAG_PROTECTED, FLAG_REGEN, FLAG_ROOTED, FLAG_SLOWED, FLAG_STEALTH, FLAG_STUNNED,
};
```

```rust
fn has(w: &World, id: EntityId, flag: u16) -> bool {
    state(w, id).flags & flag != 0
}
```

In `frost_nova_slows_and_roots_hold_in_place`, replace `assert!(has(&w, knight, FLAG_HINDERED));` with:

```rust
    assert!(has(&w, knight, FLAG_SLOWED));
    assert!(!has(&w, knight, FLAG_ROOTED));
```

and after `assert_eq!(w.self_state(victim).unwrap().speed_factor, 0.0);` add:

```rust
    assert!(has(&w, victim, FLAG_ROOTED));
    assert!(!has(&w, victim, FLAG_SLOWED));
```

In `healing_restores_health_but_never_above_the_maximum`, after `act(&mut w, druid, Action::Skill3);` add:

```rust
    assert!(has(&w, druid, FLAG_REGEN));
```

and after the `run(&mut w, 4.0);` that follows, add:

```rust
    assert!(!has(&w, druid, FLAG_REGEN));
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test -p fightworld-game --test combat`
Expected: FAIL to compile with "unresolved imports `fightworld_protocol::FLAG_REGEN`, `FLAG_ROOTED`, `FLAG_SLOWED`".

- [ ] **Step 3: Write minimal implementation**

In `crates/protocol/src/lib.rs`, replace the flag block (from `pub const FLAG_DEAD` through `FLAG_STEALTH`) with:

```rust
pub const FLAG_DEAD: u16 = 1;
pub const FLAG_STUNNED: u16 = 2;
/// Cannot be damaged: spawn protection or mid-dodge.
pub const FLAG_PROTECTED: u16 = 4;
pub const FLAG_BLOCKING: u16 = 8;
pub const FLAG_ENRAGED: u16 = 16;
pub const FLAG_ROOTED: u16 = 32;
/// Only ever sent to the stealthed player; others do not receive the entity at all.
pub const FLAG_STEALTH: u16 = 64;
pub const FLAG_SLOWED: u16 = 128;
/// Reeling from a hit that broke its poise.
pub const FLAG_STAGGERED: u16 = 256;
/// Healing over time.
pub const FLAG_REGEN: u16 = 512;
```

and in `EntityState` change `pub flags: u8,` to `pub flags: u16,`.

In `crates/game/src/world/fighter.rs`, change the import to:

```rust
use fightworld_protocol::{
    Action, Body, EntityId, EntityInfo, EntityState, Event, FLAG_BLOCKING, FLAG_DEAD, FLAG_ENRAGED, FLAG_PROTECTED,
    FLAG_REGEN, FLAG_ROOTED, FLAG_SLOWED, FLAG_STEALTH, FLAG_STUNNED,
};
```

and replace `fn flags(&self) -> u8` with:

```rust
    fn flags(&self) -> u16 {
        let s = &self.statuses;
        let mut flags = 0;
        for (on, flag) in [
            (!self.alive(), FLAG_DEAD),
            (s.has(StatusKind::Stun), FLAG_STUNNED),
            (s.has(StatusKind::Invulnerable), FLAG_PROTECTED),
            (s.has(StatusKind::Block), FLAG_BLOCKING),
            (s.has(StatusKind::Enrage), FLAG_ENRAGED),
            (s.has(StatusKind::Root), FLAG_ROOTED),
            (s.has(StatusKind::Slow(0.0)), FLAG_SLOWED),
            (s.has(StatusKind::Stealth), FLAG_STEALTH),
            (s.has(StatusKind::Regen(0.0)), FLAG_REGEN),
        ] {
            if on {
                flags |= flag;
            }
        }
        flags
    }
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test -p fightworld-game --test combat && cargo test -p fightworld-protocol`
Expected: PASS. The second command regenerates `client/src/protocol/EntityState.ts` (`flags: number` is unchanged in TS but the file is rewritten; keep it).

- [ ] **Step 5: Update the client's flag mirror (test first)**

Replace `client/src/ui/status.test.ts`'s single-flag expectations so that the `hindered` line becomes:

```ts
    expect(statusLabel(FLAG.rooted)).toBe("Rooted");
    expect(statusLabel(FLAG.slowed)).toBe("Slowed");
    expect(statusLabel(FLAG.staggered)).toBe("Staggered");
    expect(statusLabel(FLAG.regen)).toBe("Healing");
```

Run: `cd client && npx vitest run src/ui/status.test.ts`
Expected: FAIL (`FLAG.rooted` is undefined, so the label is "").

Then replace the top of `client/src/ui/status.ts` with:

```ts
// Mirrors the FLAG_* constants in crates/protocol/src/lib.rs.
export const FLAG = {
  dead: 1,
  stunned: 2,
  protected: 4,
  blocking: 8,
  enraged: 16,
  rooted: 32,
  stealth: 64,
  slowed: 128,
  staggered: 256,
  regen: 512,
} as const;

const LABELS: [number, string][] = [
  [FLAG.stunned, "Stunned"],
  [FLAG.staggered, "Staggered"],
  [FLAG.protected, "Protected"],
  [FLAG.blocking, "Blocking"],
  [FLAG.enraged, "Enraged"],
  [FLAG.rooted, "Rooted"],
  [FLAG.slowed, "Slowed"],
  [FLAG.regen, "Healing"],
  [FLAG.stealth, "Hidden"],
];
```

Run: `cd client && npx vitest run src/ui/status.test.ts && npm run typecheck`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
cargo fmt && cargo clippy --workspace --all-targets
git add crates/protocol/src/lib.rs crates/game/src/world/fighter.rs crates/game/tests/combat.rs client/src/protocol client/src/ui/status.ts client/src/ui/status.test.ts
git commit -m "Tell rooted from slowed, and show healing and stagger in the flags"
```

---

### Task 2: Actions name the move, its wind-up and its area

**Files:**
- Modify: `crates/protocol/src/lib.rs` (new `SkillRef`, `Area`; `Event::Action`; `events_round_trip` test)
- Modify: `crates/game/src/combat/defs.rs` (`area()`, `DASH_AREA_WIDTH`)
- Modify: `crates/game/src/world/fighter.rs` (`begin`, `start_action`)
- Modify: `crates/game/src/world/monsters.rs:209-212`
- Create: `crates/game/tests/feedback.rs`
- Modify: `crates/game/tests/combat_parts.rs`, `crates/game/tests/monsters.rs:82,259`
- Regenerate: `client/src/protocol/{Event,SkillRef,Area}.ts`

**Interfaces:**
- Consumes: Task 1's flags (nothing else).
- Produces:
  - `#[serde(tag = "type")] pub enum SkillRef { Class { class: ClassId, slot: u8 }, Monster { kind: MonsterKind, special: bool } }` (`Copy`, `Eq`, `Hash`). `slot`: 0 attack, 1–3 skills, 4 dodge.
  - `#[serde(tag = "type")] pub enum Area { Arc { range: f32, half_angle: f32 }, Circle { radius: f32 }, Line { length: f32, width: f32 } }`.
  - `Event::Action { id, anim, skill: SkillRef, windup: f32, area: Option<Area>, dir_x: f32, dir_z: f32 }`.
  - `pub fn area(effect: &Effect) -> Option<Area>` and `pub const DASH_AREA_WIDTH: f32 = 1.5` in `combat/defs.rs`.
  - `begin(f, id, slot, def, skill: SkillRef, facing, events)` in `world/fighter.rs` (crate-private).
  - TS: `SkillRef = { type: "Class"; class: ClassId; slot: number } | { type: "Monster"; kind: MonsterKind; special: boolean }`.

- [ ] **Step 1: Write the failing tests**

Add to `crates/game/tests/combat_parts.rs` (extend its `use` lines with `use fightworld_game::combat::defs::{area, DASH_AREA_WIDTH, SkillDef};`, `use fightworld_game::monsters::defs::MONSTERS;` and `use fightworld_protocol::Area;`):

```rust
/// Every move in the game: each class's attack, skills and the dodge, and every monster's attacks.
fn every_move() -> Vec<&'static SkillDef> {
    let mut moves: Vec<&'static SkillDef> = vec![&DODGE];
    for class in ClassId::ALL {
        let k = kit(class);
        moves.push(&k.attack);
        moves.extend(k.skills.iter());
    }
    for m in &MONSTERS {
        moves.push(&m.attack);
        moves.extend(m.special.as_ref().map(|s| &s.skill));
    }
    moves
}

#[test]
fn arcs_novas_and_dashes_have_an_area_and_nothing_else_does() {
    for def in every_move() {
        let expected = match def.effect {
            Effect::Arc { range, half_angle, .. } => Some(Area::Arc { range, half_angle }),
            Effect::Nova { radius, .. } => Some(Area::Circle { radius }),
            Effect::Dash { distance, .. } => Some(Area::Line { length: distance, width: DASH_AREA_WIDTH }),
            _ => None,
        };
        assert_eq!(area(&def.effect), expected, "{}", def.name);
    }
}
```

Create `crates/game/tests/feedback.rs`:

```rust
//! What the game tells clients about a fight, beyond the numbers: who, with what, and how.

use std::f32::consts::PI;

use fightworld_game::combat::defs::{DODGE, kit};
use fightworld_game::map::WorldMap;
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{Action, Appearance, Area, ClassId, EntityId, Event, MonsterKind, SkillRef};

fn world() -> World {
    World::new(WorldMap::empty(200.0))
}

/// A level-6 player of `class` at (x, z) facing `facing` (0 is +Z), with spawn protection already over.
fn join(w: &mut World, class: ClassId, x: f32, z: f32, facing: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.set_level(id, 6);
    w.place(id, x, z, facing);
    w.end_protection(id);
    id
}

fn act(w: &mut World, id: EntityId, action: Action) {
    w.queue_input(id, MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action });
    w.tick();
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

/// The `Action` events `id` started, as (skill, windup, area, dir_x, dir_z).
fn actions(events: &[Event], who: EntityId) -> Vec<(SkillRef, f32, Option<Area>, f32, f32)> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Action { id, skill, windup, area, dir_x, dir_z, .. } if id == who => {
                Some((skill, windup, area, dir_x, dir_z))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn an_action_names_the_class_slot_windup_area_and_direction() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, PI / 2.0);
    act(&mut w, knight, Action::Attack);
    let slash = &kit(ClassId::Knight).attack;
    let got = actions(&w.drain_events(), knight);
    assert_eq!(got.len(), 1);
    let (skill, windup, area, dir_x, dir_z) = got[0];
    assert_eq!(skill, SkillRef::Class { class: ClassId::Knight, slot: 0 });
    assert_eq!(windup, slash.windup);
    assert_eq!(area, Some(Area::Arc { range: 3.0, half_angle: 0.96 }));
    // Facing +X.
    assert!((dir_x - 1.0).abs() < 1e-5 && dir_z.abs() < 1e-5, "({dir_x}, {dir_z})");

    run(&mut w, 1.0);
    w.drain_events();
    act(&mut w, knight, Action::Skill2);
    let got = actions(&w.drain_events(), knight);
    assert_eq!(got[0].0, SkillRef::Class { class: ClassId::Knight, slot: 2 });
    assert_eq!(got[0].2, Some(Area::Circle { radius: 3.6 }));
}

#[test]
fn a_dodge_is_slot_four_and_goes_where_the_player_heads() {
    let mut w = world();
    let rogue = join(&mut w, ClassId::Rogue, 0.0, 0.0, 0.0);
    w.queue_input(rogue, MoveInput { seq: 1, move_x: -1.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::Dodge });
    w.tick();
    let got = actions(&w.drain_events(), rogue);
    let (skill, windup, area, dir_x, _) = got[0];
    assert_eq!(skill, SkillRef::Class { class: ClassId::Rogue, slot: 4 });
    assert_eq!(windup, DODGE.windup);
    assert!(matches!(area, Some(Area::Line { length, .. }) if length == 5.0));
    assert!((dir_x + 1.0).abs() < 1e-5);
}

#[test]
fn a_projectile_skill_has_no_area() {
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    act(&mut w, mage, Action::Attack);
    let got = actions(&w.drain_events(), mage);
    assert_eq!(got[0].0, SkillRef::Class { class: ClassId::Mage, slot: 0 });
    assert_eq!(got[0].2, None);
}

#[test]
fn monster_actions_name_the_kind_and_whether_it_is_the_special() {
    let mut w = world();
    // The golem needs someone to swing at.
    let _target = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    // The golem's Slam is its special, used when its target is close.
    let golem = w.add_monster(MonsterKind::SkeletonGolem, 0.0, 2.5, 5);
    let mut seen = Vec::new();
    for _ in 0..200 {
        w.tick();
        seen.extend(actions(&w.drain_events(), golem).into_iter().map(|a| a.0));
        if seen.len() >= 2 {
            break;
        }
    }
    assert!(seen.contains(&SkillRef::Monster { kind: MonsterKind::SkeletonGolem, special: true }), "{seen:?}");
    assert!(seen.contains(&SkillRef::Monster { kind: MonsterKind::SkeletonGolem, special: false }), "{seen:?}");
    assert!(seen.iter().all(|s| matches!(s, SkillRef::Monster { kind: MonsterKind::SkeletonGolem, .. })));
}
```

Note for the implementer: if the golem uses only one of its two attacks within 200 ticks at that distance, raise the limit to 400; do not move the golem.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p fightworld-game --test feedback --test combat_parts`
Expected: FAIL to compile: "unresolved imports `fightworld_protocol::Area`, `fightworld_protocol::SkillRef`", "cannot find function `area`".

- [ ] **Step 3: Add the protocol types**

In `crates/protocol/src/lib.rs`, after the `DeployableKind` enum, add:

```rust
/// Which move an action or hit came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum SkillRef {
    /// `slot` is 0 for the attack, 1-3 for the skills and 4 for the dodge.
    Class { class: ClassId, slot: u8 },
    /// `special` is the monster's second attack.
    Monster { kind: MonsterKind, special: bool },
}

/// The ground an action's effect covers, measured from the actor along its direction.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum Area {
    /// A cone `range` long, `half_angle` radians either side of the direction.
    Arc { range: f32, half_angle: f32 },
    Circle { radius: f32 },
    /// A strip `length` long and `width` wide, starting at the actor.
    Line { length: f32, width: f32 },
}
```

Replace the `Action` variant of `Event` with:

```rust
    /// A fighter started a move; its effect comes `windup` seconds later along (dir_x, dir_z).
    Action {
        id: EntityId,
        anim: Anim,
        skill: SkillRef,
        windup: f32,
        area: Option<Area>,
        dir_x: f32,
        dir_z: f32,
    },
```

In the `events_round_trip` test replace `Event::Action { id: 1, anim: Anim::Slash },` with:

```rust
                Event::Action {
                    id: 1,
                    anim: Anim::Slash,
                    skill: SkillRef::Class { class: ClassId::Knight, slot: 0 },
                    windup: 0.25,
                    area: Some(Area::Arc { range: 3.0, half_angle: 0.96 }),
                    dir_x: 0.0,
                    dir_z: 1.0,
                },
                Event::Action {
                    id: 5,
                    anim: Anim::Spin,
                    skill: SkillRef::Monster { kind: MonsterKind::SkeletonGolem, special: true },
                    windup: 0.8,
                    area: Some(Area::Circle { radius: 5.0 }),
                    dir_x: 1.0,
                    dir_z: 0.0,
                },
```

(add `MonsterKind`, `SkillRef` and `Area` to that test module's imports if it lists them explicitly).

- [ ] **Step 4: Add `area()` to the combat definitions**

In `crates/game/src/combat/defs.rs`, change the first line to `use fightworld_protocol::{Anim, Area, ClassId, DeployableKind, ProjectileKind};` and add after `TRAP_ROOT`:

```rust
/// Width of the strip a dash covers, for clients drawing it.
pub const DASH_AREA_WIDTH: f32 = 1.5;

/// The ground an effect covers, for clients to show; `None` for shots, statuses, blinks and deploys.
pub fn area(effect: &Effect) -> Option<Area> {
    match *effect {
        Effect::Arc { range, half_angle, .. } => Some(Area::Arc { range, half_angle }),
        Effect::Nova { radius, .. } => Some(Area::Circle { radius }),
        Effect::Dash { distance, .. } => Some(Area::Line { length: distance, width: DASH_AREA_WIDTH }),
        Effect::Shots { .. } | Effect::Teleport { .. } | Effect::SelfStatus { .. } | Effect::Deploy { .. } => None,
    }
}
```

- [ ] **Step 5: Emit the new `Action` from `begin`**

In `crates/game/src/world/fighter.rs`, add `SkillRef` to the protocol import and `area` to the `crate::combat::defs` import. Change `begin`'s signature and its event:

```rust
/// Starts `def` (the move `skill`) in cooldown slot `slot`, going along `facing`. Refusals are silent and cost nothing.
pub(super) fn begin(
    f: &mut Fighter,
    id: EntityId,
    slot: usize,
    def: &'static SkillDef,
    skill: SkillRef,
    facing: f32,
    events: &mut Vec<Event>,
) -> Start {
```

and replace `events.push(Event::Action { id, anim: def.anim });` with:

```rust
    events.push(Event::Action {
        id,
        anim: def.anim,
        skill,
        windup: def.windup,
        area: area(&def.effect),
        dir_x: facing.sin(),
        dir_z: facing.cos(),
    });
```

At the end of `start_action` replace `begin(f, id, slot, def, facing, events)` with:

```rust
    let skill = SkillRef::Class { class: appearance.class, slot: slot as u8 };
    begin(f, id, slot, def, skill, facing, events)
```

In `crates/game/src/world/monsters.rs` lines 209-212 replace the two `begin` calls:

```rust
                let special_ref = SkillRef::Monster { kind: def.kind, special: true };
                let used_special = special
                    .is_some_and(|s| begin(f, id, 1, &s.skill, special_ref, facing, events) == Start::Started);
                if !used_special && gap <= def.reach {
                    begin(f, id, 0, &def.attack, SkillRef::Monster { kind: def.kind, special: false }, facing, events);
                }
```

and add `SkillRef` to that file's `fightworld_protocol` import.

In `crates/game/tests/monsters.rs`, the two patterns `Event::Action { id, anim: Anim::Slash }` and `Event::Action { id, anim: Anim::Cast }` gain `, ..` before the closing brace.

- [ ] **Step 6: Run tests to verify they pass**

Run: `cargo test -p fightworld-protocol && cargo test -p fightworld-game`
Expected: PASS. `client/src/protocol/` gains `SkillRef.ts` and `Area.ts`; `Event.ts` changes.

- [ ] **Step 7: Keep the client compiling**

Run: `cd client && npm run typecheck`
Expected: PASS (game.ts reads only `event.anim`). If it fails, the failure is in code reading `Event` exhaustively; add the new fields to that code's types, change nothing else.

- [ ] **Step 8: Commit**

```bash
cargo fmt && cargo clippy --workspace --all-targets
git add crates client/src/protocol
git commit -m "Name the move, its wind-up and its area in every action"
```

---

### Task 3: Hits name the attacker, the move and how it landed

**Files:**
- Modify: `crates/protocol/src/lib.rs` (`HIT_*`, `Event::Damage`, round-trip test)
- Modify: `crates/game/src/combat/defs.rs` (`SkillDef.heavy`, `heavy()`, heavy skills)
- Modify: `crates/game/src/monsters/defs.rs` (heavy smashes and specials)
- Modify: `crates/game/src/world/fighter.rs` (`Blow`, `Pending`, `Dash`, `Job`)
- Modify: `crates/game/src/world/combat.rs` (`damage`, projectiles, deployables)
- Modify: `crates/game/src/world/mod.rs:437-445` (`hit`, `strike`)
- Modify: `crates/game/tests/feedback.rs`, `combat_parts.rs`, `combat.rs:70`, `progression.rs:175`, `loot.rs:136`
- Modify: `crates/server/tests/ws.rs:409-413`

**Interfaces:**
- Consumes: `SkillRef`, `begin(..., skill, ...)` from Task 2.
- Produces:
  - `HIT_HEAVY: u8 = 1`, `HIT_BLOCKED: u8 = 2`, `HIT_STAGGER: u8 = 4`, `HIT_KNOCKBACK: u8 = 8`.
  - `Event::Damage { target, attacker: Option<EntityId>, source: Option<SkillRef>, flags: u8, amount, x, z }`.
  - `SkillDef.heavy: bool`; `pub const fn heavy(self) -> SkillDef` on `SkillDef`.
  - Crate-private `Blow { skill: SkillRef, heavy: bool }`; `World::damage(&mut self, source: Option<EntityId>, blow: Option<Blow>, target, amount)`.

- [ ] **Step 1: Write the failing tests**

Append to `crates/game/tests/feedback.rs` (add `HIT_BLOCKED, HIT_HEAVY` to its protocol import):

```rust
/// The `Damage` events that hit `target`, as (attacker, source, flags, amount).
fn hits(events: &[Event], who: EntityId) -> Vec<(Option<EntityId>, Option<SkillRef>, u8, u16)> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Damage { target, attacker, source, flags, amount, .. } if target == who => {
                Some((attacker, source, flags, amount))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_basic_hit_names_its_attacker_and_move_and_is_not_heavy() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.4);
    let got = hits(&w.drain_events(), target);
    assert_eq!(got, vec![(Some(knight), Some(SkillRef::Class { class: ClassId::Knight, slot: 0 }), 0, 14)]);
}

#[test]
fn a_heavy_skill_is_flagged_heavy_and_a_blocked_hit_blocked() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    // Whirlwind is heavy.
    act(&mut w, knight, Action::Skill2);
    run(&mut w, 0.5);
    let got = hits(&w.drain_events(), target);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].2, HIT_HEAVY);

    // The target blocks; the next slash is blocked, not heavy.
    run(&mut w, 1.0);
    act(&mut w, target, Action::Skill3);
    w.drain_events();
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.4);
    let got = hits(&w.drain_events(), target);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].2, HIT_BLOCKED);
}

#[test]
fn a_projectile_hit_carries_the_move_that_fired_it() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 10.0, PI);
    // Power Shot: heavy, and a projectile.
    act(&mut w, ranger, Action::Skill1);
    run(&mut w, 1.2);
    let got = hits(&w.drain_events(), target);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].0, Some(ranger));
    assert_eq!(got[0].1, Some(SkillRef::Class { class: ClassId::Ranger, slot: 1 }));
    assert_eq!(got[0].2, HIT_HEAVY);
}

#[test]
fn turret_and_trap_hits_name_the_deploying_skill() {
    let mut w = world();
    let engineer = join(&mut w, ClassId::Engineer, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 10.0, 0.0);
    act(&mut w, engineer, Action::Skill1);
    run(&mut w, 2.0);
    let got = hits(&w.drain_events(), target);
    assert!(!got.is_empty());
    assert!(got.iter().all(|h| h.0 == Some(engineer)
        && h.1 == Some(SkillRef::Class { class: ClassId::Engineer, slot: 1 })
        && h.2 == 0));
}

#[test]
fn a_hit_from_someone_who_has_left_names_nobody() {
    let mut w = world();
    let engineer = join(&mut w, ClassId::Engineer, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 10.0, 0.0);
    act(&mut w, engineer, Action::Skill2);
    run(&mut w, 0.35);
    assert!(w.remove_player(engineer));
    w.drain_events();
    run(&mut w, 2.0);
    let got = hits(&w.drain_events(), target);
    assert!(!got.is_empty(), "the bomb still lands");
    assert!(got.iter().all(|h| h.0.is_none() && h.1.is_none()), "{got:?}");
}

#[test]
fn damage_from_the_world_names_nobody() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    w.strike(knight, 5.0);
    assert_eq!(hits(&w.drain_events(), knight), vec![(None, None, 0, 5)]);
}
```

Append to `crates/game/tests/combat_parts.rs`:

```rust
#[test]
fn exactly_the_listed_moves_are_heavy() {
    let heavy: Vec<&str> = every_move().into_iter().filter(|d| d.heavy).map(|d| d.name).collect();
    let mut expected = vec![
        "Shield Bash",
        "Whirlwind",
        "Leap Chop",
        "Spin",
        "Dash Stab",
        "Power Shot",
        "Bomb",
        "Fireball",
        "Frost Nova",
        "Smash",
        "Cleave",
        "Dark Slash",
    ];
    // Every monster special is heavy too.
    expected.extend(MONSTERS.iter().filter_map(|m| m.special.as_ref()).map(|s| s.skill.name));
    let mut heavy = heavy;
    heavy.sort_unstable();
    expected.sort_unstable();
    assert_eq!(heavy, expected);
}
```

Note: the Black Knight's special is also named "Whirlwind", so "Whirlwind" appears twice in both lists; sorting keeps the comparison exact.

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p fightworld-game --test feedback --test combat_parts`
Expected: FAIL to compile: "no field `attacker` on variant `Event::Damage`", "unresolved import `HIT_HEAVY`", "no field `heavy` on type `&SkillDef`".

- [ ] **Step 3: Protocol**

In `crates/protocol/src/lib.rs`, after the `FLAG_*` constants add:

```rust
/// Bits of `Event::Damage::flags`.
/// The move that landed is a heavy one.
pub const HIT_HEAVY: u8 = 1;
/// The target was blocking.
pub const HIT_BLOCKED: u8 = 2;
/// This hit broke the target's poise and staggered it.
pub const HIT_STAGGER: u8 = 4;
/// This hit pushed the target back.
pub const HIT_KNOCKBACK: u8 = 8;
```

Replace the `Damage` variant with:

```rust
    /// `attacker` and `source` are `None` for the world's own damage and for an attacker who has left the game.
    Damage {
        target: EntityId,
        attacker: Option<EntityId>,
        source: Option<SkillRef>,
        /// Bitwise OR of the `HIT_*` constants.
        flags: u8,
        amount: u16,
        x: f32,
        z: f32,
    },
```

In `events_round_trip` replace the `Damage` line with:

```rust
                Event::Damage {
                    target: 2,
                    attacker: Some(1),
                    source: Some(SkillRef::Class { class: ClassId::Knight, slot: 0 }),
                    flags: HIT_HEAVY | HIT_BLOCKED,
                    amount: 14,
                    x: 1.0,
                    z: 2.0,
                },
                Event::Damage { target: 2, attacker: None, source: None, flags: 0, amount: 3, x: 1.0, z: 2.0 },
```

- [ ] **Step 4: Heavy skills**

In `crates/game/src/combat/defs.rs` add `pub heavy: bool,` with doc `/// Hits hard enough to show it: bigger numbers, shake, and later poise damage.` as the last field of `SkillDef`, set `heavy: false` in `skill()`, and add:

```rust
impl SkillDef {
    /// The same move, marked heavy.
    pub const fn heavy(mut self) -> SkillDef {
        self.heavy = true;
        self
    }
}
```

Append `.heavy()` to the `skill(...)` call (after its closing parenthesis, before the comma) for exactly: Knight "Shield Bash", "Whirlwind"; Barbarian "Leap Chop", "Spin"; Rogue "Dash Stab"; Ranger "Power Shot"; Engineer "Bomb"; Mage "Fireball", "Frost Nova". For example:

```rust
        skill("Spin", 30.0, 7.0, 0.25, 0.7, 0.5, Anim::Spin, Effect::Nova { radius: 3.8, damage: 20.0, slow: None })
            .heavy(),
```

In `crates/game/src/monsters/defs.rs` append `.heavy()` to the `attack:` skill of Skeleton Golem ("Smash"), Orc Brute ("Cleave") and Black Knight ("Dark Slash"), and to the `skill:` of every `Special` (Skeleton Warrior, Necromancer "Chill", Skeleton Golem "Slam", Orc Brute "Stomp", Plant Warrior, Werewolf "Pounce", Black Knight "Whirlwind").

- [ ] **Step 5: Carry the move from the press to the hit**

In `crates/game/src/world/fighter.rs` add:

```rust
/// The move a hit comes from, carried from the press to wherever its damage lands.
#[derive(Clone, Copy)]
pub(super) struct Blow {
    pub skill: SkillRef,
    pub heavy: bool,
}
```

Add `pub blow: Blow,` to `Dash`, `Pending` and `Job`. In `begin` set
`f.pending = Some(Pending { left: def.windup, effect: &def.effect, blow: Blow { skill, heavy: def.heavy } });`.
Change `job` to take the blow:

```rust
pub(super) fn job(f: &Fighter, id: EntityId, effect: &'static Effect, blow: Blow) -> Job {
    let enrage = if f.statuses.has(StatusKind::Enrage) { ENRAGE_FACTOR } else { 1.0 };
    Job { owner: id, effect, x: f.x, z: f.z, facing: f.action_facing, mult: f.power * enrage, blow }
}
```

In `advance_actions`, read `let (then, blow) = (dash.then, dash.blow);` and push `job(f, id, effect, blow)`; for the pending branch read `let (effect, blow) = (pending.effect, pending.blow);` and push `job(f, id, effect, blow)`.

In `crates/game/src/world/combat.rs`:
- import `Blow` from `super::fighter` and `HIT_BLOCKED, HIT_HEAVY` from `fightworld_protocol`;
- add `blow: Blow,` to `Projectile` and `Deployable`;
- in `apply`, destructure `let Job { owner, x, z, facing, mult, blow, .. } = job;`, pass `Some(blow)` to every `self.damage(...)` in the `Arc` and `Nova` arms, create `Dash { ..., then, blow }`, pass `blow` to `fire(owner, shot, ..., mult, blow)` and store `blow` in the new `Deployable`;
- `fire` gains a `blow: Blow` parameter stored in the `Projectile`;
- `explode` gains a `blow: Blow` parameter and passes `Some(blow)` to `damage`;
- in `step_projectiles`, read `blow` alongside `owner` and pass it to `explode` and `damage`;
- in `step_deployables`, read `blow` from the deployable; the turret fires with it (`self.fire(owner, TURRET_SHOT, x, z, angle, 1.0, blow)`) and the trap damages with `Some(blow)`.

Replace `damage` with:

```rust
    /// Takes health from a target, honouring blocks, and handles the death that may follow.
    pub(super) fn damage(&mut self, source: Option<EntityId>, blow: Option<Blow>, target: EntityId, amount: f32) {
        // Clients are told of an attacker only while it is still in the world.
        let attacker = source.filter(|s| self.fighters.contains_key(s));
        let blow = blow.filter(|_| attacker.is_some());
        let Some(f) = self.fighters.get_mut(&target) else { return };
        if !f.targetable() {
            return;
        }
        let blocked = f.statuses.has(StatusKind::Block);
        let amount = if blocked { amount * BLOCK_FACTOR } else { amount };
        let amount = amount.round().max(1.0).min(f.hp.ceil());
        f.hp = (f.hp - amount).max(0.0);
        let (x, z, died) = (f.x, f.z, f.hp <= 0.0);
        let mut flags = 0;
        if blocked {
            flags |= HIT_BLOCKED;
        }
        if blow.is_some_and(|b| b.heavy) {
            flags |= HIT_HEAVY;
        }
        self.events.push(Event::Damage {
            target,
            attacker,
            source: blow.map(|b| b.skill),
            flags,
            amount: amount as u16,
            x,
            z,
        });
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
```

In `crates/game/src/world/mod.rs` change the helpers to `self.damage(Some(source), None, target, amount);` (`hit`) and `self.damage(None, None, id, amount);` (`strike`).

- [ ] **Step 6: Fix the old exact-match assertions**

These compare whole `Damage` events. Change each to the new shape, with the attacker the test already names and its slot 0 source:
- `crates/game/tests/combat.rs:70`: `Event::Damage { target: front, attacker: Some(knight), source: Some(SkillRef::Class { class: ClassId::Knight, slot: 0 }), flags: 0, amount: 14, x: 0.0, z: 2.0 }` (import `SkillRef`).
- `crates/game/tests/progression.rs:175` and `crates/game/tests/loot.rs:136`: read the surrounding test for the attacker's id and class and write the same shape. If the damage there comes from `w.hit(...)`, the source is `None` and `attacker` is `Some(that id)`.

Run: `cargo test -p fightworld-game`
Expected: PASS.

- [ ] **Step 7: Over the socket**

In `crates/server/tests/ws.rs`, inside `a_shot_hurts_another_player_and_everyone_hears_about_it`, replace the `heard_damage = ...` expression with:

```rust
                heard_damage = events.iter().any(|e| {
                    matches!(e, Event::Damage { target, attacker, source, amount: 13, .. }
                        if *target == knight_id
                            && *attacker == Some(mage_id)
                            && *source == Some(SkillRef::Class { class: ClassId::Mage, slot: 0 }))
                });
```

and add `SkillRef` to the file's protocol import.

Run: `cargo test -p fightworld-server --test ws a_shot_hurts`
Expected: PASS.

- [ ] **Step 8: Regenerate, typecheck, commit**

```bash
cargo test -p fightworld-protocol
cd client && npm run typecheck && cd ..
cargo fmt && cargo clippy --workspace --all-targets
git add crates client/src/protocol
git commit -m "Say who hit whom, with what, and whether it was heavy or blocked"
```

---

### Task 4: Healing is reported

**Files:**
- Modify: `crates/protocol/src/lib.rs` (`Event::Healed`, round-trip test)
- Modify: `crates/game/src/world/fighter.rs` (`healed`, `heal_clock`; `recover`)
- Modify: `crates/game/src/world/combat.rs` (`report_healing`)
- Modify: `crates/game/src/world/mod.rs` (tick order; `HEAL_REPORT_SECONDS` export)
- Modify: `crates/game/src/world/drops.rs:207-227` (`drink`)
- Modify: `crates/game/tests/feedback.rs`

**Interfaces:**
- Produces: `Event::Healed { target: EntityId, amount: u16, x: f32, z: f32 }`; `pub const HEAL_REPORT_SECONDS: f32 = 1.0` re-exported from `fightworld_game::world`.

- [ ] **Step 1: Write the failing tests**

Append to `crates/game/tests/feedback.rs` (add `use fightworld_game::world::Order;`, `use fightworld_game::items::defs::find;` and `PotionKind` to the protocol import):

```rust
/// The `Healed` amounts `who` received.
fn heals(events: &[Event], who: EntityId) -> Vec<u16> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Healed { target, amount, .. } if target == who => Some(amount),
            _ => None,
        })
        .collect()
}

fn hp(w: &World, id: EntityId) -> u16 {
    w.states().into_iter().find(|s| s.id == id).unwrap().hp
}

#[test]
fn regeneration_is_reported_about_once_a_second_and_adds_up() {
    let mut w = world();
    let druid = join(&mut w, ClassId::Druid, 0.0, 0.0, 0.0);
    w.strike(druid, 70.0);
    let before = hp(&w, druid);
    w.drain_events();
    // Healing Bloom: 9 a second for 5 seconds.
    act(&mut w, druid, Action::Skill3);
    let mut got = Vec::new();
    for _ in 0..(7.0 / 0.05) as u32 {
        w.tick();
        got.extend(heals(&w.drain_events(), druid));
    }
    let total: u32 = got.iter().map(|&a| u32::from(a)).sum();
    assert_eq!(total, u32::from(hp(&w, druid) - before));
    // One report per HEAL_REPORT_SECONDS of the 5-second bloom, and possibly one for the tail.
    assert!((5..=6).contains(&got.len()), "{got:?}");
}

#[test]
fn regeneration_at_full_health_reports_nothing() {
    let mut w = world();
    let druid = join(&mut w, ClassId::Druid, 0.0, 0.0, 0.0);
    act(&mut w, druid, Action::Skill3);
    run(&mut w, 6.0);
    assert!(heals(&w.drain_events(), druid).is_empty());
}

#[test]
fn a_potion_reports_what_it_healed() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    w.give(knight, find("health_potion").unwrap(), 1);
    w.strike(knight, 20.0);
    w.drain_events();
    w.order(knight, Order::UsePotion(PotionKind::Health));
    // A 50 potion, but only 20 were missing.
    assert_eq!(heals(&w.drain_events(), knight), vec![20]);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test -p fightworld-game --test feedback`
Expected: FAIL to compile: "no variant named `Healed`".

- [ ] **Step 3: Protocol**

Add to `Event` after `Damage`:

```rust
    /// Health came back: a potion, or healing over time summed over about a second.
    Healed {
        target: EntityId,
        amount: u16,
        x: f32,
        z: f32,
    },
```

and add `Event::Healed { target: 2, amount: 9, x: 1.0, z: 2.0 },` to `events_round_trip`.

- [ ] **Step 4: Tally and report**

In `crates/game/src/world/fighter.rs` add two fields to `Fighter` (initialised to `0.0` in `new`):

```rust
    /// Health regenerated and not yet reported.
    pub healed: f32,
    /// Seconds since that tally began.
    pub heal_clock: f32,
```

and make `recover` count what was actually gained:

```rust
        let before = self.hp;
        self.hp = (self.hp + self.statuses.tick(dt)).min(self.max_hp);
        self.healed += self.hp - before;
```

(replacing the single `self.hp = ...` line).

In `crates/game/src/world/combat.rs` add (with `HEAL_REPORT_SECONDS` imported from `super`):

```rust
    /// Tells clients about health regenerated, once a second and when the regeneration ends.
    pub(super) fn report_healing(&mut self) {
        for (&id, f) in &mut self.fighters {
            if f.healed <= 0.0 {
                continue;
            }
            f.heal_clock += TICK_DT;
            let regenerating = f.alive() && f.statuses.has(StatusKind::Regen(0.0));
            if f.heal_clock + 1e-4 >= HEAL_REPORT_SECONDS || !regenerating {
                let amount = f.healed.round();
                if amount >= 1.0 {
                    self.events.push(Event::Healed { target: id, amount: amount as u16, x: f.x, z: f.z });
                }
                f.healed = 0.0;
                f.heal_clock = 0.0;
            }
        }
    }
```

In `crates/game/src/world/mod.rs` add next to the other constants:

```rust
/// Healing over time is summed for this long into one `Healed` event.
pub const HEAL_REPORT_SECONDS: f32 = 1.0;
```

and in `tick`, call `self.report_healing();` right after `self.step_deployables();`.

In `crates/game/src/world/drops.rs` `drink`, replace the `PotionKind::Health` arm with:

```rust
            PotionKind::Health => {
                let before = f.hp;
                f.hp = (f.hp + amount).min(f.max_hp);
                let healed = (f.hp - before).round();
                if healed >= 1.0 {
                    self.events.push(Event::Healed { target: id, amount: healed as u16, x: f.x, z: f.z });
                }
            }
```

(If the borrow checker objects because `f` and `pilot` borrow `self`, collect `(x, z, healed)` into a local and push the event after the `match`, before `self.dirty.insert(id)`.)

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test -p fightworld-protocol && cargo test -p fightworld-game`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
cd client && npm run typecheck && cd ..
cargo fmt && cargo clippy --workspace --all-targets
git add crates client/src/protocol
git commit -m "Report healing from potions and from healing over time"
```

---

### Task 5: The cue table

**Files:**
- Create: `client/src/feel/cues.ts`, `client/src/feel/cues.test.ts`

**Interfaces:**
- Consumes: TS `SkillRef`, `ClassId`, `MonsterKind` from `client/src/protocol/`.
- Produces:
  - `interface SkillCue { shake: number; hitStop: number }`
  - `LIGHT`, `HEAVY`, `SLAM`: `SkillCue` presets (`{0, 0.05}`, `{0.35, 0.09}`, `{0.6, 0.09}`)
  - `CLASS_CUES: Record<ClassId, readonly [SkillCue, SkillCue, SkillCue, SkillCue, SkillCue]>`
  - `MONSTER_CUES: Record<MonsterKind, { attack: SkillCue; special: SkillCue }>`
  - `skillCue(ref: SkillRef | null): SkillCue` (falls back to `LIGHT`)
  - `BOSS_SHAKE = 0.6`: a cue at or above this shakes nearby players too.

- [ ] **Step 1: Write the failing test**

Create `client/src/feel/cues.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";
import { CLASS_CUES, HEAVY, LIGHT, MONSTER_CUES, SLAM, skillCue } from "./cues";

// The heavy moves of crates/game (SkillDef::heavy), by class and slot. Slot 4 is the dodge.
const HEAVY_SLOTS: Record<ClassId, number[]> = {
  Knight: [1, 2],
  Barbarian: [1, 2],
  Rogue: [1],
  Ranger: [1],
  Engineer: [2],
  Mage: [1, 2],
  Druid: [],
};
// Monsters whose basic attack is a heavy smash; every special is heavy.
const HEAVY_ATTACKS: MonsterKind[] = ["SkeletonGolem", "OrcBrute", "BlackKnight"];

describe("cues", () => {
  it("has a cue for every class slot and every monster move", () => {
    expect(Object.keys(CLASS_CUES)).toHaveLength(7);
    for (const cues of Object.values(CLASS_CUES)) expect(cues).toHaveLength(5);
    expect(Object.keys(MONSTER_CUES)).toHaveLength(11);
  });

  it("shakes for exactly the heavy moves", () => {
    for (const [cls, cues] of Object.entries(CLASS_CUES) as [ClassId, readonly unknown[]][]) {
      cues.forEach((_, slot) => {
        const cue = skillCue({ type: "Class", class: cls, slot });
        expect(cue.shake > 0, `${cls} slot ${slot}`).toBe(HEAVY_SLOTS[cls].includes(slot));
      });
    }
    for (const kind of Object.keys(MONSTER_CUES) as MonsterKind[]) {
      expect(skillCue({ type: "Monster", kind, special: true }).shake).toBeGreaterThan(0);
      expect(skillCue({ type: "Monster", kind, special: false }).shake > 0, kind).toBe(HEAVY_ATTACKS.includes(kind));
    }
  });

  it("gives the bosses' slams the strongest shake", () => {
    expect(skillCue({ type: "Monster", kind: "SkeletonGolem", special: true })).toBe(SLAM);
    expect(skillCue({ type: "Monster", kind: "BlackKnight", special: true })).toBe(SLAM);
    expect(HEAVY.shake).toBeLessThan(SLAM.shake);
  });

  it("falls back to a light cue for nothing or an unknown move", () => {
    expect(skillCue(null)).toBe(LIGHT);
    expect(skillCue({ type: "Class", class: "Knight", slot: 9 })).toBe(LIGHT);
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd client && npx vitest run src/feel/cues.test.ts`
Expected: FAIL: "Failed to resolve import ./cues".

- [ ] **Step 3: Write the table**

Create `client/src/feel/cues.ts`:

```ts
import type { ClassId } from "../protocol/ClassId";
import type { MonsterKind } from "../protocol/MonsterKind";
import type { SkillRef } from "../protocol/SkillRef";

/** How a move feels when it lands. Looks only: the server decides what a move does. */
export interface SkillCue {
  /** Camera trauma added when a heavy hit of this move involves the player (0 to 1). */
  shake: number;
  /** Seconds both fighters' animations hold when a hit involving the player lands. */
  hitStop: number;
}

export const LIGHT: SkillCue = { shake: 0, hitStop: 0.05 };
export const HEAVY: SkillCue = { shake: 0.35, hitStop: 0.09 };
/** A boss's slam: felt by players nearby, not only by the one it hits. */
export const SLAM: SkillCue = { shake: 0.6, hitStop: 0.09 };
/** Cues this strong shake every player within `SLAM_RADIUS`. */
export const BOSS_SHAKE = SLAM.shake;

type Kit = readonly [SkillCue, SkillCue, SkillCue, SkillCue, SkillCue];

/** Attack, skills 1-3 and dodge for each class; mirrors which moves crates/game marks heavy. */
export const CLASS_CUES: Record<ClassId, Kit> = {
  Knight: [LIGHT, HEAVY, HEAVY, LIGHT, LIGHT],
  Barbarian: [LIGHT, HEAVY, HEAVY, LIGHT, LIGHT],
  Rogue: [LIGHT, HEAVY, LIGHT, LIGHT, LIGHT],
  Ranger: [LIGHT, HEAVY, LIGHT, LIGHT, LIGHT],
  Engineer: [LIGHT, LIGHT, HEAVY, LIGHT, LIGHT],
  Mage: [LIGHT, HEAVY, HEAVY, LIGHT, LIGHT],
  Druid: [LIGHT, LIGHT, LIGHT, LIGHT, LIGHT],
};

export const MONSTER_CUES: Record<MonsterKind, { attack: SkillCue; special: SkillCue }> = {
  SkeletonMinion: { attack: LIGHT, special: HEAVY },
  SkeletonRogue: { attack: LIGHT, special: HEAVY },
  SkeletonWarrior: { attack: LIGHT, special: HEAVY },
  SkeletonMage: { attack: LIGHT, special: HEAVY },
  Necromancer: { attack: LIGHT, special: HEAVY },
  SkeletonGolem: { attack: HEAVY, special: SLAM },
  OrcRaider: { attack: LIGHT, special: HEAVY },
  OrcBrute: { attack: HEAVY, special: HEAVY },
  PlantWarrior: { attack: LIGHT, special: HEAVY },
  Werewolf: { attack: LIGHT, special: HEAVY },
  BlackKnight: { attack: HEAVY, special: SLAM },
};

/** The cue for a move; a light one when the move is unknown. */
export function skillCue(ref: SkillRef | null): SkillCue {
  if (!ref) return LIGHT;
  if (ref.type === "Class") return CLASS_CUES[ref.class]?.[ref.slot] ?? LIGHT;
  const cues = MONSTER_CUES[ref.kind];
  if (!cues) return LIGHT;
  return ref.special ? cues.special : cues.attack;
}
```

Check the `MonsterKind` names against `client/src/protocol/MonsterKind.ts`; the `Record` type makes `npm run typecheck` fail on any missing or misspelled kind. Monsters without a special keep `special: HEAVY`, which is never used.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cd client && npx vitest run src/feel/cues.test.ts && npm run typecheck`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add client/src/feel/cues.ts client/src/feel/cues.test.ts
git commit -m "Add the cue table: how hard each move shakes and holds"
```

---

### Task 6: Settings and their panel

**Files:**
- Create: `client/src/feel/settings.ts`, `client/src/feel/settings.test.ts`, `client/src/ui/settings.ts`
- Modify: `client/src/game/input.ts:28-51` (a `Settings` command on `KeyO`)
- Modify: `client/src/game/game.ts` (open, close and apply settings)
- Modify: `client/src/style.css` (panel and HUD button)
- Modify: `README.md` (controls)

**Interfaces:**
- Produces:
  - `interface Settings { shake: boolean; allNumbers: boolean }`
  - `defaultSettings(reducedMotion: boolean): Settings`
  - `loadSettings(store: SettingsStore | null, reducedMotion: boolean): Settings`
  - `saveSettings(store: SettingsStore | null, settings: Settings): void`
  - `browserStore(): SettingsStore | null`
  - `type SettingsStore = Pick<Storage, "getItem" | "setItem">`
  - `SETTINGS_KEY = "fightworld.settings"`
  - `createSettingsPanel(root: HTMLElement, initial: Settings, onChange: (s: Settings) => void): SettingsPanel` with `open: boolean`, `toggle(): boolean`, `close(): void`, `dispose(): void`
  - `GameCommand` gains `"Settings"`.

- [ ] **Step 1: Write the failing test**

Create `client/src/feel/settings.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { SETTINGS_KEY, type SettingsStore, defaultSettings, loadSettings, saveSettings } from "./settings";

function memory(initial: Record<string, string> = {}): SettingsStore & { data: Record<string, string> } {
  const data = { ...initial };
  return {
    data,
    getItem: (key) => data[key] ?? null,
    setItem: (key, value) => {
      data[key] = value;
    },
  };
}

describe("settings", () => {
  it("defaults to shake on and only my numbers, or shake off for reduced motion", () => {
    expect(defaultSettings(false)).toEqual({ shake: true, allNumbers: false });
    expect(defaultSettings(true)).toEqual({ shake: false, allNumbers: false });
  });

  it("round-trips through the store", () => {
    const store = memory();
    saveSettings(store, { shake: false, allNumbers: true });
    expect(loadSettings(store, false)).toEqual({ shake: false, allNumbers: true });
  });

  it("falls back to defaults for missing, corrupt or mistyped values", () => {
    expect(loadSettings(memory(), false)).toEqual(defaultSettings(false));
    expect(loadSettings(memory({ [SETTINGS_KEY]: "{not json" }), false)).toEqual(defaultSettings(false));
    expect(loadSettings(memory({ [SETTINGS_KEY]: '{"shake":"no","allNumbers":1}' }), true)).toEqual(
      defaultSettings(true),
    );
    expect(loadSettings(memory({ [SETTINGS_KEY]: '{"allNumbers":true}' }), false)).toEqual({
      shake: true,
      allNumbers: true,
    });
  });

  it("survives a store that is missing or throws", () => {
    const throwing: SettingsStore = {
      getItem: () => {
        throw new Error("blocked");
      },
      setItem: () => {
        throw new Error("blocked");
      },
    };
    expect(loadSettings(null, false)).toEqual(defaultSettings(false));
    expect(loadSettings(throwing, false)).toEqual(defaultSettings(false));
    expect(() => saveSettings(throwing, defaultSettings(false))).not.toThrow();
    expect(() => saveSettings(null, defaultSettings(false))).not.toThrow();
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd client && npx vitest run src/feel/settings.test.ts`
Expected: FAIL: "Failed to resolve import ./settings".

- [ ] **Step 3: Write the settings store**

Create `client/src/feel/settings.ts`:

```ts
/** Per-browser preferences. Conveniences only: losing them costs nothing but a click. */
export interface Settings {
  /** Shake the camera on heavy hits. */
  shake: boolean;
  /** Show damage numbers for every hit in view, not only hits involving the player. */
  allNumbers: boolean;
}

export type SettingsStore = Pick<Storage, "getItem" | "setItem">;

export const SETTINGS_KEY = "fightworld.settings";

export function defaultSettings(reducedMotion: boolean): Settings {
  return { shake: !reducedMotion, allNumbers: false };
}

/** The saved settings, each one checked; anything missing or odd keeps its default. */
export function loadSettings(store: SettingsStore | null, reducedMotion: boolean): Settings {
  const settings = defaultSettings(reducedMotion);
  let saved: unknown;
  try {
    const raw = store?.getItem(SETTINGS_KEY);
    saved = raw ? JSON.parse(raw) : null;
  } catch {
    return settings;
  }
  if (typeof saved !== "object" || saved === null) return settings;
  const s = saved as Record<string, unknown>;
  if (typeof s.shake === "boolean") settings.shake = s.shake;
  if (typeof s.allNumbers === "boolean") settings.allNumbers = s.allNumbers;
  return settings;
}

export function saveSettings(store: SettingsStore | null, settings: Settings): void {
  try {
    store?.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // A blocked store just forgets.
  }
}

/** The browser's `localStorage`, or null where it cannot be reached. */
export function browserStore(): SettingsStore | null {
  try {
    return window.localStorage;
  } catch {
    return null;
  }
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cd client && npx vitest run src/feel/settings.test.ts`
Expected: PASS.

- [ ] **Step 5: The panel**

Create `client/src/ui/settings.ts`:

```ts
import type { Settings } from "../feel/settings";

export interface SettingsPanel {
  readonly open: boolean;
  /** Opens or closes the panel; returns whether it is now open. */
  toggle(): boolean;
  close(): void;
  dispose(): void;
}

const OPTIONS: [keyof Settings, string][] = [
  ["shake", "Screen shake on heavy hits"],
  ["allNumbers", "Damage numbers for every hit, not just mine"],
];

/** Checkboxes for the player's preferences; every change is handed to `onChange` at once. */
export function createSettingsPanel(
  root: HTMLElement,
  initial: Settings,
  onChange: (settings: Settings) => void,
): SettingsPanel {
  const settings = { ...initial };
  const panel = document.createElement("div");
  panel.className = "settings-panel";
  panel.hidden = true;
  const title = document.createElement("h2");
  title.textContent = "Settings";
  panel.append(title);
  for (const [key, text] of OPTIONS) {
    const row = document.createElement("label");
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = settings[key];
    box.addEventListener("change", () => {
      settings[key] = box.checked;
      onChange({ ...settings });
    });
    row.append(box, document.createTextNode(text));
    panel.append(row);
  }
  const help = document.createElement("p");
  help.textContent = "O or click the world: close";
  panel.append(help);
  root.append(panel);

  return {
    get open() {
      return !panel.hidden;
    },
    toggle: () => {
      panel.hidden = !panel.hidden;
      return !panel.hidden;
    },
    close: () => {
      panel.hidden = true;
    },
    dispose: () => panel.remove(),
  };
}
```

Add to `client/src/style.css`, after the `.board-panel` rules:

```css
.settings-panel { position: absolute; top: 56px; left: 50%; transform: translateX(-50%); min-width: 320px; z-index: 3;
  background: rgba(255, 248, 231, 0.97); border: 3px solid #7a5230; border-radius: 14px; padding: 12px 16px; color: #4a3520; }
.settings-panel[hidden] { display: none; }
.settings-panel h2 { margin: 0 0 8px; font-size: 16px; color: #7a5230; }
.settings-panel label { display: flex; align-items: center; gap: 8px; padding: 4px 0; font-size: 14px; cursor: pointer; }
.settings-panel input[type="checkbox"] { width: 18px; height: 18px; margin: 0; accent-color: var(--grass-edge); }
.settings-panel p { margin: 8px 0 0; font-size: 12px; color: #a08a6a; }
.hud-settings { position: absolute; right: 16px; bottom: 16px; padding: 6px 12px; font: inherit; font-size: 13px; font-weight: 700;
  color: #fff8e7; background: rgba(42, 28, 18, 0.8); border: 2px solid #7a5230; border-radius: 10px; cursor: pointer; pointer-events: auto; }
```

- [ ] **Step 6: Wire the key, the button and the panel**

In `client/src/game/input.ts` add `| "Settings"` to the `GameCommand` union and `KeyO: "Settings",` to `KEY_COMMANDS`.

In `client/src/game/game.ts`:
- import `{ browserStore, loadSettings, saveSettings, type Settings }` from `"../feel/settings"` and `{ createSettingsPanel }` from `"../ui/settings"`;
- after `const log = createWorldLog(hudRoot);` add:

```ts
  const store = browserStore();
  let settings: Settings = loadSettings(store, window.matchMedia("(prefers-reduced-motion: reduce)").matches);
  const settingsPanel = createSettingsPanel(hudRoot, settings, (next) => {
    settings = next;
    saveSettings(store, next);
  });
  const settingsButton = document.createElement("button");
  settingsButton.className = "hud-settings";
  settingsButton.textContent = "Settings (O)";
  hudRoot.append(settingsButton);
```

- in `end`, add `settingsPanel.dispose();` and `settingsButton.remove();`;
- in `closeMenus` and `openMenu`, add `settingsPanel.close();` next to `panel.close(); shop.close();`;
- change `openMenu`'s parameter type to `{ toggle(): boolean }` (unchanged) and use it for the settings panel too;
- in `input.onCaptureClick` add `settingsPanel.close();`;
- in `input.onCommand` add `else if (command === "Settings") { if (settingsPanel.open) closeMenus(); else openMenu(settingsPanel); }`;
- after the `input.onCommand` assignment add `settingsButton.addEventListener("click", () => (settingsPanel.open ? closeMenus() : openMenu(settingsPanel)));`;
- in the frame, change `const menuOpen = panel.open || shop.open || chat.typing;` to `const menuOpen = panel.open || shop.open || settingsPanel.open || chat.typing;`.

`settings` is read by the hit feedback wired in Task 9.

- [ ] **Step 7: README**

In `README.md`'s controls list (search for "Tab" near the key list), add `O settings (screen shake, damage numbers)` in the same format as its neighbours.

- [ ] **Step 8: Check and commit**

Run: `cd client && npm run typecheck && npm test`
Expected: PASS.

```bash
git add client/src/feel/settings.ts client/src/feel/settings.test.ts client/src/ui/settings.ts client/src/game/input.ts client/src/game/game.ts client/src/style.css README.md
git commit -m "Add a settings panel for screen shake and damage numbers"
```

---

### Task 7: Hit feedback rules and camera shake

**Files:**
- Create: `client/src/feel/hits.ts`, `client/src/feel/hits.test.ts`, `client/src/feel/shake.ts`, `client/src/feel/shake.test.ts`

**Interfaces:**
- Consumes: `skillCue`, `BOSS_SHAKE` (Task 5); `Settings` (Task 6); TS `Event`.
- Produces:
  - `HIT = { heavy: 1, blocked: 2, stagger: 4, knockback: 8 }` (mirrors `HIT_*`)
  - `SLAM_RADIUS = 15`
  - `type DamageEvent = Extract<Event, { type: "Damage" }>`, `type HealedEvent = Extract<Event, { type: "Healed" }>`
  - `type NumberStyle = "dealt" | "dealt-heavy" | "taken" | "blocked" | "other" | "heal"`
  - `interface HitNumber { text: string; style: NumberStyle }`
  - `type Reaction = "flinch" | "block" | "stagger"`
  - `interface HitFeedback { number: HitNumber | null; flash: number; react: Reaction; freeze: { ids: number[]; seconds: number } | null; shake: number }`
  - `hitFeedback(e: DamageEvent, me: number, settings: Settings, distanceToMe: number): HitFeedback`
  - `healNumber(e: HealedEvent, me: number, settings: Settings): HitNumber | null`
  - `FLASH_WHITE = 0xffffff`, `FLASH_GREY = 0x8a8a8a`
  - `class Shake { add(amount: number): void; update(dt: number, time: number): { x: number; y: number }; get trauma(): number }`, `MAX_SHAKE_OFFSET = 0.35`

- [ ] **Step 1: Write the failing tests**

Create `client/src/feel/hits.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { HEAVY, LIGHT, SLAM } from "./cues";
import { type DamageEvent, FLASH_GREY, FLASH_WHITE, HIT, SLAM_RADIUS, healNumber, hitFeedback } from "./hits";
import { defaultSettings } from "./settings";

const ME = 1;
const mine = defaultSettings(false);
const everything = { ...mine, allNumbers: true };
const calm = { ...mine, shake: false };

function damage(over: Partial<DamageEvent>): DamageEvent {
  return {
    type: "Damage",
    target: 2,
    attacker: ME,
    source: { type: "Class", class: "Knight", slot: 0 },
    flags: 0,
    amount: 14,
    x: 0,
    z: 0,
    ...over,
  };
}

describe("hitFeedback", () => {
  it("styles my hits as dealt, heavy ones bigger", () => {
    expect(hitFeedback(damage({}), ME, mine, 0).number).toEqual({ text: "14", style: "dealt" });
    const heavy = hitFeedback(damage({ flags: HIT.heavy, source: { type: "Class", class: "Knight", slot: 2 } }), ME, mine, 0);
    expect(heavy.number).toEqual({ text: "14", style: "dealt-heavy" });
  });

  it("styles hits on me as taken and blocked hits as blocked", () => {
    expect(hitFeedback(damage({ target: ME, attacker: 7 }), ME, mine, 0).number?.style).toBe("taken");
    expect(hitFeedback(damage({ target: ME, attacker: 7, flags: HIT.blocked }), ME, mine, 0).number?.style).toBe("blocked");
    expect(hitFeedback(damage({ flags: HIT.blocked }), ME, mine, 0).number?.style).toBe("blocked");
  });

  it("shows others' hits only when asked to", () => {
    const theirs = damage({ attacker: 5, target: 6 });
    expect(hitFeedback(theirs, ME, mine, 3).number).toBeNull();
    expect(hitFeedback(theirs, ME, everything, 3).number).toEqual({ text: "14", style: "other" });
  });

  it("flashes white, or grey when blocked", () => {
    expect(hitFeedback(damage({}), ME, mine, 0).flash).toBe(FLASH_WHITE);
    expect(hitFeedback(damage({ flags: HIT.blocked }), ME, mine, 0).flash).toBe(FLASH_GREY);
  });

  it("reacts by flinching, bracing when blocked and reeling when staggered", () => {
    expect(hitFeedback(damage({}), ME, mine, 0).react).toBe("flinch");
    expect(hitFeedback(damage({ flags: HIT.blocked }), ME, mine, 0).react).toBe("block");
    expect(hitFeedback(damage({ flags: HIT.stagger | HIT.heavy }), ME, mine, 0).react).toBe("stagger");
  });

  it("holds both fighters for the cue's time only when I am involved", () => {
    expect(hitFeedback(damage({}), ME, mine, 0).freeze).toEqual({ ids: [2, ME], seconds: LIGHT.hitStop });
    expect(hitFeedback(damage({ target: ME, attacker: 9, flags: HIT.heavy, source: { type: "Class", class: "Barbarian", slot: 2 } }), ME, mine, 0).freeze).toEqual({
      ids: [ME, 9],
      seconds: HEAVY.hitStop,
    });
    expect(hitFeedback(damage({ attacker: 5, target: 6 }), ME, mine, 2).freeze).toBeNull();
  });

  it("holds only the target when the attacker is unknown", () => {
    expect(hitFeedback(damage({ target: ME, attacker: null, source: null }), ME, mine, 0).freeze).toEqual({
      ids: [ME],
      seconds: LIGHT.hitStop,
    });
  });

  it("shakes only for heavy hits involving me, or a boss slam nearby, and never when turned off", () => {
    const slam = { type: "Monster", kind: "SkeletonGolem", special: true } as const;
    expect(hitFeedback(damage({}), ME, mine, 0).shake).toBe(0);
    expect(hitFeedback(damage({ flags: HIT.heavy, source: { type: "Class", class: "Knight", slot: 2 } }), ME, mine, 0).shake).toBe(HEAVY.shake);
    const nearby = damage({ attacker: 40, target: 6, flags: HIT.heavy, source: slam });
    expect(hitFeedback(nearby, ME, mine, 0).shake).toBeCloseTo(SLAM.shake);
    expect(hitFeedback(nearby, ME, mine, SLAM_RADIUS / 2).shake).toBeCloseTo(SLAM.shake / 2);
    expect(hitFeedback(nearby, ME, mine, SLAM_RADIUS + 1).shake).toBe(0);
    expect(hitFeedback(damage({ flags: HIT.heavy, source: slam, target: ME, attacker: 40 }), ME, calm, 0).shake).toBe(0);
    // A heavy move's hit by someone else, far from a boss, does not shake me.
    expect(hitFeedback(damage({ attacker: 5, target: 6, flags: HIT.heavy, source: { type: "Class", class: "Knight", slot: 2 } }), ME, mine, 1).shake).toBe(0);
  });
});

describe("healNumber", () => {
  const heal = { type: "Healed", target: ME, amount: 9, x: 0, z: 0 } as const;
  it("shows my healing in green, and others' only when asked", () => {
    expect(healNumber(heal, ME, mine)).toEqual({ text: "+9", style: "heal" });
    expect(healNumber({ ...heal, target: 3 }, ME, mine)).toBeNull();
    expect(healNumber({ ...heal, target: 3 }, ME, everything)).toEqual({ text: "+9", style: "heal" });
  });
});
```

Create `client/src/feel/shake.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { MAX_SHAKE_OFFSET, Shake } from "./shake";

describe("Shake", () => {
  it("does nothing at rest", () => {
    expect(new Shake().update(0.016, 1)).toEqual({ x: 0, y: 0 });
  });

  it("caps trauma at 1 however many hits stack", () => {
    const s = new Shake();
    for (let i = 0; i < 10; i++) s.add(0.6);
    expect(s.trauma).toBe(1);
    const o = s.update(0, 0.37);
    expect(Math.abs(o.x)).toBeLessThanOrEqual(MAX_SHAKE_OFFSET);
    expect(Math.abs(o.y)).toBeLessThanOrEqual(MAX_SHAKE_OFFSET);
  });

  it("settles within a second", () => {
    const s = new Shake();
    s.add(1);
    for (let i = 0; i < 60; i++) s.update(1 / 60, i / 60);
    expect(s.trauma).toBe(0);
    expect(s.update(1 / 60, 1)).toEqual({ x: 0, y: 0 });
  });

  it("ignores negative or zero amounts", () => {
    const s = new Shake();
    s.add(-1);
    s.add(0);
    expect(s.trauma).toBe(0);
  });
});
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cd client && npx vitest run src/feel/hits.test.ts src/feel/shake.test.ts`
Expected: FAIL: "Failed to resolve import ./hits" and "./shake".

- [ ] **Step 3: Write `hits.ts`**

Create `client/src/feel/hits.ts`:

```ts
import type { Event } from "../protocol/Event";
import { BOSS_SHAKE, skillCue } from "./cues";
import type { Settings } from "./settings";

// Mirrors the HIT_* constants in crates/protocol/src/lib.rs.
export const HIT = { heavy: 1, blocked: 2, stagger: 4, knockback: 8 } as const;

/** Boss slams shake players this close (metres), fading to nothing at the edge. */
export const SLAM_RADIUS = 15;
export const FLASH_WHITE = 0xffffff;
export const FLASH_GREY = 0x8a8a8a;

export type DamageEvent = Extract<Event, { type: "Damage" }>;
export type HealedEvent = Extract<Event, { type: "Healed" }>;
export type NumberStyle = "dealt" | "dealt-heavy" | "taken" | "blocked" | "other" | "heal";
export interface HitNumber {
  text: string;
  style: NumberStyle;
}
export type Reaction = "flinch" | "block" | "stagger";

/** Everything a hit should look like on this client. */
export interface HitFeedback {
  number: HitNumber | null;
  /** Colour of the target's flash. */
  flash: number;
  react: Reaction;
  /** Entities whose animation holds, and for how long; only when the player is involved. */
  freeze: { ids: number[]; seconds: number } | null;
  /** Camera trauma to add. */
  shake: number;
}

function numberStyle(e: DamageEvent, me: number, all: boolean): NumberStyle | null {
  const blocked = (e.flags & HIT.blocked) !== 0;
  if (e.target === me) return blocked ? "blocked" : "taken";
  if (e.attacker === me) return blocked ? "blocked" : (e.flags & HIT.heavy) !== 0 ? "dealt-heavy" : "dealt";
  return all ? "other" : null;
}

/** How a hit shows, given who this client is and how far the hit landed from them. */
export function hitFeedback(e: DamageEvent, me: number, settings: Settings, distanceToMe: number): HitFeedback {
  const cue = skillCue(e.source);
  const involved = e.target === me || e.attacker === me;
  const blocked = (e.flags & HIT.blocked) !== 0;
  const heavy = (e.flags & HIT.heavy) !== 0;
  const style = numberStyle(e, me, settings.allNumbers);

  let shake = 0;
  if (settings.shake && heavy) {
    if (involved) shake = cue.shake;
    else if (cue.shake >= BOSS_SHAKE && distanceToMe < SLAM_RADIUS) shake = cue.shake * (1 - distanceToMe / SLAM_RADIUS);
  }

  const ids = [e.target, ...(e.attacker !== null ? [e.attacker] : [])];
  return {
    number: style ? { text: String(e.amount), style } : null,
    flash: blocked ? FLASH_GREY : FLASH_WHITE,
    react: (e.flags & HIT.stagger) !== 0 ? "stagger" : blocked ? "block" : "flinch",
    freeze: involved ? { ids, seconds: cue.hitStop } : null,
    shake,
  };
}

/** The green number for healing, if this client should see it. */
export function healNumber(e: HealedEvent, me: number, settings: Settings): HitNumber | null {
  return e.target === me || settings.allNumbers ? { text: `+${e.amount}`, style: "heal" } : null;
}
```

- [ ] **Step 4: Write `shake.ts`**

Create `client/src/feel/shake.ts`:

```ts
/** The largest camera offset, in metres, at full trauma. */
export const MAX_SHAKE_OFFSET = 0.35;
/** Trauma lost per second; full trauma settles within a second. */
const DECAY = 1.4;

/**
 * Camera shake as decaying trauma: hits add trauma, time takes it away, and the
 * offset grows with its square so small hits barely move the view.
 */
export class Shake {
  private amount = 0;

  get trauma(): number {
    return this.amount;
  }

  add(amount: number): void {
    if (amount > 0) this.amount = Math.min(1, this.amount + amount);
  }

  /** Advances by `dt` seconds and returns the offset along the camera's right and up at `time` seconds. */
  update(dt: number, time: number): { x: number; y: number } {
    this.amount = Math.max(0, this.amount - DECAY * dt);
    if (this.amount === 0) return { x: 0, y: 0 };
    const size = this.amount * this.amount * MAX_SHAKE_OFFSET;
    // Two incommensurate wobbles per axis: cheap, smooth and never repeating visibly.
    const x = (Math.sin(time * 61) * 0.6 + Math.sin(time * 37 + 1.3) * 0.4) * size;
    const y = (Math.sin(time * 53 + 2.1) * 0.6 + Math.sin(time * 29 + 0.4) * 0.4) * size;
    return { x, y };
  }
}
```

- [ ] **Step 5: Run tests to verify they pass**

Run: `cd client && npx vitest run src/feel && npm run typecheck`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add client/src/feel/hits.ts client/src/feel/hits.test.ts client/src/feel/shake.ts client/src/feel/shake.test.ts
git commit -m "Decide how each hit shows, and add a capped camera shake"
```

---

### Task 8: Views flash, hold and flinch

**Files:**
- Create: `client/src/render/reactions.ts`, `client/src/render/reactions.test.ts`
- Modify: `client/src/render/entityView.ts`, `client/src/render/characters.ts`, `client/src/render/clips.ts`

**Interfaces:**
- Consumes: `Reaction` (Task 7).
- Produces:
  - `EntityView` gains `flash(color: number): void`, `freeze(seconds: number): void`, `react(reaction: Reaction): void`.
  - `HIT_CLIPS = ["Hit_A", "Melee_Block_Hit"]` required on both rigs; `Hit_B` used when present.
  - `isUpperBody(trackName: string): boolean`, `upperBodyAdditive(clip: THREE.AnimationClip): THREE.AnimationClip`, `consumeFreeze(frozen: number, dt: number): { frozen: number; play: number }`, `flashLevel(left: number): number`, `FLASH_SECONDS = 0.08`.

- [ ] **Step 1: Write the failing test**

Create `client/src/render/reactions.test.ts`:

```ts
import * as THREE from "three";
import { describe, expect, it } from "vitest";
import { FLASH_SECONDS, consumeFreeze, flashLevel, isUpperBody, upperBodyAdditive } from "./reactions";

describe("isUpperBody", () => {
  it("keeps the spine, arms, hands and head and drops hips and legs", () => {
    // GLTFLoader strips the dots from KayKit bone names: "upperarm.l" arrives as "upperarml".
    for (const bone of ["spine", "chest", "head", "upperarml", "lowerarmr", "wristl", "handr", "handslotl"]) {
      expect(isUpperBody(`${bone}.quaternion`), bone).toBe(true);
    }
    for (const bone of ["hips", "root", "upperlegl", "lowerlegr", "footl", "toesr"]) {
      expect(isUpperBody(`${bone}.quaternion`), bone).toBe(false);
    }
  });
});

describe("upperBodyAdditive", () => {
  it("keeps only upper-body tracks and blends additively", () => {
    const q = new THREE.QuaternionKeyframeTrack("chest.quaternion", [0, 0.5], [0, 0, 0, 1, 0, 0.1, 0, 0.995]);
    const leg = new THREE.QuaternionKeyframeTrack("upperlegl.quaternion", [0, 0.5], [0, 0, 0, 1, 0.1, 0, 0, 0.995]);
    const hips = new THREE.VectorKeyframeTrack("hips.position", [0, 0.5], [0, 1, 0, 0, 0.9, 0]);
    const out = upperBodyAdditive(new THREE.AnimationClip("Hit_A", 0.5, [q, leg, hips]));
    expect(out.tracks.map((t) => t.name)).toEqual(["chest.quaternion"]);
    expect(out.blendMode).toBe(THREE.AdditiveAnimationBlendMode);
    // The first frame becomes the rest pose: no change at the start.
    expect(Array.from(out.tracks[0]!.values.slice(0, 4))).toEqual([0, 0, 0, 1]);
  });
});

describe("consumeFreeze", () => {
  it("holds the animation while frozen and plays the rest of the frame", () => {
    expect(consumeFreeze(0, 0.016)).toEqual({ frozen: 0, play: 0.016 });
    expect(consumeFreeze(0.05, 0.016)).toEqual({ frozen: 0.05 - 0.016, play: 0 });
    const end = consumeFreeze(0.01, 0.016);
    expect(end.frozen).toBe(0);
    expect(end.play).toBeCloseTo(0.006);
  });
});

describe("flashLevel", () => {
  it("fades from full to nothing over the flash", () => {
    expect(flashLevel(FLASH_SECONDS)).toBe(1);
    expect(flashLevel(FLASH_SECONDS / 2)).toBeCloseTo(0.5);
    expect(flashLevel(0)).toBe(0);
    expect(flashLevel(-1)).toBe(0);
  });
});
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cd client && npx vitest run src/render/reactions.test.ts`
Expected: FAIL: "Failed to resolve import ./reactions".

- [ ] **Step 3: Write `reactions.ts`**

Create `client/src/render/reactions.ts`:

```ts
import * as THREE from "three";

/** How long a hit flash lasts, in seconds. */
export const FLASH_SECONDS = 0.08;

/** Bones above the hips, by the names GLTFLoader gives them (dots removed). */
const UPPER_BONES = ["spine", "chest", "head", "upperarm", "lowerarm", "wrist", "hand"];

/** Whether an animation track moves a bone above the hips. */
export function isUpperBody(trackName: string): boolean {
  const bone = trackName.split(".")[0] ?? "";
  return UPPER_BONES.some((prefix) => bone.startsWith(prefix));
}

/** The clip's upper-body motion as a change from its first frame, to play on top of whatever else runs. */
export function upperBodyAdditive(clip: THREE.AnimationClip): THREE.AnimationClip {
  const tracks = clip.tracks.filter((t) => isUpperBody(t.name)).map((t) => t.clone());
  const upper = new THREE.AnimationClip(`${clip.name}_upper`, clip.duration, tracks);
  return THREE.AnimationUtils.makeClipAdditive(upper);
}

/** Splits a frame's `dt` between holding still (hit-stop) and playing on. */
export function consumeFreeze(frozen: number, dt: number): { frozen: number; play: number } {
  const held = Math.min(frozen, dt);
  return { frozen: frozen - held, play: dt - held };
}

/** Flash brightness with `left` seconds of the flash to go. */
export function flashLevel(left: number): number {
  return Math.max(0, Math.min(1, left / FLASH_SECONDS));
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cd client && npx vitest run src/render/reactions.test.ts`
Expected: PASS.

- [ ] **Step 5: Teach the views**

In `client/src/render/entityView.ts`, import `type { Reaction } from "../feel/hits"` and add to `EntityView`:

```ts
  /** Lights up for a moment in `color`, as when struck. */
  flash(color: number): void;
  /** Holds the animation still for `seconds` (hit-stop); the longest request wins. */
  freeze(seconds: number): void;
  /** Shows being hit: a flinch or brace over the current animation, or a full stagger. */
  react(reaction: Reaction): void;
```

In `client/src/render/clips.ts` add:

```ts
/** Hit reactions, present on both rigs; `Hit_B` is used too where the rig has it. */
export const HIT_CLIPS = ["Hit_A", "Melee_Block_Hit"];
```

and change `requiredClips` to `return [IDLE, RUN, DEATH, ...HIT_CLIPS, ...Object.values(actions)];`.

In `client/src/render/characters.ts`:
- import `* as THREE` (already), `{ FLASH_SECONDS, consumeFreeze, flashLevel, upperBodyAdditive }` from `"./reactions"`, `type { Reaction }` from `"../feel/hits"`, and `HIT_CLIPS` is not needed here;
- add a module-level cache and helper:

```ts
/** Upper-body additive versions of the hit clips, made once per clip set. */
const additiveCache = new WeakMap<Map<string, THREE.AnimationClip>, Map<string, THREE.AnimationClip>>();
function additive(clips: Map<string, THREE.AnimationClip>, name: string): THREE.AnimationClip | undefined {
  let made = additiveCache.get(clips);
  if (!made) {
    made = new Map();
    additiveCache.set(clips, made);
  }
  let clip = made.get(name);
  if (!clip) {
    const source = clips.get(name);
    if (!source) return undefined;
    clip = upperBodyAdditive(source);
    made.set(name, clip);
  }
  return clip;
}
/** Additive reactions play this much faster than authored, so they read as a jolt. */
const REACT_SPEED = 1.6;
```

- add fields to `CharacterView`:

```ts
  /** This view's own materials, so a flash lights this character only. */
  private materials: THREE.MeshStandardMaterial[] = [];
  private flashLeft = 0;
  private frozen = 0;
```

- at the end of the constructor, give the view its own materials:

```ts
    model.traverse((node) => {
      if (!(node instanceof THREE.Mesh)) return;
      const own = (node.material as THREE.MeshStandardMaterial).clone();
      node.material = own;
      this.materials.push(own);
    });
```

- add the methods:

```ts
  flash(color: number): void {
    for (const m of this.materials) m.emissive.setHex(color);
    this.flashLeft = FLASH_SECONDS;
  }

  freeze(seconds: number): void {
    this.frozen = Math.max(this.frozen, seconds);
  }

  react(reaction: Reaction): void {
    if (this.dead) return;
    if (reaction === "stagger") {
      this.overlayWith("Hit_A", QUICK_FADE, null);
      return;
    }
    const names = reaction === "block" ? ["Melee_Block_Hit"] : this.clips.has("Hit_B") ? ["Hit_A", "Hit_B"] : ["Hit_A"];
    const clip = additive(this.clips, names[Math.floor(Math.random() * names.length)]!);
    if (!clip) return;
    const action = this.mixer.clipAction(clip, undefined, THREE.AdditiveAnimationBlendMode);
    action.setLoop(THREE.LoopOnce, 1);
    action.timeScale = REACT_SPEED;
    action.reset().play();
  }
```

- replace `update` with:

```ts
  update(dt: number): void {
    const { frozen, play } = consumeFreeze(this.frozen, dt);
    this.frozen = frozen;
    this.mixer.update(play);
    this.flashLeft = Math.max(0, this.flashLeft - dt);
    const level = flashLevel(this.flashLeft);
    for (const m of this.materials) m.emissiveIntensity = level;
  }
```

The `finished` listener only reacts to `this.overlay`, so a finished additive reaction is ignored and simply stops at its last frame with weight 1; to keep that last frame from sticking, add at the top of that listener: `if (e.action.blendMode === THREE.AdditiveAnimationBlendMode) { e.action.stop(); return; }`.

- [ ] **Step 6: Check**

Run: `cd client && npm run typecheck && npm test`
Expected: PASS. `npc` views also get the methods because they are `CharacterView`s.

- [ ] **Step 7: Commit**

```bash
git add client/src/render/reactions.ts client/src/render/reactions.test.ts client/src/render/entityView.ts client/src/render/characters.ts client/src/render/clips.ts
git commit -m "Let fighters flash, hold still and flinch when hit"
```

---

### Task 9: Wire hits into the game

**Files:**
- Modify: `client/src/game/game.ts` (event handling, frame)
- Modify: `client/src/render/scene.ts` (`follow` takes a shake offset)
- Modify: `client/src/ui/overlay.ts` (`number()` replaces `damage()`)
- Modify: `client/src/style.css` (number styles)

**Interfaces:**
- Consumes: `hitFeedback`, `healNumber`, `HitNumber` (Task 7), `Shake` (Task 7), view methods (Task 8), `settings` (Task 6).
- Produces: `GameScene.follow(x: number, z: number, shake?: { x: number; y: number }): void`; `Overlay.number(n: HitNumber, at: ScreenPoint): void`.

- [ ] **Step 1: Camera offset**

In `client/src/render/scene.ts`, change the `follow` member of the `GameScene` interface to `follow(x: number, z: number, shake?: { x: number; y: number }): void;` and in its implementation, after `camera.lookAt(x, look, z);`, add:

```ts
      if (shake) {
        // Along the camera's own right and up, so the view jolts without turning.
        camera.translateX(shake.x);
        camera.translateY(shake.y);
      }
```

(keep the existing `camera.updateMatrixWorld();` after it).

- [ ] **Step 2: Styled numbers**

In `client/src/ui/overlay.ts`, import `type { HitNumber } from "../feel/hits"`, change `float` to return the element it made (or `null` when not visible), and replace `damage()` with:

```ts
  /** A damage or healing number, styled by who it concerns; blocked hits carry a shield. */
  number(n: HitNumber, at: ScreenPoint): void {
    const el = this.float(n.text, at, `hit ${n.style}`);
    if (el && n.style === "blocked") el.prepend(shieldIcon());
  }
```

with `float`'s new body ending `this.layer.append(el); return el;` and returning `null` early when `!at.visible` (signature `float(text: string, at: ScreenPoint, className: string): HTMLElement | null`), and add:

```ts
const SVG = "http://www.w3.org/2000/svg";
function shieldIcon(): SVGSVGElement {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("aria-hidden", "true");
  const path = document.createElementNS(SVG, "path");
  path.setAttribute("d", "M8 1 L14 3 V8 C14 11.5 11.4 14 8 15 C4.6 14 2 11.5 2 8 V3 Z");
  svg.append(path);
  return svg;
}
```

In `client/src/style.css`, replace the `.damage { ... }` rule with (keep `@keyframes damage-rise`):

```css
.hit {
  position: absolute; transform: translate(-50%, -50%); font-weight: 700; font-size: 20px; pointer-events: none;
  text-shadow: 0 1px 2px #000, 0 0 3px #000; animation: damage-rise 0.8s ease-out forwards; white-space: nowrap;
}
.hit.dealt { color: #fff3c4; }
.hit.dealt-heavy { color: var(--sunny); font-size: 28px; }
.hit.taken { color: #ff6b5e; }
.hit.blocked { color: #c9c9c9; }
.hit.blocked svg { width: 0.8em; height: 0.8em; margin-right: 3px; vertical-align: -0.05em; fill: currentColor; }
.hit.other { color: #e8e1d0; font-size: 15px; opacity: 0.85; }
.hit.heal { color: var(--grass); }
```

(Copy any other declarations the old `.damage` rule had that are not listed here.)

- [ ] **Step 3: Handle the events**

In `client/src/game/game.ts`:
- import `{ hitFeedback, healNumber, type DamageEvent }` from `"../feel/hits"` and `{ Shake }` from `"../feel/shake"`;
- next to `let effects` add `const shake = new Shake();`;
- replace the `"Damage"` case of `handleEvent` with:

```ts
      case "Damage":
        showHit(event);
        break;
      case "Healed":
        if (world) {
          const n = healNumber(event, myId, settings);
          if (n) overlay.number(n, world.toScreen(event.x, world.heightAt(event.x, event.z) + DAMAGE_HEIGHT, event.z));
        }
        break;
```

- above `handleEvent` add:

```ts
  /** Flash, flinch, hit-stop, shake and number for one hit; anyone this client cannot see is skipped. */
  const showHit = (event: DamageEvent) => {
    if (!world) return;
    const me = entities.get(myId);
    const distance = me ? Math.hypot(event.x - me.x, event.z - me.z) : Number.POSITIVE_INFINITY;
    const feel = hitFeedback(event, myId, settings, distance);
    const target = entities.get(event.target);
    target?.view.flash(feel.flash);
    target?.view.react(feel.react);
    if (feel.freeze) for (const id of feel.freeze.ids) entities.get(id)?.view.freeze(feel.freeze.seconds);
    shake.add(feel.shake);
    if (feel.number) {
      overlay.number(feel.number, world.toScreen(event.x, world.heightAt(event.x, event.z) + DAMAGE_HEIGHT, event.z));
    }
  };
```

- in `frame`, replace `world.follow(p.x, p.z);` with `world.follow(p.x, p.z, shake.update(frameDt, now / 1000));`.

- [ ] **Step 4: Check**

Run: `cd client && npm run typecheck && npm test && npm run build`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add client/src/game/game.ts client/src/render/scene.ts client/src/ui/overlay.ts client/src/style.css
git commit -m "Show every hit: flash, flinch, hit-stop, shake and styled numbers"
```

---

### Task 10: Verify

**Files:** none changed unless a check fails.

- [ ] **Step 1: Full checks**

Run:

```bash
cargo fmt --check && cargo clippy --workspace --all-targets && cargo test --workspace
cd client && npm run typecheck && npm test && npm run build
```

Expected: all PASS, no clippy warnings.

- [ ] **Step 2: Playtest in the Browser pane**

Start the stack with `docker compose up --build` (or the project's dev setup from the README with `DEV_LOGIN=true`), then open `http://localhost:8080` and `http://127.0.0.1:8080` in two Browser pane tabs, each signed in with dev login. Make a Knight in one and a Mage in the other, and check:

- Hitting the other player: they flash white, flinch without their run or attack stopping, both fighters hold for a blink, and a white-gold number rises. The victim's tab shows a red number.
- Whirlwind or Shield Bash: a bigger gold number and a short camera shake in both tabs; a basic Slash does not shake.
- Knight blocks (Skill 3) and is hit: grey flash, a brace, and a grey number with a shield in both tabs.
- Druid or a potion: green "+N" numbers, about one per second while Healing Bloom runs.
- O opens Settings; turning off shake stops the shake; turning on "every hit" shows grey numbers for fights between monsters and the other player; both choices survive a reload.
- A Skeleton Golem's Slam within 15 m shakes the camera even when it hits someone else.
- Nameplates say "Rooted", "Slowed" or "Healing" at the right times.
- The browser console has no errors.

Take a screenshot of a blocked hit and of a heavy hit's number for the record.

- [ ] **Step 3: Commit any fixes**

Fixes found here follow the same test-first steps as the task they belong to, then:

```bash
git add -A
git commit -m "Fix what the Plan 10 playtest found"
```
