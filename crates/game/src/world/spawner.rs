//! Keeps the world populated: monsters come while players are online, faster and stronger at night.

use fightworld_protocol::{EntityId, MonsterKind};

use super::World;
use super::fighter::Fighter;
use crate::monsters::defs::{level_at, monster};
use crate::monsters::spawn::{
    SPAWN_CLEARANCE, choose_kind, habitat_point, in_habitat, population_target, spawn_interval,
};
use crate::movement::TICK_DT;

/// Random spots tried before a spawn is given up until the next interval.
const SPAWN_TRIES: usize = 20;

impl World {
    pub(super) fn spawn_monsters(&mut self) {
        if !self.spawning {
            return;
        }
        for left in self.respawn_delays.values_mut() {
            *left -= TICK_DT;
        }
        self.respawn_delays.retain(|_, left| *left > 0.0);
        let night = self.clock.is_night();
        if !night {
            self.send_night_monsters_away();
        }
        self.spawn_cooldown -= TICK_DT;
        if self.spawn_cooldown > 0.0 {
            return;
        }
        // The Crypt's monsters are not the world's: they neither fill it nor hold back its kinds.
        let living = self
            .brains
            .iter()
            .filter(|(id, b)| b.crypt.is_none() && self.fighters.get(id).is_some_and(Fighter::alive))
            .count();
        if living >= population_target(self.pilots.len(), night) {
            return;
        }
        let World { rng, brains, respawn_delays, .. } = self;
        let present =
            |kind: MonsterKind| brains.values().filter(|b| b.def.kind == kind && b.crypt.is_none()).count() as u32;
        let Some(kind) = choose_kind(rng, night, present, |kind| respawn_delays.contains_key(&kind)) else {
            self.spawn_cooldown = spawn_interval(night);
            return;
        };
        // Without a free spot the interval is not spent: the next tick tries again.
        if let Some((x, z)) = self.spawn_point(kind) {
            let level = level_at(monster(kind), x, z, night);
            self.add_monster(kind, x, z, level);
            self.spawn_cooldown = spawn_interval(night);
        }
    }

    /// Whether a living player is close enough to (x, z) to see what happens there.
    fn watched(&self, x: f32, z: f32) -> bool {
        self.pilots
            .keys()
            .filter_map(|id| self.fighters.get(id))
            .any(|f| f.alive() && (f.x - x).hypot(f.z - z) < SPAWN_CLEARANCE)
    }

    /// A free spot in the kind's habitat out of sight of every living player, if one turns up.
    pub(super) fn spawn_point(&mut self, kind: MonsterKind) -> Option<(f32, f32)> {
        let def = monster(kind);
        let radius = self.map.radius;
        for _ in 0..SPAWN_TRIES {
            let (x, z) = habitat_point(&mut self.rng, def.habitat, radius);
            if in_habitat(def.habitat, x, z, radius)
                && !self.watched(x, z)
                && !self.map.blocked(x, z, def.radius + 0.5)
                && !self.map.in_creek(x, z)
            {
                return Some((x, z));
            }
        }
        None
    }

    /// By day, night-only monsters that are not fighting slip away, once no living player is near enough to see.
    fn send_night_monsters_away(&mut self) {
        let leaving: Vec<EntityId> = self
            .brains
            .iter()
            .filter(|(_, b)| b.def.night_only && b.target.is_none())
            .filter_map(|(&id, _)| Some((id, self.fighters.get(&id).filter(|f| f.alive())?)))
            .filter(|(_, wolf)| !self.watched(wolf.x, wolf.z))
            .map(|(id, _)| id)
            .collect();
        for id in leaving {
            self.remove_monster(id);
        }
    }
}
