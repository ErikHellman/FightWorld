//! What actions do once they come due: hits, shots, deployables, death and respawn.

use std::f32::consts::TAU;

use fightworld_protocol::{DeployableKind, EntityId, Event, HIT_BLOCKED, HIT_HEAVY};

use super::fighter::{Blow, Dash, Fighter, Hit, Job};
use super::{CORPSE_SECONDS, HEAL_REPORT_SECONDS, RESPAWN_SECONDS, SPAWN_PROTECTION_SECONDS, SPAWN_RADIUS, World};
use crate::combat::defs::{
    BLOCK_FACTOR, BLOCK_FRONT_HALF_ANGLE, Effect, MAX_RESOURCE, Shot, TRAP_DAMAGE, TRAP_RADIUS, TRAP_ROOT,
    TRAP_SECONDS, TURRET_INTERVAL, TURRET_RANGE, TURRET_SECONDS, TURRET_SHOT,
};
use crate::combat::geometry::in_arc;
use crate::combat::status::StatusKind;
use crate::creeks::dist_to_segment;
use crate::movement::TICK_DT;

/// Respawns keep this far from every living fighter when a spot can be found.
const RESPAWN_CLEARANCE: f32 = 25.0;
/// How far in front of the character projectiles and deployables appear.
const MUZZLE: f32 = 0.8;
const DEPLOY_DISTANCE: f32 = 1.5;

/// Unit vector for a facing angle (0 looks along +Z).
fn direction(facing: f32) -> (f32, f32) {
    (facing.sin(), facing.cos())
}

pub(super) struct Projectile {
    id: u32,
    /// May have left the world since firing.
    owner: EntityId,
    shot: Shot,
    x: f32,
    z: f32,
    dir_x: f32,
    dir_z: f32,
    /// Distance it may still travel.
    left: f32,
    /// Damage multiplier fixed when it was fired.
    mult: f32,
    /// The move that fired it.
    blow: Blow,
    /// Who a piercing shot has already hit.
    hit: Vec<EntityId>,
}

pub(super) struct Deployable {
    pub id: u32,
    pub owner: EntityId,
    pub kind: DeployableKind,
    pub x: f32,
    pub z: f32,
    pub ttl: f32,
    pub cooldown: f32,
    /// The move that deployed it.
    pub blow: Blow,
}

impl World {
    /// Tells clients about health regenerated, once a second and when the regeneration ends.
    pub(super) fn report_healing(&mut self) {
        for (&id, f) in &mut self.fighters {
            if f.healed <= 0.0 {
                continue;
            }
            f.heal_clock += TICK_DT;
            let regenerating = f.alive() && f.statuses.has(StatusKind::Regen(0.0));
            if f.heal_clock + 1e-4 >= HEAL_REPORT_SECONDS || !regenerating {
                let amount = f.healed.round();
                if amount >= 1.0 {
                    self.events.push(Event::Healed { target: id, amount: amount as u16, x: f.x, z: f.z });
                }
                f.healed = 0.0;
                f.heal_clock = 0.0;
            }
        }
    }

    /// Living, damageable fighters other than `owner` that satisfy `reach`.
    fn targets(&self, owner: EntityId, reach: impl Fn(&Fighter) -> bool) -> Vec<EntityId> {
        self.fighters
            .iter()
            .filter(|(id, f)| **id != owner && f.targetable() && reach(f) && !self.spares(owner, **id))
            .map(|(&id, _)| id)
            .collect()
    }

    pub(super) fn apply(&mut self, job: Job) {
        let Job { owner, x, z, facing, mult, blow, .. } = job;
        let (dir_x, dir_z) = direction(facing);
        match *job.effect {
            Effect::Arc { range, half_angle, damage, stun } => {
                let hit = Hit::new(blow, x, z, dir_x, dir_z);
                for target in self.targets(owner, |f| in_arc(x, z, facing, range, half_angle, f.x, f.z, f.radius)) {
                    self.damage(Some(owner), Some(hit), target, damage * mult);
                    if stun > 0.0 {
                        self.afflict(target, StatusKind::Stun, stun);
                    }
                }
            }
            Effect::Nova { radius, damage, slow } => {
                self.events.push(Event::Burst { owner, source: blow.skill, x, z, radius });
                let hit = Hit::new(blow, x, z, dir_x, dir_z);
                for target in self.targets(owner, |f| (f.x - x).hypot(f.z - z) <= radius + f.radius) {
                    self.damage(Some(owner), Some(hit), target, damage * mult);
                    if let Some((factor, secs)) = slow {
                        self.afflict(target, StatusKind::Slow(factor), secs);
                    }
                }
            }
            Effect::Shots { count, spread, shot } => {
                for i in 0..count {
                    let offset =
                        if count > 1 { -spread + 2.0 * spread * f32::from(i) / f32::from(count - 1) } else { 0.0 };
                    self.fire(owner, shot, x + dir_x * MUZZLE, z + dir_z * MUZZLE, facing + offset, mult, blow);
                }
            }
            Effect::Dash { distance, duration, invulnerable, stops_at_foe, then } => {
                let Some(f) = self.fighters.get_mut(&owner) else { return };
                if !f.alive() || f.statuses.has(StatusKind::Root) {
                    return;
                }
                f.dash =
                    Some(Dash { dir_x, dir_z, speed: distance / duration, left: duration, stops_at_foe, then, blow });
                if invulnerable {
                    f.statuses.add(StatusKind::Invulnerable, duration + 0.1);
                }
            }
            Effect::Teleport { distance } => {
                let map = &self.map;
                let Some(f) = self.fighters.get_mut(&owner) else { return };
                if !f.alive() || f.statuses.has(StatusKind::Root) {
                    return;
                }
                // Walked in unit steps so walls stop a blink the way they stop a walk.
                let mut left = distance;
                while left > 0.0 {
                    let step = left.min(1.0);
                    (f.x, f.z) = map.step_with(f.x, f.z, dir_x, dir_z, step, 1.0, f.radius);
                    left -= step;
                }
            }
            Effect::SelfStatus { kind, duration } => {
                if let Some(f) = self.fighters.get_mut(&owner)
                    && f.alive()
                {
                    f.statuses.add(kind, duration);
                }
            }
            Effect::Deploy { kind } => {
                if !self.fighters.get(&owner).is_some_and(Fighter::alive) {
                    return;
                }
                let id = self.next_object_id;
                self.next_object_id += 1;
                let (dx, dz) = (x + dir_x * DEPLOY_DISTANCE, z + dir_z * DEPLOY_DISTANCE);
                let ttl = match kind {
                    DeployableKind::Turret => TURRET_SECONDS,
                    DeployableKind::Trap => TRAP_SECONDS,
                };
                self.deployables.push(Deployable {
                    id,
                    owner,
                    kind,
                    x: dx,
                    z: dz,
                    ttl,
                    cooldown: TURRET_INTERVAL,
                    blow,
                });
                self.events.push(Event::Deployed { id, kind, x: dx, z: dz });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fire(&mut self, owner: EntityId, shot: Shot, x: f32, z: f32, facing: f32, mult: f32, blow: Blow) {
        let id = self.next_object_id;
        self.next_object_id += 1;
        let (dir_x, dir_z) = direction(facing);
        self.projectiles.push(Projectile {
            id,
            owner,
            shot,
            x,
            z,
            dir_x,
            dir_z,
            left: shot.range,
            mult,
            blow,
            hit: Vec::new(),
        });
        self.events.push(Event::Shot {
            id,
            owner,
            kind: shot.kind,
            x,
            z,
            dir_x,
            dir_z,
            speed: shot.speed,
            range: shot.range,
        });
    }

    /// Takes health from a target, honouring blocks, batters and pushes it, and handles the death that may follow.
    pub(super) fn damage(&mut self, attacker_id: Option<EntityId>, hit: Option<Hit>, target: EntityId, amount: f32) {
        // Clients are told of an attacker only while it is still in the world.
        let attacker = attacker_id.filter(|s| self.fighters.contains_key(s));
        let Some(f) = self.fighters.get_mut(&target) else { return };
        if !f.targetable() {
            return;
        }
        let blocked = f.statuses.has(StatusKind::Block);
        let amount = if blocked { amount * BLOCK_FACTOR } else { amount };
        let amount = amount.round().max(1.0).min(f.hp.ceil());
        f.hp = (f.hp - amount).max(0.0);
        let (x, z, died) = (f.x, f.z, f.hp <= 0.0);
        let mut flags = 0;
        if blocked {
            flags |= HIT_BLOCKED;
        }
        if let Some(hit) = hit {
            if hit.blow.heavy {
                flags |= HIT_HEAVY;
            }
            // The dead neither reel nor fly.
            if !died {
                flags |= f.batter(&hit, blocked);
            }
        }
        let blow = hit.map(|h| h.blow);
        self.events.push(Event::Damage {
            target,
            attacker,
            source: blow.filter(|_| attacker.is_some()).map(|b| b.skill),
            flags,
            amount: amount as u16,
            x,
            z,
        });
        self.remember(attacker_id, target, amount);
        if died {
            self.kill(target, attacker_id);
        } else if let Some(attacker_id) = attacker_id
            && self.pilots.contains_key(&attacker_id)
            && let Some(brain) = self.brains.get_mut(&target)
            && brain.target.is_none()
        {
            // A monster hit by a player while it fights nobody turns on them, however far away they are.
            brain.target = Some(attacker_id);
            self.events.push(Event::Aggro { id: target, target: attacker_id });
        }
    }

    /// Everything a death sets off: the fall, the credit and the XP.
    pub(super) fn kill(&mut self, target: EntityId, source: Option<EntityId>) {
        let player = self.pilots.contains_key(&target);
        if let Some(f) = self.fighters.get_mut(&target) {
            f.hp = 0.0;
            f.die(if player { RESPAWN_SECONDS } else { CORPSE_SECONDS });
        }
        if let Some(pilot) = self.pilots.get_mut(&target) {
            pilot.inputs.clear();
        }
        if let Some(brain) = self.brains.get_mut(&target) {
            brain.target = None;
        }
        // A killer who has left the world gets no credit.
        let killer = source.filter(|s| *s != target && self.fighters.contains_key(s));
        self.events.push(Event::Died { id: target, killer });
        self.award_xp(target);
        self.count_kill(killer, target);
        self.drop_loot(target);
    }

    fn afflict(&mut self, target: EntityId, kind: StatusKind, secs: f32) {
        if let Some(f) = self.fighters.get_mut(&target)
            && f.targetable()
        {
            f.statuses.add(kind, secs);
            if kind == StatusKind::Stun {
                f.interrupt();
            }
        }
    }

    /// Whether `id` is blocking with its front to a projectile flying along (dir_x, dir_z).
    fn absorbs(&self, id: EntityId, dir_x: f32, dir_z: f32) -> bool {
        self.fighters.get(&id).is_some_and(|f| {
            let (fx, fz) = direction(f.facing);
            // A shot flying straight against the facing comes from dead ahead.
            f.statuses.has(StatusKind::Block) && -(fx * dir_x + fz * dir_z) >= BLOCK_FRONT_HALF_ANGLE.cos()
        })
    }

    /// A shot a block stopped: no damage, poise or push, but clients hear of it as a blocked hit of 0.
    fn absorb(&mut self, attacker_id: EntityId, blow: Blow, target: EntityId) {
        let attacker = Some(attacker_id).filter(|s| self.fighters.contains_key(s));
        let Some(f) = self.fighters.get(&target) else { return };
        let (x, z) = (f.x, f.z);
        self.events.push(Event::Damage {
            target,
            attacker,
            source: attacker.map(|_| blow.skill),
            flags: HIT_BLOCKED,
            amount: 0,
            x,
            z,
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn explode(&mut self, owner: EntityId, x: f32, z: f32, radius: f32, shot: Shot, mult: f32, hit: Hit) {
        for target in self.targets(owner, |f| (f.x - x).hypot(f.z - z) <= radius + f.radius) {
            self.damage(Some(owner), Some(hit), target, shot.damage * mult);
            if shot.root > 0.0 {
                self.afflict(target, StatusKind::Root, shot.root);
            }
        }
    }

    pub(super) fn step_projectiles(&mut self) {
        let mut i = 0;
        while i < self.projectiles.len() {
            let (owner, shot, mult, blow, dir_x, dir_z, ax, az, bx, bz, spent) = {
                let p = &mut self.projectiles[i];
                let step = (p.shot.speed * TICK_DT).min(p.left);
                let (ax, az) = (p.x, p.z);
                p.x += p.dir_x * step;
                p.z += p.dir_z * step;
                p.left -= step;
                (p.owner, p.shot, p.mult, p.blow, p.dir_x, p.dir_z, ax, az, p.x, p.z, p.left <= 1e-4)
            };

            // Everyone the shot passed through this step, nearest first.
            let already = &self.projectiles[i].hit;
            let mut crossed: Vec<(f32, EntityId, f32, f32)> = self
                .fighters
                .iter()
                .filter(|(id, f)| **id != owner && f.targetable() && !already.contains(id) && !self.spares(owner, **id))
                .filter(|(_, f)| dist_to_segment(f.x, f.z, ax, az, bx, bz) <= shot.radius + f.radius)
                .map(|(&id, f)| ((f.x - ax).hypot(f.z - az), id, f.x, f.z))
                .collect();
            crossed.sort_by(|a, b| a.0.total_cmp(&b.0));

            let mut end = None;
            for (_, victim, vx, vz) in crossed {
                self.projectiles[i].hit.push(victim);
                if self.absorbs(victim, dir_x, dir_z) {
                    self.absorb(owner, blow, victim);
                    end = Some((vx, vz, 0.0));
                    break;
                }
                if let Some(radius) = shot.explode {
                    self.explode(owner, vx, vz, radius, shot, mult, Hit::new(blow, vx, vz, dir_x, dir_z));
                    end = Some((vx, vz, radius));
                    break;
                }
                // Pushed along the shot's flight: it comes from just behind the victim.
                let hit = Hit::new(blow, vx - dir_x, vz - dir_z, dir_x, dir_z);
                self.damage(Some(owner), Some(hit), victim, shot.damage * mult);
                if shot.root > 0.0 {
                    self.afflict(victim, StatusKind::Root, shot.root);
                }
                if !shot.pierce {
                    end = Some((vx, vz, 0.0));
                    break;
                }
            }
            if end.is_none() && (spent || self.map.blocked(bx, bz, shot.radius)) {
                if let Some(radius) = shot.explode {
                    self.explode(owner, bx, bz, radius, shot, mult, Hit::new(blow, bx, bz, dir_x, dir_z));
                }
                end = Some((bx, bz, shot.explode.unwrap_or(0.0)));
            }

            match end {
                Some((x, z, burst)) => {
                    let projectile = self.projectiles.swap_remove(i);
                    self.events.push(Event::ShotEnded { id: projectile.id, x, z, burst });
                }
                None => i += 1,
            }
        }
    }

    pub(super) fn step_deployables(&mut self) {
        let mut i = 0;
        while i < self.deployables.len() {
            let (id, owner, kind, blow, x, z, mut gone, ready) = {
                let d = &mut self.deployables[i];
                d.ttl -= TICK_DT;
                d.cooldown -= TICK_DT;
                (d.id, d.owner, d.kind, d.blow, d.x, d.z, d.ttl <= 0.0, d.cooldown <= 0.0)
            };
            match kind {
                DeployableKind::Turret if ready && !gone => {
                    // The nearest enemy it can see; the hidden are safe from it.
                    let target = self
                        .fighters
                        .iter()
                        .filter(|(fid, f)| {
                            **fid != owner
                                && f.targetable()
                                && !f.statuses.has(StatusKind::Stealth)
                                && !self.spares(owner, **fid)
                        })
                        .map(|(_, f)| ((f.x - x).hypot(f.z - z), f.x, f.z))
                        .filter(|(distance, _, _)| *distance <= TURRET_RANGE)
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((_, tx, tz)) = target {
                        self.fire(owner, TURRET_SHOT, x, z, (tx - x).atan2(tz - z), 1.0, blow);
                        self.deployables[i].cooldown = TURRET_INTERVAL;
                    }
                }
                DeployableKind::Trap if !gone => {
                    let victim =
                        self.targets(owner, |f| (f.x - x).hypot(f.z - z) <= TRAP_RADIUS + f.radius).into_iter().next();
                    if let Some(victim) = victim {
                        self.damage(Some(owner), Some(Hit::new(blow, x, z, 0.0, 0.0)), victim, TRAP_DAMAGE);
                        self.afflict(victim, StatusKind::Root, TRAP_ROOT);
                        self.events.push(Event::Burst { owner, source: blow.skill, x, z, radius: TRAP_RADIUS });
                        gone = true;
                    }
                }
                _ => {}
            }
            if gone {
                self.deployables.swap_remove(i);
                self.events.push(Event::Undeployed { id });
            } else {
                i += 1;
            }
        }
    }

    /// A free spot away from every living fighter, or the village plaza if none is found.
    fn respawn_point(&mut self) -> (f32, f32) {
        for _ in 0..40 {
            let angle = self.rng.range(0.0, TAU);
            let distance = self.map.radius * 0.9 * self.rng.unit().sqrt();
            let (x, z) = (angle.cos() * distance, angle.sin() * distance);
            let crowded = self.fighters.values().any(|f| f.alive() && (f.x - x).hypot(f.z - z) < RESPAWN_CLEARANCE);
            if !crowded && !self.map.blocked(x, z, 1.5) && !self.map.in_creek(x, z) {
                return (x, z);
            }
        }
        let angle = self.rng.range(0.0, TAU);
        (angle.cos() * SPAWN_RADIUS, angle.sin() * SPAWN_RADIUS)
    }

    /// Players whose death has run its course stand up somewhere new, unless they are away or have departed.
    pub(super) fn respawn_due(&mut self) {
        let due: Vec<EntityId> = self
            .pilots
            .keys()
            .copied()
            .filter(|id| {
                self.fighters.get(id).is_some_and(|f| f.dead_for.is_some_and(|left| left <= 1e-4))
                    && self.pilots.get(id).is_some_and(|p| p.linger.is_none())
                    && !self.departed.contains(id)
            })
            .collect();
        for id in due {
            let (x, z) = self.respawn_point();
            let Some(f) = self.fighters.get_mut(&id) else { continue };
            f.x = x;
            f.z = z;
            f.hp = f.max_hp;
            f.resource = MAX_RESOURCE;
            f.cooldowns = [0.0; 5];
            f.lock = 0.0;
            f.poise.reset();
            f.dead_for = None;
            f.statuses.add(StatusKind::Invulnerable, SPAWN_PROTECTION_SECONDS);
            self.events.push(Event::Respawned { id });
        }
    }
}
