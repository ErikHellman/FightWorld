use fightworld_protocol::{Action, ClassId, DeployableKind, EntityState, SelfState};

use crate::combat::defs::{Effect, SKILL_UNLOCK_LEVELS, TURRET_RANGE, kit};
use crate::combat::geometry::in_arc;
use crate::combat::status::StatusKind;
use crate::map::PLAYER_RADIUS;
use crate::world::MoveInput;

/// Centre-to-centre distance inside which party members push each other apart.
pub const ALLY_SPACING: f32 = 3.0;

/// What a scripted fighter knows when it decides: what a client would.
pub struct View<'a> {
    pub class: ClassId,
    pub me: &'a EntityState,
    pub you: &'a SelfState,
    /// Share of its health left, 0 to 1.
    pub health: f32,
    /// Whom it fights; `None` when nobody is in sight.
    pub foe: Option<&'a EntityState>,
    /// The other living members of its own side that it can see; empty in duels and hunts.
    pub allies: &'a [EntityState],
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
/// dodges or drinks, so classes are compared on their kits alone. In a party it also keeps clear of
/// its allies and holds back any attack that would hit one.
pub fn decide(view: &View) -> MoveInput {
    let idle = MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::None };
    let Some(foe) = view.foe else { return idle };
    let (dx, dz) = (foe.x - view.me.x, foe.z - view.me.z);
    let distance = dx.hypot(dz).max(1e-3);
    let (to_x, to_z) = (dx / distance, dz / distance);
    let want = preferred_range(view.class);
    let (mut move_x, mut move_z) = if distance > want + 1.0 {
        (to_x, to_z)
    } else if distance < want - 2.0 {
        (-to_x, -to_z)
    } else {
        (0.0, 0.0)
    };
    // Each ally inside the spacing pushes it directly away, the harder the closer it stands.
    let mut crowded = false;
    for ally in view.allies {
        let (ax, az) = (view.me.x - ally.x, view.me.z - ally.z);
        let apart = ax.hypot(az);
        if apart < ALLY_SPACING {
            // Standing exactly on top of one, it picks a direction (+X) rather than none.
            let (push_x, push_z) = if apart > 1e-3 { (ax / apart, az / apart) } else { (1.0, 0.0) };
            let weight = (ALLY_SPACING - apart) / ALLY_SPACING;
            move_x += push_x * weight;
            move_z += push_z * weight;
            crowded = true;
        }
    }
    let speed = move_x.hypot(move_z);
    if crowded && speed > 1.0 {
        (move_x, move_z) = (move_x / speed, move_z / speed);
    }

    let kit = kit(view.class);
    let chosen = (0..3).rev().find(|&i| {
        let skill = &kit.skills[i];
        view.you.level >= SKILL_UNLOCK_LEVELS[i]
            && view.you.cooldowns[i + 1] <= 0.0
            && view.you.resource >= skill.cost
            && fits(&skill.effect, distance, view.health)
            && spares_allies(&skill.effect, view.me, foe, (to_x, to_z), view.allies)
    });
    let action = match chosen {
        Some(i) => [Action::Skill1, Action::Skill2, Action::Skill3][i],
        None if view.you.cooldowns[0] <= 0.0
            && fits(&kit.attack.effect, distance, view.health)
            && spares_allies(&kit.attack.effect, view.me, foe, (to_x, to_z), view.allies) =>
        {
            Action::Attack
        }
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
        // A charge that stops at its foe lands from any range it reaches; another dash needs room.
        Effect::Dash { distance: reach, stops_at_foe: true, .. } => distance <= reach + 1.0,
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

/// Whether an effect cast at `foe` from `me`, aimed along `aim`, would leave every ally unhurt. It
/// measures as the world does: reach is centre to centre plus the ally's body, and an arc's angle
/// is taken from the aim. A shot that does not burst stops at the first thing it meets, which is
/// not tested here.
fn spares_allies(
    effect: &Effect,
    me: &EntityState,
    foe: &EntityState,
    aim: (f32, f32),
    allies: &[EntityState],
) -> bool {
    let near = |x: f32, z: f32, reach: f32| allies.iter().any(|a| (a.x - x).hypot(a.z - z) <= reach + PLAYER_RADIUS);
    match *effect {
        Effect::Nova { radius, .. } => !near(me.x, me.z, radius),
        Effect::Arc { range, half_angle, .. } => {
            let facing = aim.0.atan2(aim.1);
            !allies.iter().any(|a| in_arc(me.x, me.z, facing, range, half_angle, a.x, a.z, PLAYER_RADIUS))
        }
        Effect::Shots { shot, .. } => shot.explode.is_none_or(|burst| !near(foe.x, foe.z, burst)),
        // A dash ends in its effect where the foe stands, aimed the same way.
        Effect::Dash { then: Some(landing), .. } => spares_allies(landing, foe, foe, aim, allies),
        Effect::Dash { then: None, .. }
        | Effect::Teleport { .. }
        | Effect::SelfStatus { .. }
        | Effect::Deploy { .. } => true,
    }
}
