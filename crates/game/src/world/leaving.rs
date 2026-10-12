//! Coming and going: joining with saved progress, the grace after a disconnect, and forfeits.

use std::collections::VecDeque;

use fightworld_protocol::{Appearance, Body, ClassId, EntityId};

use super::fighter::Fighter;
use super::{MAX_INPUTS_PER_TICK, Pilot, SPAWN_PROTECTION_SECONDS, SPAWN_RADIUS, World, sanitize_name};
use crate::combat::defs::kit;
use crate::combat::poise::{Poise, STAGGER_SECONDS};
use crate::combat::status::StatusKind;
use crate::items::inventory::Inventory;
use crate::map::PLAYER_RADIUS;
use crate::movement::TICK_DT;
use crate::progress::{LEVEL_CAP, player_max_hp};
use crate::talents::Talents;
use crate::tavern::in_room;

/// Seconds a disconnected character stays in the world before it is forfeited.
pub const LINGER_SECONDS: f32 = 10.0;
/// A character that leaves the world with no more than this share of its health pays XP to
/// whoever hurt it; with more, they get nothing.
pub const LOW_HEALTH: f32 = 0.2;

/// What lasts of a character between sessions.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub level: u32,
    pub xp: u32,
    pub kills: u32,
    pub inventory: Inventory,
    pub talents: Talents,
}

impl Progress {
    /// A brand new character of `class`.
    pub fn new(class: ClassId) -> Self {
        Self { level: 1, xp: 0, kills: 0, inventory: Inventory::starter(class), talents: [None; 2] }
    }
}

impl World {
    /// Puts a character into the world with its saved progress.
    pub fn join(&mut self, name: &str, appearance: Appearance, progress: Progress) -> EntityId {
        let id = self.next_id;
        self.next_id += 1;
        let level = progress.level.clamp(1, LEVEL_CAP);
        let mut f = Fighter::new(
            sanitize_name(name),
            Body::Player { appearance },
            level,
            player_max_hp(appearance.class, level),
            PLAYER_RADIUS,
            Poise::new(kit(appearance.class).poise, STAGGER_SECONDS),
        );
        // Spread arrivals on a small ring so new players do not stack.
        let angle = id as f32 * 2.4;
        (f.x, f.z) = (angle.cos() * SPAWN_RADIUS, angle.sin() * SPAWN_RADIUS);
        f.statuses.add(StatusKind::Invulnerable, SPAWN_PROTECTION_SECONDS);
        self.fighters.insert(id, f);
        self.pilots.insert(
            id,
            Pilot {
                inputs: VecDeque::new(),
                input_credit: MAX_INPUTS_PER_TICK,
                idle_ticks: 0,
                last_input_seq: 0,
                action_seq: 0,
                xp: progress.xp,
                kills: progress.kills,
                inventory: progress.inventory,
                talents: progress.talents,
                potion_cooldown: 0.0,
                linger: None,
            },
        );
        self.refresh_stats(id);
        if let Some(f) = self.fighters.get_mut(&id) {
            f.hp = f.max_hp;
        }
        id
    }

    /// A player's progress as it would be saved now.
    pub fn progress(&self, id: EntityId) -> Option<Progress> {
        let (f, pilot) = (self.fighters.get(&id)?, self.pilots.get(&id)?);
        Some(Progress {
            level: f.level,
            xp: pilot.xp,
            kills: pilot.kills,
            inventory: pilot.inventory.clone(),
            talents: pilot.talents,
        })
    }

    /// How long disconnected characters stay. Tests shorten it.
    pub fn set_linger(&mut self, secs: f32) {
        self.linger_seconds = secs;
    }

    /// The player's connection is gone; the character stays, standing and vulnerable, for a while.
    /// Protection, hiding and blocking end with the connection, and unfinished actions are lost.
    pub fn disconnect(&mut self, id: EntityId) {
        if self.departed.contains(&id) {
            return;
        }
        let linger = self.linger_seconds;
        if let Some(pilot) = self.pilots.get_mut(&id)
            && pilot.linger.is_none()
        {
            pilot.linger = Some(linger);
            pilot.inputs.clear();
            if let Some(f) = self.fighters.get_mut(&id) {
                for kind in [StatusKind::Invulnerable, StatusKind::Stealth, StatusKind::Block] {
                    f.statuses.remove(kind);
                }
                f.interrupt();
                f.moving = false;
            }
        }
    }

    /// A connection takes the character over, either coming back within the grace or replacing a
    /// window that is still open. Either way the new connection numbers its inputs from 1, so the
    /// old one's queued inputs and numbering are dropped. Returns whether it was lingering.
    pub fn reconnect(&mut self, id: EntityId) -> bool {
        if self.departed.contains(&id) {
            return false;
        }
        let Some(pilot) = self.pilots.get_mut(&id) else { return false };
        pilot.last_input_seq = 0;
        pilot.action_seq = 0;
        pilot.inputs.clear();
        pilot.linger.take().is_some()
    }

    pub fn lingering(&self, id: EntityId) -> bool {
        self.pilots.get(&id).is_some_and(|p| p.linger.is_some())
    }

    /// The player quits: outside the tavern the character dies where it stands; either way it departs.
    pub fn leave(&mut self, id: EntityId) {
        if self.pilots.contains_key(&id) {
            self.forfeit(id);
        }
    }

    /// Counts down disconnected characters and forfeits those whose grace has run out.
    pub(super) fn step_lingering(&mut self) {
        let mut due = Vec::new();
        for (&id, pilot) in &mut self.pilots {
            if let Some(left) = pilot.linger.as_mut() {
                *left -= TICK_DT;
                if *left <= 1e-4 {
                    due.push(id);
                }
            }
        }
        for id in due {
            self.forfeit(id);
        }
    }

    /// Ends a character's session. One still alive outside the tavern dies with the usual losses, and
    /// pays XP to its attackers only if it was nearly dead anyway; in the tavern it simply goes. It
    /// departs at the end of the tick.
    fn forfeit(&mut self, id: EntityId) {
        if let Some(pilot) = self.pilots.get_mut(&id) {
            pilot.linger = None;
        }
        if let Some(f) = self.fighters.get(&id)
            && f.alive()
            && !in_room(f.x, f.z)
        {
            if f.hp > LOW_HEALTH * f.max_hp {
                self.damage_log.remove(&id);
            }
            self.kill(id, None);
        }
        if !self.departed.contains(&id) {
            self.departed.push(id);
        }
    }

    /// Characters whose session ended, with their progress to save. They are removed from the world.
    pub fn drain_departed(&mut self) -> Vec<(EntityId, Progress)> {
        let departed = std::mem::take(&mut self.departed);
        departed
            .into_iter()
            .filter_map(|id| {
                let progress = self.progress(id)?;
                self.remove_player(id);
                Some((id, progress))
            })
            .collect()
    }
}
