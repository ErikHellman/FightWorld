//! What a scripted fighter sees coming: the moves fighters have begun, as their `Action` events
//! told it, until they land.

use fightworld_protocol::{Area, EntityId, EntityState, Event, FLAG_DEAD, FLAG_STAGGERED, FLAG_STUNNED, SkillRef};

use crate::combat::defs::{DODGE, Effect, SkillDef, kit};
use crate::combat::geometry::in_arc;
use crate::creeks::dist_to_segment;
use crate::monsters::defs::monster;
use crate::movement::TICK_DT;

/// Seconds a scripted fighter takes to react to a move it sees begin: about a quick player's.
pub const REACTION: f32 = 0.25;
/// A shot is aimed at whatever lies within this many radians of its direction.
pub const AIM_CONE: f32 = 0.5;

/// The definition of the move `skill` names; `None` for a slot no kit has.
pub fn move_def(skill: SkillRef) -> Option<&'static SkillDef> {
    match skill {
        SkillRef::Class { class, slot } => {
            let kit = kit(class);
            match slot {
                0 => Some(&kit.attack),
                1..=3 => Some(&kit.skills[slot as usize - 1]),
                4 => Some(&DODGE),
                _ => None,
            }
        }
        SkillRef::Monster { kind, special } => {
            let def = monster(kind);
            if special { def.special.as_ref().map(|s| &s.skill) } else { Some(&def.attack) }
        }
    }
}

/// A move under way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Windup {
    /// Who makes it.
    pub by: EntityId,
    pub skill: SkillRef,
    /// Where it goes off from: its maker, or for a charge where the charge began.
    pub x: f32,
    pub z: f32,
    /// The way it goes, fixed when it began.
    pub dir_x: f32,
    pub dir_z: f32,
    /// The ground it covers, measured from (x, z); `None` for shots and the rest.
    pub area: Option<Area>,
    /// How far a charge's landing blow reaches from where the charge ends; 0 for other moves.
    pub landing: f32,
    pub heavy: bool,
    /// Fires projectiles.
    pub shoots: bool,
    /// Seconds since it began.
    pub age: f32,
    /// Seconds from its start until it lands.
    pub lands: f32,
}

impl Windup {
    /// Whether it would catch a body of `radius` standing at (x, z).
    pub fn covers(&self, x: f32, z: f32, radius: f32) -> bool {
        match self.area {
            Some(Area::Arc { range, half_angle }) => {
                in_arc(self.x, self.z, self.dir_x.atan2(self.dir_z), range, half_angle, x, z, radius)
            }
            Some(Area::Circle { radius: reach }) => (x - self.x).hypot(z - self.z) <= reach + radius,
            Some(Area::Line { length, width }) => {
                let (end_x, end_z) = (self.x + self.dir_x * length, self.z + self.dir_z * length);
                dist_to_segment(x, z, self.x, self.z, end_x, end_z) <= (width / 2.0).max(self.landing) + radius
            }
            None => false,
        }
    }

    /// The way to roll clear of it from (x, z): aside from a charge, to the side already taken;
    /// straight away from anything else's maker.
    pub fn escape(&self, x: f32, z: f32) -> (f32, f32) {
        let (dx, dz) = (x - self.x, z - self.z);
        // (dir_z, -dir_x) points to one side of the line, its opposite to the other.
        let aside = |sign: f32| (self.dir_z * sign, -self.dir_x * sign);
        if matches!(self.area, Some(Area::Line { .. })) {
            return aside(if dx * self.dir_z - dz * self.dir_x >= 0.0 { 1.0 } else { -1.0 });
        }
        let distance = dx.hypot(dz);
        if distance > 1e-3 { (dx / distance, dz / distance) } else { aside(1.0) }
    }

    /// Whether it goes toward (x, z): within `AIM_CONE` of its direction.
    pub fn aims_at(&self, x: f32, z: f32) -> bool {
        let (dx, dz) = (x - self.x, z - self.z);
        let distance = dx.hypot(dz);
        distance > 1e-3 && (self.dir_x * dx + self.dir_z * dz) / distance >= AIM_CONE.cos()
    }
}

/// How far an effect's blow reaches from where it goes off.
fn reach(effect: &Effect) -> f32 {
    match *effect {
        Effect::Arc { range, .. } => range,
        Effect::Nova { radius, .. } => radius,
        _ => 0.0,
    }
}

/// The moves under way, kept from tick to tick.
#[derive(Debug, Default)]
pub struct Windups {
    list: Vec<Windup>,
}

impl Windups {
    /// After a tick: ages what it knew, adds the moves `events` say began, follows each maker to
    /// where `states` put it, and forgets moves that have landed or whose makers are gone, dead,
    /// stunned or staggered (either of which cancels a wind-up).
    pub fn hear(&mut self, events: &[Event], states: &[EntityState]) {
        for w in &mut self.list {
            w.age += TICK_DT;
        }
        for event in events {
            let Event::Action { id, skill, windup, area, dir_x, dir_z, .. } = *event else { continue };
            // A fighter makes one move at a time: a new one means the last is over.
            self.list.retain(|w| w.by != id);
            let (Some(def), Some(at)) = (move_def(skill), states.iter().find(|s| s.id == id)) else { continue };
            let (lands, landing) = match def.effect {
                Effect::Dash { duration, then, .. } => (windup + duration, then.map_or(0.0, reach)),
                _ => (windup, 0.0),
            };
            self.list.push(Windup {
                by: id,
                skill,
                x: at.x,
                z: at.z,
                dir_x,
                dir_z,
                area,
                landing,
                heavy: def.heavy,
                shoots: matches!(def.effect, Effect::Shots { .. }),
                age: 0.0,
                lands,
            });
        }
        self.list.retain_mut(|w| {
            let Some(at) = states.iter().find(|s| s.id == w.by) else { return false };
            if at.flags & (FLAG_DEAD | FLAG_STUNNED | FLAG_STAGGERED) != 0 {
                return false;
            }
            // A swing or burst goes off where its maker stands; a charge starts where it began.
            if !matches!(w.area, Some(Area::Line { .. })) {
                (w.x, w.z) = (at.x, at.z);
            }
            w.age < w.lands
        });
    }

    pub fn all(&self) -> &[Windup] {
        &self.list
    }
}
