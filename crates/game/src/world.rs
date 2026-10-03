use std::collections::{BTreeMap, VecDeque};
use std::f32::consts::TAU;

use fightworld_protocol::{
    Action, Appearance, Body, ClassId, DeployableKind, EntityId, EntityInfo, EntityState, Event, FLAG_BLOCKING,
    FLAG_DEAD, FLAG_ENRAGED, FLAG_HINDERED, FLAG_PROTECTED, FLAG_STEALTH, FLAG_STUNNED, SelfState, SkillInfo,
};

use crate::combat::defs::{
    BLOCK_FACTOR, DODGE, ENRAGE_FACTOR, Effect, MAX_RESOURCE, RESOURCE_REGEN, SKILL_UNLOCK_LEVELS, SLOT_DODGE,
    STARTING_LEVEL, Shot, SkillDef, TRAP_DAMAGE, TRAP_RADIUS, TRAP_ROOT, TRAP_SECONDS, TURRET_INTERVAL, TURRET_RANGE,
    TURRET_SECONDS, TURRET_SHOT, kit,
};
use crate::combat::geometry::in_arc;
use crate::combat::status::{StatusKind, Statuses};
use crate::creeks::dist_to_segment;
use crate::map::{PLAYER_RADIUS, WorldMap};
use crate::movement::{PLAYER_SPEED, TICK_DT, sanitize_dir};
use crate::rng::Rng;

pub const MAX_QUEUED_INPUTS: usize = 10;
pub const MAX_INPUTS_PER_TICK: usize = 3;
/// Empty ticks tolerated before a player is shown as standing still.
pub const IDLE_TICKS_BEFORE_STOP: u32 = 3;
pub const RESPAWN_SECONDS: f32 = 5.0;
pub const SPAWN_PROTECTION_SECONDS: f32 = 3.0;
/// Respawns keep this far from every living player when a spot can be found.
const RESPAWN_CLEARANCE: f32 = 25.0;
const MAX_NAME_CHARS: usize = 16;
const SPAWN_RADIUS: f32 = 4.0;
/// How far in front of the character projectiles and deployables appear.
const MUZZLE: f32 = 0.8;
const DEPLOY_DISTANCE: f32 = 1.5;
/// How long a skill or dodge pressed during another action is remembered.
const ACTION_BUFFER_SECONDS: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveInput {
    pub seq: u32,
    pub move_x: f32,
    pub move_z: f32,
    pub aim_x: f32,
    pub aim_z: f32,
    pub action: Action,
}

/// The visible part of a name: letters, digits, single spaces and `-`, `'`, `_`, starting and
/// ending with a letter or digit, at most 16 characters. Everything else is dropped, including
/// invisible and direction-changing characters that would let two names look alike. May be empty.
pub fn clean_name(raw: &str) -> String {
    let mut kept = String::new();
    let mut space_pending = false;
    for c in raw.chars() {
        if c.is_control() {
            continue;
        }
        if c.is_whitespace() {
            space_pending = !kept.is_empty();
        } else if c.is_alphanumeric() || matches!(c, '-' | '\'' | '_') {
            if space_pending {
                kept.push(' ');
                space_pending = false;
            }
            kept.push(c);
        }
    }
    let edge = |c: char| !c.is_alphanumeric();
    let shortened: String = kept.trim_matches(edge).chars().take(MAX_NAME_CHARS).collect();
    shortened.trim_end_matches(edge).to_string()
}

/// Two names with the same key are the same name to players.
pub fn name_key(name: &str) -> String {
    clean_name(name).to_lowercase()
}

pub fn sanitize_name(raw: &str) -> String {
    let name = clean_name(raw);
    if name.is_empty() { "Adventurer".to_string() } else { name }
}

/// Unit vector for a facing angle (0 looks along +Z).
fn direction(facing: f32) -> (f32, f32) {
    (facing.sin(), facing.cos())
}

/// Forced movement in progress.
struct Dash {
    dir_x: f32,
    dir_z: f32,
    speed: f32,
    left: f32,
    then: Option<&'static Effect>,
}

/// An action whose wind-up is still running.
struct Pending {
    left: f32,
    effect: &'static Effect,
}

struct Player {
    name: String,
    appearance: Appearance,
    x: f32,
    z: f32,
    facing: f32,
    moving: bool,
    last_input_seq: u32,
    inputs: VecDeque<MoveInput>,
    /// Inputs this player may still apply; earns one per tick so the average rate is one step per tick.
    input_credit: usize,
    idle_ticks: u32,
    level: u32,
    hp: f32,
    resource: f32,
    /// Seconds until each slot is ready: attack, skill 1-3, dodge.
    cooldowns: [f32; 5],
    /// Seconds until another action may start.
    lock: f32,
    /// Movement multiplier while locked.
    lock_move: f32,
    /// Direction the current action goes in.
    action_facing: f32,
    statuses: Statuses,
    dash: Option<Dash>,
    pending: Option<Pending>,
    /// A skill or dodge pressed while busy, and the seconds it stays remembered.
    buffered: Option<(MoveInput, f32)>,
    /// Seconds until respawn; `None` while alive.
    dead_for: Option<f32>,
}

impl Player {
    fn alive(&self) -> bool {
        self.dead_for.is_none()
    }

    /// Can be damaged or afflicted.
    fn targetable(&self) -> bool {
        self.alive() && !self.statuses.has(StatusKind::Invulnerable)
    }

    fn max_hp(&self) -> f32 {
        kit(self.appearance.class).max_hp
    }

    fn speed_factor(&self) -> f32 {
        if !self.alive() || self.dash.is_some() {
            return 0.0;
        }
        self.statuses.speed_factor() * if self.lock > 0.0 { self.lock_move } else { 1.0 }
    }

    fn flags(&self) -> u8 {
        let s = &self.statuses;
        let mut flags = 0;
        for (on, flag) in [
            (!self.alive(), FLAG_DEAD),
            (s.has(StatusKind::Stun), FLAG_STUNNED),
            (s.has(StatusKind::Invulnerable), FLAG_PROTECTED),
            (s.has(StatusKind::Block), FLAG_BLOCKING),
            (s.has(StatusKind::Enrage), FLAG_ENRAGED),
            (s.has(StatusKind::Root) || s.has(StatusKind::Slow(0.0)), FLAG_HINDERED),
            (s.has(StatusKind::Stealth), FLAG_STEALTH),
        ] {
            if on {
                flags |= flag;
            }
        }
        flags
    }

    fn state(&self, id: EntityId) -> EntityState {
        EntityState {
            id,
            x: self.x,
            z: self.z,
            facing: self.facing,
            moving: self.moving,
            hp: self.hp.ceil().clamp(0.0, self.max_hp()) as u16,
            flags: self.flags(),
        }
    }
}

struct Projectile {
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
    /// Who a piercing shot has already hit.
    hit: Vec<EntityId>,
}

struct Deployable {
    id: u32,
    owner: EntityId,
    kind: DeployableKind,
    x: f32,
    z: f32,
    ttl: f32,
    cooldown: f32,
}

/// An effect that has come due, applied once no player is borrowed.
struct Job {
    owner: EntityId,
    effect: &'static Effect,
    x: f32,
    z: f32,
    facing: f32,
    mult: f32,
}

pub struct World {
    map: WorldMap,
    rng: Rng,
    next_id: EntityId,
    next_object_id: u32,
    tick: u32,
    players: BTreeMap<EntityId, Player>,
    projectiles: Vec<Projectile>,
    deployables: Vec<Deployable>,
    events: Vec<Event>,
}

#[derive(PartialEq)]
enum Start {
    Started,
    /// Another action is still running; the press may be worth remembering.
    Busy,
    Refused,
}

/// Tries to start an action for a player. Refusals are silent and cost nothing.
fn start_action(p: &mut Player, id: EntityId, input: &MoveInput, events: &mut Vec<Event>) -> Start {
    let slot = match input.action {
        Action::None => return Start::Refused,
        Action::Attack => 0,
        Action::Skill1 => 1,
        Action::Skill2 => 2,
        Action::Skill3 => 3,
        Action::Dodge => SLOT_DODGE,
    };
    if p.statuses.has(StatusKind::Stun) {
        return Start::Refused;
    }
    let kit = kit(p.appearance.class);
    let def: &'static SkillDef = match slot {
        0 => &kit.attack,
        SLOT_DODGE => &DODGE,
        _ if p.level < SKILL_UNLOCK_LEVELS[slot - 1] => return Start::Refused,
        _ => &kit.skills[slot - 1],
    };
    // A rooted player cannot roll, leap or blink, so they are not charged for trying.
    let moves = matches!(def.effect, Effect::Dash { .. } | Effect::Teleport { .. });
    if (moves && p.statuses.has(StatusKind::Root)) || p.cooldowns[slot] > 0.0 || p.resource < def.cost {
        return Start::Refused;
    }
    if p.lock > 0.0 || p.dash.is_some() || p.pending.is_some() {
        return Start::Busy;
    }
    p.resource -= def.cost;
    p.cooldowns[slot] = def.cooldown;
    p.lock = def.lock;
    p.lock_move = def.lock_move;
    // Acting gives away a hidden player, and attacking gives up spawn protection.
    p.statuses.remove(StatusKind::Stealth);
    if slot != SLOT_DODGE {
        p.statuses.remove(StatusKind::Invulnerable);
    }
    // The dodge goes where the player is heading; everything else goes where they aim.
    let (mx, mz) = sanitize_dir(input.move_x, input.move_z);
    p.action_facing = if slot == SLOT_DODGE && (mx != 0.0 || mz != 0.0) { mx.atan2(mz) } else { p.facing };
    p.pending = Some(Pending { left: def.windup, effect: &def.effect });
    events.push(Event::Action { id, anim: def.anim });
    Start::Started
}

fn job(p: &Player, id: EntityId, effect: &'static Effect) -> Job {
    let mult = if p.statuses.has(StatusKind::Enrage) { ENRAGE_FACTOR } else { 1.0 };
    Job { owner: id, effect, x: p.x, z: p.z, facing: p.action_facing, mult }
}

impl World {
    pub fn new(map: WorldMap) -> Self {
        Self {
            map,
            rng: Rng::new(0x5eed),
            next_id: 1,
            next_object_id: 1,
            tick: 0,
            players: BTreeMap::new(),
            projectiles: Vec::new(),
            deployables: Vec::new(),
            events: Vec::new(),
        }
    }

    pub fn map(&self) -> &WorldMap {
        &self.map
    }

    pub fn tick_count(&self) -> u32 {
        self.tick
    }

    pub fn add_player(&mut self, name: &str, appearance: Appearance) -> EntityId {
        let id = self.next_id;
        self.next_id += 1;
        // Spread spawns on a small ring so new players do not stack.
        let angle = id as f32 * 2.4;
        let mut statuses = Statuses::default();
        statuses.add(StatusKind::Invulnerable, SPAWN_PROTECTION_SECONDS);
        self.players.insert(
            id,
            Player {
                name: sanitize_name(name),
                appearance,
                x: angle.cos() * SPAWN_RADIUS,
                z: angle.sin() * SPAWN_RADIUS,
                facing: 0.0,
                moving: false,
                last_input_seq: 0,
                inputs: VecDeque::new(),
                input_credit: MAX_INPUTS_PER_TICK,
                idle_ticks: 0,
                level: STARTING_LEVEL,
                hp: kit(appearance.class).max_hp,
                resource: MAX_RESOURCE,
                cooldowns: [0.0; 5],
                lock: 0.0,
                lock_move: 1.0,
                action_facing: 0.0,
                statuses,
                dash: None,
                pending: None,
                buffered: None,
                dead_for: None,
            },
        );
        id
    }

    /// Removes a player and what they deployed. Their shots already in the air fly on.
    pub fn remove_player(&mut self, id: EntityId) -> bool {
        let events = &mut self.events;
        self.deployables.retain(|d| {
            if d.owner == id {
                events.push(Event::Undeployed { id: d.id });
            }
            d.owner != id
        });
        self.players.remove(&id).is_some()
    }

    pub fn queue_input(&mut self, id: EntityId, input: MoveInput) {
        if let Some(player) = self.players.get_mut(&id)
            && player.inputs.len() < MAX_QUEUED_INPUTS
        {
            player.inputs.push_back(input);
        }
    }

    /// Everything that happened since the last call, in order.
    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        let ids: Vec<EntityId> = self.players.keys().copied().collect();
        let mut jobs = Vec::new();
        for id in ids {
            self.step_player(id, &mut jobs);
        }
        // Everyone's due effects are collected before any is applied, so two players
        // striking on the same tick both land.
        for job in jobs {
            self.apply(job);
        }
        self.step_projectiles();
        self.step_deployables();
        self.respawn_due();
    }

    fn step_player(&mut self, id: EntityId, jobs: &mut Vec<Job>) {
        let World { map, players, events, .. } = self;
        let Some(p) = players.get_mut(&id) else { return };

        if let Some(left) = p.dead_for.as_mut() {
            *left -= TICK_DT;
            // Acknowledge what arrives while dead so the client does not replay it after respawn.
            if let Some(last) = p.inputs.back() {
                p.last_input_seq = last.seq;
            }
            p.inputs.clear();
            p.moving = false;
            return;
        }

        for cooldown in &mut p.cooldowns {
            *cooldown = (*cooldown - TICK_DT).max(0.0);
        }
        p.lock = (p.lock - TICK_DT).max(0.0);
        p.hp = (p.hp + p.statuses.tick(TICK_DT)).min(p.max_hp());
        p.resource = (p.resource + RESOURCE_REGEN * TICK_DT).min(MAX_RESOURCE);

        p.input_credit = (p.input_credit + 1).min(MAX_INPUTS_PER_TICK);
        let mut applied = false;
        while p.input_credit > 0 {
            let Some(input) = p.inputs.pop_front() else { break };
            p.input_credit -= 1;
            applied = true;
            let aim_len = (input.aim_x * input.aim_x + input.aim_z * input.aim_z).sqrt();
            if aim_len.is_finite() && aim_len > 1e-4 && !p.statuses.has(StatusKind::Stun) && p.dash.is_none() {
                p.facing = input.aim_x.atan2(input.aim_z);
            }
            let speed = PLAYER_SPEED * p.speed_factor();
            let (x, z) = map.step(p.x, p.z, input.move_x, input.move_z, speed, TICK_DT);
            p.moving = x != p.x || z != p.z;
            p.x = x;
            p.z = z;
            p.last_input_seq = input.seq;
            match start_action(p, id, &input, events) {
                Start::Started => p.buffered = None,
                // A held attack repeats by itself; only skills and the dodge are worth remembering.
                Start::Busy if input.action != Action::Attack => p.buffered = Some((input, ACTION_BUFFER_SECONDS)),
                _ => {}
            }
        }
        // A press made while busy starts as soon as the character is free, if that is soon.
        if let Some((input, left)) = p.buffered.take() {
            let left = left - TICK_DT;
            if left > 0.0 && start_action(p, id, &input, events) == Start::Busy {
                p.buffered = Some((input, left));
            }
        }
        if applied {
            p.idle_ticks = 0;
        } else {
            p.idle_ticks += 1;
            if p.idle_ticks >= IDLE_TICKS_BEFORE_STOP {
                p.moving = false;
            }
        }

        if let Some(dash) = p.dash.as_mut() {
            let (x, z) = map.step(p.x, p.z, dash.dir_x, dash.dir_z, dash.speed, TICK_DT);
            p.x = x;
            p.z = z;
            dash.left -= TICK_DT;
            if dash.left <= 1e-4 {
                let then = dash.then;
                p.dash = None;
                if let Some(effect) = then {
                    jobs.push(job(p, id, effect));
                }
            }
        }

        if let Some(pending) = p.pending.as_mut() {
            pending.left -= TICK_DT;
            if pending.left <= 1e-4 {
                let effect = pending.effect;
                p.pending = None;
                jobs.push(job(p, id, effect));
            }
        }
    }

    /// Living, damageable players other than `owner` that satisfy `reach`.
    fn targets(&self, owner: EntityId, reach: impl Fn(&Player) -> bool) -> Vec<EntityId> {
        self.players.iter().filter(|(id, p)| **id != owner && p.targetable() && reach(p)).map(|(&id, _)| id).collect()
    }

    fn apply(&mut self, job: Job) {
        let Job { owner, x, z, facing, mult, .. } = job;
        let (dir_x, dir_z) = direction(facing);
        match *job.effect {
            Effect::Arc { range, half_angle, damage, stun } => {
                for target in self.targets(owner, |p| in_arc(x, z, facing, range, half_angle, p.x, p.z, PLAYER_RADIUS))
                {
                    self.damage(Some(owner), target, damage * mult);
                    if stun > 0.0 {
                        self.afflict(target, StatusKind::Stun, stun);
                    }
                }
            }
            Effect::Nova { radius, damage, slow } => {
                self.events.push(Event::Burst { x, z, radius });
                for target in self.targets(owner, |p| (p.x - x).hypot(p.z - z) <= radius + PLAYER_RADIUS) {
                    self.damage(Some(owner), target, damage * mult);
                    if let Some((factor, secs)) = slow {
                        self.afflict(target, StatusKind::Slow(factor), secs);
                    }
                }
            }
            Effect::Shots { count, spread, shot } => {
                for i in 0..count {
                    let offset =
                        if count > 1 { -spread + 2.0 * spread * f32::from(i) / f32::from(count - 1) } else { 0.0 };
                    self.fire(owner, shot, x + dir_x * MUZZLE, z + dir_z * MUZZLE, facing + offset, mult);
                }
            }
            Effect::Dash { distance, duration, invulnerable, then } => {
                let Some(p) = self.players.get_mut(&owner) else { return };
                if !p.alive() || p.statuses.has(StatusKind::Root) {
                    return;
                }
                p.dash = Some(Dash { dir_x, dir_z, speed: distance / duration, left: duration, then });
                if invulnerable {
                    p.statuses.add(StatusKind::Invulnerable, duration + 0.1);
                }
            }
            Effect::Teleport { distance } => {
                let map = &self.map;
                let Some(p) = self.players.get_mut(&owner) else { return };
                if !p.alive() || p.statuses.has(StatusKind::Root) {
                    return;
                }
                // Walked in unit steps so walls stop a blink the way they stop a walk.
                let mut left = distance;
                while left > 0.0 {
                    let step = left.min(1.0);
                    (p.x, p.z) = map.step(p.x, p.z, dir_x, dir_z, step, 1.0);
                    left -= step;
                }
            }
            Effect::SelfStatus { kind, duration } => {
                if let Some(p) = self.players.get_mut(&owner)
                    && p.alive()
                {
                    p.statuses.add(kind, duration);
                }
            }
            Effect::Deploy { kind } => {
                if !self.players.get(&owner).is_some_and(Player::alive) {
                    return;
                }
                let id = self.next_object_id;
                self.next_object_id += 1;
                let (dx, dz) = (x + dir_x * DEPLOY_DISTANCE, z + dir_z * DEPLOY_DISTANCE);
                let ttl = match kind {
                    DeployableKind::Turret => TURRET_SECONDS,
                    DeployableKind::Trap => TRAP_SECONDS,
                };
                self.deployables.push(Deployable { id, owner, kind, x: dx, z: dz, ttl, cooldown: TURRET_INTERVAL });
                self.events.push(Event::Deployed { id, kind, x: dx, z: dz });
            }
        }
    }

    fn fire(&mut self, owner: EntityId, shot: Shot, x: f32, z: f32, facing: f32, mult: f32) {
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
            hit: Vec::new(),
        });
        self.events.push(Event::Shot { id, kind: shot.kind, x, z, dir_x, dir_z, speed: shot.speed, range: shot.range });
    }

    /// Takes health from a target, honouring blocks, and handles the death that may follow.
    fn damage(&mut self, source: Option<EntityId>, target: EntityId, amount: f32) {
        let Some(p) = self.players.get_mut(&target) else { return };
        if !p.targetable() {
            return;
        }
        let amount = if p.statuses.has(StatusKind::Block) { amount * BLOCK_FACTOR } else { amount };
        let amount = amount.round().max(1.0).min(p.hp.ceil());
        p.hp = (p.hp - amount).max(0.0);
        self.events.push(Event::Damage { target, amount: amount as u16, x: p.x, z: p.z });
        if p.hp <= 0.0 {
            p.dead_for = Some(RESPAWN_SECONDS);
            p.statuses.clear();
            p.dash = None;
            p.pending = None;
            p.buffered = None;
            p.moving = false;
            p.inputs.clear();
            // A killer who has left the world gets no credit.
            let killer = source.filter(|s| *s != target && self.players.contains_key(s));
            self.events.push(Event::Died { id: target, killer });
        }
    }

    fn afflict(&mut self, target: EntityId, kind: StatusKind, secs: f32) {
        if let Some(p) = self.players.get_mut(&target)
            && p.targetable()
        {
            p.statuses.add(kind, secs);
            if kind == StatusKind::Stun {
                // A stun interrupts: the swing being wound up or the leap in progress is lost.
                p.pending = None;
                p.dash = None;
                p.buffered = None;
            }
        }
    }

    fn explode(&mut self, owner: EntityId, x: f32, z: f32, radius: f32, shot: Shot, mult: f32) {
        for target in self.targets(owner, |p| (p.x - x).hypot(p.z - z) <= radius + PLAYER_RADIUS) {
            self.damage(Some(owner), target, shot.damage * mult);
            if shot.root > 0.0 {
                self.afflict(target, StatusKind::Root, shot.root);
            }
        }
    }

    fn step_projectiles(&mut self) {
        let mut i = 0;
        while i < self.projectiles.len() {
            let (owner, shot, mult, ax, az, bx, bz, spent) = {
                let p = &mut self.projectiles[i];
                let step = (p.shot.speed * TICK_DT).min(p.left);
                let (ax, az) = (p.x, p.z);
                p.x += p.dir_x * step;
                p.z += p.dir_z * step;
                p.left -= step;
                (p.owner, p.shot, p.mult, ax, az, p.x, p.z, p.left <= 1e-4)
            };

            // Everyone the shot passed through this step, nearest first.
            let already = &self.projectiles[i].hit;
            let mut crossed: Vec<(f32, EntityId, f32, f32)> = self
                .players
                .iter()
                .filter(|(id, p)| **id != owner && p.targetable() && !already.contains(id))
                .filter(|(_, p)| dist_to_segment(p.x, p.z, ax, az, bx, bz) <= shot.radius + PLAYER_RADIUS)
                .map(|(&id, p)| ((p.x - ax).hypot(p.z - az), id, p.x, p.z))
                .collect();
            crossed.sort_by(|a, b| a.0.total_cmp(&b.0));

            let mut end = None;
            for (_, victim, vx, vz) in crossed {
                self.projectiles[i].hit.push(victim);
                if let Some(radius) = shot.explode {
                    self.explode(owner, vx, vz, radius, shot, mult);
                    end = Some((vx, vz));
                    break;
                }
                self.damage(Some(owner), victim, shot.damage * mult);
                if shot.root > 0.0 {
                    self.afflict(victim, StatusKind::Root, shot.root);
                }
                if !shot.pierce {
                    end = Some((vx, vz));
                    break;
                }
            }
            if end.is_none() && (spent || self.map.blocked(bx, bz, shot.radius)) {
                if let Some(radius) = shot.explode {
                    self.explode(owner, bx, bz, radius, shot, mult);
                }
                end = Some((bx, bz));
            }

            match end {
                Some((x, z)) => {
                    let projectile = self.projectiles.swap_remove(i);
                    self.events.push(Event::ShotEnded { id: projectile.id, x, z, burst: shot.explode.unwrap_or(0.0) });
                }
                None => i += 1,
            }
        }
    }

    fn step_deployables(&mut self) {
        let mut i = 0;
        while i < self.deployables.len() {
            let (id, owner, kind, x, z, mut gone, ready) = {
                let d = &mut self.deployables[i];
                d.ttl -= TICK_DT;
                d.cooldown -= TICK_DT;
                (d.id, d.owner, d.kind, d.x, d.z, d.ttl <= 0.0, d.cooldown <= 0.0)
            };
            match kind {
                DeployableKind::Turret if ready && !gone => {
                    // The nearest enemy it can see; the hidden are safe from it.
                    let target = self
                        .players
                        .iter()
                        .filter(|(pid, p)| **pid != owner && p.targetable() && !p.statuses.has(StatusKind::Stealth))
                        .map(|(_, p)| ((p.x - x).hypot(p.z - z), p.x, p.z))
                        .filter(|(distance, _, _)| *distance <= TURRET_RANGE)
                        .min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((_, tx, tz)) = target {
                        self.fire(owner, TURRET_SHOT, x, z, (tx - x).atan2(tz - z), 1.0);
                        self.deployables[i].cooldown = TURRET_INTERVAL;
                    }
                }
                DeployableKind::Trap if !gone => {
                    let victim = self
                        .targets(owner, |p| (p.x - x).hypot(p.z - z) <= TRAP_RADIUS + PLAYER_RADIUS)
                        .into_iter()
                        .next();
                    if let Some(victim) = victim {
                        self.damage(Some(owner), victim, TRAP_DAMAGE);
                        self.afflict(victim, StatusKind::Root, TRAP_ROOT);
                        self.events.push(Event::Burst { x, z, radius: TRAP_RADIUS });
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

    /// A free spot away from every living player, or the village plaza if none is found.
    fn respawn_point(&mut self) -> (f32, f32) {
        for _ in 0..40 {
            let angle = self.rng.range(0.0, TAU);
            let distance = self.map.radius * 0.9 * self.rng.unit().sqrt();
            let (x, z) = (angle.cos() * distance, angle.sin() * distance);
            let crowded = self.players.values().any(|p| p.alive() && (p.x - x).hypot(p.z - z) < RESPAWN_CLEARANCE);
            if !crowded && !self.map.blocked(x, z, 1.5) && !self.map.in_creek(x, z) {
                return (x, z);
            }
        }
        let angle = self.rng.range(0.0, TAU);
        (angle.cos() * SPAWN_RADIUS, angle.sin() * SPAWN_RADIUS)
    }

    fn respawn_due(&mut self) {
        let due: Vec<EntityId> = self
            .players
            .iter()
            .filter(|(_, p)| p.dead_for.is_some_and(|left| left <= 1e-4))
            .map(|(&id, _)| id)
            .collect();
        for id in due {
            let (x, z) = self.respawn_point();
            let Some(p) = self.players.get_mut(&id) else { continue };
            p.x = x;
            p.z = z;
            p.hp = p.max_hp();
            p.resource = MAX_RESOURCE;
            p.cooldowns = [0.0; 5];
            p.lock = 0.0;
            p.dead_for = None;
            p.statuses.add(StatusKind::Invulnerable, SPAWN_PROTECTION_SECONDS);
            self.events.push(Event::Respawned { id });
        }
    }

    pub fn info(&self, id: EntityId) -> Option<EntityInfo> {
        self.players.get(&id).map(|p| EntityInfo {
            id,
            name: p.name.clone(),
            body: Body::Player { appearance: p.appearance },
            level: p.level,
            max_hp: p.max_hp() as u16,
        })
    }

    pub fn infos(&self) -> Vec<EntityInfo> {
        self.players.keys().filter_map(|&id| self.info(id)).collect()
    }

    /// Every player, hidden or not.
    pub fn states(&self) -> Vec<EntityState> {
        self.players.iter().map(|(&id, p)| p.state(id)).collect()
    }

    /// What `viewer` may see: everyone except other players in stealth.
    pub fn states_for(&self, viewer: EntityId) -> Vec<EntityState> {
        self.players
            .iter()
            .filter(|(id, p)| **id == viewer || !p.statuses.has(StatusKind::Stealth))
            .map(|(&id, p)| p.state(id))
            .collect()
    }

    pub fn self_state(&self, id: EntityId) -> Option<SelfState> {
        self.players.get(&id).map(|p| SelfState {
            resource: p.resource,
            cooldowns: p.cooldowns,
            speed_factor: p.speed_factor(),
        })
    }

    /// `Deployed` events for everything currently standing, for a client that just joined.
    pub fn deployed(&self) -> Vec<Event> {
        self.deployables.iter().map(|d| Event::Deployed { id: d.id, kind: d.kind, x: d.x, z: d.z }).collect()
    }

    /// The skill bar of a class: attack, three skills, dodge.
    pub fn kit_info(class: ClassId) -> Vec<SkillInfo> {
        let kit = kit(class);
        [&kit.attack, &kit.skills[0], &kit.skills[1], &kit.skills[2], &DODGE]
            .into_iter()
            .map(|s| SkillInfo { name: s.name.to_string(), cost: s.cost, cooldown: s.cooldown })
            .collect()
    }

    pub fn last_input_seq(&self, id: EntityId) -> Option<u32> {
        self.players.get(&id).map(|p| p.last_input_seq)
    }

    // --- Test and tooling support -------------------------------------------------------

    /// Puts a player somewhere, facing a direction.
    pub fn place(&mut self, id: EntityId, x: f32, z: f32, facing: f32) {
        if let Some(p) = self.players.get_mut(&id) {
            (p.x, p.z, p.facing) = (x, z, facing);
        }
    }

    pub fn set_level(&mut self, id: EntityId, level: u32) {
        if let Some(p) = self.players.get_mut(&id) {
            p.level = level;
        }
    }

    /// Ends spawn protection now.
    pub fn end_protection(&mut self, id: EntityId) {
        if let Some(p) = self.players.get_mut(&id) {
            p.statuses.remove(StatusKind::Invulnerable);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::{PLAYER_SPEED, TICK_DT};

    fn look(class: ClassId) -> Appearance {
        Appearance { class, color_scheme: 0, show_headgear: true, show_back: true }
    }

    fn input(seq: u32, move_x: f32) -> MoveInput {
        MoveInput { seq, move_x, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::None }
    }

    fn still(seq: u32, aim_x: f32, aim_z: f32) -> MoveInput {
        MoveInput { seq, move_x: 0.0, move_z: 0.0, aim_x, aim_z, action: Action::None }
    }

    fn state(world: &World, id: EntityId) -> EntityState {
        world.states().into_iter().find(|s| s.id == id).unwrap()
    }

    #[test]
    fn players_get_distinct_ids_and_spawn_points() {
        let mut world = World::new(WorldMap::empty(100.0));
        let a = world.add_player("A", look(ClassId::Knight));
        let b = world.add_player("B", look(ClassId::Mage));
        assert_ne!(a, b);
        let (sa, sb) = (state(&world, a), state(&world, b));
        assert!((sa.x - sb.x).abs() + (sa.z - sb.z).abs() > 1.0);
    }

    #[test]
    fn input_moves_player_and_records_seq() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        let start = state(&world, id);
        world.queue_input(id, input(1, 1.0));
        world.tick();
        let after = state(&world, id);
        assert!((after.x - start.x - PLAYER_SPEED * TICK_DT).abs() < 1e-4);
        assert!(after.moving);
        assert_eq!(world.last_input_seq(id), Some(1));
        assert_eq!(world.tick_count(), 1);
    }

    #[test]
    fn facing_follows_aim() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        world.queue_input(id, still(1, 1.0, 0.0));
        world.tick();
        let s = state(&world, id);
        assert!((s.facing - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        assert!(!s.moving);
    }

    #[test]
    fn non_finite_aim_keeps_previous_facing() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        world.queue_input(id, input(1, 0.0));
        world.tick();
        let before = state(&world, id).facing;
        world.queue_input(id, still(2, f32::NAN, 0.0));
        world.tick();
        assert_eq!(state(&world, id).facing, before);
    }

    #[test]
    fn flooding_inputs_does_not_exceed_speed_cap() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        let start = state(&world, id);
        for seq in 1..=50 {
            world.queue_input(id, input(seq, 1.0));
        }
        world.tick();
        let after = state(&world, id);
        let max = MAX_INPUTS_PER_TICK as f32 * PLAYER_SPEED * TICK_DT;
        assert!(after.x - start.x <= max + 1e-4);
        // Only MAX_QUEUED_INPUTS were kept: 3 applied now, 7 left for later ticks.
        for _ in 0..10 {
            world.tick();
        }
        let total = state(&world, id).x - start.x;
        assert!((total - MAX_QUEUED_INPUTS as f32 * PLAYER_SPEED * TICK_DT).abs() < 1e-3);
    }

    #[test]
    fn sustained_flooding_averages_one_input_per_tick() {
        let mut world = World::new(WorldMap::empty(1000.0));
        let id = world.add_player("A", look(ClassId::Knight));
        let start = state(&world, id);
        let mut seq = 0;
        for _ in 0..100 {
            for _ in 0..5 {
                seq += 1;
                world.queue_input(id, input(seq, 1.0));
            }
            world.tick();
        }
        let moved = state(&world, id).x - start.x;
        let max = (100 + MAX_INPUTS_PER_TICK) as f32 * PLAYER_SPEED * TICK_DT;
        assert!(moved <= max + 1e-3, "moved {moved}, max {max}");
    }

    #[test]
    fn late_inputs_catch_up_after_an_empty_tick() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        for seq in 1..=3 {
            world.queue_input(id, input(seq, 1.0));
        }
        world.tick();
        world.tick(); // nothing arrived this tick
        let before = state(&world, id).x;
        world.queue_input(id, input(4, 1.0));
        world.queue_input(id, input(5, 1.0));
        world.tick();
        assert!((state(&world, id).x - before - 2.0 * PLAYER_SPEED * TICK_DT).abs() < 1e-4);
    }

    #[test]
    fn player_stops_running_when_inputs_stop_arriving() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        world.queue_input(id, input(1, 1.0));
        world.tick();
        world.tick();
        assert!(state(&world, id).moving, "one empty tick is network jitter");
        for _ in 0..IDLE_TICKS_BEFORE_STOP {
            world.tick();
        }
        assert!(!state(&world, id).moving);
    }

    #[test]
    fn removed_player_disappears_and_ignores_input() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        assert!(world.remove_player(id));
        assert!(!world.remove_player(id));
        world.queue_input(id, input(1, 1.0));
        world.tick();
        assert!(world.states().is_empty());
        assert_eq!(world.last_input_seq(id), None);
    }

    #[test]
    fn names_are_sanitised() {
        assert_eq!(sanitize_name("  Ada  "), "Ada");
        assert_eq!(sanitize_name(""), "Adventurer");
        assert_eq!(sanitize_name(" \t\n "), "Adventurer");
        assert_eq!(sanitize_name("A\u{0007}d\na"), "Ada");
        assert_eq!(sanitize_name("abcdefghijklmnopqrstuvwxyz"), "abcdefghijklmnop");
        assert_eq!(sanitize_name("ÅÄÖåäö"), "ÅÄÖåäö");
    }

    #[test]
    fn names_keep_only_visible_name_characters() {
        // Zero-width and direction-override characters would make look-alike or blank names.
        assert_eq!(clean_name("Hero\u{200B}"), "Hero");
        assert_eq!(clean_name("\u{200B}\u{200D}\u{2060}"), "");
        assert_eq!(clean_name("\u{202E}Hero"), "Hero");
        assert_eq!(clean_name("So\u{00AD}ft"), "Soft");
        assert_eq!(clean_name("<b>Hi</b>"), "bHib");
        assert_eq!(clean_name("Sir   Jean-Luc  O'Neil_2"), "Sir Jean-Luc O'N");
        assert_eq!(clean_name("  - Åsa -  "), "Åsa");
        assert_eq!(clean_name("--''__"), "");
        assert_eq!(clean_name("李小龙"), "李小龙");
    }

    #[test]
    fn name_keys_ignore_case() {
        assert_eq!(name_key("ÅSA Hero"), name_key("åsa hero"));
        assert_ne!(name_key("Hero"), name_key("Hera"));
    }

    #[test]
    fn info_reports_sanitised_name_look_and_health() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("  Bo ", look(ClassId::Druid));
        let expected = EntityInfo {
            id,
            name: "Bo".into(),
            body: Body::Player { appearance: look(ClassId::Druid) },
            level: STARTING_LEVEL,
            max_hp: 100,
        };
        assert_eq!(world.info(id), Some(expected));
        assert_eq!(world.infos().len(), 1);
        assert_eq!(state(&world, id).hp, 100);
    }
}
