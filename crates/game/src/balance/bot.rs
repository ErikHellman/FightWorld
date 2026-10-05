use fightworld_protocol::{Action, ClassId, DeployableKind, EntityState, FLAG_BLOCKING, FLAG_ROOTED, SelfState};

use super::threats::{REACTION, Windup};
use crate::combat::defs::{
    BLOCK_FRONT_HALF_ANGLE, ClassKit, DODGE, Effect, SKILL_UNLOCK_LEVELS, SLOT_DODGE, TURRET_RANGE, kit,
};
use crate::combat::geometry::in_arc;
use crate::combat::status::StatusKind;
use crate::map::PLAYER_RADIUS;
use crate::world::MoveInput;

/// Centre-to-centre distance inside which party members push each other apart.
pub const ALLY_SPACING: f32 = 3.0;

const SKILLS: [Action; 3] = [Action::Skill1, Action::Skill2, Action::Skill3];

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
    /// Moves its foes have begun and that have yet to land.
    pub threats: &'a [Windup],
    /// Whether it rolls out of telegraphed heavy moves.
    pub dodges: bool,
}

/// Centre-to-centre distance a class likes to fight from.
pub fn preferred_range(class: ClassId) -> f32 {
    match class {
        ClassId::Knight | ClassId::Barbarian | ClassId::Rogue => 1.5,
        ClassId::Engineer => 6.0,
        ClassId::Ranger | ClassId::Mage | ClassId::Druid => 12.0,
    }
}

/// One tick of a fair, attentive player: close to (or back off to) its preferred range, face the
/// foe, and use the last-unlocked ready skill that fits the moment, else the basic attack. A heavy
/// move it has seen coming for `REACTION` seconds and that would catch it, it rolls clear of when
/// its roll is ready; a shot being wound up at it, it turns its Block to; it shoots nothing into a
/// raised shield's front, and tries no dash or blink while rooted. It never drinks. In a party it
/// also keeps clear of its allies and holds back any attack that would hit one.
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
    let rooted = view.me.flags & FLAG_ROOTED != 0;
    // A telegraphed heavy move about to catch it: roll clear, if the roll is ready and its own last
    // move no longer holds it (a roll pressed then would only wait, and steer it aside meanwhile).
    if view.dodges
        && !rooted
        && !held(kit, view.you)
        && view.you.cooldowns[SLOT_DODGE] <= 0.0
        && view.you.resource >= DODGE.cost
        && let Some(threat) = view.threats.iter().find(|t| dodgeable(t, view.me))
    {
        let (escape_x, escape_z) = threat.escape(view.me.x, view.me.z);
        return MoveInput {
            seq: 0,
            move_x: escape_x,
            move_z: escape_z,
            aim_x: to_x,
            aim_z: to_z,
            action: Action::Dodge,
        };
    }
    let ready = |i: usize| {
        view.you.level >= SKILL_UNLOCK_LEVELS[i]
            && view.you.cooldowns[i + 1] <= 0.0
            && view.you.resource >= kit.skills[i].cost
    };
    // A shot being wound up at it: a fighter with a Block turns it to the shooter.
    let block = (0..3).find(|&i| matches!(kit.skills[i].effect, Effect::SelfStatus { kind: StatusKind::Block, .. }));
    if let Some(i) = block.filter(|&i| ready(i))
        && let Some(shooter) =
            view.threats.iter().find(|t| t.shoots && t.age >= REACTION && t.aims_at(view.me.x, view.me.z))
    {
        let (sx, sz) = (shooter.x - view.me.x, shooter.z - view.me.z);
        let d = sx.hypot(sz).max(1e-3);
        return MoveInput { seq: 0, move_x, move_z, aim_x: sx / d, aim_z: sz / d, action: SKILLS[i] };
    }
    // Shots into a raised shield's front are wasted, and a rooted fighter cannot dash or blink.
    let shielded = foe.flags & FLAG_BLOCKING != 0 && in_front_of(foe, view.me);
    let usable = |effect: &Effect| match effect {
        Effect::Shots { .. } => !shielded,
        Effect::Dash { .. } | Effect::Teleport { .. } => !rooted,
        _ => true,
    };
    let chosen = (0..3).rev().find(|&i| {
        let skill = &kit.skills[i];
        ready(i)
            && usable(&skill.effect)
            && fits(&skill.effect, distance, view.health)
            && spares_allies(&skill.effect, view.me, foe, (to_x, to_z), view.allies)
    });
    let action = match chosen {
        Some(i) => SKILLS[i],
        None if view.you.cooldowns[0] <= 0.0
            && usable(&kit.attack.effect)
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

/// Whether `threat` is a telegraphed heavy move, seen long enough to react to, that would catch `me`.
fn dodgeable(threat: &Windup, me: &EntityState) -> bool {
    threat.heavy && threat.area.is_some() && threat.age >= REACTION && threat.covers(me.x, me.z, PLAYER_RADIUS)
}

/// Whether its own last move still holds it: a slot whose cooldown began less than its move's lock ago.
fn held(kit: &ClassKit, you: &SelfState) -> bool {
    let moves = [&kit.attack, &kit.skills[0], &kit.skills[1], &kit.skills[2], &DODGE];
    moves.iter().zip(you.cooldowns).any(|(def, left)| left > 0.0 && def.cooldown - left < def.lock)
}

/// Whether `me` stands inside the front a block covers, as `foe` faces.
fn in_front_of(foe: &EntityState, me: &EntityState) -> bool {
    let (dx, dz) = (me.x - foe.x, me.z - foe.z);
    let distance = dx.hypot(dz);
    distance < 1e-3 || (foe.facing.sin() * dx + foe.facing.cos() * dz) / distance >= BLOCK_FRONT_HALF_ANGLE.cos()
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
