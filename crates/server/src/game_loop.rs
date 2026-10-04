use std::collections::{HashMap, VecDeque};
use std::time::Duration;

use fightworld_game::combat::defs::MAX_RESOURCE;
use fightworld_game::items::defs::catalog;
use fightworld_game::map::WorldMap;
use fightworld_game::movement::{PLAYER_SPEED, TICK_DT, TICK_RATE};
use fightworld_game::world::{MoveInput, Order, Progress, World, name_key};
use fightworld_protocol::{Body, Character, EntityId, Event, ItemInfo, LogEntry, LogName, ServerMsg, encode};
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
        reply: oneshot::Sender<Joined>,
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
    /// Ends the account's session, telling its connection why. With `forfeit` the character leaves
    /// as if its player quit (dying with the usual losses unless it is in the tavern); without, it
    /// simply goes (it is being replaced).
    Kick {
        account_id: i64,
        reason: &'static str,
        forfeit: bool,
    },
    /// Saves everyone now and answers once the saves are written.
    SaveAll {
        reply: oneshot::Sender<()>,
    },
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
}

/// Starts the task that owns the world. Dropping every sender stops it.
pub fn spawn_game(map: WorldMap, options: GameOptions, saves: mpsc::Sender<SaveJob>) -> mpsc::Sender<Command> {
    let (tx, mut rx) = mpsc::channel(1024);
    let world_msg = encode(&ServerMsg::World { world: map.to_world_data() });
    tokio::spawn(async move {
        let mut world = World::new(map);
        world.set_spawning(options.monsters);
        world.set_linger(options.linger_seconds);
        let mut game = Game {
            world,
            clients: HashMap::new(),
            next_conn: 1,
            saves,
            world_msg,
            items: catalog(),
            recent: HashMap::new(),
            log: VecDeque::new(),
        };
        let mut interval = tokio::time::interval(Duration::from_secs_f32(TICK_DT));
        interval.set_missed_tick_behavior(MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                cmd = rx.recv() => match cmd {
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
    fn handle(&mut self, cmd: Command) {
        match cmd {
            Command::Join { account_id, character, progress, out, reply } => {
                let joined = self.join(account_id, &character, progress, out);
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
            Command::Kick { account_id, reason, forfeit } => self.kick(account_id, reason, forfeit),
            Command::SaveAll { reply } => {
                for id in self.clients.keys().copied().collect::<Vec<_>>() {
                    self.save(id);
                }
                let _ = self.saves.try_send(SaveJob::Flush(reply));
            }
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
            return Joined { id, conn };
        }
        let key = name_key(&character.name);
        let progress = match self.recent.remove(&account_id) {
            Some((departed_key, departed, _)) if departed_key == key => departed,
            _ => progress,
        };
        let id = self.world.join(&character.name, character.appearance, progress);
        let client = Client { out: Some(out), conn, account_id, name_key: key, starved_ticks: 0, orders: 0 };
        self.clients.insert(id, client);
        self.welcome(id, character);
        let info = self.world.info(id).expect("player was just added");
        self.broadcast_except(id, &ServerMsg::Spawned { info });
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
        };
        let mut messages = vec![encode(&welcome), self.world_msg.clone()];
        let standing: Vec<Event> = self.world.deployed().into_iter().chain(self.world.drop_events()).collect();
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
        if let Some(out) = self.clients.get(&id).and_then(|c| c.out.as_ref()) {
            for message in messages {
                let _ = out.try_send(message);
            }
        }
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
            self.clients.remove(&id);
            if self.world.remove_player(id) {
                self.broadcast(&ServerMsg::Despawned { id });
            }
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
            Some(LogName { name: info.name, player: matches!(info.body, Body::Player { .. }) })
        };
        let (killer, victim) = (named(killer)?, named(victim)?);
        (killer.player || victim.player).then_some(LogEntry::Kill { killer, victim })
    }

    /// Saves and removes the characters whose session ended, and tells everyone they are gone.
    fn process_departures(&mut self) {
        let tick = self.world.tick_count();
        for (id, progress) in self.world.drain_departed() {
            if let Some(client) = self.clients.remove(&id) {
                self.queue_save(&client, &progress);
                self.recent.insert(client.account_id, (client.name_key, progress, tick));
            }
            self.broadcast(&ServerMsg::Despawned { id });
        }
    }

    fn step(&mut self) {
        self.world.tick();
        for client in self.clients.values_mut() {
            client.orders = 0;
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
        self.process_departures();
        let now = self.world.tick_count();
        self.recent.retain(|_, (_, _, left)| now.wrapping_sub(*left) < SAVE_EVERY_TICKS);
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
    use fightworld_game::map::WORLD_RADIUS;
    use fightworld_game::tavern::TAVERN;
    use fightworld_protocol::{Appearance, ClassId, Gender, LogName, MonsterKind};

    use super::*;

    fn game() -> Game {
        let map = WorldMap::empty(WORLD_RADIUS);
        let world_msg = encode(&ServerMsg::World { world: map.to_world_data() });
        let (saves, _) = mpsc::channel(64);
        let mut world = World::new(map);
        world.set_linger(0.5);
        Game {
            world,
            clients: HashMap::new(),
            next_conn: 1,
            saves,
            world_msg,
            items: catalog(),
            recent: HashMap::new(),
            log: VecDeque::new(),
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

    fn kill(killer: (&str, bool), victim: (&str, bool)) -> LogEntry {
        let named = |(name, player): (&str, bool)| LogName { name: name.into(), player };
        LogEntry::Kill { killer: named(killer), victim: named(victim) }
    }

    fn shield_worn(game: &Game, id: EntityId) -> bool {
        game.world.inventory(id).expect("in the world").offhand.is_some()
    }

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
        let entry = kill(("Ada", true), ("Bo", true));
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
        game.world.hit(hunter, ada, 9999.0);
        game.step();
        let minion = "Skeleton Minion";
        assert_eq!(logged(&mut a), vec![kill(("Ada", true), (minion, false)), kill((minion, false), ("Ada", true))]);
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
        assert_eq!(logged(&mut b), vec![kill(("Ada", true), ("Skeleton Minion", false))]);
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
        assert_eq!(game.log.back(), Some(&kill(("Bo", true), ("Skeleton Minion", false))));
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
}
