# FightWorld Plan 9: Polish and verify — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Finish the first iteration. Scripted bots play the real server end to end, a measured balance pass tunes the numbers to written targets, the README covers hosting a playtest, and the whole spec checklist is verified.

**Architecture:** Two kinds of bot. *Socket bots* (`crates/server/tests/bots.rs`) sign in over HTTP and play over the real WebSocket, which proves the whole stack. *Simulation bots* (`crates/game/src/balance/`) drive fighters inside a `World` with no I/O, so thousands of deterministic fights can measure balance in seconds. A report example prints the measured tables. A band test file pins the targets, and the numbers are tuned in their existing definition files until it passes.

**Tech Stack:** Rust 2024 (`tokio`, `tokio-tungstenite`, `axum` test server), the existing `fightworld-game` simulation, Markdown docs, Docker Compose, the Browser pane for the playtest.

**Spec:** `docs/superpowers/specs/2026-10-03-fightworld-design.md` (step 11 "Polish and verify: bot integration test, balance pass, README with run and OAuth setup instructions"; "Verification").

## Context

Plans 1–8 are merged, and so are the world log and controller support. Plan 8 left this list to Plan 9: "The bot integration test, balance pass and final README polish remain Plan 9 (spec step 11)."

`crates/server/tests/ws.rs` already covers each piece once, through hand-written message exchanges: joining, moving, reconnect grace, a shot hurting a player, monsters spawning, leaving from the tavern, chat and the leaderboard. Two things are missing. Nothing plays a whole match the way the spec describes ("integration test with scripted WebSocket bots (join, fight, die, loot)"), and nothing loads the server with the 10–30 players it is meant for. No numbers have been checked against any target since they were first written.

## Scope decisions

- **Socket bots read on their own task.** Each bot forwards decoded messages into an unbounded channel. A bot the test is not driving therefore never backs up the server's per-client queue, which drops snapshots and kicks a starved client.
- **One full match, one shared kill, one crowd.**
  - Match: a kill, death drops, pickup, XP, world log, leaderboard and respawn.
  - Shared kill: XP split by damage across two attackers.
  - Crowd: 12 bots in a generated world with monsters, for 10 s, checked for disconnects and snapshot rate.
  - Everything else is already covered in `ws.rs`.
- **Simulation bots are simple and fair.** A bot closes to (or backs off to) its class's preferred range, faces the foe, and uses the last-unlocked ready skill that fits the moment, else its basic attack. It never dodges or drinks a potion, so classes are compared on their kits alone. It cannot see a stealthed foe (it reads `states_for`, which is what a client gets).
- **The balance module lives in the `fightworld-game` library** (`pub mod balance`) so the report example and the tests share one implementation. The server never calls it.
- **Measured, not guessed.** Task 4 produces a baseline report and stops for your review of the proposed targets before any tuning. Balance is a judgement call, and the economy target especially is one only you can make.
- **Tuning changes numbers only, in the files that already own them.** It changes no formula the spec fixes (XP share, `100 × level^1.5`, cap 30, death drops, timers) and no item `key`. If a target cannot be met within 10 kept changes without breaking another, stop and ask.
- **Checking the build without touching your data.** The Docker check uses its own Compose project (`-p fightworld-check`), so the `db-data` volume of your normal project is never touched.
- **Two players in one browser.** The playtest uses two origins, `http://localhost:8080` and `http://127.0.0.1:8080`. They keep separate cookies, so each tab is its own dev account. The server accepts both because dev login allows local origins (`auth.rs` `origin_allowed`).

## Global Constraints

- Thin client: "Rust owns all game rules; the client renders, interpolates and predicts only its own movement."
- "Server ticks at 20 Hz and is authoritative for positions, hits, damage, loot and gold."
- XP: "`share = base(victim) × (own damage ÷ total player damage) × clamp(1 + 0.2 × (victim level − own level), 0, 2)`"; "XP to next level: `100 × level^1.5`; cap 30." Balance may change `base` (`player_xp_base`, `monster_xp_base`) but not these formulas.
- Death: "Drop 50% of gold (coin pile), half of unequipped stacks at random, 1–2 random equipped items"; "Respawn after 5 s … 3 s protection".
- "World drops last 2 minutes"; "Inventory 16 slots, potions stack to 5"; the innkeeper "buys anything at 50% value".
- Monsters: "Level rises with distance from the village; population scales with players online (about 40–60)." Every monster stays slower than a player (`tests/monster_data.rs` `every_monster_can_reach_what_it_attacks_and_be_outrun`).
- "Game logic in `crates/game` is built test-first."
- Item `key`s name items in saves: "Never rename or reuse one" (`items/defs.rs`).
- Numbers live in one place: kits in `combat/defs.rs`, monsters in `monsters/defs.rs`, levels in `progress.rs`, loot odds in `items/loot.rs`, prices in `items/defs.rs`.
- Checks: `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo fmt --check`, `cd client && npm run typecheck && npm test && npm run build`.

## Review Focus

1. **Socket-bot tests flaking on a busy machine.** They must wait on state with a deadline, never on fixed sleeps. Pinned by `Bot::until` (Task 1) and the crowd's 15/s floor against a nominal 20/s (Task 2).
2. **Endless kiting hiding imbalance as draws.** A ranged bot backing away from a slower melee bot could time out every fight. Draws are counted and reported, and capped at 10% (Task 5 `duels_take_long_enough_to_react_to_and_rarely_run_out_of_time`).
3. **A tuned number silently contradicting tests or docs.** Examples: a Knight's 140 health and 14-damage slash in `tests/combat.rs`, the Mage's 15-damage bolt in `tests/ws.rs`, "Every monster is slower than a player" in the README. Pinned by Task 5 step 6 (grep for changed literals) and the existing `monster_data.rs` test.
4. **Saved characters after tuning.** Saves hold level, XP and item keys, so stats are recomputed on join. Tuning must not touch a `key:` line. Pinned by Task 5 step 7 (`git diff` check).
5. **A fresh deployment.** `docker compose up --build` on an empty volume with `DEV_LOGIN=false` and no providers must start, run migrations and show a sign-in screen with nothing to click, not crash. Pinned by Task 7 step 3.

## File Structure

| File | Task | Responsibility |
|---|---|---|
| `crates/server/tests/bots.rs` (new) | 1, 2 | `Bot`: a scripted player over the real socket; match, shared-kill and crowd scenarios |
| `crates/game/src/balance/mod.rs` (new) | 3, 4 | Module docs and re-exports |
| `crates/game/src/balance/bot.rs` (new) | 3 | `View`, `decide`, `preferred_range`: one tick of a scripted fighter |
| `crates/game/src/balance/fights.rs` (new) | 3 | `Contender`, `Fight`, `duel`, `hunt`, `raid`: whole fights in a private `World` |
| `crates/game/src/balance/survey.rs` (new) | 4 | `Record`, `DuelGrid`, `hunts`, `raids`, `common_kill_seconds` and the fixed test matrix |
| `crates/game/src/balance/pace.rs` (new) | 4 | `kills_to_reach`, `minutes_to_reach`, `kills_to_afford` |
| `crates/game/src/items/loot.rs` | 4 | `mean_gold(tier, level)` beside `tier_odds` |
| `crates/game/src/lib.rs` | 3 | `pub mod balance;` |
| `crates/game/tests/balance.rs` (new) | 3, 4 | Tests of the bot and the harness |
| `crates/game/examples/balance.rs` (new) | 4 | Prints `docs/balance-report.md` |
| `crates/game/tests/balance_bands.rs` (new) | 5 | The balance targets |
| `docs/balance.md` (new) | 4, 5 | How to measure, the targets, the change log |
| `docs/balance-report.md` (generated) | 4, 5 | Measured tables; never edited by hand |
| `combat/defs.rs`, `monsters/defs.rs`, `progress.rs`, `items/loot.rs`, `items/defs.rs` | 5 | Tuned numbers |
| `README.md` | 6 | Hosting, OAuth setup, tests and balance |

---

### Task 1: Socket bots play a match

**Files:**
- Create: `crates/server/tests/bots.rs`

**Interfaces:**
- Consumes: `tests/common/mod.rs` (`TestServer`, `start`, `dev_login`, `save_character`, `character`); `fightworld_game::world::PICKUP_RANGE`; protocol `ClientMsg`, `ServerMsg`, `Event`, `LogEntry`, `SelfState`, `EntityState`, `InventoryView`, `LeaderboardEntry`, `encode`, `decode`.
- Produces (used by Task 2 in the same file): `struct Bot` with `join(&TestServer, &str, ClassId) -> Bot`, `drain(&mut self)`, `until(&mut self, &str, impl Fn(&Bot) -> bool)`, `toward(&mut self, x, z, reach, Action) -> (ClientMsg, bool)`, `send(&mut self, &ClientMsg)`, `step(&mut self, x, z, reach, Action) -> bool`, `spot(&self, u32) -> Option<(f32, f32)>`, `death_of(&self, u32) -> Option<Option<u32>>`; fields `name`, `id`, `open`, `seen`, `you`, `heard`, `inventory`, `log`, `standings`, `snapshots`.

- [ ] **Step 1: Write the bot and the match test**

Create `crates/server/tests/bots.rs`:

```rust
//! Scripted players over the real socket: they sign in, fight, die, loot and crowd the server.

mod common;

use std::collections::HashMap;
use std::time::Duration;

use common::{TestServer, character, dev_login, save_character};
use fightworld_game::world::PICKUP_RANGE;
use fightworld_protocol::{
    Action, ClassId, ClientMsg, EntityState, Event, InventoryView, LeaderboardEntry, LogEntry, SelfState, ServerMsg,
    decode, encode,
};
use fightworld_server::config::Config;
use futures_util::stream::SplitSink;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use tokio::time::{Instant, timeout};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// How long a bot waits for anything before the test fails instead of hanging.
const PATIENCE: Duration = Duration::from_secs(20);
/// How long a whole fight to the death may take.
const FIGHT_PATIENCE: Duration = Duration::from_secs(30);
/// Centre-to-centre distance at which a Knight's slash (an arc of 3) surely lands.
const MELEE_REACH: f32 = 2.0;

/// A scripted player: its socket, and everything the server has told it.
struct Bot {
    name: String,
    sink: SplitSink<Ws, Message>,
    inbox: mpsc::UnboundedReceiver<ServerMsg>,
    id: u32,
    seq: u32,
    open: bool,
    /// The latest state of everything in view, by id.
    seen: HashMap<u32, EntityState>,
    you: Option<SelfState>,
    /// Every event heard, oldest first.
    heard: Vec<Event>,
    inventory: Option<InventoryView>,
    log: Vec<LogEntry>,
    standings: Vec<LeaderboardEntry>,
    snapshots: u32,
}

impl Bot {
    /// Signs in with the dev login, creates a character named `name`, and joins.
    async fn join(server: &TestServer, name: &str, class: ClassId) -> Bot {
        let cookie = dev_login(server, name).await;
        assert_eq!(save_character(server, &cookie, &character(name, class)).await.status(), 204);
        let mut request = server.ws.as_str().into_client_request().unwrap();
        request.headers_mut().insert("cookie", cookie.parse().unwrap());
        let (ws, _) = connect_async(request).await.expect("upgrade");
        let (sink, mut stream) = ws.split();
        let (tx, inbox) = mpsc::unbounded_channel();
        // Reads on its own, so a bot the test is not driving never holds the server up.
        tokio::spawn(async move {
            while let Some(Ok(frame)) = stream.next().await {
                if let Message::Binary(bytes) = frame {
                    let msg: ServerMsg = decode(&bytes).expect("the server speaks the protocol");
                    if tx.send(msg).is_err() {
                        break;
                    }
                }
            }
        });
        let mut bot = Bot {
            name: name.to_string(),
            sink,
            inbox,
            id: 0,
            seq: 0,
            open: true,
            seen: HashMap::new(),
            you: None,
            heard: Vec::new(),
            inventory: None,
            log: Vec::new(),
            standings: Vec::new(),
            snapshots: 0,
        };
        bot.until("its welcome", |b| b.id != 0).await;
        bot
    }

    /// Folds one message into what the bot knows.
    fn learn(&mut self, msg: ServerMsg) {
        match msg {
            ServerMsg::Welcome { your_id, .. } => self.id = your_id,
            ServerMsg::Snapshot { you, entities, .. } => {
                self.snapshots += 1;
                self.you = Some(you);
                self.seen = entities.into_iter().map(|e| (e.id, e)).collect();
            }
            ServerMsg::Events { events } => self.heard.extend(events),
            ServerMsg::Inventory { inventory } => self.inventory = Some(inventory),
            ServerMsg::Log { entries } => self.log.extend(entries),
            ServerMsg::Leaderboard { entries } => self.standings = entries,
            _ => {}
        }
    }

    /// Learns from everything that has arrived, without waiting for more.
    fn drain(&mut self) {
        loop {
            match self.inbox.try_recv() {
                Ok(msg) => self.learn(msg),
                Err(mpsc::error::TryRecvError::Empty) => break,
                Err(mpsc::error::TryRecvError::Disconnected) => {
                    self.open = false;
                    break;
                }
            }
        }
    }

    /// Waits for the next message and learns from it. False once the connection is closed.
    async fn pump(&mut self) -> bool {
        match timeout(PATIENCE, self.inbox.recv()).await {
            Ok(Some(msg)) => {
                self.learn(msg);
                true
            }
            Ok(None) => {
                self.open = false;
                false
            }
            Err(_) => panic!("{} heard nothing for {PATIENCE:?}", self.name),
        }
    }

    /// Reads until `done` holds; fails after `PATIENCE` or if the connection closes.
    async fn until(&mut self, what: &str, done: impl Fn(&Bot) -> bool) {
        let deadline = Instant::now() + PATIENCE;
        self.drain();
        while !done(self) {
            assert!(Instant::now() < deadline, "{} waited too long for {what}", self.name);
            assert!(self.pump().await, "{} was disconnected while waiting for {what}", self.name);
        }
    }

    async fn send(&mut self, msg: &ClientMsg) {
        self.sink.send(Message::Binary(encode(msg).into())).await.unwrap();
    }

    /// The input that heads for (x, z) facing it, doing `action` once within `reach`; and whether
    /// it is within reach.
    fn toward(&mut self, x: f32, z: f32, reach: f32, action: Action) -> (ClientMsg, bool) {
        self.seq += 1;
        let seq = self.seq;
        let Some(me) = self.seen.get(&self.id) else {
            let idle = ClientMsg::Input { seq, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::None };
            return (idle, false);
        };
        let (dx, dz) = (x - me.x, z - me.z);
        let distance = dx.hypot(dz).max(1e-3);
        let (aim_x, aim_z) = (dx / distance, dz / distance);
        let close = distance <= reach;
        let (move_x, move_z) = if close { (0.0, 0.0) } else { (aim_x, aim_z) };
        let action = if close { action } else { Action::None };
        (ClientMsg::Input { seq, move_x, move_z, aim_x, aim_z, action }, close)
    }

    /// One step toward (x, z) at the server's pace; true once within `reach`.
    async fn step(&mut self, x: f32, z: f32, reach: f32, action: Action) -> bool {
        let (input, close) = self.toward(x, z, reach, action);
        self.send(&input).await;
        let before = self.snapshots;
        self.until("a snapshot", |b| b.snapshots > before).await;
        close
    }

    /// Where `target` was last seen, if it is in view.
    fn spot(&self, target: u32) -> Option<(f32, f32)> {
        self.seen.get(&target).map(|t| (t.x, t.z))
    }

    /// Who killed `victim`, once its death was heard: `Some(None)` for a death with no killer.
    fn death_of(&self, victim: u32) -> Option<Option<u32>> {
        self.heard.iter().find_map(|e| match e {
            Event::Died { id, killer } if *id == victim => Some(*killer),
            _ => None,
        })
    }
}

/// Fights `target` with melee swings until someone hears it die.
async fn fight_to_the_death(fighters: &mut [&mut Bot], target: u32) {
    let deadline = Instant::now() + FIGHT_PATIENCE;
    while fighters.iter().all(|f| f.death_of(target).is_none()) {
        assert!(Instant::now() < deadline, "{target} was not slain within {FIGHT_PATIENCE:?}");
        for fighter in fighters.iter_mut() {
            let (x, z) = fighter.spot(target).expect("the target stays in view");
            fighter.step(x, z, MELEE_REACH, Action::Attack).await;
        }
    }
}

#[tokio::test]
async fn a_bot_slays_another_loots_what_it_dropped_and_the_world_hears_of_it() {
    let server = common::start(Config::for_tests()).await;
    let mut ada = Bot::join(&server, "Ada", ClassId::Knight).await;
    let mut bob = Bot::join(&server, "Bob", ClassId::Knight).await;
    let bob_id = bob.id;
    bob.until("its kit", |b| b.inventory.is_some()).await;
    let shield = bob.inventory.as_ref().unwrap().offhand.expect("a starter shield");
    ada.until("Bob in view", |b| b.seen.contains_key(&bob_id)).await;

    // Bob stands still; Ada swings until he falls.
    fight_to_the_death(&mut [&mut ada], bob_id).await;
    assert_eq!(ada.death_of(bob_id), Some(Some(ada.id)), "Ada is named the killer");
    // A lone killer of a level-1 player earns its whole worth (`player_xp_base(1)`).
    ada.until("its XP", |b| b.you.as_ref().is_some_and(|y| y.xp == 30)).await;

    // The shield was the only worn thing Bob could lose (a starter weapon never is). It lies there.
    let find_shield = |b: &Bot| {
        b.heard.iter().find_map(|e| match e {
            Event::Dropped { x, z, item: Some(item), .. } if *item == shield => Some((*x, *z)),
            _ => None,
        })
    };
    ada.until("the dropped shield", |b| find_shield(b).is_some()).await;
    let (x, z) = find_shield(&ada).unwrap();
    let deadline = Instant::now() + PATIENCE;
    while !ada.step(x, z, PICKUP_RANGE - 0.5, Action::None).await {
        assert!(Instant::now() < deadline, "Ada never reached the shield");
    }
    ada.send(&ClientMsg::PickUp).await;
    ada.until("the shield in its bag", |b| {
        b.inventory.as_ref().is_some_and(|bag| bag.slots.iter().flatten().any(|s| s.item == shield))
    })
    .await;

    // Everyone reads of it in the world log, and the leaderboard counts the kill.
    for bot in [&mut ada, &mut bob] {
        bot.until("the log line", |b| {
            b.log.iter().any(|e| matches!(e, LogEntry::Kill { killer, victim } if killer.name == "Ada" && victim.name == "Bob"))
        })
        .await;
    }
    ada.until("the standings", |b| b.standings.iter().any(|e| e.name == "Ada" && e.kills == 1)).await;

    // Bob comes back after five seconds with full health.
    bob.until("its respawn", |b| b.heard.iter().any(|e| matches!(e, Event::Respawned { id } if *id == bob_id))).await;
    bob.until("full health", |b| b.seen.get(&bob_id).is_some_and(|me| me.hp == 140)).await;
}

#[tokio::test]
async fn two_bots_that_kill_a_third_share_its_worth_by_damage() {
    let server = common::start(Config::for_tests()).await;
    let mut ada = Bot::join(&server, "Ada", ClassId::Knight).await;
    let mut cy = Bot::join(&server, "Cy", ClassId::Knight).await;
    let bob = Bot::join(&server, "Bob", ClassId::Knight).await;
    let bob_id = bob.id;
    for bot in [&mut ada, &mut cy] {
        bot.until("Bob in view", |b| b.seen.contains_key(&bob_id)).await;
    }

    fight_to_the_death(&mut [&mut ada, &mut cy], bob_id).await;

    // Both landed blows, so both earn a share; together the shares make Bob's worth (30),
    // give or take one from rounding each share.
    ada.until("its XP", |b| b.you.as_ref().is_some_and(|y| y.xp > 0)).await;
    cy.until("its XP", |b| b.you.as_ref().is_some_and(|y| y.xp > 0)).await;
    let (a, c) = (ada.you.as_ref().unwrap().xp, cy.you.as_ref().unwrap().xp);
    assert!((29..=31).contains(&(a + c)), "shares {a} + {c} do not add up to Bob's worth");
}
```

- [ ] **Step 2: Run the tests**

Run: `cargo test -p fightworld-server --test bots`
Expected: both PASS. These tests describe behaviour that already exists, so a failure here is a bug in the bot or a real regression in the server. If one fails, use superpowers:systematic-debugging before changing anything, and change the bot only when the server is behaving as the spec says.

- [ ] **Step 3: Check the whole suite and lints**

Run: `cargo test -p fightworld-server && cargo clippy -p fightworld-server --all-targets && cargo fmt --check`
Expected: PASS, no warnings, no diff.

- [ ] **Step 4: Commit**

```bash
git add crates/server/tests/bots.rs
git commit -m "Play whole matches with bots over the socket"
```

---

### Task 2: A crowd of socket bots

**Files:**
- Modify: `crates/server/tests/bots.rs` (append)

**Interfaces:**
- Consumes: `Bot` from Task 1; `Config { world_seed: Some(_), .. }`, which turns on monsters.
- Produces: nothing used later.

- [ ] **Step 1: Write the crowd test**

Append to `crates/server/tests/bots.rs`:

```rust
/// Bots in the crowd test: inside the 10-30 players the spec plans for.
const CROWD: usize = 12;
/// How long the crowd is measured.
const CROWD_SECONDS: u64 = 10;
/// Snapshots a second each bot must get; the server sends 20.
const MIN_SNAPSHOT_RATE: f32 = 15.0;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_crowd_of_bots_fights_in_a_living_world_and_the_server_keeps_up() {
    let server = common::start(Config { world_seed: Some(7), ..Config::for_tests() }).await;
    let mut bots = Vec::new();
    for (i, class) in ClassId::ALL.iter().cycle().take(CROWD).enumerate() {
        bots.push(Bot::join(&server, &format!("Bot{i}"), *class).await);
    }
    let ids: Vec<u32> = bots.iter().map(|b| b.id).collect();
    for bot in &mut bots {
        bot.drain();
        bot.snapshots = 0;
    }

    // Each bot chases the next one round the ring and swings at it, 20 inputs a second.
    let start = Instant::now();
    let mut ticker = tokio::time::interval(Duration::from_millis(50));
    while start.elapsed() < Duration::from_secs(CROWD_SECONDS) {
        ticker.tick().await;
        for (i, bot) in bots.iter_mut().enumerate() {
            bot.drain();
            let target = ids[(i + 1) % CROWD];
            let (x, z) = bot.spot(target).unwrap_or((0.0, 0.0));
            let (input, _) = bot.toward(x, z, MELEE_REACH, Action::Attack);
            bot.send(&input).await;
        }
    }

    let seconds = start.elapsed().as_secs_f32();
    for bot in &mut bots {
        bot.drain();
        assert!(bot.open, "{} was disconnected", bot.name);
        let rate = bot.snapshots as f32 / seconds;
        assert!(rate >= MIN_SNAPSHOT_RATE, "{} got {rate:.1} snapshots a second", bot.name);
    }
    assert!(
        bots.iter().any(|b| b.heard.iter().any(|e| matches!(e, Event::Damage { .. }))),
        "nobody landed a blow, so the crowd never really fought"
    );
}
```

- [ ] **Step 2: Run it**

Run: `cargo test -p fightworld-server --test bots a_crowd -- --nocapture`
Expected: PASS in about 12 s. If the snapshot rate fails, run it alone (`-- --test-threads=1`) to rule out machine load before suspecting the server. A real shortfall is a server finding to report to the user, not something to fix by lowering `MIN_SNAPSHOT_RATE`.

- [ ] **Step 3: Run the file and lints**

Run: `cargo test -p fightworld-server --test bots && cargo clippy -p fightworld-server --all-targets && cargo fmt --check`
Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/server/tests/bots.rs
git commit -m "Crowd the server with a dozen bots and check it keeps up"
```

---

### Task 3: Scripted fighters inside the simulation

**Files:**
- Create: `crates/game/src/balance/mod.rs`, `crates/game/src/balance/bot.rs`, `crates/game/src/balance/fights.rs`
- Modify: `crates/game/src/lib.rs` (add `pub mod balance;` in alphabetical order, before `pub mod bridges;`)
- Test: `crates/game/tests/balance.rs`

**Interfaces:**
- Consumes: `World::{new, set_spawning, join, place, end_protection, add_monster, queue_input, tick, drain_events, remove_player, states_for, self_state, info}`; `world::{MoveInput, Progress}`; `combat::defs::{kit, Effect, SKILL_UNLOCK_LEVELS, TURRET_RANGE}`; `combat::status::StatusKind`; `items::defs::gear`; `movement::TICK_DT`; `map::WorldMap::empty`.
- Produces:
  - `balance::View<'a> { class: ClassId, me: &'a EntityState, you: &'a SelfState, health: f32, foe: Option<&'a EntityState> }`
  - `balance::decide(&View) -> MoveInput`, `balance::preferred_range(ClassId) -> f32`
  - `balance::Contender { class: ClassId, level: u32, gear: Rarity }` with `Contender::typical(ClassId, u32) -> Contender`
  - `balance::Fight { won: Option<bool>, seconds: f32, health_left: f32, foe_health_left: f32 }` with `Fight::flipped(self) -> Fight`
  - `balance::FIGHT_LIMIT: f32 = 90.0`
  - `balance::duel(Contender, Contender, distance: f32) -> Fight`, `balance::hunt(Contender, MonsterKind, level: u32, distance: f32) -> Fight`, `balance::raid(&[Contender], MonsterKind, level: u32) -> Fight`

- [ ] **Step 1: Write the failing tests**

Create `crates/game/tests/balance.rs`:

```rust
use fightworld_game::balance::{Contender, View, decide, duel, hunt, preferred_range};
use fightworld_game::world::MoveInput;
use fightworld_protocol::{Action, ClassId, EntityState, MonsterKind, SelfState};

fn at(id: u32, x: f32, z: f32) -> EntityState {
    EntityState { id, x, z, facing: 0.0, moving: false, hp: 100, flags: 0 }
}

/// A player of `level` with a full resource bar and nothing cooling down.
fn ready(level: u32) -> SelfState {
    SelfState {
        resource: 100.0,
        cooldowns: [0.0; 5],
        speed_factor: 1.0,
        level,
        xp: 0,
        xp_next: 100,
        potion_cooldown: 0.0,
    }
}

/// What a `class` player at the origin does with a foe `foe_x` away along +X.
fn choose(class: ClassId, you: &SelfState, health: f32, foe_x: f32) -> MoveInput {
    let (me, foe) = (at(1, 0.0, 0.0), at(2, foe_x, 0.0));
    decide(&View { class, me: &me, you, health, foe: Some(&foe) })
}

#[test]
fn melee_closes_in_and_ranged_keeps_its_distance() {
    assert!(choose(ClassId::Knight, &ready(1), 1.0, 10.0).move_x > 0.9, "a knight walks at a far foe");
    assert!(choose(ClassId::Mage, &ready(1), 1.0, 5.0).move_x < -0.9, "a mage backs away from a near one");
    let holding = choose(ClassId::Mage, &ready(1), 1.0, preferred_range(ClassId::Mage));
    assert_eq!((holding.move_x, holding.move_z), (0.0, 0.0), "and holds at its range");
    assert!(holding.aim_x > 0.9, "facing the foe");
}

#[test]
fn a_ready_skill_that_fits_comes_before_the_basic_attack() {
    // Next to its foe at level 6, a knight has Whirlwind (a 3.6 nova) ready; Block waits until it is hurt.
    assert_eq!(choose(ClassId::Knight, &ready(6), 1.0, 2.0).action, Action::Skill2);
    assert_eq!(choose(ClassId::Knight, &ready(6), 0.5, 2.0).action, Action::Skill3);
}

#[test]
fn skills_wait_for_their_level_their_cooldown_and_resource() {
    assert_eq!(choose(ClassId::Knight, &ready(1), 1.0, 2.0).action, Action::Skill1, "only Shield Bash at level 1");
    let mut cooling = ready(6);
    cooling.cooldowns = [0.0, 5.0, 5.0, 5.0, 0.0];
    assert_eq!(choose(ClassId::Knight, &cooling, 1.0, 2.0).action, Action::Attack);
    let mut spent = ready(6);
    spent.resource = 5.0;
    assert_eq!(choose(ClassId::Knight, &spent, 1.0, 2.0).action, Action::Attack);
    let mut swinging = cooling.clone();
    swinging.cooldowns[0] = 0.3;
    assert_eq!(choose(ClassId::Knight, &swinging, 1.0, 2.0).action, Action::None);
}

#[test]
fn blink_jumps_away_from_the_foe() {
    let mage = choose(ClassId::Mage, &ready(6), 1.0, 2.0);
    assert_eq!(mage.action, Action::Skill3);
    assert!(mage.aim_x < -0.9);
}

#[test]
fn nobody_in_sight_means_standing_still() {
    let me = at(1, 0.0, 0.0);
    let input = decide(&View { class: ClassId::Rogue, me: &me, you: &ready(6), health: 1.0, foe: None });
    assert_eq!((input.move_x, input.move_z, input.action), (0.0, 0.0, Action::None));
}

#[test]
fn a_veteran_cuts_down_a_fresh_skeleton_quickly() {
    let fight = hunt(Contender::typical(ClassId::Knight, 20), MonsterKind::SkeletonMinion, 1, 6.0);
    assert_eq!(fight.won, Some(true));
    assert!(fight.seconds < 5.0, "took {} s", fight.seconds);
    assert!(fight.health_left > 0.8);
    assert_eq!(fight.foe_health_left, 0.0);
}

#[test]
fn a_novice_falls_to_a_boss() {
    let fight = hunt(Contender::typical(ClassId::Knight, 1), MonsterKind::BlackKnight, 20, 6.0);
    assert_eq!(fight.won, Some(false));
    assert_eq!(fight.health_left, 0.0);
    assert!(fight.foe_health_left > 0.9);
}

#[test]
fn fights_are_repeatable_and_report_both_sides() {
    let (a, b) = (Contender::typical(ClassId::Ranger, 6), Contender::typical(ClassId::Barbarian, 6));
    let fight = duel(a, b, 14.0);
    assert_eq!(fight, duel(a, b, 14.0), "the same fight twice ends the same way");
    let flipped = fight.flipped();
    assert_eq!(flipped.won, fight.won.map(|won| !won));
    assert_eq!((flipped.health_left, flipped.foe_health_left), (fight.foe_health_left, fight.health_left));
}

#[test]
fn typical_gear_follows_level() {
    use fightworld_protocol::Rarity;
    assert_eq!(Contender::typical(ClassId::Druid, 9).gear, Rarity::Common);
    assert_eq!(Contender::typical(ClassId::Druid, 10).gear, Rarity::Rare);
    assert_eq!(Contender::typical(ClassId::Druid, 20).gear, Rarity::Epic);
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fightworld-game --test balance`
Expected: FAIL to compile: "unresolved import `fightworld_game::balance`".

- [ ] **Step 3: Write the module**

`crates/game/src/balance/mod.rs`:

```rust
//! Tools for tuning the numbers: scripted fighters that play whole fights inside a `World`, and the
//! arithmetic of levelling and gold. Used by `examples/balance.rs` and the balance tests; the server
//! never calls it. Targets and the history of changes: `docs/balance.md`.

mod bot;
mod fights;

pub use bot::{View, decide, preferred_range};
pub use fights::{Contender, FIGHT_LIMIT, Fight, duel, hunt, raid};
```

`crates/game/src/balance/bot.rs`:

```rust
use fightworld_protocol::{Action, ClassId, DeployableKind, EntityState, SelfState};

use crate::combat::defs::{Effect, SKILL_UNLOCK_LEVELS, TURRET_RANGE, kit};
use crate::combat::status::StatusKind;
use crate::world::MoveInput;

/// What a scripted fighter knows when it decides: what a client would.
pub struct View<'a> {
    pub class: ClassId,
    pub me: &'a EntityState,
    pub you: &'a SelfState,
    /// Share of its health left, 0 to 1.
    pub health: f32,
    /// Whom it fights; `None` when nobody is in sight.
    pub foe: Option<&'a EntityState>,
}

/// Centre-to-centre distance a class likes to fight from.
pub fn preferred_range(class: ClassId) -> f32 {
    match class {
        ClassId::Knight | ClassId::Barbarian | ClassId::Rogue => 1.5,
        ClassId::Engineer => 6.0,
        ClassId::Ranger | ClassId::Mage | ClassId::Druid => 12.0,
    }
}

/// One tick of a simple, fair player: close to (or back off to) its preferred range, face the foe,
/// and use the last-unlocked ready skill that fits the moment, else the basic attack. It never
/// dodges or drinks, so classes are compared on their kits alone.
pub fn decide(view: &View) -> MoveInput {
    let idle = MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::None };
    let Some(foe) = view.foe else { return idle };
    let (dx, dz) = (foe.x - view.me.x, foe.z - view.me.z);
    let distance = dx.hypot(dz).max(1e-3);
    let (to_x, to_z) = (dx / distance, dz / distance);
    let want = preferred_range(view.class);
    let (move_x, move_z) = if distance > want + 1.0 {
        (to_x, to_z)
    } else if distance < want - 2.0 {
        (-to_x, -to_z)
    } else {
        (0.0, 0.0)
    };

    let kit = kit(view.class);
    let chosen = (0..3).rev().find(|&i| {
        let skill = &kit.skills[i];
        view.you.level >= SKILL_UNLOCK_LEVELS[i]
            && view.you.cooldowns[i + 1] <= 0.0
            && view.you.resource >= skill.cost
            && fits(&skill.effect, distance, view.health)
    });
    let action = match chosen {
        Some(i) => [Action::Skill1, Action::Skill2, Action::Skill3][i],
        None if view.you.cooldowns[0] <= 0.0 && fits(&kit.attack.effect, distance, view.health) => Action::Attack,
        None => Action::None,
    };
    // A blink is an escape: it goes away from the foe.
    let away = chosen.is_some_and(|i| matches!(kit.skills[i].effect, Effect::Teleport { .. }));
    let (aim_x, aim_z) = if away { (-to_x, -to_z) } else { (to_x, to_z) };
    MoveInput { seq: 0, move_x, move_z, aim_x, aim_z, action }
}

/// Whether an effect is worth using with the foe `distance` away and `health` left.
fn fits(effect: &Effect, distance: f32, health: f32) -> bool {
    match *effect {
        Effect::Arc { range, .. } => distance <= range,
        Effect::Nova { radius, .. } => distance <= radius,
        Effect::Shots { shot, .. } => distance <= shot.range * 0.9,
        Effect::Dash { distance: reach, .. } => (3.0..=reach + 1.0).contains(&distance),
        Effect::Teleport { .. } => distance < 4.0,
        Effect::SelfStatus { kind, .. } => match kind {
            StatusKind::Block => distance < 4.0 && health < 0.9,
            StatusKind::Enrage => distance < 5.0,
            StatusKind::Stealth => health < 0.5,
            StatusKind::Regen(_) => health < 0.7,
            _ => false,
        },
        Effect::Deploy { kind: DeployableKind::Turret } => distance <= TURRET_RANGE,
        Effect::Deploy { kind: DeployableKind::Trap } => distance < 4.0,
    }
}
```

`crates/game/src/balance/fights.rs`:

```rust
use fightworld_protocol::{Appearance, ClassId, EntityId, EquipSlot, Event, MonsterKind, Rarity};

use super::bot::{View, decide};
use crate::items::defs::gear;
use crate::map::WorldMap;
use crate::movement::TICK_DT;
use crate::world::{MoveInput, Progress, World};

/// Fights still going after this many seconds end in a draw.
pub const FIGHT_LIMIT: f32 = 90.0;
/// The size of the real world, so a fighter backing away meets its edge as it would there.
const ARENA_RADIUS: f32 = 250.0;
/// Where a raided monster starts, from the party.
const RAID_DISTANCE: f32 = 10.0;

/// A scripted player: class, level and the rarity of the class gear it wears.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contender {
    pub class: ClassId,
    pub level: u32,
    pub gear: Rarity,
}

impl Contender {
    /// Wearing what a player of `level` usually has: starter gear, rare from level 10, epic from 20.
    pub fn typical(class: ClassId, level: u32) -> Self {
        let gear = match level {
            0..=9 => Rarity::Common,
            10..=19 => Rarity::Rare,
            _ => Rarity::Epic,
        };
        Self { class, level, gear }
    }
}

/// How a fight went, seen from the first side.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fight {
    /// `Some(true)` if the first side won, `Some(false)` if it lost, `None` for a draw: time ran
    /// out, or both sides fell on the same tick.
    pub won: Option<bool>,
    pub seconds: f32,
    /// Share of the first side's total health left at the end.
    pub health_left: f32,
    /// Share of the second side's total health left at the end.
    pub foe_health_left: f32,
}

impl Fight {
    /// The same fight, seen from the second side.
    pub fn flipped(self) -> Fight {
        Fight {
            won: self.won.map(|won| !won),
            seconds: self.seconds,
            health_left: self.foe_health_left,
            foe_health_left: self.health_left,
        }
    }
}

/// Two players fight, starting `distance` apart.
pub fn duel(a: Contender, b: Contender, distance: f32) -> Fight {
    let mut w = arena();
    let first = enter(&mut w, a, -distance / 2.0, 0.0);
    let second = enter(&mut w, b, distance / 2.0, 0.0);
    play(&mut w, vec![(first, Some(a.class))], vec![(second, Some(b.class))])
}

/// A player against a monster of `kind` and `level`, starting `distance` apart.
pub fn hunt(hunter: Contender, kind: MonsterKind, level: u32, distance: f32) -> Fight {
    let mut w = arena();
    let player = enter(&mut w, hunter, 0.0, 0.0);
    let monster = w.add_monster(kind, distance, 0.0, level);
    play(&mut w, vec![(player, Some(hunter.class))], vec![(monster, None)])
}

/// A party against one monster. Party members can hurt each other, as in the game.
pub fn raid(party: &[Contender], kind: MonsterKind, level: u32) -> Fight {
    let mut w = arena();
    let spread = party.len() as f32 - 1.0;
    let players = party
        .iter()
        .enumerate()
        .map(|(i, c)| (enter(&mut w, *c, 0.0, i as f32 * 2.0 - spread), Some(c.class)))
        .collect();
    let monster = w.add_monster(kind, RAID_DISTANCE, 0.0, level);
    play(&mut w, players, vec![(monster, None)])
}

fn arena() -> World {
    let mut w = World::new(WorldMap::empty(ARENA_RADIUS));
    w.set_spawning(false);
    w
}

fn enter(w: &mut World, c: Contender, x: f32, z: f32) -> EntityId {
    let mut progress = Progress::new(c.class);
    progress.level = c.level;
    progress.inventory.weapon = gear(c.class, EquipSlot::Weapon, c.gear);
    progress.inventory.offhand = gear(c.class, EquipSlot::OffHand, c.gear);
    let appearance = Appearance { class: c.class, color_scheme: 0, show_headgear: true, show_back: true };
    let id = w.join(c.class.name(), appearance, progress);
    w.place(id, x, z, 0.0);
    w.end_protection(id);
    id
}

/// A side of a fight: each member, and its class if a scripted player drives it (a monster's own
/// AI drives it otherwise).
type Side = Vec<(EntityId, Option<ClassId>)>;

/// Runs the fight to its end. Fallen players are taken out of the world so they do not respawn.
fn play(w: &mut World, first: Side, second: Side) -> Fight {
    let max = [total_max(w, &first), total_max(w, &second)];
    let mut alive = [first, second];
    let ticks = (FIGHT_LIMIT / TICK_DT).round() as u32;
    for tick in 1..=ticks {
        for side in 0..2 {
            for &(id, class) in &alive[side] {
                if let Some(class) = class {
                    let input = steer(w, id, class, &alive[1 - side]);
                    w.queue_input(id, input);
                }
            }
        }
        w.tick();
        let fallen: Vec<EntityId> = w
            .drain_events()
            .iter()
            .filter_map(|e| match e {
                Event::Died { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        for side in &mut alive {
            side.retain(|(id, _)| !fallen.contains(id));
        }
        for id in fallen {
            w.remove_player(id);
        }
        let seconds = tick as f32 * TICK_DT;
        let left = |side: usize| total_hp(w, &alive[side]) / max[side];
        match (alive[0].is_empty(), alive[1].is_empty()) {
            (true, true) => return Fight { won: None, seconds, health_left: 0.0, foe_health_left: 0.0 },
            (true, false) => return Fight { won: Some(false), seconds, health_left: 0.0, foe_health_left: left(1) },
            (false, true) => return Fight { won: Some(true), seconds, health_left: left(0), foe_health_left: 0.0 },
            (false, false) => {}
        }
    }
    let left = |side: usize| total_hp(w, &alive[side]) / max[side];
    Fight { won: None, seconds: FIGHT_LIMIT, health_left: left(0), foe_health_left: left(1) }
}

/// A scripted player's input this tick: it fights the nearest foe it can see.
fn steer(w: &World, id: EntityId, class: ClassId, foes: &Side) -> MoveInput {
    let visible = w.states_for(id);
    let (Some(me), Some(you)) = (visible.iter().find(|s| s.id == id), w.self_state(id)) else {
        return MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Default::default() };
    };
    let health = me.hp as f32 / w.info(id).map_or(1.0, |i| i.max_hp.max(1) as f32);
    let distance = |s: &&fightworld_protocol::EntityState| (s.x - me.x).hypot(s.z - me.z);
    let foe = visible
        .iter()
        .filter(|s| foes.iter().any(|(f, _)| *f == s.id))
        .min_by(|a, b| distance(a).total_cmp(&distance(b)));
    decide(&View { class, me, you: &you, health, foe })
}

fn total_max(w: &World, side: &Side) -> f32 {
    side.iter().filter_map(|(id, _)| w.info(*id)).map(|i| i.max_hp as f32).sum::<f32>().max(1.0)
}

fn total_hp(w: &World, side: &Side) -> f32 {
    side.iter()
        .filter_map(|(id, _)| w.states_for(*id).into_iter().find(|s| s.id == *id))
        .map(|s| s.hp as f32)
        .sum()
}
```

Add `pub mod balance;` to `crates/game/src/lib.rs`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p fightworld-game --test balance`
Expected: all PASS. If `a_novice_falls_to_a_boss` or `a_veteran_cuts_down_a_fresh_skeleton_quickly` fails, print the `Fight` (`dbg!`) before changing anything. Each is about a 20-level gap, so a failure points to a harness bug such as a fighter never getting its input or never seeing its foe, not to balance.

- [ ] **Step 5: Lints and the whole crate**

Run: `cargo test -p fightworld-game && cargo clippy -p fightworld-game --all-targets && cargo fmt --check`
Expected: PASS, no warnings.

- [ ] **Step 6: Commit**

```bash
git add crates/game/src/balance crates/game/src/lib.rs crates/game/tests/balance.rs
git commit -m "Add scripted fighters that play whole fights inside the simulation"
```

---

### Task 4: The balance report and a baseline

**Files:**
- Create: `crates/game/src/balance/survey.rs`, `crates/game/src/balance/pace.rs`, `crates/game/examples/balance.rs`, `docs/balance.md`
- Generate: `docs/balance-report.md`
- Modify: `crates/game/src/balance/mod.rs`, `crates/game/src/items/loot.rs`, `crates/game/tests/balance.rs`, `crates/game/tests/loot.rs`

**Interfaces:**
- Consumes: everything Task 3 produces; `progress::{xp_to_next, monster_xp_base, LEVEL_CAP}`; `monsters::defs::{monster, LootTier}`; `items::defs::{find, item, gear, starter_weapon}`.
- Produces:
  - `items::loot::mean_gold(LootTier, u32) -> f32`
  - `balance::{STARTS, DUEL_LEVELS, HUNT_LEVELS, RAID_LEVELS, PARTY_SIZE, HUNT_DISTANCE, COMMONS, ELITES, BOSSES}`
  - `balance::Record` (`wins`, `losses`, `draws`, `seconds`, `lost_in_wins`; `add`, `merge`, `fights`, `win_share`, `draw_share`, `median_seconds`, `median_lost`)
  - `balance::median(&[f32]) -> f32`
  - `balance::DuelGrid { level, cells }` with `DuelGrid::run(u32)` and `overall(usize) -> Record`
  - `balance::hunts(ClassId, &[MonsterKind], u32) -> Record`, `balance::raids(ClassId, MonsterKind, u32, usize) -> Fight`, `balance::common_kill_seconds(u32) -> f32`
  - `balance::{TRAVEL_SECONDS, kills_to_reach, minutes_to_reach, kills_to_afford}`

- [ ] **Step 1: Write the failing tests**

Append to `crates/game/tests/loot.rs`:

```rust
#[test]
fn mean_gold_is_the_middle_of_the_roll() {
    use fightworld_game::items::loot::{mean_gold, monster_loot};
    use fightworld_game::monsters::defs::LootTier;
    use fightworld_game::rng::Rng;
    assert_eq!(mean_gold(LootTier::Common, 10), 20.0);
    assert_eq!(mean_gold(LootTier::Boss, 1), 15.0);
    let mut rng = Rng::new(9);
    let rolls = 4000;
    let total: u32 = (0..rolls).map(|_| monster_loot(&mut rng, LootTier::Common, 10).gold).sum();
    let average = total as f32 / rolls as f32;
    assert!((19.0..=21.0).contains(&average), "rolled {average} on average");
}
```

Append to `crates/game/tests/balance.rs`:

```rust
use fightworld_game::balance::{Fight, Record, kills_to_afford, kills_to_reach, median, minutes_to_reach};

#[test]
fn a_record_tallies_wins_draws_and_the_health_lost_in_wins() {
    let mut record = Record::default();
    record.add(Fight { won: Some(true), seconds: 4.0, health_left: 0.75, foe_health_left: 0.0 });
    record.add(Fight { won: Some(false), seconds: 9.0, health_left: 0.0, foe_health_left: 0.5 });
    record.add(Fight { won: None, seconds: 90.0, health_left: 0.5, foe_health_left: 0.5 });
    assert_eq!((record.wins, record.losses, record.draws, record.fights()), (1, 1, 1, 3));
    assert!((record.win_share() - 1.0 / 3.0).abs() < 1e-6);
    assert_eq!(record.median_seconds(), 9.0);
    assert_eq!(record.median_lost(), 0.25);
    assert_eq!(Record::default().median_lost(), 1.0, "no wins counts as losing everything");
    assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
}

#[test]
fn levelling_and_gold_arithmetic() {
    // Level 1 to 2 needs 100 XP; an equal-level common monster at level 1 is worth 10.
    assert_eq!(kills_to_reach(2), 10.0);
    // Ten kills of 5 s each, plus travel.
    let minutes = minutes_to_reach(2, |_| 5.0);
    let expected = 10.0 * (5.0 + fightworld_game::balance::TRAVEL_SECONDS) / 60.0;
    assert!((minutes - expected).abs() < 1e-4);
    // A level-10 common drops 20 gold on average, so 80 gold takes 4 kills.
    assert_eq!(kills_to_afford(80, 10), 4.0);
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fightworld-game --test loot --test balance`
Expected: FAIL to compile: `mean_gold`, `Record`, `kills_to_reach` and the others are not found.

- [ ] **Step 3: Implement**

In `crates/game/src/items/loot.rs`, under `tier_odds`:

```rust
/// The gold a monster of `tier` and `level` drops on average.
pub fn mean_gold(tier: LootTier, level: u32) -> f32 {
    let ((low, high), _, _) = tier_odds(tier);
    (low + high) / 2.0 * level.max(1) as f32
}
```

`crates/game/src/balance/pace.rs`:

```rust
use crate::items::loot::mean_gold;
use crate::monsters::defs::LootTier;
use crate::progress::{monster_xp_base, xp_to_next};

/// Seconds between kills spent finding the next monster and catching breath.
pub const TRAVEL_SECONDS: f32 = 15.0;

/// Equal-level common monsters a new character kills to reach `level`.
pub fn kills_to_reach(level: u32) -> f32 {
    (1..level).map(kills_at).sum()
}

/// Minutes to reach `level` when a kill at level `l` takes `fight_seconds(l)` plus travel.
pub fn minutes_to_reach(level: u32, fight_seconds: impl Fn(u32) -> f32) -> f32 {
    (1..level).map(|l| kills_at(l) * (fight_seconds(l) + TRAVEL_SECONDS)).sum::<f32>() / 60.0
}

/// Equal-level common kills whose gold pays `price` at `level`.
pub fn kills_to_afford(price: u32, level: u32) -> f32 {
    price as f32 / mean_gold(LootTier::Common, level)
}

/// Equal-level common kills from `level` to the next.
fn kills_at(level: u32) -> f32 {
    xp_to_next(level) as f32 / monster_xp_base(LootTier::Common, level)
}
```

`crates/game/src/balance/survey.rs`:

```rust
//! Whole sets of fights, the same ones for the report and the balance targets.

use fightworld_protocol::{ClassId, MonsterKind};

use super::fights::{Contender, Fight, duel, hunt, raid};
use crate::monsters::defs::monster;

/// Distances every pairing starts from: in melee, mid range, long range.
pub const STARTS: [f32; 3] = [6.0, 14.0, 24.0];
pub const DUEL_LEVELS: [u32; 3] = [6, 15, 25];
pub const HUNT_LEVELS: [u32; 3] = [3, 12, 24];
pub const RAID_LEVELS: [u32; 2] = [12, 24];
pub const PARTY_SIZE: usize = 3;
/// Where a hunted monster starts: inside every monster's aggro range.
pub const HUNT_DISTANCE: f32 = 10.0;
pub const COMMONS: [MonsterKind; 6] = [
    MonsterKind::SkeletonMinion,
    MonsterKind::SkeletonRogue,
    MonsterKind::SkeletonWarrior,
    MonsterKind::SkeletonMage,
    MonsterKind::OrcRaider,
    MonsterKind::PlantWarrior,
];
pub const ELITES: [MonsterKind; 3] = [MonsterKind::Necromancer, MonsterKind::OrcBrute, MonsterKind::Werewolf];
pub const BOSSES: [MonsterKind; 2] = [MonsterKind::SkeletonGolem, MonsterKind::BlackKnight];

/// A tally of fights from one side's point of view.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Record {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    /// How long each fight lasted.
    pub seconds: Vec<f32>,
    /// Share of health lost in each fight that was won.
    pub lost_in_wins: Vec<f32>,
}

impl Record {
    pub fn add(&mut self, fight: Fight) {
        match fight.won {
            Some(true) => {
                self.wins += 1;
                self.lost_in_wins.push(1.0 - fight.health_left);
            }
            Some(false) => self.losses += 1,
            None => self.draws += 1,
        }
        self.seconds.push(fight.seconds);
    }

    pub fn merge(&mut self, other: &Record) {
        self.wins += other.wins;
        self.losses += other.losses;
        self.draws += other.draws;
        self.seconds.extend(&other.seconds);
        self.lost_in_wins.extend(&other.lost_in_wins);
    }

    pub fn fights(&self) -> u32 {
        self.wins + self.losses + self.draws
    }

    pub fn win_share(&self) -> f32 {
        self.wins as f32 / self.fights().max(1) as f32
    }

    pub fn draw_share(&self) -> f32 {
        self.draws as f32 / self.fights().max(1) as f32
    }

    pub fn median_seconds(&self) -> f32 {
        median(&self.seconds)
    }

    /// Median share of health lost in the fights it won; 1 if it won none.
    pub fn median_lost(&self) -> f32 {
        if self.lost_in_wins.is_empty() { 1.0 } else { median(&self.lost_in_wins) }
    }
}

/// The middle value (the upper one of an even count); 0 for none.
pub fn median(values: &[f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted[sorted.len() / 2]
}

/// Every class against every other at one level, from every start, with each on the left once.
pub struct DuelGrid {
    pub level: u32,
    /// `cells[a][b]` is class `a`'s record against class `b`, indexed as in `ClassId::ALL`.
    pub cells: Vec<Vec<Record>>,
}

impl DuelGrid {
    pub fn run(level: u32) -> Self {
        let n = ClassId::ALL.len();
        let mut cells = vec![vec![Record::default(); n]; n];
        for (a, &left) in ClassId::ALL.iter().enumerate() {
            for (b, &right) in ClassId::ALL.iter().enumerate() {
                if a == b {
                    continue;
                }
                for distance in STARTS {
                    let fight = duel(Contender::typical(left, level), Contender::typical(right, level), distance);
                    cells[a][b].add(fight);
                    cells[b][a].add(fight.flipped());
                }
            }
        }
        Self { level, cells }
    }

    /// Class `a`'s record against everyone.
    pub fn overall(&self, a: usize) -> Record {
        let mut all = Record::default();
        for record in &self.cells[a] {
            all.merge(record);
        }
        all
    }
}

/// One class against each of `kinds`, one at a time, at `level` plus each kind's own level bonus
/// (what a player meets hunting where monsters have its level).
pub fn hunts(class: ClassId, kinds: &[MonsterKind], level: u32) -> Record {
    let mut record = Record::default();
    for &kind in kinds {
        let foe_level = level + monster(kind).level_bonus;
        record.add(hunt(Contender::typical(class, level), kind, foe_level, HUNT_DISTANCE));
    }
    record
}

/// `size` players of one class against a monster of `kind`, at `level` plus its level bonus.
pub fn raids(class: ClassId, kind: MonsterKind, level: u32, size: usize) -> Fight {
    raid(&vec![Contender::typical(class, level); size], kind, level + monster(kind).level_bonus)
}

/// Median seconds an equal-level common monster takes to kill, over every class and kind.
pub fn common_kill_seconds(level: u32) -> f32 {
    let mut all = Record::default();
    for class in ClassId::ALL {
        all.merge(&hunts(class, &COMMONS, level));
    }
    all.median_seconds()
}
```

Update `crates/game/src/balance/mod.rs`:

```rust
mod bot;
mod fights;
mod pace;
mod survey;

pub use bot::{View, decide, preferred_range};
pub use fights::{Contender, FIGHT_LIMIT, Fight, duel, hunt, raid};
pub use pace::{TRAVEL_SECONDS, kills_to_afford, kills_to_reach, minutes_to_reach};
pub use survey::{
    BOSSES, COMMONS, DUEL_LEVELS, DuelGrid, ELITES, HUNT_DISTANCE, HUNT_LEVELS, PARTY_SIZE, RAID_LEVELS, Record, STARTS,
    common_kill_seconds, hunts, median, raids,
};
```

- [ ] **Step 4: Run the tests**

Run: `cargo test -p fightworld-game --test loot --test balance`
Expected: PASS.

- [ ] **Step 5: Write the report example**

`crates/game/examples/balance.rs`:

```rust
//! The balance report: every measured table, as Markdown.
//!
//! cargo run --release -p fightworld-game --example balance > docs/balance-report.md

use fightworld_game::balance::{
    BOSSES, COMMONS, DUEL_LEVELS, DuelGrid, ELITES, HUNT_DISTANCE, HUNT_LEVELS, PARTY_SIZE, RAID_LEVELS, Record, STARTS,
    TRAVEL_SECONDS, common_kill_seconds, hunts, kills_to_afford, kills_to_reach, minutes_to_reach, raids,
};
use fightworld_game::items::defs::{find, gear, item, starter_weapon};
use fightworld_game::monsters::defs::monster;
use fightworld_game::progress::LEVEL_CAP;
use fightworld_protocol::{ClassId, EquipSlot, MonsterKind, Rarity};

fn main() {
    println!("# Balance report\n");
    println!(
        "Generated by `cargo run --release -p fightworld-game --example balance`; do not edit. \
         The targets and the history of changes are in `balance.md`.\n"
    );
    for level in DUEL_LEVELS {
        print_duels(&DuelGrid::run(level));
    }
    print_hunts();
    print_monsters();
    print_bosses();
    print_pace();
    print_gold();
}

fn pct(share: f32) -> String {
    format!("{:.0}%", share * 100.0)
}

fn cell(record: &Record) -> String {
    format!("{}/{} · {:.1} s · {}", record.wins, record.fights(), record.median_seconds(), pct(record.median_lost()))
}

fn print_duels(grid: &DuelGrid) {
    println!("## Duels at level {}\n", grid.level);
    println!(
        "Wins out of {} against each class: {} starts, each side on the left once. Typical gear for the level.\n",
        2 * STARTS.len(),
        STARTS.len()
    );
    let names: Vec<&str> = ClassId::ALL.iter().map(|c| c.name()).collect();
    println!("| | {} | Overall | Draws | Median s |", names.join(" | "));
    println!("|---|{}---|---|---|", "---|".repeat(names.len()));
    for (a, name) in names.iter().enumerate() {
        let cells: Vec<String> = (0..names.len())
            .map(|b| if a == b { "–".to_string() } else { grid.cells[a][b].wins.to_string() })
            .collect();
        let all = grid.overall(a);
        println!(
            "| {name} | {} | {} | {} | {:.1} |",
            cells.join(" | "),
            pct(all.win_share()),
            all.draws,
            all.median_seconds()
        );
    }
    println!();
}

fn print_hunts() {
    println!("## Hunting, by class\n");
    println!(
        "One player against one monster at a time, of the player's level plus the monster's own bonus, starting \
         {HUNT_DISTANCE} apart. Each cell: wins, median seconds, median health lost in a win.\n"
    );
    print!("| Class |");
    for level in HUNT_LEVELS {
        print!(" Commons, level {level} | Elites, level {level} |");
    }
    println!();
    println!("|---|{}", "---|---|".repeat(HUNT_LEVELS.len()));
    for class in ClassId::ALL {
        print!("| {} |", class.name());
        for level in HUNT_LEVELS {
            print!(" {} | {} |", cell(&hunts(class, &COMMONS, level)), cell(&hunts(class, &ELITES, level)));
        }
        println!();
    }
    println!();
}

fn print_monsters() {
    println!("## Hunting, by monster\n");
    println!("The same fights, totalled over the seven classes.\n");
    print!("| Monster |");
    for level in HUNT_LEVELS {
        print!(" Level {level} |");
    }
    println!();
    println!("|---|{}", "---|".repeat(HUNT_LEVELS.len()));
    let kinds: Vec<MonsterKind> = COMMONS.iter().chain(ELITES.iter()).copied().collect();
    for kind in kinds {
        print!("| {} |", monster(kind).name);
        for level in HUNT_LEVELS {
            let mut all = Record::default();
            for class in ClassId::ALL {
                all.merge(&hunts(class, &[kind], level));
            }
            print!(" {} |", cell(&all));
        }
        println!();
    }
    println!();
}

fn print_bosses() {
    println!("## Bosses\n");
    println!(
        "Alone, and in a party of {PARTY_SIZE} of one class. Each cell: the outcome, seconds, and the boss's \
         health left.\n"
    );
    print!("| Class |");
    for kind in BOSSES {
        for level in RAID_LEVELS {
            print!(" {}, {level}, alone | party |", monster(kind).name);
        }
    }
    println!();
    println!("|---|{}", "---|---|".repeat(BOSSES.len() * RAID_LEVELS.len()));
    for class in ClassId::ALL {
        print!("| {} |", class.name());
        for kind in BOSSES {
            for level in RAID_LEVELS {
                for size in [1, PARTY_SIZE] {
                    let fight = raids(class, kind, level, size);
                    let outcome = match fight.won {
                        Some(true) => "won",
                        Some(false) => "lost",
                        None => "draw",
                    };
                    print!(" {outcome} · {:.0} s · {} |", fight.seconds, pct(fight.foe_health_left));
                }
            }
        }
        println!();
    }
    println!();
}

fn print_pace() {
    let seconds: Vec<f32> = (1..LEVEL_CAP).map(common_kill_seconds).collect();
    let fight = |level: u32| seconds[(level - 1) as usize];
    println!("## Levelling\n");
    println!(
        "Killing only equal-level common monsters: the median fight at each level plus {TRAVEL_SECONDS} s to find \
         the next.\n"
    );
    println!("| Level | Kills | Hours |\n|---|---|---|");
    for level in [3, 6, 10, 15, 20, 25, 30] {
        println!("| {level} | {:.0} | {:.1} |", kills_to_reach(level), minutes_to_reach(level, fight) / 60.0);
    }
    println!();
}

fn print_gold() {
    println!("## Gold\n");
    println!("Equal-level common kills whose gold pays for each thing. Items found and sold are not counted.\n");
    println!("| Buy | Price | Level 3 | Level 10 | Level 20 |\n|---|---|---|---|---|");
    let wares = [
        ("Health Potion", find("health_potion")),
        ("Large Health Potion", find("large_health_potion")),
        ("Common class weapon", Some(starter_weapon(ClassId::Knight))),
        ("Rare class weapon", gear(ClassId::Knight, EquipSlot::Weapon, Rarity::Rare)),
    ];
    for (label, id) in wares {
        let price = id.and_then(item).and_then(|d| d.price()).expect("the innkeeper sells it");
        println!(
            "| {label} | {price} | {:.1} | {:.1} | {:.1} |",
            kills_to_afford(price, 3),
            kills_to_afford(price, 10),
            kills_to_afford(price, 20)
        );
    }
    println!();
}
```

- [ ] **Step 6: Generate the baseline**

Run: `cargo run --release -p fightworld-game --example balance > docs/balance-report.md`
Expected: completes in under a minute and writes six sections of tables. Read the file and check nothing is obviously broken: no class at 0 wins everywhere, no all-draw rows. A broken table means a harness bug; fix it in Task 3's code, with a test, before going on.

- [ ] **Step 7: Write `docs/balance.md`**

```markdown
# Balance

The numbers are tuned against the targets below, measured by scripted fighters that play whole fights inside the simulation (`crates/game/src/balance/`). A scripted fighter closes to its class's preferred range, faces its foe, and uses the last-unlocked ready skill that fits the moment, else its basic attack. It never dodges or drinks, so classes are compared on their kits alone. Real players will do better, and an attentive one much better.

- Measured tables: `balance-report.md`, regenerated with `cargo run --release -p fightworld-game --example balance > docs/balance-report.md`.
- The targets as tests: `crates/game/tests/balance_bands.rs`.

## Targets

| What | Target |
|---|---|
| Duels, each class's share of wins against all others, at levels 6, 15 and 25 | 30–70% |
| Duels, median length / share ending in a draw | 6–30 s / at most 10% |
| Equal-level common monsters, per class at levels 3, 12 and 24 | wins at least 90%, median fight 2–10 s, median health lost at most 50% |
| Equal-level elites, per class at those levels | wins at least half, median health lost at least 20% |
| Bosses at levels 12 and 24 (plus their bonus) | alone: at most 2 of 7 classes win; in a party of 3: at least 5 of 7 classes win |
| Levelling, equal-level commons only, 15 s between fights | level 6 in 15–45 min, level 15 in 1.5–5 h, level 30 in 5–20 h |
| Gold, equal-level common kills | a Health Potion within 5 kills at level 3; a rare class weapon in 10–40 kills at level 10 |

## Baseline

(Task 4: paste the summary of the first report here: each target, the measured value, in or out.)

## Changes

| File | Number | Before → after | Why |
|---|---|---|---|
```

Fill the **Baseline** section from the report: one line per target row, with the measured value and "in" or "out".

- [ ] **Step 8: Lints, then commit**

Run: `cargo test -p fightworld-game && cargo clippy -p fightworld-game --all-targets --examples && cargo fmt --check`
Expected: PASS.

```bash
git add crates/game/src/balance crates/game/src/items/loot.rs crates/game/tests/balance.rs crates/game/tests/loot.rs crates/game/examples/balance.rs docs/balance.md docs/balance-report.md
git commit -m "Measure balance and record a baseline report"
```

- [ ] **Step 9: Checkpoint: stop and show the user**

Show the user the **Baseline** section and the out-of-band rows of `docs/balance-report.md`. Ask them to confirm or change the targets before tuning, especially:
- The gold target. Shop gear currently costs `2 × value`, and `value` is also what the innkeeper pays for a found item, so making gear dearer also makes selling found gear richer.
- The levelling hours.

Update the Targets table with whatever they decide, and commit it as "Agree the balance targets". Do not start Task 5 until they answer.

---

### Task 5: The balance targets as tests, and the tuning

**Files:**
- Create: `crates/game/tests/balance_bands.rs`
- Modify (numbers only): `crates/game/src/combat/defs.rs`, `crates/game/src/monsters/defs.rs`, `crates/game/src/progress.rs`, `crates/game/src/items/loot.rs`, `crates/game/src/items/defs.rs`
- Modify as numbers move: tests that assert a tuned literal (see step 6), `README.md` if a stated number changes, `docs/balance.md`, `docs/balance-report.md`

**Interfaces:**
- Consumes: everything in `balance` from Tasks 3–4.
- Produces: nothing new; tuned numbers.

- [ ] **Step 1: Write the target tests**

Use the targets as agreed at the Task 4 checkpoint; the values below are the proposals. Each test collects every miss before failing, so one run shows everything that is off.

`crates/game/tests/balance_bands.rs`:

```rust
//! The balance targets of `docs/balance.md`. When one fails, the measured tables are one command
//! away: cargo run --release -p fightworld-game --example balance > docs/balance-report.md

use std::sync::OnceLock;

use fightworld_game::balance::{
    BOSSES, COMMONS, DUEL_LEVELS, DuelGrid, ELITES, HUNT_LEVELS, PARTY_SIZE, RAID_LEVELS, Record, common_kill_seconds,
    hunts, kills_to_afford, minutes_to_reach, raids,
};
use fightworld_game::items::defs::{find, gear, item};
use fightworld_game::monsters::defs::monster;
use fightworld_game::progress::LEVEL_CAP;
use fightworld_protocol::{ClassId, EquipSlot, Rarity};

/// The duels take a while, so every test shares one run of them.
fn grids() -> &'static [DuelGrid] {
    static GRIDS: OnceLock<Vec<DuelGrid>> = OnceLock::new();
    GRIDS.get_or_init(|| DUEL_LEVELS.into_iter().map(DuelGrid::run).collect())
}

fn report(misses: Vec<String>, target: &str) {
    assert!(misses.is_empty(), "{target}:\n  {}", misses.join("\n  "));
}

#[test]
fn every_class_wins_between_a_third_and_two_thirds_of_its_duels() {
    let mut misses = Vec::new();
    for grid in grids() {
        for (a, class) in ClassId::ALL.iter().enumerate() {
            let share = grid.overall(a).win_share();
            if !(0.3..=0.7).contains(&share) {
                misses.push(format!("{} at level {}: {:.0}%", class.name(), grid.level, share * 100.0));
            }
        }
    }
    report(misses, "duel win shares outside 30-70%");
}

#[test]
fn duels_take_long_enough_to_react_to_and_rarely_run_out_of_time() {
    let mut misses = Vec::new();
    for grid in grids() {
        let mut all = Record::default();
        for a in 0..ClassId::ALL.len() {
            all.merge(&grid.overall(a));
        }
        let median = all.median_seconds();
        if !(6.0..=30.0).contains(&median) {
            misses.push(format!("level {}: median duel {median:.1} s", grid.level));
        }
        if all.draw_share() > 0.1 {
            misses.push(format!("level {}: {:.0}% draws", grid.level, all.draw_share() * 100.0));
        }
    }
    report(misses, "duel lengths outside 6-30 s or over 10% draws");
}

#[test]
fn every_class_beats_equal_level_commons_without_much_trouble() {
    let mut misses = Vec::new();
    for class in ClassId::ALL {
        for level in HUNT_LEVELS {
            let r = hunts(class, &COMMONS, level);
            let (wins, seconds, lost) = (r.win_share(), r.median_seconds(), r.median_lost());
            if wins < 0.9 || !(2.0..=10.0).contains(&seconds) || lost > 0.5 {
                misses.push(format!(
                    "{} at level {level}: wins {:.0}%, {seconds:.1} s, loses {:.0}%",
                    class.name(),
                    wins * 100.0,
                    lost * 100.0
                ));
            }
        }
    }
    report(misses, "commons: want wins >= 90%, 2-10 s, health lost <= 50%");
}

#[test]
fn elites_are_a_real_fight_but_a_fair_one() {
    let mut misses = Vec::new();
    for class in ClassId::ALL {
        for level in HUNT_LEVELS {
            let r = hunts(class, &ELITES, level);
            if r.win_share() < 0.5 || r.median_lost() < 0.2 {
                misses.push(format!(
                    "{} at level {level}: wins {:.0}%, loses {:.0}%",
                    class.name(),
                    r.win_share() * 100.0,
                    r.median_lost() * 100.0
                ));
            }
        }
    }
    report(misses, "elites: want wins >= 50% and health lost >= 20%");
}

#[test]
fn bosses_need_a_party() {
    let mut misses = Vec::new();
    for kind in BOSSES {
        for level in RAID_LEVELS {
            let wins = |size: usize| {
                ClassId::ALL.iter().filter(|&&class| raids(class, kind, level, size).won == Some(true)).count()
            };
            let (alone, party) = (wins(1), wins(PARTY_SIZE));
            if alone > 2 || party < 5 {
                misses.push(format!(
                    "{} at level {level}: {alone}/7 classes win alone, {party}/7 in a party",
                    monster(kind).name
                ));
            }
        }
    }
    report(misses, "bosses: want at most 2/7 alone and at least 5/7 in a party of 3");
}

#[test]
fn levelling_gets_going_in_an_evening_and_the_cap_takes_many() {
    let seconds: Vec<f32> = (1..LEVEL_CAP).map(common_kill_seconds).collect();
    let hours = |level: u32| minutes_to_reach(level, |l| seconds[(l - 1) as usize]) / 60.0;
    let mut misses = Vec::new();
    for (level, low, high) in [(6, 0.25, 0.75), (15, 1.5, 5.0), (30, 5.0, 20.0)] {
        let h = hours(level);
        if !(low..=high).contains(&h) {
            misses.push(format!("level {level} takes {h:.2} h, want {low}-{high} h"));
        }
    }
    report(misses, "levelling pace");
}

#[test]
fn gold_buys_potions_quickly_and_better_gear_slowly() {
    let price = |id: Option<u16>| id.and_then(item).and_then(|d| d.price()).expect("the innkeeper sells it");
    let mut misses = Vec::new();
    let potion = kills_to_afford(price(find("health_potion")), 3);
    if potion > 5.0 {
        misses.push(format!("a Health Potion costs {potion:.1} level-3 kills, want at most 5"));
    }
    let rare = kills_to_afford(price(gear(ClassId::Knight, EquipSlot::Weapon, Rarity::Rare)), 10);
    if !(10.0..=40.0).contains(&rare) {
        misses.push(format!("a rare weapon costs {rare:.1} level-10 kills, want 10-40"));
    }
    report(misses, "gold");
}
```

- [ ] **Step 2: Run them to see what is off**

Run: `cargo test -p fightworld-game --test balance_bands`
Expected: the out-of-band rows from the Task 4 baseline fail, each listing its misses. Tests that already pass are fine. If everything passes, skip to step 5.

- [ ] **Step 3: Tune, one number at a time**

Repeat until every band test passes:

1. Pick the failing band furthest from its target.
2. Change one number from the knob list below by at most 25%.
3. Rerun `cargo test -p fightworld-game --test balance_bands`. For detail, regenerate the report (Task 4 step 6).
4. If the miss shrank and no other band broke, keep the change and add a row to **Changes** in `docs/balance.md`: file, number, before → after, which target it was for. Otherwise revert it.

Knobs, in order of preference:

| Band | Knobs |
|---|---|
| A class wins too much or too little | That class's `max_hp`, its basic attack damage or cooldown, or the damage of the skill the report shows winning its fights (`combat/defs.rs`) |
| Duels too short or too long | `HP_PER_LEVEL` / `DAMAGE_PER_LEVEL` in `progress.rs` (every class), then class `max_hp` |
| Commons too hard, too easy or too slow | The offending kind's `max_hp` or attack damage (`monsters/defs.rs`; the "by monster" table shows which); for a high-level-only miss, its `HP_PER_LEVEL` / `DAMAGE_PER_LEVEL` |
| Elites, bosses | Their own entries in `monsters/defs.rs` |
| Levelling pace | `monster_xp_base` multipliers or its base `10.0` in `progress.rs`; never `xp_to_next` (spec formula) |
| Gold | `tier_odds` gold in `items/loot.rs`; `gear_value` and potion `value`s in `items/defs.rs` (a value is also the sell price) |

Hard limits:
- Do not change the formulas in Global Constraints, timers, speeds (every monster stays slower than `PLAYER_SPEED`), ranges, or any `key`.
- If 10 kept changes have not brought a band in, or two bands pull against each other, stop. Show the user the report and ask whether to move the target.

- [ ] **Step 4: Rerun the whole crate after tuning**

Run: `cargo test -p fightworld-game`
Expected: some existing tests may now fail because they assert a number that moved. Go on to step 5 with that list.

- [ ] **Step 5: Regenerate the report and check it**

Run: `cargo run --release -p fightworld-game --example balance > docs/balance-report.md`
Then `cargo test -p fightworld-game --test balance_bands`. Expected: PASS.

- [ ] **Step 6: Fix literals that moved**

Run: `cargo test --workspace 2>&1 | grep -E "^test .* FAILED|panicked"`. For each failure, check that it asserts a tuned number rather than a behaviour, then update the literal and leave the test's intent alone. Likely places:
- `tests/combat.rs`: Knight 140 health, 14-damage slash, two swings a second
- `tests/ws.rs`: Knight 140 health, Mage bolt 15
- `tests/bots.rs`: XP 30, health 140
- `tests/progression.rs`, `tests/loot.rs`, `tests/items.rs`

Also run `grep -nE "[0-9]+ (health|damage|gold|seconds|minutes)" README.md` and fix any stated number that changed. If a failure is behavioural rather than numeric, revert the tuning step that caused it.

- [ ] **Step 7: Check save compatibility**

Run: `git diff --stat -- crates/game/src && git diff -U0 -- crates/game/src/items/defs.rs | grep -E '^[-+].*key' || echo "no item keys changed"`
Expected: `no item keys changed`.

- [ ] **Step 8: Full check, then commit**

Run: `cargo test --workspace && cargo clippy --workspace --all-targets && cargo fmt --check`
Expected: PASS.

```bash
git add -A crates docs README.md
git commit -m "Tune the numbers to the balance targets"
```

---

### Task 6: README

**Files:**
- Modify: `README.md`

**Interfaces:** none.

- [ ] **Step 1: Warn about the dev login**

Under **Run with Docker**, after "Open http://localhost:8080 in two browser tabs.", add:

```markdown
`.env.example` turns the dev login on, which lets anyone sign in under any name. Two tabs on the same address share one sign-in; open the second at http://127.0.0.1:8080 to play two characters. Set `DEV_LOGIN=false` before anyone else can reach the server.
```

- [ ] **Step 2: Add "Host a playtest" after "Run with Docker"**

```markdown
## Host a playtest

1. Choose the address players will open and set it as `PUBLIC_URL` in `.env`, for example `https://fightworld.example.com`. Sign-in cookies are marked secure when it starts with `https://`.
2. Serve that address over HTTPS from something that forwards to port 8080 and passes WebSocket upgrades through; with Caddy that is `reverse_proxy localhost:8080`.
3. Set `DEV_LOGIN=false`, choose a new `POSTGRES_PASSWORD`, and set up at least one sign-in provider (below).
4. Run `docker compose up --build -d`. Characters live in the `db-data` volume and survive restarts and rebuilds.

### Google sign-in

1. In the [Google Cloud console](https://console.cloud.google.com/) create a project, then set up its **OAuth consent screen** for **External** users. While the app is in testing, add each player's Google account as a test user, or publish the app.
2. Under **Credentials → Create credentials → OAuth client ID**, choose **Web application** and add `<PUBLIC_URL>/auth/google/callback` as an authorised redirect URI.
3. Put the client ID and secret in `GOOGLE_CLIENT_ID` and `GOOGLE_CLIENT_SECRET`.

### GitHub sign-in

1. Under **GitHub → Settings → Developer settings → OAuth Apps → New OAuth App**, set the homepage URL to `PUBLIC_URL` and the authorization callback URL to `<PUBLIC_URL>/auth/github/callback`.
2. Generate a client secret, then put the client ID and secret in `GITHUB_CLIENT_ID` and `GITHUB_CLIENT_SECRET`.

A provider shows on the sign-in screen only when both of its values are set. After changing `.env`, run `docker compose up -d` again.
```

In **Accounts and characters**, replace the paragraph starting "To enable a provider, register an OAuth app" with:

```markdown
To offer Google or GitHub sign-in, see [Host a playtest](#host-a-playtest).
```

- [ ] **Step 3: Extend "Test" and add "Balance"**

Replace the body of **Test** with:

````markdown
```bash
cargo test --workspace
cargo clippy --workspace --all-targets
cargo fmt --check
```

```bash
cd client && npm run typecheck && npm test
```

`crates/server/tests/bots.rs` plays the game over real sockets: bots fight, die, loot and crowd a living world. `cargo test -p fightworld-protocol` also regenerates `client/src/protocol/*.ts`; commit the result.

## Balance

The numbers are tuned against the targets in `docs/balance.md`, which also records every change made to reach them. `crates/game/tests/balance_bands.rs` checks the targets. When it fails after a change, regenerate the measured tables:

```bash
cargo run --release -p fightworld-game --example balance > docs/balance-report.md
```
````

- [ ] **Step 4: Proof-read the README against the code**

Re-read the whole README. For each number or behaviour it states (timers, limits, prices, monster rules, controls), check it against the source file it names. Fix anything stale, including anything Task 5 moved.

- [ ] **Step 5: Commit**

```bash
git add README.md
git commit -m "Explain hosting a playtest, sign-in setup, the bots and balance"
```

---

### Task 7: Verify the first iteration

**Files:** none, except fixes for anything found. Each fix gets its own test and commit, using superpowers:systematic-debugging.

- [ ] **Step 1: Automated checks**

Run each, and expect each to pass:

```bash
cargo test --workspace
```

```bash
cargo clippy --workspace --all-targets
```

```bash
cargo fmt --check
```

```bash
cd client && npm run typecheck && npm test && npm run build
```

- [ ] **Step 2: PostgreSQL store tests**

Start a throwaway database, run the store tests against it, then remove it:

```bash
docker run -d --rm --name fightworld-test-db -e POSTGRES_PASSWORD=test -p 5433:5432 postgres:17-alpine
```

```bash
TEST_DATABASE_URL=postgres://postgres:test@localhost:5433/postgres cargo test -p fightworld-server --test store
```

```bash
docker stop fightworld-test-db
```

Expected: PASS.

- [ ] **Step 3: A fresh deployment**

Uses its own Compose project, so the normal `db-data` volume is untouched. Stop anything already listening on 8080 first.

```bash
DEV_LOGIN=false docker compose -p fightworld-check up --build -d
```

Open http://localhost:8080 in the Browser pane. Expected: the sign-in screen loads with no provider buttons and no errors in the console. `docker compose -p fightworld-check logs server` shows migrations applied, no panic. Then:

```bash
docker compose -p fightworld-check down -v
```

```bash
DEV_LOGIN=true docker compose -p fightworld-check up --build -d
```

- [ ] **Step 4: The spec's playthrough**

Two players in the Browser pane: tab A at http://localhost:8080, tab B at http://127.0.0.1:8080, each with a dev login and a different class. Check, and note pass or fail for each:

1. Character creation: class, pronoun, colour scheme, accessories, name, live 3D preview.
2. The two fight each other. Damage numbers and health bars agree in both tabs. A kill shows in the world log and on the leaderboard (Tab).
3. Both damage one monster. The kill's XP is split; XP bars move in both.
4. Pick up a monster's drop (F); open the inventory (I); wear and drink.
5. In the tavern: buy, sell, then **Leave the game**. Rejoining finds everything kept.
6. Close a tab in the world, rejoin within 10 s: the character carries on. Close it again and wait out the grace: the character has lost its death drops.
7. Chat both ways (Enter). Minimap sizes (M). Bridges cross at full speed.
8. Day and night, and rain. For a quick look, temporarily lower the day length in `clock.rs`, rebuild, look, and revert without committing.

Take a screenshot of each tab mid-fight for the user.

- [ ] **Step 5: Tear down**

```bash
docker compose -p fightworld-check down -v
```

- [ ] **Step 6: OAuth (only with the user's credentials)**

If the user supplies Google or GitHub credentials in `.env`, sign in once with each through the browser and confirm a character is created. Otherwise report that sign-in with real providers is unverified until credentials are supplied. The spec says as much: "verified once those are supplied".

- [ ] **Step 7: Finish**

Use superpowers:verification-before-completion, then superpowers:requesting-code-review for a whole-branch review, then superpowers:finishing-a-development-branch.
