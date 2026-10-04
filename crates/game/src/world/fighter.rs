//! One fighter: the state players and monsters share, and how their actions start and run.

use std::collections::BTreeMap;

use fightworld_protocol::{
    Action, Body, EntityId, EntityInfo, EntityState, Event, FLAG_BLOCKING, FLAG_DEAD, FLAG_ENRAGED, FLAG_PROTECTED,
    FLAG_REGEN, FLAG_ROOTED, FLAG_SLOWED, FLAG_STAGGERED, FLAG_STEALTH, FLAG_STUNNED, HIT_KNOCKBACK, HIT_STAGGER,
    SkillRef,
};

use super::MoveInput;
use crate::combat::defs::{
    BLOCK_FACTOR, BLOCK_KNOCKBACK_FACTOR, DODGE, ENRAGE_FACTOR, Effect, KNOCKBACK_SECONDS, MAX_RESOURCE,
    RESOURCE_REGEN, SKILL_UNLOCK_LEVELS, SLOT_DODGE, SkillDef, area, kit,
};
use crate::combat::geometry::first_contact;
use crate::combat::poise::Poise;
use crate::combat::status::{StatusKind, Statuses};
use crate::map::WorldMap;
use crate::movement::{TICK_DT, sanitize_dir};
use crate::tavern::{in_room, passage};

/// The move a hit comes from, carried from the press to wherever its damage lands.
#[derive(Clone, Copy)]
pub(super) struct Blow {
    pub skill: SkillRef,
    pub heavy: bool,
    /// Poise each hit takes.
    pub poise: f32,
    /// Metres each hit pushes.
    pub knockback: f32,
}

/// A blow landing, and the point it came from, for pushing its target away.
#[derive(Clone, Copy)]
pub(super) struct Hit {
    pub blow: Blow,
    pub from_x: f32,
    pub from_z: f32,
    /// The way to push a target standing right on that point.
    pub dir_x: f32,
    pub dir_z: f32,
}

impl Hit {
    pub fn new(blow: Blow, from_x: f32, from_z: f32, dir_x: f32, dir_z: f32) -> Self {
        Self { blow, from_x, from_z, dir_x, dir_z }
    }

    /// The direction straight away from where the hit came from.
    fn away(&self, x: f32, z: f32) -> (f32, f32) {
        let (dx, dz) = (x - self.from_x, z - self.from_z);
        let distance = dx.hypot(dz);
        if distance > 1e-3 { (dx / distance, dz / distance) } else { (self.dir_x, self.dir_z) }
    }
}

/// Being pushed back by a hit.
pub(super) struct Knock {
    pub dir_x: f32,
    pub dir_z: f32,
    pub speed: f32,
    pub left: f32,
}

/// Forced movement in progress.
pub(super) struct Dash {
    pub dir_x: f32,
    pub dir_z: f32,
    pub speed: f32,
    pub left: f32,
    /// Ends at the first fighter in the way.
    pub stops_at_foe: bool,
    pub then: Option<&'static Effect>,
    pub blow: Blow,
}

/// An action whose wind-up is still running.
pub(super) struct Pending {
    pub left: f32,
    pub effect: &'static Effect,
    pub blow: Blow,
}

/// Anything that fights: a player or a monster.
pub(super) struct Fighter {
    pub name: String,
    pub body: Body,
    pub level: u32,
    pub max_hp: f32,
    /// How wide the body is, for walking into things and for being hit.
    pub radius: f32,
    /// Multiplier on the damage its actions deal.
    pub power: f32,
    /// Resource regained per second.
    pub regen: f32,
    /// Health regenerated and not yet reported.
    pub healed: f32,
    /// Seconds since that tally began.
    pub heal_clock: f32,
    pub x: f32,
    pub z: f32,
    pub facing: f32,
    pub moving: bool,
    pub hp: f32,
    pub resource: f32,
    /// Seconds until each slot is ready: attack, skill 1-3, dodge.
    pub cooldowns: [f32; 5],
    /// Seconds until another action may start.
    pub lock: f32,
    /// Movement multiplier while locked.
    pub lock_move: f32,
    /// Direction the current action goes in.
    pub action_facing: f32,
    pub statuses: Statuses,
    pub poise: Poise,
    pub dash: Option<Dash>,
    /// A push in progress; it does not stop the fighter doing anything else.
    pub knock: Option<Knock>,
    /// Whether hits push it back; bosses stand their ground.
    pub pushable: bool,
    pub pending: Option<Pending>,
    /// A skill or dodge pressed while busy, and the seconds it stays remembered.
    pub buffered: Option<(MoveInput, f32)>,
    /// Seconds until a dead player respawns or a dead monster is taken away; `None` while alive.
    pub dead_for: Option<f32>,
}

impl Fighter {
    pub fn new(name: String, body: Body, level: u32, max_hp: f32, radius: f32, poise: Poise) -> Self {
        Self {
            name,
            body,
            level,
            max_hp,
            radius,
            power: 1.0,
            regen: RESOURCE_REGEN,
            healed: 0.0,
            heal_clock: 0.0,
            x: 0.0,
            z: 0.0,
            facing: 0.0,
            moving: false,
            hp: max_hp,
            resource: MAX_RESOURCE,
            cooldowns: [0.0; 5],
            lock: 0.0,
            lock_move: 1.0,
            action_facing: 0.0,
            statuses: Statuses::default(),
            poise,
            dash: None,
            knock: None,
            pushable: true,
            pending: None,
            buffered: None,
            dead_for: None,
        }
    }

    pub fn alive(&self) -> bool {
        self.dead_for.is_none()
    }

    /// Can be damaged or afflicted; nobody can be in the tavern.
    pub fn targetable(&self) -> bool {
        self.alive() && !self.statuses.has(StatusKind::Invulnerable) && !in_room(self.x, self.z)
    }

    pub fn speed_factor(&self) -> f32 {
        if !self.alive() || self.dash.is_some() {
            return 0.0;
        }
        self.statuses.speed_factor() * if self.lock > 0.0 { self.lock_move } else { 1.0 }
    }

    /// Time passing: cooldowns, the action lock, statuses (and the healing they give) and resource.
    pub fn recover(&mut self, dt: f32) {
        for cooldown in &mut self.cooldowns {
            *cooldown = (*cooldown - dt).max(0.0);
        }
        self.lock = (self.lock - dt).max(0.0);
        self.poise.tick(dt);
        let before = self.hp;
        self.hp = (self.hp + self.statuses.tick(dt)).min(self.max_hp);
        self.healed += self.hp - before;
        self.resource = (self.resource + self.regen * dt).min(MAX_RESOURCE);
    }

    /// Loses the swing being wound up, the leap in progress and any remembered press.
    pub fn interrupt(&mut self) {
        self.pending = None;
        self.dash = None;
        self.buffered = None;
    }

    /// The poise a landing blow takes and the push it gives. Returns the `HIT_*` bits for what happened.
    pub fn batter(&mut self, hit: &Hit, blocked: bool) -> u8 {
        let mut flags = 0;
        let poise = if blocked { hit.blow.poise * BLOCK_FACTOR } else { hit.blow.poise };
        if self.poise.take(poise) {
            self.statuses.add(StatusKind::Stagger, self.poise.stagger_seconds);
            self.interrupt();
            flags |= HIT_STAGGER;
        }
        let distance = if blocked { hit.blow.knockback * BLOCK_KNOCKBACK_FACTOR } else { hit.blow.knockback };
        if distance > 0.0 && self.pushable {
            let (dir_x, dir_z) = hit.away(self.x, self.z);
            self.knock = Some(Knock { dir_x, dir_z, speed: distance / KNOCKBACK_SECONDS, left: KNOCKBACK_SECONDS });
            flags |= HIT_KNOCKBACK;
        }
        flags
    }

    /// Falls dead for `secs` seconds.
    pub fn die(&mut self, secs: f32) {
        self.dead_for = Some(secs);
        self.statuses.clear();
        self.interrupt();
        self.knock = None;
        self.moving = false;
        // Regeneration not yet reported dies with them; clients get no heal for a corpse.
        self.healed = 0.0;
        self.heal_clock = 0.0;
    }

    fn flags(&self) -> u16 {
        let s = &self.statuses;
        let mut flags = 0;
        for (on, flag) in [
            (!self.alive(), FLAG_DEAD),
            (s.has(StatusKind::Stun), FLAG_STUNNED),
            (s.has(StatusKind::Stagger), FLAG_STAGGERED),
            (s.has(StatusKind::Invulnerable), FLAG_PROTECTED),
            (s.has(StatusKind::Block), FLAG_BLOCKING),
            (s.has(StatusKind::Enrage), FLAG_ENRAGED),
            (s.has(StatusKind::Root), FLAG_ROOTED),
            (s.has(StatusKind::Slow(0.0)), FLAG_SLOWED),
            (s.has(StatusKind::Stealth), FLAG_STEALTH),
            (s.has(StatusKind::Regen(0.0)), FLAG_REGEN),
        ] {
            if on {
                flags |= flag;
            }
        }
        flags
    }

    pub fn state(&self, id: EntityId) -> EntityState {
        EntityState {
            id,
            x: self.x,
            z: self.z,
            facing: self.facing,
            moving: self.moving,
            hp: self.hp.ceil().clamp(0.0, self.max_hp.round()) as u16,
            flags: self.flags(),
        }
    }

    pub fn info(&self, id: EntityId) -> EntityInfo {
        EntityInfo {
            id,
            name: self.name.clone(),
            body: self.body,
            level: self.level,
            max_hp: self.max_hp.round() as u16,
            weapon: None,
            offhand: None,
        }
    }
}

#[derive(PartialEq)]
pub(super) enum Start {
    Started,
    /// Another action is still running; the press may be worth remembering.
    Busy,
    Refused,
}

/// Starts `def` (the move `skill`) in cooldown slot `slot`, going along `facing`. Refusals are silent and cost nothing.
pub(super) fn begin(
    f: &mut Fighter,
    id: EntityId,
    slot: usize,
    def: &'static SkillDef,
    skill: SkillRef,
    facing: f32,
    events: &mut Vec<Event>,
) -> Start {
    if f.statuses.has(StatusKind::Stun) || f.statuses.has(StatusKind::Stagger) {
        return Start::Refused;
    }
    // A rooted fighter cannot roll, leap or blink, so it is not charged for trying.
    let moves = matches!(def.effect, Effect::Dash { .. } | Effect::Teleport { .. });
    if (moves && f.statuses.has(StatusKind::Root)) || f.cooldowns[slot] > 0.0 || f.resource < def.cost {
        return Start::Refused;
    }
    if f.lock > 0.0 || f.dash.is_some() || f.pending.is_some() {
        return Start::Busy;
    }
    f.resource -= def.cost;
    f.cooldowns[slot] = def.cooldown;
    f.lock = def.lock;
    f.lock_move = def.lock_move;
    // Acting gives away a hidden fighter, and attacking gives up spawn protection.
    f.statuses.remove(StatusKind::Stealth);
    if slot != SLOT_DODGE {
        f.statuses.remove(StatusKind::Invulnerable);
    }
    f.action_facing = facing;
    let blow = Blow { skill, heavy: def.heavy, poise: def.poise, knockback: def.knockback };
    f.pending = Some(Pending { left: def.windup, effect: &def.effect, blow });
    events.push(Event::Action {
        id,
        anim: def.anim,
        skill,
        windup: def.windup,
        lock: def.lock,
        area: area(&def.effect),
        dir_x: facing.sin(),
        dir_z: facing.cos(),
    });
    Start::Started
}

/// A player's button press: the class skill in that slot where they aim, or a dodge where they head.
pub(super) fn start_action(f: &mut Fighter, id: EntityId, input: &MoveInput, events: &mut Vec<Event>) -> Start {
    // Nobody fights in the tavern.
    if in_room(f.x, f.z) {
        return Start::Refused;
    }
    let slot = match input.action {
        Action::None => return Start::Refused,
        Action::Attack => 0,
        Action::Skill1 => 1,
        Action::Skill2 => 2,
        Action::Skill3 => 3,
        Action::Dodge => SLOT_DODGE,
    };
    let Body::Player { appearance } = f.body else { return Start::Refused };
    let kit = kit(appearance.class);
    let def: &'static SkillDef = match slot {
        0 => &kit.attack,
        SLOT_DODGE => &DODGE,
        _ if f.level < SKILL_UNLOCK_LEVELS[slot - 1] => return Start::Refused,
        _ => &kit.skills[slot - 1],
    };
    let (mx, mz) = sanitize_dir(input.move_x, input.move_z);
    let facing = if slot == SLOT_DODGE && (mx != 0.0 || mz != 0.0) { mx.atan2(mz) } else { f.facing };
    let skill = SkillRef::Class { class: appearance.class, slot: slot as u8 };
    begin(f, id, slot, def, skill, facing, events)
}

/// An effect that has come due, applied once no fighter is borrowed.
pub(super) struct Job {
    pub owner: EntityId,
    pub effect: &'static Effect,
    pub x: f32,
    pub z: f32,
    pub facing: f32,
    pub mult: f32,
    pub blow: Blow,
}

pub(super) fn job(f: &Fighter, id: EntityId, effect: &'static Effect, blow: Blow) -> Job {
    let enrage = if f.statuses.has(StatusKind::Enrage) { ENRAGE_FACTOR } else { 1.0 };
    Job { owner: id, effect, x: f.x, z: f.z, facing: f.action_facing, mult: f.power * enrage, blow }
}

/// Carries a push one tick, through the same collision as walking. A push never takes anyone into
/// a doorway: the step that would ends it.
pub(super) fn carry_knock(f: &mut Fighter, map: &WorldMap) {
    let Some(knock) = f.knock.as_mut() else { return };
    let (x, z) = map.step_with(f.x, f.z, knock.dir_x, knock.dir_z, knock.speed, TICK_DT, f.radius);
    knock.left -= TICK_DT;
    let done = knock.left <= 1e-4;
    if passage(x, z).is_some() {
        f.knock = None;
        return;
    }
    (f.x, f.z) = (x, z);
    if done {
        f.knock = None;
    }
}

/// What a charging fighter could run into: everyone else it could hit, as (x, z, radius), where
/// they stand now. Empty unless `id` is on a dash that stops at a foe.
pub(super) fn charge_obstacles(fighters: &BTreeMap<EntityId, Fighter>, id: EntityId) -> Vec<(f32, f32, f32)> {
    let charging = fighters.get(&id).and_then(|f| f.dash.as_ref()).is_some_and(|d| d.stops_at_foe);
    if !charging {
        return Vec::new();
    }
    fighters.iter().filter(|(other, f)| **other != id && f.targetable()).map(|(_, f)| (f.x, f.z, f.radius)).collect()
}

/// Carries a push and a dash along and lets a finished wind-up go off. A charge ends at the first of
/// `obstacles` in its way.
pub(super) fn advance_actions(
    f: &mut Fighter,
    id: EntityId,
    map: &WorldMap,
    obstacles: &[(f32, f32, f32)],
    jobs: &mut Vec<Job>,
) {
    carry_knock(f, map);
    if let Some(dash) = f.dash.as_mut() {
        let contact = if dash.stops_at_foe {
            // Only a foe the charge's blow can reach stops it.
            let cone = match dash.then {
                Some(Effect::Arc { half_angle, .. }) => *half_angle,
                _ => std::f32::consts::PI,
            };
            first_contact(f.x, f.z, dash.dir_x, dash.dir_z, dash.speed * TICK_DT, f.radius, cone, obstacles)
        } else {
            None
        };
        // A full step keeps the dash's own arithmetic, which the client mirrors.
        let speed = contact.map_or(dash.speed, |s| s / TICK_DT);
        let (x, z) = map.step_with(f.x, f.z, dash.dir_x, dash.dir_z, speed, TICK_DT, f.radius);
        f.x = x;
        f.z = z;
        dash.left -= TICK_DT;
        if contact.is_some() || dash.left <= 1e-4 {
            let (then, blow) = (dash.then, dash.blow);
            f.dash = None;
            if let Some(effect) = then {
                jobs.push(job(f, id, effect, blow));
            }
        }
    }
    if let Some(pending) = f.pending.as_mut() {
        pending.left -= TICK_DT;
        if pending.left <= 1e-4 {
            let (effect, blow) = (pending.effect, pending.blow);
            f.pending = None;
            jobs.push(job(f, id, effect, blow));
        }
    }
}
