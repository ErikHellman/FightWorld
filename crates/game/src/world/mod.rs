//! The simulation: players and everything they fight, their actions, shots and deployables.

mod champions;
mod combat;
mod drops;
mod dungeon;
mod fighter;
mod inn;
mod leaving;
mod monsters;
mod progression;
mod spawner;

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use fightworld_protocol::{
    Action, Appearance, ClassId, EntityId, EntityInfo, EntityState, Event, MonsterKind, PvpRules, SelfState, SkillInfo,
};

use crate::clock::{Clock, START_SECONDS};
use crate::combat::defs::{DODGE, SKILL_UNLOCK_LEVELS, area, kit, motion, volley};
use crate::combat::status::StatusKind;
use crate::items::inventory::Inventory;
use crate::map::WorldMap;
use crate::movement::{PLAYER_SPEED, TICK_DT};
use crate::progress::xp_to_next;
use crate::rng::Rng;
use crate::talents::Talents;
use crate::weather::Weather;
use combat::{Deployable, Projectile};
use drops::GroundDrop;
use dungeon::Dungeon;
use fighter::{Fighter, Job, Start, advance_actions, carry_knock, charge_obstacles, start_action};
use monsters::Brain;
use progression::DamageLog;

pub use champions::{CHAMPION_LEVELS, CHAMPION_SECONDS};
pub use drops::{DROP_SECONDS, Order, PICKUP_RANGE, POTION_COOLDOWN};
pub use dungeon::{CryptRun, crypt_intro};
pub use leaving::{LINGER_SECONDS, LOW_HEALTH, Progress};
pub use monsters::WANDER_RADIUS;

/// Healing over time is summed for this long into one `Healed` event.
pub const HEAL_REPORT_SECONDS: f32 = 1.0;
pub const MAX_QUEUED_INPUTS: usize = 10;
pub const MAX_INPUTS_PER_TICK: usize = 3;
/// Empty ticks tolerated before a player is shown as standing still.
pub const IDLE_TICKS_BEFORE_STOP: u32 = 3;
pub const RESPAWN_SECONDS: f32 = 5.0;
pub const SPAWN_PROTECTION_SECONDS: f32 = 3.0;
/// Snapshots carry only what is this close to the viewer.
pub const VIEW_RADIUS: f32 = 80.0;
/// Seconds a dead monster lies before it is taken away.
pub const CORPSE_SECONDS: f32 = 4.0;
const MAX_NAME_CHARS: usize = 16;
const SPAWN_RADIUS: f32 = 4.0;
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

/// Monsters that came and went, for clients to be told about.
#[derive(Debug, Default, PartialEq)]
pub struct Roster {
    pub spawned: Vec<EntityInfo>,
    pub despawned: Vec<EntityId>,
}

/// What only a player has: the inputs that steer them.
struct Pilot {
    inputs: VecDeque<MoveInput>,
    /// Inputs this player may still apply; earns one per tick so the average rate is one step per tick.
    input_credit: usize,
    idle_ticks: u32,
    last_input_seq: u32,
    /// The input that started this player's current or latest move.
    action_seq: u32,
    xp: u32,
    /// Players this one has slain.
    kills: u32,
    inventory: Inventory,
    talents: Talents,
    /// Seconds before another potion may be drunk.
    potion_cooldown: f32,
    /// Seconds left before a disconnected player's character is forfeited; None while connected.
    linger: Option<f32>,
}

pub struct World {
    map: WorldMap,
    rng: Rng,
    next_id: EntityId,
    next_object_id: u32,
    tick: u32,
    /// Everyone who fights, players and monsters alike.
    fighters: BTreeMap<EntityId, Fighter>,
    /// The players among the fighters.
    pilots: BTreeMap<EntityId, Pilot>,
    /// The monsters among the fighters.
    brains: BTreeMap<EntityId, Brain>,
    /// Monsters added and removed since the last `drain_roster`.
    spawned: Vec<EntityId>,
    despawned: Vec<EntityId>,
    projectiles: Vec<Projectile>,
    deployables: Vec<Deployable>,
    events: Vec<Event>,
    clock: Clock,
    weather: Weather,
    /// Whether the world fills itself with monsters.
    spawning: bool,
    /// Seconds until the next spawn may happen.
    spawn_cooldown: f32,
    /// Kinds that may not spawn yet, with the seconds left.
    respawn_delays: BTreeMap<MonsterKind, f32>,
    /// The champion abroad, if any, and seconds until the next one is due.
    champion: Option<EntityId>,
    champion_timer: f32,
    /// Who has hurt each fighter lately.
    damage_log: BTreeMap<EntityId, DamageLog>,
    /// Players whose level or held gear changed since the last `drain_changed`.
    changed: BTreeSet<EntityId>,
    /// Things lying on the ground.
    drops: Vec<GroundDrop>,
    /// Players whose belongings changed since the last drain_inventories.
    dirty: BTreeSet<EntityId>,
    /// Characters whose session ended this tick.
    departed: Vec<EntityId>,
    /// How long disconnected characters stay.
    linger_seconds: f32,
    /// Who may fight whom among players.
    pvp: PvpRules,
    /// The party each grouped player belongs to. Party members cannot hurt each other and share XP.
    parties: BTreeMap<EntityId, u32>,
    /// The Crypt's rooms in use, and who may open one when.
    dungeon: Dungeon,
}

impl World {
    pub fn new(map: WorldMap) -> Self {
        Self {
            map,
            rng: Rng::new(0x5eed),
            next_id: 1,
            next_object_id: 1,
            tick: 0,
            fighters: BTreeMap::new(),
            pilots: BTreeMap::new(),
            brains: BTreeMap::new(),
            spawned: Vec::new(),
            despawned: Vec::new(),
            projectiles: Vec::new(),
            deployables: Vec::new(),
            events: Vec::new(),
            clock: Clock::at(START_SECONDS),
            weather: Weather::new(0x5ca1e),
            spawning: false,
            spawn_cooldown: 0.0,
            respawn_delays: BTreeMap::new(),
            champion: None,
            champion_timer: champions::CHAMPION_SECONDS,
            damage_log: BTreeMap::new(),
            changed: BTreeSet::new(),
            drops: Vec::new(),
            dirty: BTreeSet::new(),
            departed: Vec::new(),
            linger_seconds: LINGER_SECONDS,
            pvp: crate::pvp::OPEN,
            parties: BTreeMap::new(),
            dungeon: Dungeon::default(),
        }
    }

    pub fn map(&self) -> &WorldMap {
        &self.map
    }

    pub fn tick_count(&self) -> u32 {
        self.tick
    }

    /// Lets the world fill itself with monsters. Off by default.
    pub fn set_spawning(&mut self, on: bool) {
        self.spawning = on;
    }

    /// Who may fight whom among players. Everyone, by default.
    pub fn set_pvp(&mut self, rules: PvpRules) {
        self.pvp = rules;
    }

    pub fn pvp(&self) -> PvpRules {
        self.pvp
    }

    /// Puts a player in a party, or (with `None`) takes them out of one.
    pub fn set_party(&mut self, id: EntityId, party: Option<u32>) {
        match party {
            Some(party) if self.pilots.contains_key(&id) => {
                self.parties.insert(id, party);
            }
            _ => {
                self.parties.remove(&id);
            }
        }
    }

    pub fn party_of(&self, id: EntityId) -> Option<u32> {
        self.parties.get(&id).copied()
    }

    /// Whether two players are in the same party.
    pub fn allies(&self, a: EntityId, b: EntityId) -> bool {
        a != b && self.party_of(a).is_some_and(|p| self.party_of(b) == Some(p))
    }

    /// Whether `target` is out of `attacker`'s reach: both are players, and they are in one party,
    /// or in the Crypt (where everyone in a room is on one side), or the PvP rules keep their levels
    /// apart. Monsters, and whatever monsters hit, are never spared.
    pub(super) fn spares(&self, attacker: EntityId, target: EntityId) -> bool {
        if !(self.pilots.contains_key(&attacker) && self.pilots.contains_key(&target)) {
            return false;
        }
        if self.allies(attacker, target)
            || self.fighters.get(&target).is_some_and(|f| crate::crypt::room_of(f.x, f.z).is_some())
        {
            return true;
        }
        match (self.fighters.get(&attacker), self.fighters.get(&target)) {
            (Some(a), Some(b)) => !crate::pvp::may_fight(self.pvp, a.level, b.level),
            _ => false,
        }
    }

    pub fn clock(&self) -> Clock {
        self.clock
    }

    pub fn set_clock(&mut self, seconds: f32) {
        self.clock = Clock::at(seconds);
    }

    pub fn raining(&self) -> bool {
        self.weather.raining()
    }

    /// Starts or stops the rain now.
    pub fn set_raining(&mut self, raining: bool) {
        self.weather.set_raining(raining);
    }

    /// A brand new character, for tests and tools.
    pub fn add_player(&mut self, name: &str, appearance: Appearance) -> EntityId {
        self.join(name, appearance, Progress::new(appearance.class))
    }

    /// Removes a player and what they deployed. Their shots already in the air fly on.
    pub fn remove_player(&mut self, id: EntityId) -> bool {
        if self.pilots.remove(&id).is_none() {
            return false;
        }
        let events = &mut self.events;
        self.deployables.retain(|d| {
            if d.owner == id {
                events.push(Event::Undeployed { id: d.id });
            }
            d.owner != id
        });
        self.fighters.remove(&id);
        self.parties.remove(&id);
        self.dirty.remove(&id);
        self.changed.remove(&id);
        true
    }

    pub fn queue_input(&mut self, id: EntityId, input: MoveInput) {
        if let Some(pilot) = self.pilots.get_mut(&id)
            && pilot.inputs.len() < MAX_QUEUED_INPUTS
        {
            pilot.inputs.push_back(input);
        }
    }

    /// Everything that happened since the last call, in order.
    pub fn drain_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        self.clock.advance(TICK_DT);
        self.weather.step(TICK_DT);
        let ids: Vec<EntityId> = self.fighters.keys().copied().collect();
        let mut jobs = Vec::new();
        for id in ids {
            if self.pilots.contains_key(&id) {
                self.step_player(id, &mut jobs);
            } else {
                self.step_monster(id, &mut jobs);
            }
        }
        // Everyone's due effects are collected before any is applied, so two fighters
        // striking on the same tick both land.
        for job in jobs {
            self.apply(job);
        }
        self.step_projectiles();
        self.step_deployables();
        self.report_healing();
        self.step_drops();
        self.forget_old_damage();
        self.respawn_due();
        self.step_lingering();
        self.run_crypt();
        self.remove_corpses();
        self.spawn_monsters();
        self.run_champions();
    }

    fn step_player(&mut self, id: EntityId, jobs: &mut Vec<Job>) {
        let obstacles = charge_obstacles(&self.fighters, id);
        let World { map, fighters, pilots, events, .. } = self;
        let (Some(f), Some(pilot)) = (fighters.get_mut(&id), pilots.get_mut(&id)) else { return };

        if let Some(left) = f.dead_for.as_mut() {
            *left -= TICK_DT;
            // Acknowledge what arrives while dead so the client does not replay it after respawn.
            if let Some(last) = pilot.inputs.back() {
                pilot.last_input_seq = last.seq;
            }
            pilot.inputs.clear();
            f.moving = false;
            return;
        }
        if pilot.linger.is_some() {
            // Standing still, but slows, roots, pushes and the like still run out.
            f.recover(TICK_DT);
            carry_knock(f, map);
            f.moving = false;
            return;
        }
        f.recover(TICK_DT);
        pilot.potion_cooldown = (pilot.potion_cooldown - TICK_DT).max(0.0);

        pilot.input_credit = (pilot.input_credit + 1).min(MAX_INPUTS_PER_TICK);
        let mut applied = false;
        while pilot.input_credit > 0 {
            let Some(input) = pilot.inputs.pop_front() else { break };
            pilot.input_credit -= 1;
            applied = true;
            let aim_len = (input.aim_x * input.aim_x + input.aim_z * input.aim_z).sqrt();
            if aim_len.is_finite() && aim_len > 1e-4 && !f.statuses.has(StatusKind::Stun) && f.dash.is_none() {
                f.facing = input.aim_x.atan2(input.aim_z);
            }
            let speed = PLAYER_SPEED * f.speed_factor();
            let (x, z) = map.step(f.x, f.z, input.move_x, input.move_z, speed, TICK_DT);
            f.moving = x != f.x || z != f.z;
            f.x = x;
            f.z = z;
            inn::use_door(f);
            pilot.last_input_seq = input.seq;
            match start_action(f, id, &input, events) {
                Start::Started => {
                    f.buffered = None;
                    pilot.action_seq = input.seq;
                }
                // A held attack repeats by itself; only skills and the dodge are worth remembering.
                Start::Busy if input.action != Action::Attack => f.buffered = Some((input, ACTION_BUFFER_SECONDS)),
                _ => {}
            }
        }
        // A press made while busy starts as soon as the character is free, if that is soon.
        if let Some((input, left)) = f.buffered.take() {
            let left = left - TICK_DT;
            if left > 0.0 {
                match start_action(f, id, &input, events) {
                    Start::Started => pilot.action_seq = input.seq,
                    Start::Busy => f.buffered = Some((input, left)),
                    Start::Refused => {}
                }
            }
        }
        if applied {
            pilot.idle_ticks = 0;
        } else {
            pilot.idle_ticks += 1;
            if pilot.idle_ticks >= IDLE_TICKS_BEFORE_STOP {
                f.moving = false;
            }
        }
        advance_actions(f, id, map, &obstacles, jobs);
        inn::use_door(f);
    }

    pub fn info(&self, id: EntityId) -> Option<EntityInfo> {
        let mut info = self.fighters.get(&id)?.info(id);
        if let Some(pilot) = self.pilots.get(&id) {
            info.weapon = pilot.inventory.weapon;
            info.offhand = pilot.inventory.offhand;
        }
        Some(info)
    }

    pub fn infos(&self) -> Vec<EntityInfo> {
        self.fighters.keys().filter_map(|&id| self.info(id)).collect()
    }

    /// Every fighter, hidden or not.
    pub fn states(&self) -> Vec<EntityState> {
        self.fighters.iter().map(|(&id, f)| f.state(id)).collect()
    }

    /// What `viewer` may see: itself, and everyone within `VIEW_RADIUS` who is not hidden.
    pub fn states_for(&self, viewer: EntityId) -> Vec<EntityState> {
        let Some(me) = self.fighters.get(&viewer) else { return Vec::new() };
        self.fighters
            .iter()
            .filter(|(id, f)| {
                **id == viewer
                    || (!f.statuses.has(StatusKind::Stealth) && (f.x - me.x).hypot(f.z - me.z) <= VIEW_RADIUS)
            })
            .map(|(&id, f)| f.state(id))
            .collect()
    }

    /// What only a player is told about themself.
    pub fn self_state(&self, id: EntityId) -> Option<SelfState> {
        let (f, pilot) = (self.fighters.get(&id)?, self.pilots.get(&id)?);
        Some(SelfState {
            resource: f.resource,
            cooldowns: f.cooldowns,
            // The player's own lock and dash are the client's to predict.
            speed_factor: if f.alive() { f.statuses.speed_factor() } else { 0.0 },
            level: f.level,
            xp: pilot.xp,
            xp_next: xp_to_next(f.level),
            potion_cooldown: pilot.potion_cooldown,
            action_seq: pilot.action_seq,
        })
    }

    /// `Deployed` events for everything currently standing, for a client that just joined.
    pub fn deployed(&self) -> Vec<Event> {
        self.deployables.iter().map(|d| Event::Deployed { id: d.id, kind: d.kind, x: d.x, z: d.z }).collect()
    }

    /// The skill bar of a class: attack, three skills, dodge.
    pub fn kit_info(class: ClassId) -> Vec<SkillInfo> {
        let kit = kit(class);
        let unlocks = [1, SKILL_UNLOCK_LEVELS[0], SKILL_UNLOCK_LEVELS[1], SKILL_UNLOCK_LEVELS[2], 1];
        [&kit.attack, &kit.skills[0], &kit.skills[1], &kit.skills[2], &DODGE]
            .into_iter()
            .zip(unlocks)
            .map(|(s, unlock_level)| SkillInfo {
                name: s.name.to_string(),
                cost: s.cost,
                cooldown: s.cooldown,
                unlock_level,
                windup: s.windup,
                lock: s.lock,
                lock_move: s.lock_move,
                anim: s.anim,
                heavy: s.heavy,
                area: area(&s.effect),
                motion: motion(&s.effect),
                volley: volley(&s.effect),
            })
            .collect()
    }

    pub fn last_input_seq(&self, id: EntityId) -> Option<u32> {
        self.pilots.get(&id).map(|p| p.last_input_seq)
    }

    // --- Test and tooling support -------------------------------------------------------

    /// Puts a fighter somewhere, facing a direction.
    pub fn place(&mut self, id: EntityId, x: f32, z: f32, facing: f32) {
        if let Some(f) = self.fighters.get_mut(&id) {
            (f.x, f.z, f.facing) = (x, z, facing);
        }
    }

    /// Sets the level and nothing else: stats stay as they were. For tests.
    pub fn set_level(&mut self, id: EntityId, level: u32) {
        if let Some(f) = self.fighters.get_mut(&id) {
            f.level = level;
        }
    }

    /// Damage from `source` as if one of its attacks had landed. For tests.
    pub fn hit(&mut self, source: EntityId, target: EntityId, amount: f32) {
        self.damage(Some(source), None, target, amount);
    }

    /// Damage from nowhere, as if the world itself struck.
    pub fn strike(&mut self, id: EntityId, amount: f32) {
        self.damage(None, None, id, amount);
    }

    /// Poise left. For tests.
    pub fn poise(&self, id: EntityId) -> Option<f32> {
        self.fighters.get(&id).map(|f| f.poise.left)
    }

    /// Wears a fighter's poise down to `left`, as if just hit. For tests.
    pub fn set_poise(&mut self, id: EntityId, left: f32) {
        if let Some(f) = self.fighters.get_mut(&id) {
            f.poise.wear_to(left);
        }
    }

    /// Ends spawn protection now.
    pub fn end_protection(&mut self, id: EntityId) {
        if let Some(f) = self.fighters.get_mut(&id) {
            f.statuses.remove(StatusKind::Invulnerable);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::defs::{starter_offhand, starter_weapon};
    use crate::movement::{PLAYER_SPEED, TICK_DT};
    use fightworld_protocol::Body;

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
            level: 1,
            max_hp: 100,
            weapon: Some(starter_weapon(ClassId::Druid)),
            offhand: Some(starter_offhand(ClassId::Druid)),
        };
        assert_eq!(world.info(id), Some(expected));
        assert_eq!(world.infos().len(), 1);
        assert_eq!(state(&world, id).hp, 100);
    }
}
