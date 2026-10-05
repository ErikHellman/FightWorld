# FightWorld Plan 15: Rebalance and verify — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Finish iteration 2. The balance harness's scripted fighters dodge telegraphed heavy moves, block shots and hold fire into a raised shield; two new targets (no hard counters, telegraphs work) join the old ones; the numbers are tuned until every target passes; a `crowd` example and a frame-time readout let the fight feel be playtested solo; the spec's verification list is walked with the user.

**Architecture:** A new `balance/threats.rs` turns the server's `Action` events into the moves a fighter can see coming (`Windup`), with their real ground (`Area`) and landing time. The scripted fighter (`balance/bot.rs` `decide`) reads them through its `View`: it rolls clear of a heavy move a quarter second after it begins, a Knight turns its block to a shot being wound up at it, and nobody shoots into a shield's front. `fights.rs` tracks those moves for every fight and tallies the heavy moves each side faced and the damage they did. The targets move from the band test file into `balance/targets.rs`, so the band tests and a tuning score (`examples/balance.rs -- --score`) read the same numbers; `tools/balance/sweep.mjs` tries each listed number up and down and ranks the results. `crates/server/examples/crowd.rs` signs scripted players in over the real socket and drives them with the same `decide`. A `?stats` readout in the client shows frame times and draw counts.

**Tech Stack:** Rust 2024 (`fightworld-game`, `fightworld-server` example with `tokio`, `reqwest`, `tokio-tungstenite`), Node 22 (`node:test`, the sweep tool), TypeScript + Vitest (the readout), Docker Compose, the Browser pane.

**Spec:** `docs/superpowers/specs/2026-10-04-fightworld-iteration-2-fight-feel-design.md` (sections "Rebalance", "Playtest tooling", "Verification"; Implementation order step 15: "Rebalance and verify: harness updates, new targets, tuning, the `crowd` example, README, playtest").

## Context

Plans 1–14 are merged (Plan 14, sound, as PR #12). Plan 16 (music, `docs/superpowers/specs/2026-10-05-fightworld-music-design.md`) is written after this plan merges.

What this plan builds on:

- **The balance harness** (`crates/game/src/balance/`, Plan 9): `bot.rs` `decide(&View) -> MoveInput` (close to or back off to `preferred_range`, use the last-unlocked ready skill that `fits`, else the attack; a party member keeps `ALLY_SPACING` and `spares_allies`); `fights.rs` `duel`, `hunt`, `raid` play whole fights in a private `World` (`play` drains events each tick only to find `Died`); `survey.rs` `DuelGrid`, `hunts`, `raids`, `common_kill_seconds`, `Record`; `pace.rs`. `examples/balance.rs` prints `docs/balance-report.md` in under a second (release), so a full measurement after a source change costs about 3.5 s (the rebuild).
- **The targets** live as tests in `crates/game/tests/balance_bands.rs`. Two have been `#[ignore]`d since Plan 12 (the user chose this): `every_class_wins_between_a_third_and_two_thirds_of_its_duels` and `elites_are_a_real_fight_but_a_fair_one`. The report (`docs/balance-report.md`) shows about ten 0-of-6 match-ups at each duel level (for example Barbarian and Rogue against Knight, Engineer against Ranger and Mage, Ranger against Rogue).
- **The server's facts:** `Event::Action { id, anim, skill: SkillRef, windup, lock, area: Option<Area>, dir_x, dir_z }`; `Event::Damage { target, attacker, source, flags (HIT_HEAVY, HIT_BLOCKED, HIT_STAGGER, HIT_KNOCKBACK), amount, x, z }`; snapshot flags `FLAG_STAGGERED`, `FLAG_STUNNED`, `FLAG_ROOTED`, `FLAG_BLOCKING`, `FLAG_DEAD`. A monster's facing and aim lock during its wind-up (Plan 12). A dodge (`Action::Dodge`, slot 4, `DODGE`: 20 resource, 1.2 s cooldown) rolls 5 m the way the input moves, untouchable for its 0.25 s. A Knight's `Block` (skill 3, unlocked at 6) absorbs projectiles arriving within `BLOCK_FRONT_HALF_ANGLE` of its facing; a fighter faces its input's aim. A rooted fighter's dash or blink is refused.
- **Dev login:** `POST /auth/dev {name}` sets the `fw_session` cookie; `PUT /api/character` saves a `Character`; `GET /ws` with that cookie joins. Requests without an `Origin` header are allowed. New characters join on a 4 m ring round the plaza at (0, 0); respawns are random across the world.
- **The client** has no frame-time readout. `client/src/render/scene.ts` owns the `WebGLRenderer`; `client/src/game/game.ts` runs the frame loop and ends it with `world.render(now / 1000)`.

Carried forward from Plans 10–14 (the iteration-2 memory), all folded in here:

- `crates/game/tests/feedback.rs` hard-codes kit numbers (3.0, 0.96, 3.6, 5.0); `knockback.rs` and `block.rs` assume Spin's 3 m, Whirlwind's push landing in the door, Knight poise 140 and health 195. Task 1 makes them read the kit before anything is tuned.
- Un-ignore the two Plan 12 bands (Task 8). New 0-of-6 match-ups are the "no hard counters" target.
- Rooted Knights can no longer Shield Bash (it is a dash); harness bots should read `FLAG_STAGGERED` and aim around a Block's front (Tasks 2 and 3).
- The Browser pane cannot take pointer lock: it can walk and dodge but not attack, so the live checks need the user, with the `crowd` example (Tasks 9 and 11).
- In the crowd playtest, watch: hit-stop freezing a distant turret or trap owner; hit-stop frequency in brawls; material count from per-view material clones (the 60 fps check); telegraph timing against the server's release; the own Shield Bash dust line against the eased-back prediction; GPU frame time with 12 bots; the 32-voice and 4-per-sound limits; barks and footsteps crowding out hits; pan direction; a pad-only player (no click or key) hearing nothing (Task 11).

## Scope decisions

Decided here (the user reviews them with the plan):

- **What a fighter sees coming.** A `Windup` is a move some fighter began, heard from its `Action`: who, which move, where its maker stands, its fixed direction, its `Area`, whether it is heavy, whether it shoots, its age and when it lands (wind-up, plus the run of a dash). A swing or burst goes off where its maker stands when it lands, so its position follows the maker; a charge's line starts where it began. A maker that falls, is stunned or staggered loses its wind-up (this is how the fighters "read `FLAG_STAGGERED`"), and so does one that disappears.
- **Reaction time 0.25 s** (`REACTION`), about a quick player's. A fighter reacts only to a move at least that old, so fast moves (Frost Nova, Dash Stab, Spin) land before anyone can roll, and every elite and boss heavy move (0.4–0.8 s to land) can be rolled out of when the roll is ready. Without it, scripted fighters would roll out of everything on the first tick and the duels would measure robots, not players.
- **Telegraphed means heavy with an `Area`**, the moves the client draws a ground decal for. Heavy shots (Power Shot, Bomb, Fireball, Thorn Shot) are not rolled from; a fighter who can block turns its shield to any shot (heavy or not) being wound up at it within 0.5 rad (`AIM_CONE`), when its Block is ready.
- **Escape direction.** From a swing or a burst: straight away from its maker (5 m clears every one in the game). From a charge: to the side of its line the fighter already stands on.
- **Holding fire.** A fighter standing inside the front of a foe's raised Block uses no shot (attack or skill), the same front the server uses; it still moves and uses anything else that fits. Circling round the shield is not attempted: a scripted Knight always turns to face its foe.
- **"Telegraphs work" is measured per heavy move:** every class hunts each elite alone at levels 3, 12 and 24 and each boss alone at 12 and 24 (plus the monster's level bonus), once steady (never dodging) and once dodging. Over all of a monster's fights, the damage per heavy move it began must fall by at least 25%. Per move, not per fight, because a dodging fighter lives longer and so faces more moves.
- **"No hard counters" is read off the existing duel grid** (`DuelGrid::cells[a][b].wins >= 1`).
- **The targets become library code** (`balance/targets.rs`), each returning its misses with a distance in points. The band tests assert none; `--score` prints them and their total, which the sweep minimises. Points: percentage points for a share; for a time, a kill count or a price ratio, the distance as a percent of the band's nearer edge; for a 0-of-6 match-up, one fight's share (16.7); for bosses, one class's share (14.3) per class too many or too few.
- **The sweep tool is committed** (`tools/balance/sweep.mjs`, with `knobs.json`, 99 numbers): Plan 12 swept by hand, and this is the second pass that needs it. It writes each candidate into the source, scores it, and always puts the file back.
- **Tuning budget: 20 kept changes for this plan**, counted fresh (Plan 12's ten were its own, agreed then). Numbers the spec fixes are never tuned: player poise 100 and Knight 140, the 2 s refill and immunity, the 0.6 s stagger at 30% speed, the 1.5 s stagger of capped monsters, bosses' and the Necromancer's 300–500 poise, the 0.15 s push, Block's ×0.3 damage and poise and halved push, its 120° front, and Shield Bash's 5 m, 0.2 s charge, 1.2 s stun, 7 s cooldown and 0.2 s wind-up. Heavy moves keep 60–100 poise and 1.5–4 m of push. No item `key`, no formula (XP share, `100 × level^1.5`, death drops, timers).
- **The `crowd` example has its own small client.** The Plan 9 socket bot lives in a test file and only swings at a ring neighbour. The crowd signs in with the dev login, joins over the real socket, and drives each bot with the harness's `decide` (so the crowd rolls, blocks and uses its skills), fighting the nearest living thing within 20 m that stands within 15 m of a rally point: the plaza, or a player named with `--near`. Crowd characters start at level 1 (attack, first skill, dodge) and level as they fight; there is no dev way to set a level, and adding one is not in the spec (offered to the user at handoff).
- **A `?stats` readout** in the game's corner: frames a second, the slowest and 95th-percentile frame of the last 5 s, frames over 50 ms since joining, and the renderer's draws, triangles, programs, geometries and textures (the per-view material clones show as programs and draws). `fightworldStats()` in the console returns the same. A pause longer than a second (a hidden tab) is not counted as a frame. Off unless asked for.
- **Verification uses its own Compose project** (`-p fightworld-check`), so the user's `db-data` volume is never touched. The Browser pane runs the automated parts; the user plays the checklist in their own browser.

## Global Constraints

- "The server sends facts it already knows. It never sends art or sound names." This plan adds no protocol.
- Harness: "The Plan 9 harness (`crates/game/src/balance/`) gains: a bot dodges a telegraphed heavy attack aimed at it when its dodge is ready; a Knight bot blocks toward a foe winding up a projectile; bots do not fire projectiles into a Block's front."
- Targets: "Every target in `docs/balance.md` stays. Two are added and pinned in `crates/game/tests/balance_bands.rs`: **No hard counters:** every class wins at least 1 of 6 duels against every other class at levels 6, 15 and 25. **Telegraphs work:** against each boss and elite, a dodging bot takes at least 25% less damage from heavy attacks than a non-dodging one."
- Tuning: "Rules as in Plan 9: one number per change, at most 25%, in the file that owns it; at most 20 kept changes, then stop and ask; never an item `key` or a spec formula. `docs/balance.md` and `docs/balance-report.md` are updated."
- Spec-fixed combat numbers (never tuned): "100 for players (Knight 140)", "refills fully 2 s after the last poise damage", "staggered for 0.6 s … it moves at 30%", "cannot be staggered again for 2 s", "Bosses (Skeleton Golem, Black Knight) and the Necromancer have 300–500 poise; monsters with a `limit` are staggered for 1.5 s", "heavy skills 60–100 poise and 1.5–4 m knockback", "basic attacks 20–30 poise and 0 knockback", "over 0.15 s", "Block takes ×0.3 poise damage and halves knockback", "within its front 120°", "Shield Bash becomes a charge: `Dash { distance: 5.0, duration: 0.2, invulnerable: false, then: Some(arc …stun 1.2) }`, cooldown 7 s and wind-up 0.2 s unchanged".
- Playtest tooling: "`cargo run -p fightworld-server --example crowd -- --url http://localhost:8080 --bots 12` connects the Plan 9 scripted socket bots to a running server with dev login, so fights can be checked solo."
- Verification: "`docker compose up --build`, then the Browser pane with dev login in two tabs plus `crowd` with 12 bots. Check: Actions start on the press, and a refused press rolls back. Telegraphs can be dodged. Stagger and knockback read clearly. A Knight closes on a Ranger. Every skill and status looks distinct. Sound pans, and the voice limits hold in a brawl. The settings work and persist. The frame rate holds at 60 fps with 12 bots fighting on screen, with no frame over 50 ms." "The README gains the settings, sound credits and the `crowd` example."
- "Game logic in `crates/game` is built test-first."
- Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets` (no warnings), `cargo test --workspace`, `cd client && npm run typecheck && npm test && npm run build`, `node --test tools/balance/sweep.test.mjs`.

## Review Focus

1. **A move whose maker vanishes.** A monster that dies, is despawned or walks out of view mid-wind-up, or a player who leaves, must not leave a phantom threat that makes fighters roll at nothing forever. Pinned by "forgets a move whose maker fell, reels or is gone" (Task 2).
2. **A score that wobbles.** The sweep compares totals a few points apart; if two runs of the same source disagree, it chases noise. Pinned by Task 5 Step 6 (score twice, compare) and the existing `fights_are_repeatable_and_report_both_sides`.
3. **A tuned number silently contradicting tests, docs or the README.** For example a Knight's 195 health in `block.rs`, a mage bolt's 13 in `ws.rs`, Spin's 3 m in `knockback.rs`. Pinned by Task 1 (those tests read the kit) and Task 8 Steps 7–8 (the full suite, then a search for every changed value).
4. **Saved characters after tuning.** Saves hold level, XP and item keys; stats are recomputed on join. Pinned by Task 8 Step 9 (no `key:` line and no `items/` file changed).
5. **The crowd against the wrong server.** No dev login, a wrong address, or a server that goes away must give a clear message and a retry every 3 s, never a panic or a busy loop. Pinned by Task 9 Step 3.

## File Structure

| File | Task | Responsibility |
|---|---|---|
| `crates/game/tests/feedback.rs`, `knockback.rs`, `block.rs`, `combat.rs`, `crates/server/tests/bots.rs`, `ws.rs` | 1 | read kit numbers instead of literals |
| `crates/game/src/balance/threats.rs` (new) | 2 | `REACTION`, `AIM_CONE`, `Windup`, `Windups`, `move_def` |
| `crates/game/src/balance/bot.rs` | 3 | `View.threats`, `View.dodges`; roll, block, hold fire, no dash when rooted |
| `crates/game/src/balance/fights.rs` | 3, 4 | `Contender.dodges`, `steady()`; windups in `play`; `Heavy`, `Fight.heavy` |
| `crates/game/src/balance/survey.rs` | 4 | `telegraph_trials`, `heavy_pressure` |
| `crates/game/src/balance/targets.rs` (new) | 5 | every target as misses with points |
| `crates/game/src/balance/mod.rs` | 2–5 | exports |
| `crates/game/tests/balance.rs` | 2–4 | harness tests |
| `crates/game/tests/balance_bands.rs` | 5, 8 | the targets as tests |
| `crates/game/examples/balance.rs` | 5, 6 | `--score`; the Telegraphs table |
| `docs/balance.md`, `docs/balance-report.md` | 6, 8 | targets, baseline, changes, after tuning |
| `tools/balance/sweep.mjs`, `sweep.test.mjs`, `knobs.json` (new) | 7 | the sweep |
| `crates/game/src/combat/defs.rs`, `crates/game/src/monsters/defs.rs` | 8 | tuned numbers |
| `crates/server/examples/crowd.rs` (new) | 9 | the crowd |
| `client/src/game/frameStats.ts` (new), `client/src/ui/stats.ts` (new), `client/src/render/scene.ts`, `client/src/game/game.ts`, `client/src/style.css` | 10 | the `?stats` readout |
| `README.md` | 8, 9, 10 | balance, the crowd, the readout |

---

### Task 0: Branch and plan

**Files:**
- Create: `docs/superpowers/plans/2026-10-05-plan-15-rebalance-verify.md` (this plan)

- [ ] **Step 1: Name the branch for this plan**

The worktree branch is `claude/next-plan-020f17`, at Plan 14's merge.

```bash
git branch -m claude/plan-15-rebalance
git fetch origin
git merge --ff-only origin/main
git log --oneline -1
```

Expected: `13ce2a8 Merge pull request #12 ...` (or later).

- [ ] **Step 2: Commit this plan**

```bash
git add docs/superpowers/plans/2026-10-05-plan-15-rebalance-verify.md
git commit -m "Plan 15: rebalance and verify"
```

---

### Task 1: Tests read kit numbers from the kit

Before any number is tuned, the tests that restate kit numbers read them from `kit()` and `DODGE`, so a tuned number cannot break a test that is not about it. Nothing in `crates/game/src` changes; every test still passes.

**Files:**
- Modify: `crates/game/tests/feedback.rs`, `crates/game/tests/knockback.rs`, `crates/game/tests/block.rs`, `crates/game/tests/combat.rs`, `crates/server/tests/bots.rs`, `crates/server/tests/ws.rs`

**Interfaces:**
- Consumes: `fightworld_game::combat::defs::{kit, DODGE, Effect, BLOCK_FACTOR, BLOCK_KNOCKBACK_FACTOR}`.
- Produces: nothing new.

- [ ] **Step 1: `feedback.rs`**

Imports: `use fightworld_game::combat::defs::{DODGE, Effect, kit};`

In `an_action_names_the_class_slot_windup_area_and_direction`, replace

```rust
    assert_eq!(area, Some(Area::Arc { range: 3.0, half_angle: 0.96 }));
```

with

```rust
    let Effect::Arc { range, half_angle, .. } = slash.effect else { panic!("the slash is an arc") };
    assert_eq!(area, Some(Area::Arc { range, half_angle }));
```

and

```rust
    assert_eq!(got[0].2, Some(Area::Circle { radius: 3.6 }));
```

with

```rust
    let Effect::Nova { radius, .. } = kit(ClassId::Knight).skills[1].effect else { panic!("Whirlwind is a nova") };
    assert_eq!(got[0].2, Some(Area::Circle { radius }));
```

In `a_dodge_is_slot_four_and_goes_where_the_player_heads`, replace

```rust
    assert!(matches!(area, Some(Area::Line { length, .. }) if length == 5.0));
```

with

```rust
    let Effect::Dash { distance, .. } = DODGE.effect else { panic!("the dodge is a dash") };
    assert!(matches!(area, Some(Area::Line { length, .. }) if length == distance));
```

- [ ] **Step 2: `knockback.rs`**

Imports: `use fightworld_game::combat::defs::{BLOCK_FACTOR, BLOCK_KNOCKBACK_FACTOR, kit};`

After `fn hit_flags`, add:

```rust
/// Metres Spin (the Barbarian's second skill) pushes.
fn spin_push() -> f32 {
    kit(ClassId::Barbarian).skills[1].knockback
}

/// Metres Whirlwind (the Knight's second skill) pushes.
fn whirlwind_push() -> f32 {
    kit(ClassId::Knight).skills[1].knockback
}
```

`a_heavy_hit_pushes_its_target_straight_away`: delete the `// Spin pushes 3 m.` comment and replace the position assert with

```rust
    assert!((s.z - (3.0 + spin_push())).abs() < 0.05 && s.x == 0.0, "pushed to {}, {}", s.x, s.z);
```

`a_rock_and_the_world_edge_stop_a_push` becomes:

```rust
#[test]
fn a_rock_and_the_world_edge_stop_a_push() {
    let mut map = WorldMap::empty(200.0);
    map.add_rock(0.0, 6.0, 1.0);
    let mut w = World::new(map);
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 3.0, PI);
    act(&mut w, barbarian, Action::Skill2);
    run(&mut w, 0.6);
    // The rock's edge is at 5.0; the knight's body (0.5) stops against it, short of a full push.
    assert!(3.0 + spin_push() > 4.5, "a push this short never reaches the rock");
    assert!((state(&w, knight).z - 4.5).abs() < 0.05, "pushed to {}", state(&w, knight).z);

    // Half a push from the world's edge, a full push would carry the knight past it.
    let edge = join(&mut w, ClassId::Barbarian, 0.0, 197.0 - spin_push() / 2.0, 0.0);
    let pushed = join(&mut w, ClassId::Knight, 0.0, 200.0 - spin_push() / 2.0, PI);
    act(&mut w, edge, Action::Skill2);
    run(&mut w, 0.6);
    let z = state(&w, pushed).z;
    assert!(z <= 200.0 + 1e-3 && z > 199.9, "pushed to {z}");
}
```

`a_push_never_carries_anyone_through_the_tavern_door` becomes:

```rust
#[test]
fn a_push_never_carries_anyone_through_the_tavern_door() {
    let mut w = world();
    let door = TAVERN.entrance;
    let push = whirlwind_push();
    assert!(push > door.radius + 0.5, "a push this short never reaches the doorway");
    // A knight on the plaza whirls a mage toward the tavern's door: the full push would end in the doorway's middle.
    let knight = join(&mut w, ClassId::Knight, door.x, door.z + push + 2.5, PI);
    let mage = join(&mut w, ClassId::Mage, door.x, door.z + push, 0.0);
    act(&mut w, knight, Action::Skill2);
    run(&mut w, 0.6);
    assert!(!w.in_tavern(mage), "the push took the mage inside");
    let s = state(&w, mage);
    assert!((s.x - door.x).hypot(s.z - door.z) >= door.radius, "left in the doorway at {}, {}", s.x, s.z);
    assert!(s.z < door.z + push - 0.5, "the push still moved it, to {}", s.z);
}
```

`a_block_halves_the_push`: replace everything after `run(&mut w, 0.6);` (its three asserts and the comment) with

```rust
    let spin = &kit(ClassId::Barbarian).skills[1];
    let landed = 3.0 + spin.knockback * BLOCK_KNOCKBACK_FACTOR;
    assert!((state(&w, knight).z - landed).abs() < 0.05, "pushed to {}", state(&w, knight).z);
    assert_eq!(hit_flags(&w.drain_events(), knight), vec![HIT_HEAVY | HIT_BLOCKED | HIT_KNOCKBACK]);
    // And Spin's poise, cut as damage is.
    let left = kit(ClassId::Knight).poise - spin.poise * BLOCK_FACTOR;
    assert!((w.poise(knight).unwrap() - left).abs() < 1e-3);
```

`bosses_stand_their_ground`: replace `assert!(brute_moved > 2.5, "the brute moved {brute_moved}");` with

```rust
    assert!(brute_moved > whirlwind_push() * 0.9, "the brute moved {brute_moved}");
```

`shots_push_along_their_flight_and_blasts_away_from_their_centre`: replace the lines from `// Power Shot pushes 2 m, along +Z.` through the first position assert (five lines) with

```rust
    // Power Shot pushes along +Z.
    let power_push = kit(ClassId::Ranger).skills[0].knockback;
    act(&mut w, ranger, Action::Skill1);
    run(&mut w, 1.5);
    let s = state(&w, knight);
    assert!((s.z - (10.0 + power_push)).abs() < 0.05 && s.x == 0.0, "pushed to {}, {}", s.x, s.z);
```

`a_dodge_takes_no_poise_and_no_push`: `assert_eq!(w.poise(rogue), Some(kit(ClassId::Rogue).poise));`

`a_killing_blow_neither_staggers_nor_pushes_and_respawn_restores_poise`: `w.strike(mage, 80.0);` becomes `w.strike(mage, kit(ClassId::Mage).max_hp - 1.0);` and `assert_eq!(w.poise(mage), Some(100.0));` becomes `assert_eq!(w.poise(mage), Some(kit(ClassId::Mage).poise));`.

- [ ] **Step 3: `block.rs`**

Imports: add `use fightworld_game::combat::defs::{BLOCK_FACTOR, Effect, kit};`

After `fn state`, add:

```rust
/// A knight's full health.
fn full() -> u16 {
    kit(ClassId::Knight).max_hp as u16
}

/// What one of the ranger's arrows does through a block, rounded as damage is.
fn through_block() -> u16 {
    let Effect::Shots { shot, .. } = kit(ClassId::Ranger).attack.effect else { panic!("the ranger shoots") };
    (shot.damage * BLOCK_FACTOR).round().max(1.0) as u16
}
```

Then every `195` becomes `full()`, `Some(140.0)` becomes `Some(kit(ClassId::Knight).poise)`, every `195 - 4` becomes `full() - through_block()`, and the comment `// Turned 70°: the arrow gets through at a third (13 × 0.3 = 3.9, rounds to 4).` becomes `// Turned 70°: the arrow gets through, cut as a block cuts it.`

- [ ] **Step 4: `combat.rs`**

Imports: `use fightworld_game::combat::defs::{Effect, MAX_RESOURCE, kit};`

After `fn max_hp`, add:

```rust
/// What one hit of `effect` deals at level 1: an arc's or a nova's damage, a shot's, or a dash's landing blow.
fn damage_of(effect: &Effect) -> u16 {
    let damage = match *effect {
        Effect::Arc { damage, .. } | Effect::Nova { damage, .. } => damage,
        Effect::Shots { shot, .. } => shot.damage,
        Effect::Dash { then: Some(landing), .. } => return damage_of(landing),
        _ => panic!("{effect:?} deals no damage"),
    };
    damage.round() as u16
}
```

In `melee_hits_what_is_in_front_after_the_windup`, add `let slash = damage_of(&kit(ClassId::Knight).attack.effect);` after the three `join`s; `max_hp(ClassId::Knight) - 14` becomes `max_hp(ClassId::Knight) - slash` and `amount: 14,` becomes `amount: slash,`.

In `a_skill_pressed_during_an_attack_fires_when_the_attack_is_over`, `max_hp(ClassId::Knight) - 14 - 22` becomes

```rust
max_hp(ClassId::Knight) - damage_of(&kit(ClassId::Knight).attack.effect) - damage_of(&kit(ClassId::Knight).skills[1].effect)
```

In `arrows_fly_hit_the_first_target_and_stop`, `max_hp(ClassId::Knight) - 13` becomes `max_hp(ClassId::Knight) - damage_of(&kit(ClassId::Ranger).attack.effect)`.

- [ ] **Step 5: `bots.rs` and `ws.rs`**

`crates/server/tests/bots.rs`, in `a_heavy_hit_names_its_maker_and_tells_of_the_stagger_and_the_push`, replace

```rust
    // Three slashes take 75 of a knight's 140 poise, each within 2 s of the last.
    let deadline = Instant::now() + PATIENCE;
    while landed(&ada, slash) < 3 {
```

with

```rust
    // Slashes, each within 2 s of the last, until one Shield Bash more breaks a knight's poise.
    let knight = kit(ClassId::Knight);
    let slashes = ((knight.poise - knight.skills[0].poise) / knight.attack.poise).ceil().max(0.0) as usize;
    assert!(slashes as f32 * knight.attack.poise < knight.poise, "the slashes alone would stagger him");
    let deadline = Instant::now() + PATIENCE;
    while landed(&ada, slash) < slashes {
```

and the comment `// Shield Bash takes 80 more: it breaks his poise and pushes him back.` becomes `// The bash breaks his poise and pushes him back.`

`crates/server/tests/ws.rs`: imports `use fightworld_game::combat::defs::{Effect, kit};`. In `a_shot_hurts_another_player_and_everyone_hears_about_it`, after `let full = ...`, add

```rust
    let Effect::Shots { shot, .. } = kit(ClassId::Mage).attack.effect else { panic!("the mage's attack is a bolt") };
    let bolt = shot.damage.round() as u16;
```

and the `matches!` becomes

```rust
                    matches!(e, Event::Damage { target, attacker, source, amount, .. }
                        if *amount == bolt
                            && *target == knight_id
                            && *attacker == Some(mage_id)
                            && *source == Some(SkillRef::Class { class: ClassId::Mage, slot: 0 }))
```

If anything later in that test compares health with `13`, use `bolt` there too.

- [ ] **Step 6: Run them**

Run: `cargo test -p fightworld-game --test feedback --test knockback --test block --test combat && cargo test -p fightworld-server --test bots --test ws`
Expected: PASS, as before.

- [ ] **Step 7: Commit**

```bash
git add crates/game/tests crates/server/tests
git commit -m "Read kit numbers from the kit in tests, so tuning cannot break them"
```

---

### Task 2: What a fighter sees coming

**Files:**
- Create: `crates/game/src/balance/threats.rs`
- Modify: `crates/game/src/balance/mod.rs`
- Test: `crates/game/tests/balance.rs`

**Interfaces:**
- Consumes: `Event::Action`, `EntityState`, `Area`, `SkillRef`; `combat::defs::{kit, DODGE, Effect, SkillDef}`, `monsters::defs::monster`, `combat::geometry::in_arc`, `creeks::dist_to_segment`, `movement::TICK_DT`.
- Produces (exported from `fightworld_game::balance`):
  - `pub const REACTION: f32 = 0.25;` `pub const AIM_CONE: f32 = 0.5;`
  - `pub fn move_def(skill: SkillRef) -> Option<&'static SkillDef>`
  - `#[derive(Debug, Clone, Copy, PartialEq)] pub struct Windup { pub by: EntityId, pub skill: SkillRef, pub x: f32, pub z: f32, pub dir_x: f32, pub dir_z: f32, pub area: Option<Area>, pub landing: f32, pub heavy: bool, pub shoots: bool, pub age: f32, pub lands: f32 }` with `covers(&self, x, z, radius) -> bool`, `escape(&self, x, z) -> (f32, f32)`, `aims_at(&self, x, z) -> bool`.
  - `#[derive(Debug, Default)] pub struct Windups` with `hear(&mut self, events: &[Event], states: &[EntityState])` and `all(&self) -> &[Windup]`.

- [ ] **Step 1: Write the failing tests**

Append to `crates/game/tests/balance.rs`:

```rust
use fightworld_game::balance::{REACTION, Windup, Windups, move_def};
use fightworld_game::combat::defs::area;
use fightworld_protocol::{Event, FLAG_DEAD, FLAG_STAGGERED, FLAG_STUNNED, SkillRef};

const GOLEM_SMASH: SkillRef = SkillRef::Monster { kind: MonsterKind::SkeletonGolem, special: false };
const LEAP_CHOP: SkillRef = SkillRef::Class { class: ClassId::Barbarian, slot: 1 };
const POWER_SHOT: SkillRef = SkillRef::Class { class: ClassId::Ranger, slot: 1 };

/// The `Action` a server sends when `id` begins `skill` along `dir`.
fn action(id: u32, skill: SkillRef, dir: (f32, f32)) -> Event {
    let def = move_def(skill).expect("a move");
    Event::Action {
        id,
        anim: def.anim,
        skill,
        windup: def.windup,
        lock: def.lock,
        area: area(&def.effect),
        dir_x: dir.0,
        dir_z: dir.1,
    }
}

/// `state` with `flags` set.
fn flagged(mut state: EntityState, flags: u16) -> EntityState {
    state.flags = flags;
    state
}

/// The move `skill` by `by` standing at (x, z), heard `age` seconds ago.
fn windup(by: u32, skill: SkillRef, x: f32, z: f32, dir: (f32, f32), age: f32) -> Windup {
    let mut heard = Windups::default();
    heard.hear(&[action(by, skill, dir)], &[at(by, x, z)]);
    let mut w = heard.all()[0];
    w.age = age;
    w
}

#[test]
fn a_heard_move_knows_its_maker_ground_weight_and_landing() {
    let smash = windup(7, GOLEM_SMASH, 1.0, 2.0, (0.0, -1.0), 0.0);
    let def = move_def(GOLEM_SMASH).unwrap();
    assert_eq!((smash.by, smash.x, smash.z, smash.dir_x, smash.dir_z), (7, 1.0, 2.0, 0.0, -1.0));
    assert_eq!(smash.area, area(&def.effect));
    assert!(smash.heavy && !smash.shoots);
    assert_eq!((smash.age, smash.lands, smash.landing), (0.0, def.windup, 0.0));

    // A leap lands after its wind-up and its run, and its blow reaches past the line's end.
    let leap = windup(8, LEAP_CHOP, 0.0, 0.0, (0.0, 1.0), 0.0);
    assert!((leap.lands - 0.4).abs() < 1e-5, "lands at {}", leap.lands);
    assert_eq!(leap.landing, 3.0);

    let shot = windup(9, POWER_SHOT, 0.0, 0.0, (0.0, 1.0), 0.0);
    assert!(shot.shoots && shot.heavy && shot.area.is_none());
}

#[test]
fn a_move_is_seen_until_it_lands() {
    let mut heard = Windups::default();
    let golem = at(7, 0.0, 0.0);
    heard.hear(&[action(7, GOLEM_SMASH, (0.0, 1.0))], std::slice::from_ref(&golem));
    for _ in 0..12 {
        heard.hear(&[], std::slice::from_ref(&golem));
    }
    assert_eq!(heard.all().len(), 1, "still winding up after 0.6 s");
    assert!((heard.all()[0].age - 0.6).abs() < 1e-4);
    for _ in 0..3 {
        heard.hear(&[], std::slice::from_ref(&golem));
    }
    assert!(heard.all().is_empty(), "landed by 0.75 s");
}

#[test]
fn forgets_a_move_whose_maker_fell_reels_or_is_gone() {
    for flags in [FLAG_DEAD, FLAG_STUNNED, FLAG_STAGGERED] {
        let mut heard = Windups::default();
        heard.hear(&[action(7, GOLEM_SMASH, (0.0, 1.0))], &[at(7, 0.0, 0.0)]);
        heard.hear(&[], &[flagged(at(7, 0.0, 0.0), flags)]);
        assert!(heard.all().is_empty(), "flags {flags:#b}");
    }
    let mut heard = Windups::default();
    heard.hear(&[action(7, GOLEM_SMASH, (0.0, 1.0))], &[at(7, 0.0, 0.0)]);
    heard.hear(&[], &[]);
    assert!(heard.all().is_empty(), "a maker out of sight takes its move with it");
}

#[test]
fn a_new_move_ends_the_last_and_a_swing_follows_its_maker() {
    let mut heard = Windups::default();
    heard.hear(&[action(7, GOLEM_SMASH, (0.0, 1.0))], &[at(7, 0.0, 0.0)]);
    heard.hear(&[action(7, GOLEM_SMASH, (1.0, 0.0))], &[at(7, 0.0, 0.0)]);
    assert_eq!(heard.all().len(), 1);
    assert_eq!(heard.all()[0].dir_x, 1.0);
    heard.hear(&[], &[at(7, 3.0, 4.0)]);
    assert_eq!((heard.all()[0].x, heard.all()[0].z), (3.0, 4.0), "a swing goes off where its maker stands");

    let mut heard = Windups::default();
    heard.hear(&[action(8, LEAP_CHOP, (0.0, 1.0))], &[at(8, 0.0, 0.0)]);
    heard.hear(&[], &[at(8, 0.0, 2.0)]);
    assert_eq!((heard.all()[0].x, heard.all()[0].z), (0.0, 0.0), "a charge's line starts where it began");
}

#[test]
fn what_a_move_covers() {
    let smash = windup(7, GOLEM_SMASH, 0.0, 0.0, (0.0, 1.0), 0.0);
    assert!(smash.covers(0.0, 3.0, 0.5), "in front");
    assert!(!smash.covers(0.0, -3.0, 0.5), "behind");
    assert!(!smash.covers(0.0, 6.0, 0.5), "out of reach");

    let leap = windup(8, LEAP_CHOP, 0.0, 0.0, (0.0, 1.0), 0.0);
    assert!(leap.covers(2.0, 7.0, 0.5), "beside the landing, inside its blow");
    assert!(!leap.covers(5.0, 3.0, 0.5), "well to the side of the line");
    assert!(!windup(9, POWER_SHOT, 0.0, 0.0, (0.0, 1.0), 0.0).covers(0.0, 3.0, 0.5), "a shot has no ground");
}

#[test]
fn rolling_clear_goes_away_from_a_swing_and_aside_from_a_charge() {
    let smash = windup(7, GOLEM_SMASH, 0.0, 0.0, (0.0, 1.0), 0.0);
    let (x, z) = smash.escape(0.0, 2.0);
    assert!(x.abs() < 1e-5 && (z - 1.0).abs() < 1e-5, "({x}, {z})");

    let leap = windup(8, LEAP_CHOP, 0.0, 0.0, (0.0, 1.0), 0.0);
    let (x, z) = leap.escape(1.0, 4.0);
    assert!((x - 1.0).abs() < 1e-5 && z.abs() < 1e-5, "to its own side, ({x}, {z})");
    let (x, _) = leap.escape(-1.0, 4.0);
    assert!((x + 1.0).abs() < 1e-5);
}

#[test]
fn a_shot_aims_at_what_lies_along_its_direction() {
    let shot = windup(9, POWER_SHOT, 0.0, 0.0, (0.0, 1.0), REACTION);
    assert!(shot.aims_at(1.0, 10.0));
    assert!(!shot.aims_at(10.0, 1.0));
    assert!(!shot.aims_at(0.0, -10.0));
}
```

The existing helper `at(id, x, z)` builds an `EntityState` with `flags: 0` and `facing: 0.0`.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fightworld-game --test balance`
Expected: FAIL to compile: `REACTION`, `Windup`, `Windups`, `move_def` are not in `fightworld_game::balance`.

- [ ] **Step 3: Write `threats.rs`**

`crates/game/src/balance/threats.rs`:

```rust
//! What a scripted fighter sees coming: the moves fighters have begun, as their `Action` events
//! told it, until they land.

use fightworld_protocol::{Area, EntityId, EntityState, Event, FLAG_DEAD, FLAG_STAGGERED, FLAG_STUNNED, SkillRef};

use crate::combat::defs::{DODGE, Effect, SkillDef, kit};
use crate::combat::geometry::in_arc;
use crate::creeks::dist_to_segment;
use crate::monsters::defs::monster;
use crate::movement::TICK_DT;

/// Seconds a scripted fighter takes to react to a move it sees begin: about a quick player's.
pub const REACTION: f32 = 0.25;
/// A shot is aimed at whatever lies within this many radians of its direction.
pub const AIM_CONE: f32 = 0.5;

/// The definition of the move `skill` names; `None` for a slot no kit has.
pub fn move_def(skill: SkillRef) -> Option<&'static SkillDef> {
    match skill {
        SkillRef::Class { class, slot } => {
            let kit = kit(class);
            match slot {
                0 => Some(&kit.attack),
                1..=3 => Some(&kit.skills[slot as usize - 1]),
                4 => Some(&DODGE),
                _ => None,
            }
        }
        SkillRef::Monster { kind, special } => {
            let def = monster(kind);
            if special { def.special.as_ref().map(|s| &s.skill) } else { Some(&def.attack) }
        }
    }
}

/// A move under way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Windup {
    /// Who makes it.
    pub by: EntityId,
    pub skill: SkillRef,
    /// Where it goes off from: its maker, or for a charge where the charge began.
    pub x: f32,
    pub z: f32,
    /// The way it goes, fixed when it began.
    pub dir_x: f32,
    pub dir_z: f32,
    /// The ground it covers, measured from (x, z); `None` for shots and the rest.
    pub area: Option<Area>,
    /// How far a charge's landing blow reaches from where the charge ends; 0 for other moves.
    pub landing: f32,
    pub heavy: bool,
    /// Fires projectiles.
    pub shoots: bool,
    /// Seconds since it began.
    pub age: f32,
    /// Seconds from its start until it lands.
    pub lands: f32,
}

impl Windup {
    /// Whether it would catch a body of `radius` standing at (x, z).
    pub fn covers(&self, x: f32, z: f32, radius: f32) -> bool {
        match self.area {
            Some(Area::Arc { range, half_angle }) => {
                in_arc(self.x, self.z, self.dir_x.atan2(self.dir_z), range, half_angle, x, z, radius)
            }
            Some(Area::Circle { radius: reach }) => (x - self.x).hypot(z - self.z) <= reach + radius,
            Some(Area::Line { length, width }) => {
                let (end_x, end_z) = (self.x + self.dir_x * length, self.z + self.dir_z * length);
                dist_to_segment(x, z, self.x, self.z, end_x, end_z) <= (width / 2.0).max(self.landing) + radius
            }
            None => false,
        }
    }

    /// The way to roll clear of it from (x, z): aside from a charge, to the side already taken;
    /// straight away from anything else's maker.
    pub fn escape(&self, x: f32, z: f32) -> (f32, f32) {
        let (dx, dz) = (x - self.x, z - self.z);
        // (dir_z, -dir_x) points to one side of the line, its opposite to the other.
        let aside = |sign: f32| (self.dir_z * sign, -self.dir_x * sign);
        if matches!(self.area, Some(Area::Line { .. })) {
            return aside(if dx * self.dir_z - dz * self.dir_x >= 0.0 { 1.0 } else { -1.0 });
        }
        let distance = dx.hypot(dz);
        if distance > 1e-3 { (dx / distance, dz / distance) } else { aside(1.0) }
    }

    /// Whether it goes toward (x, z): within `AIM_CONE` of its direction.
    pub fn aims_at(&self, x: f32, z: f32) -> bool {
        let (dx, dz) = (x - self.x, z - self.z);
        let distance = dx.hypot(dz);
        distance > 1e-3 && (self.dir_x * dx + self.dir_z * dz) / distance >= AIM_CONE.cos()
    }
}

/// How far an effect's blow reaches from where it goes off.
fn reach(effect: &Effect) -> f32 {
    match *effect {
        Effect::Arc { range, .. } => range,
        Effect::Nova { radius, .. } => radius,
        _ => 0.0,
    }
}

/// The moves under way, kept from tick to tick.
#[derive(Debug, Default)]
pub struct Windups {
    list: Vec<Windup>,
}

impl Windups {
    /// After a tick: ages what it knew, adds the moves `events` say began, follows each maker to
    /// where `states` put it, and forgets moves that have landed or whose makers are gone, dead,
    /// stunned or staggered (either of which cancels a wind-up).
    pub fn hear(&mut self, events: &[Event], states: &[EntityState]) {
        for w in &mut self.list {
            w.age += TICK_DT;
        }
        for event in events {
            let Event::Action { id, skill, windup, area, dir_x, dir_z, .. } = *event else { continue };
            // A fighter makes one move at a time: a new one means the last is over.
            self.list.retain(|w| w.by != id);
            let (Some(def), Some(at)) = (move_def(skill), states.iter().find(|s| s.id == id)) else { continue };
            let (lands, landing) = match def.effect {
                Effect::Dash { duration, then, .. } => (windup + duration, then.map_or(0.0, reach)),
                _ => (windup, 0.0),
            };
            self.list.push(Windup {
                by: id,
                skill,
                x: at.x,
                z: at.z,
                dir_x,
                dir_z,
                area,
                landing,
                heavy: def.heavy,
                shoots: matches!(def.effect, Effect::Shots { .. }),
                age: 0.0,
                lands,
            });
        }
        self.list.retain_mut(|w| {
            let Some(at) = states.iter().find(|s| s.id == w.by) else { return false };
            if at.flags & (FLAG_DEAD | FLAG_STUNNED | FLAG_STAGGERED) != 0 {
                return false;
            }
            // A swing or burst goes off where its maker stands; a charge starts where it began.
            if !matches!(w.area, Some(Area::Line { .. })) {
                (w.x, w.z) = (at.x, at.z);
            }
            w.age < w.lands
        });
    }

    pub fn all(&self) -> &[Windup] {
        &self.list
    }
}
```

`crates/game/src/balance/mod.rs`: add `mod threats;` after `mod survey;` and

```rust
pub use threats::{AIM_CONE, REACTION, Windup, Windups, move_def};
```

- [ ] **Step 4: Run them**

Run: `cargo test -p fightworld-game --test balance`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/game/src/balance crates/game/tests/balance.rs
git commit -m "Let scripted fighters see the moves under way, until they land or their maker reels"
```

---

### Task 3: Scripted fighters roll, block and hold fire

**Files:**
- Modify: `crates/game/src/balance/bot.rs`, `crates/game/src/balance/fights.rs`, `docs/balance.md` (the opening paragraph)
- Test: `crates/game/tests/balance.rs`

**Interfaces:**
- Consumes: `Windup`, `Windups`, `REACTION` (Task 2).
- Produces:
  - `View` gains `pub threats: &'a [Windup]` (foes' moves under way) and `pub dodges: bool`.
  - `Contender` gains `pub dodges: bool` (`typical` sets `true`) and `pub fn steady(self) -> Self` (the same fighter with `dodges: false`).

- [ ] **Step 1: Write the failing tests**

In `crates/game/tests/balance.rs`, the two existing places that build a `View` (`choose`, `choose_among`, and the one in `nobody_in_sight_means_standing_still`) add `threats: &[], dodges: true`. Then append:

```rust
use fightworld_protocol::{FLAG_BLOCKING, FLAG_ROOTED};

/// What a `class` player at the origin, with `me_flags`, does against `foe` with `threats` under way.
fn react(class: ClassId, you: &SelfState, me_flags: u16, foe: EntityState, threats: &[Windup]) -> MoveInput {
    let me = flagged(at(1, 0.0, 0.0), me_flags);
    decide(&View { class, me: &me, you, health: 1.0, foe: Some(&foe), allies: &[], threats, dodges: true })
}

#[test]
fn a_fighter_rolls_out_of_a_heavy_swing_it_sees_coming() {
    let smash = windup(2, GOLEM_SMASH, 0.0, 2.5, (0.0, -1.0), REACTION);
    let input = react(ClassId::Knight, &ready(6), 0, at(2, 0.0, 2.5), &[smash]);
    assert_eq!(input.action, Action::Dodge);
    assert!(input.move_z < -0.9, "away from the golem: {}", input.move_z);
}

#[test]
fn but_not_before_it_could_react_nor_from_what_misses_it_nor_from_a_light_blow() {
    let golem = at(2, 0.0, 2.5);
    let early = windup(2, GOLEM_SMASH, 0.0, 2.5, (0.0, -1.0), REACTION - 0.1);
    assert_ne!(react(ClassId::Knight, &ready(6), 0, golem.clone(), &[early]).action, Action::Dodge);
    let wide = windup(2, GOLEM_SMASH, 0.0, 2.5, (0.0, 1.0), REACTION);
    assert_ne!(react(ClassId::Knight, &ready(6), 0, golem.clone(), &[wide]).action, Action::Dodge);
    let slash = SkillRef::Monster { kind: MonsterKind::SkeletonMinion, special: false };
    let light = windup(2, slash, 0.0, 2.0, (0.0, -1.0), REACTION);
    assert_ne!(react(ClassId::Knight, &ready(6), 0, at(2, 0.0, 2.0), &[light]).action, Action::Dodge);
}

#[test]
fn nor_without_a_roll_to_spend() {
    let golem = at(2, 0.0, 2.5);
    let smash = windup(2, GOLEM_SMASH, 0.0, 2.5, (0.0, -1.0), REACTION);
    let mut cooling = ready(6);
    cooling.cooldowns[4] = 0.5;
    assert_ne!(react(ClassId::Knight, &cooling, 0, golem.clone(), &[smash]).action, Action::Dodge);
    let mut spent = ready(6);
    spent.resource = 10.0;
    assert_ne!(react(ClassId::Knight, &spent, 0, golem.clone(), &[smash]).action, Action::Dodge);
    assert_ne!(react(ClassId::Knight, &ready(6), FLAG_ROOTED, golem.clone(), &[smash]).action, Action::Dodge);
    let me = at(1, 0.0, 0.0);
    let steady = View { class: ClassId::Knight, me: &me, you: &ready(6), health: 1.0, foe: Some(&golem), allies: &[], threats: &[smash], dodges: false };
    assert_ne!(decide(&steady).action, Action::Dodge);
}

#[test]
fn a_charge_is_rolled_out_of_sideways() {
    let leap = windup(2, LEAP_CHOP, 0.0, 8.0, (0.0, -1.0), REACTION);
    let input = react(ClassId::Mage, &ready(6), 0, at(2, 0.0, 8.0), &[leap]);
    // The mage stands on the line itself, so either side will do.
    assert_eq!(input.action, Action::Dodge);
    assert!(input.move_x.abs() > 0.9, "aside: ({}, {})", input.move_x, input.move_z);
}

#[test]
fn a_knight_turns_its_block_to_a_shot_being_wound_up_at_it() {
    let shoot = SkillRef::Class { class: ClassId::Ranger, slot: 0 };
    let ranger = at(2, 0.0, 12.0);
    let aimed = windup(2, shoot, 0.0, 12.0, (0.0, -1.0), REACTION);
    let input = react(ClassId::Knight, &ready(6), 0, ranger.clone(), &[aimed]);
    assert_eq!(input.action, Action::Skill3);
    assert!(input.aim_z > 0.9, "toward the shooter");

    let elsewhere = windup(2, shoot, 0.0, 12.0, (1.0, 0.0), REACTION);
    assert_ne!(react(ClassId::Knight, &ready(6), 0, ranger.clone(), &[elsewhere]).action, Action::Skill3);
    assert_ne!(react(ClassId::Knight, &ready(3), 0, ranger.clone(), &[aimed]).action, Action::Skill3, "no Block before 6");
    assert_ne!(react(ClassId::Mage, &ready(6), 0, ranger, &[aimed]).action, Action::Skill3, "a mage has no Block");
}

#[test]
fn nobody_shoots_into_a_raised_shields_front() {
    let mut knight = flagged(at(2, 0.0, 10.0), FLAG_BLOCKING);
    knight.facing = PI; // looking along -Z, at the mage
    assert_eq!(react(ClassId::Mage, &ready(6), 0, knight.clone(), &[]).action, Action::None);
    knight.facing = 0.0; // its back to the mage
    assert_eq!(react(ClassId::Mage, &ready(6), 0, knight, &[]).action, Action::Skill1, "Fireball into its back");
}

#[test]
fn a_rooted_fighter_does_not_try_to_charge() {
    let foe = at(2, 0.0, 4.0);
    assert_eq!(react(ClassId::Knight, &ready(1), 0, foe.clone(), &[]).action, Action::Skill1);
    assert_eq!(react(ClassId::Knight, &ready(1), FLAG_ROOTED, foe, &[]).action, Action::None);
}

#[test]
fn a_steady_fighter_is_the_same_fighter_that_never_rolls() {
    let typical = Contender::typical(ClassId::Rogue, 6);
    assert!(typical.dodges);
    assert_eq!(typical.steady(), Contender { dodges: false, ..typical });
}
```

Also add `use std::f32::consts::PI;` at the top of the file. In `a_spread_party_of_fighters_beats_a_boss_its_members_cannot`, it is about spreading out, not rolling: use `let knight = Contender::typical(ClassId::Knight, 24).steady();`.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fightworld-game --test balance`
Expected: FAIL to compile (`View` has no `threats` or `dodges`; `Contender` has no `dodges` or `steady`).

- [ ] **Step 3: The fighter's choices**

`crates/game/src/balance/bot.rs`. Imports:

```rust
use fightworld_protocol::{Action, ClassId, DeployableKind, EntityState, FLAG_BLOCKING, FLAG_ROOTED, SelfState};

use super::threats::{REACTION, Windup};
use crate::combat::defs::{BLOCK_FRONT_HALF_ANGLE, DODGE, Effect, SKILL_UNLOCK_LEVELS, SLOT_DODGE, TURRET_RANGE, kit};
use crate::combat::geometry::in_arc;
use crate::combat::status::StatusKind;
use crate::map::PLAYER_RADIUS;
use crate::world::MoveInput;
```

`View` gains, after `allies`:

```rust
    /// Moves its foes have begun and that have yet to land.
    pub threats: &'a [Windup],
    /// Whether it rolls out of telegraphed heavy moves.
    pub dodges: bool,
```

Add `const SKILLS: [Action; 3] = [Action::Skill1, Action::Skill2, Action::Skill3];` after `ALLY_SPACING`.

`decide`'s doc comment becomes:

```rust
/// One tick of a fair, attentive player: close to (or back off to) its preferred range, face the
/// foe, and use the last-unlocked ready skill that fits the moment, else the basic attack. A heavy
/// move it has seen coming for `REACTION` seconds and that would catch it, it rolls clear of when
/// its roll is ready; a shot being wound up at it, it turns its Block to; it shoots nothing into a
/// raised shield's front, and tries no dash or blink while rooted. It never drinks. In a party it
/// also keeps clear of its allies and holds back any attack that would hit one.
```

In `decide`, replace everything from `let kit = kit(view.class);` to the end of the function with:

```rust
    let kit = kit(view.class);
    let rooted = view.me.flags & FLAG_ROOTED != 0;
    // A telegraphed heavy move about to catch it: roll clear, if the roll is ready.
    if view.dodges
        && !rooted
        && view.you.cooldowns[SLOT_DODGE] <= 0.0
        && view.you.resource >= DODGE.cost
        && let Some(threat) = view.threats.iter().find(|t| dodgeable(t, view.me))
    {
        let (escape_x, escape_z) = threat.escape(view.me.x, view.me.z);
        return MoveInput { seq: 0, move_x: escape_x, move_z: escape_z, aim_x: to_x, aim_z: to_z, action: Action::Dodge };
    }
    let ready = |i: usize| {
        view.you.level >= SKILL_UNLOCK_LEVELS[i]
            && view.you.cooldowns[i + 1] <= 0.0
            && view.you.resource >= kit.skills[i].cost
    };
    // A shot being wound up at it: a fighter with a Block turns it to the shooter.
    let block = (0..3).find(|&i| matches!(kit.skills[i].effect, Effect::SelfStatus { kind: StatusKind::Block, .. }));
    if let Some(i) = block.filter(|&i| ready(i))
        && let Some(shooter) =
            view.threats.iter().find(|t| t.shoots && t.age >= REACTION && t.aims_at(view.me.x, view.me.z))
    {
        let (sx, sz) = (shooter.x - view.me.x, shooter.z - view.me.z);
        let d = sx.hypot(sz).max(1e-3);
        return MoveInput { seq: 0, move_x, move_z, aim_x: sx / d, aim_z: sz / d, action: SKILLS[i] };
    }
    // Shots into a raised shield's front are wasted, and a rooted fighter cannot dash or blink.
    let shielded = foe.flags & FLAG_BLOCKING != 0 && in_front_of(foe, view.me);
    let usable = |effect: &Effect| match effect {
        Effect::Shots { .. } => !shielded,
        Effect::Dash { .. } | Effect::Teleport { .. } => !rooted,
        _ => true,
    };
    let chosen = (0..3).rev().find(|&i| {
        let skill = &kit.skills[i];
        ready(i)
            && usable(&skill.effect)
            && fits(&skill.effect, distance, view.health)
            && spares_allies(&skill.effect, view.me, foe, (to_x, to_z), view.allies)
    });
    let action = match chosen {
        Some(i) => SKILLS[i],
        None if view.you.cooldowns[0] <= 0.0
            && usable(&kit.attack.effect)
            && fits(&kit.attack.effect, distance, view.health)
            && spares_allies(&kit.attack.effect, view.me, foe, (to_x, to_z), view.allies) =>
        {
            Action::Attack
        }
        None => Action::None,
    };
    // A blink is an escape: it goes away from the foe.
    let away = chosen.is_some_and(|i| matches!(kit.skills[i].effect, Effect::Teleport { .. }));
    let (aim_x, aim_z) = if away { (-to_x, -to_z) } else { (to_x, to_z) };
    MoveInput { seq: 0, move_x, move_z, aim_x, aim_z, action }
}

/// Whether `threat` is a telegraphed heavy move, seen long enough to react to, that would catch `me`.
fn dodgeable(threat: &Windup, me: &EntityState) -> bool {
    threat.heavy && threat.area.is_some() && threat.age >= REACTION && threat.covers(me.x, me.z, PLAYER_RADIUS)
}

/// Whether `me` stands inside the front a block covers, as `foe` faces.
fn in_front_of(foe: &EntityState, me: &EntityState) -> bool {
    let (dx, dz) = (me.x - foe.x, me.z - foe.z);
    let distance = dx.hypot(dz);
    distance < 1e-3 || (foe.facing.sin() * dx + foe.facing.cos() * dz) / distance >= BLOCK_FRONT_HALF_ANGLE.cos()
}
```

- [ ] **Step 4: Fights track the moves under way**

`crates/game/src/balance/fights.rs`. Imports gain `use super::threats::{Windup, Windups};`.

`Contender`:

```rust
/// A scripted player: class, level, the rarity of the class gear it wears, and whether it rolls
/// out of telegraphed heavy moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contender {
    pub class: ClassId,
    pub level: u32,
    pub gear: Rarity,
    pub dodges: bool,
}

impl Contender {
    /// Wearing what a player of `level` usually has: starter gear, rare from level 10, epic from 20;
    /// and rolling out of what it sees coming.
    pub fn typical(class: ClassId, level: u32) -> Self {
        let gear = match level {
            0..=9 => Rarity::Common,
            10..=19 => Rarity::Rare,
            _ => Rarity::Epic,
        };
        Self { class, level, gear, dodges: true }
    }

    /// The same fighter, never rolling.
    pub fn steady(self) -> Self {
        Self { dodges: false, ..self }
    }
}
```

`Side` becomes `type Side = Vec<(EntityId, Option<Contender>)>;` with the doc comment "A side of a fight: each member, and who it is if a scripted player drives it (a monster's own AI drives it otherwise)." Then:
- `duel`: `play(&mut w, vec![(first, Some(a))], vec![(second, Some(b))])`
- `hunt`: `play(&mut w, vec![(player, Some(hunter))], vec![(monster, None)])`
- `raid`: `.map(|(i, c)| (enter(&mut w, *c, 0.0, i as f32 * 2.0 - spread), Some(*c)))`

In `play`, before the loop add `let mut windups = Windups::default();`; the input loop becomes

```rust
        for side in 0..2 {
            for &(id, who) in &alive[side] {
                if let Some(who) = who {
                    let input = steer(w, id, who, &alive[side], &alive[1 - side], windups.all());
                    w.queue_input(id, input);
                }
            }
        }
        w.tick();
        let events = w.drain_events();
        windups.hear(&events, &w.states());
        let fallen: Vec<EntityId> = events
            .iter()
            .filter_map(|e| match e {
                Event::Died { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
```

`steer`:

```rust
/// A scripted player's input this tick: it fights the nearest foe it can see, keeping clear of the
/// `own` side's other members and watching the `foes`' moves under way among `windups`.
fn steer(w: &World, id: EntityId, who: Contender, own: &Side, foes: &Side, windups: &[Windup]) -> MoveInput {
```

with, before the final `decide`,

```rust
    let threats: Vec<Windup> = windups.iter().filter(|t| foes.iter().any(|(f, _)| *f == t.by)).copied().collect();
    decide(&View { class: who.class, me, you: &you, health, foe, allies: &allies, threats: &threats, dodges: who.dodges })
```

- [ ] **Step 5: Say so in `docs/balance.md`**

Replace the opening paragraph's sentences "A scripted fighter closes to its class's preferred range, faces its foe, and uses the last-unlocked ready skill that fits the moment, else its basic attack. It never dodges or drinks, so classes are compared on their kits alone." with:

"A scripted fighter closes to its class's preferred range, faces its foe, and uses the last-unlocked ready skill that fits the moment, else its basic attack. It plays attentively, as Plan 15 taught it: a heavy move with a ground telegraph that it has seen for a quarter second and that would catch it, it rolls clear of when its roll is ready (away from a swing or burst, aside from a charge); a Knight turns its Block to a shot being wound up at it; nobody shoots into a raised shield's front, and nobody rooted tries to dash. It never drinks."

- [ ] **Step 6: Run the tests**

Run: `cargo test -p fightworld-game --test balance`
Expected: PASS. Then `cargo test -p fightworld-game --lib --test combat --test monsters --test feedback`: PASS (nothing outside the harness changed). The band tests are not run here: the fighters now play differently, and Task 5 measures them.

- [ ] **Step 7: Commit**

```bash
git add crates/game/src/balance crates/game/tests/balance.rs docs/balance.md
git commit -m "Scripted fighters roll out of telegraphs, block shots and hold fire into a shield"
```

---

### Task 4: Fights count the heavy moves each side faced

**Files:**
- Modify: `crates/game/src/balance/fights.rs`, `crates/game/src/balance/survey.rs`, `crates/game/src/balance/mod.rs`
- Test: `crates/game/tests/balance.rs`

**Interfaces:**
- Consumes: `move_def` (Task 2), `Contender::steady` (Task 3).
- Produces:
  - `#[derive(Debug, Clone, Copy, Default, PartialEq)] pub struct Heavy { pub faced: u32, pub taken: f32 }` with `merge(&mut self, other: Heavy)` and `per_move(&self) -> f32` (0 when none faced).
  - `Fight` derives `Default` and gains `pub heavy: Heavy` (what the first side faced) and `pub foe_heavy: Heavy`; `flipped` swaps them.
  - `survey::telegraph_trials() -> Vec<(MonsterKind, &'static [u32])>`: each of `ELITES` with `&HUNT_LEVELS`, then each of `BOSSES` with `&RAID_LEVELS`.
  - `survey::heavy_pressure(kind: MonsterKind, levels: &[u32], dodging: bool) -> Heavy`.

- [ ] **Step 1: Write the failing tests**

Append to `crates/game/tests/balance.rs`:

```rust
use fightworld_game::balance::{HUNT_DISTANCE, Heavy, heavy_pressure, telegraph_trials};
use fightworld_game::monsters::defs::monster;

#[test]
fn heavy_tallies_add_up_and_divide() {
    let mut a = Heavy { faced: 3, taken: 20.0 };
    a.merge(Heavy { faced: 1, taken: 10.0 });
    assert_eq!(a, Heavy { faced: 4, taken: 30.0 });
    assert_eq!(a.per_move(), 7.5);
    assert_eq!(Heavy::default().per_move(), 0.0);
}

#[test]
fn a_fight_counts_the_heavy_moves_each_side_faced_and_what_they_did() {
    let knight = Contender::typical(ClassId::Knight, 6).steady();
    let fight = duel(knight, knight, 6.0);
    assert!(fight.heavy.faced > 0 && fight.foe_heavy.faced > 0, "{fight:?}");
    assert!(fight.heavy.taken + fight.foe_heavy.taken > 0.0, "{fight:?}");
    let flipped = fight.flipped();
    assert_eq!((flipped.heavy, flipped.foe_heavy), (fight.foe_heavy, fight.heavy));
}

#[test]
fn rolling_takes_the_sting_out_of_a_golems_heavy_blows() {
    let golem = 24 + monster(MonsterKind::SkeletonGolem).level_bonus;
    let knight = Contender::typical(ClassId::Knight, 24);
    let steady = hunt(knight.steady(), MonsterKind::SkeletonGolem, golem, HUNT_DISTANCE).heavy;
    let rolling = hunt(knight, MonsterKind::SkeletonGolem, golem, HUNT_DISTANCE).heavy;
    assert!(steady.faced > 0 && rolling.faced > 0, "steady {steady:?}, rolling {rolling:?}");
    assert!(rolling.per_move() < steady.per_move(), "steady {steady:?}, rolling {rolling:?}");
}

#[test]
fn heavy_pressure_sums_every_class_at_every_level() {
    let kind = MonsterKind::OrcBrute;
    let mut sum = Heavy::default();
    for class in ClassId::ALL {
        let fight = hunt(Contender::typical(class, 3).steady(), kind, 3 + monster(kind).level_bonus, HUNT_DISTANCE);
        sum.merge(fight.heavy);
    }
    assert_eq!(heavy_pressure(kind, &[3], false), sum);
    assert!(sum.faced > 0);
}

#[test]
fn every_elite_and_boss_is_tried() {
    let kinds: Vec<MonsterKind> = telegraph_trials().iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds.len(), 5);
    for kind in [MonsterKind::Necromancer, MonsterKind::OrcBrute, MonsterKind::Werewolf, MonsterKind::SkeletonGolem, MonsterKind::BlackKnight] {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
}
```

In `a_record_tallies_wins_draws_and_the_health_lost_in_wins`, each `Fight { … }` literal gains `..Fight::default()` before its closing brace.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fightworld-game --test balance`
Expected: FAIL to compile (`Heavy`, `heavy_pressure`, `telegraph_trials` unknown; `Fight` has no `heavy`).

- [ ] **Step 3: Tally heavy moves in `play`**

`crates/game/src/balance/fights.rs`. Imports: `use fightworld_protocol::{Appearance, ClassId, EntityId, EntityState, EquipSlot, Event, HIT_HEAVY, MonsterKind, Rarity};` and `use super::threats::{Windup, Windups, move_def};`.

After `Contender`'s impl:

```rust
/// The heavy moves one side's foes began, and the damage those moves did to it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Heavy {
    pub faced: u32,
    pub taken: f32,
}

impl Heavy {
    pub fn merge(&mut self, other: Heavy) {
        self.faced += other.faced;
        self.taken += other.taken;
    }

    /// Damage per heavy move faced; 0 when none was.
    pub fn per_move(&self) -> f32 {
        if self.faced == 0 { 0.0 } else { self.taken / self.faced as f32 }
    }
}
```

`Fight` derives `Default` too (`#[derive(Debug, Clone, Copy, Default, PartialEq)]`) and gains, after `foe_health_left`:

```rust
    /// The heavy moves the second side began and what they did to the first.
    pub heavy: Heavy,
    /// The heavy moves the first side began and what they did to the second.
    pub foe_heavy: Heavy,
```

`flipped` adds `heavy: self.foe_heavy, foe_heavy: self.heavy,`.

In `play`, after `let mut alive = [first, second];`:

```rust
    // Everyone who started on each side, so blows still count after their maker falls.
    let members: [Vec<EntityId>; 2] = [alive[0].iter().map(|m| m.0).collect(), alive[1].iter().map(|m| m.0).collect()];
    let mut heavy = [Heavy::default(); 2];
```

after `windups.hear(&events, &w.states());`:

```rust
        for event in &events {
            match *event {
                Event::Action { id, skill, .. } if move_def(skill).is_some_and(|d| d.heavy) => {
                    for side in 0..2 {
                        if members[1 - side].contains(&id) {
                            heavy[side].faced += 1;
                        }
                    }
                }
                Event::Damage { target, attacker: Some(by), flags, amount, .. } if flags & HIT_HEAVY != 0 => {
                    for side in 0..2 {
                        if members[side].contains(&target) && members[1 - side].contains(&by) {
                            heavy[side].taken += amount as f32;
                        }
                    }
                }
                _ => {}
            }
        }
```

and every `Fight { … }` the function returns gains `heavy: heavy[0], foe_heavy: heavy[1]`.

- [ ] **Step 4: The trials**

`crates/game/src/balance/survey.rs`. Imports: `use super::fights::{Contender, Fight, Heavy, duel, hunt, raid};`. Append:

```rust
/// The monsters whose heavy moves the "telegraphs work" target measures, with the levels each is
/// met at: the elites where they are hunted, the bosses where they are raided.
pub fn telegraph_trials() -> Vec<(MonsterKind, &'static [u32])> {
    let elites = ELITES.into_iter().map(|kind| (kind, &HUNT_LEVELS as &'static [u32]));
    let bosses = BOSSES.into_iter().map(|kind| (kind, &RAID_LEVELS as &'static [u32]));
    elites.chain(bosses).collect()
}

/// Every class hunting `kind` alone at each of `levels` (plus its level bonus), rolling or steady:
/// the heavy moves it faced and the damage they did, summed.
pub fn heavy_pressure(kind: MonsterKind, levels: &[u32], dodging: bool) -> Heavy {
    let mut total = Heavy::default();
    for class in ClassId::ALL {
        for &level in levels {
            let typical = Contender::typical(class, level);
            let hunter = if dodging { typical } else { typical.steady() };
            total.merge(hunt(hunter, kind, level + monster(kind).level_bonus, HUNT_DISTANCE).heavy);
        }
    }
    total
}
```

`crates/game/src/balance/mod.rs`: `pub use fights::{Contender, FIGHT_LIMIT, Fight, Heavy, duel, hunt, raid};` and add `heavy_pressure, telegraph_trials` to the `survey` re-export.

- [ ] **Step 5: Run the tests**

Run: `cargo test -p fightworld-game --test balance`
Expected: PASS. If `rolling_takes_the_sting_out_of_a_golems_heavy_blows` fails, trace one fight (print each tick's `Action` and `Damage` events for the knight and the golem) before changing anything: a roll that never starts usually means the threat never reached the `View` (Task 3 Step 4) or the escape points the wrong way.

- [ ] **Step 6: Commit**

```bash
git add crates/game/src/balance crates/game/tests/balance.rs
git commit -m "Count the heavy moves each side of a fight faced and the damage they did"
```

---

### Task 5: The targets in one place, and a score

**Files:**
- Create: `crates/game/src/balance/targets.rs`
- Modify: `crates/game/src/balance/mod.rs`, `crates/game/tests/balance_bands.rs`, `crates/game/examples/balance.rs`

**Interfaces:**
- Consumes: everything in `balance` so far.
- Produces (`fightworld_game::balance::targets`):
  - `pub struct Miss { pub what: String, pub by: f32 }` (also re-exported as `balance::Miss`), `pub const MELEE: [ClassId; 3]`.
  - `pub fn duel_shares(grids: &[DuelGrid]) -> Vec<Miss>`, `hard_counters(grids)`, `duel_lengths(grids)`, `commons()`, `elites()`, `bosses()`, `telegraphs()`, `levelling()`, `gold()`, and `all(grids) -> Vec<(&'static str, Vec<Miss>)>`.
  - `cargo run --release -p fightworld-game --example balance -- --score` prints each target's misses and a last line `total <points>`.

- [ ] **Step 1: Write the failing band tests**

Replace `crates/game/tests/balance_bands.rs` with:

```rust
//! The balance targets of `docs/balance.md`, measured by `fightworld_game::balance::targets`. When
//! one fails, the measured tables are one command away:
//! cargo run --release -p fightworld-game --example balance > docs/balance-report.md
//! and what misses each target, and by how much:
//! cargo run --release -p fightworld-game --example balance -- --score

use std::sync::OnceLock;

use fightworld_game::balance::{DUEL_LEVELS, DuelGrid, Miss, targets};

/// The duels take a while, so every test shares one run of them.
fn grids() -> &'static [DuelGrid] {
    static GRIDS: OnceLock<Vec<DuelGrid>> = OnceLock::new();
    GRIDS.get_or_init(|| DUEL_LEVELS.into_iter().map(DuelGrid::run).collect())
}

fn report(misses: Vec<Miss>, target: &str) {
    let lines: Vec<String> = misses.into_iter().map(|m| m.what).collect();
    assert!(lines.is_empty(), "{target}:\n  {}", lines.join("\n  "));
}

#[test]
fn every_class_wins_between_a_third_and_two_thirds_of_its_duels() {
    report(targets::duel_shares(grids()), "duel win shares outside 30-70%");
}

#[test]
fn no_class_is_a_hard_counter_to_another() {
    report(targets::hard_counters(grids()), "match-ups one class never wins");
}

#[test]
fn duels_take_long_enough_to_react_to_and_rarely_run_out_of_time() {
    report(targets::duel_lengths(grids()), "duel lengths outside 6-30 s or over 10% draws");
}

#[test]
fn every_class_beats_equal_level_commons_without_much_trouble() {
    report(targets::commons(), "commons: want wins >= 90%, 1-10 s, health lost <= 50%");
}

#[test]
fn elites_are_a_real_fight_but_a_fair_one() {
    report(targets::elites(), "elites: want wins >= 50%, and health lost >= 20% for melee classes");
}

#[test]
fn bosses_need_a_party() {
    report(targets::bosses(), "bosses: want no melee class winning alone and at least 5/7 in a party of 3");
}

#[test]
fn telegraphs_give_time_to_roll_out_of_heavy_moves() {
    report(targets::telegraphs(), "telegraphs: want rolling to cut each elite's and boss's heavy damage by 25%");
}

#[test]
fn levelling_gets_going_in_an_evening_and_the_cap_takes_many() {
    report(targets::levelling(), "levelling pace");
}

#[test]
fn gold_buys_potions_quickly_and_better_gear_slowly() {
    report(targets::gold(), "gold");
}
```

Run: `cargo test -p fightworld-game --test balance_bands`
Expected: FAIL to compile (`targets`, `Miss` unknown).

- [ ] **Step 2: Write `targets.rs`**

`crates/game/src/balance/targets.rs`:

```rust
//! The balance targets of `docs/balance.md`, measured. Each lists what misses it and by how much,
//! so the band tests (`tests/balance_bands.rs`) and the tuning score (`examples/balance.rs --
//! --score`) read the same numbers.

use fightworld_protocol::{ClassId, EquipSlot, Rarity};

use super::pace::{kills_to_afford, minutes_to_reach};
use super::survey::{
    BOSSES, COMMONS, DuelGrid, ELITES, HUNT_LEVELS, PARTY_SIZE, RAID_LEVELS, Record, common_kill_seconds,
    heavy_pressure, hunts, raids, telegraph_trials,
};
use crate::items::defs::{find, gear, item};
use crate::monsters::defs::monster;
use crate::progress::LEVEL_CAP;

/// Ranged classes may beat a slower monster by kiting it; a melee class may not.
pub const MELEE: [ClassId; 3] = [ClassId::Knight, ClassId::Barbarian, ClassId::Rogue];

/// One way a target is missed.
#[derive(Debug, Clone, PartialEq)]
pub struct Miss {
    pub what: String,
    /// How far outside its band, in points: percentage points for a share; for a time, a count of
    /// kills or a ratio, its distance from the band's nearer edge as a percent of that edge.
    pub by: f32,
}

/// Percentage points `share` lies outside `low..=high`; 0 inside.
fn points(share: f32, low: f32, high: f32) -> f32 {
    ((low - share).max(0.0) + (share - high).max(0.0)) * 100.0
}

/// How far `value` lies outside `low..=high`, as a percent of the nearer edge; 0 inside.
fn relative(value: f32, low: f32, high: f32) -> f32 {
    if value < low {
        (low - value) / low * 100.0
    } else if value > high {
        (value - high) / high * 100.0
    } else {
        0.0
    }
}

/// Adds a miss of `by` points, described by `what`, unless `by` is 0.
fn note(misses: &mut Vec<Miss>, by: f32, what: impl FnOnce() -> String) {
    if by > 0.0 {
        misses.push(Miss { what: what(), by });
    }
}

/// Every class wins 30-70% of its duels at every duel level.
pub fn duel_shares(grids: &[DuelGrid]) -> Vec<Miss> {
    let mut misses = Vec::new();
    for grid in grids {
        for (a, class) in ClassId::ALL.iter().enumerate() {
            let share = grid.overall(a).win_share();
            note(&mut misses, points(share, 0.3, 0.7), || {
                format!("{} at level {}: {:.0}%", class.name(), grid.level, share * 100.0)
            });
        }
    }
    misses
}

/// No hard counters: every class wins at least one duel against every other, at every duel level.
pub fn hard_counters(grids: &[DuelGrid]) -> Vec<Miss> {
    let mut misses = Vec::new();
    for grid in grids {
        for (a, class) in ClassId::ALL.iter().enumerate() {
            for (b, foe) in ClassId::ALL.iter().enumerate() {
                let record = &grid.cells[a][b];
                if a != b && record.wins == 0 {
                    // One win more is one fight's share.
                    let by = 100.0 / record.fights().max(1) as f32;
                    note(&mut misses, by, || {
                        format!("{} never beats {} at level {}", class.name(), foe.name(), grid.level)
                    });
                }
            }
        }
    }
    misses
}

/// Duels last 6-30 s at the median, and at most a tenth run out of time.
pub fn duel_lengths(grids: &[DuelGrid]) -> Vec<Miss> {
    let mut misses = Vec::new();
    for grid in grids {
        let mut all = Record::default();
        for a in 0..ClassId::ALL.len() {
            all.merge(&grid.overall(a));
        }
        let median = all.median_seconds();
        note(&mut misses, relative(median, 6.0, 30.0), || format!("level {}: median duel {median:.1} s", grid.level));
        let draws = all.draw_share();
        note(&mut misses, points(draws, 0.0, 0.1), || format!("level {}: {:.0}% draws", grid.level, draws * 100.0));
    }
    misses
}

/// Equal-level commons: every class wins at least 90%, in 1-10 s, losing at most half its health.
pub fn commons() -> Vec<Miss> {
    let mut misses = Vec::new();
    for class in ClassId::ALL {
        for level in HUNT_LEVELS {
            let r = hunts(class, &COMMONS, level);
            let (wins, seconds, lost) = (r.win_share(), r.median_seconds(), r.median_lost());
            let by = points(wins, 0.9, 1.0) + relative(seconds, 1.0, 10.0) + points(lost, 0.0, 0.5);
            note(&mut misses, by, || {
                format!(
                    "{} at level {level}: wins {:.0}%, {seconds:.1} s, loses {:.0}%",
                    class.name(),
                    wins * 100.0,
                    lost * 100.0
                )
            });
        }
    }
    misses
}

/// Equal-level elites: every class wins at least half; a melee class loses at least 20% health.
pub fn elites() -> Vec<Miss> {
    let mut misses = Vec::new();
    for class in ClassId::ALL {
        for level in HUNT_LEVELS {
            let r = hunts(class, &ELITES, level);
            let too_easy = if MELEE.contains(&class) { points(r.median_lost(), 0.2, 1.0) } else { 0.0 };
            note(&mut misses, points(r.win_share(), 0.5, 1.0) + too_easy, || {
                format!(
                    "{} at level {level}: wins {:.0}%, loses {:.0}%",
                    class.name(),
                    r.win_share() * 100.0,
                    r.median_lost() * 100.0
                )
            });
        }
    }
    misses
}

/// Bosses: no melee class wins alone, and at least 5 of 7 classes win in a party of 3.
pub fn bosses() -> Vec<Miss> {
    let class_share = 100.0 / ClassId::ALL.len() as f32;
    let mut misses = Vec::new();
    for kind in BOSSES {
        let name = monster(kind).name;
        for level in RAID_LEVELS {
            for class in MELEE {
                if raids(class, kind, level, 1).won == Some(true) {
                    note(&mut misses, class_share, || format!("{name} at level {level}: a {} wins alone", class.name()));
                }
            }
            let party =
                ClassId::ALL.iter().filter(|&&class| raids(class, kind, level, PARTY_SIZE).won == Some(true)).count();
            let short = 5usize.saturating_sub(party) as f32 * class_share;
            note(&mut misses, short, || format!("{name} at level {level}: {party}/7 classes win in a party"));
        }
    }
    misses
}

/// Telegraphs work: against each elite and boss, rolling cuts the damage per heavy move by 25%.
pub fn telegraphs() -> Vec<Miss> {
    let mut misses = Vec::new();
    for (kind, levels) in telegraph_trials() {
        let name = monster(kind).name;
        let steady = heavy_pressure(kind, levels, false).per_move();
        let rolling = heavy_pressure(kind, levels, true).per_move();
        if steady <= 0.0 {
            note(&mut misses, 25.0, || format!("{name}: its heavy moves never land, so rolling cannot be measured"));
            continue;
        }
        let cut = 1.0 - rolling / steady;
        note(&mut misses, points(cut, 0.25, 1.0), || {
            format!("{name}: rolling cuts its heavy damage by {:.0}% ({steady:.1} to {rolling:.1} a move)", cut * 100.0)
        });
    }
    misses
}

/// Levelling on equal-level commons: level 6 in 15-45 min, 15 in 1.5-5 h, 30 in 5-20 h.
pub fn levelling() -> Vec<Miss> {
    let seconds: Vec<f32> = (1..LEVEL_CAP).map(common_kill_seconds).collect();
    let hours = |level: u32| minutes_to_reach(level, |l| seconds[(l - 1) as usize]) / 60.0;
    let mut misses = Vec::new();
    for (level, low, high) in [(6, 0.25, 0.75), (15, 1.5, 5.0), (30, 5.0, 20.0)] {
        let h = hours(level);
        note(&mut misses, relative(h, low, high), || format!("level {level} takes {h:.2} h, want {low}-{high} h"));
    }
    misses
}

/// Gold from equal-level commons: a Health Potion within 5 level-3 kills, a rare class weapon in
/// 10-40 level-10 kills, and an epic one worth at least twice a rare one.
pub fn gold() -> Vec<Miss> {
    let price = |id: Option<u16>| id.and_then(item).and_then(|d| d.price()).expect("the innkeeper sells it");
    let mut misses = Vec::new();
    let potion = kills_to_afford(price(find("health_potion")), 3);
    note(&mut misses, relative(potion, 0.0, 5.0), || {
        format!("a Health Potion costs {potion:.1} level-3 kills, want at most 5")
    });
    let rare_weapon = gear(ClassId::Knight, EquipSlot::Weapon, Rarity::Rare);
    let rare = kills_to_afford(price(rare_weapon), 10);
    note(&mut misses, relative(rare, 10.0, 40.0), || format!("a rare weapon costs {rare:.1} level-10 kills, want 10-40"));
    // The innkeeper does not sell epics, so compare what they are worth.
    let value = |id: Option<u16>| id.and_then(item).expect("an item").value;
    let (rare_value, epic_value) = (value(rare_weapon), value(gear(ClassId::Knight, EquipSlot::Weapon, Rarity::Epic)));
    note(&mut misses, relative(epic_value as f32 / rare_value as f32, 2.0, f32::INFINITY), || {
        format!("an epic weapon is worth {epic_value}, a rare one {rare_value}; want at least twice")
    });
    misses
}

/// Every target by name, with what misses it.
pub fn all(grids: &[DuelGrid]) -> Vec<(&'static str, Vec<Miss>)> {
    vec![
        ("duel win shares", duel_shares(grids)),
        ("hard counters", hard_counters(grids)),
        ("duel lengths", duel_lengths(grids)),
        ("commons", commons()),
        ("elites", elites()),
        ("bosses", bosses()),
        ("telegraphs", telegraphs()),
        ("levelling", levelling()),
        ("gold", gold()),
    ]
}

#[cfg(test)]
mod tests {
    use super::{points, relative};

    #[test]
    fn a_share_misses_by_percentage_points() {
        assert_eq!(points(0.5, 0.3, 0.7), 0.0);
        assert!((points(0.25, 0.3, 0.7) - 5.0).abs() < 1e-4);
        assert!((points(0.8, 0.3, 0.7) - 10.0).abs() < 1e-4);
    }

    #[test]
    fn a_time_misses_by_a_percent_of_the_nearer_edge() {
        assert_eq!(relative(8.0, 6.0, 30.0), 0.0);
        assert!((relative(4.5, 6.0, 30.0) - 25.0).abs() < 1e-4);
        assert!((relative(45.0, 6.0, 30.0) - 50.0).abs() < 1e-4);
        assert_eq!(relative(3.0, 2.0, f32::INFINITY), 0.0);
    }
}
```

`crates/game/src/balance/mod.rs`: add `pub mod targets;` after `mod survey;` and `pub use targets::Miss;`. Update the module doc's last sentence to: "Targets and the history of changes: `docs/balance.md`; the targets as code: `targets`."

- [ ] **Step 3: `--score`**

`crates/game/examples/balance.rs`. The doc comment gains a line:

```rust
//! cargo run --release -p fightworld-game --example balance -- --score   (what misses each target)
```

Imports: add `targets` to the `fightworld_game::balance` list. `main` starts with:

```rust
    if std::env::args().any(|arg| arg == "--score") {
        print_score();
        return;
    }
```

and add:

```rust
/// What misses each target and by how much, then the total the tuning sweep makes smaller.
fn print_score() {
    let grids: Vec<DuelGrid> = DUEL_LEVELS.into_iter().map(DuelGrid::run).collect();
    let mut total = 0.0;
    for (name, misses) in targets::all(&grids) {
        let points: f32 = misses.iter().map(|m| m.by).sum();
        total += points;
        println!("{name}: {} missed, {points:.1} points", misses.len());
        for miss in &misses {
            println!("  {} ({:.1})", miss.what, miss.by);
        }
    }
    println!("total {total:.1}");
}
```

- [ ] **Step 4: Run the band tests and see where the fighters stand**

Run: `cargo test --release -p fightworld-game --lib balance::targets && cargo test --release -p fightworld-game --test balance_bands`
Expected: the two unit tests pass. Some bands fail: the fighters now roll and block, and the two new targets are new. Note which.

- [ ] **Step 5: Hold the failing bands for the tuning**

For each band test that failed in Step 4, add above its `fn`:

```rust
#[ignore = "out of band until Plan 15's tuning (docs/balance.md)"]
```

Run: `cargo test --release -p fightworld-game --test balance_bands`
Expected: PASS, with the failing ones ignored.

- [ ] **Step 6: The score is the same every time**

```bash
cargo run --release -q -p fightworld-game --example balance -- --score > "$TMPDIR/score-a.txt"
cargo run --release -q -p fightworld-game --example balance -- --score > "$TMPDIR/score-b.txt"
diff "$TMPDIR/score-a.txt" "$TMPDIR/score-b.txt" && tail -1 "$TMPDIR/score-a.txt"
```

(Use the session's scratchpad directory for `$TMPDIR`.)
Expected: no differences; the last line is `total <points>`. If the two differ, something in the simulation depends on more than its inputs (a `HashMap` iteration order, the clock): find it before going on, since the sweep cannot work on a score that wobbles.

- [ ] **Step 7: Commit**

```bash
git add crates/game/src/balance crates/game/tests/balance_bands.rs crates/game/examples/balance.rs
git commit -m "Measure every balance target in the library, add no-hard-counters and telegraphs, and score the misses"
```

---

### Task 6: The report shows the telegraphs; the baseline

**Files:**
- Modify: `crates/game/examples/balance.rs`, `docs/balance.md`
- Regenerate: `docs/balance-report.md`

**Interfaces:**
- Consumes: `heavy_pressure`, `telegraph_trials` (Task 4), `--score` (Task 5).
- Produces: a "Telegraphs" section in the report; the Plan 15 baseline in `docs/balance.md`.

- [ ] **Step 1: The Telegraphs table**

`crates/game/examples/balance.rs`: imports add `heavy_pressure, telegraph_trials` to the `balance` list. In `print_duels`, the explanatory line becomes:

```rust
    println!(
        "Wins out of {} against each class: {} starts, each side on the left once. Typical gear for the level. \
         The fighters roll out of telegraphed heavy moves, and Knights block shots.\n",
        2 * STARTS.len(),
        STARTS.len()
    );
```

Add, and call it from `main` between `print_bosses();` and `print_pace();`:

```rust
fn print_telegraphs() {
    println!("## Telegraphs\n");
    println!(
        "Every class hunting each elite (at levels {HUNT_LEVELS:?}) and boss (at {RAID_LEVELS:?}) alone, plus the \
         monster's own bonus: the heavy moves it faced and the damage each did, steady and rolling.\n"
    );
    println!("| Monster | Heavy moves, steady | Damage a move | Heavy moves, rolling | Damage a move | Cut |");
    println!("|---|---|---|---|---|---|");
    for (kind, levels) in telegraph_trials() {
        let (steady, rolling) = (heavy_pressure(kind, levels, false), heavy_pressure(kind, levels, true));
        let cut = if steady.per_move() > 0.0 {
            pct(1.0 - rolling.per_move() / steady.per_move())
        } else {
            "–".to_string()
        };
        println!(
            "| {} | {} | {:.1} | {} | {:.1} | {cut} |",
            monster(kind).name,
            steady.faced,
            steady.per_move(),
            rolling.faced,
            rolling.per_move()
        );
    }
    println!();
}
```

- [ ] **Step 2: Regenerate the report and the score**

```bash
cargo run --release -q -p fightworld-game --example balance > docs/balance-report.md
cargo run --release -q -p fightworld-game --example balance -- --score
```

Read both.

- [ ] **Step 3: The targets and the baseline in `docs/balance.md`**

Add the measuring command for the score under the two existing bullets at the top:

```markdown
- What misses each target, and by how much: `cargo run --release -p fightworld-game --example balance -- --score`.
```

In the Targets table, after the duel length row:

```markdown
| No hard counters: duels between each pair of classes at levels 6, 15 and 25 | every class wins at least 1 of its 6 duels against every other |
```

and after the bosses row:

```markdown
| Telegraphs: every class hunting each elite (levels 3, 12, 24) and boss (12, 24) alone | rolling cuts the damage each heavy move does by at least 25% |
```

Before "## Known limits", add a section, written from the measured report and score (each bullet marked in or out with its numbers, as the earlier sections are):

```markdown
## Plan 15: fighters that roll and block

Plan 15 taught the scripted fighters to roll out of telegraphed heavy moves, block shots and hold fire into a shield (see the top of this page), and added the hard-counter and telegraph targets. Measured before any tuning (score <total> points):

- **Duel win shares:** … (each class's three shares; in or out)
- **Hard counters:** … (how many 0-of-6 match-ups at each level, and which)
- **Duel length and draws:** …
- **Commons:** …
- **Elites:** …
- **Bosses:** …
- **Telegraphs:** … (the cut for each of the five monsters)
- **Levelling and gold:** …
```

Replace each `…` and `<total>` with what the report and score show; delete no target.

- [ ] **Step 4: Commit**

```bash
git add crates/game/examples/balance.rs docs/balance.md docs/balance-report.md
git commit -m "Report how much rolling cuts each elite's and boss's heavy damage, and record the Plan 15 baseline"
```

---

### Task 7: The sweep

**Files:**
- Create: `tools/balance/sweep.mjs`, `tools/balance/sweep.test.mjs`, `tools/balance/knobs.json`

**Interfaces:**
- Consumes: `--score` (Task 5).
- Produces: `node tools/balance/sweep.mjs <knobs.json> [--only "A,B"] [--factors 0.75,0.88,1.12,1.25] [--check]`; exports `pattern`, `locate`, `withValue`, `scaled`, `allowed`, `lineOf` for the tests.

- [ ] **Step 1: Write the failing tests**

`tools/balance/sweep.test.mjs`:

```js
import assert from "node:assert/strict";
import { test } from "node:test";

import { allowed, lineOf, locate, scaled, withValue } from "./sweep.mjs";

const SOURCE = `static KNIGHT: ClassKit = ClassKit {
    max_hp: 195.0,
    attack: skill("Slash", 0.0, 0.7, 0.25, 0.45, 0.4, Anim::Slash, arc(3.0, 0.96, 14.0)).hits(25.0, 0.0),
    skills: [
        skill(
            "Whirlwind",
            35.0,
            9.0,
`;

test("a knob finds its number after its anchor", () => {
  assert.equal(locate(SOURCE, { name: "hp", after: "static KNIGHT", find: "max_hp: #" }).value, 195);
  assert.equal(locate(SOURCE, { name: "damage", after: 'skill("Slash"', find: "arc(~, ~, #)" }).value, 14);
  assert.equal(locate(SOURCE, { name: "cooldown", after: '"Whirlwind"', find: '"Whirlwind", ~, #' }).value, 9);
});

test("the number found is the marked one, even when an equal one comes first", () => {
  const text = "arc(14.0, 0.5, 14.0)";
  const at = locate(text, { name: "x", find: "arc(~, ~, #)" });
  assert.equal(at.offset, 15);
  assert.equal(text.slice(at.offset, at.offset + at.length), "14.0");
});

test("a knob that matches nothing names itself", () => {
  assert.throws(() => locate(SOURCE, { name: "Ghost", after: "static GHOST", find: "max_hp: #" }), /Ghost/);
  assert.throws(() => locate(SOURCE, { name: "Ghost", find: "speed: #" }), /Ghost/);
});

test("scaling rounds to two places and keeps a float literal", () => {
  assert.equal(scaled(70, 1.12), "78.4");
  assert.equal(scaled(3, 1.25), "3.75");
  assert.equal(scaled(8, 1.25), "10.0");
  assert.equal(scaled(0.7, 0.88), "0.62");
});

test("a candidate rewrites only the knob's number", () => {
  const at = locate(SOURCE, { name: "hp", after: "static KNIGHT", find: "max_hp: #" });
  const next = withValue(SOURCE, at, "243.75");
  assert.match(next, /max_hp: 243\.75,/);
  assert.equal(withValue(next, { ...at, length: "243.75".length }, "195.0"), SOURCE);
  assert.equal(lineOf(SOURCE, at.offset), 2);
});

test("bounds keep a number inside the spec's range", () => {
  assert.ok(allowed({ min: 60, max: 100 }, 90));
  assert.ok(!allowed({ min: 60, max: 100 }, 112));
  assert.ok(!allowed({ min: 60, max: 100 }, 52.5));
  assert.ok(allowed({}, 1000));
});
```

Run: `node --test tools/balance/sweep.test.mjs`
Expected: FAIL (`sweep.mjs` does not exist).

- [ ] **Step 2: Write `sweep.mjs`**

`tools/balance/sweep.mjs`:

```js
// Tries each balance knob a little up and down and ranks the results by the balance score.
//
//   node tools/balance/sweep.mjs tools/balance/knobs.json [--only "Knight max_hp,Slash damage"]
//        [--factors 0.75,0.88,1.12,1.25] [--check]
//
// A knob names one number in a source file. `after` is text to find first (optional); `find` is
// the text around the number, in which `#` stands for the number itself, `~` for any other number,
// a space for any run of whitespace and `…` for anything at all. `min` and `max` bound the values
// tried. Each candidate is written into the file, scored with
// `cargo run --release -p fightworld-game --example balance -- --score`, and the file put back.
// `--check` only prints where every knob's number is.

import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

/** The regular expression a knob's `find` stands for; group 1 is the number. */
export function pattern(find) {
  let source = "";
  for (const ch of find) {
    if (ch === "#") source += "([0-9]+(?:\\.[0-9]+)?)";
    else if (ch === "~") source += "[0-9]+(?:\\.[0-9]+)?";
    else if (ch === " ") source += "\\s*";
    else if (ch === "…") source += "[\\s\\S]*?";
    else source += ch.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  }
  return new RegExp(source, "d");
}

/** Where a knob's number sits in `text`: its offset, its length and its value. */
export function locate(text, knob) {
  const start = knob.after === undefined ? 0 : text.indexOf(knob.after);
  if (start < 0) throw new Error(`${knob.name}: "${knob.after}" is not in the file`);
  const match = pattern(knob.find).exec(text.slice(start));
  if (!match) throw new Error(`${knob.name}: "${knob.find}" is not after "${knob.after ?? "the start"}"`);
  const [from, to] = match.indices[1];
  return { offset: start + from, length: to - from, value: Number(match[1]) };
}

/** `text` with the number at `at` replaced by `value`. */
export function withValue(text, at, value) {
  return text.slice(0, at.offset) + value + text.slice(at.offset + at.length);
}

/** `value` times `factor`, to two decimal places, written as a Rust float literal. */
export function scaled(value, factor) {
  const next = Math.round(value * factor * 100) / 100;
  return Number.isInteger(next) ? next.toFixed(1) : String(next);
}

/** Whether a knob may take `value`. */
export function allowed(knob, value) {
  return (knob.min === undefined || value >= knob.min) && (knob.max === undefined || value <= knob.max);
}

/** The 1-based line of `offset` in `text`. */
export function lineOf(text, offset) {
  return text.slice(0, offset).split("\n").length;
}

function score() {
  const out = execFileSync(
    "cargo",
    ["run", "--release", "-q", "-p", "fightworld-game", "--example", "balance", "--", "--score"],
    { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] },
  );
  const total = /^total (-?[0-9.]+)$/m.exec(out);
  if (!total) throw new Error(`the score printed no total:\n${out}`);
  return Number(total[1]);
}

function option(args, name) {
  const i = args.indexOf(name);
  return i < 0 ? undefined : args[i + 1];
}

function main() {
  // Ctrl-C waits for the candidate being scored, so its file is put back before the tool stops.
  process.on("SIGINT", () => process.exit(130));
  const args = process.argv.slice(2);
  const knobs = JSON.parse(readFileSync(args[0], "utf8"));
  const only = option(args, "--only")?.split(",").map((name) => name.trim());
  const unknown = (only ?? []).filter((name) => !knobs.some((k) => k.name === name));
  if (unknown.length > 0) throw new Error(`no such knobs: ${unknown.join(", ")}`);
  const chosen = only ? knobs.filter((k) => only.includes(k.name)) : knobs;
  const factors = (option(args, "--factors") ?? "0.75,0.88,1.12,1.25").split(",").map(Number);
  if (args.includes("--check")) {
    for (const knob of chosen) {
      const text = readFileSync(knob.file, "utf8");
      const at = locate(text, knob);
      console.log(`${knob.name}: ${at.value} (${knob.file}:${lineOf(text, at.offset)})`);
    }
    return;
  }
  const base = score();
  console.log(`baseline ${base.toFixed(1)}`);
  const results = [];
  for (const knob of chosen) {
    const original = readFileSync(knob.file, "utf8");
    const at = locate(original, knob);
    for (const factor of factors) {
      const value = scaled(at.value, factor);
      if (Number(value) === at.value || !allowed(knob, Number(value))) continue;
      writeFileSync(knob.file, withValue(original, at, value));
      try {
        const total = score();
        results.push({ name: knob.name, from: at.value, to: value, total, where: `${knob.file}:${lineOf(original, at.offset)}` });
        console.log(`${knob.name} ${at.value} -> ${value}: ${total.toFixed(1)}`);
      } finally {
        writeFileSync(knob.file, original);
      }
    }
  }
  results.sort((a, b) => a.total - b.total);
  console.log(`\nbest first, against the baseline ${base.toFixed(1)}:`);
  for (const r of results.slice(0, 20)) {
    console.log(`${(r.total - base).toFixed(1).padStart(7)}  ${r.name}: ${r.from} -> ${r.to}  (${r.where})`);
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
```

Run: `node --test tools/balance/sweep.test.mjs`
Expected: PASS.

- [ ] **Step 3: The knob list**

`tools/balance/knobs.json`: the numbers the sweep may move. Every class's health, attack and skill damage and cooldown; heavy moves' poise (60–100) and push (1.5–4); the dodge's cost and cooldown; the elites' and bosses' health, damage and heavy wind-ups. Nothing the spec fixes is listed.

```json
[
  { "name": "Knight max_hp", "file": "crates/game/src/combat/defs.rs", "after": "static KNIGHT", "find": "max_hp: #" },
  { "name": "Slash damage", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Slash\"", "find": "arc(~, ~, #)" },
  { "name": "Slash cooldown", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Slash\"", "find": "\"Slash\", ~, #" },
  { "name": "Shield Bash damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Shield Bash\"", "find": "damage: #" },
  { "name": "Shield Bash poise", "file": "crates/game/src/combat/defs.rs", "after": "\"Shield Bash\"", "find": ".hits(#, ~)", "min": 60, "max": 100 },
  { "name": "Shield Bash knockback", "file": "crates/game/src/combat/defs.rs", "after": "\"Shield Bash\"", "find": ".hits(~, #)", "min": 1.5, "max": 4 },
  { "name": "Whirlwind damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Whirlwind\"", "find": "damage: #" },
  { "name": "Whirlwind cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Whirlwind\"", "find": "\"Whirlwind\", ~, #" },
  { "name": "Whirlwind poise", "file": "crates/game/src/combat/defs.rs", "after": "\"Whirlwind\"", "find": ".hits(#, ~)", "min": 60, "max": 100 },
  { "name": "Whirlwind knockback", "file": "crates/game/src/combat/defs.rs", "after": "\"Whirlwind\"", "find": ".hits(~, #)", "min": 1.5, "max": 4 },
  { "name": "Block cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Block\"", "find": "\"Block\", ~, #" },
  { "name": "Block duration", "file": "crates/game/src/combat/defs.rs", "after": "\"Block\"", "find": "duration: #" },
  { "name": "Barbarian max_hp", "file": "crates/game/src/combat/defs.rs", "after": "static BARBARIAN", "find": "max_hp: #" },
  { "name": "Chop damage", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Chop\"", "find": "arc(~, ~, #)" },
  { "name": "Chop cooldown", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Chop\"", "find": "\"Chop\", ~, #" },
  { "name": "Leap Chop damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Leap Chop\"", "find": "damage: #" },
  { "name": "Leap Chop cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Leap Chop\"", "find": "\"Leap Chop\", ~, #" },
  { "name": "Leap Chop poise", "file": "crates/game/src/combat/defs.rs", "after": "\"Leap Chop\"", "find": ".hits(#, ~)", "min": 60, "max": 100 },
  { "name": "Leap Chop knockback", "file": "crates/game/src/combat/defs.rs", "after": "\"Leap Chop\"", "find": ".hits(~, #)", "min": 1.5, "max": 4 },
  { "name": "Spin damage", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Spin\"", "find": "damage: #" },
  { "name": "Spin cooldown", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Spin\"", "find": "\"Spin\", ~, #" },
  { "name": "Spin poise", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Spin\"", "find": ".hits(#, ~)", "min": 60, "max": 100 },
  { "name": "Spin knockback", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Spin\"", "find": ".hits(~, #)", "min": 1.5, "max": 4 },
  { "name": "War Cry cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"War Cry\"", "find": "\"War Cry\", ~, #" },
  { "name": "Rogue max_hp", "file": "crates/game/src/combat/defs.rs", "after": "static ROGUE", "find": "max_hp: #" },
  { "name": "Stab damage", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Stab\"", "find": "arc(~, ~, #)" },
  { "name": "Stab cooldown", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Stab\"", "find": "\"Stab\", ~, #" },
  { "name": "Dash Stab damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Dash Stab\"", "find": "arc(~, ~, #)" },
  { "name": "Dash Stab cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Dash Stab\"", "find": "\"Dash Stab\", ~, #" },
  { "name": "Dash Stab poise", "file": "crates/game/src/combat/defs.rs", "after": "\"Dash Stab\"", "find": ".hits(#, ~)", "min": 60, "max": 100 },
  { "name": "Dash Stab knockback", "file": "crates/game/src/combat/defs.rs", "after": "\"Dash Stab\"", "find": ".hits(~, #)", "min": 1.5, "max": 4 },
  { "name": "Smoke Bomb cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Smoke Bomb\"", "find": "\"Smoke Bomb\", ~, #" },
  { "name": "Knife Fan damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Knife Fan\"", "find": "ProjectileKind::Knife, ~, ~, ~, #)" },
  { "name": "Knife Fan cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Knife Fan\"", "find": "\"Knife Fan\", ~, #" },
  { "name": "Ranger max_hp", "file": "crates/game/src/combat/defs.rs", "after": "static RANGER", "find": "max_hp: #" },
  { "name": "Shoot damage", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Shoot\"", "find": "ProjectileKind::Arrow, ~, ~, ~, #)" },
  { "name": "Shoot cooldown", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Shoot\"", "find": "\"Shoot\", ~, #" },
  { "name": "Power Shot damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Power Shot\"", "find": "ProjectileKind::Arrow, ~, ~, ~, #)" },
  { "name": "Power Shot cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Power Shot\"", "find": "\"Power Shot\", ~, #" },
  { "name": "Power Shot poise", "file": "crates/game/src/combat/defs.rs", "after": "\"Power Shot\"", "find": ".hits(#, ~)", "min": 60, "max": 100 },
  { "name": "Power Shot knockback", "file": "crates/game/src/combat/defs.rs", "after": "\"Power Shot\"", "find": ".hits(~, #)", "min": 1.5, "max": 4 },
  { "name": "Multi-shot damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Multi-shot\"", "find": "ProjectileKind::Arrow, ~, ~, ~, #)" },
  { "name": "Multi-shot cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Multi-shot\"", "find": "\"Multi-shot\", ~, #" },
  { "name": "Snare Trap cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Snare Trap\"", "find": "\"Snare Trap\", ~, #" },
  { "name": "Engineer max_hp", "file": "crates/game/src/combat/defs.rs", "after": "static ENGINEER", "find": "max_hp: #" },
  { "name": "Blast damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Blast\"", "find": "ProjectileKind::Pellet, ~, ~, ~, #)" },
  { "name": "Blast cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Blast\"", "find": "\"Blast\", ~, #" },
  { "name": "Turret shot damage", "file": "crates/game/src/combat/defs.rs", "after": "TURRET_SHOT: Shot", "find": "ProjectileKind::TurretShot, ~, ~, ~, #)" },
  { "name": "Deploy Turret cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Deploy Turret\"", "find": "\"Deploy Turret\", ~, #" },
  { "name": "Bomb damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Bomb\"", "find": "ProjectileKind::Bomb, ~, ~, ~, #)" },
  { "name": "Bomb cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Bomb\"", "find": "\"Bomb\", ~, #" },
  { "name": "Bomb poise", "file": "crates/game/src/combat/defs.rs", "after": "\"Bomb\"", "find": ".hits(#, ~)", "min": 60, "max": 100 },
  { "name": "Bomb knockback", "file": "crates/game/src/combat/defs.rs", "after": "\"Bomb\"", "find": ".hits(~, #)", "min": 1.5, "max": 4 },
  { "name": "Field Repair heal", "file": "crates/game/src/combat/defs.rs", "after": "\"Field Repair\"", "find": "Regen(#)" },
  { "name": "Mage max_hp", "file": "crates/game/src/combat/defs.rs", "after": "static MAGE", "find": "max_hp: #" },
  { "name": "Arcane Bolt damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Arcane Bolt\"", "find": "ProjectileKind::Bolt, ~, ~, ~, #)" },
  { "name": "Arcane Bolt cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Arcane Bolt\"", "find": "\"Arcane Bolt\", ~, #" },
  { "name": "Fireball damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Fireball\"", "find": "ProjectileKind::Fireball, ~, ~, ~, #)" },
  { "name": "Fireball cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Fireball\"", "find": "\"Fireball\", ~, #" },
  { "name": "Fireball poise", "file": "crates/game/src/combat/defs.rs", "after": "\"Fireball\"", "find": ".hits(#, ~)", "min": 60, "max": 100 },
  { "name": "Fireball knockback", "file": "crates/game/src/combat/defs.rs", "after": "\"Fireball\"", "find": ".hits(~, #)", "min": 1.5, "max": 4 },
  { "name": "Frost Nova damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Frost Nova\"", "find": "damage: #" },
  { "name": "Frost Nova cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Frost Nova\"", "find": "\"Frost Nova\", ~, #" },
  { "name": "Frost Nova poise", "file": "crates/game/src/combat/defs.rs", "after": "\"Frost Nova\"", "find": ".hits(#, ~)", "min": 60, "max": 100 },
  { "name": "Frost Nova knockback", "file": "crates/game/src/combat/defs.rs", "after": "\"Frost Nova\"", "find": ".hits(~, #)", "min": 1.5, "max": 4 },
  { "name": "Blink cooldown", "file": "crates/game/src/combat/defs.rs", "after": "skill(\"Blink\"", "find": "\"Blink\", ~, #" },
  { "name": "Druid max_hp", "file": "crates/game/src/combat/defs.rs", "after": "static DRUID", "find": "max_hp: #" },
  { "name": "Thorn damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Thorn\",", "find": "ProjectileKind::Thorn, ~, ~, ~, #)" },
  { "name": "Thorn cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Thorn\",", "find": "\"Thorn\", ~, #" },
  { "name": "Thorn Volley damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Thorn Volley\"", "find": "ProjectileKind::Thorn, ~, ~, ~, #)" },
  { "name": "Thorn Volley cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Thorn Volley\"", "find": "\"Thorn Volley\", ~, #" },
  { "name": "Entangling Roots damage", "file": "crates/game/src/combat/defs.rs", "after": "\"Entangling Roots\"", "find": "ProjectileKind::Roots, ~, ~, ~, #)" },
  { "name": "Entangling Roots cooldown", "file": "crates/game/src/combat/defs.rs", "after": "\"Entangling Roots\"", "find": "\"Entangling Roots\", ~, #" },
  { "name": "Entangling Roots root", "file": "crates/game/src/combat/defs.rs", "after": "\"Entangling Roots\"", "find": "root: #" },
  { "name": "Healing Bloom heal", "file": "crates/game/src/combat/defs.rs", "after": "\"Healing Bloom\"", "find": "Regen(#)" },
  { "name": "Dodge cost", "file": "crates/game/src/combat/defs.rs", "after": "static DODGE", "find": "\"Dodge\", #" },
  { "name": "Dodge cooldown", "file": "crates/game/src/combat/defs.rs", "after": "static DODGE", "find": "\"Dodge\", ~, #" },
  { "name": "Necromancer max_hp", "file": "crates/game/src/monsters/defs.rs", "after": "MonsterKind::Necromancer,", "find": "max_hp: #" },
  { "name": "Dark Bolts damage", "file": "crates/game/src/monsters/defs.rs", "after": "\"Dark Bolts\"", "find": "bolt(~, ~, #)" },
  { "name": "Chill damage", "file": "crates/game/src/monsters/defs.rs", "after": "\"Chill\"", "find": "damage: #" },
  { "name": "Chill windup", "file": "crates/game/src/monsters/defs.rs", "after": "\"Chill\"", "find": "\"Chill\", ~, ~, #" },
  { "name": "Skeleton Golem max_hp", "file": "crates/game/src/monsters/defs.rs", "after": "MonsterKind::SkeletonGolem,", "find": "max_hp: #" },
  { "name": "Smash damage", "file": "crates/game/src/monsters/defs.rs", "after": "skill(\"Smash\"", "find": "arc(~, ~, #)" },
  { "name": "Smash windup", "file": "crates/game/src/monsters/defs.rs", "after": "skill(\"Smash\"", "find": "\"Smash\", ~, ~, #" },
  { "name": "Slam damage", "file": "crates/game/src/monsters/defs.rs", "after": "\"Slam\"", "find": "damage: #" },
  { "name": "Slam windup", "file": "crates/game/src/monsters/defs.rs", "after": "\"Slam\"", "find": "\"Slam\", ~, ~, #" },
  { "name": "Orc Brute max_hp", "file": "crates/game/src/monsters/defs.rs", "after": "MonsterKind::OrcBrute,", "find": "max_hp: #" },
  { "name": "Cleave damage", "file": "crates/game/src/monsters/defs.rs", "after": "skill(\"Cleave\"", "find": "arc(~, ~, #)" },
  { "name": "Cleave windup", "file": "crates/game/src/monsters/defs.rs", "after": "skill(\"Cleave\"", "find": "\"Cleave\", ~, ~, #" },
  { "name": "Stomp damage", "file": "crates/game/src/monsters/defs.rs", "after": "\"Stomp\"", "find": "damage: #" },
  { "name": "Stomp windup", "file": "crates/game/src/monsters/defs.rs", "after": "\"Stomp\"", "find": "\"Stomp\", ~, ~, #" },
  { "name": "Werewolf max_hp", "file": "crates/game/src/monsters/defs.rs", "after": "MonsterKind::Werewolf,", "find": "max_hp: #" },
  { "name": "Claw damage", "file": "crates/game/src/monsters/defs.rs", "after": "skill(\"Claw\"", "find": "arc(~, ~, #)" },
  { "name": "Pounce damage", "file": "crates/game/src/monsters/defs.rs", "after": "\"Pounce\"", "find": "arc(~, ~, #)" },
  { "name": "Black Knight max_hp", "file": "crates/game/src/monsters/defs.rs", "after": "MonsterKind::BlackKnight,", "find": "max_hp: #" },
  { "name": "Dark Slash damage", "file": "crates/game/src/monsters/defs.rs", "after": "skill(\"Dark Slash\"", "find": "arc(~, ~, #)" },
  { "name": "Dark Slash windup", "file": "crates/game/src/monsters/defs.rs", "after": "skill(\"Dark Slash\"", "find": "\"Dark Slash\", ~, ~, #" },
  { "name": "Black Knight Whirlwind damage", "file": "crates/game/src/monsters/defs.rs", "after": "\"Whirlwind\"", "find": "damage: #" },
  { "name": "Black Knight Whirlwind windup", "file": "crates/game/src/monsters/defs.rs", "after": "\"Whirlwind\"", "find": "\"Whirlwind\", ~, ~, #" }
]
```

- [ ] **Step 4: Check every knob points where it should**

Run: `node tools/balance/sweep.mjs tools/balance/knobs.json --check`
Expected: 99 lines, each the number its name says, for example `Knight max_hp: 195 (crates/game/src/combat/defs.rs:204)`, `Slash cooldown: 0.7 (…)`, `Shield Bash poise: 80 (…)`, `Dodge cost: 20 (…)`, `Smash windup: 0.7 (crates/game/src/monsters/defs.rs:234)`, `Black Knight Whirlwind damage: 16.5 (…)`. Open any line that looks wrong and fix its `after` or `find`.

Then a short real run, to see a candidate scored and its file put back:

```bash
node tools/balance/sweep.mjs tools/balance/knobs.json --only "Knight max_hp" --factors 1.12
git status --short crates/game/src
```

Expected: a baseline, one `Knight max_hp 195 -> 218.4: <total>` line, a ranking, and no changed source file.

- [ ] **Step 5: Commit**

```bash
git add tools/balance
git commit -m "Add a sweep that tries each balance number up and down and ranks the results"
```

---

### Task 8: Tune until every target passes

**Files:**
- Modify: `crates/game/src/combat/defs.rs`, `crates/game/src/monsters/defs.rs` (tuned numbers only), `crates/game/tests/balance_bands.rs` (the ignores go), any test that restates a tuned number, `docs/balance.md`, `README.md` ("Balance")
- Regenerate: `docs/balance-report.md`

**Interfaces:**
- Consumes: `--score` (Task 5), the sweep and `knobs.json` (Task 7).
- Produces: numbers that pass every band.

Rules (from the spec and the scope decisions): one number per change, by at most 25%, in the file that owns it; at most 20 kept changes, then stop and ask the user; never an item `key` or a spec formula, and none of the spec-fixed numbers listed under Scope decisions. Keep a running log in the scratchpad: for each kept change, the knob, before → after, the total before → after, and which targets moved (diff the `--score` output before and after).

- [ ] **Step 1: Baseline**

```bash
cargo run --release -q -p fightworld-game --example balance -- --score
```

Note the total and the misses. If it is `total 0.0`, skip to Step 6.

- [ ] **Step 2: A full sweep**

Run in the background (about 25 minutes: 99 knobs, up to 4 candidates each, about 3.5 s a candidate):

```bash
node tools/balance/sweep.mjs tools/balance/knobs.json > "<scratchpad>/sweep-<n>.txt" 2>&1
```

- [ ] **Step 3: Keep the best candidate**

Take the top line of "best first". If it does not lower the total, go to Step 5. Otherwise change that one number by hand at the file and line it names, and confirm with `--score` that the total is the one the sweep printed. Read what moved: if it fixes one target by breaking another that had passed, prefer the next candidate that does not, when its total is within a point. Log it.

- [ ] **Step 4: Rounds**

Between full sweeps, sweep only a shortlist: the 12 knobs whose best candidate ranked highest in the latest full sweep (the kept knob included; it may move again):

```bash
node tools/balance/sweep.mjs tools/balance/knobs.json --only "<name>,<name>,…" > "<scratchpad>/sweep-<n>.txt" 2>&1
```

Keep the best as in Step 3. Run a full sweep again after every 5 kept changes, and whenever a shortlist round finds nothing better.

- [ ] **Step 5: When to stop**

- `total 0.0`: every target passes. Go to Step 6.
- A full sweep finds nothing that lowers the total, or 20 changes are kept and misses remain: stop. Show the user the remaining misses (`--score`), the change log, and the closest candidates, and ask how to go on (a target change, a rule change, or more changes). Do not go past 20 without their yes.

- [ ] **Step 6: The bands, un-ignored**

Remove every `#[ignore = …]` from `crates/game/tests/balance_bands.rs`.

Run: `cargo test --release -p fightworld-game --test balance_bands`
Expected: PASS, all nine.

- [ ] **Step 7: Everything else**

Run: `cargo test --workspace`
Expected: PASS. A test that fails because a tuned number changed is rewritten to read the number from `kit()` or `monster()`, as Task 1 did, not given the new literal; a test about a spec rule keeps its number. If `motion_fixture` reports the fixture stale (a dodge cost or cooldown changed), regenerate it with the command its failure prints, then run `cd client && npm test`.

- [ ] **Step 8: Nothing else restates a tuned number**

For each kept change, search the old value where a reader would meet it:

```bash
grep -rn "<old value>" crates/*/tests crates/game/src/balance client/src README.md docs/balance.md
```

Fix what restates the tuned number (a comment, a doc line); leave matches that are other numbers.

- [ ] **Step 9: Saves are untouched**

```bash
git diff --stat
git diff -U0 | grep -n "key:" ; git diff --stat -- crates/game/src/items
```

Expected: only `combat/defs.rs`, `monsters/defs.rs`, tests and docs changed; no `key:` line and no `items/` file.

- [ ] **Step 10: Record it**

Regenerate: `cargo run --release -q -p fightworld-game --example balance > docs/balance-report.md`.

`docs/balance.md`:
- Each kept change becomes a row of the "Changes" table, in order: `| combat/defs.rs | Whirlwind cooldown | 9 → 10.08 | Plan 15 sweep: summed misses 112 → 98; Knight 74% → 68% at level 6. |` (the file, the knob, before → after, the score before → after and the targets it moved).
- The "Plan 15" section gains "After tuning:", bullets for every target with its numbers, marked in, as in "After tuning" above.
- In "Known limits", replace the bullet "**The duel band hides hard counters.** …" with one saying what the "No hard counters" target now holds, and anything the tuning left close to an edge.

`README.md` "Balance" becomes:

```markdown
## Balance

The numbers are tuned against the targets in `docs/balance.md`, which also records every change made to reach them. Scripted fighters play whole fights inside the simulation (`crates/game/src/balance/`); they roll out of telegraphed heavy moves and Knights block shots, as an attentive player would. `crates/game/tests/balance_bands.rs` checks the targets. When it fails after a change, regenerate the measured tables, or list what misses each target and by how much:

```bash
cargo run --release -p fightworld-game --example balance > docs/balance-report.md
```

```bash
cargo run --release -p fightworld-game --example balance -- --score
```

`node tools/balance/sweep.mjs tools/balance/knobs.json` tries each number listed in `knobs.json` 12% and 25% up and down and ranks the results by that score; it puts every number back. `--only "<name>,<name>"` sweeps a few.
```

- [ ] **Step 11: Commit**

```bash
git add crates docs README.md
git commit -m "Tune the numbers until every class beats every other sometimes and rolling beats every telegraph"
```

(Adjust the subject to what the tuning actually did.)

---

### Task 9: A crowd to playtest with

**Files:**
- Create: `crates/server/examples/crowd.rs`
- Modify: `README.md` ("Develop")

**Interfaces:**
- Consumes: `fightworld_game::balance::{View, Windup, Windups, decide}`, `fightworld_game::tavern::in_room`, the dev login and character API, `ServerMsg`, `ClientMsg::Input`.
- Produces: `cargo run -p fightworld-server --example crowd -- --url <http://host:port> [--bots 12] [--near <name>]`.

- [ ] **Step 1: Write the example**

`crates/server/examples/crowd.rs`:

```rust
//! A crowd of scripted players for playtesting alone. Each signs in with the dev login, joins a
//! running server and fights whoever is nearest with the balance harness's fighter (it rolls out
//! of telegraphed heavy moves, and Knights block shots), staying near a rally point: a player
//! named with `--near`, or the village plaza.
//!
//! cargo run -p fightworld-server --example crowd -- --url http://localhost:8080 --bots 12 [--near NAME]
//!
//! The server needs DEV_LOGIN=true. Ctrl-C stops the crowd; its characters stand for the reconnect
//! grace, then fall as anyone who quits outside the tavern does.

use std::collections::HashMap;
use std::time::Duration;

use fightworld_game::balance::{View, Windup, Windups, decide};
use fightworld_game::tavern::in_room;
use fightworld_game::world::MoveInput;
use fightworld_protocol::{
    Appearance, Character, ClassId, ClientMsg, EntityInfo, EntityState, Event, FLAG_DEAD, Gender, SelfState,
    ServerMsg, decode, encode,
};
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

/// Foes nearer than this to a bot are fought ...
const SIGHT: f32 = 20.0;
/// ... if they stand this close to the rally point; the tavern door, 21 m off, stays out of reach.
const LEASH: f32 = 15.0;
/// A bot with nobody to fight walks back until it is this close to the rally point.
const HOME: f32 = 5.0;
/// How long a bot whose connection failed waits before trying again.
const RETRY: Duration = Duration::from_secs(3);

struct Options {
    url: String,
    bots: usize,
    near: Option<String>,
}

fn options() -> Result<Options, String> {
    let mut options = Options { url: String::new(), bots: 12, near: None };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let value = args.next().ok_or_else(|| format!("{arg} needs a value"))?;
        match arg.as_str() {
            "--url" => options.url = value.trim_end_matches('/').to_string(),
            "--bots" => options.bots = value.parse().map_err(|_| format!("--bots takes a number, not {value}"))?,
            "--near" => options.near = Some(value),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if options.url.is_empty() {
        return Err("--url is required".into());
    }
    Ok(options)
}

#[tokio::main]
async fn main() {
    let options = match options() {
        Ok(options) => options,
        Err(error) => {
            eprintln!("{error}\nusage: crowd --url http://localhost:8080 [--bots 12] [--near NAME]");
            std::process::exit(2);
        }
    };
    let mut crowd = Vec::new();
    for (i, &class) in ClassId::ALL.iter().cycle().take(options.bots).enumerate() {
        let (url, near, name) = (options.url.clone(), options.near.clone(), format!("Crowd{}", i + 1));
        crowd.push(tokio::spawn(async move {
            loop {
                match play(&url, &name, class, near.as_deref()).await {
                    Ok(()) => eprintln!("{name}: the server closed the connection"),
                    Err(error) => eprintln!("{name}: {error}"),
                }
                tokio::time::sleep(RETRY).await;
            }
        }));
        // Arrivals a moment apart, so the server does not take a dozen sign-ins at once.
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    println!("{} bots playing at {}; Ctrl-C stops them", options.bots, options.url);
    for bot in crowd {
        let _ = bot.await;
    }
}

/// Signs in, joins, and plays until the connection ends.
async fn play(url: &str, name: &str, class: ClassId, near: Option<&str>) -> Result<(), String> {
    let http = reqwest::Client::new();
    let login = http
        .post(format!("{url}/auth/dev"))
        .json(&serde_json::json!({ "name": name }))
        .send()
        .await
        .map_err(|e| format!("cannot reach {url}: {e}"))?;
    if login.status() != reqwest::StatusCode::NO_CONTENT {
        return Err(format!("the dev login answered {} (is DEV_LOGIN=true?)", login.status()));
    }
    let cookie = login
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|value| value.split(';').next())
        .find(|pair| pair.starts_with("fw_session="))
        .ok_or("the dev login set no session cookie")?
        .to_string();
    let appearance = Appearance { class, color_scheme: 0, show_headgear: true, show_back: true };
    let character = Character { name: name.to_string(), gender: Gender::They, appearance };
    let saved = http
        .put(format!("{url}/api/character"))
        .header(reqwest::header::COOKIE, &cookie)
        .json(&character)
        .send()
        .await
        .map_err(|e| format!("cannot reach {url}: {e}"))?;
    if !saved.status().is_success() {
        return Err(format!("saving the character answered {}", saved.status()));
    }

    let mut request =
        format!("{}/ws", url.replacen("http", "ws", 1)).into_client_request().map_err(|e| e.to_string())?;
    request.headers_mut().insert("cookie", cookie.parse().map_err(|_| "the session cookie is not a header")?);
    let (ws, _) = tokio_tungstenite::connect_async(request).await.map_err(|e| format!("the game socket: {e}"))?;
    let (mut sink, mut stream) = ws.split();
    let mut mind = Mind::new(class, near);
    // One input a tick, as a client sends.
    let mut ticker = tokio::time::interval(Duration::from_millis(50));
    loop {
        tokio::select! {
            frame = stream.next() => match frame {
                Some(Ok(Message::Binary(bytes))) => match decode::<ServerMsg>(&bytes) {
                    Ok(ServerMsg::Rejected { reason }) => return Err(format!("turned away: {reason}")),
                    Ok(msg) => mind.learn(msg),
                    Err(e) => return Err(format!("a message it could not read: {e}")),
                },
                Some(Ok(Message::Close(_))) | None => return Ok(()),
                Some(Ok(_)) => {}
                Some(Err(e)) => return Err(e.to_string()),
            },
            _ = ticker.tick() => {
                if let Some(input) = mind.input() {
                    sink.send(Message::Binary(encode(&input).into())).await.map_err(|e| e.to_string())?;
                }
            }
        }
    }
}

/// What a bot knows of the world, and its next move.
struct Mind {
    class: ClassId,
    /// Whom it gathers round, lower-cased.
    near: Option<String>,
    id: u32,
    seq: u32,
    infos: HashMap<u32, EntityInfo>,
    seen: Vec<EntityState>,
    you: Option<SelfState>,
    /// Events heard since the last snapshot, read together with it.
    heard: Vec<Event>,
    windups: Windups,
}

impl Mind {
    fn new(class: ClassId, near: Option<&str>) -> Self {
        Self {
            class,
            near: near.map(str::to_lowercase),
            id: 0,
            seq: 0,
            infos: HashMap::new(),
            seen: Vec::new(),
            you: None,
            heard: Vec::new(),
            windups: Windups::default(),
        }
    }

    fn learn(&mut self, msg: ServerMsg) {
        match msg {
            ServerMsg::Welcome { your_id, .. } => self.id = your_id,
            ServerMsg::Spawned { info } | ServerMsg::Changed { info } => {
                self.infos.insert(info.id, info);
            }
            ServerMsg::Despawned { id } => {
                self.infos.remove(&id);
            }
            ServerMsg::Events { events } => self.heard.extend(events),
            ServerMsg::Snapshot { you, entities, .. } => {
                // A snapshot comes every tick, so the moves under way age by one.
                self.windups.hear(&std::mem::take(&mut self.heard), &entities);
                self.you = Some(you);
                self.seen = entities;
            }
            _ => {}
        }
    }

    /// Where it gathers: the named player when in sight and out of the tavern, else the plaza.
    fn rally(&self) -> (f32, f32) {
        let named = self.near.as_ref().and_then(|name| {
            self.seen.iter().find(|s| self.infos.get(&s.id).is_some_and(|info| info.name.to_lowercase() == *name))
        });
        match named {
            Some(s) if !in_room(s.x, s.z) => (s.x, s.z),
            _ => (0.0, 0.0),
        }
    }

    /// The next input; `None` until it has been placed, and while it lies dead.
    fn input(&mut self) -> Option<ClientMsg> {
        let you = self.you.as_ref()?;
        let me = self.seen.iter().find(|s| s.id == self.id)?;
        if me.flags & FLAG_DEAD != 0 {
            return None;
        }
        let rally = self.rally();
        let from = |x: f32, z: f32, s: &EntityState| (s.x - x).hypot(s.z - z);
        let foe = self
            .seen
            .iter()
            .filter(|s| s.id != self.id && s.flags & FLAG_DEAD == 0 && self.infos.contains_key(&s.id))
            .filter(|s| from(me.x, me.z, s) <= SIGHT && from(rally.0, rally.1, s) <= LEASH)
            .min_by(|a, b| from(me.x, me.z, a).total_cmp(&from(me.x, me.z, b)));
        let step = match foe {
            Some(foe) => {
                let max = self.infos.get(&self.id).map_or(me.hp, |info| info.max_hp).max(1) as f32;
                let threats: Vec<Windup> = self.windups.all().iter().filter(|t| t.by != self.id).copied().collect();
                decide(&View {
                    class: self.class,
                    me,
                    you,
                    health: me.hp as f32 / max,
                    foe: Some(foe),
                    allies: &[],
                    threats: &threats,
                    dodges: true,
                })
            }
            None => home(me, rally),
        };
        self.seq += 1;
        Some(ClientMsg::Input {
            seq: self.seq,
            move_x: step.move_x,
            move_z: step.move_z,
            aim_x: step.aim_x,
            aim_z: step.aim_z,
            action: step.action,
        })
    }
}

/// Walking back to the rally point, then waiting there.
fn home(me: &EntityState, (x, z): (f32, f32)) -> MoveInput {
    let (dx, dz) = (x - me.x, z - me.z);
    let distance = dx.hypot(dz);
    let (move_x, move_z) = if distance > HOME { (dx / distance, dz / distance) } else { (0.0, 0.0) };
    MoveInput { seq: 0, move_x, move_z, aim_x: move_x, aim_z: move_z, action: Default::default() }
}
```

- [ ] **Step 2: Build it**

Run: `cargo build -p fightworld-server --example crowd && cargo clippy -p fightworld-server --examples`
Expected: builds, no warnings.

- [ ] **Step 3: Against the wrong server**

With nothing listening on port 9:

```bash
timeout 8 cargo run -q -p fightworld-server --example crowd -- --url http://localhost:9 --bots 2
```

Expected: each bot prints `CrowdN: cannot reach http://localhost:9: …` about every 3 s, no panic, and `timeout` ends it. And `cargo run -q -p fightworld-server --example crowd -- --bots 2` prints `--url is required` and the usage line, exiting with code 2.

- [ ] **Step 4: Against a real one**

Start the server with dev login (`preview_start` `{ name: "fightworld" }`; if that entry runs the main checkout rather than this worktree, start this worktree's server instead with `DEV_LOGIN=true cargo run -p fightworld-server` in the background). Then, in the background:

```bash
cargo run -q -p fightworld-server --example crowd -- --url http://localhost:8080 --bots 6
```

After 20 s, sign in to `http://localhost:8080` in the Browser pane with the dev login (any name) and walk onto the plaza. Expected: six bots of different classes fighting on the plaza, rolling and swinging; the crowd prints nothing after its first line; `read_console_messages` shows no errors. Take a screenshot. Stop the crowd and the server.

- [ ] **Step 5: README**

`README.md` "Develop", after the gallery paragraphs:

```markdown
### Playtest alone

With a server running with `DEV_LOGIN=true`, a crowd of scripted players joins and brawls on the village plaza:

```bash
cargo run -p fightworld-server --example crowd -- --url http://localhost:8080 --bots 12
```

They play every class in turn as `Crowd1`, `Crowd2`, …, fight whoever is nearest (you too), roll out of telegraphed heavy moves and, as Knights, block shots. `--near <name>` gathers them round that player instead of the plaza. New characters start at level 1, so the crowd uses each class's attack, first skill and dodge until it levels. Ctrl-C stops them; their characters stand for the 10-second reconnect grace, then fall.
```

- [ ] **Step 6: Commit**

```bash
git add crates/server/examples/crowd.rs README.md
git commit -m "Add a crowd of scripted players to playtest fights alone"
```

---

### Task 10: A frame-time readout

**Files:**
- Create: `client/src/game/frameStats.ts`, `client/src/game/frameStats.test.ts`, `client/src/ui/stats.ts`
- Modify: `client/src/render/scene.ts`, `client/src/game/game.ts`, `client/src/style.css`, `README.md` ("Develop")

**Interfaces:**
- Produces (`client/src/game/frameStats.ts`):
  - `SLOW_FRAME_MS = 50`, `PAUSE_MS = 1000`.
  - `interface FrameReading { fps: number; worstMs: number; p95Ms: number; slow: number }`.
  - `interface DrawReading { calls: number; triangles: number; programs: number; geometries: number; textures: number }`.
  - `class FrameStats { constructor(windowMs = 5000); add(now: number, ms: number): void; read(): FrameReading }`.
  - `statsWanted(search: string): boolean`, `statsText(frames: FrameReading, draws: DrawReading): string`.
- `GameScene` gains `drawStats(): DrawReading`.
- `client/src/ui/stats.ts`: `createStatsOverlay(root: HTMLElement): { show(text: string): void; dispose(): void }`.

- [ ] **Step 1: Write the failing tests**

`client/src/game/frameStats.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { FrameStats, SLOW_FRAME_MS, statsText, statsWanted } from "./frameStats";

describe("FrameStats", () => {
  it("reads 60 frames a second from steady sixtieths", () => {
    const stats = new FrameStats();
    let now = 0;
    for (let i = 0; i < 120; i++) {
      now += 1000 / 60;
      stats.add(now, 1000 / 60);
    }
    const r = stats.read();
    expect(r.fps).toBeCloseTo(60, 5);
    expect(r.worstMs).toBeCloseTo(1000 / 60, 5);
    expect(r.slow).toBe(0);
  });

  it("keeps the worst frame for its window and counts slow frames for good", () => {
    const stats = new FrameStats(5000);
    stats.add(1000, 16);
    stats.add(1070, SLOW_FRAME_MS + 20);
    expect(stats.read().worstMs).toBe(SLOW_FRAME_MS + 20);
    expect(stats.read().slow).toBe(1);
    stats.add(7000, 16);
    expect(stats.read().worstMs).toBe(16);
    expect(stats.read().slow).toBe(1);
  });

  it("gives the frame time that 95 frames in 100 beat", () => {
    const stats = new FrameStats();
    for (let i = 0; i < 100; i++) stats.add(i * 10, i < 95 ? 10 : 40);
    expect(stats.read().p95Ms).toBe(10);
    expect(stats.read().worstMs).toBe(40);
  });

  it("does not count a hidden page's pause as a frame", () => {
    const stats = new FrameStats();
    stats.add(1000, 16);
    stats.add(9000, 8000);
    expect(stats.read().slow).toBe(0);
    expect(stats.read().worstMs).toBe(16);
  });

  it("reads nothing before the first frame", () => {
    expect(new FrameStats().read()).toEqual({ fps: 0, worstMs: 0, p95Ms: 0, slow: 0 });
  });
});

describe("statsWanted", () => {
  it("is off unless the address asks for it", () => {
    expect(statsWanted("")).toBe(false);
    expect(statsWanted("?debug")).toBe(false);
    expect(statsWanted("?stats")).toBe(true);
    expect(statsWanted("?x=1&stats=1")).toBe(true);
  });
});

describe("statsText", () => {
  it("puts frames on one line and draws on the next", () => {
    const text = statsText(
      { fps: 59.6, worstMs: 21.4, p95Ms: 17.2, slow: 2 },
      { calls: 312, triangles: 845_000, programs: 41, geometries: 210, textures: 55 },
    );
    expect(text).toBe(
      "60 fps · worst 21 ms · p95 17 ms · over 50 ms: 2\n312 draws · 845k triangles · 41 programs · 210 geometries · 55 textures",
    );
  });
});
```

Run: `cd client && npx vitest run src/game/frameStats.test.ts`
Expected: FAIL (the module does not exist).

- [ ] **Step 2: Write `frameStats.ts`**

`client/src/game/frameStats.ts`:

```ts
/** Frame times over the last few seconds, and what the renderer drew, for the `?stats` readout. */

/** A frame longer than this is a stutter. */
export const SLOW_FRAME_MS = 50;
/** A gap longer than this is a paused page (a hidden tab), not a frame. */
export const PAUSE_MS = 1000;

export interface FrameReading {
  /** Frames a second over the window. */
  fps: number;
  /** The slowest frame in the window, in ms. */
  worstMs: number;
  /** The frame time 95 frames in 100 beat, in the window. */
  p95Ms: number;
  /** Frames slower than `SLOW_FRAME_MS` since counting began. */
  slow: number;
}

/** What the renderer drew in its last frame, and what it holds. */
export interface DrawReading {
  calls: number;
  triangles: number;
  programs: number;
  geometries: number;
  textures: number;
}

export class FrameStats {
  private frames: { at: number; ms: number }[] = [];
  private slow = 0;

  constructor(private readonly windowMs = 5000) {}

  /** A frame that ended at `now` (ms) and took `ms`. */
  add(now: number, ms: number): void {
    if (ms > PAUSE_MS) return;
    this.frames.push({ at: now, ms });
    if (ms > SLOW_FRAME_MS) this.slow++;
    while (this.frames.length > 0 && this.frames[0].at <= now - this.windowMs) this.frames.shift();
  }

  read(): FrameReading {
    const n = this.frames.length;
    if (n === 0) return { fps: 0, worstMs: 0, p95Ms: 0, slow: this.slow };
    const sorted = this.frames.map((f) => f.ms).sort((a, b) => a - b);
    const total = sorted.reduce((sum, ms) => sum + ms, 0);
    return {
      fps: total > 0 ? (n * 1000) / total : 0,
      worstMs: sorted[n - 1],
      p95Ms: sorted[Math.ceil(n * 0.95) - 1],
      slow: this.slow,
    };
  }
}

/** Whether the page's address asks for the readout (`?stats`). */
export function statsWanted(search: string): boolean {
  return new URLSearchParams(search).has("stats");
}

export function statsText(f: FrameReading, d: DrawReading): string {
  const frames = `${f.fps.toFixed(0)} fps · worst ${f.worstMs.toFixed(0)} ms · p95 ${f.p95Ms.toFixed(0)} ms · over ${SLOW_FRAME_MS} ms: ${f.slow}`;
  const draws = `${d.calls} draws · ${(d.triangles / 1000).toFixed(0)}k triangles · ${d.programs} programs · ${d.geometries} geometries · ${d.textures} textures`;
  return `${frames}\n${draws}`;
}
```

Run: `cd client && npx vitest run src/game/frameStats.test.ts`
Expected: PASS.

- [ ] **Step 3: The readout in the game**

`client/src/ui/stats.ts`:

```ts
/** A corner readout of frame times and draw counts, for playtests (`?stats`). */
export function createStatsOverlay(root: HTMLElement): { show(text: string): void; dispose(): void } {
  const el = document.createElement("div");
  el.className = "hud-stats";
  root.append(el);
  return {
    show: (text) => {
      el.textContent = text;
    },
    dispose: () => el.remove(),
  };
}
```

`client/src/render/scene.ts`: import `type DrawReading` from `"../game/frameStats"`; add to the `GameScene` interface

```ts
  /** What the renderer drew in its last frame, and what it holds. */
  drawStats(): DrawReading;
```

and to the returned object, after `toScreen`:

```ts
    drawStats: () => ({
      calls: renderer.info.render.calls,
      triangles: renderer.info.render.triangles,
      programs: renderer.info.programs?.length ?? 0,
      geometries: renderer.info.memory.geometries,
      textures: renderer.info.memory.textures,
    }),
```

`client/src/game/game.ts`: imports

```ts
import { createStatsOverlay } from "../ui/stats";
import { FrameStats, statsText, statsWanted } from "./frameStats";
```

After `nameSettings(input.device);`:

```ts
  // `?stats` in the address: frame times and draw counts in a corner, and from the console.
  const frameStats = statsWanted(location.search) ? new FrameStats() : null;
  const statsOverlay = frameStats ? createStatsOverlay(hudRoot) : null;
  let statsShownAt = 0;
  if (frameStats) {
    (window as unknown as { fightworldStats?: () => unknown }).fightworldStats = () => ({
      ...frameStats.read(),
      ...world?.drawStats(),
    });
  }
```

In `end`, after `settingsButton.remove();`: `statsOverlay?.dispose();`

In `frame`, after `world.render(now / 1000);`:

```ts
    if (frameStats && statsOverlay) {
      frameStats.add(now, frameDt * 1000);
      if (now - statsShownAt >= 500) {
        statsShownAt = now;
        statsOverlay.show(statsText(frameStats.read(), world.drawStats()));
      }
    }
```

`client/src/style.css`, after `.hud-settings`'s rules:

```css
.hud-stats { position: absolute; right: 16px; bottom: 56px; padding: 4px 10px; background: rgba(42, 28, 18, 0.8); color: #fff8e7;
  border-radius: 10px; font-size: 12px; font-variant-numeric: tabular-nums; white-space: pre; text-align: right; }
```

Run: `cd client && npm run typecheck && npm test && npm run build`
Expected: PASS.

- [ ] **Step 4: Look at it**

Server with dev login as in Task 9 Step 4 (the server serves `client/dist`, just built). In the Browser pane open `http://localhost:8080/?stats`, sign in, Play. Expected: the readout above the Settings button, two lines, updating; `javascript_tool` `fightworldStats()` returns `fps`, `worstMs`, `p95Ms`, `slow`, `calls`, …; without `?stats` there is no readout and `fightworldStats` is undefined. Screenshot (take two: the pane runs hidden, and the first may be a frame stale).

- [ ] **Step 5: README**

`README.md` "Develop", after the "Playtest alone" paragraph:

```markdown
Add `?stats` to the game's address (`http://localhost:8080/?stats`) for a corner readout: frames a second, the slowest and 95th-percentile frame of the last 5 seconds, frames over 50 ms since joining, and what the renderer draws. `fightworldStats()` in the browser console returns the same numbers.
```

- [ ] **Step 6: Commit**

```bash
git add client/src README.md
git commit -m "Show frame times and draw counts in a corner with ?stats"
```

---

### Task 11: Verify iteration 2 with the user

**Files:** none, except fixes for what is found. Each fix gets its own test and commit, using superpowers:systematic-debugging.

- [ ] **Step 1: Automated checks**

```bash
cargo fmt --check
cargo clippy --workspace --all-targets
cargo test --workspace
node --test tools/balance/sweep.test.mjs
cd client && npm run typecheck && npm test && npm run build
```

Expected: all PASS, no clippy warnings, no ignored band.

- [ ] **Step 2: The build, in its own Compose project**

Stop anything on 8080 first (`lsof -nP -iTCP:8080 -sTCP:LISTEN`; ask the user before stopping something of theirs).

```bash
DEV_LOGIN=true docker compose -p fightworld-check up --build -d
docker compose -p fightworld-check logs server | tail -20
```

Expected: migrations applied, the server listening, no panic.

- [ ] **Step 3: The crowd**

In the background:

```bash
cargo run -q -p fightworld-server --example crowd -- --url http://localhost:8080 --bots 12
```

Browser pane: `http://localhost:8080/?stats`, dev login as `Watcher`, any class, Play, walk onto the plaza. Check and note:
- `read_console_messages`: no errors, no `No sound` warnings, over two minutes.
- Twelve bots fighting on screen; screenshots (two, as in Task 10).
- `fightworldStats()` after a minute: record fps, worst, p95, slow, draws, programs. The pane may be hidden and throttled; these numbers are a floor, not the verdict.
- `docker compose -p fightworld-check logs server`: no panic, no error lines.
- The pane can walk and roll but not attack (no pointer lock): roll out of a bot's telegraph and watch the red decal.
- A second pane tab at `http://127.0.0.1:8080/?stats` (its own dev account, `Watcher2`): both watchers see each other and the same brawl.

- [ ] **Step 4: The user's playtest**

Tell the user the server and crowd are running, and ask them to play in their own browser at `http://localhost:8080/?stats` (a second character at `http://127.0.0.1:8080/?stats`), going through this list and saying what passes and what does not:

1. Your attack, skills and roll start the moment you press; a press that cannot happen (a skill cooling down, or pressed while stunned) shows nothing, or snaps back.
2. A monster's heavy attack draws a red telegraph you can roll out of in time (an Orc Brute in the wilds, or the Skeleton Golem in the graveyard).
3. Stagger (stars, the reel) and knockback read clearly, given and taken.
4. A Knight's Shield Bash charge closes on a Ranger; the dust line follows the charge, not where the prediction first put it.
5. Every skill and status looks distinct (the crowd shows first skills; `/fx.html` on the dev client shows them all).
6. Sound pans left and right as fights move round you; in the 12-bot brawl, hits stay audible over barks and footsteps, nothing crackles or cuts out oddly. Playing with only a pad and never clicking, the game stays silent (the browser's rule).
7. The settings (O) work and survive a reload.
8. With the crowd fighting on screen, the readout holds about 60 fps and "over 50 ms" stays at or near 0 over a minute. Note the programs and draws.
9. Hit-stop: frequent in the brawl but not stuttery; a distant turret or trap owner does not freeze when its turret or trap hits.
10. A telegraph's flash lines up with when the hit lands.

Fix what they flag. A balance complaint becomes a change under Task 8's rules and counts toward its 20; a look or sound complaint goes to the cue tables or `sound-list.mjs`, as in Plans 13 and 14. Re-run Step 1 after fixes.

- [ ] **Step 5: Tear down**

When the user is done:

```bash
docker compose -p fightworld-check down -v
```

and stop the crowd.

- [ ] **Step 6: Carry forward**

Update the iteration-2 memory (`iteration-2-carry-forward`): remove every Plan 15 bullet; say Plan 15 is done (with its PR); keep the Plan 16 bullet (music, after Plan 15 merges, building on Plan 14's mixer as built); add anything the user flagged but left for later, and the dev start level if they asked for it later.

- [ ] **Step 7: Finish**

Use superpowers:verification-before-completion, then superpowers:requesting-code-review for a whole-branch review, then superpowers:finishing-a-development-branch: push `claude/plan-15-rebalance` and open a PR to `main`, listing the harness changes, the two new targets, every tuned number (old → new), the crowd and the readout, and what the user checked in the playtest.
