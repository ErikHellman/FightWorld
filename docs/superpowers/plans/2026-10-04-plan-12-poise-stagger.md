# FightWorld Plan 12: Poise and Stagger — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Chosen for this plan:** native execution (superpowers:executing-plans) in one session, then one fresh whole-branch review.

**Goal:** Hard hits break a fighter's poise and stagger it, heavy hits push the target back, a Knight's Shield Bash charges in and its Block stops projectiles from the front, and a monster's swing commits to its aim once it starts winding up.

**Architecture:** All rules live in `crates/game` and are built test-first. A pure `Poise` meter (`combat/poise.rs`) and a pure `first_contact` ray test (`combat/geometry.rs`) carry the arithmetic. `World::damage` hands every landing blow to `Fighter::batter`, which takes poise, starts a stagger (a new `StatusKind::Stagger`) and a push (a new `Fighter::knock`, stepped each tick through the usual collision). The protocol already has `FLAG_STAGGERED`, `HIT_STAGGER` and `HIT_KNOCKBACK` from Plan 10, so the client needs only the motion fixture and one label.

**Tech Stack:** Rust 2024 (`fightworld-game`, `fightworld-protocol` with `ts-rs`, `fightworld-server` socket tests), TypeScript + Vitest for the fixture replay and the hit label.

**Spec:** `docs/superpowers/specs/2026-10-04-fightworld-iteration-2-fight-feel-design.md` (sections "Combat depth", "Testing"; Implementation order step 12: "poise, stagger, knockback, Block changes, committed monster attacks, the Knight's charge and frontal block; the motion fixture gains the charge").

## Context

Plans 1–11 are merged. The fight rules today, all in `crates/game/src/`:

- `world/combat.rs` `World::damage(attacker, blow: Option<Blow>, target, amount)`: applies `BLOCK_FACTOR` (0.3) while the target has `StatusKind::Block`, pushes `Event::Damage` with `HIT_BLOCKED` and `HIT_HEAVY`. It is called from `World::apply` (arcs, novas), `explode`, `step_projectiles` (direct hits) and `step_deployables` (traps), and with `None` from the test helpers `World::hit` and `World::strike`.
- `world/fighter.rs`: `Blow { skill, heavy }` travels from the press (`begin`) to wherever damage lands. `Fighter::interrupt` drops the wind-up, the dash and the remembered press; `World::afflict` calls it for a stun. `begin` refuses while stunned, and a rooted fighter's dash or teleport. `advance_actions` steps a dash and fires a due wind-up.
- `world/monsters.rs` `step_monster`: turns to face the target every tick unless stunned or dashing, walks (at 0 while its swing locks it: monster `lock_move` is 0), then starts its special or attack. The swing's `Job` already uses `action_facing`, fixed at the press, so a sidestep already avoids it. Only the drawn facing keeps turning.
- `world/mod.rs` `World::tick`: every fighter steps in id order (`step_player` / `step_monster`), collecting due effects as `Job`s, which are applied after everyone has stepped.
- `combat/defs.rs` holds every class kit and `DODGE`; `monsters/defs.rs` every monster. `SkillDef.heavy` already marks the spec's heavy moves (`combat_parts.rs` `exactly_the_listed_moves_are_heavy`).
- The protocol has `FLAG_STAGGERED` (256), `HIT_STAGGER` (4) and `HIT_KNOCKBACK` (8), never set yet. The client already refuses to predict a press while `FLAG_STAGGERED` is set (`client/src/game/actions.ts` `HELD`), interrupts its predicted move on it (`game.ts`), plays a full-body reaction on `HIT_STAGGER` (`feel/hits.ts`, `render/characters.ts`) and shows "Staggered" on the nameplate. Knockback reaches the player's own character through reconciliation, which eases corrections (`prediction.ts` `reconcile`).

## Scope decisions

Agreed with the user while planning:

- **The charge stops at the first foe.** Fighters do not collide with each other, so a 5 m charge would run through a foe 2 m away and its arc would miss behind it. Shield Bash's dash ends early when the Knight's body touches anyone it could hit (`Effect::Dash { stops_at_foe: true }`), then the arc fires. Only Shield Bash stops; Leap Chop, Dash Stab, Pounce and the dodge are unchanged. The client predicts the full 5 m; the server's earlier stop arrives through reconciliation.
- **Bosses are not pushed.** Skeleton Golem and Black Knight (loot tier `Boss`) take hits, poise damage and stagger, but no knockback. Everyone else is pushed.
- **Balance bands.** If `balance_bands.rs` fails after these rules, tune only numbers this plan adds (skill `poise`, `knockback`, monster `poise`, the stagger and knockback constants), one number per change, at most 25% each, at most 10 kept changes, recorded in `docs/balance.md`. If bands still fail, stop and ask the user.

Decided here:

- **Per-hit poise.** `SkillDef.poise` is taken by each hit, so a volley's per-projectile value is its press total divided by its count (Blast: 5 pellets × 5 = 25). The spec's ranges are checked per press.
- **Stagger timing.** At 0 poise the fighter staggers for `stagger_seconds` (0.6 s; 1.5 s for monsters with a `limit`), poise is full again at once, and poise takes nothing until 2 s after the stagger ends. A staggered fighter can turn but not act; its presses are refused (as under a stun), not buffered.
- **Knockback direction.** Away from the hit's origin: the attacker for arcs and novas, the blast centre for explosions, and along the flight for a projectile's direct hit. A target standing on the origin is pushed along the move's direction. Knockback is not stopped by roots or stuns and does not interrupt; a corpse is not pushed. It steps through `WorldMap::step_with`, and a step that would end inside a tavern doorway ends the push instead.
- **An absorbed projectile** sends `Event::Damage { amount: 0, flags: HIT_BLOCKED }` naming its attacker, so the client can show the block; the client labels it "Blocked" instead of "0". It is not marked heavy (no shake for a shot that did nothing). It deals no damage, poise or push, and an absorbed bomb or fireball does not burst.
- **A rooted Knight can no longer Shield Bash**, as a rooted fighter cannot roll, leap or blink: the bash is now a dash.
- **No protocol shape changes.** Only the doc comment of `Event::Damage::amount` changes (regenerated TS).

## Global Constraints

- "Rules stay server-authoritative." "Knockback and stagger are not predicted; they arrive through reconciliation."
- "Game logic in `crates/game` is built test-first."
- Poise: "100 for players (Knight 140), per-monster values in `monsters/defs.rs`. It refills fully 2 s after the last poise damage."
- "Starting values: basic attacks 20–30 poise and 0 knockback; heavy skills 60–100 poise and 1.5–4 m knockback." Heavy skills are exactly those `SkillDef.heavy` marks today.
- "At 0 poise a fighter is staggered for 0.6 s: a wind-up or dash in progress is cancelled (as stun does today), it cannot act, and it moves at 30%. Poise then refills, and it cannot be staggered again for 2 s."
- "Bosses (Skeleton Golem, Black Knight) and the Necromancer have 300–500 poise; monsters with a `limit` are staggered for 1.5 s instead."
- "Stun (Shield Bash, monster arcs) stays separate and unchanged."
- Knockback "pushes the target directly away from the hit's origin over 0.15 s, through the existing movement collision: a wall or building stops it. It never moves anyone across the tavern door trigger." "A knocked-back fighter is not otherwise disabled."
- "Block takes ×0.3 poise damage and halves knockback, as it takes ×0.3 damage." "Dodge invulnerability ignores damage, poise and knockback."
- "Once a monster's wind-up starts, its facing and aim lock until the effect fires." "Monster AI treats stagger like stun: it stops, then resumes its target."
- Shield Bash: "`Dash { distance: 5.0, duration: 0.2, invulnerable: false, then: Some(arc …stun 1.2) }`, cooldown 7 s and wind-up 0.2 s unchanged."
- Block: "a projectile hitting a blocking Knight within its front 120° is absorbed (no damage, no poise, the projectile ends). Hits from behind pass at ×0.3 as before. Melee from the front stays ×0.3."
- Numbers live in the file that owns them: kits and the block constants in `combat/defs.rs`, monsters in `monsters/defs.rs`, poise timing in `combat/poise.rs`.
- The motion fixture (`client/src/game/__fixtures__/motion.json`) is regenerated with `UPDATE_FIXTURES=1` and the TS replay must match within 0.01 m.
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets` (no warnings), `cargo test --workspace`, `cd client && npm run typecheck && npm test && npm run build`.

## Review Focus

1. **A charge past someone beside or behind it.** A foe beside the Knight's path, or one it has already passed, must not stop the charge. Pinned by `first_contact` tests (Task 6) and "shield_bash_passes_those_beside_its_path" (Task 6).
2. **A push toward the tavern door.** Knocking someone back into the village doorway must not send them into the tavern. Pinned by "a_push_never_carries_anyone_through_the_tavern_door" (Task 3).
3. **Death and respawn mid-stagger or mid-push.** A killing hit staggers and pushes nobody; the respawned fighter has full poise and no stagger. Pinned by "a_killing_blow_neither_staggers_nor_pushes_and_respawn_restores_poise" (Task 3).
4. **An absorbed bomb, fireball or piercing arrow.** It must end at the shield: no burst on bystanders, nothing passing through to whoever stands behind. Pinned by "a_block_stops_a_power_shot_and_whoever_stands_behind_is_safe" and "a_blocked_bomb_does_not_burst" (Task 4).
5. **Poise damage that should not count.** Hits during the 2 s after a stagger and hits on a rolling (invulnerable) fighter must not stagger or push, and a hit with no poise must not hold off the refill. Pinned by "after_a_stagger_poise_holds_for_two_seconds" (Task 2), "a_dodge_takes_no_poise_and_no_push" (Task 3) and "a_hit_without_poise_does_not_hold_off_the_refill" (Task 1).

## File Structure

| File | Task | Responsibility |
|---|---|---|
| `crates/game/src/combat/poise.rs` (new) | 1 | `Poise` meter and timing constants |
| `crates/game/src/combat/mod.rs` | 1 | `pub mod poise` |
| `crates/game/src/combat/defs.rs` | 1, 3, 4, 6 | `SkillDef.poise/knockback`, `hits()`, `ClassKit.poise`, every kit's numbers; `KNOCKBACK_SECONDS`, `BLOCK_KNOCKBACK_FACTOR`; `BLOCK_FRONT_HALF_ANGLE`; `Effect::Dash.stops_at_foe`, Shield Bash charge |
| `crates/game/src/monsters/defs.rs` | 1, 6 | `MonsterDef.poise`, monster move numbers, `stagger_seconds`, `pushed`; Pounce gains `stops_at_foe: false` |
| `crates/game/tests/combat_parts.rs` | 1, 2, 6 | data tests, `Poise` tests, stagger status, `first_contact` |
| `crates/game/src/combat/status.rs` | 2 | `StatusKind::Stagger`, `STAGGER_SPEED` |
| `crates/game/src/world/fighter.rs` | 2, 3, 6 | poise on `Fighter`, `batter`, `Hit`, `Knock`, `carry_knock`, refusal while staggered, charge stop in `advance_actions`, `charge_obstacles` |
| `crates/game/src/world/combat.rs` | 2, 3, 4, 6 | `damage` batters; `Hit` at every call site; absorbing blocks; dashes that stop |
| `crates/game/src/world/mod.rs` | 2, 3, 6 | `poise`/`set_poise` test API, respawn resets poise, linger carries pushes, obstacles for charges |
| `crates/game/src/world/leaving.rs`, `world/monsters.rs` | 2, 3, 5, 6 | fighters get their poise and pushability; monsters reel when staggered and hold their aim |
| `crates/game/tests/poise.rs` (new) | 2 | stagger in the world |
| `crates/game/tests/knockback.rs` (new) | 3 | pushes |
| `crates/game/tests/block.rs` (new) | 4 | frontal block |
| `crates/game/tests/feedback.rs`, `monsters.rs`, `combat.rs` | 3, 5, 6 | flags and timings the new rules change; facing lock; the charge |
| `crates/protocol/src/lib.rs`, `client/src/protocol/Event.ts` | 4 | `amount` 0 means absorbed |
| `client/src/feel/hits.ts` (+test) | 4 | "Blocked" label |
| `crates/game/src/balance/bot.rs` | 6 | a stopping charge fits at any range up to its reach |
| `crates/game/tests/motion_fixture.rs`, `client/src/game/__fixtures__/motion.json`, `client/src/game/motion.test.ts` | 6 | the charge in the shared fixture |
| `crates/server/tests/bots.rs` | 7 | heavy-hit flags over the socket |
| `docs/balance.md`, `docs/balance-report.md` | 8 | measured after the new rules, any tuning |

---

### Task 0: Branch and plan

**Files:**
- Create: `docs/superpowers/plans/2026-10-04-plan-12-poise-stagger.md` (this plan)

- [ ] **Step 1: Bring the branch up to date**

The worktree branch `claude/plan-12-03565e` sits at Plan 10's merge; Plan 11 is on `origin/main`.

```bash
git fetch origin
git merge --ff-only origin/main
git log --oneline -1
```

Expected: `608d84c Merge pull request #8 ... Plan 11` (or later).

- [ ] **Step 2: Save and commit this plan**

Copy this file to `docs/superpowers/plans/2026-10-04-plan-12-poise-stagger.md`, then:

```bash
git add docs/superpowers/plans/2026-10-04-plan-12-poise-stagger.md
git commit -m "Plan 12: poise and stagger"
```

---

### Task 1: Poise numbers and the poise meter

Data and pure arithmetic only; nothing in the world uses them yet.

**Files:**
- Create: `crates/game/src/combat/poise.rs`
- Modify: `crates/game/src/combat/mod.rs`
- Modify: `crates/game/src/combat/defs.rs` (`SkillDef`, `skill`, `ClassKit`, every kit)
- Modify: `crates/game/src/monsters/defs.rs` (`MonsterDef`, `MONSTERS`, two new functions)
- Test: `crates/game/tests/combat_parts.rs`

**Interfaces:**
- Produces:
  - `combat::poise::{Poise, POISE_REFILL_SECONDS, STAGGER_SECONDS, LONG_STAGGER_SECONDS, STAGGER_IMMUNITY_SECONDS}`.
  - `Poise { pub max: f32, pub left: f32, pub stagger_seconds: f32, .. }` with `Poise::new(max, stagger_seconds)`, `take(&mut self, amount: f32) -> bool` (true when it breaks), `tick(&mut self, dt: f32)`, `reset(&mut self)`, `wear_to(&mut self, left: f32)`.
  - `SkillDef { .., pub poise: f32, pub knockback: f32 }`, `const fn SkillDef::hits(self, poise: f32, knockback: f32) -> SkillDef`.
  - `ClassKit { pub max_hp: f32, pub poise: f32, pub attack, pub skills }`.
  - `MonsterDef { .., pub poise: f32, .. }`, `monsters::defs::stagger_seconds(&MonsterDef) -> f32`, `monsters::defs::pushed(&MonsterDef) -> bool`.

- [ ] **Step 1: Write the failing tests**

In `crates/game/tests/combat_parts.rs`, extend the imports:

```rust
use fightworld_game::combat::defs::{DASH_AREA_WIDTH, DODGE, Effect, MAX_RESOURCE, SkillDef, area, kit};
use fightworld_game::combat::geometry::in_arc;
use fightworld_game::combat::poise::{LONG_STAGGER_SECONDS, Poise, STAGGER_IMMUNITY_SECONDS, STAGGER_SECONDS};
use fightworld_game::combat::status::{StatusKind, Statuses};
use fightworld_game::monsters::defs::{LootTier, MONSTERS, pushed, stagger_seconds};
use fightworld_protocol::{Area, ClassId, MonsterKind};
```

Append:

```rust
/// The poise one press can take from a target: each hit's, times the projectiles it fires.
fn press_poise(def: &SkillDef) -> f32 {
    match def.effect {
        Effect::Shots { count, .. } => def.poise * f32::from(count),
        _ => def.poise,
    }
}

/// Whether an effect can hurt anyone, at once or where it lands.
fn hurts(effect: &Effect) -> bool {
    match *effect {
        Effect::Arc { .. } | Effect::Nova { .. } | Effect::Shots { .. } | Effect::Deploy { .. } => true,
        Effect::Dash { then, .. } => then.is_some_and(hurts),
        Effect::Teleport { .. } | Effect::SelfStatus { .. } => false,
    }
}

#[test]
fn heavy_moves_batter_hard_and_push_and_no_other_move_pushes() {
    for def in every_move() {
        if def.heavy {
            assert!((60.0..=100.0).contains(&press_poise(def)), "{} poise {}", def.name, press_poise(def));
            assert!((1.5..=4.0).contains(&def.knockback), "{} knockback {}", def.name, def.knockback);
        } else {
            assert_eq!(def.knockback, 0.0, "{} pushes but is not heavy", def.name);
        }
        assert_eq!(def.poise > 0.0, hurts(&def.effect), "{}: poise only for moves that hurt", def.name);
    }
}

#[test]
fn basic_attacks_take_twenty_to_thirty_poise_a_press() {
    let class_attacks = ClassId::ALL.iter().map(|&c| &kit(c).attack);
    let monster_attacks = MONSTERS.iter().map(|m| &m.attack).filter(|a| !a.heavy);
    for def in class_attacks.chain(monster_attacks) {
        assert!((20.0..=30.0).contains(&press_poise(def)), "{} poise {}", def.name, press_poise(def));
    }
}

#[test]
fn poise_meters_follow_the_spec() {
    for class in ClassId::ALL {
        let expected = if class == ClassId::Knight { 140.0 } else { 100.0 };
        assert_eq!(kit(class).poise, expected, "{class:?}");
    }
    for m in &MONSTERS {
        assert!(m.poise > 0.0, "{}", m.name);
        if matches!(m.kind, MonsterKind::SkeletonGolem | MonsterKind::BlackKnight | MonsterKind::Necromancer) {
            assert!((300.0..=500.0).contains(&m.poise), "{} poise {}", m.name, m.poise);
        }
        let expected = if m.limit.is_some() { LONG_STAGGER_SECONDS } else { STAGGER_SECONDS };
        assert_eq!(stagger_seconds(m), expected, "{}", m.name);
        assert_eq!(pushed(m), m.loot != LootTier::Boss, "{}", m.name);
    }
}

#[test]
fn poise_breaks_at_zero_and_is_full_again() {
    let mut p = Poise::new(100.0, STAGGER_SECONDS);
    for _ in 0..3 {
        assert!(!p.take(25.0));
    }
    assert_eq!(p.left, 25.0);
    assert!(p.take(25.0), "the fourth 25 empties it");
    assert_eq!(p.left, 100.0);
}

#[test]
fn poise_refills_after_two_quiet_seconds() {
    let mut p = Poise::new(100.0, STAGGER_SECONDS);
    p.take(60.0);
    for _ in 0..39 {
        p.tick(0.05);
    }
    assert_eq!(p.left, 40.0, "1.95 s is not long enough");
    p.tick(0.05);
    assert_eq!(p.left, 100.0);
}

#[test]
fn a_broken_poise_takes_nothing_until_two_seconds_after_the_stagger() {
    let mut p = Poise::new(100.0, STAGGER_SECONDS);
    assert!(p.take(100.0));
    let ticks = ((STAGGER_SECONDS + STAGGER_IMMUNITY_SECONDS) / 0.05).round() as u32;
    for _ in 0..ticks - 1 {
        p.tick(0.05);
        assert!(!p.take(100.0));
    }
    assert_eq!(p.left, 100.0, "nothing was taken while it held");
    p.tick(0.05);
    assert!(p.take(100.0));
}

#[test]
fn a_hit_without_poise_does_not_hold_off_the_refill() {
    let mut p = Poise::new(100.0, STAGGER_SECONDS);
    p.take(50.0);
    for _ in 0..30 {
        p.tick(0.05);
        p.take(0.0);
    }
    for _ in 0..10 {
        p.tick(0.05);
    }
    assert_eq!(p.left, 100.0);
}

#[test]
fn worn_poise_counts_as_just_hit() {
    let mut p = Poise::new(100.0, STAGGER_SECONDS);
    for _ in 0..60 {
        p.tick(0.05);
    }
    p.wear_to(1.0);
    p.tick(0.05);
    assert_eq!(p.left, 1.0, "a long quiet spell before does not refill it at once");
    p.reset();
    assert_eq!(p.left, 100.0);
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fightworld-game --test combat_parts`
Expected: FAIL to compile (`poise` module, `SkillDef::poise`, `pushed` etc. not found).

- [ ] **Step 3: Write the poise meter**

Create `crates/game/src/combat/poise.rs`:

```rust
//! Poise: how much battering a fighter takes before it staggers.

/// Seconds without poise damage after which poise is full again.
pub const POISE_REFILL_SECONDS: f32 = 2.0;
/// How long a stagger holds a fighter ...
pub const STAGGER_SECONDS: f32 = 0.6;
/// ... and a monster with a `limit`: a window for a group that presses it together.
pub const LONG_STAGGER_SECONDS: f32 = 1.5;
/// Seconds after a stagger ends during which poise takes nothing.
pub const STAGGER_IMMUNITY_SECONDS: f32 = 2.0;

/// A fighter's poise meter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Poise {
    pub max: f32,
    pub left: f32,
    /// How long a stagger holds this fighter.
    pub stagger_seconds: f32,
    /// Seconds since poise last took damage, up to `POISE_REFILL_SECONDS`.
    quiet: f32,
    /// Seconds before poise can take damage again.
    immune: f32,
}

impl Poise {
    pub fn new(max: f32, stagger_seconds: f32) -> Self {
        Self { max, left: max, stagger_seconds, quiet: 0.0, immune: 0.0 }
    }

    /// Takes `amount` of poise. Returns true when that empties it: the fighter staggers, poise is
    /// full again, and it takes nothing more until `STAGGER_IMMUNITY_SECONDS` after the stagger.
    pub fn take(&mut self, amount: f32) -> bool {
        if amount <= 0.0 || self.immune > 1e-4 {
            return false;
        }
        self.quiet = 0.0;
        self.left -= amount;
        if self.left > 1e-4 {
            return false;
        }
        self.left = self.max;
        self.immune = self.stagger_seconds + STAGGER_IMMUNITY_SECONDS;
        true
    }

    /// Time passing: the hold after a stagger runs down, and a quiet spell refills.
    pub fn tick(&mut self, dt: f32) {
        self.immune = (self.immune - dt).max(0.0);
        self.quiet = (self.quiet + dt).min(POISE_REFILL_SECONDS);
        if self.quiet + 1e-4 >= POISE_REFILL_SECONDS {
            self.left = self.max;
        }
    }

    /// Full and ready, as after a respawn.
    pub fn reset(&mut self) {
        (self.left, self.quiet, self.immune) = (self.max, 0.0, 0.0);
    }

    /// Worn down to `left`, as if just hit. For tests and tools.
    pub fn wear_to(&mut self, left: f32) {
        (self.left, self.quiet) = (left.clamp(0.0, self.max), 0.0);
    }
}
```

In `crates/game/src/combat/mod.rs` add `pub mod poise;` between `geometry` and `status`, and extend the module comment: `//! Combat rules: who a swing reaches, what a status does, how much battering a fighter takes, and what each class can do.`

- [ ] **Step 4: Give every move its poise and knockback**

In `crates/game/src/combat/defs.rs`:

`SkillDef` — change the `heavy` doc and add two fields after it:

```rust
    /// Hits hard enough to show it: bigger numbers and shake. Exactly the moves that push.
    pub heavy: bool,
    /// Poise each hit takes from its target.
    pub poise: f32,
    /// Metres each hit pushes its target away.
    pub knockback: f32,
```

`impl SkillDef` — add:

```rust
    /// The same move, taking `poise` from each target it hits and pushing it `knockback` metres.
    pub const fn hits(mut self, poise: f32, knockback: f32) -> SkillDef {
        self.poise = poise;
        self.knockback = knockback;
        self
    }
```

`skill(..)` returns `SkillDef { name, cost, cooldown, windup, lock, lock_move, anim, effect, heavy: false, poise: 0.0, knockback: 0.0 }`.

`ClassKit` gains `/// Poise: how much battering it takes before it staggers.` `pub poise: f32,` after `max_hp`. Set `poise: 140.0` in `KNIGHT` and `poise: 100.0` in the other six kits.

Append `.hits(poise, knockback)` to each move (after `.heavy()` where present). Leave `DODGE`, Block, War Cry, Smoke Bomb, Field Repair, Healing Bloom and Blink without it.

| Class | Move | `.hits(..)` |
|---|---|---|
| Knight | Slash | `.hits(25.0, 0.0)` |
| Knight | Shield Bash | `.hits(80.0, 2.0)` |
| Knight | Whirlwind | `.hits(70.0, 3.0)` |
| Barbarian | Chop | `.hits(30.0, 0.0)` |
| Barbarian | Leap Chop | `.hits(90.0, 2.5)` |
| Barbarian | Spin | `.hits(70.0, 3.0)` |
| Rogue | Stab | `.hits(20.0, 0.0)` |
| Rogue | Dash Stab | `.hits(70.0, 1.5)` |
| Rogue | Knife Fan (5 knives) | `.hits(8.0, 0.0)` |
| Ranger | Shoot | `.hits(20.0, 0.0)` |
| Ranger | Power Shot | `.hits(80.0, 2.0)` |
| Ranger | Multi-shot (5 arrows) | `.hits(8.0, 0.0)` |
| Ranger | Snare Trap (the trap's hit) | `.hits(30.0, 0.0)` |
| Engineer | Blast (5 pellets) | `.hits(5.0, 0.0)` |
| Engineer | Deploy Turret (each turret shot) | `.hits(10.0, 0.0)` |
| Engineer | Bomb | `.hits(80.0, 3.0)` |
| Mage | Arcane Bolt | `.hits(25.0, 0.0)` |
| Mage | Fireball | `.hits(90.0, 3.0)` |
| Mage | Frost Nova | `.hits(60.0, 2.0)` |
| Druid | Thorn | `.hits(25.0, 0.0)` |
| Druid | Thorn Volley (3 thorns) | `.hits(10.0, 0.0)` |
| Druid | Entangling Roots | `.hits(30.0, 0.0)` |

For example:

```rust
    attack: skill("Slash", 0.0, 0.7, 0.25, 0.45, 0.4, Anim::Slash, arc(3.0, 0.96, 14.0)).hits(25.0, 0.0),
```

```rust
        skill("Spin", 30.0, 7.0, 0.25, 0.7, 0.5, Anim::Spin, Effect::Nova { radius: 3.8, damage: 20.0, slow: None })
            .heavy()
            .hits(70.0, 3.0),
```

- [ ] **Step 5: Give every monster its poise and its moves' numbers**

In `crates/game/src/monsters/defs.rs`:

Import `use crate::combat::poise::{LONG_STAGGER_SECONDS, STAGGER_SECONDS};`.

Add to `MonsterDef` after `radius`:

```rust
    /// Poise at every level: how much battering it takes before it staggers.
    pub poise: f32,
```

Add after `damage_factor`:

```rust
/// How long a stagger holds this kind: longer for the few that are capped, a window for a group pressing them together.
pub fn stagger_seconds(def: &MonsterDef) -> f32 {
    if def.limit.is_some() { LONG_STAGGER_SECONDS } else { STAGGER_SECONDS }
}

/// Whether hits push this kind back; bosses stand their ground.
pub fn pushed(def: &MonsterDef) -> bool {
    def.loot != LootTier::Boss
}
```

Set each monster's `poise` and append `.hits(..)` to its moves:

| Monster | `poise` | attack | special |
|---|---|---|---|
| Skeleton Minion | 60.0 | Slash `.hits(20.0, 0.0)` | — |
| Skeleton Rogue | 50.0 | Stab `.hits(20.0, 0.0)` | — |
| Skeleton Warrior | 100.0 | Chop `.hits(30.0, 0.0)` | Shield Bash `.hits(70.0, 1.5)` |
| Skeleton Mage | 50.0 | Bolt `.hits(20.0, 0.0)` | — |
| Necromancer | 300.0 | Dark Bolts (3) `.hits(8.0, 0.0)` | Chill `.hits(60.0, 2.0)` |
| Skeleton Golem | 500.0 | Smash `.hits(100.0, 3.0)` | Slam `.hits(100.0, 4.0)` |
| Orc Raider | 80.0 | Chop `.hits(25.0, 0.0)` | — |
| Orc Brute | 200.0 | Cleave `.hits(80.0, 2.5)` | Stomp `.hits(70.0, 1.5)` |
| Plant Warrior | 70.0 | Spear `.hits(25.0, 0.0)` | Thorn Shot `.hits(60.0, 1.5)` |
| Werewolf | 150.0 | Claw `.hits(25.0, 0.0)` | Pounce `.hits(80.0, 2.0)` |
| Black Knight | 450.0 | Dark Slash `.hits(90.0, 3.0)` | Whirlwind `.hits(100.0, 3.5)` |

- [ ] **Step 6: Run the tests**

Run: `cargo test -p fightworld-game --test combat_parts`
Expected: PASS. Then `cargo test -p fightworld-game` — everything else still passes (nothing reads the new numbers yet).

- [ ] **Step 7: Commit**

```bash
cargo fmt
git add crates/game/src/combat crates/game/src/monsters/defs.rs crates/game/tests/combat_parts.rs
git commit -m "Give every move its poise and push, and every fighter a poise meter"
```

---

### Task 2: Broken poise staggers

**Files:**
- Modify: `crates/game/src/combat/status.rs`
- Modify: `crates/game/src/world/fighter.rs` (`Blow`, `Fighter`, `Fighter::new`, `recover`, `flags`, new `batter`, `begin`)
- Modify: `crates/game/src/world/combat.rs` (`damage`, `respawn_due`)
- Modify: `crates/game/src/world/mod.rs` (test API)
- Modify: `crates/game/src/world/leaving.rs` (`join`), `crates/game/src/world/monsters.rs` (`add_monster`, `step_monster`)
- Create: `crates/game/tests/poise.rs`
- Test: `crates/game/tests/combat_parts.rs`

**Interfaces:**
- Consumes: `Poise`, `SkillDef.poise`, `ClassKit.poise`, `MonsterDef.poise`, `stagger_seconds` (Task 1).
- Produces:
  - `StatusKind::Stagger`, `combat::status::STAGGER_SPEED: f32 = 0.3`.
  - `Blow { pub skill, pub heavy, pub poise: f32, pub knockback: f32 }` (`knockback` is read from Task 3).
  - `Fighter.poise: Poise`; `Fighter::new(name, body, level, max_hp, radius, poise: Poise)`.
  - `Fighter::batter(&mut self, blow: &Blow, blocked: bool) -> u8` (Task 3 changes the first parameter to `&Hit`).
  - `World::poise(&self, id) -> Option<f32>`, `World::set_poise(&mut self, id, left: f32)`.

- [ ] **Step 1: Write the failing tests**

Append to `crates/game/tests/combat_parts.rs` (add `STAGGER_SPEED` to the `status` import):

```rust
#[test]
fn a_stagger_slows_to_a_crawl() {
    let mut s = Statuses::default();
    s.add(StatusKind::Stagger, 0.6);
    assert_eq!(s.speed_factor(), STAGGER_SPEED);
    s.add(StatusKind::Slow(0.5), 1.0);
    assert_eq!(s.speed_factor(), STAGGER_SPEED, "the stronger slow wins");
}
```

Create `crates/game/tests/poise.rs`:

```rust
//! Poise and stagger in the world: hard or repeated hits break a fighter's poise, and it reels.

use std::f32::consts::PI;

use fightworld_game::map::WorldMap;
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{
    Action, Appearance, ClassId, EntityId, EntityState, Event, FLAG_STAGGERED, HIT_STAGGER, MonsterKind,
};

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

fn staggered(w: &World, id: EntityId) -> bool {
    state(w, id).flags & FLAG_STAGGERED != 0
}

/// The flags of every `Damage` event that hit `who`.
fn hit_flags(events: &[Event], who: EntityId) -> Vec<u8> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Damage { target, flags, .. } if target == who => Some(flags),
            _ => None,
        })
        .collect()
}

fn acted(events: &[Event], who: EntityId) -> bool {
    events.iter().any(|e| matches!(e, Event::Action { id, .. } if *id == who))
}

/// Ticks until `id` stops being staggered, at most `limit`.
fn stagger_ticks(w: &mut World, id: EntityId, limit: u32) -> u32 {
    let mut ticks = 0;
    while staggered(w, id) && ticks < limit {
        w.tick();
        ticks += 1;
    }
    ticks
}

#[test]
fn a_fighter_staggers_when_its_poise_runs_out() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    // A mage has 100 poise; each slash takes 25, well within the 2 s refill.
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, PI);
    for _ in 0..3 {
        act(&mut w, knight, Action::Attack);
        run(&mut w, 0.75);
    }
    assert!(!staggered(&w, mage));
    assert_eq!(w.poise(mage), Some(25.0));
    assert!(hit_flags(&w.drain_events(), mage).iter().all(|f| f & HIT_STAGGER == 0));

    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert!(staggered(&w, mage));
    assert_eq!(hit_flags(&w.drain_events(), mage), vec![HIT_STAGGER]);
    assert_eq!(w.poise(mage), Some(100.0), "full again at once");
}

#[test]
fn poise_refills_after_two_quiet_seconds() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, PI);
    for _ in 0..3 {
        act(&mut w, knight, Action::Attack);
        run(&mut w, 0.75);
    }
    run(&mut w, 2.0);
    assert_eq!(w.poise(mage), Some(100.0));
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert!(!staggered(&w, mage), "the count started again");
}

#[test]
fn a_stagger_holds_a_fighter_for_a_moment() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, PI);
    w.set_poise(mage, 1.0);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert!(staggered(&w, mage));
    w.drain_events();

    // It cannot act, and walks at 30%.
    let before = state(&w, mage).x;
    w.queue_input(mage, MoveInput { seq: 1, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: -1.0, action: Action::Attack });
    w.tick();
    assert!(!acted(&w.drain_events(), mage), "a staggered fighter starts nothing");
    assert_eq!(w.self_state(mage).unwrap().speed_factor, 0.3);
    assert!((state(&w, mage).x - before - 7.0 * 0.05 * 0.3).abs() < 1e-4);

    run(&mut w, 0.6);
    assert!(!staggered(&w, mage), "0.6 s and it is over");
    act(&mut w, mage, Action::Attack);
    assert!(acted(&w.drain_events(), mage));
}

#[test]
fn a_stagger_loses_the_swing_being_wound_up() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 2.0, PI);
    w.set_poise(barbarian, 1.0);
    // Both swing at once: the slash (0.25 s) lands before the chop (0.35 s) and staggers the barbarian.
    w.queue_input(knight, input(Action::Attack));
    w.queue_input(barbarian, input(Action::Attack));
    w.tick();
    run(&mut w, 1.0);
    assert_eq!(state(&w, knight).hp, 195, "the chop never lands");
}

#[test]
fn a_stagger_stops_a_leap_in_the_air() {
    let mut w = world();
    let leaper = join(&mut w, ClassId::Barbarian, 50.0, -6.0, 0.0);
    let guard = join(&mut w, ClassId::Knight, 50.0, 2.0, PI);
    w.set_poise(leaper, 1.0);
    // The leap starts its dash on tick 2; the guard's slash, pressed on tick 2, lands on tick 6
    // with the leaper part-way, about 3.3 m off.
    act(&mut w, leaper, Action::Skill1);
    act(&mut w, guard, Action::Attack);
    run(&mut w, 1.0);
    assert!(state(&w, leaper).z < -1.0, "the leap carried on to {}", state(&w, leaper).z);
    assert_eq!(state(&w, guard).hp, 195, "the leap's blow never lands");
}

#[test]
fn after_a_stagger_poise_holds_for_two_seconds() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, PI);
    w.set_poise(mage, 1.0);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.75);
    // A slash about 0.95 s after the stagger takes nothing.
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert_eq!(w.poise(mage), Some(100.0));
    // One well after the 0.6 s stagger and its 2 s hold takes its 25.
    run(&mut w, 2.5);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert_eq!(w.poise(mage), Some(75.0));
}

#[test]
fn capped_monsters_stagger_longer() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let golem = w.add_monster(MonsterKind::SkeletonGolem, 0.0, 3.0, 1);
    w.set_poise(golem, 1.0);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert!(staggered(&w, golem));
    // Counted from the tick after the hit: about 29 of the 30 ticks remain.
    assert!((28..=31).contains(&stagger_ticks(&mut w, golem, 100)), "a capped monster reels for 1.5 s");

    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 2.0, 1);
    w.set_poise(minion, 1.0);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert!(staggered(&w, minion));
    assert!((10..=13).contains(&stagger_ticks(&mut w, minion, 100)), "others reel for 0.6 s");
}

#[test]
fn a_staggered_monster_stands_still_then_returns_to_its_target() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 9.0, PI);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    w.set_poise(minion, 1.0);
    act(&mut w, ranger, Action::Attack);
    for _ in 0..40 {
        if staggered(&w, minion) {
            break;
        }
        w.tick();
    }
    assert!(staggered(&w, minion), "the arrow staggers it");
    w.drain_events();
    let held = state(&w, minion);
    run(&mut w, 0.5);
    let still = state(&w, minion);
    assert_eq!((still.x, still.z), (held.x, held.z), "it reels where it stands");
    assert!(!acted(&w.drain_events(), minion));
    run(&mut w, 1.0);
    assert_eq!(w.target_of(minion), Some(ranger));
    let after = state(&w, minion);
    let gap = |s: &EntityState| (s.x - 0.0).hypot(s.z - 9.0);
    assert!(gap(&after) < gap(&still) - 1.0, "and comes on again");
}

#[test]
fn a_block_takes_a_third_of_the_poise() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    act(&mut w, knight, Action::Skill3);
    act(&mut w, barbarian, Action::Attack);
    run(&mut w, 0.5);
    // A chop takes 30; through a block, 9 of the knight's 140.
    let left = w.poise(knight).unwrap();
    assert!((left - 131.0).abs() < 1e-3, "poise {left}");
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fightworld-game --test poise --test combat_parts`
Expected: FAIL to compile (`StatusKind::Stagger`, `World::poise`, `World::set_poise` not found).

- [ ] **Step 3: The stagger status**

In `crates/game/src/combat/status.rs`, add after `Stun`:

```rust
    /// Reeling from a hit that broke its poise: cannot act, and moves at `STAGGER_SPEED`.
    Stagger,
```

Add above the enum:

```rust
/// Movement speed multiplier while staggered.
pub const STAGGER_SPEED: f32 = 0.3;
```

In `speed_factor`, extend the fold and its doc:

```rust
    /// 0 while stunned or rooted, otherwise the strongest slow (a stagger counts as one), otherwise 1.
    pub fn speed_factor(&self) -> f32 {
        if self.has(StatusKind::Stun) || self.has(StatusKind::Root) {
            return 0.0;
        }
        self.0.iter().fold(1.0, |factor, (kind, _)| match kind {
            StatusKind::Slow(slow) => factor.min(*slow),
            StatusKind::Stagger => factor.min(STAGGER_SPEED),
            _ => factor,
        })
    }
```

- [ ] **Step 4: Poise on every fighter, and battering**

In `crates/game/src/world/fighter.rs`:

Import `FLAG_STAGGERED`, `HIT_STAGGER` from `fightworld_protocol`, `BLOCK_FACTOR` from `combat::defs`, and `use crate::combat::poise::Poise;`.

`Blow` gains two fields:

```rust
/// The move a hit comes from, carried from the press to wherever its damage lands.
#[derive(Clone, Copy)]
pub(super) struct Blow {
    pub skill: SkillRef,
    pub heavy: bool,
    /// Poise each hit takes.
    pub poise: f32,
    /// Metres each hit pushes.
    pub knockback: f32,
}
```

`Fighter` gains, after `statuses`:

```rust
    pub poise: Poise,
```

`Fighter::new` takes `poise: Poise` as its last parameter and stores it. `recover` adds `self.poise.tick(dt);` after the lock line. `flags` adds `(s.has(StatusKind::Stagger), FLAG_STAGGERED),` after the stun row.

Add to `impl Fighter`, after `interrupt`:

```rust
    /// The poise a landing blow takes, and the stagger when that empties it. Returns the `HIT_*` bits for what happened.
    pub fn batter(&mut self, blow: &Blow, blocked: bool) -> u8 {
        let poise = if blocked { blow.poise * BLOCK_FACTOR } else { blow.poise };
        if !self.poise.take(poise) {
            return 0;
        }
        self.statuses.add(StatusKind::Stagger, self.poise.stagger_seconds);
        self.interrupt();
        HIT_STAGGER
    }
```

In `begin`, refuse while staggered too:

```rust
    if f.statuses.has(StatusKind::Stun) || f.statuses.has(StatusKind::Stagger) {
        return Start::Refused;
    }
```

and build the blow with the move's numbers:

```rust
    let blow = Blow { skill, heavy: def.heavy, poise: def.poise, knockback: def.knockback };
    f.pending = Some(Pending { left: def.windup, effect: &def.effect, blow });
```

`knockback` is unread until Task 3; if clippy reports it as never read, add `#[allow(dead_code)] // read by knockback (Plan 12, Task 3)` on that field and remove it in Task 3.

- [ ] **Step 5: Players and monsters get their meters**

In `crates/game/src/world/leaving.rs` `join`, pass the class's poise:

```rust
        let mut f = Fighter::new(
            sanitize_name(name),
            Body::Player { appearance },
            level,
            player_max_hp(appearance.class, level),
            PLAYER_RADIUS,
            Poise::new(kit(appearance.class).poise, STAGGER_SECONDS),
        );
```

(imports: `crate::combat::defs::kit`, `crate::combat::poise::{Poise, STAGGER_SECONDS}`).

In `crates/game/src/world/monsters.rs` `add_monster`:

```rust
        let poise = Poise::new(def.poise, stagger_seconds(def));
        let mut f = Fighter::new(
            def.name.to_string(),
            Body::Monster { kind },
            level,
            max_hp_at(def, level),
            def.radius,
            poise,
        );
```

(imports: `crate::combat::poise::Poise`, `stagger_seconds` from `crate::monsters::defs`).

In `step_monster`, a staggered monster stands and reels; put this arm first in `match aim`:

```rust
        match aim {
            // Staggered, it reels where it stands; its target waits for it.
            _ if f.statuses.has(StatusKind::Stagger) => f.moving = false,
            Some((tx, tz, gap)) => {
```

- [ ] **Step 6: Damage batters**

In `crates/game/src/world/combat.rs` `World::damage`, replace the flag block:

```rust
        let (x, z, died) = (f.x, f.z, f.hp <= 0.0);
        let mut flags = 0;
        if blocked {
            flags |= HIT_BLOCKED;
        }
        if let Some(blow) = blow {
            if blow.heavy {
                flags |= HIT_HEAVY;
            }
            // The dead do not reel.
            if !died {
                flags |= f.batter(&blow, blocked);
            }
        }
```

Update its doc: `/// Takes health from a target, honouring blocks, batters its poise, and handles the death that may follow.`

In `respawn_due`, after `f.lock = 0.0;` add `f.poise.reset();`.

- [ ] **Step 7: The test API**

In `crates/game/src/world/mod.rs`, in the "Test and tooling support" section:

```rust
    /// Poise left. For tests.
    pub fn poise(&self, id: EntityId) -> Option<f32> {
        self.fighters.get(&id).map(|f| f.poise.left)
    }

    /// Wears a fighter's poise down to `left`, as if just hit. For tests.
    pub fn set_poise(&mut self, id: EntityId, left: f32) {
        if let Some(f) = self.fighters.get_mut(&id) {
            f.poise.wear_to(left);
        }
    }
```

- [ ] **Step 8: Run the tests**

Run: `cargo test -p fightworld-game --test poise --test combat_parts`
Expected: PASS. Then the rest of the crate except the slow balance bands (Task 8 runs those): `cargo test -p fightworld-game --lib --test combat --test feedback --test monsters --test responsiveness --test motion_fixture --test progression --test leaving --test spawning --test balance`. Expected: PASS; repeated chops on one target now stagger it, which these tests do not depend on. If a test fails because a target staggered, read why before changing it.

- [ ] **Step 9: Commit**

```bash
cargo fmt
git add crates/game
git commit -m "Stagger a fighter whose poise runs out"
```

---

### Task 3: Heavy hits push

**Files:**
- Modify: `crates/game/src/combat/defs.rs` (constants)
- Modify: `crates/game/src/world/fighter.rs` (`Hit`, `Knock`, `Fighter.knock`, `Fighter.pushable`, `batter`, `carry_knock`, `die`, `advance_actions`)
- Modify: `crates/game/src/world/combat.rs` (`damage`, `apply`, `explode`, `step_projectiles`, `step_deployables`)
- Modify: `crates/game/src/world/mod.rs` (linger branch of `step_player`)
- Modify: `crates/game/src/world/monsters.rs` (`add_monster`)
- Create: `crates/game/tests/knockback.rs`
- Modify: `crates/game/tests/feedback.rs`, `crates/game/tests/monsters.rs` (tests the push now moves)

**Interfaces:**
- Consumes: `Blow.knockback` (Task 2), `pushed` (Task 1).
- Produces:
  - `combat::defs::{KNOCKBACK_SECONDS: f32 = 0.15, BLOCK_KNOCKBACK_FACTOR: f32 = 0.5}`.
  - `Hit { pub blow: Blow, pub from_x, pub from_z, pub dir_x, pub dir_z }`, `Hit::new(blow, from_x, from_z, dir_x, dir_z)`.
  - `World::damage(&mut self, attacker_id: Option<EntityId>, hit: Option<Hit>, target: EntityId, amount: f32)`.
  - `Fighter::batter(&mut self, hit: &Hit, blocked: bool) -> u8`; `Fighter.knock: Option<Knock>`; `Fighter.pushable: bool`.
  - `fighter::carry_knock(f: &mut Fighter, map: &WorldMap)`.

- [ ] **Step 1: Write the failing tests**

Create `crates/game/tests/knockback.rs`:

```rust
//! Knockback: heavy hits push their target straight away from where they came from.

use std::f32::consts::PI;

use fightworld_game::map::WorldMap;
use fightworld_game::tavern::TAVERN;
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{
    Action, Appearance, ClassId, EntityId, EntityState, Event, FLAG_DEAD, FLAG_STAGGERED, HIT_BLOCKED, HIT_HEAVY,
    HIT_KNOCKBACK, HIT_STAGGER, MonsterKind,
};

fn world() -> World {
    World::new(WorldMap::empty(200.0))
}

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

fn state(w: &World, id: EntityId) -> EntityState {
    w.states().into_iter().find(|s| s.id == id).unwrap()
}

fn hit_flags(events: &[Event], who: EntityId) -> Vec<u8> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Damage { target, flags, .. } if target == who => Some(flags),
            _ => None,
        })
        .collect()
}

#[test]
fn a_heavy_hit_pushes_its_target_straight_away() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 3.0, PI);
    // Spin pushes 3 m.
    act(&mut w, barbarian, Action::Skill2);
    run(&mut w, 0.6);
    let s = state(&w, knight);
    assert!((s.z - 6.0).abs() < 0.05 && s.x == 0.0, "pushed to {}, {}", s.x, s.z);
    assert_eq!(hit_flags(&w.drain_events(), knight), vec![HIT_HEAVY | HIT_KNOCKBACK]);
}

#[test]
fn basic_attacks_do_not_push() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.5);
    assert_eq!(state(&w, target).z, 2.0);
    assert_eq!(hit_flags(&w.drain_events(), target), vec![0]);
}

#[test]
fn a_rock_and_the_world_edge_stop_a_push() {
    let mut map = WorldMap::empty(200.0);
    map.add_rock(0.0, 6.0, 1.0);
    let mut w = World::new(map);
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 3.0, PI);
    act(&mut w, barbarian, Action::Skill2);
    run(&mut w, 0.6);
    // The rock's edge is at 5.0; the knight's body (0.5) stops against it.
    assert!((state(&w, knight).z - 4.5).abs() < 0.05, "pushed to {}", state(&w, knight).z);

    let edge = join(&mut w, ClassId::Barbarian, 0.0, 195.0, 0.0);
    let pushed = join(&mut w, ClassId::Knight, 0.0, 198.0, PI);
    act(&mut w, edge, Action::Skill2);
    run(&mut w, 0.6);
    let z = state(&w, pushed).z;
    assert!(z <= 200.0 + 1e-3 && z > 199.9, "pushed to {z}");
}

#[test]
fn a_push_never_carries_anyone_through_the_tavern_door() {
    let mut w = world();
    let door = TAVERN.entrance;
    // A knight on the plaza whirls a mage toward the tavern's door: 3 m would end in the doorway.
    let knight = join(&mut w, ClassId::Knight, door.x, door.z + 5.0, PI);
    let mage = join(&mut w, ClassId::Mage, door.x, door.z + 2.5, 0.0);
    act(&mut w, knight, Action::Skill2);
    run(&mut w, 0.6);
    assert!(!w.in_tavern(mage), "the push took the mage inside");
    let s = state(&w, mage);
    assert!((s.x - door.x).hypot(s.z - door.z) >= door.radius, "left in the doorway at {}, {}", s.x, s.z);
    assert!(s.z < door.z + 2.5 - 0.5, "the push still moved it, to {}", s.z);
}

#[test]
fn a_block_halves_the_push() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 3.0, PI);
    act(&mut w, knight, Action::Skill3);
    act(&mut w, barbarian, Action::Skill2);
    run(&mut w, 0.6);
    assert!((state(&w, knight).z - 4.5).abs() < 0.05, "pushed to {}", state(&w, knight).z);
    assert_eq!(hit_flags(&w.drain_events(), knight), vec![HIT_HEAVY | HIT_BLOCKED | HIT_KNOCKBACK]);
    // And a third of Spin's 70 poise.
    assert!((w.poise(knight).unwrap() - 119.0).abs() < 1e-3);
}

#[test]
fn bosses_stand_their_ground() {
    // A golem and a brute, each next to a whirling knight (in their own worlds, so they do not crowd).
    let pushed_by_whirlwind = |kind: MonsterKind| {
        let mut w = world();
        let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
        let m = w.add_monster(kind, 0.0, 2.5, 1);
        act(&mut w, knight, Action::Skill2);
        run(&mut w, 0.6);
        let flags = hit_flags(&w.drain_events(), m);
        (state(&w, m).z - 2.5, flags)
    };
    let (golem_moved, golem_flags) = pushed_by_whirlwind(MonsterKind::SkeletonGolem);
    assert!(golem_moved.abs() < 0.01, "the golem moved {golem_moved}");
    assert_eq!(golem_flags, vec![HIT_HEAVY]);
    let (brute_moved, brute_flags) = pushed_by_whirlwind(MonsterKind::OrcBrute);
    assert!(brute_moved > 2.5, "the brute moved {brute_moved}");
    assert_eq!(brute_flags, vec![HIT_HEAVY | HIT_KNOCKBACK]);
}

#[test]
fn shots_push_along_their_flight_and_blasts_away_from_their_centre() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 10.0, 0.0);
    // Power Shot pushes 2 m, along +Z.
    act(&mut w, ranger, Action::Skill1);
    run(&mut w, 1.5);
    let s = state(&w, knight);
    assert!((s.z - 12.0).abs() < 0.05 && s.x == 0.0, "pushed to {}, {}", s.x, s.z);

    let engineer = join(&mut w, ClassId::Engineer, 60.0, 0.0, 0.0);
    let struck = join(&mut w, ClassId::Knight, 60.0, 10.0, 0.0);
    let beside = join(&mut w, ClassId::Knight, 62.0, 10.0, 0.0);
    // The bomb bursts on the knight it strikes and pushes 3 m.
    act(&mut w, engineer, Action::Skill2);
    run(&mut w, 1.5);
    assert!((state(&w, struck).z - 13.0).abs() < 0.05, "struck pushed to {}", state(&w, struck).z);
    let b = state(&w, beside);
    assert!((b.x - 65.0).abs() < 0.05 && (b.z - 10.0).abs() < 1e-3, "beside pushed to {}, {}", b.x, b.z);
}

#[test]
fn a_dodge_takes_no_poise_and_no_push() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let rogue = join(&mut w, ClassId::Rogue, 0.0, 2.0, PI);
    act(&mut w, knight, Action::Skill2);
    run(&mut w, 0.15);
    // The rogue rolls along +X just before the whirlwind lands.
    w.queue_input(rogue, MoveInput { seq: 1, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::Dodge });
    w.tick();
    run(&mut w, 0.6);
    let s = state(&w, rogue);
    assert!((s.z - 2.0).abs() < 1e-3, "pushed along z to {}", s.z);
    assert_eq!(w.poise(rogue), Some(100.0));
    assert!(hit_flags(&w.drain_events(), rogue).is_empty());
}

#[test]
fn a_killing_blow_neither_staggers_nor_pushes_and_respawn_restores_poise() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 3.0, PI);
    w.strike(mage, 80.0);
    w.set_poise(mage, 1.0);
    w.drain_events();
    act(&mut w, barbarian, Action::Skill2);
    run(&mut w, 0.6);
    let s = state(&w, mage);
    assert!(s.flags & FLAG_DEAD != 0);
    assert_eq!(s.z, 3.0, "the corpse was pushed");
    let flags = hit_flags(&w.drain_events(), mage);
    assert_eq!(flags.len(), 1);
    assert_eq!(flags[0] & (HIT_STAGGER | HIT_KNOCKBACK), 0);
    run(&mut w, 6.0);
    assert!(state(&w, mage).flags & (FLAG_DEAD | FLAG_STAGGERED) == 0);
    assert_eq!(w.poise(mage), Some(100.0));
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fightworld-game --test knockback`
Expected: FAIL (nobody is pushed; flags lack `HIT_KNOCKBACK`).

- [ ] **Step 3: Pushes on fighters**

In `crates/game/src/combat/defs.rs`, after `BLOCK_FACTOR`:

```rust
/// Share of a push that gets through a block.
pub const BLOCK_KNOCKBACK_FACTOR: f32 = 0.5;
/// Seconds a push takes, whatever its length.
pub const KNOCKBACK_SECONDS: f32 = 0.15;
```

In `crates/game/src/world/fighter.rs` (imports: `HIT_KNOCKBACK`, `BLOCK_KNOCKBACK_FACTOR`, `KNOCKBACK_SECONDS`, `crate::tavern::{in_room, passage}`):

After `Blow` (and drop any `#[allow(dead_code)]` added on `knockback` in Task 2):

```rust
/// A blow landing, and the point it came from, for pushing its target away.
#[derive(Clone, Copy)]
pub(super) struct Hit {
    pub blow: Blow,
    pub from_x: f32,
    pub from_z: f32,
    /// The way to push a target standing right on that point.
    pub dir_x: f32,
    pub dir_z: f32,
}

impl Hit {
    pub fn new(blow: Blow, from_x: f32, from_z: f32, dir_x: f32, dir_z: f32) -> Self {
        Self { blow, from_x, from_z, dir_x, dir_z }
    }

    /// The direction straight away from where the hit came from.
    fn away(&self, x: f32, z: f32) -> (f32, f32) {
        let (dx, dz) = (x - self.from_x, z - self.from_z);
        let distance = dx.hypot(dz);
        if distance > 1e-3 { (dx / distance, dz / distance) } else { (self.dir_x, self.dir_z) }
    }
}

/// Being pushed back by a hit.
pub(super) struct Knock {
    pub dir_x: f32,
    pub dir_z: f32,
    pub speed: f32,
    pub left: f32,
}
```

`Fighter` gains, after `dash`:

```rust
    /// A push in progress; it does not stop the fighter doing anything else.
    pub knock: Option<Knock>,
    /// Whether hits push it back; bosses stand their ground.
    pub pushable: bool,
```

initialised `knock: None, pushable: true` in `Fighter::new`. In `die`, add `self.knock = None;` after `self.interrupt();`.

Replace `batter`:

```rust
    /// The poise a landing blow takes and the push it gives. Returns the `HIT_*` bits for what happened.
    pub fn batter(&mut self, hit: &Hit, blocked: bool) -> u8 {
        let mut flags = 0;
        let poise = if blocked { hit.blow.poise * BLOCK_FACTOR } else { hit.blow.poise };
        if self.poise.take(poise) {
            self.statuses.add(StatusKind::Stagger, self.poise.stagger_seconds);
            self.interrupt();
            flags |= HIT_STAGGER;
        }
        let distance = if blocked { hit.blow.knockback * BLOCK_KNOCKBACK_FACTOR } else { hit.blow.knockback };
        if distance > 0.0 && self.pushable {
            let (dir_x, dir_z) = hit.away(self.x, self.z);
            self.knock = Some(Knock { dir_x, dir_z, speed: distance / KNOCKBACK_SECONDS, left: KNOCKBACK_SECONDS });
            flags |= HIT_KNOCKBACK;
        }
        flags
    }
```

Add a free function before `advance_actions`:

```rust
/// Carries a push one tick, through the same collision as walking. A push never takes anyone into
/// a doorway: the step that would ends it.
pub(super) fn carry_knock(f: &mut Fighter, map: &WorldMap) {
    let Some(knock) = f.knock.as_mut() else { return };
    let (x, z) = map.step_with(f.x, f.z, knock.dir_x, knock.dir_z, knock.speed, TICK_DT, f.radius);
    knock.left -= TICK_DT;
    let done = knock.left <= 1e-4;
    if passage(x, z).is_some() {
        f.knock = None;
        return;
    }
    (f.x, f.z) = (x, z);
    if done {
        f.knock = None;
    }
}
```

At the top of `advance_actions` add `carry_knock(f, map);`, and update its doc: `/// Carries a push and a dash along and lets a finished wind-up go off.`

In `crates/game/src/world/mod.rs` `step_player`, the linger branch also carries a push (a lingering character stands vulnerable):

```rust
        if pilot.linger.is_some() {
            // Standing still, but slows, roots, pushes and the like still run out.
            f.recover(TICK_DT);
            fighter::carry_knock(f, map);
            f.moving = false;
            return;
        }
```

(add `carry_knock` to the existing `use fighter::{..}` line and call it unqualified).

In `crates/game/src/world/monsters.rs` `add_monster`, after setting position and power: `f.pushable = pushed(def);` (import `pushed`).

- [ ] **Step 4: Every hit knows where it came from**

In `crates/game/src/world/combat.rs` (import `Hit` from `super::fighter`):

`damage` takes `hit: Option<Hit>` in place of `blow: Option<Blow>`:

```rust
    pub(super) fn damage(&mut self, attacker_id: Option<EntityId>, hit: Option<Hit>, target: EntityId, amount: f32) {
```

with

```rust
        if let Some(hit) = hit {
            if hit.blow.heavy {
                flags |= HIT_HEAVY;
            }
            // The dead neither reel nor fly.
            if !died {
                flags |= f.batter(&hit, blocked);
            }
        }
        let blow = hit.map(|h| h.blow);
```

before the `events.push(Event::Damage { .. })`, whose `source` stays `blow.filter(|_| attacker.is_some()).map(|b| b.skill)`. Doc: `/// Takes health from a target, honouring blocks, batters and pushes it, and handles the death that may follow.`

`apply`: arcs and novas come from the attacker, along its facing:

```rust
            Effect::Arc { range, half_angle, damage, stun } => {
                let hit = Hit::new(blow, x, z, dir_x, dir_z);
                for target in self.targets(owner, |f| in_arc(x, z, facing, range, half_angle, f.x, f.z, f.radius)) {
                    self.damage(Some(owner), Some(hit), target, damage * mult);
```

and the same `let hit = ..` / `Some(hit)` in the `Nova` arm.

`explode` takes a `Hit` instead of a `Blow`:

```rust
    #[allow(clippy::too_many_arguments)]
    fn explode(&mut self, owner: EntityId, x: f32, z: f32, radius: f32, shot: Shot, mult: f32, hit: Hit) {
        for target in self.targets(owner, |f| (f.x - x).hypot(f.z - z) <= radius + f.radius) {
            self.damage(Some(owner), Some(hit), target, shot.damage * mult);
```

`step_projectiles`: take the direction out with the rest:

```rust
            let (owner, shot, mult, blow, dir_x, dir_z, ax, az, bx, bz, spent) = {
                ..
                (p.owner, p.shot, p.mult, p.blow, p.dir_x, p.dir_z, ax, az, p.x, p.z, p.left <= 1e-4)
            };
```

A burst comes from its centre; a direct hit pushes along the flight:

```rust
                if let Some(radius) = shot.explode {
                    self.explode(owner, vx, vz, radius, shot, mult, Hit::new(blow, vx, vz, dir_x, dir_z));
                    ..
                }
                // Pushed along the shot's flight: it comes from just behind the victim.
                let hit = Hit::new(blow, vx - dir_x, vz - dir_z, dir_x, dir_z);
                self.damage(Some(owner), Some(hit), victim, shot.damage * mult);
```

and at the end of its range `self.explode(owner, bx, bz, radius, shot, mult, Hit::new(blow, bx, bz, dir_x, dir_z));`.

`step_deployables`, the trap (its move pushes nobody):

```rust
                        self.damage(Some(owner), Some(Hit::new(blow, x, z, 0.0, 0.0)), victim, TRAP_DAMAGE);
```

`World::hit` and `World::strike` in `mod.rs` keep passing `None`.

- [ ] **Step 5: Run the new tests**

Run: `cargo test -p fightworld-game --test knockback --test poise`
Expected: PASS.

- [ ] **Step 6: Update the tests the push now moves**

Run: `cargo test -p fightworld-game --test feedback --test monsters --test combat`. Expected failures and fixes:

`crates/game/tests/feedback.rs` (import `HIT_KNOCKBACK`):

- `a_heavy_skill_is_flagged_heavy_and_a_blocked_hit_blocked`: `assert_eq!(got[0].2, HIT_HEAVY | HIT_KNOCKBACK);`. The whirlwind pushes the target 3 m out of the slash's reach, so after `run(&mut w, 1.0);` put it back: `w.place(target, 0.0, 2.0, PI);`.
- `a_projectile_hit_carries_the_move_that_fired_it`: `assert_eq!(got[0].2, HIT_HEAVY | HIT_KNOCKBACK);`.
- `a_hit_from_someone_who_has_left_names_nobody`: `assert!(got.iter().all(|h| h.2 == HIT_HEAVY | HIT_KNOCKBACK), "{got:?}");` and its comment `// The bomb is heavy and pushes, and the hit still says so.`

`crates/game/tests/monsters.rs` `stunned_monsters_stand_still_and_lose_their_swing`: the bash now pushes the minion 2 m, so wait for the push to finish before measuring stillness: `run(&mut w, 0.3);` → `run(&mut w, 0.5);` with the comment `// The bash lands, and its push (0.15 s) is over, while the 1.2 s stun holds.`

`combat.rs` should pass unchanged (its pushed targets are only checked on the axis the push does not move, or for health). If anything else fails, read why: a push moving a target out of a later swing's reach is fixed by `w.place` before that swing, not by changing a rule.

- [ ] **Step 7: Run the whole crate**

Run: `cargo test -p fightworld-game --lib --test combat --test combat_parts --test feedback --test monsters --test poise --test knockback --test responsiveness --test motion_fixture --test leaving --test progression --test spawning`
Expected: PASS. (`motion_fixture` stays current: walking and dashes are unchanged when nobody is pushed.)

- [ ] **Step 8: Commit**

```bash
cargo fmt
git add crates/game
git commit -m "Push the targets of heavy hits back, short of walls and doors"
```

---

### Task 4: A Knight's block stops shots from the front

**Files:**
- Modify: `crates/game/src/combat/defs.rs` (`BLOCK_FRONT_HALF_ANGLE`)
- Modify: `crates/game/src/world/combat.rs` (`absorbs`, `absorb`, `step_projectiles`)
- Modify: `crates/protocol/src/lib.rs` (`Event::Damage` doc), regenerate `client/src/protocol/Event.ts`
- Create: `crates/game/tests/block.rs`
- Modify: `client/src/feel/hits.ts`, `client/src/feel/hits.test.ts`

**Interfaces:**
- Consumes: `Hit`, `step_projectiles` from Task 3.
- Produces: `combat::defs::BLOCK_FRONT_HALF_ANGLE: f32` (π/3); `Event::Damage { amount: 0, flags: HIT_BLOCKED }` for an absorbed shot; client label `"Blocked"`.

- [ ] **Step 1: Write the failing tests**

Create `crates/game/tests/block.rs`:

```rust
//! A blocking Knight stops projectiles from its front 120°; everything else gets through at a third.

use std::f32::consts::PI;

use fightworld_game::map::WorldMap;
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{Action, Appearance, ClassId, EntityId, EntityState, Event, HIT_BLOCKED};

fn world() -> World {
    World::new(WorldMap::empty(200.0))
}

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

fn state(w: &World, id: EntityId) -> EntityState {
    w.states().into_iter().find(|s| s.id == id).unwrap()
}

/// A ranger at the origin looking along +Z, and a blocking knight 10 m ahead facing `facing`.
fn ranger_and_blocker(w: &mut World, facing: f32) -> (EntityId, EntityId) {
    let ranger = join(w, ClassId::Ranger, 0.0, 0.0, 0.0);
    let knight = join(w, ClassId::Knight, 0.0, 10.0, facing);
    act(w, knight, Action::Skill3);
    w.drain_events();
    (ranger, knight)
}

#[test]
fn a_blocking_knight_stops_arrows_from_the_front() {
    let mut w = world();
    let (ranger, knight) = ranger_and_blocker(&mut w, PI);
    act(&mut w, ranger, Action::Attack);
    run(&mut w, 1.0);
    assert_eq!(state(&w, knight).hp, 195);
    assert_eq!(w.poise(knight), Some(140.0));
    let events = w.drain_events();
    let absorbed = events.iter().find_map(|e| match *e {
        Event::Damage { target, attacker, amount, flags, .. } if target == knight => Some((attacker, amount, flags)),
        _ => None,
    });
    assert_eq!(absorbed, Some((Some(ranger), 0, HIT_BLOCKED)));
    let ended = events.iter().find_map(|e| match *e {
        Event::ShotEnded { z, burst, .. } => Some((z, burst)),
        _ => None,
    });
    let (z, burst) = ended.expect("the arrow ends");
    assert!((z - 10.0).abs() < 1.0 && burst == 0.0, "ended at {z}, burst {burst}");
}

#[test]
fn the_front_is_sixty_degrees_either_side() {
    // Turned 50° from facing the shot: still stopped.
    let mut w = world();
    let (ranger, knight) = ranger_and_blocker(&mut w, PI + 50f32.to_radians());
    act(&mut w, ranger, Action::Attack);
    run(&mut w, 1.0);
    assert_eq!(state(&w, knight).hp, 195);

    // Turned 70°: the arrow gets through at a third (13 × 0.3 = 3.9, rounds to 4).
    let mut w = world();
    let (ranger, knight) = ranger_and_blocker(&mut w, PI + 70f32.to_radians());
    act(&mut w, ranger, Action::Attack);
    run(&mut w, 1.0);
    assert_eq!(state(&w, knight).hp, 195 - 4);
}

#[test]
fn arrows_from_behind_get_through_a_block_at_a_third() {
    let mut w = world();
    let (ranger, knight) = ranger_and_blocker(&mut w, 0.0);
    act(&mut w, ranger, Action::Attack);
    run(&mut w, 1.0);
    assert_eq!(state(&w, knight).hp, 195 - 4);
}

#[test]
fn a_block_stops_a_power_shot_and_whoever_stands_behind_is_safe() {
    let mut w = world();
    let (ranger, knight) = ranger_and_blocker(&mut w, PI);
    let behind = join(&mut w, ClassId::Knight, 0.0, 14.0, 0.0);
    act(&mut w, ranger, Action::Skill1);
    run(&mut w, 1.5);
    assert_eq!(state(&w, knight).hp, 195);
    assert_eq!(state(&w, knight).z, 10.0, "an absorbed shot pushes nobody");
    assert_eq!(state(&w, behind).hp, 195, "the piercing arrow went through the shield");
}

#[test]
fn a_blocked_bomb_does_not_burst() {
    let mut w = world();
    let engineer = join(&mut w, ClassId::Engineer, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 10.0, PI);
    let beside = join(&mut w, ClassId::Knight, 2.0, 10.0, 0.0);
    act(&mut w, knight, Action::Skill3);
    act(&mut w, engineer, Action::Skill2);
    run(&mut w, 1.5);
    assert_eq!(state(&w, knight).hp, 195);
    assert_eq!(state(&w, beside).hp, 195);
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::ShotEnded { burst, .. } if *burst == 0.0)));
}
```

In `client/src/feel/hits.test.ts`, add inside `describe("hitFeedback", ..)`:

```ts
  it("names a shot a block stopped instead of showing a zero", () => {
    const absorbed = damage({ target: ME, attacker: 7, amount: 0, flags: HIT.blocked, source: { type: "Class", class: "Ranger", slot: 0 } });
    expect(hitFeedback(absorbed, ME, mine, 0).number).toEqual({ text: "Blocked", style: "blocked" });
    expect(hitFeedback(absorbed, ME, mine, 0).flash).toBe(FLASH_GREY);
  });
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fightworld-game --test block` and `cd client && npx vitest run src/feel/hits.test.ts`
Expected: FAIL (the knight takes 13; the label reads "0").

- [ ] **Step 3: Absorb shots in front of a block**

In `crates/game/src/combat/defs.rs`, after `BLOCK_KNOCKBACK_FACTOR`:

```rust
/// A block covers this far either side of the blocker's facing: projectiles arriving within it are stopped.
pub const BLOCK_FRONT_HALF_ANGLE: f32 = std::f32::consts::FRAC_PI_3;
```

In `crates/game/src/world/combat.rs` (import `BLOCK_FRONT_HALF_ANGLE`, `Blow`), add to `impl World`:

```rust
    /// Whether `id` is blocking with its front to a projectile flying along (dir_x, dir_z).
    fn absorbs(&self, id: EntityId, dir_x: f32, dir_z: f32) -> bool {
        self.fighters.get(&id).is_some_and(|f| {
            let (fx, fz) = direction(f.facing);
            // A shot flying straight against the facing comes from dead ahead.
            f.statuses.has(StatusKind::Block) && -(fx * dir_x + fz * dir_z) >= BLOCK_FRONT_HALF_ANGLE.cos()
        })
    }

    /// A shot a block stopped: no damage, poise or push, but clients hear of it as a blocked hit of 0.
    fn absorb(&mut self, attacker_id: EntityId, blow: Blow, target: EntityId) {
        let attacker = Some(attacker_id).filter(|s| self.fighters.contains_key(s));
        let Some(f) = self.fighters.get(&target) else { return };
        let (x, z) = (f.x, f.z);
        self.events.push(Event::Damage {
            target,
            attacker,
            source: attacker.map(|_| blow.skill),
            flags: HIT_BLOCKED,
            amount: 0,
            x,
            z,
        });
    }
```

In `step_projectiles`, `end` carries the burst it ends with, and a block is checked before anything else:

```rust
            let mut end = None;
            for (_, victim, vx, vz) in crossed {
                self.projectiles[i].hit.push(victim);
                if self.absorbs(victim, dir_x, dir_z) {
                    self.absorb(owner, blow, victim);
                    end = Some((vx, vz, 0.0));
                    break;
                }
                if let Some(radius) = shot.explode {
                    self.explode(owner, vx, vz, radius, shot, mult, Hit::new(blow, vx, vz, dir_x, dir_z));
                    end = Some((vx, vz, radius));
                    break;
                }
                // Pushed along the shot's flight: it comes from just behind the victim.
                let hit = Hit::new(blow, vx - dir_x, vz - dir_z, dir_x, dir_z);
                self.damage(Some(owner), Some(hit), victim, shot.damage * mult);
                if shot.root > 0.0 {
                    self.afflict(victim, StatusKind::Root, shot.root);
                }
                if !shot.pierce {
                    end = Some((vx, vz, 0.0));
                    break;
                }
            }
            if end.is_none() && (spent || self.map.blocked(bx, bz, shot.radius)) {
                if let Some(radius) = shot.explode {
                    self.explode(owner, bx, bz, radius, shot, mult, Hit::new(blow, bx, bz, dir_x, dir_z));
                }
                end = Some((bx, bz, shot.explode.unwrap_or(0.0)));
            }

            match end {
                Some((x, z, burst)) => {
                    let projectile = self.projectiles.swap_remove(i);
                    self.events.push(Event::ShotEnded { id: projectile.id, x, z, burst });
                }
                None => i += 1,
            }
```

- [ ] **Step 4: Say what an amount of 0 means**

In `crates/protocol/src/lib.rs`, `Event::Damage`, add a doc line on `amount`:

```rust
        /// 0 for a projectile a block stopped.
        amount: u16,
```

Run `cargo test -p fightworld-protocol` to regenerate `client/src/protocol/Event.ts`.

In `client/src/feel/hits.ts`, `hitFeedback`:

```ts
    number: style ? { text: e.amount === 0 ? "Blocked" : String(e.amount), style } : null,
```

- [ ] **Step 5: Run the tests**

Run: `cargo test -p fightworld-game --test block --test knockback --test combat --test feedback` and `cd client && npm run typecheck && npx vitest run src/feel`
Expected: PASS. (`combat.rs` `block_reduces_and_enrage_increases_damage` is melee from the front: still ×0.3.)

- [ ] **Step 6: Commit**

```bash
cargo fmt
git add crates/game crates/protocol client/src/protocol client/src/feel
git commit -m "Let a Knight's block stop shots from the front"
```

---

### Task 5: A monster's swing holds its aim

**Files:**
- Modify: `crates/game/src/world/monsters.rs` (`step_monster`)
- Test: `crates/game/tests/monsters.rs`

**Interfaces:** none new.

- [ ] **Step 1: Write the failing test**

Append to `crates/game/tests/monsters.rs`:

```rust
#[test]
fn a_monster_winding_up_holds_its_aim_so_a_step_aside_escapes() {
    let mut w = world();
    // The knight stands to the minion's east and walks north while the minion winds up (0.4 s).
    let knight = join(&mut w, ClassId::Knight, 1.8, 0.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    let north = MoveInput { seq: 0, move_x: 0.0, move_z: 1.0, aim_x: 0.0, aim_z: 1.0, action: Action::None };
    let mut facings = Vec::new();
    let mut swung = false;
    for _ in 0..10 {
        w.queue_input(knight, north);
        w.tick();
        swung |= acted(&w.drain_events(), minion);
        facings.push(state(&w, minion).unwrap().facing);
    }
    assert!(swung, "the minion swung");
    // From its first tick (the press) until the swing goes off on its eighth, it does not turn.
    assert!(facings[..8].iter().all(|f| *f == facings[0]), "{facings:?}");
    assert_ne!(facings[9], facings[0], "once the swing is over it turns to its target again");
    assert_eq!(hp(&w, knight), max_hp(ClassId::Knight), "the swing went where the knight was");
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test -p fightworld-game --test monsters a_monster_winding_up`
Expected: FAIL on the facings assertion (the minion turns while winding up).

- [ ] **Step 3: Lock the facing during the wind-up**

In `crates/game/src/world/monsters.rs` `step_monster`, `Some((tx, tz, gap))` arm:

```rust
                // Once a swing is wound up its aim is fixed, so a step aside escapes it.
                if !f.statuses.has(StatusKind::Stun) && f.dash.is_none() && f.pending.is_none() {
                    f.facing = (tx - x).atan2(tz - z);
                }
```

- [ ] **Step 4: Run the monster tests**

Run: `cargo test -p fightworld-game --test monsters --test feedback`
Expected: PASS. If the facings assertion is off by one tick at either end (the swing starts on tick 1 and goes off on tick 8 by the wind-up arithmetic), adjust the slice bounds to the observed press and release ticks, keeping the claim: no turn between press and release, and a turn after.

- [ ] **Step 5: Commit**

```bash
cargo fmt
git add crates/game
git commit -m "Hold a monster's aim once its swing winds up"
```

---

### Task 6: Shield Bash charges

**Files:**
- Modify: `crates/game/src/combat/geometry.rs` (`first_contact`)
- Modify: `crates/game/src/combat/defs.rs` (`Effect::Dash.stops_at_foe`, `DODGE`, Leap Chop, Dash Stab, Shield Bash)
- Modify: `crates/game/src/monsters/defs.rs` (Pounce)
- Modify: `crates/game/src/world/fighter.rs` (`Dash.stops_at_foe`, `advance_actions`, `charge_obstacles`)
- Modify: `crates/game/src/world/combat.rs` (`apply`, `Effect::Dash` arm)
- Modify: `crates/game/src/world/mod.rs` (`step_player`), `crates/game/src/world/monsters.rs` (`step_monster`)
- Modify: `crates/game/src/balance/bot.rs` (`fits`)
- Modify: `crates/game/tests/combat.rs`, `crates/game/tests/combat_parts.rs`, `crates/game/tests/motion_fixture.rs`
- Regenerate: `client/src/game/__fixtures__/motion.json`
- Modify: `client/src/game/motion.test.ts`

**Interfaces:**
- Consumes: knockback and stagger (Tasks 2–3) only through the tests.
- Produces:
  - `combat::geometry::first_contact(x, z, dir_x, dir_z, reach, radius, bodies: &[(f32, f32, f32)]) -> Option<f32>`.
  - `Effect::Dash { distance, duration, invulnerable, stops_at_foe: bool, then }`.
  - `fighter::charge_obstacles(fighters: &BTreeMap<EntityId, Fighter>, id: EntityId) -> Vec<(f32, f32, f32)>`.
  - `advance_actions(f, id, map, obstacles: &[(f32, f32, f32)], jobs)`.

- [ ] **Step 1: Write the failing tests**

Append to `crates/game/tests/combat_parts.rs` (import `first_contact` alongside `in_arc`):

```rust
#[test]
fn a_charge_meets_the_first_body_ahead_of_it() {
    // A body 4 m ahead along +Z: two radii of 0.5 touch 1 m short of it.
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 5.0, 0.5, &[(0.0, 4.0, 0.5)]), Some(3.0));
    // The nearer of two.
    let two = [(0.0, 4.0, 0.5), (0.2, 2.5, 0.5)];
    let s = first_contact(0.0, 0.0, 0.0, 1.0, 5.0, 0.5, &two).unwrap();
    assert!((s - (2.5 - (1.0f32 - 0.04).sqrt())).abs() < 1e-5, "{s}");
    // Already touching, ahead: it stops at once.
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 5.0, 0.5, &[(0.0, 0.8, 0.5)]), Some(0.0));
}

#[test]
fn a_charge_passes_bodies_beside_behind_and_beyond_it() {
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 5.0, 0.5, &[(1.2, 3.0, 0.5)]), None, "beside");
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 5.0, 0.5, &[(0.0, -0.8, 0.5)]), None, "behind, even touching");
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 1.25, 0.5, &[(0.0, 4.0, 0.5)]), None, "beyond this step");
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 5.0, 0.5, &[]), None);
}
```

Append to `crates/game/tests/combat.rs`:

```rust
#[test]
fn shield_bash_charges_and_stops_at_the_first_foe_in_its_way() {
    let mut w = world();
    // In the open it runs its full 5 m.
    let lone = join(&mut w, ClassId::Knight, 50.0, 0.0, 0.0);
    act(&mut w, lone, Action::Skill1);
    run(&mut w, 0.6);
    assert!((state(&w, lone).z - 5.0).abs() < 0.05, "charged to {}", state(&w, lone).z);

    // A foe 4 m ahead stops it a body's width short, and takes the bash.
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 4.0, PI);
    act(&mut w, knight, Action::Skill1);
    run(&mut w, 0.4);
    assert!((state(&w, knight).z - 3.0).abs() < 0.05, "stopped at {}", state(&w, knight).z);
    assert!(has(&w, mage, FLAG_STUNNED));
    assert_eq!(hp(&w, mage), 90 - 10);
}

#[test]
fn shield_bash_hits_a_foe_already_at_arms_length() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 1.5, PI);
    act(&mut w, knight, Action::Skill1);
    run(&mut w, 0.4);
    assert!(state(&w, knight).z < 0.6, "ran on to {}", state(&w, knight).z);
    assert!(has(&w, barbarian, FLAG_STUNNED));
    assert_eq!(hp(&w, barbarian), max_hp(ClassId::Barbarian) - 10);
}

#[test]
fn shield_bash_passes_those_beside_its_path() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let aside = join(&mut w, ClassId::Mage, 2.0, 2.5, 0.0);
    act(&mut w, knight, Action::Skill1);
    run(&mut w, 0.6);
    assert!((state(&w, knight).z - 5.0).abs() < 0.05, "stopped at {}", state(&w, knight).z);
    assert_eq!(hp(&w, aside), 90, "the arc at the end of the charge is past them");
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fightworld-game --test combat_parts --test combat`
Expected: FAIL to compile (`first_contact` not found); after Step 3 alone, the bash tests fail (no charge).

- [ ] **Step 3: The contact test**

Append to `crates/game/src/combat/geometry.rs`:

```rust
/// How far a body of radius `radius` at (x, z), moving along the unit direction (dir_x, dir_z), can
/// go before it touches one of `bodies` (x, z, radius), if that is within `reach`. Bodies it has
/// passed, or that sit level with it, never stop it; one it already touches ahead stops it at once.
pub fn first_contact(
    x: f32,
    z: f32,
    dir_x: f32,
    dir_z: f32,
    reach: f32,
    radius: f32,
    bodies: &[(f32, f32, f32)],
) -> Option<f32> {
    bodies
        .iter()
        .filter_map(|&(bx, bz, br)| {
            let (ox, oz) = (bx - x, bz - z);
            let along = ox * dir_x + oz * dir_z;
            if along <= 0.0 {
                return None;
            }
            let room = radius + br;
            let aside_sq = ox * ox + oz * oz - along * along;
            if aside_sq > room * room {
                return None;
            }
            let s = (along - (room * room - aside_sq).sqrt()).max(0.0);
            (s <= reach).then_some(s)
        })
        .min_by(f32::total_cmp)
}
```

- [ ] **Step 4: Dashes that stop, and the charge**

In `crates/game/src/combat/defs.rs`, `Effect::Dash` gains a field:

```rust
    /// Forced movement, optionally untouchable, optionally ending early at the first fighter in the
    /// way, optionally ending in another effect.
    Dash {
        distance: f32,
        duration: f32,
        invulnerable: bool,
        stops_at_foe: bool,
        then: Option<&'static Effect>,
    },
```

Add `stops_at_foe: false` to `DODGE`, Leap Chop and Dash Stab (and to Pounce in `monsters/defs.rs`). Shield Bash becomes:

```rust
        skill(
            "Shield Bash",
            25.0,
            7.0,
            0.2,
            0.5,
            0.3,
            Anim::Stab,
            Effect::Dash {
                distance: 5.0,
                duration: 0.2,
                invulnerable: false,
                stops_at_foe: true,
                then: Some(&Effect::Arc { range: 2.8, half_angle: 0.87, damage: 10.0, stun: 1.2 }),
            },
        )
        .heavy()
        .hits(80.0, 2.0),
```

In `crates/game/src/world/fighter.rs` (imports: `std::collections::BTreeMap`, `crate::combat::geometry::first_contact`):

`Dash` gains `/// Ends at the first fighter in the way.` `pub stops_at_foe: bool,`.

Add before `advance_actions`:

```rust
/// What a charging fighter could run into: everyone else it could hit, as (x, z, radius), where
/// they stand now. Empty unless `id` is on a dash that stops at a foe.
pub(super) fn charge_obstacles(fighters: &BTreeMap<EntityId, Fighter>, id: EntityId) -> Vec<(f32, f32, f32)> {
    let charging = fighters.get(&id).and_then(|f| f.dash.as_ref()).is_some_and(|d| d.stops_at_foe);
    if !charging {
        return Vec::new();
    }
    fighters.iter().filter(|(other, f)| **other != id && f.targetable()).map(|(_, f)| (f.x, f.z, f.radius)).collect()
}
```

`advance_actions` takes the obstacles and cuts a charging step short:

```rust
/// Carries a push and a dash along and lets a finished wind-up go off. A charge ends at the first of
/// `obstacles` in its way.
pub(super) fn advance_actions(
    f: &mut Fighter,
    id: EntityId,
    map: &WorldMap,
    obstacles: &[(f32, f32, f32)],
    jobs: &mut Vec<Job>,
) {
    carry_knock(f, map);
    if let Some(dash) = f.dash.as_mut() {
        let contact = if dash.stops_at_foe {
            first_contact(f.x, f.z, dash.dir_x, dash.dir_z, dash.speed * TICK_DT, f.radius, obstacles)
        } else {
            None
        };
        // A full step keeps the dash's own arithmetic, which the client mirrors.
        let speed = contact.map_or(dash.speed, |s| s / TICK_DT);
        let (x, z) = map.step_with(f.x, f.z, dash.dir_x, dash.dir_z, speed, TICK_DT, f.radius);
        f.x = x;
        f.z = z;
        dash.left -= TICK_DT;
        if contact.is_some() || dash.left <= 1e-4 {
            let (then, blow) = (dash.then, dash.blow);
            f.dash = None;
            if let Some(effect) = then {
                jobs.push(job(f, id, effect, blow));
            }
        }
    }
    // (the pending wind-up block is unchanged)
```

In `crates/game/src/world/combat.rs` `apply`:

```rust
            Effect::Dash { distance, duration, invulnerable, stops_at_foe, then } => {
                ..
                f.dash = Some(Dash { dir_x, dir_z, speed: distance / duration, left: duration, stops_at_foe, then, blow });
```

In `crates/game/src/world/mod.rs` `step_player`, before `let World { map, fighters, .. } = self;`:

```rust
        let obstacles = fighter::charge_obstacles(&self.fighters, id);
```

and pass `&obstacles` to `advance_actions(f, id, map, &obstacles, jobs)`. In `crates/game/src/world/monsters.rs` `step_monster`, compute `let obstacles = charge_obstacles(&self.fighters, id);` before the `let World { .. } = self;` destructuring and pass it the same way (no monster charges today; the call keeps one rule for all).

- [ ] **Step 5: The scripted fighters charge from any range**

In `crates/game/src/balance/bot.rs` `fits`:

```rust
        // A charge that stops at its foe lands from any range it reaches; another dash needs room.
        Effect::Dash { distance: reach, stops_at_foe: true, .. } => distance <= reach + 1.0,
        Effect::Dash { distance: reach, .. } => (3.0..=reach + 1.0).contains(&distance),
```

- [ ] **Step 6: Retime the tests the charge delays**

The bash's blow now lands one tick later (after one charging step). Run `cargo test -p fightworld-game --test combat --test monsters --test balance`. Expected one failure, `combat.rs` `a_stun_interrupts_a_windup_and_a_dash`, in its leap part: the guard's bash now lands on the tick the leaper finishes its leap, and the leap's nova (queued first, by id) hits the guard. Press the bash one tick earlier:

```rust
    act(&mut w, leaper, Action::Skill1);
    // Timed so the charge meets the leaper in the air (its fifth of six steps) and the bash lands first.
    run(&mut w, 0.05);
    act(&mut w, guard, Action::Skill1);
```

(Tick arithmetic: the leap's dash is applied on tick 2 and steps on ticks 3–8; the bash pressed on tick 3 starts its charge on tick 6, and on tick 7 the leaper, stepped first, is 2.17 m away, so the charge stops after 1.17 m and the arc stuns the leaper before its last step.) `actions_are_refused_while_stunned_dead_or_unaffordable` and `monsters.rs` `stunned_monsters_stand_still_and_lose_their_swing` keep passing: the charge stops at once against a target 2 m away and the stun still lands before the target's own swing.

- [ ] **Step 7: The charge in the shared fixture**

In `crates/game/tests/motion_fixture.rs`, add a scenario after "dash stab" and update the module doc's first line to `//! The shared motion fixture: how the server moves a player through rolls, leaps, a charge, blinks, locks`:

```rust
        scenario("shield bash charge", Knight, -30.0, -30.0, vec![press(STILL, N, Action::Skill1), walk(14, N, N)]),
```

Regenerate and check:

```bash
UPDATE_FIXTURES=1 cargo test -p fightworld-game --test motion_fixture
cargo test -p fightworld-game --test motion_fixture
```

In `client/src/game/motion.test.ts`, extend the coverage test:

```ts
  it("covers rolls, a leap, a dash, a charge, blinks, a lock, a rock, the edge and a buffered press", () => {
    expect(fixture.scenarios.length).toBeGreaterThanOrEqual(11);
    expect(fixture.scenarios.map((s) => s.name)).toContain("dodge pressed during a swing");
    expect(fixture.scenarios.map((s) => s.name)).toContain("shield bash charge");
  });
```

Run: `cd client && npx vitest run src/game/motion.test.ts`
Expected: PASS (the client already mirrors a dash that ends in an effect, as for Leap Chop).

- [ ] **Step 8: Run everything touched**

Run: `cargo test -p fightworld-game --lib --test combat --test combat_parts --test feedback --test monsters --test poise --test knockback --test block --test responsiveness --test motion_fixture --test balance` and `cd client && npm run typecheck && npm test`
Expected: PASS.

- [ ] **Step 9: Commit**

```bash
cargo fmt
git add crates/game client/src/game
git commit -m "Make Shield Bash a charge that stops at the first foe"
```

---

### Task 7: The socket bots see a heavy hit's flags

**Files:**
- Modify: `crates/server/tests/bots.rs`

**Interfaces:**
- Consumes: the rules of Tasks 2, 3 and 6 over the real server.

- [ ] **Step 1: Write the test**

In `crates/server/tests/bots.rs`, add `HIT_HEAVY`, `HIT_KNOCKBACK`, `HIT_STAGGER`, `SkillRef` to the `fightworld_protocol` import, then add after `the_snapshot_names_the_press_that_started_the_players_move`:

```rust
#[tokio::test]
async fn a_heavy_hit_names_its_maker_and_tells_of_the_stagger_and_the_push() {
    let server = common::start(Config::for_tests()).await;
    let mut ada = Bot::join(&server, "Ada", ClassId::Knight).await;
    // Bob stands still; his socket stays open so he stays in the world.
    let _bob = Bot::join(&server, "Bob", ClassId::Knight).await;
    let bob_id = _bob.id;
    ada.until("Bob in view", |b| b.seen.contains_key(&bob_id)).await;
    let slash = SkillRef::Class { class: ClassId::Knight, slot: 0 };
    let bash = SkillRef::Class { class: ClassId::Knight, slot: 1 };
    let landed = |b: &Bot, skill: SkillRef| {
        b.heard
            .iter()
            .filter(|e| matches!(e, Event::Damage { target, source: Some(s), .. } if *target == bob_id && *s == skill))
            .count()
    };

    // Three slashes take 75 of a knight's 140 poise, each within 2 s of the last.
    let deadline = Instant::now() + PATIENCE;
    while landed(&ada, slash) < 3 {
        assert!(Instant::now() < deadline, "the slashes never landed");
        let (x, z) = ada.spot(bob_id).expect("Bob stays in view");
        ada.step(x, z, MELEE_REACH, Action::Attack).await;
    }
    // Shield Bash takes 80 more: it breaks his poise and pushes him back.
    while landed(&ada, bash) < 1 {
        assert!(Instant::now() < deadline, "the bash never landed");
        let (x, z) = ada.spot(bob_id).expect("Bob stays in view");
        ada.step(x, z, MELEE_REACH, Action::Skill1).await;
    }
    let (attacker, flags) = ada
        .heard
        .iter()
        .find_map(|e| match *e {
            Event::Damage { target, attacker, source: Some(s), flags, .. } if target == bob_id && s == bash => {
                Some((attacker, flags))
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(attacker, Some(ada.id));
    let wanted = HIT_HEAVY | HIT_STAGGER | HIT_KNOCKBACK;
    assert_eq!(flags & wanted, wanted, "flags {flags:#06b}");
}
```

- [ ] **Step 2: Run it**

Run: `cargo test -p fightworld-server --test bots a_heavy_hit`
Expected: PASS (the rules are already in place). If the slashes land before Bob's 3 s spawn protection ends, they deal nothing and are not counted, so the loop simply waits. If the bash lands more than 2 s after the third slash (a slow machine), poise refills and `HIT_STAGGER` is missing: then add a fourth slash (`< 4`), which still leaves 40 poise for the bash to break.

- [ ] **Step 3: Commit**

```bash
git add crates/server/tests/bots.rs
git commit -m "Check a heavy hit's maker, stagger and push over the socket"
```

---

### Task 8: Balance, docs and verification

**Files:**
- Modify (generated): `docs/balance-report.md`
- Modify: `docs/balance.md`
- Possibly modify: numbers from Tasks 1–3 (only under the tuning rules below)

- [ ] **Step 1: Measure the targets**

Run:

```bash
cargo test --release -p fightworld-game --test balance_bands
cargo run --release -p fightworld-game --example balance > docs/balance-report.md
```

- [ ] **Step 2: Tune only if a band fails**

If `balance_bands` passes, skip to Step 3. If it fails, follow the rule agreed for this plan:

- Change only numbers this plan added: a move's `.hits(poise, knockback)`, a monster's `poise`, `STAGGER_SECONDS`, `LONG_STAGGER_SECONDS`, `STAGGER_IMMUNITY_SECONDS`, `POISE_REFILL_SECONDS`, `KNOCKBACK_SECONDS`, `BLOCK_KNOCKBACK_FACTOR`, `STAGGER_SPEED`. Never a kit's damage, health, cooldown or an item.
- One number per change, at most 25%, in the file that owns it. Keep a change only if it brings the failing band closer without pushing another out; otherwise put it back.
- Keep the Task 1 data tests passing (heavy 60–100 poise and 1.5–4 m, basic 20–30): a number may not leave the spec's range.
- At most 10 kept changes. If a band still fails after that, stop and ask the user, showing the report.

Rerun Step 1 after each kept change.

- [ ] **Step 3: Record it in `docs/balance.md`**

Add a section before "Known limits":

```markdown
## Poise and stagger

Plan 12 added poise, stagger, knockback, the Knight's Shield Bash charge and frontal block. Poise and knockback per move live with each move in `combat/defs.rs` and `monsters/defs.rs`; poise timing in `combat/poise.rs`. The scripted fighters neither dodge nor block, so the frontal block shows only when a Knight's Block happens to face a shot.

<one bullet per target, in or out, from the new report, as in "After tuning">
```

Add any kept tuning changes as rows of the "Changes" table (file, number, before → after, why), continuing its format. If the Knight's "0 of 6 against every ranged class" in "Known limits" changed, update that bullet with the new count.

- [ ] **Step 4: Full checks**

```bash
cargo fmt --check && cargo clippy --workspace --all-targets && cargo test --workspace
cd client && npm run typecheck && npm test && npm run build
git status --short client/src/protocol
```

Expected: all PASS, no clippy warnings, no uncommitted protocol changes.

- [ ] **Step 5: Playtest in the Browser pane**

Start the server from this worktree with dev login (`docker compose up --build`, or a local, uncommitted launch configuration pointing `STATIC_DIR` and `--manifest-path` at this worktree; the committed `.claude/launch.json` points at the main checkout). Open `http://localhost:8080` and `http://127.0.0.1:8080` in two Browser pane tabs, each signed in with dev login. Make a Knight in one and a Mage in the other, and check:

- The Knight's Shield Bash from 3–5 m charges, stops at the Mage and stuns them; from 1 m it bashes almost on the spot. The Knight's own screen eases (no snap) when the server stops the charge short.
- Whirlwind pushes the Mage about 3 m away; a push toward a tree stops at the trunk.
- Repeated slashes stagger the Mage: the nameplate shows "Staggered", the full-body reaction plays, and the Mage's presses do nothing for a moment.
- With Block up, the Mage's Arcane Bolt from the front shows "Blocked" and does no damage; from behind it does a third.
- Near a Skeleton Minion or Orc Raider, its swing goes where it aimed when it started: stepping aside during the wind-up avoids it.
- The browser console has no errors.

Take a screenshot of a staggered Mage for the record.

- [ ] **Step 6: Commit**

```bash
git add docs
git commit -m "Measure the balance with poise, stagger and knockback"
```

Fixes found in Steps 4–5 follow the test-first steps of the task they belong to, then `git commit -m "Fix what the Plan 12 playtest found"`.

- [ ] **Step 7: Carry forward**

Update the memory note `iteration-2-carry-forward.md` (no Plan 12 items were owed). Add for Plan 13: the charge's early stop is not predicted (it eases in through reconciliation), so its dust line should start from the server's position; stagger and knockback have no visuals beyond the reaction and the label yet. Add for Plan 15: rooted Knights can no longer Shield Bash (it is a dash); the harness's bots should learn to read `FLAG_STAGGERED` and aim around a Block's front.

---

## Verification

- `cargo fmt --check`, `cargo clippy --workspace --all-targets`, `cargo test --workspace` (includes the new `poise`, `knockback` and `block` test binaries, the regenerated motion fixture check, `balance_bands`, and the socket bots).
- `cd client && npm run typecheck && npm test && npm run build` (fixture replay including "shield bash charge", the "Blocked" label).
- Browser pane playtest with two dev-login tabs (Task 8 Step 5).
