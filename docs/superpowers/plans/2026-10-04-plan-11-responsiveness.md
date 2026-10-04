# FightWorld Plan 11: Responsiveness — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Your own swing, roll, leap or blink starts on the frame you press, rolls back if the server refuses it, and lands its blow on the clip's contact frame; other fighters' moves play when their interpolated bodies get there; your own arrows leave your hand at once.

**Architecture:** The server tells the client what it needs to predict (each kit move's timing, motion and volley; the input that started the current move) and nothing more. The client mirrors the server's per-tick rules for its own character in pure, tested TypeScript (a motion mirror inside `prediction.ts`, gating and refusal in `actions.ts`), checked against a fixture the Rust tests write. Remote events go through a 100 ms delay queue; own projectiles are drawn early and handed over to the server's when they arrive. Damage, hits and positions stay server truth.

**Tech Stack:** Rust 2024 (`fightworld-protocol` with `serde`/`ts-rs`, `fightworld-game`, `serde_json` as a test dependency), TypeScript + Three.js 0.186, Vitest.

**Spec:** `docs/superpowers/specs/2026-10-04-fightworld-iteration-2-fight-feel-design.md` (sections "Protocol" for `SkillInfo` and `SelfState`, "Responsiveness"; Implementation order step 11).

## Context

Plans 1–10 are merged. Today the client predicts only walking (`client/src/game/prediction.ts`, `Predictor`): a press is sent and nothing happens on screen until the server's `Event::Action` comes back a round trip later (`client/src/game/game.ts`, `handleEvent`). Dashes and blinks arrive as server corrections. Action clips are sped up to fit 0.7 s (`client/src/render/characters.ts`, `MAX_ACTION_SECONDS`), unrelated to when damage lands. Remote fighters are drawn 100 ms in the past (`INTERP_DELAY_MS`) but their events play on arrival, so swings and numbers run ahead of the bodies. Projectiles appear when `Shot` arrives.

The server side this plan mirrors, all in `crates/game/src/world/`:

- `mod.rs` `World::step_player`: per input, `recover` (timers count down by `TICK_DT`), facing from aim (not mid-dash), a walking step at `PLAYER_SPEED * speed_factor()`, the tavern door, `start_action`; a press made while busy is buffered for `ACTION_BUFFER_SECONDS` (0.3) and retried each tick (held attacks are never buffered); then `advance_actions` and the door again.
- `fighter.rs` `begin`: refuses when stunned, when rooted for a dash or teleport, on cooldown or unaffordable; reports `Busy` while locked, dashing or winding up; otherwise sets `lock`, `lock_move` and a pending effect `windup` seconds out. `advance_actions` moves a dash one tick and fires a due wind-up (both with a `1e-4` tolerance).
- `combat.rs` `World::apply`: a due `Effect::Dash` starts a dash at `distance / duration`; `Effect::Teleport` walks the distance in 1 m steps through `step_with`, so walls stop it.
- Timers are `f32`. The client's mirror must round to `f32` too (`Math.fround`), or a lock of 0.25 s ends a tick early (in `f32` it takes 6 ticks, not 5).

## Scope decisions

- **Protocol additions beyond the spec's list.** The spec names `SkillInfo { windup, lock, lock_move, motion }` and `SelfState.action_seq`. Predicting also needs: `SkillInfo.anim` (which clip to play), `SkillInfo.volley` (what to launch early), `Event::Action.lock` (pacing other fighters' clips), `Event::Shot.owner` and `Event::Burst.owner` (telling own effects from others'). All are facts the server already has. `SkillInfo.heavy` is added too (carry-forward from Plan 10) so a test can hold the client's cue table to the server's heavy markers.
- **`SelfState.speed_factor` narrows to statuses.** It now leaves out the player's own lock and dash (still 0 while stunned, rooted or dead). The client predicts lock and dash itself; folding them into the server's number would count them twice. The server's own movement is unchanged.
- **The client mirrors the server's press buffer.** A press made while the character is busy is remembered for 0.3 s and starts when the lock ends, as on the server, so mashing a dodge after a swing is predicted too. Held attacks are not buffered, as on the server.
- **Refusal waits out the buffer.** The server may hold a predicted press in its buffer a tick or two longer than the client expected. A prediction is called refused only when its input has been acknowledged for `0.4 s` (buffer plus a tick) without the server naming it in `action_seq` or sending its `Action`. Real refusals (a stun just landed, a cooldown a tick longer) are rare because the client checks the same rules first.
- **Own `Action` events are matched by slot.** Events precede the snapshot each tick, so the `Action` of a predicted move arrives before the snapshot that acknowledges it. The oldest unheard prediction of the same slot swallows it. `action_seq` confirms presses the server started late from its buffer.
- **Knockback and stagger are not predicted** (Plan 12 adds them); a stun, stagger or death seen in a snapshot stops the predicted move, as `Fighter::interrupt` does.
- **Clip pacing.** A per-clip contact fraction (a looks table in `render/clips.ts`) lands the clip's blow at `windup` (plus the dash for a leap or dash stab) and ends it at `lock`. Other fighters' dashes use `windup` alone; the client does not know their dash length. The starting fractions are judged by eye in the playtest.
- **Cast cues wait.** The spec's "plays the clip and cast cue at once": this plan plays the clip; Plans 13 and 14 add cast effects and sounds through the same call.
- **Events about the player play at once**, including the player's own hits on others; everything else waits 100 ms. Damage and heal numbers sit at the drawn (interpolated or predicted) position of whoever was hit.

## Global Constraints

- "Rules stay server-authoritative. Client prediction is cosmetic: your own animation, effects and motion start at once, but damage, hits and positions remain server truth."
- "Knockback and stagger are not predicted; they arrive through reconciliation."
- The server sends facts, never art or sound names.
- "A TS test replays them and must match within 0.01 m. A second Rust test fails if the committed fixture is stale." Fixture path: `client/src/game/__fixtures__/motion.json`.
- On refusal "the clip blends back to idle within 0.1 s and the cooldown display snaps back. A confirmed action plays on; its own `Action` event is not replayed."
- Remote `Action`, `Damage`, `Healed`, `Shot` and impact effects play "when the 100 ms interpolated timeline reaches them. Damage numbers sit at the interpolated position."
- Own projectiles: "When the server's `Shot` arrives the projectile adopts its id and path, blending over about 80 ms. With no `Shot` within 300 ms it fades out."
- Every TypeScript function that mirrors a Rust rule names the Rust function in its doc comment ("Keep them in step"), as `prediction.ts` already does.
- "Game logic in `crates/game` is built test-first."
- `cargo test -p fightworld-protocol` regenerates `client/src/protocol/*.ts`; commit the result.
- Numbers live in one place: kits in `combat/defs.rs`, monsters in `monsters/defs.rs`. No balance number changes in this plan.
- Checks: `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check`, `cd client && npm run typecheck && npm test && npm run build`.

## Review Focus

1. **A press the server buffers instead of starting.** The client predicted a dodge the moment its swing ended; the server was busy one tick longer, buffered it and started it a tick later. The dodge must play on, not roll back and replay. Pinned by "does not roll back a press the server started late from its buffer" (Task 4).
2. **A held attack.** Attack repeats every input step while the button is down. Each swing must be one prediction, each `Action` swallowed once and in order, and a swing the client did not predict must still play. Pinned by "takes held-attack swings in order" (Task 4) and "a held attack is not remembered while busy" (Task 3).
3. **A stun, death or door mid-dash.** A predicted roll must stop where the server stops it instead of carrying on through replays. Pinned by "stops a roll when the player is stunned" and "a door ends a roll" (Task 3).
4. **Shots nobody claims.** A predicted arrow the server never fires must fade; a server shot no predicted arrow matches (an unpredicted press) must still be drawn; each arrow of a volley must be claimed by its own direction. Pinned by `matchShot` tests (Task 7).
5. **An old refusal and a newer move.** If a refused press is not the latest prediction, rolling it back must not cancel the newer move's clip. Pinned by "knows whether a refused press is the latest" (Task 4).

## File Structure

| File | Task | Responsibility |
|---|---|---|
| `crates/protocol/src/lib.rs` | 1 | `Motion`, `Volley`, richer `SkillInfo`, `SelfState.action_seq`, `Action.lock`, `Shot.owner`, `Burst.owner` |
| `crates/game/src/combat/defs.rs` | 1 | `motion()`, `volley()` |
| `crates/game/src/world/fighter.rs` | 1 | `Action` carries `lock` |
| `crates/game/src/world/combat.rs` | 1 | owners on `Shot` and `Burst` |
| `crates/game/src/world/mod.rs`, `leaving.rs` | 1 | `action_seq`, narrowed `speed_factor`, fuller `kit_info` |
| `crates/game/tests/responsiveness.rs` (new) | 1 | the facts above |
| `crates/game/tests/combat.rs`, `balance.rs` | 1 | adjust to the protocol |
| `crates/server/tests/bots.rs` | 1 | `action_seq` over the socket |
| `crates/game/src/map.rs` | 2 | `add_rock` for tests and tools |
| `crates/game/Cargo.toml` | 2 | `serde_json` dev-dependency |
| `crates/game/tests/motion_fixture.rs` (new) | 2 | writes and checks the shared fixture |
| `client/src/game/__fixtures__/motion.json` (new, generated) | 2 | kits and scripted server motion |
| `client/src/game/prediction.ts` | 3 | motion mirror (`tickPlayer`), `Predictor` with moves, cancel, interrupt |
| `client/src/game/motion.test.ts` (new) | 3 | fixture replay and move prediction tests |
| `client/src/game/actions.ts` (+test, new) | 4 | gating, prediction bookkeeping, refusal, cooldown display |
| `client/src/render/clips.ts` (+`clips.test.ts`, new) | 5 | contact fractions and `actionPace` |
| `client/src/render/entityView.ts`, `characters.ts` | 5 | paced `playAction`, `cancelAction` |
| `client/src/feel/cues.test.ts` | 5 | heavy markers read from the fixture |
| `client/src/game/eventDelay.ts` (+test, new) | 6 | which events wait, and the queue |
| `client/src/render/ownShots.ts` (+test, new) | 7 | volley fan, shot matching, timings |
| `client/src/render/effects.ts` | 7 | early own projectiles, hand-over, fade |
| `client/src/game/game.ts` | 1, 3, 5, 7, 8 | wiring |

---

### Task 1: The server tells what prediction needs

**Files:**
- Modify: `crates/protocol/src/lib.rs` (`SkillInfo` at about line 327, `SelfState` at about 338, `Event::Action`/`Shot`/`Burst` at about 384–443, tests)
- Modify: `crates/game/src/combat/defs.rs:1-35`
- Modify: `crates/game/src/world/fighter.rs` (`begin`, the `events.push(Event::Action { .. })`)
- Modify: `crates/game/src/world/combat.rs` (`Effect::Nova` arm, trap arm in `step_deployables`, `fire`)
- Modify: `crates/game/src/world/mod.rs` (`Pilot`, `step_player`, `self_state`, `kit_info`), `crates/game/src/world/leaving.rs:58` (`Pilot { .. }`)
- Create: `crates/game/tests/responsiveness.rs`
- Modify: `crates/game/tests/combat.rs:386`, `crates/game/tests/balance.rs:11-19`
- Modify: `crates/server/tests/bots.rs`
- Modify: `client/src/game/game.ts` (the `LevelUp` burst literal)
- Regenerate: `client/src/protocol/*.ts` (new `Motion.ts`, `Volley.ts`)

**Interfaces:**
- Produces (Rust, protocol):
  - `pub enum Motion { Dash { distance: f32, duration: f32 }, Teleport { distance: f32 } }`, serde-tagged by `type`.
  - `pub struct Volley { pub kind: ProjectileKind, pub count: u8, pub spread: f32, pub speed: f32, pub range: f32 }`.
  - `SkillInfo { name, cost, cooldown, unlock_level, windup: f32, lock: f32, lock_move: f32, anim: Anim, heavy: bool, motion: Option<Motion>, volley: Option<Volley> }`.
  - `SelfState { .., action_seq: u32 }` (last field); `speed_factor` covers statuses and death only.
  - `Event::Action { id, anim, skill, windup, lock: f32, area, dir_x, dir_z }`, `Event::Shot { id, owner: EntityId, kind, .. }`, `Event::Burst { owner: EntityId, x, z, radius }`.
- Produces (Rust, game): `pub fn motion(effect: &Effect) -> Option<Motion>` and `pub fn volley(effect: &Effect) -> Option<Volley>` in `combat::defs`.
- Produces (TS, generated): `Motion = { type: "Dash"; distance: number; duration: number } | { type: "Teleport"; distance: number }`, `Volley`, `SkillInfo` with `windup`, `lock`, `lock_move`, `anim`, `heavy`, `motion: Motion | null`, `volley: Volley | null`; `SelfState.action_seq`; `Event` `Action.lock`, `Shot.owner`, `Burst.owner`.

- [ ] **Step 1: Write the failing game tests**

Create `crates/game/tests/responsiveness.rs`:

```rust
//! What the server tells a client so it can predict the player's own moves.

use fightworld_game::combat::defs::{DODGE, kit, motion, volley};
use fightworld_game::map::WorldMap;
use fightworld_game::movement::{PLAYER_SPEED, TICK_DT};
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{
    Action, Appearance, ClassId, EntityId, EntityState, Event, Motion, ProjectileKind, Volley,
};

fn world() -> World {
    World::new(WorldMap::empty(200.0))
}

/// A level-6 player of `class` at (x, z) facing `facing`, with spawn protection already over.
fn join(w: &mut World, class: ClassId, x: f32, z: f32, facing: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.set_level(id, 6);
    w.place(id, x, z, facing);
    w.end_protection(id);
    id
}

/// One tick with an input numbered `seq` that stands still and keeps the facing.
fn press(w: &mut World, id: EntityId, seq: u32, action: Action) {
    w.queue_input(id, MoveInput { seq, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action });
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
fn kit_info_carries_what_the_client_predicts_with() {
    for class in ClassId::ALL {
        let k = kit(class);
        let defs = [&k.attack, &k.skills[0], &k.skills[1], &k.skills[2], &DODGE];
        for (info, def) in World::kit_info(class).iter().zip(defs) {
            assert_eq!((info.windup, info.lock, info.lock_move), (def.windup, def.lock, def.lock_move), "{}", def.name);
            assert_eq!((info.anim, info.heavy), (def.anim, def.heavy), "{}", def.name);
            assert_eq!(info.motion, motion(&def.effect), "{}", def.name);
            assert_eq!(info.volley, volley(&def.effect), "{}", def.name);
        }
    }
    let rogue = World::kit_info(ClassId::Rogue);
    assert!(matches!(rogue[1].motion, Some(Motion::Dash { .. })), "Dash Stab dashes");
    assert!(matches!(rogue[3].volley, Some(Volley { kind: ProjectileKind::Knife, count: 5, .. })), "Knife Fan");
    assert!(matches!(rogue[4].motion, Some(Motion::Dash { .. })), "the dodge dashes");
    assert_eq!((rogue[0].motion, rogue[0].volley), (None, None), "Stab neither moves nor shoots");
    assert!(matches!(World::kit_info(ClassId::Mage)[3].motion, Some(Motion::Teleport { .. })), "Blink");
}

#[test]
fn action_seq_names_the_press_that_started_the_move() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    assert_eq!(w.self_state(knight).unwrap().action_seq, 0, "nothing started yet");
    press(&mut w, knight, 5, Action::Attack);
    assert_eq!(w.self_state(knight).unwrap().action_seq, 5);

    // On cooldown: refused, acknowledged, and not named.
    press(&mut w, knight, 6, Action::Attack);
    assert_eq!(w.last_input_seq(knight), Some(6));
    assert_eq!(w.self_state(knight).unwrap().action_seq, 5);

    // Pressed while the slash still locks the knight: remembered, and named once it starts.
    for seq in 7..=10 {
        press(&mut w, knight, seq, Action::None);
    }
    press(&mut w, knight, 11, Action::Skill2);
    assert_eq!(w.self_state(knight).unwrap().action_seq, 5, "the slash still locks the knight");
    run(&mut w, 0.3);
    assert_eq!(w.self_state(knight).unwrap().action_seq, 11);
}

#[test]
fn speed_factor_leaves_the_players_own_moves_to_the_client() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    press(&mut w, knight, 1, Action::Attack);
    assert_eq!(w.self_state(knight).unwrap().speed_factor, 1.0);
    // The server still slows the walk while the slash locks.
    let before = state(&w, knight).x;
    w.queue_input(knight, MoveInput { seq: 2, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::None });
    w.tick();
    let lock_move = kit(ClassId::Knight).attack.lock_move;
    assert!((state(&w, knight).x - before - PLAYER_SPEED * TICK_DT * lock_move).abs() < 1e-4);

    let rogue = join(&mut w, ClassId::Rogue, 30.0, 0.0, 0.0);
    press(&mut w, rogue, 1, Action::Dodge);
    w.tick();
    assert_eq!(w.self_state(rogue).unwrap().speed_factor, 1.0, "mid-roll");
}

#[test]
fn an_action_tells_how_long_its_maker_is_locked() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    press(&mut w, knight, 1, Action::Skill2);
    let lock = w.drain_events().into_iter().find_map(|e| match e {
        Event::Action { id, lock, .. } if id == knight => Some(lock),
        _ => None,
    });
    assert_eq!(lock, Some(kit(ClassId::Knight).skills[1].lock));
}

#[test]
fn shots_and_bursts_name_who_made_them() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    press(&mut w, ranger, 1, Action::Attack);
    run(&mut w, 0.4);
    let knight = join(&mut w, ClassId::Knight, 40.0, 0.0, 0.0);
    press(&mut w, knight, 1, Action::Skill2);
    run(&mut w, 0.4);
    let events = w.drain_events();
    assert!(events.iter().any(|e| matches!(e, Event::Shot { owner, .. } if *owner == ranger)), "{events:?}");
    assert!(events.iter().any(|e| matches!(e, Event::Burst { owner, .. } if *owner == knight)), "{events:?}");
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fightworld-game --test responsiveness`
Expected: FAIL to compile: `motion`, `volley`, `Motion`, `Volley`, `action_seq`, `lock` and `owner` do not exist.

- [ ] **Step 3: Extend the protocol**

In `crates/protocol/src/lib.rs`, after the `Area` enum, add:

```rust
/// How a move carries the one who makes it, starting when its wind-up ends.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum Motion {
    /// Pushed `distance` along the move's direction over `duration` seconds.
    Dash { distance: f32, duration: f32 },
    /// Put down `distance` ahead at once; walls stop it as they stop a walk.
    Teleport { distance: f32 },
}

/// The projectiles a move fires when its wind-up ends, fanned evenly from -spread to +spread radians.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Volley {
    pub kind: ProjectileKind,
    pub count: u8,
    pub spread: f32,
    pub speed: f32,
    pub range: f32,
}
```

Replace `SkillInfo` with:

```rust
/// One entry of a class's kit, for the skill bar and for predicting the move: attack, three skills, dodge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SkillInfo {
    pub name: String,
    pub cost: f32,
    pub cooldown: f32,
    /// The level at which it can be used.
    pub unlock_level: u32,
    /// Seconds from the press until the move takes effect.
    pub windup: f32,
    /// Seconds from the press until another move can start.
    pub lock: f32,
    /// Walking speed multiplier while locked.
    pub lock_move: f32,
    pub anim: Anim,
    /// Hits hard; the client's cue table must agree.
    pub heavy: bool,
    pub motion: Option<Motion>,
    pub volley: Option<Volley>,
}
```

In `SelfState`, replace the `speed_factor` doc comment and add `action_seq` as the last field:

```rust
    /// Multiplier on walking speed from statuses: 0 while stunned, rooted or dead. The lock and
    /// dash of the player's own move are left out; the client predicts those.
    pub speed_factor: f32,
```

```rust
    /// The input `seq` that started the player's current or latest move; 0 before the first.
    pub action_seq: u32,
```

In `Event`, add `lock` to `Action` after `windup`, `owner` to `Shot` after `id`, and `owner` to `Burst` first:

```rust
    /// A fighter started a move; its effect comes `windup` seconds later along (dir_x, dir_z),
    /// and it can act again `lock` seconds after the start.
    Action {
        id: EntityId,
        anim: Anim,
        skill: SkillRef,
        windup: f32,
        lock: f32,
        area: Option<Area>,
        dir_x: f32,
        dir_z: f32,
    },
```

```rust
    /// A projectile left (x, z) in a straight line; clients move it themselves. `owner` fired it,
    /// or deployed the turret that did.
    Shot {
        id: u32,
        owner: EntityId,
        kind: ProjectileKind,
```

```rust
    /// An area effect went off around (x, z); `owner` made it.
    Burst {
        owner: EntityId,
        x: f32,
        z: f32,
        radius: f32,
    },
```

Update the protocol's own tests to the new shapes:
- In `server_msg_round_trips`, add `action_seq: 0,` to the `SelfState`; in `snapshot_carries_the_players_own_state`, add `action_seq: 4,`.
- In `events_round_trip`, add `lock: 0.45,` to the first `Event::Action`, `lock: 1.2,` to the second, `owner: 1,` to the `Event::Shot`, and append `Event::Burst { owner: 1, x: 0.0, z: 0.0, radius: 3.6 },` to the list.
- In `inventory_and_catalogue_round_trip`, replace the kit entry with:

```rust
                kit: vec![SkillInfo {
                    name: "Slash".into(),
                    cost: 0.0,
                    cooldown: 0.7,
                    unlock_level: 1,
                    windup: 0.25,
                    lock: 0.45,
                    lock_move: 0.4,
                    anim: Anim::Slash,
                    heavy: false,
                    motion: None,
                    volley: None,
                }],
```

and add this test to the module:

```rust
    #[test]
    fn kit_entries_carry_motion_and_volleys_tagged_by_type() {
        let blink = SkillInfo {
            name: "Blink".into(),
            cost: 20.0,
            cooldown: 8.0,
            unlock_level: 6,
            windup: 0.0,
            lock: 0.15,
            lock_move: 1.0,
            anim: Anim::Cast,
            heavy: false,
            motion: Some(Motion::Teleport { distance: 9.0 }),
            volley: None,
        };
        let fan = SkillInfo {
            name: "Knife Fan".into(),
            motion: None,
            volley: Some(Volley { kind: ProjectileKind::Knife, count: 5, spread: 0.44, speed: 24.0, range: 12.0 }),
            ..blink.clone()
        };
        let msg = ServerMsg::Welcome {
            your_id: 1,
            tick_rate: 20,
            player_speed: 7.0,
            max_resource: 100.0,
            kit: vec![blink, fan],
            items: vec![],
        };
        assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
        let dash = serde_json::to_value(Motion::Dash { distance: 5.0, duration: 0.25 }).unwrap();
        assert_eq!(dash["type"], "Dash");
    }
```

- [ ] **Step 4: Fill the facts in the game**

In `crates/game/src/combat/defs.rs`, change the import to `use fightworld_protocol::{Anim, Area, ClassId, DeployableKind, Motion, ProjectileKind, Volley};` and add after `area()`:

```rust
/// How the move carries its maker, for clients to predict; `None` for moves that stay put.
pub fn motion(effect: &Effect) -> Option<Motion> {
    match *effect {
        Effect::Dash { distance, duration, .. } => Some(Motion::Dash { distance, duration }),
        Effect::Teleport { distance } => Some(Motion::Teleport { distance }),
        _ => None,
    }
}

/// What the move fires, for clients to draw before the server's shots arrive.
pub fn volley(effect: &Effect) -> Option<Volley> {
    match *effect {
        Effect::Shots { count, spread, shot } => {
            Some(Volley { kind: shot.kind, count, spread, speed: shot.speed, range: shot.range })
        }
        _ => None,
    }
}
```

In `crates/game/src/world/fighter.rs` `begin`, add `lock: def.lock,` after `windup: def.windup,` in the `Event::Action` it pushes.

In `crates/game/src/world/combat.rs`:
- `Effect::Nova` arm: `self.events.push(Event::Burst { owner, x, z, radius });`
- the trap arm of `step_deployables`: `self.events.push(Event::Burst { owner, x, z, radius: TRAP_RADIUS });`
- `fire`: `self.events.push(Event::Shot { id, owner, kind: shot.kind, x, z, dir_x, dir_z, speed: shot.speed, range: shot.range });`

In `crates/game/src/world/mod.rs`:
- import `motion` and `volley`: `use crate::combat::defs::{DODGE, SKILL_UNLOCK_LEVELS, kit, motion, volley};`
- add to `Pilot`, after `last_input_seq`:

```rust
    /// The input that started this player's current or latest move.
    action_seq: u32,
```

- in `crates/game/src/world/leaving.rs`, add `action_seq: 0,` to the `Pilot { .. }` literal.
- in `step_player`, replace the `match start_action(..)` and the buffered block with:

```rust
            match start_action(f, id, &input, events) {
                Start::Started => {
                    f.buffered = None;
                    pilot.action_seq = input.seq;
                }
                // A held attack repeats by itself; only skills and the dodge are worth remembering.
                Start::Busy if input.action != Action::Attack => f.buffered = Some((input, ACTION_BUFFER_SECONDS)),
                _ => {}
            }
        }
        // A press made while busy starts as soon as the character is free, if that is soon.
        if let Some((input, left)) = f.buffered.take() {
            let left = left - TICK_DT;
            if left > 0.0 {
                match start_action(f, id, &input, events) {
                    Start::Started => pilot.action_seq = input.seq,
                    Start::Busy => f.buffered = Some((input, left)),
                    Start::Refused => {}
                }
            }
        }
```

- in `self_state`:

```rust
            // The player's own lock and dash are the client's to predict.
            speed_factor: if f.alive() { f.statuses.speed_factor() } else { 0.0 },
```

and add `action_seq: pilot.action_seq,` as the last field.
- in `kit_info`, build the full entry:

```rust
            .map(|(s, unlock_level)| SkillInfo {
                name: s.name.to_string(),
                cost: s.cost,
                cooldown: s.cooldown,
                unlock_level,
                windup: s.windup,
                lock: s.lock,
                lock_move: s.lock_move,
                anim: s.anim,
                heavy: s.heavy,
                motion: motion(&s.effect),
                volley: volley(&s.effect),
            })
```

Adjust the two existing tests:
- `crates/game/tests/combat.rs` in `dodge_moves_the_player_and_avoids_damage`, replace the `speed_factor` assertion with
  `assert_eq!(w.self_state(rogue).unwrap().speed_factor, 1.0, "the roll is the client's to predict, not a slow");`
- `crates/game/tests/balance.rs` `ready`: add `action_seq: 0,` to the `SelfState`.

- [ ] **Step 5: Run the game and protocol tests**

Run: `cargo test -p fightworld-protocol && cargo test -p fightworld-game`
Expected: PASS. The protocol run rewrites `client/src/protocol/` (new `Motion.ts` and `Volley.ts`; `SkillInfo.ts`, `SelfState.ts`, `Event.ts` change).

- [ ] **Step 6: Check `action_seq` over the socket**

In `crates/server/tests/bots.rs`, add to `Bot` a field `acked: u32` ("the latest input the server has acknowledged"), initialised to `0` in `join`, and set it in `learn`:

```rust
            ServerMsg::Snapshot { last_input_seq, you, entities, .. } => {
                self.snapshots += 1;
                self.acked = last_input_seq;
                self.you = Some(you);
                self.seen = entities.into_iter().map(|e| (e.id, e)).collect();
            }
```

Add to `impl Bot`:

```rust
    /// Presses `action` standing still and looking along +Z; returns the input's seq.
    async fn press(&mut self, action: Action) -> u32 {
        self.seq += 1;
        let seq = self.seq;
        self.send(&ClientMsg::Input { seq, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action }).await;
        seq
    }
```

and the test:

```rust
#[tokio::test]
async fn the_snapshot_names_the_press_that_started_the_players_move() {
    let server = common::start(Config::for_tests()).await;
    let mut ada = Bot::join(&server, "Ada", ClassId::Knight).await;
    ada.until("a snapshot", |b| b.you.is_some()).await;
    // A new character is level 1 and Skill 3 unlocks at 6: refused, yet acknowledged.
    let refused = ada.press(Action::Skill3).await;
    ada.until("the refused press acknowledged", |b| b.acked >= refused).await;
    assert_ne!(ada.you.as_ref().unwrap().action_seq, refused);
    let swing = ada.press(Action::Attack).await;
    ada.until("the swing acknowledged", |b| b.acked >= swing).await;
    assert_eq!(ada.you.as_ref().unwrap().action_seq, swing);
}
```

Run: `cargo test -p fightworld-server --test bots the_snapshot_names`
Expected: PASS.

- [ ] **Step 7: Keep the client compiling**

In `client/src/game/game.ts`, the `LevelUp` case builds a burst; give it its owner:

```ts
          effects?.handle({ type: "Burst", owner: event.id, x: entity.x, z: entity.z, radius: 2.5 });
```

Run: `cd client && npm run typecheck && npm test`
Expected: PASS.

- [ ] **Step 8: Full Rust checks and commit**

Run: `cargo fmt && cargo clippy --workspace --all-targets && cargo test --workspace`
Expected: PASS, no warnings.

```bash
git add crates client/src/protocol client/src/game/game.ts
git commit -m "Tell the client what it needs to predict its own moves"
```

---

### Task 2: The shared motion fixture

**Files:**
- Modify: `crates/game/src/map.rs` (`add_rock`)
- Modify: `crates/game/Cargo.toml` (dev-dependency)
- Create: `crates/game/tests/motion_fixture.rs`
- Create (generated): `client/src/game/__fixtures__/motion.json`

**Interfaces:**
- Consumes: `World::kit_info` with timing, motion and volley (Task 1).
- Produces: `WorldMap::add_rock(&mut self, x: f32, z: f32, r: f32)`; the fixture JSON, read by Tasks 3 and 5:

```json
{
  "colliders": [[x, z, r], ...],
  "dt": 0.05, "kits": { "Knight": [SkillInfo, ...], ... },
  "player_radius": 0.5, "radius": 60.0,
  "scenarios": [
    { "class": "Rogue", "facing": 0.0, "name": "dodge sideways", "x": -20.0, "z": -20.0,
      "steps": [ { "action": "Dodge", "aim": [0.0, 1.0], "move": [1.0, 0.0], "started": [4], "x": .., "z": .. } ] }
  ],
  "speed": 7.0
}
```

`x`, `z` are the player's position after that step's tick; `started` lists the kit slots whose `Action` the server sent that tick (a buffered press shows up on the tick it starts).

- [ ] **Step 1: Add the obstacle helper**

In `crates/game/src/map.rs`, import `Circle` (`use crate::collision::{Circle, ColliderGrid};`) and add to `impl WorldMap`:

```rust
    /// Puts a solid rock of radius `r` at (x, z), after everything already standing. For tests and tools.
    pub fn add_rock(&mut self, x: f32, z: f32, r: f32) {
        self.placements.push(Placement { model: 0, x, z, rot: 0.0, scale: 1.0, collider: r });
        self.colliders.insert(Circle { x, z, r });
    }
```

In `crates/game/Cargo.toml`, add:

```toml
[dev-dependencies]
serde_json = "1.0.151"
```

- [ ] **Step 2: Write the fixture test**

Create `crates/game/tests/motion_fixture.rs`:

```rust
//! The shared motion fixture: how the server moves a player through rolls, leaps, blinks, locks
//! and a buffered press, tick by tick. client/src/game/motion.test.ts replays it through the
//! client's predictor and must land within 0.01 m. Regenerate with UPDATE_FIXTURES=1 after an
//! intended rule change.

use fightworld_game::map::{PLAYER_RADIUS, WorldMap};
use fightworld_game::movement::{PLAYER_SPEED, TICK_DT};
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{Action, Appearance, ClassId, Event, SkillRef};
use serde_json::{Value, json};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../client/src/game/__fixtures__/motion.json");
const RADIUS: f32 = 60.0;
const ROCK: (f32, f32, f32) = (0.0, 8.0, 1.5);

const N: (f32, f32) = (0.0, 1.0);
const E: (f32, f32) = (1.0, 0.0);
const S: (f32, f32) = (0.0, -1.0);
const STILL: (f32, f32) = (0.0, 0.0);

#[derive(Clone, Copy)]
struct Step {
    mv: (f32, f32),
    aim: (f32, f32),
    action: Action,
}

struct Scenario {
    name: &'static str,
    class: ClassId,
    x: f32,
    z: f32,
    steps: Vec<Step>,
}

fn walk(n: usize, mv: (f32, f32), aim: (f32, f32)) -> Vec<Step> {
    vec![Step { mv, aim, action: Action::None }; n]
}

fn press(mv: (f32, f32), aim: (f32, f32), action: Action) -> Vec<Step> {
    vec![Step { mv, aim, action }]
}

fn scenario(name: &'static str, class: ClassId, x: f32, z: f32, parts: Vec<Vec<Step>>) -> Scenario {
    Scenario { name, class, x, z, steps: parts.concat() }
}

/// Every press here is one the server starts, at once or from its buffer: the client only
/// predicts presses it expects to start, so refusals have no place in this fixture.
fn scenarios() -> Vec<Scenario> {
    use ClassId::{Barbarian, Knight, Mage, Ranger, Rogue};
    let (attack, leap_or_stab, blink, dodge) = (Action::Attack, Action::Skill1, Action::Skill3, Action::Dodge);
    vec![
        scenario("dodge sideways", Rogue, -20.0, -20.0, vec![walk(3, N, N), press(E, N, dodge), walk(12, E, N)]),
        scenario("dodge where the player faces", Knight, -20.0, 0.0, vec![press(STILL, N, dodge), walk(10, STILL, N)]),
        scenario("dodge into a rock", Rogue, 0.0, 3.0, vec![press(N, N, dodge), walk(10, STILL, N)]),
        scenario("dodge at the world's edge", Ranger, 57.0, 0.0, vec![press(E, E, dodge), walk(10, E, E)]),
        scenario("leap chop", Barbarian, 20.0, -20.0, vec![press(STILL, N, leap_or_stab), walk(16, N, N)]),
        scenario("dash stab", Rogue, 20.0, 0.0, vec![press(STILL, E, leap_or_stab), walk(14, N, E)]),
        scenario("blink in the open", Mage, -20.0, 20.0, vec![press(STILL, E, blink), walk(6, E, E)]),
        scenario("blink into a rock", Mage, 0.0, 0.0, vec![press(STILL, N, blink), walk(6, STILL, N)]),
        scenario("walk slowed by a swing", Knight, -30.0, 10.0, vec![press(E, E, attack), walk(14, E, E)]),
        scenario(
            "dodge pressed during a swing",
            Knight,
            30.0,
            30.0,
            vec![press(STILL, N, attack), walk(4, STILL, N), press(S, N, dodge), walk(14, S, N)],
        ),
    ]
}

fn map() -> WorldMap {
    let mut map = WorldMap::empty(RADIUS);
    map.add_rock(ROCK.0, ROCK.1, ROCK.2);
    map
}

/// Plays a scenario on a fresh world: the rows of the fixture, and how many presses started.
fn play(s: &Scenario) -> (Value, usize) {
    let mut w = World::new(map());
    let id = w.add_player("P", Appearance { class: s.class, color_scheme: 0, show_headgear: true, show_back: true });
    w.set_level(id, 6);
    w.place(id, s.x, s.z, 0.0);
    w.end_protection(id);
    w.drain_events();
    let mut rows = Vec::new();
    let mut starts = 0;
    for (i, step) in s.steps.iter().enumerate() {
        w.queue_input(
            id,
            MoveInput {
                seq: i as u32 + 1,
                move_x: step.mv.0,
                move_z: step.mv.1,
                aim_x: step.aim.0,
                aim_z: step.aim.1,
                action: step.action,
            },
        );
        w.tick();
        let started: Vec<u8> = w
            .drain_events()
            .into_iter()
            .filter_map(|e| match e {
                Event::Action { id: who, skill: SkillRef::Class { slot, .. }, .. } if who == id => Some(slot),
                _ => None,
            })
            .collect();
        starts += started.len();
        let me = w.states().into_iter().find(|e| e.id == id).unwrap();
        rows.push(json!({
            "move": [step.mv.0, step.mv.1],
            "aim": [step.aim.0, step.aim.1],
            "action": step.action,
            "x": me.x,
            "z": me.z,
            "started": started,
        }));
    }
    let scenario = json!({ "name": s.name, "class": s.class, "x": s.x, "z": s.z, "facing": 0.0, "steps": rows });
    (scenario, starts)
}

fn fixture() -> String {
    let colliders: Vec<[f32; 3]> =
        map().placements.iter().filter(|p| p.collider > 0.0).map(|p| [p.x, p.z, p.collider]).collect();
    let kits: serde_json::Map<String, Value> = ClassId::ALL
        .iter()
        .map(|&class| (class.name().to_string(), serde_json::to_value(World::kit_info(class)).unwrap()))
        .collect();
    let scenarios: Vec<Value> = scenarios().iter().map(|s| play(s).0).collect();
    let json = json!({
        "dt": TICK_DT,
        "speed": PLAYER_SPEED,
        "radius": RADIUS,
        "player_radius": PLAYER_RADIUS,
        "colliders": colliders,
        "kits": kits,
        "scenarios": scenarios,
    });
    serde_json::to_string_pretty(&json).unwrap() + "\n"
}

#[test]
fn every_scripted_press_starts() {
    for s in scenarios() {
        let presses = s.steps.iter().filter(|step| step.action != Action::None).count();
        assert_eq!(play(&s).1, presses, "{}: a press was refused or lost", s.name);
    }
}

#[test]
fn the_rock_and_the_edge_stop_what_they_should() {
    let end = |name: &str| {
        let s = scenarios().into_iter().find(|s| s.name == name).unwrap();
        let (value, _) = play(&s);
        let last = value["steps"].as_array().unwrap().last().unwrap().clone();
        (last["x"].as_f64().unwrap() as f32, last["z"].as_f64().unwrap() as f32)
    };
    let stop = ROCK.1 - ROCK.2 - PLAYER_RADIUS;
    assert!((end("dodge into a rock").1 - stop).abs() < 0.05, "the roll goes through the rock");
    assert!((end("blink into a rock").1 - stop).abs() < 0.05, "the blink goes through the rock");
    assert!((end("dodge at the world's edge").0 - RADIUS).abs() < 0.05, "the roll leaves the world");
}

#[test]
fn motion_fixture_is_current() {
    let json = fixture();
    if std::env::var("UPDATE_FIXTURES").is_ok() {
        std::fs::create_dir_all(std::path::Path::new(FIXTURE).parent().unwrap()).unwrap();
        std::fs::write(FIXTURE, &json).unwrap();
    }
    let committed = std::fs::read_to_string(FIXTURE).expect("run with UPDATE_FIXTURES=1");
    assert!(committed == json, "client/src/game/__fixtures__/motion.json is stale: run with UPDATE_FIXTURES=1");
}
```

- [ ] **Step 3: Run it to see it fail**

Run: `cargo test -p fightworld-game --test motion_fixture`
Expected: `every_scripted_press_starts` and `the_rock_and_the_edge_stop_what_they_should` PASS; `motion_fixture_is_current` FAILS with "run with UPDATE_FIXTURES=1" (no file yet). If `every_scripted_press_starts` fails, a scenario presses something the server refuses or drops; fix the scenario, not the rule.

- [ ] **Step 4: Write the fixture and check it**

Run: `UPDATE_FIXTURES=1 cargo test -p fightworld-game --test motion_fixture && cargo test -p fightworld-game --test motion_fixture`
Expected: both PASS; `client/src/game/__fixtures__/motion.json` exists. Open it and confirm the "dodge pressed during a swing" steps show `"started": [0]` on the first step and `"started": [4]` several steps after the dodge was pressed (the buffer).

- [ ] **Step 5: Commit**

Run: `cargo fmt && cargo clippy --workspace --all-targets`

```bash
git add crates/game client/src/game/__fixtures__/motion.json
git commit -m "Write the server's motion as a fixture the client must match"
```

---

### Task 3: The client mirrors its own moves

**Files:**
- Modify: `client/src/game/prediction.ts`
- Modify: `client/src/game/prediction.test.ts` (one assertion)
- Create: `client/src/game/motion.test.ts`
- Modify: `client/src/game/game.ts` (predictor construction and `applyLocal` call)

**Interfaces:**
- Consumes: `SkillInfo`, `Motion` (Task 1); the fixture (Task 2).
- Produces (in `client/src/game/prediction.ts`):
  - `interface MoveDef { windup: number; lock: number; lockMove: number; motion: Motion | null }`
  - `function moveDef(skill: SkillInfo): MoveDef`
  - `interface Press { seq: number; slot: number; moveX: number; moveZ: number; def: MoveDef }`
  - `const SLOT_ATTACK = 0`, `const SLOT_DODGE = 4`, `const BUFFER_SECONDS = 0.3`
  - `interface MotionState { facing; lock; lockMove; lockSeq; pending; dash; buffered }` and `const STILL: MotionState`
  - `function tickPlayer(env, at, state, input: StepInput, speed, walk, dt): { pos: Vec2; state: MotionState; started: Press[] }`
  - `Predictor`: `constructor(env, speed, dt, start: Vec2, facing = 0)`; `state: MotionState`; `applyLocal(moveX, moveZ, aimX = 0, aimZ = 0, press: { slot: number; def: MoveDef } | null = null): { seq: number; started: Press[] }`; `cancel(seq: number): void`; `interrupt(): void`; `speedFactor` keeps its name and now means the server's status multiplier.

- [ ] **Step 1: Write the failing tests**

Create `client/src/game/motion.test.ts`:

```ts
import { describe, expect, it } from "vitest";
// Written by crates/game/tests/motion_fixture.rs (motion_fixture_is_current).
import fixture from "./__fixtures__/motion.json";
import type { SkillInfo } from "../protocol/SkillInfo";
import { TAVERN } from "../world/tavernFixture";
import { type MoveDef, type MoveEnv, Predictor, moveDef } from "./prediction";

const SLOTS: Record<string, number> = { Attack: 0, Skill1: 1, Skill2: 2, Skill3: 3, Dodge: 4 };
const KITS = fixture.kits as unknown as Record<string, SkillInfo[]>;

const fixtureEnv: MoveEnv = {
  radius: fixture.radius,
  playerRadius: fixture.player_radius,
  colliders: fixture.colliders.map(([x, z, r]) => ({ x: x!, z: z!, r: r! })),
  creeks: [],
  wadeHalfWidth: 3.5,
  wadeSpeedFactor: 0.55,
  tavern: TAVERN,
  bridges: [],
};

function field(radius: number): MoveEnv {
  return { radius, playerRadius: 0.5, colliders: [], creeks: [], wadeHalfWidth: 3.5, wadeSpeedFactor: 0.55, tavern: TAVERN, bridges: [] };
}

const DODGE: MoveDef = { windup: 0, lock: 0.25, lockMove: 0, motion: { type: "Dash", distance: 5, duration: 0.25 } };
const SWING: MoveDef = { windup: 0.25, lock: 0.45, lockMove: 0.4, motion: null };

describe("the shared motion fixture", () => {
  for (const scenario of fixture.scenarios) {
    it(`moves as the server does: ${scenario.name}`, () => {
      const kit = KITS[scenario.class]!;
      const p = new Predictor(fixtureEnv, fixture.speed, fixture.dt, { x: scenario.x, z: scenario.z }, scenario.facing);
      scenario.steps.forEach((step, i) => {
        const slot = SLOTS[step.action];
        const press = slot === undefined ? null : { slot, def: moveDef(kit[slot]!) };
        const { started } = p.applyLocal(step.move[0]!, step.move[1]!, step.aim[0]!, step.aim[1]!, press);
        expect(started.map((s) => s.slot), `${scenario.name}, step ${i}: started`).toEqual(step.started);
        expect(Math.abs(p.pos.x - step.x), `${scenario.name}, step ${i}: x ${p.pos.x} vs ${step.x}`).toBeLessThan(0.01);
        expect(Math.abs(p.pos.z - step.z), `${scenario.name}, step ${i}: z ${p.pos.z} vs ${step.z}`).toBeLessThan(0.01);
      });
    });
  }

  it("covers rolls, a leap, a dash, blinks, a lock, a rock, the edge and a buffered press", () => {
    expect(fixture.scenarios.length).toBeGreaterThanOrEqual(10);
    expect(fixture.scenarios.map((s) => s.name)).toContain("dodge pressed during a swing");
  });
});

describe("predicting the player's own moves", () => {
  it("rolls where the player faces when not walking", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    const { started } = p.applyLocal(0, 0, 0, 1, { slot: 4, def: DODGE });
    expect(started.map((s) => s.seq)).toEqual([1]);
    for (let i = 0; i < 6; i++) p.applyLocal(0, 0, 0, 1);
    expect(p.pos.z).toBeCloseTo(5);
    expect(p.pos.x).toBeCloseTo(0);
  });

  it("carries an acknowledged roll on from where the server puts the player", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(0, 0, 0, 1, { slot: 4, def: DODGE });
    p.applyLocal(0, 0, 0, 1);
    p.applyLocal(0, 0, 0, 1);
    expect(p.pos.z).toBeCloseTo(2);
    p.reconcile({ x: 0.3, z: 1 }, 2);
    expect(p.pos.x).toBeCloseTo(0.3);
    expect(p.pos.z).toBeCloseTo(2);
  });

  it("undoes a refused roll", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(0, 0, 0, 1, { slot: 4, def: DODGE });
    p.applyLocal(0, 0, 0, 1);
    p.applyLocal(0, 0, 0, 1);
    p.cancel(1);
    p.reconcile({ x: 0, z: 0 }, 1);
    expect(p.pos).toEqual({ x: 0, z: 0 });
    expect(p.state.dash).toBeNull();
    expect(p.state.lock).toBe(0);
  });

  it("stops a roll when the player is stunned", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(0, 0, 0, 1, { slot: 4, def: DODGE });
    p.applyLocal(0, 0, 0, 1);
    p.interrupt();
    p.reconcile({ x: 0, z: 1 }, 2);
    p.applyLocal(0, 0, 0, 1);
    p.applyLocal(0, 0, 0, 1);
    expect(p.pos.z).toBeCloseTo(1);
  });

  it("a door ends a roll, as the server's door interrupts", () => {
    // Rolling south into the tavern entrance: through the door, then no more roll inside.
    const p = new Predictor(field(250), 7, 0.05, { x: TAVERN.entrance.x, z: -18.5 }, Math.PI);
    p.applyLocal(0, -1, 0, -1, { slot: 4, def: DODGE });
    for (let i = 0; i < 6; i++) p.applyLocal(0, 0, 0, -1);
    expect(p.pos).toEqual({ x: TAVERN.entrance.to_x, z: TAVERN.entrance.to_z });
    expect(p.state.dash).toBeNull();
  });

  it("a press while busy waits, then starts when the swing's lock ends", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    const starts: number[] = [];
    for (let i = 0; i < 12; i++) {
      const press = i === 0 ? { slot: 0, def: SWING } : i === 5 ? { slot: 4, def: DODGE } : null;
      for (const s of p.applyLocal(0, 0, 0, 1, press).started) starts.push(i, s.seq);
    }
    // The swing on step 0 (seq 1); the dodge pressed on step 5 (seq 6) starts on step 9.
    expect(starts).toEqual([0, 1, 9, 6]);
  });

  it("a held attack is not remembered while busy", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    const starts: number[] = [];
    for (let i = 0; i < 12; i++) {
      if (p.applyLocal(0, 0, 0, 1, { slot: 0, def: SWING }).started.length > 0) starts.push(i);
    }
    expect(starts).toEqual([0, 9]);
  });

  it("walks at the swing's lock speed while it locks", () => {
    const p = new Predictor(field(100), 7, 0.05, { x: 0, z: 0 });
    p.applyLocal(1, 0, 1, 0, { slot: 0, def: SWING });
    const x = p.pos.x;
    p.applyLocal(1, 0, 1, 0);
    expect(p.pos.x - x).toBeCloseTo(7 * 0.05 * 0.4);
  });
});
```

In `client/src/game/prediction.test.ts`, the first `Predictor` test now reads the seq from the result:

```ts
    expect(p.applyLocal(1, 0).seq).toBe(1);
    expect(p.applyLocal(1, 0).seq).toBe(2);
```

- [ ] **Step 2: Run them to see them fail**

Run: `cd client && npx vitest run src/game/motion.test.ts src/game/prediction.test.ts`
Expected: FAIL: `moveDef`, `MoveDef`, `state`, `cancel`, `interrupt` do not exist; `applyLocal` returns a number.

- [ ] **Step 3: Write the motion mirror**

In `client/src/game/prediction.ts`, add to the imports:

```ts
import type { Motion } from "../protocol/Motion";
import type { SkillInfo } from "../protocol/SkillInfo";
```

After `stepPosition`, add:

```ts
/** What the client needs of a kit move to predict it. */
export interface MoveDef {
  windup: number;
  lock: number;
  lockMove: number;
  motion: Motion | null;
}

export function moveDef(skill: SkillInfo): MoveDef {
  return { windup: skill.windup, lock: skill.lock, lockMove: skill.lock_move, motion: skill.motion };
}

/** A press the client expects the server to start, now or once the current move ends. */
export interface Press {
  /** The input that carried it. */
  seq: number;
  /** As in `SelfState.cooldowns`: 0 attack, 1-3 skills, 4 dodge. */
  slot: number;
  /** That input's walking direction; a dodge rolls this way. */
  moveX: number;
  moveZ: number;
  def: MoveDef;
}

export const SLOT_ATTACK = 0;
export const SLOT_DODGE = 4;
/** ACTION_BUFFER_SECONDS in crates/game/src/world/mod.rs. */
export const BUFFER_SECONDS = 0.3;

/** The player's own move as the server runs it: Fighter's lock, pending wind-up, dash and buffered press. */
export interface MotionState {
  /** Where the character faces (0 looks along +Z). */
  facing: number;
  lock: number;
  lockMove: number;
  /** The press whose lock is running. */
  lockSeq: number;
  pending: { seq: number; left: number; motion: Motion | null; facing: number } | null;
  dash: { seq: number; dirX: number; dirZ: number; speed: number; left: number } | null;
  buffered: { press: Press; left: number } | null;
}

export const STILL: MotionState = { facing: 0, lock: 0, lockMove: 1, lockSeq: 0, pending: null, dash: null, buffered: null };

/** One input step: where the player walks and looks, and the press it carries, if the client predicts one. */
export interface StepInput {
  moveX: number;
  moveZ: number;
  aimX: number;
  aimZ: number;
  press: Press | null;
}

// The server keeps its timers in f32; rounding the same way makes a lock end on the same tick.
const f32 = Math.fround;

const busy = (s: MotionState) => s.lock > 0 || s.pending !== null || s.dash !== null;

/** What Fighter::interrupt loses: the wind-up, the dash and the remembered press. */
const stopped = (s: MotionState): MotionState => ({ ...s, pending: null, dash: null, buffered: null });

/** Mirrors inn::use_door: a doorway moves the player, turns them, and interrupts their move. */
function throughDoor(env: MoveEnv, pos: Vec2, s: MotionState): { pos: Vec2; state: MotionState } {
  const door = passage(env.tavern, pos.x, pos.z);
  if (!door) return { pos, state: s };
  return { pos: { x: door.to_x, z: door.to_z }, state: { ...stopped(s), facing: door.to_facing } };
}

/** Mirrors fighter::begin once the client has checked everything but being busy. */
function begin(s: MotionState, press: Press): MotionState {
  const d = sanitizeDir(press.moveX, press.moveZ);
  const facing = press.slot === SLOT_DODGE && (d.x !== 0 || d.z !== 0) ? Math.atan2(d.x, d.z) : s.facing;
  return {
    ...s,
    lock: f32(press.def.lock),
    lockMove: press.def.lockMove,
    lockSeq: press.seq,
    pending: { seq: press.seq, left: f32(press.def.windup), motion: press.def.motion, facing },
  };
}

/**
 * One server tick of the player's own movement: World::step_player for one input, then the
 * player's part of fighter::advance_actions and of World::apply for Effect::Dash and
 * Effect::Teleport. `walk` is the server's speed_factor (statuses only).
 */
export function tickPlayer(
  env: MoveEnv,
  at: Vec2,
  state: MotionState,
  input: StepInput,
  speed: number,
  walk: number,
  dt: number,
): { pos: Vec2; state: MotionState; started: Press[] } {
  const tick = f32(dt);
  const started: Press[] = [];
  let s: MotionState = { ...state, lock: Math.max(f32(state.lock - tick), 0) };
  const aim = Math.hypot(input.aimX, input.aimZ);
  if (Number.isFinite(aim) && aim > 1e-4 && s.dash === null) s.facing = Math.atan2(input.aimX, input.aimZ);
  const factor = s.dash !== null ? 0 : walk * (s.lock > 0 ? s.lockMove : 1);
  let door = throughDoor(env, stepPosition(env, at, input.moveX, input.moveZ, speed * factor, dt), s);
  let pos = door.pos;
  s = door.state;

  const press = input.press;
  if (press) {
    if (!busy(s)) {
      s = { ...begin(s, press), buffered: null };
      started.push(press);
    } else if (press.slot !== SLOT_ATTACK) {
      // A held attack repeats by itself; only skills and the dodge are remembered.
      s = { ...s, buffered: { press, left: f32(BUFFER_SECONDS) } };
    }
  }
  if (s.buffered) {
    const kept = s.buffered.press;
    const left = f32(s.buffered.left - tick);
    s = { ...s, buffered: null };
    if (left > 0) {
      if (busy(s)) s = { ...s, buffered: { press: kept, left } };
      else {
        s = begin(s, kept);
        started.push(kept);
      }
    }
  }

  if (s.dash) {
    const dash = s.dash;
    pos = stepPosition(env, pos, dash.dirX, dash.dirZ, dash.speed, dt);
    const left = f32(dash.left - tick);
    s = { ...s, dash: left <= 1e-4 ? null : { ...dash, left } };
  }
  let due: MotionState["pending"] = null;
  if (s.pending) {
    const left = f32(s.pending.left - tick);
    if (left <= 1e-4) {
      due = s.pending;
      s = { ...s, pending: null };
    } else s = { ...s, pending: { ...s.pending, left } };
  }
  door = throughDoor(env, pos, s);
  pos = door.pos;
  s = door.state;

  if (due?.motion) {
    const dirX = Math.sin(due.facing);
    const dirZ = Math.cos(due.facing);
    if (due.motion.type === "Dash") {
      const { distance, duration } = due.motion;
      s = { ...s, dash: { seq: due.seq, dirX, dirZ, speed: f32(distance / duration), left: f32(duration) } };
    } else {
      // Walked in unit steps, as on the server, so walls stop a blink the way they stop a walk.
      let left = f32(due.motion.distance);
      while (left > 0) {
        const stride = Math.min(left, 1);
        pos = stepPosition(env, pos, dirX, dirZ, stride, 1);
        left = f32(left - stride);
      }
    }
  }
  return { pos, state: s, started };
}

/** Loses what came of presses the server refused. */
function forget(s: MotionState, refused: ReadonlySet<number>): MotionState {
  if (refused.size === 0) return s;
  return {
    ...s,
    ...(refused.has(s.lockSeq) ? { lock: 0, lockMove: 1 } : {}),
    pending: s.pending && refused.has(s.pending.seq) ? null : s.pending,
    dash: s.dash && refused.has(s.dash.seq) ? null : s.dash,
    buffered: s.buffered && refused.has(s.buffered.press.seq) ? null : s.buffered,
  };
}
```

- [ ] **Step 4: Teach the predictor to replay moves**

In the same file, replace `interface PendingInput { .. }` and the `Predictor` class with:

```ts
interface PendingInput extends StepInput {
  seq: number;
  /** The move as predicted after this input. */
  after: MotionState;
}

/** Corrections at least this large are teleports: show them at once. */
const SNAP_DISTANCE = 6;
/** How quickly a small correction is eased in, per second. */
const EASE_RATE = 14;
/** Refused presses older than this many inputs can no longer matter. */
const REFUSED_MEMORY = 100;

export class Predictor {
  pos: Vec2;
  /** The server's walking multiplier from statuses (SelfState.speed_factor). */
  speedFactor = 1;
  /** The player's own move as predicted after the latest input. */
  state: MotionState;
  private prev: Vec2;
  /** What is shown minus what is true; shrinks to zero so corrections do not pop. */
  private offset: Vec2 = { x: 0, z: 0 };
  private pending: PendingInput[] = [];
  /** The move as predicted after the latest input the server has acknowledged. */
  private acked: MotionState;
  /** Presses the server refused; whatever they started is forgotten on replay. */
  private refused = new Set<number>();
  private seq = 0;
  private env: MoveEnv;
  private speed: number;
  private dt: number;

  constructor(env: MoveEnv, speed: number, dt: number, start: Vec2, facing = 0) {
    this.env = env;
    this.speed = speed;
    this.dt = dt;
    this.pos = start;
    this.prev = start;
    this.state = { ...STILL, facing };
    this.acked = this.state;
  }

  private tick(pos: Vec2, state: MotionState, input: StepInput) {
    return tickPlayer(this.env, pos, state, input, this.speed, this.speedFactor, this.dt);
  }

  /**
   * Applies one fixed step locally and returns its sequence number and the presses that started
   * on it. `press` is a move the client has checked the server will accept once the player is free.
   */
  applyLocal(
    moveX: number,
    moveZ: number,
    aimX = 0,
    aimZ = 0,
    press: { slot: number; def: MoveDef } | null = null,
  ): { seq: number; started: Press[] } {
    this.seq += 1;
    const seq = this.seq;
    const input: StepInput = { moveX, moveZ, aimX, aimZ, press: press ? { seq, slot: press.slot, moveX, moveZ, def: press.def } : null };
    const t = this.tick(this.pos, this.state, input);
    this.pending.push({ ...input, seq, after: t.state });
    this.prev = this.pos;
    this.pos = t.pos;
    this.state = t.state;
    // A door moves us hundreds of units: show the arrival, not a slide across the map.
    if (Math.hypot(this.pos.x - this.prev.x, this.pos.z - this.prev.z) >= SNAP_DISTANCE) {
      this.prev = this.pos;
      this.offset = { x: 0, z: 0 };
    }
    return { seq, started: t.started };
  }

  /** The server refused the press made with input `seq`: the next reconcile forgets its move. */
  cancel(seq: number): void {
    this.refused.add(seq);
  }

  /** A stun or death: the move in progress and any remembered press are lost, as Fighter::interrupt does. */
  interrupt(): void {
    this.acked = stopped(this.acked);
    for (const p of this.pending) p.after = stopped(p.after);
    this.state = stopped(this.state);
  }

  /** Rebases on the server position and replays inputs it has not processed yet. */
  reconcile(serverPos: Vec2, lastSeq: number): void {
    const done = this.pending.filter((p) => p.seq <= lastSeq);
    if (done.length > 0) this.acked = done[done.length - 1]!.after;
    this.pending = this.pending.filter((p) => p.seq > lastSeq);
    this.refused = new Set([...this.refused].filter((seq) => seq > lastSeq - REFUSED_MEMORY));
    this.acked = forget(this.acked, this.refused);
    let pos = serverPos;
    let state = this.acked;
    for (const p of this.pending) {
      const press = p.press && !this.refused.has(p.press.seq) ? p.press : null;
      const t = this.tick(pos, state, { ...p, press });
      pos = t.pos;
      state = t.state;
      p.after = state;
    }
    this.state = state;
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

Remove the now-duplicated `SNAP_DISTANCE` and `EASE_RATE` constants above the old class, and the old `step` method (its door handling now lives in `throughDoor`).

- [ ] **Step 5: Keep the game compiling**

In `client/src/game/game.ts`, in the `Snapshot` case, construct the predictor facing the way the server says:

```ts
            if (!predictor) predictor = new Predictor(env, speed, dt, { x: e.x, z: e.z }, e.facing);
```

and in the fixed-step loop send the aim along so the mirror turns as the server does:

```ts
      const { seq } = predictor.applyLocal(move.x, move.z, aim.x, aim.z);
```

- [ ] **Step 6: Run the tests**

Run: `cd client && npx vitest run src/game/motion.test.ts src/game/prediction.test.ts && npm run typecheck`
Expected: PASS. If a fixture step is off, compare the step's position against the Rust order in `World::step_player` (walk, door, press, buffer, dash, wind-up, door, dash start or teleport) before touching tolerances.

- [ ] **Step 7: Commit**

```bash
git add client/src/game
git commit -m "Predict the player's own rolls, leaps, blinks and locks"
```

---

### Task 4: Deciding, confirming and refusing predicted moves

**Files:**
- Create: `client/src/game/actions.ts`, `client/src/game/actions.test.ts`

**Interfaces:**
- Consumes: `Press`, `BUFFER_SECONDS`, `moveDef` (Task 3); `SelfState`, `SkillInfo`, `Action` (Task 1); `FLAG` (`client/src/ui/status.ts`).
- Produces (in `client/src/game/actions.ts`):
  - `const REFUSAL_WAIT_SECONDS = BUFFER_SECONDS + 0.1`
  - `function slotOf(action: Action): number | null`
  - `function blowAt(skill: SkillInfo): number` (wind-up plus a dash's duration)
  - `interface SelfView { you: SelfState; flags: number; age: number; inRoom: boolean }`
  - `interface Prediction { seq; slot; at; ackedAt: number | null; confirmed: boolean; heard: boolean }`
  - `class ActionPredictor { latest: number; constructor(kit: SkillInfo[]); allows(slot, view, now): boolean; cooldowns(you: SelfState, age: number, now: number): number[]; started(press: Press, now: number): void; heard(slot: number): boolean; snapshot(lastSeq: number, actionSeq: number, now: number): Prediction[] }`. Times `now`/`at` are `performance.now()` milliseconds; `age` is seconds.

- [ ] **Step 1: Write the failing tests**

Create `client/src/game/actions.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import type { SelfState } from "../protocol/SelfState";
import type { SkillInfo } from "../protocol/SkillInfo";
import { FLAG } from "../ui/status";
import { ActionPredictor, REFUSAL_WAIT_SECONDS, type SelfView, blowAt, slotOf } from "./actions";
import { type Press, moveDef } from "./prediction";

function skill(over: Partial<SkillInfo> = {}): SkillInfo {
  return {
    name: "Swing",
    cost: 0,
    cooldown: 1,
    unlock_level: 1,
    windup: 0.25,
    lock: 0.45,
    lock_move: 0.4,
    anim: "Slash",
    heavy: false,
    motion: null,
    volley: null,
    ...over,
  };
}

const KIT: SkillInfo[] = [
  skill(),
  skill({ name: "Bash", cost: 25, cooldown: 7 }),
  skill({ name: "Spin", cost: 35, cooldown: 9, unlock_level: 3 }),
  skill({ name: "Blink", cost: 20, cooldown: 8, unlock_level: 6, windup: 0, motion: { type: "Teleport", distance: 9 } }),
  skill({ name: "Dodge", cost: 20, cooldown: 1.2, windup: 0, lock: 0.25, lock_move: 0, motion: { type: "Dash", distance: 5, duration: 0.25 } }),
];

function you(over: Partial<SelfState> = {}): SelfState {
  return { resource: 100, cooldowns: [0, 0, 0, 0, 0], speed_factor: 1, level: 6, xp: 0, xp_next: 100, potion_cooldown: 0, action_seq: 0, ...over };
}

function view(over: Partial<SelfView> = {}): SelfView {
  return { you: you(), flags: 0, age: 0, inRoom: false, ...over };
}

function press(seq: number, slot: number): Press {
  return { seq, slot, moveX: 0, moveZ: 0, def: moveDef(KIT[slot]!) };
}

describe("deciding whether a press can start", () => {
  it("allows a ready move", () => {
    expect(new ActionPredictor(KIT).allows(1, view(), 0)).toBe(true);
  });

  it("refuses what the server would refuse", () => {
    const a = new ActionPredictor(KIT);
    expect(a.allows(3, view({ you: you({ level: 5 }) }), 0), "not unlocked").toBe(false);
    expect(a.allows(1, view({ you: you({ cooldowns: [0, 2, 0, 0, 0] }) }), 0), "cooling down").toBe(false);
    expect(a.allows(1, view({ you: you({ resource: 24 }) }), 0), "unaffordable").toBe(false);
    for (const flag of [FLAG.dead, FLAG.stunned, FLAG.staggered]) expect(a.allows(0, view({ flags: flag }), 0)).toBe(false);
    expect(a.allows(4, view({ flags: FLAG.rooted }), 0), "rooted dodge").toBe(false);
    expect(a.allows(0, view({ flags: FLAG.rooted }), 0), "rooted swing").toBe(true);
    expect(a.allows(0, view({ inRoom: true }), 0), "in the tavern").toBe(false);
    expect(a.allows(9, view(), 0), "no such slot").toBe(false);
  });

  it("counts time since the snapshot against a cooldown", () => {
    const a = new ActionPredictor(KIT);
    expect(a.allows(1, view({ you: you({ cooldowns: [0, 0.5, 0, 0, 0] }), age: 0.6 }), 0)).toBe(true);
  });

  it("counts its own predictions until the server reports them", () => {
    const a = new ActionPredictor(KIT);
    a.started(press(1, 1), 0);
    expect(a.allows(1, view(), 100), "on its predicted cooldown").toBe(false);
    expect(a.allows(2, view({ you: you({ resource: 50 }) }), 100), "50 less 25 is short of 35").toBe(false);
    expect(a.cooldowns(you(), 0, 1000)[1]).toBeCloseTo(6);
  });
});

describe("hearing back from the server", () => {
  it("swallows the Action of a predicted move once, and plays one it did not predict", () => {
    const a = new ActionPredictor(KIT);
    a.started(press(1, 0), 0);
    expect(a.heard(0)).toBe(true);
    expect(a.heard(0)).toBe(false);
    expect(a.heard(4)).toBe(false);
  });

  it("takes held-attack swings in order", () => {
    const a = new ActionPredictor(KIT);
    a.started(press(1, 0), 0);
    expect(a.heard(0)).toBe(true);
    a.started(press(15, 0), 700);
    expect(a.snapshot(14, 1, 750)).toEqual([]);
    expect(a.heard(0)).toBe(true);
    expect(a.snapshot(15, 15, 800)).toEqual([]);
    expect(a.heard(0)).toBe(false);
  });

  it("rolls back a press the server never started", () => {
    const a = new ActionPredictor(KIT);
    a.started(press(3, 1), 0);
    expect(a.snapshot(3, 0, 50), "it may still be in the server's buffer").toEqual([]);
    const refused = a.snapshot(3, 0, 50 + REFUSAL_WAIT_SECONDS * 1000);
    expect(refused.map((p) => p.seq)).toEqual([3]);
    expect(a.cooldowns(you(), 0, 500)[1], "the cooldown snaps back").toBe(0);
    expect(a.allows(1, view(), 500)).toBe(true);
    expect(a.snapshot(4, 0, 2000)).toEqual([]);
  });

  it("does not roll back a press the server started late from its buffer", () => {
    const a = new ActionPredictor(KIT);
    a.started(press(3, 4), 0);
    expect(a.snapshot(3, 0, 50)).toEqual([]);
    expect(a.snapshot(5, 3, 150)).toEqual([]);
    expect(a.snapshot(9, 3, 1000)).toEqual([]);
  });

  it("knows whether a refused press is the latest", () => {
    const a = new ActionPredictor(KIT);
    a.started(press(1, 1), 0);
    a.snapshot(1, 0, 50);
    a.started(press(5, 4), 100);
    a.heard(4);
    const refused = a.snapshot(5, 5, 50 + REFUSAL_WAIT_SECONDS * 1000);
    expect(refused.map((p) => p.seq)).toEqual([1]);
    expect(a.latest).toBe(5);
  });
});

describe("move timing", () => {
  it("lands a dash's blow after the dash", () => {
    expect(blowAt(KIT[0]!)).toBeCloseTo(0.25);
    expect(blowAt(KIT[4]!)).toBeCloseTo(0.25);
    expect(blowAt(skill({ windup: 0.1, motion: { type: "Dash", distance: 7, duration: 0.3 } }))).toBeCloseTo(0.4);
    expect(blowAt(KIT[3]!)).toBe(0);
  });

  it("maps actions to kit slots", () => {
    expect(["None", "Attack", "Skill1", "Skill2", "Skill3", "Dodge"].map((a) => slotOf(a as never))).toEqual([null, 0, 1, 2, 3, 4]);
  });
});
```

- [ ] **Step 2: Run them to see them fail**

Run: `cd client && npx vitest run src/game/actions.test.ts`
Expected: FAIL: cannot resolve `./actions`.

- [ ] **Step 3: Write the module**

Create `client/src/game/actions.ts`:

```ts
import type { Action } from "../protocol/Action";
import type { SelfState } from "../protocol/SelfState";
import type { SkillInfo } from "../protocol/SkillInfo";
import { FLAG } from "../ui/status";
import { BUFFER_SECONDS, type Press } from "./prediction";

/**
 * After a snapshot acknowledges a press, how long to wait for it to start before calling it
 * refused: the server may hold it in its buffer meanwhile.
 */
export const REFUSAL_WAIT_SECONDS = BUFFER_SECONDS + 0.1;
/** A confirmed prediction whose Action never arrives is forgotten after this long (ms). */
const FORGET_MS = 2000;
/** While any of these is set, the server starts nothing. */
const HELD = FLAG.dead | FLAG.stunned | FLAG.staggered;

const SLOTS: Record<Action, number | null> = { None: null, Attack: 0, Skill1: 1, Skill2: 2, Skill3: 3, Dodge: 4 };

/** The kit slot an action presses, as in `SelfState.cooldowns`. */
export function slotOf(action: Action): number | null {
  return SLOTS[action];
}

/** Seconds from the press until the move's blow lands: after the wind-up, and after a dash. */
export function blowAt(skill: SkillInfo): number {
  return skill.windup + (skill.motion?.type === "Dash" ? skill.motion.duration : 0);
}

/** What the client knows of its own character, for deciding whether a press can start. */
export interface SelfView {
  you: SelfState;
  /** Our own snapshot flags. */
  flags: number;
  /** Seconds since `you` arrived. */
  age: number;
  inRoom: boolean;
}

export interface Prediction {
  /** The input that carried the press. */
  seq: number;
  slot: number;
  /** When it started on this client (ms). */
  at: number;
  /** When a snapshot first acknowledged its input (ms). */
  ackedAt: number | null;
  /** The server started it: its Action was heard, or `action_seq` named it. */
  confirmed: boolean;
  /** Its Action has been heard, and was not replayed. */
  heard: boolean;
}

/** The player's predicted moves: whether a press may start, and what became of each. */
export class ActionPredictor {
  /** The input seq of the latest predicted move; rolling back anything older leaves its clip alone. */
  latest = 0;
  private kit: SkillInfo[];
  private predictions: Prediction[] = [];

  constructor(kit: SkillInfo[]) {
    this.kit = kit;
  }

  /** Not yet in the server's numbers: the cooldown and cost still have to be counted here. */
  private unreported(p: Prediction): boolean {
    return p.ackedAt === null || !p.confirmed;
  }

  private cooldown(slot: number, you: SelfState, age: number, now: number): number {
    let left = Math.max(0, (you.cooldowns[slot] ?? 0) - age);
    const skill = this.kit[slot];
    if (!skill) return left;
    for (const p of this.predictions) {
      if (p.slot === slot && this.unreported(p)) left = Math.max(left, skill.cooldown - (now - p.at) / 1000);
    }
    return left;
  }

  /**
   * Whether the server will start `slot`, now or once the current move ends: everything
   * fighter::begin and start_action check except being busy, which the predictor's mirror handles.
   */
  allows(slot: number, view: SelfView, now: number): boolean {
    const skill = this.kit[slot];
    if (!skill || view.inRoom || (view.flags & HELD) !== 0) return false;
    if (view.you.level < skill.unlock_level) return false;
    if (skill.motion !== null && (view.flags & FLAG.rooted) !== 0) return false;
    if (this.cooldown(slot, view.you, view.age, now) > 0) return false;
    const spent = this.predictions.filter((p) => this.unreported(p)).reduce((sum, p) => sum + (this.kit[p.slot]?.cost ?? 0), 0);
    return view.you.resource - spent >= skill.cost;
  }

  /** Seconds left on each slot, counting moves the server has not reported yet; for the skill bar. */
  cooldowns(you: SelfState, age: number, now: number): number[] {
    return you.cooldowns.map((_, slot) => this.cooldown(slot, you, age, now));
  }

  started(press: Press, now: number): void {
    this.predictions.push({ seq: press.seq, slot: press.slot, at: now, ackedAt: null, confirmed: false, heard: false });
    this.latest = press.seq;
  }

  /** The server says our character started the move in `slot`. True if it was predicted: do not replay it. */
  heard(slot: number): boolean {
    const p = this.predictions.find((q) => q.slot === slot && !q.heard);
    if (!p) return false;
    p.heard = true;
    p.confirmed = true;
    return true;
  }

  /** A snapshot arrived: confirms what `action_seq` names and returns the presses the server refused, oldest first. */
  snapshot(lastSeq: number, actionSeq: number, now: number): Prediction[] {
    for (const p of this.predictions) {
      if (p.ackedAt === null && p.seq <= lastSeq) p.ackedAt = now;
      if (p.seq === actionSeq) p.confirmed = true;
    }
    const refused = this.predictions.filter(
      (p) => !p.confirmed && p.ackedAt !== null && now - p.ackedAt >= REFUSAL_WAIT_SECONDS * 1000,
    );
    this.predictions = this.predictions.filter(
      (p) => !refused.includes(p) && !(p.confirmed && p.ackedAt !== null && (p.heard || now - p.at >= FORGET_MS)),
    );
    return refused;
  }
}
```

- [ ] **Step 4: Run the tests**

Run: `cd client && npx vitest run src/game/actions.test.ts && npm run typecheck`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add client/src/game/actions.ts client/src/game/actions.test.ts
git commit -m "Decide which presses to predict and notice the ones the server refused"
```

---

### Task 5: Clips land their blow on time

**Files:**
- Modify: `client/src/render/clips.ts`
- Create: `client/src/render/clips.test.ts`
- Modify: `client/src/render/entityView.ts`, `client/src/render/characters.ts`
- Modify: `client/src/feel/cues.test.ts`
- Modify: `client/src/game/game.ts` (the `Action` case)

**Interfaces:**
- Consumes: the fixture's `kits` (Task 2); `Event.Action.lock` (Task 1).
- Produces:
  - In `clips.ts`: `const CONTACT: Record<string, number>`, `const DEFAULT_CONTACT = 0.4`, `const MIN_RATE = 0.5`, `const MAX_RATE = 4`, `interface Pace { before: number; after: number; contactAt: number }`, `function actionPace(duration: number, contact: number, hitAt: number, lock: number): Pace`.
  - `EntityView.playAction(anim: Anim, hitAt: number, lock: number): void` and `EntityView.cancelAction(): void`.

- [ ] **Step 1: Write the failing tests**

Create `client/src/render/clips.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { CONTACT, LARGE_ACTIONS, MAX_RATE, MEDIUM_ACTIONS, MIN_RATE, actionPace } from "./clips";

describe("action pacing", () => {
  it("lands the contact frame on the blow and ends the clip with the lock", () => {
    const pace = actionPace(1.0, 0.4, 0.25, 0.45);
    expect(pace.contactAt).toBeCloseTo(0.4);
    expect(pace.contactAt / pace.before).toBeCloseTo(0.25);
    expect(pace.contactAt / pace.before + (1.0 - pace.contactAt) / pace.after).toBeCloseTo(0.45);
  });

  it("plays a move with no wind-up evenly over its lock", () => {
    const pace = actionPace(1.0, 0.2, 0, 0.5);
    expect(pace.before).toBeCloseTo(2);
    expect(pace.after).toBeCloseTo(2);
  });

  it("plays evenly when the blow lands as the lock ends", () => {
    const pace = actionPace(1.0, 0.3, 0.25, 0.25);
    expect(pace.before).toBeCloseTo(4);
    expect(pace.after).toBeCloseTo(4);
  });

  it("keeps clips from blurring or crawling", () => {
    expect(actionPace(3, 0.5, 0.1, 0.2).before).toBe(MAX_RATE);
    expect(actionPace(0.2, 0.5, 1.0, 2.0).before).toBe(MIN_RATE);
  });

  it("knows where the blow lands in every action clip of both rigs", () => {
    for (const name of new Set([...Object.values(MEDIUM_ACTIONS), ...Object.values(LARGE_ACTIONS)])) {
      expect(CONTACT[name], name).toBeGreaterThan(0);
      expect(CONTACT[name], name).toBeLessThan(1);
    }
  });
});
```

In `client/src/feel/cues.test.ts`, replace the hand-written `HEAVY_SLOTS` table with the server's own markers. Add the imports:

```ts
// Written by crates/game/tests/motion_fixture.rs: every class's kit as the server sends it.
import motion from "../game/__fixtures__/motion.json";
import type { SkillInfo } from "../protocol/SkillInfo";
```

delete `HEAVY_SLOTS`, add `const KITS = motion.kits as unknown as Record<ClassId, SkillInfo[]>;`, and in "shakes for exactly the heavy moves" replace the class assertion with:

```ts
        expect(cue.shake > 0, `${cls} slot ${slot}`).toBe(KITS[cls][slot]!.heavy);
```

renaming the test to "shakes for exactly the moves the server calls heavy".

- [ ] **Step 2: Run them to see them fail**

Run: `cd client && npx vitest run src/render/clips.test.ts src/feel/cues.test.ts`
Expected: `clips.test.ts` FAILS (`CONTACT`, `actionPace`, `MIN_RATE`, `MAX_RATE` missing); `cues.test.ts` PASSES (the table already agrees with the server).

- [ ] **Step 3: Write the pacing table and function**

Append to `client/src/render/clips.ts`:

```ts
/**
 * Where the blow lands in each action clip, as a fraction of its length. Looks only, judged by
 * eye: the server decides when a move takes effect, and the clip is paced to agree.
 */
export const CONTACT: Record<string, number> = {
  Melee_1H_Attack_Slice_Diagonal: 0.4,
  Melee_1H_Attack_Chop: 0.45,
  Melee_2H_Attack_Spin: 0.45,
  Melee_1H_Attack_Stab: 0.4,
  Melee_Block: 0.3,
  Ranged_Bow_Release: 0.25,
  Ranged_2H_Shoot: 0.2,
  Ranged_Magic_Shoot: 0.35,
  Ranged_Magic_Spellcasting: 0.5,
  Throw: 0.45,
  Dodge_Forward: 0.15,
  Melee_1H_Slash: 0.45,
  Melee_2H_Attack: 0.5,
  Melee_2H_Slam: 0.55,
  Melee_1H_Stab: 0.4,
  Melee_Unarmed_Punch: 0.4,
};
export const DEFAULT_CONTACT = 0.4;
/** Clips never play slower or faster than this. */
export const MIN_RATE = 0.5;
export const MAX_RATE = 4;
/** A phase shorter than this is too short to pace on its own. */
const MIN_PHASE = 0.05;

/** How fast an action clip plays before and after its contact frame (clip seconds in). */
export interface Pace {
  before: number;
  after: number;
  contactAt: number;
}

/**
 * Paces a clip of `duration` seconds whose blow is `contact` of the way in, so the blow shows
 * `hitAt` seconds after the start and the clip ends at `lock`. Without room for two phases the
 * whole clip plays evenly over the lock.
 */
export function actionPace(duration: number, contact: number, hitAt: number, lock: number): Pace {
  const contactAt = duration * contact;
  const fit = (clipSeconds: number, seconds: number) => Math.min(MAX_RATE, Math.max(MIN_RATE, clipSeconds / seconds));
  if (hitAt < MIN_PHASE || lock - hitAt < MIN_PHASE) {
    const rate = fit(duration, Math.max(lock, MIN_PHASE));
    return { before: rate, after: rate, contactAt };
  }
  return { before: fit(contactAt, hitAt), after: fit(duration - contactAt, lock - hitAt), contactAt };
}
```

- [ ] **Step 4: Pace the views**

In `client/src/render/entityView.ts`, replace the `playAction` declaration with:

```ts
  /** Plays a one-off action over the idle or run, paced so its blow shows `hitAt` seconds in and it ends at `lock`. */
  playAction(anim: Anim, hitAt: number, lock: number): void;
  /** Blends a predicted action the server refused back to the idle or run. */
  cancelAction(): void;
```

In `client/src/render/characters.ts`:
- import `CONTACT`, `DEFAULT_CONTACT` and `actionPace` from `./clips` alongside the existing names;
- delete `MAX_ACTION_SECONDS` and add `const CANCEL_FADE = 0.1;`
- add a field after `overlay`:

```ts
  /** The action clip's speed after its contact frame, applied once it gets there. */
  private pace: { action: THREE.AnimationAction; contactAt: number; after: number } | null = null;
```

- replace `overlayWith`, `playAction` and add `cancelAction`:

```ts
  private overlayWith(name: string, fade: number, timeScale: number): THREE.AnimationAction | null {
    const clip = this.clips.get(name);
    if (!clip) return null;
    const action = this.mixer.clipAction(clip);
    action.setLoop(THREE.LoopOnce, 1);
    action.clampWhenFinished = true;
    action.timeScale = timeScale;
    (this.overlay ?? this.base).fadeOut(fade);
    action.reset().fadeIn(fade).play();
    this.overlay = action;
    this.pace = null;
    return action;
  }

  playAction(anim: Anim, hitAt: number, lock: number): void {
    if (this.dead) return;
    const name = this.actions[anim];
    const clip = this.clips.get(name);
    if (!clip) return;
    const pace = actionPace(clip.duration, CONTACT[name] ?? DEFAULT_CONTACT, hitAt, lock);
    const action = this.overlayWith(name, QUICK_FADE, pace.before);
    if (action && pace.after !== pace.before) this.pace = { action, contactAt: pace.contactAt, after: pace.after };
  }

  cancelAction(): void {
    if (this.dead || !this.overlay) return;
    this.overlay.fadeOut(CANCEL_FADE);
    this.base.reset().fadeIn(CANCEL_FADE).play();
    this.overlay = null;
    this.pace = null;
  }
```

- in `setDead`, call `this.overlayWith(DEATH, FADE, 1);` and in `react`, `this.overlayWith("Hit_A", QUICK_FADE, 1);`
- in `update`, after `this.mixer.update(play);`:

```ts
    if (this.pace && this.pace.action.time >= this.pace.contactAt) {
      this.pace.action.timeScale = this.pace.after;
      this.pace = null;
    }
```

In `client/src/game/game.ts`, the `Action` case paces every fighter's clip by what the server said:

```ts
      case "Action":
        entities.get(event.id)?.view.playAction(event.anim, event.windup, event.lock);
        break;
```

- [ ] **Step 5: Run the tests and checks**

Run: `cd client && npm run typecheck && npm test`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add client/src/render client/src/feel/cues.test.ts client/src/game/game.ts
git commit -m "Pace action clips so the blow lands when the server says it does"
```

---

### Task 6: Other fighters' events wait for their bodies

**Files:**
- Create: `client/src/game/eventDelay.ts`, `client/src/game/eventDelay.test.ts`

**Interfaces:**
- Consumes: `Event` with `Shot.owner`, `Burst.owner` (Task 1).
- Produces: `function playsNow(event: Event, me: number, myShots: ReadonlySet<number>): boolean`; `class EventDelay { constructor(delayMs: number); push(event: Event, now: number): void; take(now: number): Event[] }`.

- [ ] **Step 1: Write the failing tests**

Create `client/src/game/eventDelay.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import type { Event } from "../protocol/Event";
import { EventDelay, playsNow } from "./eventDelay";

const ME = 7;

const action = (id: number): Event => ({
  type: "Action",
  id,
  anim: "Slash",
  skill: { type: "Class", class: "Knight", slot: 0 },
  windup: 0.25,
  lock: 0.45,
  area: null,
  dir_x: 0,
  dir_z: 1,
});
const damage = (target: number, attacker: number | null): Event => ({
  type: "Damage",
  target,
  attacker,
  source: null,
  flags: 0,
  amount: 5,
  x: 0,
  z: 0,
});
const shot = (id: number, owner: number): Event => ({
  type: "Shot",
  id,
  owner,
  kind: "Arrow",
  x: 0,
  z: 0,
  dir_x: 0,
  dir_z: 1,
  speed: 30,
  range: 28,
});

describe("which events wait for the interpolated bodies", () => {
  it("plays what is about the player at once and holds the rest", () => {
    const mine = new Set([40]);
    expect(playsNow(action(ME), ME, mine)).toBe(true);
    expect(playsNow(action(3), ME, mine)).toBe(false);
    expect(playsNow(damage(ME, 3), ME, mine), "hit by someone").toBe(true);
    expect(playsNow(damage(3, ME), ME, mine), "our own hit").toBe(true);
    expect(playsNow(damage(3, 4), ME, mine)).toBe(false);
    expect(playsNow(damage(3, null), ME, mine)).toBe(false);
    expect(playsNow({ type: "Healed", target: ME, amount: 4, x: 0, z: 0 }, ME, mine)).toBe(true);
    expect(playsNow({ type: "Healed", target: 3, amount: 4, x: 0, z: 0 }, ME, mine)).toBe(false);
    expect(playsNow(shot(41, ME), ME, mine)).toBe(true);
    expect(playsNow(shot(41, 3), ME, mine)).toBe(false);
    expect(playsNow({ type: "ShotEnded", id: 40, x: 0, z: 0, burst: 0 }, ME, mine)).toBe(true);
    expect(playsNow({ type: "ShotEnded", id: 41, x: 0, z: 0, burst: 0 }, ME, mine)).toBe(false);
    expect(playsNow({ type: "Burst", owner: ME, x: 0, z: 0, radius: 3 }, ME, mine)).toBe(true);
    expect(playsNow({ type: "Burst", owner: 3, x: 0, z: 0, radius: 3 }, ME, mine)).toBe(false);
    expect(playsNow({ type: "Died", id: 3, killer: null }, ME, mine), "deaths are not delayed").toBe(true);
    expect(playsNow({ type: "DropGone", id: 9 }, ME, mine)).toBe(true);
  });
});

describe("EventDelay", () => {
  it("holds events for the delay, then hands them over oldest first", () => {
    const delay = new EventDelay(100);
    delay.push(action(1), 1000);
    delay.push(action(2), 1030);
    expect(delay.take(1099)).toEqual([]);
    expect(delay.take(1100)).toEqual([action(1)]);
    delay.push(action(3), 1110);
    expect(delay.take(1500)).toEqual([action(2), action(3)]);
    expect(delay.take(2000)).toEqual([]);
  });
});
```

- [ ] **Step 2: Run them to see them fail**

Run: `cd client && npx vitest run src/game/eventDelay.test.ts`
Expected: FAIL: cannot resolve `./eventDelay`.

- [ ] **Step 3: Write the module**

Create `client/src/game/eventDelay.ts`:

```ts
import type { Event } from "../protocol/Event";

/**
 * Whether an event plays as soon as it arrives: it is about this client's own character, which
 * is drawn in the present. Other fighters are drawn in the past, so their moves, hits, heals,
 * shots and bursts wait until the interpolated timeline reaches them.
 */
export function playsNow(event: Event, me: number, myShots: ReadonlySet<number>): boolean {
  switch (event.type) {
    case "Action":
      return event.id === me;
    case "Damage":
      return event.target === me || event.attacker === me;
    case "Healed":
      return event.target === me;
    case "Shot":
      return event.owner === me;
    case "ShotEnded":
      return myShots.has(event.id);
    case "Burst":
      return event.owner === me;
    default:
      return true;
  }
}

/** Events held back by a fixed delay, handed over in arrival order. */
export class EventDelay {
  private queue: { due: number; event: Event }[] = [];
  private delayMs: number;

  constructor(delayMs: number) {
    this.delayMs = delayMs;
  }

  push(event: Event, now: number): void {
    this.queue.push({ due: now + this.delayMs, event });
  }

  /** The events whose time has come, oldest first. */
  take(now: number): Event[] {
    let n = 0;
    while (n < this.queue.length && this.queue[n]!.due <= now) n += 1;
    return this.queue.splice(0, n).map((held) => held.event);
  }
}
```

- [ ] **Step 4: Run the tests**

Run: `cd client && npx vitest run src/game/eventDelay.test.ts && npm run typecheck`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add client/src/game/eventDelay.ts client/src/game/eventDelay.test.ts
git commit -m "Hold other fighters' events until their bodies get there"
```

---

### Task 7: Your own projectiles leave at once

**Files:**
- Create: `client/src/render/ownShots.ts`, `client/src/render/ownShots.test.ts`
- Modify: `client/src/render/effects.ts`
- Modify: `client/src/game/game.ts` (`effects?.handle` calls pass `myId`)

**Interfaces:**
- Consumes: `Volley`, `Event.Shot.owner` (Task 1).
- Produces:
  - In `ownShots.ts`: `MUZZLE = 0.8`, `ORPHAN_SECONDS = 0.3`, `FADE_SECONDS = 0.15`, `ADOPT_SECONDS = 0.08`, `MATCH_ANGLE = 0.35`; `function volleyDirs(facing: number, count: number, spread: number): { x: number; z: number }[]`; `interface Waiting { kind: ProjectileKind; dirX: number; dirZ: number; dropped: boolean }`; `function matchShot(waiting: readonly Waiting[], kind: ProjectileKind, dirX: number, dirZ: number): number`.
  - `Effects.handle(event: Event, me: number)`, `Effects.launchOwn(seq: number, volley: Volley, x: number, z: number, facing: number)`, `Effects.dropOwn(seq: number)`.

- [ ] **Step 1: Write the failing tests**

Create `client/src/render/ownShots.test.ts`:

```ts
import { describe, expect, it } from "vitest";
import { MATCH_ANGLE, type Waiting, matchShot, volleyDirs } from "./ownShots";

const along = (angle: number) => ({ dirX: Math.sin(angle), dirZ: Math.cos(angle) });

describe("a volley's directions", () => {
  it("fires one shot straight ahead", () => {
    const [only] = volleyDirs(0.5, 1, 0.3);
    expect(only!.x).toBeCloseTo(Math.sin(0.5));
    expect(only!.z).toBeCloseTo(Math.cos(0.5));
  });

  it("fans evenly from -spread to +spread, as the server's Shots effect does", () => {
    const dirs = volleyDirs(0, 5, 0.44);
    expect(dirs).toHaveLength(5);
    expect(Math.atan2(dirs[0]!.x, dirs[0]!.z)).toBeCloseTo(-0.44);
    expect(Math.atan2(dirs[2]!.x, dirs[2]!.z)).toBeCloseTo(0);
    expect(Math.atan2(dirs[4]!.x, dirs[4]!.z)).toBeCloseTo(0.44);
  });
});

describe("handing a predicted shot to the server's", () => {
  const arrow = (angle: number, dropped = false): Waiting => ({ kind: "Arrow", ...along(angle), dropped });

  it("picks the waiting shot of the same kind closest in direction", () => {
    const waiting = [arrow(-0.35), arrow(0), arrow(0.35)];
    expect(matchShot(waiting, "Arrow", along(0.33).dirX, along(0.33).dirZ)).toBe(2);
    expect(matchShot(waiting, "Arrow", along(-0.02).dirX, along(-0.02).dirZ)).toBe(1);
  });

  it("claims nothing of another kind, too far off, or dropped", () => {
    expect(matchShot([arrow(0)], "Knife", 0, 1)).toBe(-1);
    expect(matchShot([arrow(0)], "Arrow", along(MATCH_ANGLE + 0.1).dirX, along(MATCH_ANGLE + 0.1).dirZ)).toBe(-1);
    expect(matchShot([arrow(0, true)], "Arrow", 0, 1)).toBe(-1);
    expect(matchShot([], "Arrow", 0, 1)).toBe(-1);
  });

  it("gives a tie to the oldest", () => {
    expect(matchShot([arrow(0), arrow(0)], "Arrow", 0, 1)).toBe(0);
  });
});
```

- [ ] **Step 2: Run them to see them fail**

Run: `cd client && npx vitest run src/render/ownShots.test.ts`
Expected: FAIL: cannot resolve `./ownShots`.

- [ ] **Step 3: Write the helpers**

Create `client/src/render/ownShots.ts`:

```ts
import type { ProjectileKind } from "../protocol/ProjectileKind";

/** How far in front of the character projectiles appear: MUZZLE in crates/game/src/world/combat.rs. */
export const MUZZLE = 0.8;
/** A predicted shot the server has not claimed by now fades away. */
export const ORPHAN_SECONDS = 0.3;
export const FADE_SECONDS = 0.15;
/** A claimed shot slides onto the server's path over this long. */
export const ADOPT_SECONDS = 0.08;
/** The server's shot must fly within this angle (radians) of a predicted one to claim it. */
export const MATCH_ANGLE = 0.35;

/** Directions of a volley's projectiles, fanned as World::apply fires Effect::Shots. */
export function volleyDirs(facing: number, count: number, spread: number): { x: number; z: number }[] {
  return Array.from({ length: count }, (_, i) => {
    const offset = count > 1 ? -spread + (2 * spread * i) / (count - 1) : 0;
    return { x: Math.sin(facing + offset), z: Math.cos(facing + offset) };
  });
}

/** A predicted shot waiting for the server's. */
export interface Waiting {
  kind: ProjectileKind;
  dirX: number;
  dirZ: number;
  /** Its move was refused; it only fades. */
  dropped: boolean;
}

/**
 * The waiting shot a server shot of `kind` flying along (dirX, dirZ) claims: the same kind,
 * closest in direction and within MATCH_ANGLE, the oldest on a tie; -1 for none.
 */
export function matchShot(waiting: readonly Waiting[], kind: ProjectileKind, dirX: number, dirZ: number): number {
  let best = -1;
  let bestAngle = Number.POSITIVE_INFINITY;
  waiting.forEach((w, i) => {
    if (w.dropped || w.kind !== kind) return;
    const angle = Math.acos(Math.max(-1, Math.min(1, w.dirX * dirX + w.dirZ * dirZ)));
    if (angle <= MATCH_ANGLE && angle < bestAngle) {
      best = i;
      bestAngle = angle;
    }
  });
  return best;
}
```

- [ ] **Step 4: Draw own shots early in `Effects`**

In `client/src/render/effects.ts`:

Imports:

```ts
import type { Volley } from "../protocol/Volley";
import { ADOPT_SECONDS, FADE_SECONDS, MUZZLE, ORPHAN_SECONDS, matchShot, volleyDirs } from "./ownShots";
```

Replace `interface Flying` with:

```ts
interface Flying {
  mesh: THREE.Mesh;
  x: number;
  z: number;
  dirX: number;
  dirZ: number;
  speed: number;
  left: number;
  /** Drawn this far off its path, easing away over `blend` seconds after a predicted shot is claimed. */
  offX: number;
  offZ: number;
  blend: number;
}

/** A projectile launched for the player's predicted move, waiting for the server's. */
interface OwnShot extends Flying {
  seq: number;
  kind: ProjectileKind;
  travelled: number;
  age: number;
  /** Seconds of fading left, once it fades. */
  fading: number | null;
  dropped: boolean;
}

type ShotEvent = Extract<Event, { type: "Shot" }>;
```

Add a field `private own: OwnShot[] = [];` and these methods; change `handle` to take `me` and use them:

```ts
  private shotMesh(kind: ProjectileKind, dirX: number, dirZ: number, fadeable: boolean): THREE.Mesh {
    const look = LOOKS[kind];
    const material = look.glow
      ? new THREE.MeshBasicMaterial({ color: look.color, transparent: fadeable })
      : new THREE.MeshLambertMaterial({ color: look.color, transparent: fadeable });
    const mesh = new THREE.Mesh(this.box, material);
    mesh.scale.set(...look.size);
    mesh.rotation.y = Math.atan2(dirX, dirZ);
    this.scene.add(mesh);
    return mesh;
  }

  /** Launches what a predicted move of the player fires, from (x, z) facing `facing`, before the server says so. */
  launchOwn(seq: number, volley: Volley, x: number, z: number, facing: number): void {
    const mx = x + Math.sin(facing) * MUZZLE;
    const mz = z + Math.cos(facing) * MUZZLE;
    for (const dir of volleyDirs(facing, volley.count, volley.spread)) {
      const shot: OwnShot = {
        mesh: this.shotMesh(volley.kind, dir.x, dir.z, true),
        x: mx,
        z: mz,
        dirX: dir.x,
        dirZ: dir.z,
        speed: volley.speed,
        left: volley.range,
        offX: 0,
        offZ: 0,
        blend: 0,
        seq,
        kind: volley.kind,
        travelled: 0,
        age: 0,
        fading: null,
        dropped: false,
      };
      this.own.push(shot);
      this.position(shot);
    }
  }

  /** The server refused the move: its shots fade instead of waiting to be claimed. */
  dropOwn(seq: number): void {
    for (const shot of this.own) {
      if (shot.seq !== seq) continue;
      shot.dropped = true;
      shot.fading ??= FADE_SECONDS;
    }
  }

  /** The server's shot takes over a predicted one: its id and path, keeping how far it has flown. */
  private adopt(i: number, event: ShotEvent): void {
    const [shot] = this.own.splice(i, 1);
    if (!shot) return;
    const travelled = Math.min(shot.travelled, event.range);
    const x = event.x + event.dir_x * travelled;
    const z = event.z + event.dir_z * travelled;
    (shot.mesh.material as THREE.Material).opacity = 1;
    shot.mesh.rotation.y = Math.atan2(event.dir_x, event.dir_z);
    this.shots.set(event.id, {
      mesh: shot.mesh,
      x,
      z,
      dirX: event.dir_x,
      dirZ: event.dir_z,
      speed: event.speed,
      left: event.range - travelled,
      offX: shot.x - x,
      offZ: shot.z - z,
      blend: ADOPT_SECONDS,
    });
  }
```

The `Shot` case of `handle(event: Event, me: number)` becomes:

```ts
      case "Shot": {
        const claimed = event.owner === me ? matchShot(this.own, event.kind, event.dir_x, event.dir_z) : -1;
        if (claimed >= 0) {
          this.adopt(claimed, event);
          break;
        }
        const shot: Flying = {
          mesh: this.shotMesh(event.kind, event.dir_x, event.dir_z, false),
          x: event.x,
          z: event.z,
          dirX: event.dir_x,
          dirZ: event.dir_z,
          speed: event.speed,
          left: event.range,
          offX: 0,
          offZ: 0,
          blend: 0,
        };
        this.shots.set(event.id, shot);
        this.position(shot);
        break;
      }
```

Replace `position` and the shot part of `update` with:

```ts
  private position(shot: Flying): void {
    const k = shot.blend / ADOPT_SECONDS;
    const x = shot.x + shot.offX * k;
    const z = shot.z + shot.offZ * k;
    shot.mesh.position.set(x, this.heightAt(x, z) + SHOT_HEIGHT, z);
  }

  /** Moves a shot along its path; returns how far. */
  private fly(shot: Flying, dt: number): number {
    const step = Math.min(shot.speed * dt, shot.left);
    shot.x += shot.dirX * step;
    shot.z += shot.dirZ * step;
    shot.left -= step;
    shot.blend = Math.max(0, shot.blend - dt);
    this.position(shot);
    return step;
  }

  update(dt: number): void {
    for (const [id, shot] of this.shots) {
      this.fly(shot, dt);
      // The server ends every shot; this only covers an end we never heard about.
      if (shot.left <= 0) {
        this.scene.remove(shot.mesh);
        this.shots.delete(id);
      }
    }
    this.own = this.own.filter((shot) => {
      shot.travelled += this.fly(shot, dt);
      shot.age += dt;
      if (shot.fading === null && shot.age >= ORPHAN_SECONDS) shot.fading = FADE_SECONDS;
      if (shot.fading !== null) {
        shot.fading -= dt;
        (shot.mesh.material as THREE.Material).opacity = Math.max(0, shot.fading / FADE_SECONDS);
      }
      const gone = shot.left <= 0 || (shot.fading !== null && shot.fading <= 0);
      if (gone) this.scene.remove(shot.mesh);
      return !gone;
    });
    // ...the existing ring update stays here unchanged...
  }
```

A shot that has started fading (unclaimed after 300 ms) can still be claimed by a late `Shot` until it is gone; `adopt` restores its opacity.

In `client/src/game/game.ts`, pass the player's id to both `effects?.handle(..)` calls (`LevelUp` and `default`): `effects?.handle(event, myId)`.

- [ ] **Step 5: Run the tests and checks**

Run: `cd client && npm run typecheck && npm test`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add client/src/render client/src/game/game.ts
git commit -m "Launch the player's own projectiles early and hand them to the server's"
```

---

### Task 8: Wire prediction into the game

**Files:**
- Modify: `client/src/game/game.ts`

**Interfaces:**
- Consumes: everything above: `ActionPredictor`, `SelfView`, `slotOf`, `blowAt` (Task 4); `Predictor.applyLocal/cancel/interrupt`, `moveDef`, `Press`, `Vec2` (Task 3); `EntityView.playAction/cancelAction` (Task 5); `EventDelay`, `playsNow` (Task 6); `Effects.launchOwn/dropOwn` (Task 7).
- Produces: the playable behaviour; no new exports.

This task is wiring the tested parts together; its check is the build and the playtest in Task 9.

- [ ] **Step 1: State and helpers**

Add the imports:

```ts
import type { SelfState } from "../protocol/SelfState";
import { ActionPredictor, type SelfView, blowAt, slotOf } from "./actions";
import { EventDelay, playsNow } from "./eventDelay";
import { type MoveEnv, type Press, Predictor, type Vec2, moveDef, moveEnvFromWorld } from "./prediction";
```

(replacing the existing `./prediction` import). Next to `let predictor`, add:

```ts
  let actions: ActionPredictor | null = null;
  /** The player's own state from the latest snapshot, and when it arrived. */
  let you: SelfState | null = null;
  let youAt = 0;
  /** Projectiles of predicted moves, waiting for their wind-up to end. */
  let launches: { at: number; seq: number; slot: number; facing: number }[] = [];
  /** Events about other fighters, held until their interpolated bodies get there. */
  const delayed = new EventDelay(INTERP_DELAY_MS);
  /** Ids of the player's own projectiles in flight, so their ends play at once too. */
  const myShots = new Set<number>();
```

After `renderPanel`, add:

```ts
  /** The bars and skill bar, counting moves the server has not reported yet. */
  const showSelf = (now: number) => {
    const me = entities.get(myId);
    if (!hud || !me || !you || !actions) return;
    hud.update(me.hp, me.info.max_hp, { ...you, cooldowns: actions.cooldowns(you, (now - youAt) / 1000, now) });
  };

  /** What the client knows of its own character for deciding a press; null before the first snapshot. */
  const selfView = (now: number, at: Vec2): SelfView | null => {
    const me = entities.get(myId);
    if (!you || !me) return null;
    return { you, flags: me.flags, age: (now - youAt) / 1000, inRoom: tavern !== null && inRoom(tavern, at.x, at.z) };
  };

  /** A predicted move starts: clip, skill bar and, after the wind-up, its projectiles. */
  const beginOwn = (press: Press, now: number, facing: number) => {
    const skill = kit[press.slot];
    const me = entities.get(myId);
    if (!skill || !actions || !me) return;
    actions.started(press, now);
    me.view.playAction(skill.anim, blowAt(skill), skill.lock);
    if (skill.volley) launches.push({ at: now + skill.windup * 1000, seq: press.seq, slot: press.slot, facing });
    showSelf(now);
  };
```

In the `Welcome` case, add `actions = new ActionPredictor(msg.kit);`.

- [ ] **Step 2: Events: own moves, the delay, and positions**

Replace the `Action` case of `handleEvent`:

```ts
      case "Action":
        // A move we predicted is already playing.
        if (event.id === myId && event.skill.type === "Class" && actions?.heard(event.skill.slot)) break;
        entities.get(event.id)?.view.playAction(event.anim, event.windup, event.lock);
        break;
```

In `showHit`, place the number where the target is drawn:

```ts
    if (feel.number) {
      const at = target ? { x: target.x, z: target.z } : { x: event.x, z: event.z };
      overlay.number(feel.number, world.toScreen(at.x, world.heightAt(at.x, at.z) + DAMAGE_HEIGHT, at.z));
    }
```

(moving the `const target = entities.get(event.target);` line above it if needed), and in the `Healed` case likewise:

```ts
      case "Healed":
        if (world) {
          const n = healNumber(event, myId, settings);
          const healed = entities.get(event.target);
          const at = healed ? { x: healed.x, z: healed.z } : { x: event.x, z: event.z };
          if (n) overlay.number(n, world.toScreen(at.x, world.heightAt(at.x, at.z) + DAMAGE_HEIGHT, at.z));
        }
        break;
```

After `handleEvent`, add:

```ts
  /** Handles events that play together, with one camera shake for the strongest hit among them. */
  const handleBatch = (events: Event[]) => {
    batchShakes = [];
    for (const event of events) handleEvent(event);
    shake.add(strongestShake(batchShakes));
  };
```

and replace the `Events` case of `conn.onMessage`:

```ts
      case "Events": {
        const now = performance.now();
        const atOnce: Event[] = [];
        for (const event of msg.events) {
          if (event.type === "Shot" && event.owner === myId) myShots.add(event.id);
          if (playsNow(event, myId, myShots)) atOnce.push(event);
          else delayed.push(event, now);
          if (event.type === "ShotEnded") myShots.delete(event.id);
        }
        handleBatch(atOnce);
        break;
      }
```

- [ ] **Step 3: Snapshots confirm, refuse and interrupt**

In the `Snapshot` case, replace the body of `if (e.id === myId) { .. }` up to and including `hud?.update(..)` with:

```ts
            if (!predictor) predictor = new Predictor(env, speed, dt, { x: e.x, z: e.z }, e.facing);
            you = msg.you;
            youAt = now;
            for (const refused of actions?.snapshot(msg.last_input_seq, msg.you.action_seq, now) ?? []) {
              predictor.cancel(refused.seq);
              launches = launches.filter((l) => l.seq !== refused.seq);
              effects?.dropOwn(refused.seq);
              if (refused.seq === actions?.latest) entity.view.cancelAction();
            }
            // A stun, stagger or death stops the move in progress, as Fighter::interrupt does.
            if ((e.flags & (FLAG.stunned | FLAG.staggered | FLAG.dead)) !== 0) predictor.interrupt();
            predictor.speedFactor = msg.you.speed_factor;
            predictor.reconcile({ x: e.x, z: e.z }, msg.last_input_seq);
            showSelf(now);
```

keeping the `hud?.setDead(..)` and XP lines that follow.

- [ ] **Step 4: Presses start at once**

In `frame`, replace the fixed-step loop body with:

```ts
    for (let i = 0; i < r.steps; i++) {
      const move = input.moveDir(world.yaw);
      const action = input.takeAction();
      // Moving or acting turns the character to where the crosshair points.
      aim = nextAim(aim, world.yaw, move.x !== 0 || move.z !== 0 || action !== "None");
      const slot = slotOf(action);
      const view = selfView(now, predictor.pos);
      const skill = slot === null ? undefined : kit[slot];
      const press = slot !== null && skill && view && actions?.allows(slot, view, now) ? { slot, def: moveDef(skill) } : null;
      const { seq, started } = predictor.applyLocal(move.x, move.z, aim.x, aim.z, press);
      conn.send({ type: "Input", seq, move_x: move.x, move_z: move.z, aim_x: aim.x, aim_z: aim.z, action });
      for (const begun of started) beginOwn(begun, now, Math.atan2(aim.x, aim.z));
    }
```

After `const p = predictor.renderPos(acc / dt);`, launch what is due:

```ts
    launches = launches.filter((l) => {
      if (now < l.at) return true;
      const volley = kit[l.slot]?.volley;
      if (volley) effects?.launchOwn(l.seq, volley, p.x, p.z, l.facing);
      return false;
    });
```

After the loop that places every entity (so interpolated positions are current), play the held events that are due:

```ts
    const due = delayed.take(now);
    if (due.length > 0) handleBatch(due);
```

- [ ] **Step 5: Build and test**

Run: `cd client && npm run typecheck && npm test && npm run build`
Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add client/src/game/game.ts
git commit -m "Start the player's moves on the press and replay others on their bodies' time"
```

---

### Task 9: Verify

**Files:** none changed unless a check fails.

- [ ] **Step 1: Full checks**

Run:

```bash
cargo fmt --check && cargo clippy --workspace --all-targets && cargo test --workspace
cd client && npm run typecheck && npm test && npm run build
```

Expected: all PASS, no clippy warnings.

- [ ] **Step 2: Playtest in the Browser pane**

Start the stack with `docker compose up --build` (or the project's dev setup from the README with `DEV_LOGIN=true`), then open `http://localhost:8080` and `http://127.0.0.1:8080` in two Browser pane tabs, each signed in with dev login. Make a Rogue in one and a Ranger in the other, and check:

- Pressing attack, a skill or dodge plays the clip on the same frame; the skill bar's cooldown fills at once.
- A dodge, Dash Stab and (on a Mage or Barbarian character) Blink and Leap Chop move the character at once, stop at trees and rocks, and do not snap when the server's snapshots arrive.
- Pressing dodge during a swing rolls as soon as the swing ends.
- The swing's blow visibly lands as the other tab's character flashes and flinches; adjust a clip's entry in `CONTACT` (`client/src/render/clips.ts`) where it clearly does not, one number at a time.
- The Ranger's arrow leaves the bow on release with no gap, and Multi-shot's five arrows fan out and fly on without jumping when the server's shots arrive.
- In the other tab, the first player's swings, arrows and damage numbers line up with their drawn body rather than running ahead.
- Walking into the tavern with a skill ready: pressing it does nothing there (refused locally, nothing to roll back).
- Throttle the network (Browser devtools "Slow 3G" or similar, if available) and repeat a dodge: it still starts at once and lands where the server puts it with at most a small ease.
- The browser console has no errors.

Take a screenshot of a Multi-shot leaving the bow for the record.

- [ ] **Step 3: Commit any fixes**

Fixes found here follow the same test-first steps as the task they belong to, then:

```bash
git add -A
git commit -m "Fix what the Plan 11 playtest found"
```
