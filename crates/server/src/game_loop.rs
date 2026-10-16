use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use fightworld_game::chat::{ChatBudget, clean_message};
use fightworld_game::combat::defs::MAX_RESOURCE;
use fightworld_game::items::defs::catalog;
use fightworld_game::leaderboard::{BOARD_SIZE, Board};
use fightworld_game::map::WorldMap;
use fightworld_game::monsters::defs::{LootTier, monster};
use fightworld_game::movement::{PLAYER_SPEED, TICK_DT, TICK_RATE};
use fightworld_game::party::{INVITE_SECONDS, PARTY_SIZE};
use fightworld_game::world::{MoveInput, Order, Progress, World, name_key};
use fightworld_protocol::{
    Body, Character, EntityId, Event, ItemInfo, LeaderboardEntry, LogEntry, LogName, LogNameKind, PvpRules, ServerMsg,
    encode,
};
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
        /// The refusal, when the world is full, is a sentence for the player.
        reply: oneshot::Sender<Result<Joined, String>>,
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
    /// The player asks to leave. Heeded only in the tavern, where it costs nothing.
    Quit {
        conn: u64,
    },
    /// The player says something to everyone.
    Chat {
        conn: u64,
        text: String,
    },
    /// Ends the account's session, telling its connection why. With `forfeit` the character leaves
    /// as if its player quit (dying with the usual losses unless it is in the tavern); without, it
    /// simply goes (it is being replaced).
    Kick {
        account_id: i64,
        reason: &'static str,
        forfeit: bool,
    },
    /// A chat command the game answers: the party commands.
    Slash {
        conn: u64,
        text: String,
    },
    /// Silences the account's chat for `seconds`; 0 lets it speak again.
    Mute {
        account_id: i64,
        seconds: u32,
    },
    /// Saves everyone now and answers once the saves are written.
    SaveAll {
        reply: oneshot::Sender<()>,
    },
    /// Says where the account's character is before it enters another world, and hands over
    /// the progress of one that departed from here lately, forgetting it here.
    Release {
        account_id: i64,
        reply: oneshot::Sender<Presence>,
    },
    /// The server is going down: tells everyone `notice`, saves everyone, and stops the world
    /// without letting anyone depart, so nobody pays for a restart. Every connection is dropped;
    /// the answer comes once the saves are written.
    Drain {
        notice: String,
        reply: oneshot::Sender<()>,
    },
}

/// Where an account's character is, as one world knows it.
#[derive(Debug)]
pub enum Presence {
    /// Neither here nor lately departed from here.
    Absent,
    /// In this world, played or lingering. It cannot enter another world until it leaves this one,
    /// or what it carries could be in two places at once.
    Here,
    /// It departed from here lately, with this progress, whose save may not be written yet.
    Departed(Progress),
}

/// The leaderboard every world keeps up to date and shows.
pub type SharedBoard = Arc<Mutex<Board>>;

/// A leaderboard that starts from these stored characters, by account.
pub fn shared_board(standings: Vec<(i64, LeaderboardEntry)>) -> SharedBoard {
    let mut board = Board::default();
    for (account_id, entry) in standings {
        board.upsert(account_id, LeaderboardEntry { online: false, ..entry });
    }
    Arc::new(Mutex::new(board))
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
    /// The leaderboard, shared with the other worlds.
    pub board: SharedBoard,
    /// Who may fight whom among players.
    pub pvp: PvpRules,
    /// Characters the world takes in; joiners beyond it are refused.
    pub capacity: usize,
    /// Where the world keeps its count of characters, for the world list.
    pub online: Arc<AtomicUsize>,
}

/// Capacity of each client's outgoing queue.
pub const OUT_QUEUE: usize = 512;

/// What a player who leaves from the tavern is told.
pub const FAREWELL: &str = "You left the game. Your progress is saved.";
/// Slots kept free for messages that must arrive (world, spawns, combat events); snapshots
/// never use them. Sized so a fight's per-tick events fit for the whole starvation grace.
const SNAPSHOT_RESERVE: usize = 448;
/// Ticks a client may go without room for a snapshot before it is dropped (10 seconds).
const MAX_STARVED_TICKS: u32 = 200;
/// Ticks between looks at whether the leaderboard changed (one second).
const BOARD_EVERY_TICKS: u32 = TICK_RATE;
/// Ticks between reminders of the time of day (five seconds).
const SKY_EVERY_TICKS: u32 = 5 * TICK_RATE;
/// Ticks between saves of everyone online (one minute).
const SAVE_EVERY_TICKS: u32 = 60 * TICK_RATE;
/// Orders one connection may give per tick; the rest are dropped. Every drop or pick-up becomes
/// an event for everyone, so an unthrottled client could flood the world with them.
const MAX_ORDERS_PER_TICK: u8 = 4;
/// World log entries kept for those who join later.
const LOG_BACKLOG: usize = 50;

struct Client {
    /// `None` while the player is away and the character lingers.
    out: Option<mpsc::Sender<Vec<u8>>>,
    /// The connection now playing this character; 0 for none.
    conn: u64,
    account_id: i64,
    name_key: String,
    /// Consecutive ticks on which there was no room for a snapshot.
    starved_ticks: u32,
    /// Orders given since the last tick.
    orders: u8,
    chat: ChatBudget,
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
    /// Characters that just departed, by account: their name, final progress and the tick they
    /// left. A join that loaded its progress before the departure's save was written would
    /// otherwise return with the losses undone.
    recent: HashMap<i64, (String, Progress, u32)>,
    /// The latest world log entries, oldest first.
    log: VecDeque<LogEntry>,
    /// The weather everyone was last told of.
    raining: bool,
    /// Every character whose standing is known: those stored when the server started, and
    /// everyone who has played since, in any world.
    board: SharedBoard,
    /// The leaderboard everyone was last told of.
    board_sent: Vec<LeaderboardEntry>,
    /// Accounts whose chat is silenced, until the tick given. Kept across rejoins.
    mutes: HashMap<i64, u32>,
    /// Parties by number.
    parties: HashMap<u32, Party>,
    next_party: u32,
    /// Open invitations, by the invited player: who asked, and the tick it lapses.
    invites: HashMap<EntityId, (EntityId, u32)>,
    capacity: usize,
    online: Arc<AtomicUsize>,
}

/// Players who fight together. The first member leads.
struct Party {
    members: Vec<EntityId>,
}

/// Starts the task that owns the world. Dropping every sender stops it.
pub fn spawn_game(map: WorldMap, options: GameOptions, saves: mpsc::Sender<SaveJob>) -> mpsc::Sender<Command> {
    let (tx, mut rx) = mpsc::channel(1024);
    tokio::spawn(async move {
        let mut game = Game::new(map, &options, saves);
        let mut interval = tokio::time::interval(Duration::from_secs_f32(TICK_DT));
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                cmd = rx.recv() => match cmd {
                    Some(Command::Drain { notice, reply }) => {
                        game.drain(notice, reply);
                        break;
                    }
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
    fn new(map: WorldMap, options: &GameOptions, saves: mpsc::Sender<SaveJob>) -> Self {
        let world_msg = encode(&ServerMsg::World { world: Box::new(map.to_world_data()) });
        let mut world = World::new(map);
        world.set_spawning(options.monsters);
        world.set_linger(options.linger_seconds);
        world.set_pvp(options.pvp);
        let board = options.board.clone();
        let board_sent = board.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).top(BOARD_SIZE);
        Self {
            world,
            clients: HashMap::new(),
            next_conn: 1,
            saves,
            world_msg,
            items: catalog(),
            recent: HashMap::new(),
            log: VecDeque::new(),
            raining: false,
            board,
            board_sent,
            mutes: HashMap::new(),
            parties: HashMap::new(),
            next_party: 1,
            invites: HashMap::new(),
            capacity: options.capacity,
            online: options.online.clone(),
        }
    }

    /// The shared leaderboard. A world that panicked while holding it left nothing half-done
    /// that matters, so a poisoned lock is used all the same.
    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Updates the count the world list shows.
    fn count_online(&self) {
        self.online.store(self.clients.len(), Ordering::Relaxed);
    }

    /// Whether the account would be turned away: the world is full, and it has no character
    /// here to take over.
    fn full_for(&self, account_id: i64) -> bool {
        self.clients.len() >= self.capacity && self.character_of(account_id).is_none()
    }

    /// Tells everyone `notice`, then saves everyone, as the server stops. The characters stay
    /// where they are, so nobody departs and nothing is lost; the world itself is not kept.
    fn drain(&mut self, notice: String, reply: oneshot::Sender<()>) {
        self.broadcast(&ServerMsg::Notice { text: notice });
        for id in self.clients.keys().copied().collect::<Vec<_>>() {
            self.save(id);
        }
        let _ = self.saves.try_send(SaveJob::Flush(reply));
        self.clients.clear();
        self.count_online();
    }

    fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::Join { account_id, character, progress, out, reply } => {
                let joined = if self.full_for(account_id) {
                    Err("This world is full. Pick another one.".to_string())
                } else {
                    Ok(self.join(account_id, &character, progress, out))
                };
                let _ = reply.send(joined);
            }
            Command::Input { conn, input } => {
                if let Some(id) = self.playing(conn) {
                    self.world.queue_input(id, input);
                }
            }
            Command::Order { conn, order } => {
                if let Some(id) = self.playing(conn)
                    && let Some(client) = self.clients.get_mut(&id)
                    && client.orders < MAX_ORDERS_PER_TICK
                {
                    client.orders += 1;
                    self.world.order(id, order);
                }
            }
            Command::Leave { conn } => {
                if let Some(id) = self.playing(conn) {
                    self.disconnect(id);
                }
            }
            Command::Quit { conn } => {
                if let Some(id) = self.playing(conn)
                    && self.world.in_tavern(id)
                    && let Some(account_id) = self.clients.get(&id).map(|c| c.account_id)
                {
                    // Quitting in the tavern is safe: the character departs and is saved untouched.
                    self.kick(account_id, FAREWELL, true);
                }
            }
            Command::Chat { conn, text } => {
                let now = self.world.tick_count();
                if let Some(id) = self.playing(conn)
                    && let Some(account_id) = self.clients.get(&id).map(|c| c.account_id)
                    && let Some(&until) = self.mutes.get(&account_id)
                    && until > now
                {
                    let minutes = (until - now).div_ceil(60 * TICK_RATE);
                    let text =
                        format!("You are muted for {minutes} more minute{}.", if minutes == 1 { "" } else { "s" });
                    self.send_to(id, &ServerMsg::Notice { text });
                } else if let Some(id) = self.playing(conn)
                    && let Some(client) = self.clients.get_mut(&id)
                    && let Some(text) = clean_message(&text)
                    // Whoever talks too fast is not told; what they said is simply not passed on.
                    && client.chat.spend()
                    && let Some(info) = self.world.info(id)
                {
                    self.broadcast_chat(&ServerMsg::Chat { from: info.name, text });
                }
            }
            Command::Kick { account_id, reason, forfeit } => self.kick(account_id, reason, forfeit),
            Command::Slash { conn, text } => {
                if let Some(id) = self.playing(conn) {
                    self.slash(id, &text);
                }
            }
            Command::Mute { account_id, seconds } => {
                if seconds == 0 {
                    self.mutes.remove(&account_id);
                } else {
                    let until = self.world.tick_count().saturating_add(seconds.saturating_mul(TICK_RATE));
                    self.mutes.insert(account_id, until);
                    if let Some(id) = self.character_of(account_id) {
                        let text = "A moderator muted you.".to_string();
                        self.send_to(id, &ServerMsg::Notice { text });
                    }
                }
            }
            Command::SaveAll { reply } => {
                for id in self.clients.keys().copied().collect::<Vec<_>>() {
                    self.save(id);
                }
                let _ = self.saves.try_send(SaveJob::Flush(reply));
            }
            Command::Release { account_id, reply } => {
                let presence = if self.character_of(account_id).is_some() {
                    Presence::Here
                } else {
                    match self.recent.remove(&account_id) {
                        Some((_, progress, _)) => Presence::Departed(progress),
                        None => Presence::Absent,
                    }
                };
                let _ = reply.send(presence);
            }
            Command::Drain { notice, reply } => self.drain(notice, reply),
        }
    }

    /// The character a connection is playing, if it still is.
    fn playing(&self, conn: u64) -> Option<EntityId> {
        self.clients.iter().find(|(_, c)| c.conn == conn && c.out.is_some()).map(|(&id, _)| id)
    }

    fn character_of(&self, account_id: i64) -> Option<EntityId> {
        self.clients.iter().find(|(_, c)| c.account_id == account_id).map(|(&id, _)| id)
    }

    fn join(
        &mut self,
        account_id: i64,
        character: &Character,
        progress: Progress,
        out: mpsc::Sender<Vec<u8>>,
    ) -> Joined {
        let conn = self.next_conn;
        self.next_conn += 1;
        // An account already in the world takes its character over: a second window, or coming
        // back within the grace.
        if let Some(id) = self.character_of(account_id) {
            let client = self.clients.get_mut(&id).expect("found above");
            if let Some(old) = client.out.replace(out) {
                let _ =
                    old.try_send(encode(&ServerMsg::Rejected { reason: "You signed in from another window.".into() }));
            }
            client.conn = conn;
            client.starved_ticks = 0;
            self.world.reconnect(id);
            self.welcome(id, character);
            self.publish_board();
            return Joined { id, conn };
        }
        let key = name_key(&character.name);
        let progress = match self.recent.remove(&account_id) {
            Some((departed_key, departed, _)) if departed_key == key => departed,
            _ => progress,
        };
        let id = self.world.join(&character.name, character.appearance, progress);
        let client = Client {
            out: Some(out),
            conn,
            account_id,
            name_key: key,
            starved_ticks: 0,
            orders: 0,
            chat: ChatBudget::default(),
        };
        self.clients.insert(id, client);
        self.count_online();
        let (level, xp, kills) = self.world.standing(id).expect("player was just added");
        let class = character.appearance.class;
        let name = self.world.info(id).expect("player was just added").name;
        self.board().upsert(account_id, LeaderboardEntry { name, class, level, xp, kills, online: true });
        self.welcome(id, character);
        let info = self.world.info(id).expect("player was just added");
        self.broadcast_except(id, &ServerMsg::Spawned { info });
        self.publish_board();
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
            pvp: self.world.pvp(),
        };
        let board = ServerMsg::Leaderboard { entries: self.board().top(BOARD_SIZE) };
        let mut messages = vec![encode(&welcome), self.world_msg.clone(), encode(&self.sky()), encode(&board)];
        let standing: Vec<Event> =
            self.world.deployed().into_iter().chain(self.world.drop_events()).chain(self.world.champion()).collect();
        if !standing.is_empty() {
            messages.push(encode(&ServerMsg::Events { events: standing }));
        }
        messages.extend(self.world.infos().into_iter().map(|info| encode(&ServerMsg::Spawned { info })));
        if let Some(inventory) = self.world.inventory(id) {
            messages.push(encode(&ServerMsg::Inventory { inventory }));
        }
        if !self.log.is_empty() {
            messages.push(encode(&ServerMsg::Log { entries: self.log.iter().cloned().collect() }));
        }
        if let Some(party) = self.party_id(id).and_then(|p| self.parties.get(&p)) {
            messages.push(encode(&ServerMsg::Party { leader: party.members[0], members: party.members.clone() }));
        }
        if let Some(out) = self.clients.get(&id).and_then(|c| c.out.as_ref()) {
            for message in messages {
                let _ = out.try_send(message);
            }
        }
    }

    /// Brings the leaderboard up to date with what everyone in the world has earned, and tells
    /// everyone if its top rows changed.
    fn publish_board(&mut self) {
        let top = {
            let mut board = self.board();
            for (&id, client) in &self.clients {
                if let Some((level, xp, kills)) = self.world.standing(id) {
                    board.record(client.account_id, level, xp, kills);
                }
            }
            board.top(BOARD_SIZE)
        };
        if top != self.board_sent {
            self.board_sent = top.clone();
            self.broadcast(&ServerMsg::Leaderboard { entries: top });
        }
    }

    fn sky(&self) -> ServerMsg {
        ServerMsg::Sky { seconds: self.world.clock().seconds(), raining: self.world.raining() }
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
        if !forfeit {
            // The character is being replaced: what it had is not to be carried over.
            self.recent.remove(&account_id);
            self.board().remove(account_id);
            self.publish_board();
        }
        let Some(id) = self.character_of(account_id) else { return };
        if let Some(client) = self.clients.get_mut(&id) {
            if let Some(out) = client.out.take() {
                let _ = out.try_send(encode(&ServerMsg::Rejected { reason: reason.to_string() }));
            }
            client.conn = 0;
        }
        if forfeit {
            // It leaves as if its player quit (dying only outside the tavern) and departs now, so
            // that no one can take it over, or join with older progress, before its departure
            // is saved.
            self.world.leave(id);
            self.publish_events();
            self.process_departures();
        } else {
            self.leave_party(id);
            self.clients.remove(&id);
            if self.world.remove_player(id) {
                self.broadcast(&ServerMsg::Despawned { id });
            }
            self.count_online();
        }
    }

    /// Tells everyone what happened since the last time; returns the players among the dead.
    fn publish_events(&mut self) -> Vec<EntityId> {
        let events = self.world.drain_events();
        let deaths = events
            .iter()
            .filter_map(|e| match e {
                Event::Died { id, .. } if self.clients.contains_key(id) => Some(*id),
                _ => None,
            })
            .collect();
        let entries: Vec<LogEntry> = events
            .iter()
            .filter_map(|e| match e {
                Event::Died { id, killer: Some(killer) } => self.kill_entry(*killer, *id),
                _ => None,
            })
            .collect();
        for event in &events {
            if let Event::Died { id, killer } = event
                && let Some(client) = self.clients.get(id)
            {
                let level = self.world.standing(*id).map_or(0, |(level, _, _)| level);
                let by = match killer.and_then(|k| self.world.info(k)) {
                    Some(info) if matches!(info.body, Body::Player { .. }) => "player".to_string(),
                    Some(info) => info.name,
                    None => "nothing".to_string(),
                };
                tracing::info!(target: "telemetry", event = "death", account = client.account_id, level, by = by.as_str());
            }
        }
        if !events.is_empty() {
            self.broadcast(&ServerMsg::Events { events });
        }
        if !entries.is_empty() {
            self.log.extend(entries.iter().cloned());
            while self.log.len() > LOG_BACKLOG {
                self.log.pop_front();
            }
            self.broadcast(&ServerMsg::Log { entries });
        }
        deaths
    }

    /// The log's line for a kill; none when no player was involved, or either has already gone.
    fn kill_entry(&self, killer: EntityId, victim: EntityId) -> Option<LogEntry> {
        let named = |id| {
            let info = self.world.info(id)?;
            let kind = match info.body {
                Body::Player { .. } => LogNameKind::Player,
                Body::Monster { kind } if monster(kind).loot == LootTier::Boss => LogNameKind::Boss,
                Body::Monster { .. } => LogNameKind::Monster,
            };
            Some(LogName { name: info.name, kind })
        };
        let (killer, victim) = (named(killer)?, named(victim)?);
        (killer.kind == LogNameKind::Player || victim.kind == LogNameKind::Player)
            .then_some(LogEntry::Kill { killer, victim })
    }

    /// Saves and removes the characters whose session ended, and tells everyone they are gone.
    fn process_departures(&mut self) {
        let tick = self.world.tick_count();
        let departed = self.world.drain_departed();
        let any = !departed.is_empty();
        for (id, progress) in departed {
            self.leave_party(id);
            self.invites.retain(|invited, (by, _)| *invited != id && *by != id);
            if let Some(client) = self.clients.remove(&id) {
                self.queue_save(&client, &progress);
                let mut board = self.board();
                board.record(client.account_id, progress.level, progress.xp, progress.kills);
                board.set_online(client.account_id, false);
                drop(board);
                self.recent.insert(client.account_id, (client.name_key, progress, tick));
            }
            self.broadcast(&ServerMsg::Despawned { id });
        }
        if any {
            self.count_online();
            self.publish_board();
        }
    }

    fn step(&mut self) {
        self.world.tick();
        for client in self.clients.values_mut() {
            client.orders = 0;
            client.chat.refill(TICK_DT);
        }
        let roster = self.world.drain_roster();
        for info in roster.spawned {
            self.broadcast(&ServerMsg::Spawned { info });
        }
        let deaths = self.publish_events();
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
        for (id, text) in self.world.drain_notices() {
            self.notify(id, text);
        }
        self.process_departures();
        let now = self.world.tick_count();
        if now.is_multiple_of(BOARD_EVERY_TICKS) {
            self.publish_board();
        }
        // Clients run the clock on by themselves; this keeps them from drifting, and brings the rain.
        if self.world.raining() != self.raining || now.is_multiple_of(SKY_EVERY_TICKS) {
            self.raining = self.world.raining();
            self.broadcast(&self.sky());
        }
        self.recent.retain(|_, (_, _, left)| now.wrapping_sub(*left) < SAVE_EVERY_TICKS);
        self.mutes.retain(|_, until| *until > now);
        self.invites.retain(|_, (_, until)| *until > now);
        for id in deaths {
            self.save(id);
        }
        if self.world.tick_count().is_multiple_of(SAVE_EVERY_TICKS) {
            for id in self.clients.keys().copied().collect::<Vec<_>>() {
                self.save(id);
            }
        }
        self.send_snapshots();
    }

    /// Tells one player something.
    fn notify(&mut self, id: EntityId, text: impl Into<String>) {
        self.send_to(id, &ServerMsg::Notice { text: text.into() });
    }

    fn name_of(&self, id: EntityId) -> String {
        self.world.info(id).map(|info| info.name).unwrap_or_default()
    }

    /// The player in the world going by this name.
    fn find_player(&self, name: &str) -> Option<EntityId> {
        let key = name_key(name);
        self.clients.iter().find(|(_, c)| c.name_key == key).map(|(&id, _)| id)
    }

    /// The party a player is in. The game keeps its own count: the world forgets a player as
    /// soon as they depart.
    fn party_id(&self, id: EntityId) -> Option<u32> {
        self.parties.iter().find(|(_, p)| p.members.contains(&id)).map(|(&n, _)| n)
    }

    /// Tells every member who is in their party now.
    fn publish_party(&mut self, party: u32) {
        let Some(members) = self.parties.get(&party).map(|p| p.members.clone()) else { return };
        let msg = ServerMsg::Party { leader: members[0], members: members.clone() };
        for id in members {
            self.send_to(id, &msg);
        }
    }

    /// Takes a player out of their party; a party left with one member ends.
    fn leave_party(&mut self, id: EntityId) {
        let Some(party) = self.party_id(id) else { return };
        self.world.set_party(id, None);
        self.send_to(id, &ServerMsg::Party { leader: id, members: Vec::new() });
        let name = self.name_of(id);
        let Some(members) = self.parties.get_mut(&party).map(|p| {
            p.members.retain(|m| *m != id);
            p.members.clone()
        }) else {
            return;
        };
        if members.len() < 2 {
            self.parties.remove(&party);
            for m in members {
                self.world.set_party(m, None);
                self.send_to(m, &ServerMsg::Party { leader: m, members: Vec::new() });
                self.notify(m, format!("{name} left. Your party is over."));
            }
        } else {
            for &m in &members {
                self.notify(m, format!("{name} left the party."));
            }
            self.publish_party(party);
        }
    }

    /// The party commands.
    fn slash(&mut self, id: EntityId, text: &str) {
        let text = text.trim_start_matches('/');
        let (command, rest) = match text.split_once(char::is_whitespace) {
            Some((c, rest)) => (c.to_lowercase(), rest.trim()),
            None => (text.to_lowercase(), ""),
        };
        let now = self.world.tick_count();
        match command.as_str() {
            "invite" => {
                let Some(target) = self.find_player(rest) else {
                    return self.notify(id, format!("Nobody called {rest} is in the world."));
                };
                if target == id {
                    return self.notify(id, "You cannot invite yourself.");
                }
                if self.party_id(target).is_some() {
                    return self.notify(id, format!("{} is already in a party.", self.name_of(target)));
                }
                let size = self.party_id(id).and_then(|p| self.parties.get(&p)).map_or(1, |p| p.members.len());
                if size >= PARTY_SIZE {
                    return self.notify(id, format!("Your party is full ({PARTY_SIZE} players)."));
                }
                self.invites.insert(target, (id, now + INVITE_SECONDS * TICK_RATE));
                let (me, them) = (self.name_of(id), self.name_of(target));
                self.notify(target, format!("{me} invites you to their party. Type /accept or /decline."));
                self.notify(id, format!("You invited {them}."));
            }
            "accept" => {
                let Some((by, _)) = self.invites.remove(&id) else {
                    return self.notify(id, "Nobody has invited you, or the invitation lapsed.");
                };
                if !self.clients.contains_key(&by) {
                    return self.notify(id, "Whoever invited you has left.");
                }
                if self.party_id(id).is_some() {
                    return self.notify(id, "Leave your party first with /leave.");
                }
                let party = match self.party_id(by) {
                    Some(party) => party,
                    None => {
                        let party = self.next_party;
                        self.next_party += 1;
                        self.parties.insert(party, Party { members: vec![by] });
                        self.world.set_party(by, Some(party));
                        party
                    }
                };
                let Some(p) = self.parties.get_mut(&party) else { return };
                if p.members.len() >= PARTY_SIZE {
                    return self.notify(id, "That party is full.");
                }
                p.members.push(id);
                let members = p.members.clone();
                self.world.set_party(id, Some(party));
                let name = self.name_of(id);
                for m in members {
                    self.notify(m, format!("{name} joined the party."));
                }
                self.publish_party(party);
            }
            "decline" => match self.invites.remove(&id) {
                Some((by, _)) => {
                    let name = self.name_of(id);
                    self.notify(by, format!("{name} declined your invitation."));
                    self.notify(id, "Declined.");
                }
                None => self.notify(id, "Nobody has invited you."),
            },
            "leave" => {
                if self.party_id(id).is_none() {
                    return self.notify(id, "You are not in a party.");
                }
                self.leave_party(id);
                self.notify(id, "You left the party.");
            }
            "party" => {
                let Some(p) = self.party_id(id).and_then(|p| self.parties.get(&p)) else {
                    return self.notify(id, "You are not in a party. /invite <name> starts one.");
                };
                let names: Vec<String> = p.members.iter().map(|&m| self.name_of(m)).collect();
                self.notify(id, format!("Your party: {} (led by {}).", names.join(", "), names[0]));
            }
            "p" => {
                let Some(members) = self.party_id(id).and_then(|p| self.parties.get(&p)).map(|p| p.members.clone())
                else {
                    return self.notify(id, "You are not in a party.");
                };
                let account = self.clients.get(&id).map(|c| c.account_id);
                if account.and_then(|a| self.mutes.get(&a)).is_some_and(|until| *until > now) {
                    return self.notify(id, "You are muted.");
                }
                let Some(text) = clean_message(rest) else { return };
                if !self.clients.get_mut(&id).is_some_and(|c| c.chat.spend()) {
                    return;
                }
                let msg = ServerMsg::PartyChat { from: self.name_of(id), text };
                for m in members {
                    self.send_to(m, &msg);
                }
            }
            _ => self.notify(id, format!("There is no /{command} command. Type /help for the list.")),
        }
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
        let failed =
            self.clients.get(&id).and_then(|c| c.out.as_ref()).is_some_and(|out| out.try_send(encode(msg)).is_err());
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

    /// Chat goes only to those who are keeping up. Like a snapshot it is not worth the slots
    /// kept for what must arrive, or many talkers could push a client that is briefly behind
    /// out of the game.
    fn broadcast_chat(&mut self, msg: &ServerMsg) {
        let bytes = encode(msg);
        let failed: Vec<EntityId> = self
            .clients
            .iter()
            .filter_map(|(&id, c)| Some((id, c.out.as_ref()?)))
            .filter(|(_, out)| out.capacity() > SNAPSHOT_RESERVE && out.try_send(bytes.clone()).is_err())
            .map(|(id, _)| id)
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

#[cfg(test)]
mod tests {
    use fightworld_game::crypt::CRYPT;
    use fightworld_game::map::WORLD_RADIUS;
    use fightworld_game::tavern::TAVERN;
    use fightworld_protocol::{Appearance, ClassId, Gender, LeaderboardEntry, MonsterKind};

    use super::LogNameKind::{Boss, Monster, Player};
    use super::*;

    fn game() -> Game {
        let (saves, _) = mpsc::channel(64);
        Game::new(WorldMap::empty(WORLD_RADIUS), &options(Vec::new()), saves)
    }

    fn options(standings: Vec<(i64, LeaderboardEntry)>) -> GameOptions {
        GameOptions {
            monsters: false,
            linger_seconds: 0.5,
            board: shared_board(standings),
            pvp: fightworld_game::pvp::OPEN,
            capacity: 60,
            online: Arc::default(),
        }
    }

    fn knight() -> Character {
        let look = Appearance { class: ClassId::Knight, color_scheme: 0, show_headgear: true, show_back: true };
        Character { name: "Ada".into(), gender: Gender::They, appearance: look }
    }

    /// Joins as the knight; the receiver must be kept, or the closed queue counts as a disconnect.
    fn join(game: &mut Game, account_id: i64, progress: Progress) -> (EntityId, mpsc::Receiver<Vec<u8>>) {
        let (out, kept) = mpsc::channel(OUT_QUEUE);
        (game.join(account_id, &knight(), progress, out).id, kept)
    }

    /// Joins as a knight of that name.
    fn join_as(game: &mut Game, account_id: i64, name: &str) -> (EntityId, mpsc::Receiver<Vec<u8>>) {
        let (out, kept) = mpsc::channel(OUT_QUEUE);
        let character = Character { name: name.into(), ..knight() };
        (game.join(account_id, &character, Progress::new(ClassId::Knight), out).id, kept)
    }

    /// The log entries waiting on a connection, in order.
    fn logged(kept: &mut mpsc::Receiver<Vec<u8>>) -> Vec<LogEntry> {
        received(kept)
            .into_iter()
            .flat_map(|msg| match msg {
                ServerMsg::Log { entries } => entries,
                _ => vec![],
            })
            .collect()
    }

    fn kill(killer: (&str, LogNameKind), victim: (&str, LogNameKind)) -> LogEntry {
        let named = |(name, kind): (&str, LogNameKind)| LogName { name: name.into(), kind };
        LogEntry::Kill { killer: named(killer), victim: named(victim) }
    }

    fn shield_worn(game: &Game, id: EntityId) -> bool {
        game.world.inventory(id).expect("in the world").offhand.is_some()
    }

    /// Every message waiting on a connection, decoded.
    fn received(kept: &mut mpsc::Receiver<Vec<u8>>) -> Vec<ServerMsg> {
        std::iter::from_fn(|| kept.try_recv().ok()).map(|bytes| fightworld_protocol::decode(&bytes).unwrap()).collect()
    }

    fn skies(told: &[ServerMsg]) -> Vec<(f32, bool)> {
        told.iter()
            .filter_map(|msg| match msg {
                ServerMsg::Sky { seconds, raining } => Some((*seconds, *raining)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_joiner_is_told_the_time_and_the_weather() {
        let mut game = game();
        game.world.set_clock(900.0);
        game.world.set_raining(true);
        let (_, mut kept) = join(&mut game, 1, Progress::new(ClassId::Knight));
        assert_eq!(skies(&received(&mut kept)), vec![(900.0, true)]);
    }

    #[test]
    fn the_sky_is_told_every_five_seconds_and_when_the_rain_turns() {
        let mut game = game();
        let (_, mut kept) = join(&mut game, 1, Progress::new(ClassId::Knight));
        received(&mut kept);
        for _ in 0..SKY_EVERY_TICKS - 1 {
            game.step();
        }
        assert!(skies(&received(&mut kept)).is_empty(), "not before five seconds are up");
        game.step();
        let told = skies(&received(&mut kept));
        assert_eq!(told.len(), 1);
        assert!(!told[0].1);
        game.world.set_raining(true);
        game.step();
        let told = skies(&received(&mut kept));
        assert_eq!(told.len(), 1, "at once, and once");
        assert!(told[0].1);
        game.step();
        assert!(skies(&received(&mut kept)).is_empty());
    }

    fn chats(told: &[ServerMsg]) -> Vec<(String, String)> {
        told.iter()
            .filter_map(|msg| match msg {
                ServerMsg::Chat { from, text } => Some((from.clone(), text.clone())),
                _ => None,
            })
            .collect()
    }

    fn say(game: &mut Game, id: EntityId, text: &str) {
        let conn = game.clients[&id].conn;
        game.handle(Command::Chat { conn, text: text.into() });
    }

    #[test]
    fn what_is_said_reaches_everyone_cleaned() {
        let mut game = game();
        let (a, mut kept_a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        let (_, mut kept_b) = join(&mut game, 2, Progress::new(ClassId::Knight));
        say(&mut game, a, "  hello\u{202E}  <b>all</b>\n");
        let expected = vec![("Ada".to_string(), "hello <b>all</b>".to_string())];
        assert_eq!(chats(&received(&mut kept_a)), expected, "the speaker reads it too");
        assert_eq!(chats(&received(&mut kept_b)), expected);
        say(&mut game, a, " \u{200B} ");
        assert!(chats(&received(&mut kept_b)).is_empty(), "nothing was said");
    }

    #[test]
    fn a_flood_of_chat_is_cut_off_until_the_budget_returns() {
        let mut game = game();
        let (a, _kept_a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        let (b, mut kept_b) = join(&mut game, 2, Progress::new(ClassId::Knight));
        for i in 0..10 {
            say(&mut game, a, &format!("spam {i}"));
        }
        assert_eq!(chats(&received(&mut kept_b)).len(), 4);
        say(&mut game, b, "quiet, you");
        assert_eq!(chats(&received(&mut kept_b)).len(), 1, "one player's flood does not silence another");
        for _ in 0..2 * TICK_RATE {
            game.step();
        }
        say(&mut game, a, "sorry");
        say(&mut game, a, "really");
        let heard = chats(&received(&mut kept_b));
        assert_eq!(heard, vec![("Ada".to_string(), "sorry".to_string())], "one more every two seconds");
    }

    #[test]
    fn chat_is_not_worth_dropping_a_client_that_is_behind() {
        let mut game = game();
        let (a, mut kept_a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        let (b, mut kept_b) = join(&mut game, 2, Progress::new(ClassId::Knight));
        // B stops reading: snapshots pile up until only the reserve is left.
        let free = |game: &Game| game.clients[&b].out.as_ref().expect("still connected").capacity();
        while free(&game) > SNAPSHOT_RESERVE {
            game.step();
            received(&mut kept_a);
        }
        let before = free(&game);
        say(&mut game, a, "anyone there?");
        assert_eq!(free(&game), before, "the reserve is not spent on chat");
        assert_eq!(chats(&received(&mut kept_a)).len(), 1, "whoever keeps up hears it");
        assert!(chats(&received(&mut kept_b)).is_empty());
    }

    #[test]
    fn a_connection_that_no_longer_plays_says_nothing() {
        let mut game = game();
        let (a, _kept_a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        let (_, mut kept_b) = join(&mut game, 2, Progress::new(ClassId::Knight));
        let conn = game.clients[&a].conn;
        game.disconnect(a);
        game.handle(Command::Chat { conn, text: "boo".into() });
        assert!(chats(&received(&mut kept_b)).is_empty());
    }

    /// The latest leaderboard among the messages, as (name, level, online).
    fn board(told: &[ServerMsg]) -> Option<Vec<(String, u32, bool)>> {
        told.iter().rev().find_map(|msg| match msg {
            ServerMsg::Leaderboard { entries } => {
                Some(entries.iter().map(|e| (e.name.clone(), e.level, e.online)).collect())
            }
            _ => None,
        })
    }

    fn boards(told: &[ServerMsg]) -> usize {
        told.iter().filter(|msg| matches!(msg, ServerMsg::Leaderboard { .. })).count()
    }

    fn row(name: &str, level: u32, online: bool) -> (String, u32, bool) {
        (name.to_string(), level, online)
    }

    fn game_with_standings() -> Game {
        let (saves, _) = mpsc::channel(64);
        let old = |name: &str, level| LeaderboardEntry {
            name: name.into(),
            class: ClassId::Mage,
            level,
            xp: 0,
            kills: 0,
            online: false,
        };
        let standings = vec![(7, old("Old Hand", 9)), (1, old("Ada", 4))];
        Game::new(WorldMap::empty(WORLD_RADIUS), &options(standings), saves)
    }

    #[test]
    fn a_joiner_sees_the_leaderboard_with_themself_online() {
        let mut game = game_with_standings();
        let progress = Progress { level: 4, ..Progress::new(ClassId::Knight) };
        let (_, mut kept) = join(&mut game, 1, progress);
        let told = received(&mut kept);
        assert_eq!(board(&told), Some(vec![row("Old Hand", 9, false), row("Ada", 4, true)]));
        let class = told.iter().find_map(|msg| match msg {
            ServerMsg::Leaderboard { entries } => Some(entries[1].class),
            _ => None,
        });
        assert_eq!(class, Some(ClassId::Knight), "the row is the character that joined, not the stored one");
    }

    #[test]
    fn the_leaderboard_follows_progress_within_a_second_and_is_quiet_otherwise() {
        let mut game = game_with_standings();
        let (id, _kept_a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        let (_, mut kept_b) = join(&mut game, 2, Progress::new(ClassId::Knight));
        received(&mut kept_b);
        for _ in 0..3 * TICK_RATE {
            game.step();
        }
        assert_eq!(boards(&received(&mut kept_b)), 0, "nothing changed, nothing is sent");
        game.world.grant_xp(id, 1_000_000);
        for _ in 0..TICK_RATE {
            game.step();
        }
        let told = received(&mut kept_b);
        assert_eq!(boards(&told), 1);
        assert_eq!(board(&told).unwrap()[0], row("Ada", 30, true));
    }

    #[test]
    fn a_character_that_leaves_stays_on_the_leaderboard_offline() {
        let mut game = game_with_standings();
        let (id, _kept_a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        let (_, mut kept_b) = join(&mut game, 2, Progress::new(ClassId::Knight));
        game.world.grant_xp(id, 1_000_000);
        game.kick(1, "You signed out.", true);
        let told = received(&mut kept_b);
        assert_eq!(board(&told).unwrap()[0], row("Ada", 30, false), "with what it had earned");
        // Coming back within the minute is the same row, not a second one. (The other player is
        // an Ada too: the test's characters share a name.)
        let (_, _kept_c) = join(&mut game, 1, Progress::new(ClassId::Knight));
        let rows = board(&received(&mut kept_b)).unwrap();
        assert_eq!(rows, vec![row("Ada", 30, true), row("Old Hand", 9, false), row("Ada", 1, true)]);
    }

    #[test]
    fn a_lingering_or_taken_over_character_has_one_row() {
        let mut game = game_with_standings();
        let (id, _kept_a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        game.disconnect(id);
        let (again, mut kept_b) = join(&mut game, 1, Progress::new(ClassId::Knight));
        assert_eq!(again, id, "taken over");
        assert_eq!(board(&received(&mut kept_b)), Some(vec![row("Old Hand", 9, false), row("Ada", 1, true)]));
    }

    #[test]
    fn a_replaced_character_leaves_the_leaderboard() {
        let mut game = game_with_standings();
        let (_, mut kept_b) = join(&mut game, 2, Progress::new(ClassId::Knight));
        received(&mut kept_b);
        // Account 7 is not in the world; its stored character is replaced all the same.
        game.kick(7, "Your character changed. Enter the world again.", false);
        let told = board(&received(&mut kept_b)).unwrap();
        assert!(told.iter().all(|r| r.0 != "Old Hand"), "{told:?}");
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
    fn the_crypt_door_takes_a_player_into_a_room_of_their_own_and_tells_them_what_waits() {
        let mut game = game();
        let (ada, mut a) = join_as(&mut game, 1, "Ada");
        let (bo, mut b) = join_as(&mut game, 2, "Bo");
        game.world.place(ada, CRYPT.entrance.x, CRYPT.entrance.z, 0.0);
        game.step();
        assert!(game.world.crypt_room(ada).is_some());
        assert_eq!(notices(&received(&mut a)), vec![fightworld_game::world::crypt_intro()]);
        assert!(notices(&received(&mut b)).is_empty(), "only the one who went in is told");
        assert_eq!(game.world.crypt_room(bo), None);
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

    #[test]
    fn orders_beyond_four_per_tick_are_dropped() {
        let mut game = game();
        let (id, _a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        let conn = game.clients[&id].conn;
        for key in ["gem", "small_gem", "large_gem", "fang", "copper_bar", "silver_bar"] {
            let item = fightworld_game::items::defs::find(key).expect("a known item");
            game.world.give(id, item, 1);
        }
        let held = |game: &Game| game.world.inventory(id).expect("in the world").slots.iter().flatten().count();
        assert_eq!(held(&game), 6);
        for slot in 0..6 {
            game.handle(Command::Order { conn, order: Order::Drop(slot) });
        }
        assert_eq!(held(&game), 2, "only four orders got through");
        game.step();
        game.handle(Command::Order { conn, order: Order::Drop(4) });
        assert_eq!(held(&game), 1, "the budget comes back with the next tick");
    }

    #[test]
    fn a_join_after_signing_out_gets_the_progress_with_its_losses() {
        let mut game = game();
        let (id, _a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        assert!(shield_worn(&game, id));
        game.kick(1, "You signed out.", true);
        // No tick has run and no save has been read back: the join carries the stale, pre-loss
        // progress it loaded from the store.
        let (again, _b) = join(&mut game, 1, Progress::new(ClassId::Knight));
        assert_ne!(again, id, "the old character is gone, not taken over");
        assert!(!shield_worn(&game, again), "the forfeit's losses were not dodged");
    }

    #[test]
    fn a_join_after_the_grace_ran_out_gets_the_progress_with_its_losses() {
        let mut game = game();
        let (id, _a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        game.disconnect(id);
        for _ in 0..(TICK_RATE * 2) {
            game.step();
        }
        assert!(game.clients.is_empty(), "the grace ran out and the character departed");
        let (again, _b) = join(&mut game, 1, Progress::new(ClassId::Knight));
        assert!(!shield_worn(&game, again));
    }

    #[test]
    fn a_remembered_departure_is_used_once_and_only_for_the_same_account() {
        let mut game = game();
        let (_, _a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        game.kick(1, "You signed out.", true);
        let (other, _b) = join(&mut game, 2, Progress::new(ClassId::Knight));
        assert!(shield_worn(&game, other), "another account is unaffected");
        assert!(game.recent.contains_key(&1));
        let (again, _c) = join(&mut game, 1, Progress::new(ClassId::Knight));
        assert!(!shield_worn(&game, again));
        assert!(!game.recent.contains_key(&1), "used up");
    }

    #[test]
    fn replacing_the_character_forgets_the_old_departure() {
        let mut game = game();
        let (_, _a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        game.kick(1, "You signed out.", true);
        assert!(game.recent.contains_key(&1));
        game.kick(1, "Your character changed. Enter the world again.", false);
        assert!(!game.recent.contains_key(&1));
        let (fresh, _b) = join(&mut game, 1, Progress::new(ClassId::Knight));
        assert!(shield_worn(&game, fresh));
    }

    #[test]
    fn remembered_departures_are_forgotten_after_a_minute() {
        let mut game = game();
        let (_, _a) = join(&mut game, 1, Progress::new(ClassId::Knight));
        game.kick(1, "You signed out.", true);
        for _ in 0..=SAVE_EVERY_TICKS {
            game.step();
        }
        assert!(game.recent.is_empty());
    }

    #[test]
    fn a_player_killing_a_player_is_logged_for_everyone() {
        let mut game = game();
        let (ada, mut a) = join_as(&mut game, 1, "Ada");
        let (bo, mut b) = join_as(&mut game, 2, "Bo");
        game.world.end_protection(bo);
        game.world.hit(ada, bo, 9999.0);
        game.step();
        let entry = kill(("Ada", Player), ("Bo", Player));
        assert_eq!(logged(&mut a), vec![entry.clone()]);
        assert_eq!(logged(&mut b), vec![entry]);
    }

    #[test]
    fn kills_of_and_by_monsters_are_logged_when_a_player_is_involved() {
        let mut game = game();
        let (ada, mut a) = join_as(&mut game, 1, "Ada");
        let prey = game.world.add_monster(MonsterKind::SkeletonMinion, 5.0, 5.0, 1);
        let hunter = game.world.add_monster(MonsterKind::SkeletonMinion, 6.0, 6.0, 1);
        let rival = game.world.add_monster(MonsterKind::SkeletonMinion, 7.0, 7.0, 1);
        game.world.hit(ada, prey, 9999.0);
        game.world.hit(hunter, rival, 9999.0);
        game.world.end_protection(ada);
        let knight = game.world.add_monster(MonsterKind::BlackKnight, 8.0, 8.0, 1);
        game.world.hit(ada, knight, 99999.0);
        game.world.hit(hunter, ada, 9999.0);
        game.step();
        let minion = ("Skeleton Minion", Monster);
        let told = vec![
            kill(("Ada", Player), minion),
            kill(("Ada", Player), ("Black Knight", Boss)),
            kill(minion, ("Ada", Player)),
        ];
        assert_eq!(logged(&mut a), told);
    }

    #[test]
    fn a_death_without_a_killer_is_not_logged() {
        let mut game = game();
        let (ada, mut a) = join_as(&mut game, 1, "Ada");
        game.world.end_protection(ada);
        game.world.strike(ada, 9999.0);
        game.step();
        assert_eq!(logged(&mut a), vec![]);
        assert!(game.log.is_empty());
    }

    #[test]
    fn a_later_joiner_is_sent_the_recent_log() {
        let mut game = game();
        let (ada, _a) = join_as(&mut game, 1, "Ada");
        let prey = game.world.add_monster(MonsterKind::SkeletonMinion, 5.0, 5.0, 1);
        game.world.hit(ada, prey, 9999.0);
        game.step();
        let (_, mut b) = join_as(&mut game, 2, "Bo");
        assert_eq!(logged(&mut b), vec![kill(("Ada", Player), ("Skeleton Minion", Monster))]);
    }

    #[test]
    fn the_log_keeps_only_the_most_recent_entries() {
        let mut game = game();
        let (ada, _a) = join_as(&mut game, 1, "Ada");
        let (bo, _b) = join_as(&mut game, 2, "Bo");
        for i in 0..LOG_BACKLOG + 5 {
            let prey = game.world.add_monster(MonsterKind::SkeletonMinion, 5.0, 5.0, 1);
            // The last kill is Bo's, so the test can tell the newest entry is the one kept.
            game.world.hit(if i == LOG_BACKLOG + 4 { bo } else { ada }, prey, 9999.0);
        }
        game.step();
        assert_eq!(game.log.len(), LOG_BACKLOG);
        assert_eq!(game.log.back(), Some(&kill(("Bo", Player), ("Skeleton Minion", Monster))));
    }

    #[test]
    fn snapshots_are_sent_while_the_queue_has_room() {
        assert_eq!(snapshot_action(OUT_QUEUE, 0), SnapshotAction::Send);
        assert_eq!(snapshot_action(SNAPSHOT_RESERVE + 1, 150), SnapshotAction::Send);
    }

    #[test]
    fn snapshots_are_skipped_not_fatal_while_a_slow_client_catches_up() {
        // The reserve is kept for messages that must not be lost, such as the world itself.
        assert_eq!(snapshot_action(SNAPSHOT_RESERVE, 0), SnapshotAction::Skip);
        assert_eq!(snapshot_action(0, MAX_STARVED_TICKS - 1), SnapshotAction::Skip);
    }

    #[test]
    fn must_arrive_messages_have_room_for_the_whole_grace_period() {
        // A fight produces an Events message on nearly every tick; a client that stalls must
        // be dropped by the starvation rule, not by running out of room for those.
        const { assert!(SNAPSHOT_RESERVE as u32 >= MAX_STARVED_TICKS + 64) };
        const { assert!(OUT_QUEUE > SNAPSHOT_RESERVE + 32) };
    }

    #[test]
    fn a_client_that_never_catches_up_is_dropped() {
        assert_eq!(snapshot_action(0, MAX_STARVED_TICKS), SnapshotAction::Drop);
    }

    fn slash(game: &mut Game, id: EntityId, text: &str) {
        let conn = game.clients[&id].conn;
        game.handle(Command::Slash { conn, text: text.into() });
    }

    fn notices(told: &[ServerMsg]) -> Vec<String> {
        told.iter()
            .filter_map(|msg| match msg {
                ServerMsg::Notice { text } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    /// The latest party message: (leader, members).
    fn party(told: &[ServerMsg]) -> Option<(EntityId, Vec<EntityId>)> {
        told.iter().rev().find_map(|msg| match msg {
            ServerMsg::Party { leader, members } => Some((*leader, members.clone())),
            _ => None,
        })
    }

    #[test]
    fn an_accepted_invitation_makes_a_party_that_talks_among_itself() {
        let mut game = game();
        let (ada, mut a) = join_as(&mut game, 1, "Ada");
        let (bo, mut b) = join_as(&mut game, 2, "Bo");
        let (_, mut c) = join_as(&mut game, 3, "Cy");
        received(&mut a);
        received(&mut b);
        received(&mut c);
        slash(&mut game, ada, "/invite bo");
        assert_eq!(notices(&received(&mut b)), vec!["Ada invites you to their party. Type /accept or /decline."]);
        slash(&mut game, bo, "/accept");
        assert_eq!(party(&received(&mut a)), Some((ada, vec![ada, bo])));
        assert!(game.world.allies(ada, bo));
        slash(&mut game, bo, "/p go left");
        let heard = |told: &[ServerMsg]| {
            told.iter().any(|m| matches!(m, ServerMsg::PartyChat { from, text } if from == "Bo" && text == "go left"))
        };
        assert!(heard(&received(&mut a)));
        assert!(!heard(&received(&mut c)), "outsiders hear nothing");
        slash(&mut game, bo, "/leave");
        assert_eq!(party(&received(&mut a)), Some((ada, vec![])), "a party of one is over");
        assert!(!game.world.allies(ada, bo));
    }

    #[test]
    fn a_departing_member_leaves_the_party_and_parties_hold_four() {
        let mut game = game();
        let ids: Vec<(EntityId, mpsc::Receiver<Vec<u8>>)> = ["Ada", "Bo", "Cy", "Di", "Ed"]
            .iter()
            .enumerate()
            .map(|(i, n)| join_as(&mut game, i as i64 + 1, n))
            .collect();
        let lead = ids[0].0;
        for (id, _) in &ids[1..4] {
            let name = game.world.info(*id).unwrap().name;
            slash(&mut game, lead, &format!("/invite {name}"));
            slash(&mut game, *id, "/accept");
        }
        slash(&mut game, lead, "/invite ed");
        let mut lead_rx = ids.into_iter().next().unwrap().1;
        assert!(notices(&received(&mut lead_rx)).contains(&"Your party is full (4 players).".to_string()));
        game.kick(1, "You signed out.", true);
        let party_id = game.party_id(2).expect("the others are still together");
        assert_eq!(game.parties[&party_id].members.len(), 3);
        assert_eq!(game.parties[&party_id].members[0], 2, "the next member leads");
    }

    #[test]
    fn invitations_lapse_and_unknown_commands_say_so() {
        let mut game = game();
        let (ada, mut a) = join_as(&mut game, 1, "Ada");
        let (bo, mut b) = join_as(&mut game, 2, "Bo");
        slash(&mut game, ada, "/invite bo");
        for _ in 0..INVITE_SECONDS * TICK_RATE {
            game.step();
            // Both keep reading, or the starved connections would be dropped.
            received(&mut a);
            received(&mut b);
        }
        received(&mut a);
        slash(&mut game, bo, "/accept");
        assert!(game.world.party_of(bo).is_none());
        slash(&mut game, ada, "/dance");
        assert_eq!(notices(&received(&mut a)), vec!["There is no /dance command. Type /help for the list."]);
    }

    fn release(game: &mut Game, account_id: i64) -> Presence {
        let (reply, mut answer) = oneshot::channel();
        game.handle(Command::Release { account_id, reply });
        answer.try_recv().expect("answered at once")
    }

    #[test]
    fn a_world_says_whether_a_character_is_in_it_and_hands_over_one_that_just_left() {
        let mut game = game();
        assert!(matches!(release(&mut game, 1), Presence::Absent));
        let (id, _kept) = join(&mut game, 1, Progress::new(ClassId::Knight));
        assert!(matches!(release(&mut game, 1), Presence::Here));
        game.disconnect(id);
        assert!(matches!(release(&mut game, 1), Presence::Here), "lingering is still here");
        game.world.give_gold(id, 300);
        game.world.place(id, TAVERN.x, TAVERN.z, 0.0);
        game.kick(1, FAREWELL, true);
        match release(&mut game, 1) {
            Presence::Departed(progress) => assert_eq!(progress.inventory.gold, 300),
            other => panic!("expected the departure, got {other:?}"),
        }
        assert!(game.recent.is_empty(), "handed over, so this world cannot hand it out again");
        assert!(matches!(release(&mut game, 1), Presence::Absent));
    }

    #[test]
    fn a_full_world_turns_away_newcomers_but_not_a_character_already_in_it() {
        let (saves, _) = mpsc::channel(64);
        let mut game =
            Game::new(WorldMap::empty(WORLD_RADIUS), &GameOptions { capacity: 1, ..options(Vec::new()) }, saves);
        let (_, _kept) = join(&mut game, 1, Progress::new(ClassId::Knight));
        assert!(game.full_for(2));
        assert!(!game.full_for(1), "a second window takes over");
        assert_eq!(game.online.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn worlds_share_one_leaderboard() {
        let shared = shared_board(Vec::new());
        let (saves, _) = mpsc::channel(64);
        let world = || {
            Game::new(
                WorldMap::empty(WORLD_RADIUS),
                &GameOptions { board: shared.clone(), ..options(Vec::new()) },
                saves.clone(),
            )
        };
        let (mut east, mut west) = (world(), world());
        let (_, mut a) = join_as(&mut east, 1, "Ada");
        let (bo, _b) = join_as(&mut west, 2, "Bo");
        received(&mut a);
        west.world.grant_xp(bo, 1_000_000);
        west.publish_board();
        east.publish_board();
        assert_eq!(board(&received(&mut a)).unwrap()[0], row("Bo", 30, true), "Ada sees Bo from another world");
    }

    #[test]
    fn draining_tells_everyone_saves_them_and_lets_them_go() {
        let (saves, mut saved) = mpsc::channel(64);
        let mut game = Game::new(WorldMap::empty(WORLD_RADIUS), &options(Vec::new()), saves);
        let (id, mut kept) = join(&mut game, 1, Progress::new(ClassId::Knight));
        game.world.give_gold(id, 300);
        received(&mut kept);
        let (reply, _done) = oneshot::channel();
        game.handle(Command::Drain { notice: "Back soon.".into(), reply });
        assert_eq!(notices(&received(&mut kept)), vec!["Back soon."]);
        assert!(kept.try_recv().is_err() && kept.is_closed(), "the connection is let go");
        match saved.try_recv() {
            Ok(SaveJob::Save { account_id: 1, progress, .. }) => assert_eq!(progress.gold, 300),
            _ => panic!("expected the save"),
        }
        assert!(matches!(saved.try_recv(), Ok(SaveJob::Flush(_))));
    }
}
