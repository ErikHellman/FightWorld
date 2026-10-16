//! Monsters in the world: whom they fight, how they move and attack, and when they go.

use std::f32::consts::TAU;

use fightworld_protocol::{Body, EntityId, Event, MonsterKind, SkillRef};

use super::fighter::{Fighter, Job, Start, advance_actions, begin, charge_obstacles};
use super::{Roster, World};
use crate::combat::poise::Poise;
use crate::combat::status::StatusKind;
use crate::creeks::dist_to_segment;
use crate::crypt;
use crate::map::WorldMap;
use crate::monsters::defs::{
    Habitat, MAX_LEVEL, MonsterDef, damage_factor, max_hp_at, monster, pushed, stagger_seconds,
};
use crate::monsters::spawn::{WILDS_INNER, habitat_point, in_habitat};
use crate::movement::TICK_DT;
use crate::rng::Rng;
use crate::tavern::in_room;
use crate::zones::{VILLAGE, ZONES};

/// Strolls stay within this distance of home.
pub const WANDER_RADIUS: f32 = 10.0;
/// Strolling is slower than chasing.
const WANDER_SPEED_FACTOR: f32 = 0.5;
/// Seconds a monster stands about between strolls, at least and at most.
const REST_SECONDS: (f32, f32) = (2.0, 6.0);
/// Monsters closer than their two radii plus this push each other apart.
const PERSONAL_SPACE: f32 = 0.3;

/// What a monster has in mind.
pub(super) struct Brain {
    pub def: &'static MonsterDef,
    /// Where it spawned; it strolls around here when it has nobody to fight.
    pub home: (f32, f32),
    pub target: Option<EntityId>,
    /// Where it is strolling to.
    pub stroll: Option<(f32, f32)>,
    /// Seconds before it strolls again.
    pub rest: f32,
    /// The Crypt's room it belongs to; `None` for the world's own monsters.
    pub crypt: Option<usize>,
}

/// Whether a monster can hunt this player: alive and not hidden.
fn huntable(f: &Fighter) -> bool {
    f.alive() && !f.statuses.has(StatusKind::Stealth) && !in_room(f.x, f.z)
}

/// Steps toward `goal` (if any) at `speed`, plus `push` away from crowding monsters. Returns how far it moved.
fn walk(f: &mut Fighter, map: &WorldMap, goal: Option<(f32, f32)>, push: (f32, f32), speed: f32) -> (f32, f32) {
    let (mut dx, mut dz) = push;
    if let Some((gx, gz)) = goal {
        let (ox, oz) = (gx - f.x, gz - f.z);
        let distance = ox.hypot(oz);
        if distance > 1e-3 {
            // Slow down on arrival instead of stepping past the goal.
            let share = (distance / (speed * TICK_DT).max(1e-3)).min(1.0);
            dx += ox / distance * share;
            dz += oz / distance * share;
        }
    }
    let (x, z) = map.step_with(f.x, f.z, dx, dz, speed * f.speed_factor(), TICK_DT, f.radius);
    let moved = (x - f.x, z - f.z);
    f.moving = moved.0.abs() + moved.1.abs() > 1e-4;
    (f.x, f.z) = (x, z);
    moved
}

/// Whether the straight walk from (x, z) to `spot` keeps out of the village, as far off as the wilds begin or,
/// for one already nearer the centre, no nearer than it stands now: from inside it only walks outward.
fn skirts_village(x: f32, z: f32, spot: (f32, f32)) -> bool {
    let village = &ZONES[VILLAGE];
    let keep_off = WILDS_INNER.min((x - village.x).hypot(z - village.z));
    // A hair of slack, so the start of the walk itself does not fail.
    dist_to_segment(village.x, village.z, x, z, spot.0, spot.1) >= keep_off - 1e-3
}

/// Where an idle monster heads: on with its stroll until it arrives, then a rest, then a new spot near
/// home (anywhere, for roamers). `None` while resting.
fn stroll(brain: &mut Brain, rng: &mut Rng, map: &WorldMap, x: f32, z: f32) -> Option<(f32, f32)> {
    if let Some((sx, sz)) = brain.stroll {
        if (sx - x).hypot(sz - z) > 0.5 {
            return Some((sx, sz));
        }
        brain.stroll = None;
        brain.rest = rng.range(REST_SECONDS.0, REST_SECONDS.1);
    }
    brain.rest -= TICK_DT;
    if brain.rest > 0.0 {
        return None;
    }
    let spot = if brain.def.roams {
        habitat_point(rng, Habitat::Anywhere, map.radius)
    } else {
        let (angle, distance) = (rng.range(0.0, TAU), WANDER_RADIUS * rng.unit().sqrt());
        (brain.home.0 + angle.cos() * distance, brain.home.1 + angle.sin() * distance)
    };
    let unfit =
        brain.def.roams && !(in_habitat(Habitat::Anywhere, spot.0, spot.1, map.radius) && skirts_village(x, z, spot));
    if unfit || map.blocked(spot.0, spot.1, brain.def.radius) {
        brain.rest = 1.0;
        return None;
    }
    brain.stroll = Some(spot);
    Some(spot)
}

impl World {
    /// Puts a monster of `kind` at (x, z), ready to fight.
    pub fn add_monster(&mut self, kind: MonsterKind, x: f32, z: f32, level: u32) -> EntityId {
        let def = monster(kind);
        let level = level.clamp(1, MAX_LEVEL);
        let id = self.next_id;
        self.next_id += 1;
        let poise = Poise::new(def.poise, stagger_seconds(def));
        let mut f =
            Fighter::new(def.name.to_string(), Body::Monster { kind }, level, max_hp_at(def, level), def.radius, poise);
        (f.x, f.z, f.power) = (x, z, damage_factor(level));
        f.pushable = pushed(def);
        self.fighters.insert(id, f);
        self.brains.insert(id, Brain { def, home: (x, z), target: None, stroll: None, rest: 0.0, crypt: None });
        self.spawned.push(id);
        id
    }

    /// Whom a monster is fighting.
    pub fn target_of(&self, id: EntityId) -> Option<EntityId> {
        self.brains.get(&id)?.target
    }

    /// Monsters that appeared or went away since the last call. Players are announced by whoever
    /// adds and removes them.
    pub fn drain_roster(&mut self) -> Roster {
        let mut spawned = std::mem::take(&mut self.spawned);
        let mut despawned = std::mem::take(&mut self.despawned);
        // One that came and went between two calls was never seen, so it is not mentioned at all.
        let fleeting: Vec<EntityId> = spawned.iter().copied().filter(|id| despawned.contains(id)).collect();
        spawned.retain(|id| !fleeting.contains(id));
        despawned.retain(|id| !fleeting.contains(id));
        Roster { spawned: spawned.into_iter().filter_map(|id| self.info(id)).collect(), despawned }
    }

    /// The target a monster keeps while there is still someone to hunt, or else the nearest
    /// huntable player within its aggro range. Monsters hunt only on their own side of the Crypt's
    /// doors: the world's in the world, a room's in that room, where they know where everyone is.
    fn choose_target(&self, id: EntityId) -> Option<EntityId> {
        let brain = self.brains.get(&id)?;
        let me = self.fighters.get(&id)?;
        let reachable = |f: &Fighter| huntable(f) && crypt::room_of(f.x, f.z) == brain.crypt;
        if let Some(target) = brain.target
            && self.fighters.get(&target).is_some_and(reachable)
        {
            return Some(target);
        }
        let aggro = if brain.crypt.is_some() { f32::INFINITY } else { brain.def.aggro };
        self.pilots
            .keys()
            .filter_map(|pid| Some((*pid, self.fighters.get(pid)?)))
            .filter(|(_, f)| reachable(f))
            .map(|(pid, f)| ((f.x - me.x).hypot(f.z - me.z), pid))
            .filter(|(distance, _)| *distance <= aggro)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, pid)| pid)
    }

    /// Which way other monsters standing too close push this one.
    fn crowding(&self, id: EntityId, x: f32, z: f32, radius: f32) -> (f32, f32) {
        let mut push = (0.0, 0.0);
        for other in self.brains.keys().copied().filter(|other| *other != id) {
            let Some(o) = self.fighters.get(&other).filter(|o| o.alive()) else { continue };
            let (dx, dz) = (x - o.x, z - o.z);
            let distance = dx.hypot(dz);
            let room = radius + o.radius + PERSONAL_SPACE;
            if distance >= room {
                continue;
            }
            // Two on the very same spot part along a fixed line, in opposite directions.
            let (nx, nz) = if distance > 1e-4 {
                (dx / distance, dz / distance)
            } else if id < other {
                (1.0, 0.0)
            } else {
                (-1.0, 0.0)
            };
            let overlap = (room - distance) / room;
            push.0 += nx * overlap;
            push.1 += nz * overlap;
        }
        push
    }

    pub(super) fn step_monster(&mut self, id: EntityId, jobs: &mut Vec<Job>) {
        let Some(f) = self.fighters.get_mut(&id) else { return };
        if let Some(left) = f.dead_for.as_mut() {
            *left -= TICK_DT;
            return;
        }
        f.recover(TICK_DT);
        let (x, z, radius) = (f.x, f.z, f.radius);
        let target = self.choose_target(id);
        // Where the target stands and how far its edge is.
        let aim = target.and_then(|t| self.fighters.get(&t)).map(|t| (t.x, t.z, (t.x - x).hypot(t.z - z) - t.radius));
        let push = self.crowding(id, x, z, radius);
        let obstacles = charge_obstacles(&self.fighters, id);

        let World { map, fighters, brains, events, rng, .. } = self;
        let (Some(f), Some(brain)) = (fighters.get_mut(&id), brains.get_mut(&id)) else { return };
        if let Some(picked) = target
            && brain.target != target
        {
            events.push(Event::Aggro { id, target: picked });
        }
        brain.target = target;
        let def = brain.def;
        match aim {
            // Staggered, it reels where it stands; its target waits for it.
            _ if f.statuses.has(StatusKind::Stagger) => f.moving = false,
            Some((tx, tz, gap)) => {
                // Once a swing is wound up its aim is fixed, so a step aside escapes it.
                if !f.statuses.has(StatusKind::Stun) && f.dash.is_none() && f.pending.is_none() {
                    f.facing = (tx - x).atan2(tz - z);
                }
                let goal = (gap > def.reach).then_some((tx, tz));
                walk(f, map, goal, push, def.speed);
                let facing = f.facing;
                let special = def.special.as_ref().filter(|s| (s.min_range..=s.max_range).contains(&gap));
                let special_ref = SkillRef::Monster { kind: def.kind, special: true };
                let used_special =
                    special.is_some_and(|s| begin(f, id, 1, &s.skill, special_ref, facing, events) == Start::Started);
                if !used_special && gap <= def.reach {
                    begin(f, id, 0, &def.attack, SkillRef::Monster { kind: def.kind, special: false }, facing, events);
                }
            }
            None => {
                let goal = stroll(brain, rng, map, x, z);
                let (mx, mz) = walk(f, map, goal, push, def.speed * WANDER_SPEED_FACTOR);
                if f.moving {
                    f.facing = mx.atan2(mz);
                } else if goal.is_some() {
                    // Stuck against something: pick another spot.
                    brain.stroll = None;
                }
            }
        }
        advance_actions(f, id, map, &obstacles, jobs);
    }

    /// Takes away monsters that have lain dead long enough.
    pub(super) fn remove_corpses(&mut self) {
        let gone: Vec<EntityId> = self
            .brains
            .keys()
            .copied()
            .filter(|id| self.fighters.get(id).is_some_and(|f| f.dead_for.is_some_and(|left| left <= 1e-4)))
            .collect();
        for id in gone {
            // A fallen Crypt monster holds back none of the world's.
            if let Some(brain) = self.brains.get(&id)
                && brain.def.respawn_delay > 0.0
                && brain.crypt.is_none()
            {
                self.respawn_delays.insert(brain.def.kind, brain.def.respawn_delay);
            }
            self.remove_monster(id);
        }
    }

    pub(super) fn remove_monster(&mut self, id: EntityId) {
        self.fighters.remove(&id);
        self.brains.remove(&id);
        self.despawned.push(id);
    }
}
