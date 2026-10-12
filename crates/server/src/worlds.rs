//! The worlds one server runs. Each is a copy of the same land with a game loop of its own: its
//! own players, monsters, chat, parties, champion and log. Accounts, characters, saves and the
//! leaderboard are shared, and a character is in one world at a time.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use fightworld_game::world::Progress;
use fightworld_protocol::WorldInfo;
use futures_util::future::join_all;
use tokio::sync::{Mutex, MutexGuard, mpsc, oneshot};

use crate::game_loop::{Command, Presence};

/// The most worlds a server runs.
pub const MAX_WORLDS: usize = 8;
/// The worlds' names, by id.
pub const WORLD_NAMES: [&str; MAX_WORLDS] =
    ["Ashvale", "Brightmoor", "Cinderfell", "Dewhollow", "Emberglen", "Frostmere", "Goldmeadow", "Hollowbrook"];
/// Characters a world takes in unless `WORLD_CAPACITY` says otherwise.
pub const DEFAULT_CAPACITY: usize = 60;
/// What everyone online is told as the server goes down.
pub const RESTARTING: &str = "The server is restarting. You'll be back in a moment.";
/// The WebSocket close code a restart ends connections with: 1012, "Service Restart". The client
/// takes it as a sign to come back on its own.
pub const RESTART_CLOSE_CODE: u16 = 1012;
/// How long the worlds get to save everyone as the server stops.
const SAVE_TIMEOUT: Duration = Duration::from_secs(5);
/// How long connections get to pass on the last notice and close.
const GOODBYE_TIMEOUT: Duration = Duration::from_secs(3);

/// One running world.
pub struct World {
    pub name: &'static str,
    pub game: mpsc::Sender<Command>,
    online: Arc<AtomicUsize>,
}

impl World {
    pub fn new(name: &'static str, game: mpsc::Sender<Command>, online: Arc<AtomicUsize>) -> Self {
        Self { name, game, online }
    }
}

/// Every world on the server, by id.
#[derive(Clone)]
pub struct Worlds {
    inner: Arc<Inner>,
}

struct Inner {
    worlds: Vec<World>,
    capacity: usize,
    /// Held while a connection finds out where its character is and enters a world, so the same
    /// character cannot enter two worlds at once from two windows.
    joining: Mutex<()>,
    /// Set once the server has begun to stop.
    draining: AtomicBool,
    /// Game connections open now.
    sockets: AtomicUsize,
}

/// Counts a game connection while it is open.
pub struct Socket(Arc<Inner>);

impl Drop for Socket {
    fn drop(&mut self) {
        self.0.sockets.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Worlds {
    pub fn new(worlds: Vec<World>, capacity: usize) -> Self {
        assert!(!worlds.is_empty() && worlds.len() <= MAX_WORLDS, "1 to {MAX_WORLDS} worlds");
        let inner = Inner {
            worlds,
            capacity,
            joining: Mutex::new(()),
            draining: AtomicBool::new(false),
            sockets: AtomicUsize::new(0),
        };
        Self { inner: Arc::new(inner) }
    }

    pub fn len(&self) -> usize {
        self.inner.worlds.len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.worlds.is_empty()
    }

    pub fn get(&self, id: usize) -> Option<&World> {
        self.inner.worlds.get(id)
    }

    /// The first world: the only one when the server runs one.
    pub fn first(&self) -> &World {
        &self.inner.worlds[0]
    }

    /// Every world with how full it is, for the lobby.
    pub fn list(&self) -> Vec<WorldInfo> {
        let capacity = u32::try_from(self.inner.capacity).unwrap_or(u32::MAX);
        self.inner
            .worlds
            .iter()
            .enumerate()
            .map(|(id, world)| WorldInfo {
                id: id as u32,
                name: world.name.to_string(),
                online: u32::try_from(world.online.load(Ordering::Relaxed)).unwrap_or(u32::MAX),
                capacity,
            })
            .collect()
    }

    /// Sends a command to every world, as for a kick or a mute, which must find the player
    /// wherever they are. Worlds that have stopped are skipped.
    pub async fn send_all(&self, command: impl Fn() -> Command) {
        for world in &self.inner.worlds {
            let _ = world.game.send(command()).await;
        }
    }

    /// Whether the server has begun to stop.
    pub fn draining(&self) -> bool {
        self.inner.draining.load(Ordering::Relaxed)
    }

    /// Counts a game connection until the returned guard is dropped.
    pub fn socket(&self) -> Socket {
        self.inner.sockets.fetch_add(1, Ordering::Relaxed);
        Socket(self.inner.clone())
    }

    /// Lets one connection at a time find its character and enter a world.
    pub async fn lock_joins(&self) -> MutexGuard<'_, ()> {
        self.inner.joining.lock().await
    }

    /// Asks every world but `target` about the account's character. Err names the world it is
    /// still in; Ok carries the progress it lately departed with, which is newer than what the
    /// store may hold. Call it under `lock_joins`.
    pub async fn release_elsewhere(&self, target: usize, account_id: i64) -> Result<Option<Progress>, &'static str> {
        let mut carried = None;
        for (id, world) in self.inner.worlds.iter().enumerate() {
            if id == target {
                continue;
            }
            let (reply, answer) = oneshot::channel();
            if world.game.send(Command::Release { account_id, reply }).await.is_err() {
                continue;
            }
            match answer.await {
                Ok(Presence::Here) => return Err(world.name),
                // A character departs from one world at a time, so at most one answers this.
                Ok(Presence::Departed(progress)) => carried = Some(progress),
                Ok(Presence::Absent) | Err(_) => {}
            }
        }
        Ok(carried)
    }

    /// Stops every world for a restart: everyone is told, saved and disconnected with
    /// `RESTART_CLOSE_CODE`, so their clients come back by themselves once the server is up.
    pub async fn drain(&self) {
        self.inner.draining.store(true, Ordering::Relaxed);
        // Every world drains at once, so the wait does not grow with their number.
        let drains = self.inner.worlds.iter().map(|world| async move {
            let (reply, done) = oneshot::channel();
            if world.game.send(Command::Drain { notice: RESTARTING.into(), reply }).await.is_err() {
                return false;
            }
            done.await.is_ok()
        });
        match tokio::time::timeout(SAVE_TIMEOUT, join_all(drains)).await {
            Ok(saved) if saved.iter().all(|&ok| ok) => tracing::info!("saved everyone"),
            Ok(_) => tracing::error!("stopping, but saves may not have been written"),
            Err(_) => tracing::error!("saving everyone at shutdown took too long"),
        }
        let goodbyes = async {
            while self.inner.sockets.load(Ordering::Relaxed) > 0 {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        if tokio::time::timeout(GOODBYE_TIMEOUT, goodbyes).await.is_err() {
            tracing::warn!("some connections were still open as the server stopped");
        }
    }
}

/// The `WORLDS` setting: how many worlds to run, from 1 to `MAX_WORLDS`.
pub fn world_count(setting: Option<&str>) -> usize {
    setting.and_then(|s| s.trim().parse::<usize>().ok()).unwrap_or(1).clamp(1, MAX_WORLDS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_world_count_is_kept_between_one_and_the_most() {
        assert_eq!(world_count(None), 1);
        assert_eq!(world_count(Some("3")), 3);
        assert_eq!(world_count(Some("0")), 1);
        assert_eq!(world_count(Some("99")), MAX_WORLDS);
        assert_eq!(world_count(Some("many")), 1);
    }

    #[test]
    fn worlds_are_listed_by_id_with_their_names_and_counts() {
        let world = |id: usize, online: usize| {
            let (game, _) = mpsc::channel(1);
            World::new(WORLD_NAMES[id], game, Arc::new(AtomicUsize::new(online)))
        };
        let worlds = Worlds::new(vec![world(0, 3), world(1, 0)], 60);
        let listed = worlds.list();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0], WorldInfo { id: 0, name: "Ashvale".into(), online: 3, capacity: 60 });
        assert_eq!(listed[1].name, "Brightmoor");
    }

    #[tokio::test]
    async fn open_connections_are_counted() {
        let (game, _) = mpsc::channel(1);
        let worlds = Worlds::new(vec![World::new("Ashvale", game, Arc::default())], 60);
        let a = worlds.socket();
        let b = worlds.socket();
        assert_eq!(worlds.inner.sockets.load(Ordering::Relaxed), 2);
        drop((a, b));
        assert_eq!(worlds.inner.sockets.load(Ordering::Relaxed), 0);
    }
}
