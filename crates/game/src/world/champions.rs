//! World events: every so often a champion, a boss a few levels above its kind, arrives somewhere
//! out of sight, and everyone online hears where.

use fightworld_protocol::{Body, Event, MonsterKind};

use super::World;
use crate::monsters::defs::{LootTier, MAX_LEVEL, MONSTERS, level_at, monster};
use crate::movement::TICK_DT;

/// Seconds between champions while anyone is online.
pub const CHAMPION_SECONDS: f32 = 20.0 * 60.0;
/// Levels a champion has above an ordinary one of its kind in the same place.
pub const CHAMPION_LEVELS: u32 = 3;

impl World {
    /// Counts down to the next champion, and sends it out when the time comes and none is abroad.
    pub(super) fn run_champions(&mut self) {
        if !self.spawning || self.pilots.is_empty() {
            return;
        }
        if self.champion.is_some_and(|id| !self.brains.contains_key(&id)) {
            self.champion = None;
        }
        self.champion_timer -= TICK_DT;
        if self.champion_timer > 0.0 {
            return;
        }
        if self.champion.is_some() {
            self.champion_timer = CHAMPION_SECONDS;
            return;
        }
        let bosses: Vec<MonsterKind> = MONSTERS.iter().filter(|d| d.loot == LootTier::Boss).map(|d| d.kind).collect();
        let kind = bosses[(self.rng.next_u64() % bosses.len() as u64) as usize];
        // Without a free spot, the next tick tries again.
        let Some((x, z)) = self.spawn_point(kind) else { return };
        let def = monster(kind);
        let level = (level_at(def, x, z, self.clock.is_night()) + CHAMPION_LEVELS).min(MAX_LEVEL);
        let id = self.add_monster(kind, x, z, level);
        if let Some(f) = self.fighters.get_mut(&id) {
            f.name = format!("Champion {}", def.name);
        }
        self.champion = Some(id);
        self.champion_timer = CHAMPION_SECONDS;
        self.events.push(Event::Champion { id, kind, x, z });
    }

    /// The champion abroad, as the event that announced it, for players who join after it came.
    pub fn champion(&self) -> Option<Event> {
        let id = self.champion?;
        let f = self.fighters.get(&id).filter(|f| f.alive())?;
        let Body::Monster { kind } = f.body else { return None };
        Some(Event::Champion { id, kind, x: f.x, z: f.z })
    }

    /// Brings the next champion this close. For tests.
    pub fn set_champion_timer(&mut self, secs: f32) {
        self.champion_timer = secs;
    }
}
