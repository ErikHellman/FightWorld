//! Scripted players over the real socket: they sign in, fight, die, loot and crowd the server.

mod common;

use std::collections::HashMap;
use std::time::Duration;

use common::{TestServer, character, dev_login, save_character};
use fightworld_game::combat::defs::kit;
use fightworld_game::world::PICKUP_RANGE;
use fightworld_protocol::{
    Action, ClassId, ClientMsg, EntityState, Event, HIT_HEAVY, HIT_KNOCKBACK, HIT_STAGGER, InventoryView,
    LeaderboardEntry, LogEntry, SelfState, ServerMsg, SkillRef, decode, encode,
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
    /// The latest input the server has acknowledged.
    acked: u32,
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
            acked: 0,
        };
        bot.until("its welcome", |b| b.id != 0).await;
        bot
    }

    /// Folds one message into what the bot knows.
    fn learn(&mut self, msg: ServerMsg) {
        match msg {
            ServerMsg::Welcome { your_id, .. } => self.id = your_id,
            ServerMsg::Snapshot { last_input_seq, you, entities, .. } => {
                self.snapshots += 1;
                self.acked = last_input_seq;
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

    /// Presses `action` standing still and looking along +Z; returns the input's seq.
    async fn press(&mut self, action: Action) -> u32 {
        self.seq += 1;
        let seq = self.seq;
        self.send(&ClientMsg::Input { seq, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action }).await;
        seq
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

#[tokio::test]
async fn a_heavy_hit_names_its_maker_and_tells_of_the_stagger_and_the_push() {
    let server = common::start(Config::for_tests()).await;
    let mut ada = Bot::join(&server, "Ada", ClassId::Knight).await;
    // Bob stands still; his socket stays open so he stays in the world.
    let bob = Bot::join(&server, "Bob", ClassId::Knight).await;
    let bob_id = bob.id;
    ada.until("Bob in view", |b| b.seen.contains_key(&bob_id)).await;
    let slash = SkillRef::Class { class: ClassId::Knight, slot: 0 };
    let bash = SkillRef::Class { class: ClassId::Knight, slot: 1 };
    let landed = |b: &Bot, skill: SkillRef| {
        b.heard
            .iter()
            .filter(|e| matches!(e, Event::Damage { target, source: Some(s), .. } if *target == bob_id && *s == skill))
            .count()
    };

    // Slashes, each within 2 s of the last, until one Shield Bash more breaks a knight's poise.
    let knight = kit(ClassId::Knight);
    let slashes = ((knight.poise - knight.skills[0].poise) / knight.attack.poise).ceil().max(0.0) as usize;
    assert!(slashes as f32 * knight.attack.poise < knight.poise, "the slashes alone would stagger him");
    let deadline = Instant::now() + PATIENCE;
    while landed(&ada, slash) < slashes {
        assert!(Instant::now() < deadline, "the slashes never landed");
        let (x, z) = ada.spot(bob_id).expect("Bob stays in view");
        ada.step(x, z, MELEE_REACH, Action::Attack).await;
    }
    // The bash breaks his poise and pushes him back.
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
    drop(bob);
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
            b.log
                .iter()
                .any(|e| matches!(e, LogEntry::Kill { killer, victim } if killer.name == "Ada" && victim.name == "Bob"))
        })
        .await;
    }
    ada.until("the standings", |b| b.standings.iter().any(|e| e.name == "Ada" && e.kills == 1)).await;

    // Bob comes back after five seconds with full health.
    bob.until("its respawn", |b| b.heard.iter().any(|e| matches!(e, Event::Respawned { id } if *id == bob_id))).await;
    let full = kit(ClassId::Knight).max_hp as u16;
    bob.until("full health", |b| b.seen.get(&bob_id).is_some_and(|me| me.hp == full)).await;
}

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
