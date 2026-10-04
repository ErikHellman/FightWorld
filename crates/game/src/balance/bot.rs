use fightworld_protocol::{Action, ClassId, DeployableKind, EntityState, SelfState};

use crate::combat::defs::{Effect, SKILL_UNLOCK_LEVELS, TURRET_RANGE, kit};
use crate::combat::status::StatusKind;
use crate::world::MoveInput;

/// What a scripted fighter knows when it decides: what a client would.
pub struct View<'a> {
    pub class: ClassId,
    pub me: &'a EntityState,
    pub you: &'a SelfState,
    /// Share of its health left, 0 to 1.
    pub health: f32,
    /// Whom it fights; `None` when nobody is in sight.
    pub foe: Option<&'a EntityState>,
}

/// Centre-to-centre distance a class likes to fight from.
pub fn preferred_range(class: ClassId) -> f32 {
    match class {
        ClassId::Knight | ClassId::Barbarian | ClassId::Rogue => 1.5,
        ClassId::Engineer => 6.0,
        ClassId::Ranger | ClassId::Mage | ClassId::Druid => 12.0,
    }
}

/// One tick of a simple, fair player: close to (or back off to) its preferred range, face the foe,
/// and use the last-unlocked ready skill that fits the moment, else the basic attack. It never
/// dodges or drinks, so classes are compared on their kits alone.
pub fn decide(view: &View) -> MoveInput {
    let idle = MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::None };
    let Some(foe) = view.foe else { return idle };
    let (dx, dz) = (foe.x - view.me.x, foe.z - view.me.z);
    let distance = dx.hypot(dz).max(1e-3);
    let (to_x, to_z) = (dx / distance, dz / distance);
    let want = preferred_range(view.class);
    let (move_x, move_z) = if distance > want + 1.0 {
        (to_x, to_z)
    } else if distance < want - 2.0 {
        (-to_x, -to_z)
    } else {
        (0.0, 0.0)
    };

    let kit = kit(view.class);
    let chosen = (0..3).rev().find(|&i| {
        let skill = &kit.skills[i];
        view.you.level >= SKILL_UNLOCK_LEVELS[i]
            && view.you.cooldowns[i + 1] <= 0.0
            && view.you.resource >= skill.cost
            && fits(&skill.effect, distance, view.health)
    });
    let action = match chosen {
        Some(i) => [Action::Skill1, Action::Skill2, Action::Skill3][i],
        None if view.you.cooldowns[0] <= 0.0 && fits(&kit.attack.effect, distance, view.health) => Action::Attack,
        None => Action::None,
    };
    // A blink is an escape: it goes away from the foe.
    let away = chosen.is_some_and(|i| matches!(kit.skills[i].effect, Effect::Teleport { .. }));
    let (aim_x, aim_z) = if away { (-to_x, -to_z) } else { (to_x, to_z) };
    MoveInput { seq: 0, move_x, move_z, aim_x, aim_z, action }
}

/// Whether an effect is worth using with the foe `distance` away and `health` left.
fn fits(effect: &Effect, distance: f32, health: f32) -> bool {
    match *effect {
        Effect::Arc { range, .. } => distance <= range,
        Effect::Nova { radius, .. } => distance <= radius,
        Effect::Shots { shot, .. } => distance <= shot.range * 0.9,
        Effect::Dash { distance: reach, .. } => (3.0..=reach + 1.0).contains(&distance),
        Effect::Teleport { .. } => distance < 4.0,
        Effect::SelfStatus { kind, .. } => match kind {
            StatusKind::Block => distance < 4.0 && health < 0.9,
            StatusKind::Enrage => distance < 5.0,
            StatusKind::Stealth => health < 0.5,
            StatusKind::Regen(_) => health < 0.7,
            _ => false,
        },
        Effect::Deploy { kind: DeployableKind::Turret } => distance <= TURRET_RANGE,
        Effect::Deploy { kind: DeployableKind::Trap } => distance < 4.0,
    }
}
