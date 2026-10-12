//! XP and levels: who hurt whom, who gets what for a kill, and what levels and gear make of a player.

use std::collections::BTreeMap;

use fightworld_protocol::{Body, EntityId, EntityInfo, Event};

use super::World;
use crate::combat::defs::{MAX_RESOURCE, RESOURCE_REGEN};
use crate::movement::TICK_DT;
use crate::party::PARTY_XP_RANGE;
use crate::progress::{COMBAT_MEMORY, gain_xp, monster_xp_base, player_max_hp, player_power, player_xp_base, xp_share};
use crate::talents;

/// Who has hurt a fighter lately, and how much.
#[derive(Default)]
pub(super) struct DamageLog {
    /// Damage dealt by each player.
    pub by: BTreeMap<EntityId, f32>,
    /// Seconds since anyone or anything last hurt the fighter.
    pub quiet: f32,
}

impl World {
    /// Notes damage done to `target`; only damage from players counts toward XP.
    pub(super) fn remember(&mut self, source: Option<EntityId>, target: EntityId, amount: f32) {
        let player = source.filter(|s| *s != target && self.pilots.contains_key(s));
        let log = self.damage_log.entry(target).or_default();
        log.quiet = 0.0;
        if let Some(player) = player {
            *log.by.entry(player).or_default() += amount;
        }
    }

    /// Forgets the attackers of fighters left alone for `COMBAT_MEMORY` seconds, and of the gone.
    pub(super) fn forget_old_damage(&mut self) {
        let fighters = &self.fighters;
        self.damage_log.retain(|id, log| {
            log.quiet += TICK_DT;
            log.quiet < COMBAT_MEMORY && fighters.contains_key(id)
        });
    }

    /// Shares a slain fighter's worth among the players who hurt it.
    pub(super) fn award_xp(&mut self, victim: EntityId) {
        let Some(log) = self.damage_log.remove(&victim) else { return };
        let Some(v) = self.fighters.get(&victim) else { return };
        let base = match self.brains.get(&victim) {
            Some(brain) => monster_xp_base(brain.def.loot, v.level),
            None => player_xp_base(v.level),
        };
        let (victim_level, vx, vz) = (v.level, v.x, v.z);
        let total: f32 = log.by.values().sum();
        for (&player, &dealt) in &log.by {
            let Some(own_level) = self.fighters.get(&player).map(|f| f.level) else { continue };
            let share = xp_share(base, dealt, total, victim_level, own_level);
            // A party pools what its members earn and splits it among those close by, so a healer
            // or a tank earns as much as whoever landed the blows, and nobody earns more than alone.
            let mates: Vec<EntityId> = match self.party_of(player) {
                Some(party) => self
                    .parties
                    .iter()
                    .filter(|&(&id, &p)| {
                        p == party
                            && (id == player
                                || self
                                    .fighters
                                    .get(&id)
                                    .is_some_and(|f| f.alive() && (f.x - vx).hypot(f.z - vz) <= PARTY_XP_RANGE))
                    })
                    .map(|(&id, _)| id)
                    .collect(),
                None => vec![player],
            };
            let each = share / mates.len() as u32;
            let extra = share % mates.len() as u32;
            for mate in mates {
                // The remainder stays with whoever earned it.
                self.grant_xp(mate, each + if mate == player { extra } else { 0 });
            }
        }
    }

    /// Adds XP to a player, levelling them up as far as it goes. A level-up restores health and resource.
    pub fn grant_xp(&mut self, id: EntityId, amount: u32) {
        let (Some(f), Some(pilot)) = (self.fighters.get_mut(&id), self.pilots.get_mut(&id)) else { return };
        if gain_xp(&mut f.level, &mut pilot.xp, amount) == 0 {
            return;
        }
        let level = f.level;
        self.refresh_stats(id);
        if let Some(f) = self.fighters.get_mut(&id)
            && f.alive()
        {
            f.hp = f.max_hp;
            f.resource = MAX_RESOURCE;
        }
        self.events.push(Event::LevelUp { id, level });
        self.changed.insert(id);
    }

    /// Recomputes a player's health, damage and regeneration from their level and what they wear.
    /// The health a player is missing stays the same when the maximum changes, so swapping gear
    /// neither heals nor kills. Returns whether the maximum health changed.
    pub(super) fn refresh_stats(&mut self, id: EntityId) -> bool {
        let (Some(f), Some(pilot)) = (self.fighters.get_mut(&id), self.pilots.get(&id)) else { return false };
        let Body::Player { appearance } = f.body else { return false };
        let bonus = pilot.inventory.bonus();
        let talent = talents::bonus(&pilot.talents, f.level);
        let old_max = f.max_hp;
        f.max_hp = ((player_max_hp(appearance.class, f.level) + bonus.health) * talent.health).max(1.0);
        f.power = player_power(f.level) * (1.0 + bonus.damage) * talent.damage;
        f.regen = RESOURCE_REGEN + bonus.regen + talent.regen;
        if f.alive() {
            f.hp = (f.hp + (f.max_hp - old_max)).min(f.max_hp).max(1.0);
        }
        f.max_hp != old_max
    }

    /// A player who slays another player counts a kill.
    pub(super) fn count_kill(&mut self, killer: Option<EntityId>, victim: EntityId) {
        if self.pilots.contains_key(&victim)
            && let Some(killer) = killer
            && let Some(pilot) = self.pilots.get_mut(&killer)
        {
            pilot.kills += 1;
        }
    }

    /// Players whose level or held gear changed since the last call.
    pub fn drain_changed(&mut self) -> Vec<EntityInfo> {
        std::mem::take(&mut self.changed).into_iter().filter_map(|id| self.info(id)).collect()
    }

    /// A player's level, XP toward the next and kills: what the leaderboard ranks by.
    pub fn standing(&self, id: EntityId) -> Option<(u32, u32, u32)> {
        let (f, pilot) = (self.fighters.get(&id)?, self.pilots.get(&id)?);
        Some((f.level, pilot.xp, pilot.kills))
    }

    /// Players this player has slain.
    pub fn kills(&self, id: EntityId) -> Option<u32> {
        self.pilots.get(&id).map(|p| p.kills)
    }
}
