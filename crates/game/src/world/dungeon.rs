//! The Crypt's runs: who gets which room, the waves, the boss and its hoard, and shutting rooms
//! nobody is in any more. The geometry and the numbers live in `crate::crypt`.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use fightworld_protocol::{EntityId, Event, ItemStack};

use super::{World, name_key};
use crate::crypt::{
    self, BOSS, BOSS_HEALTH_PER_PLAYER, BOSS_LEVELS, BOSS_NAME, COOLDOWN_SECONDS, CRYPT, EMPTY_SECONDS,
    EXTRA_PER_PLAYER, FIRST_WAVE_SECONDS, REFUSAL_NOTICE_SECONDS, ROOMS, WAVE_GAP_SECONDS, WAVES,
};
use crate::items::loot::monster_loot;
use crate::monsters::defs::{LootTier, MAX_LEVEL};
use crate::movement::TICK_DT;

/// One group's run through a room of the Crypt.
struct Instance {
    /// The party that opened it, whose members may join it.
    party: Option<u32>,
    /// Name keys of every character that has been inside; they may come back while it is open.
    members: BTreeSet<String>,
    /// Fights started so far: the waves, then the boss.
    started: usize,
    /// The monsters of the fight going on, alive or not.
    fighting: Vec<EntityId>,
    /// Seconds until the next fight, counted while nobody is fighting and someone stands inside.
    timer: f32,
    /// Seconds nobody has been inside.
    empty: f32,
    cleared: bool,
}

/// Fights in a run: every wave, and the boss.
const FIGHTS: usize = WAVES.len() + 1;

/// The rooms in use, and who may open one when.
#[derive(Default)]
pub(super) struct Dungeon {
    rooms: [Option<Instance>; ROOMS],
    /// Seconds before each character (by name key) may go into a room it has not been in.
    cooldowns: BTreeMap<String, f32>,
    /// Seconds before a player turned away at the door is told again why.
    hushed: BTreeMap<EntityId, f32>,
    /// Things to tell single players, for the server to send.
    notices: Vec<(EntityId, String)>,
}

/// A run as tests and tools see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CryptRun {
    pub room: usize,
    /// Waves started so far, the boss counting as one more.
    pub fights_started: usize,
    /// Monsters of the current fight still standing.
    pub foes_left: usize,
    pub cleared: bool,
}

/// What a newcomer to a run is told.
pub fn crypt_intro() -> String {
    format!("The Crypt: {} waves, then the {BOSS_NAME}. Good luck.", WAVES.len())
}

impl World {
    /// Each tick: players at the door go in (or are turned away), runs move on, empty rooms close.
    pub(super) fn run_crypt(&mut self) {
        for left in self.dungeon.cooldowns.values_mut() {
            *left -= TICK_DT;
        }
        self.dungeon.cooldowns.retain(|_, left| *left > 0.0);
        for left in self.dungeon.hushed.values_mut() {
            *left -= TICK_DT;
        }
        self.dungeon.hushed.retain(|_, left| *left > 0.0);

        let at_door: Vec<EntityId> = self
            .pilots
            .iter()
            .filter(|(_, p)| p.linger.is_none())
            .filter(|(id, _)| self.fighters.get(id).is_some_and(|f| f.alive() && crypt::at_entrance(f.x, f.z)))
            .map(|(&id, _)| id)
            .collect();
        for id in at_door {
            self.knock(id);
        }
        for slot in 0..ROOMS {
            self.step_room(slot);
        }
    }

    /// A player at the crypt's door: in to their group's room, or a new one, or back out with the reason.
    fn knock(&mut self, id: EntityId) {
        let Some(f) = self.fighters.get(&id) else { return };
        let key = name_key(&f.name);
        let party = self.party_of(id);
        let rooms = &self.dungeon.rooms;
        let mine = (0..ROOMS).find(|&s| rooms[s].as_ref().is_some_and(|r| r.members.contains(&key)));
        let ours = || {
            (0..ROOMS).find(|&s| {
                rooms[s].as_ref().is_some_and(|r| {
                    (party.is_some() && r.party == party) || self.players_in(s).iter().any(|&o| self.allies(id, o))
                })
            })
        };
        let slot = match mine.or_else(ours) {
            Some(slot) => slot,
            None => match (0..ROOMS).find(|&s| rooms[s].is_none()) {
                Some(slot) if !self.dungeon.cooldowns.contains_key(&key) => {
                    self.dungeon.rooms[slot] = Some(Instance {
                        party,
                        members: BTreeSet::new(),
                        started: 0,
                        fighting: Vec::new(),
                        timer: FIRST_WAVE_SECONDS,
                        empty: 0.0,
                        cleared: false,
                    });
                    slot
                }
                Some(_) => return self.turn_away(id, &key),
                None => {
                    return self.turn_away_with(id, "Every crypt is taken. Try again in a little while.".to_string());
                }
            },
        };
        let Some(room) = self.dungeon.rooms[slot].as_mut() else { return };
        let newcomer = !room.members.contains(&key);
        if newcomer && self.dungeon.cooldowns.contains_key(&key) {
            return self.turn_away(id, &key);
        }
        let notice = if room.cleared {
            "Your group has cleared this crypt already: nothing stirs here any more.".to_string()
        } else if newcomer {
            crypt_intro()
        } else {
            "You return to the Crypt.".to_string()
        };
        if newcomer {
            room.members.insert(key.clone());
            self.dungeon.cooldowns.insert(key, COOLDOWN_SECONDS);
        }
        let (x, z) = crypt::arrival(slot);
        if let Some(f) = self.fighters.get_mut(&id) {
            (f.x, f.z, f.facing) = (x, z, 0.0);
            f.interrupt();
        }
        self.dungeon.notices.push((id, notice));
    }

    /// Sends a player on cooldown back from the door, saying for how long.
    fn turn_away(&mut self, id: EntityId, key: &str) {
        let minutes = (self.dungeon.cooldowns.get(key).copied().unwrap_or(0.0) / 60.0).ceil().max(1.0) as u32;
        let unit = if minutes == 1 { "minute" } else { "minutes" };
        self.turn_away_with(id, format!("The Crypt's door will not open for you for another {minutes} {unit}."));
    }

    fn turn_away_with(&mut self, id: EntityId, why: String) {
        if let Some(f) = self.fighters.get_mut(&id) {
            let out = CRYPT.entrance;
            (f.x, f.z, f.facing) = (out.to_x, out.to_z, out.to_facing);
            f.interrupt();
        }
        if let Entry::Vacant(hush) = self.dungeon.hushed.entry(id) {
            hush.insert(REFUSAL_NOTICE_SECONDS);
            self.dungeon.notices.push((id, why));
        }
    }

    /// Players in room `slot`, alive or not.
    fn players_in(&self, slot: usize) -> Vec<EntityId> {
        self.pilots
            .keys()
            .copied()
            .filter(|id| self.fighters.get(id).is_some_and(|f| crypt::room_of(f.x, f.z) == Some(slot)))
            .collect()
    }

    /// One tick of a room's run: close it once empty long enough, otherwise start the next fight
    /// when the last is over, and clear it when the boss has fallen.
    fn step_room(&mut self, slot: usize) {
        if self.dungeon.rooms[slot].is_none() {
            return;
        }
        let inside = self.players_in(slot);
        let standing: Vec<EntityId> = inside
            .iter()
            .copied()
            .filter(|id| {
                self.fighters.get(id).is_some_and(|f| f.alive())
                    && self.pilots.get(id).is_some_and(|p| p.linger.is_none())
            })
            .collect();
        let fighters = &self.fighters;
        let Some(room) = self.dungeon.rooms[slot].as_mut() else { return };
        if inside.is_empty() {
            room.empty += TICK_DT;
            if room.empty >= EMPTY_SECONDS {
                self.close_room(slot);
            }
            return;
        }
        room.empty = 0.0;
        room.fighting.retain(|id| fighters.get(id).is_some_and(|f| f.alive()));
        if !room.fighting.is_empty() || room.cleared {
            return;
        }
        if room.started == FIGHTS {
            room.cleared = true;
            self.clear_room(slot, &inside);
            return;
        }
        if standing.is_empty() {
            return;
        }
        room.timer -= TICK_DT;
        if room.timer > 0.0 {
            return;
        }
        room.timer = WAVE_GAP_SECONDS;
        let fight = room.started;
        room.started += 1;
        let level = standing.iter().filter_map(|id| self.fighters.get(id)).map(|f| f.level).max().unwrap_or(1);
        let extra = standing.len().saturating_sub(1);
        let (spawned, notice) = if fight < WAVES.len() {
            let wave = WAVES[fight];
            let kinds = wave.iter().copied().chain(std::iter::repeat_n(wave[0], extra * EXTRA_PER_PLAYER));
            let mut ids = Vec::new();
            for (i, kind) in kinds.enumerate() {
                let (x, z) = crypt::spawn_spot(slot, i);
                ids.push(self.add_monster(kind, x, z, level));
            }
            (ids, format!("Wave {} of {} rises from the graves.", fight + 1, WAVES.len()))
        } else {
            let (x, z) = crypt::boss_spot(slot);
            let id = self.add_monster(BOSS, x, z, (level + BOSS_LEVELS).min(MAX_LEVEL));
            if let Some(f) = self.fighters.get_mut(&id) {
                f.name = BOSS_NAME.to_string();
                f.max_hp = (f.max_hp * (1.0 + BOSS_HEALTH_PER_PLAYER * extra as f32)).round();
                f.hp = f.max_hp;
            }
            (vec![id], format!("The {BOSS_NAME} wakes."))
        };
        for id in &spawned {
            if let Some(brain) = self.brains.get_mut(id) {
                brain.crypt = Some(slot);
            }
        }
        if let Some(room) = self.dungeon.rooms[slot].as_mut() {
            room.fighting = spawned;
        }
        for id in inside {
            self.dungeon.notices.push((id, notice.clone()));
        }
    }

    /// The boss has fallen: its hoard spills where it stood, and everyone inside hears it.
    fn clear_room(&mut self, slot: usize, inside: &[EntityId]) {
        let level = inside.iter().filter_map(|id| self.fighters.get(id)).map(|f| f.level).max().unwrap_or(1);
        let loot = monster_loot(&mut self.rng, LootTier::Boss, (level + BOSS_LEVELS).min(MAX_LEVEL));
        let (x, z) = crypt::boss_spot(slot);
        let stacks = loot.items.into_iter().map(|item| ItemStack { item, count: 1 }).collect();
        self.scatter(x, z, loot.gold, stacks);
        let text = format!(
            "The {BOSS_NAME} falls and the Crypt is cleared. Its hoard is yours; the door behind you leads out."
        );
        for &id in inside {
            self.dungeon.notices.push((id, text.clone()));
        }
    }

    /// Empties a room for the next group: its monsters and whatever lies on its floor go.
    fn close_room(&mut self, slot: usize) {
        self.dungeon.rooms[slot] = None;
        let monsters: Vec<EntityId> =
            self.brains.iter().filter(|(_, b)| b.crypt == Some(slot)).map(|(&id, _)| id).collect();
        for id in monsters {
            self.remove_monster(id);
        }
        let events = &mut self.events;
        self.drops.retain(|d| {
            let here = crypt::room_of(d.x, d.z) == Some(slot);
            if here {
                events.push(Event::DropGone { id: d.id });
            }
            !here
        });
    }

    /// What to tell single players about the Crypt since the last call.
    pub fn drain_notices(&mut self) -> Vec<(EntityId, String)> {
        std::mem::take(&mut self.dungeon.notices)
    }

    /// The Crypt room a player stands in, if any.
    pub fn crypt_room(&self, id: EntityId) -> Option<usize> {
        self.pilots.contains_key(&id).then(|| self.fighters.get(&id)).flatten().and_then(|f| crypt::room_of(f.x, f.z))
    }

    /// The run in room `slot`, if one is open there.
    pub fn crypt_run(&self, slot: usize) -> Option<CryptRun> {
        let room = self.dungeon.rooms.get(slot)?.as_ref()?;
        let foes_left = room.fighting.iter().filter(|id| self.fighters.get(id).is_some_and(|f| f.alive())).count();
        Some(CryptRun { room: slot, fights_started: room.started, foes_left, cleared: room.cleared })
    }

    /// Seconds before the character named `name` may go into a room it has not been in.
    pub fn crypt_cooldown(&self, name: &str) -> f32 {
        self.dungeon.cooldowns.get(&name_key(name)).copied().unwrap_or(0.0)
    }
}
