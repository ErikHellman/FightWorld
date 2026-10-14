use fightworld_protocol::{Anim, Area, ClassId, DeployableKind, Motion, ProjectileKind, Volley};

use super::status::StatusKind;

pub const MAX_RESOURCE: f32 = 100.0;
/// Resource regained per second.
pub const RESOURCE_REGEN: f32 = 8.0;
/// Level at which each of the three skills unlocks.
pub const SKILL_UNLOCK_LEVELS: [u32; 3] = [1, 3, 6];
/// Index of the dodge in cooldown arrays: attack is 0, skills are 1-3.
pub const SLOT_DODGE: usize = 4;
/// Share of damage that gets through a block.
pub const BLOCK_FACTOR: f32 = 0.3;
/// Share of a push that gets through a block.
pub const BLOCK_KNOCKBACK_FACTOR: f32 = 0.5;
/// Seconds a push takes, whatever its length.
pub const KNOCKBACK_SECONDS: f32 = 0.15;
/// A block covers this far either side of the blocker's facing: projectiles arriving within it are stopped.
pub const BLOCK_FRONT_HALF_ANGLE: f32 = std::f32::consts::FRAC_PI_3;
pub const ENRAGE_FACTOR: f32 = 1.4;

pub const TURRET_RANGE: f32 = 14.0;
pub const TURRET_INTERVAL: f32 = 1.0;
pub const TURRET_SECONDS: f32 = 12.0;
pub const TRAP_SECONDS: f32 = 20.0;
pub const TRAP_RADIUS: f32 = 1.6;
pub const TRAP_DAMAGE: f32 = 8.0;
pub const TRAP_ROOT: f32 = 2.5;

/// Width of the strip a dash covers, for clients drawing it.
pub const DASH_AREA_WIDTH: f32 = 1.5;

/// The ground an effect covers, for clients to show; `None` for shots, statuses, blinks and deploys.
pub fn area(effect: &Effect) -> Option<Area> {
    match *effect {
        Effect::Arc { range, half_angle, .. } => Some(Area::Arc { range, half_angle }),
        Effect::Nova { radius, .. } => Some(Area::Circle { radius }),
        Effect::Dash { distance, .. } => Some(Area::Line { length: distance, width: DASH_AREA_WIDTH }),
        Effect::Shots { .. } | Effect::Teleport { .. } | Effect::SelfStatus { .. } | Effect::Deploy { .. } => None,
    }
}

/// How the move carries its maker, for clients to predict; `None` for moves that stay put.
pub fn motion(effect: &Effect) -> Option<Motion> {
    match *effect {
        Effect::Dash { distance, duration, .. } => Some(Motion::Dash { distance, duration }),
        Effect::Teleport { distance } => Some(Motion::Teleport { distance }),
        _ => None,
    }
}

/// What the move fires, for clients to draw before the server's shots arrive.
pub fn volley(effect: &Effect) -> Option<Volley> {
    match *effect {
        Effect::Shots { count, spread, shot } => {
            Some(Volley { kind: shot.kind, count, spread, speed: shot.speed, range: shot.range })
        }
        _ => None,
    }
}

/// One projectile.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shot {
    pub kind: ProjectileKind,
    pub speed: f32,
    pub range: f32,
    pub radius: f32,
    pub damage: f32,
    /// Keeps flying after a hit.
    pub pierce: bool,
    /// Explodes with this radius on impact or at the end of its range.
    pub explode: Option<f32>,
    /// Seconds a hit target is rooted; 0 for none.
    pub root: f32,
}

/// What an action does once its wind-up is over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effect {
    /// Damages everyone in a cone in front; `stun` seconds, 0 for none.
    Arc {
        range: f32,
        half_angle: f32,
        damage: f32,
        stun: f32,
    },
    /// Damages everyone around; `slow` is (factor, seconds).
    Nova {
        radius: f32,
        damage: f32,
        slow: Option<(f32, f32)>,
    },
    /// `count` projectiles fanned evenly from -spread to +spread radians.
    Shots {
        count: u8,
        spread: f32,
        shot: Shot,
    },
    /// Forced movement, optionally untouchable, optionally ending early at the first fighter in the
    /// way, optionally ending in another effect.
    Dash {
        distance: f32,
        duration: f32,
        invulnerable: bool,
        stops_at_foe: bool,
        then: Option<&'static Effect>,
    },
    Teleport {
        distance: f32,
    },
    SelfStatus {
        kind: StatusKind,
        duration: f32,
    },
    Deploy {
        kind: DeployableKind,
    },
}

pub struct SkillDef {
    pub name: &'static str,
    pub cost: f32,
    pub cooldown: f32,
    /// Seconds from the button press until the effect happens.
    pub windup: f32,
    /// Seconds from the button press until another action can start.
    pub lock: f32,
    /// Movement speed multiplier while locked.
    pub lock_move: f32,
    pub anim: Anim,
    pub effect: Effect,
    /// Hits hard enough to show it: bigger numbers and shake. Exactly the moves that push.
    pub heavy: bool,
    /// Poise each hit takes from its target.
    pub poise: f32,
    /// Metres each hit pushes its target away.
    pub knockback: f32,
}

impl SkillDef {
    /// The same move, marked heavy.
    pub const fn heavy(mut self) -> SkillDef {
        self.heavy = true;
        self
    }

    /// The same move, taking `poise` from each target it hits and pushing it `knockback` metres.
    pub const fn hits(mut self, poise: f32, knockback: f32) -> SkillDef {
        self.poise = poise;
        self.knockback = knockback;
        self
    }
}

pub struct ClassKit {
    pub max_hp: f32,
    /// Poise: how much battering it takes before it staggers.
    pub poise: f32,
    pub attack: SkillDef,
    pub skills: [SkillDef; 3],
}

#[allow(clippy::too_many_arguments)]
pub const fn skill(
    name: &'static str,
    cost: f32,
    cooldown: f32,
    windup: f32,
    lock: f32,
    lock_move: f32,
    anim: Anim,
    effect: Effect,
) -> SkillDef {
    SkillDef { name, cost, cooldown, windup, lock, lock_move, anim, effect, heavy: false, poise: 0.0, knockback: 0.0 }
}

pub const fn shot(kind: ProjectileKind, speed: f32, range: f32, radius: f32, damage: f32) -> Shot {
    Shot { kind, speed, range, radius, damage, pierce: false, explode: None, root: 0.0 }
}

pub const fn one(shot: Shot) -> Effect {
    Effect::Shots { count: 1, spread: 0.0, shot }
}

pub const fn arc(range: f32, half_angle: f32, damage: f32) -> Effect {
    Effect::Arc { range, half_angle, damage, stun: 0.0 }
}

pub const TURRET_SHOT: Shot = shot(ProjectileKind::TurretShot, 24.0, 16.0, 0.3, 7.0);

pub static DODGE: SkillDef = skill(
    "Dodge",
    20.0,
    1.2,
    0.0,
    0.25,
    0.0,
    Anim::Dodge,
    Effect::Dash { distance: 5.0, duration: 0.25, invulnerable: true, stops_at_foe: false, then: None },
);

static KNIGHT: ClassKit = ClassKit {
    max_hp: 195.0,
    poise: 140.0,
    attack: skill("Slash", 0.0, 0.7, 0.25, 0.45, 0.4, Anim::Slash, arc(3.0, 0.96, 14.0)).hits(25.0, 0.0),
    skills: [
        skill(
            "Shield Bash",
            25.0,
            7.0,
            0.2,
            0.5,
            0.3,
            Anim::Stab,
            Effect::Dash {
                distance: 5.0,
                duration: 0.2,
                invulnerable: false,
                stops_at_foe: true,
                then: Some(&Effect::Arc { range: 2.8, half_angle: 0.87, damage: 11.2, stun: 1.2 }),
            },
        )
        .heavy()
        .hits(80.0, 2.24),
        skill(
            "Whirlwind",
            35.0,
            9.0,
            0.3,
            0.7,
            0.3,
            Anim::Spin,
            Effect::Nova { radius: 3.6, damage: 22.0, slow: None },
        )
        .heavy()
        .hits(70.0, 2.64),
        skill(
            "Block",
            20.0,
            10.0,
            0.0,
            0.2,
            0.6,
            Anim::Block,
            Effect::SelfStatus { kind: StatusKind::Block, duration: 2.5 },
        ),
    ],
};

static BARBARIAN: ClassKit = ClassKit {
    max_hp: 187.0,
    poise: 100.0,
    attack: skill("Chop", 0.0, 0.9, 0.35, 0.55, 0.4, Anim::Chop, arc(3.2, 1.05, 18.0)).hits(30.0, 0.0),
    skills: [
        skill(
            "Leap Chop",
            30.0,
            7.04,
            0.1,
            0.6,
            0.0,
            Anim::Chop,
            Effect::Dash {
                distance: 7.0,
                duration: 0.3,
                invulnerable: false,
                stops_at_foe: false,
                then: Some(&Effect::Nova { radius: 3.0, damage: 26.0, slow: None }),
            },
        )
        .heavy()
        .hits(100.0, 2.5),
        skill("Spin", 30.0, 6.16, 0.25, 0.7, 0.5, Anim::Spin, Effect::Nova { radius: 3.8, damage: 20.0, slow: None })
            .heavy()
            .hits(70.0, 3.0),
        skill(
            "War Cry",
            25.0,
            16.0,
            0.0,
            0.3,
            0.5,
            Anim::CastLong,
            Effect::SelfStatus { kind: StatusKind::Enrage, duration: 6.0 },
        ),
    ],
};

static ROGUE: ClassKit = ClassKit {
    max_hp: 173.0,
    poise: 100.0,
    attack: skill("Stab", 0.0, 0.45, 0.15, 0.3, 0.6, Anim::Stab, arc(2.6, 0.79, 11.0)).hits(20.0, 0.0),
    skills: [
        skill(
            "Dash Stab",
            25.0,
            6.0,
            0.0,
            0.4,
            0.0,
            Anim::Stab,
            Effect::Dash {
                distance: 6.0,
                duration: 0.2,
                invulnerable: false,
                stops_at_foe: false,
                then: Some(&arc(3.0, 0.7, 30.0)),
            },
        )
        .heavy()
        .hits(78.4, 1.5),
        skill(
            "Smoke Bomb",
            30.0,
            14.0,
            0.0,
            0.2,
            1.0,
            Anim::Throw,
            Effect::SelfStatus { kind: StatusKind::Stealth, duration: 4.0 },
        ),
        skill(
            "Knife Fan",
            30.0,
            8.0,
            0.15,
            0.4,
            0.5,
            Anim::Throw,
            Effect::Shots { count: 5, spread: 0.44, shot: shot(ProjectileKind::Knife, 24.0, 12.0, 0.3, 9.0) },
        )
        .hits(8.0, 0.0),
    ],
};

static RANGER: ClassKit = ClassKit {
    max_hp: 88.0,
    poise: 100.0,
    attack: skill("Shoot", 0.0, 0.9, 0.3, 0.5, 0.5, Anim::Bow, one(shot(ProjectileKind::Arrow, 30.0, 28.0, 0.3, 13.0)))
        .hits(25.0, 0.0),
    skills: [
        skill(
            "Power Shot",
            30.0,
            6.16,
            0.6,
            0.8,
            0.2,
            Anim::Bow,
            one(Shot { pierce: true, ..shot(ProjectileKind::Arrow, 38.0, 34.0, 0.4, 32.0) }),
        )
        .heavy()
        .hits(100.0, 1.5),
        skill(
            "Multi-shot",
            30.0,
            10.0,
            0.3,
            0.5,
            0.4,
            Anim::Bow,
            Effect::Shots { count: 5, spread: 0.35, shot: shot(ProjectileKind::Arrow, 30.0, 24.0, 0.3, 10.0) },
        )
        .hits(8.0, 0.0),
        skill("Snare Trap", 25.0, 12.0, 0.2, 0.4, 0.5, Anim::Throw, Effect::Deploy { kind: DeployableKind::Trap })
            .hits(30.0, 0.0),
    ],
};

static ENGINEER: ClassKit = ClassKit {
    max_hp: 110.0,
    poise: 100.0,
    attack: skill(
        "Blast",
        0.0,
        0.88,
        0.25,
        0.5,
        0.5,
        Anim::Gun,
        Effect::Shots { count: 5, spread: 0.21, shot: shot(ProjectileKind::Pellet, 26.0, 12.0, 0.25, 5.0) },
    )
    .hits(6.0, 0.0),
    skills: [
        skill("Deploy Turret", 40.0, 18.0, 0.3, 0.5, 0.3, Anim::Throw, Effect::Deploy { kind: DeployableKind::Turret })
            .hits(10.0, 0.0),
        skill(
            "Bomb",
            30.0,
            8.0,
            0.3,
            0.5,
            0.5,
            Anim::Throw,
            one(Shot { explode: Some(3.5), ..shot(ProjectileKind::Bomb, 16.0, 14.0, 0.4, 18.0) }),
        )
        .heavy()
        .hits(80.0, 3.75),
        skill(
            "Field Repair",
            35.0,
            14.0,
            0.0,
            0.3,
            0.6,
            Anim::CastLong,
            Effect::SelfStatus { kind: StatusKind::Regen(10.0), duration: 4.0 },
        ),
    ],
};

static MAGE: ClassKit = ClassKit {
    max_hp: 90.0,
    poise: 100.0,
    attack: skill(
        "Arcane Bolt",
        0.0,
        0.9,
        0.3,
        0.5,
        0.5,
        Anim::Cast,
        one(shot(ProjectileKind::Bolt, 22.0, 24.0, 0.5, 11.44)),
    )
    .hits(20.0, 0.0),
    skills: [
        skill(
            "Fireball",
            30.0,
            5.28,
            0.4,
            0.6,
            0.3,
            Anim::Cast,
            one(Shot { explode: Some(3.0), ..shot(ProjectileKind::Fireball, 18.0, 26.0, 0.5, 28.0) }),
        )
        .heavy()
        .hits(90.0, 3.0),
        skill(
            "Frost Nova",
            30.0,
            10.0,
            0.2,
            0.5,
            0.3,
            Anim::CastLong,
            Effect::Nova { radius: 5.0, damage: 12.0, slow: Some((0.5, 3.0)) },
        )
        .heavy()
        .hits(60.0, 2.0),
        skill("Blink", 20.0, 8.0, 0.0, 0.15, 1.0, Anim::Cast, Effect::Teleport { distance: 9.0 }),
    ],
};

static DRUID: ClassKit = ClassKit {
    max_hp: 100.0,
    poise: 100.0,
    attack: skill(
        "Thorn",
        0.0,
        0.8,
        0.3,
        0.5,
        0.5,
        Anim::Cast,
        one(shot(ProjectileKind::Thorn, 20.0, 22.0, 0.4, 12.0)),
    )
    .hits(30.0, 0.0),
    skills: [
        skill(
            "Thorn Volley",
            25.0,
            6.0,
            0.3,
            0.5,
            0.4,
            Anim::Cast,
            Effect::Shots { count: 3, spread: 0.18, shot: shot(ProjectileKind::Thorn, 22.0, 22.0, 0.4, 9.68) },
        )
        .hits(10.0, 0.0),
        skill(
            "Entangling Roots",
            30.0,
            11.0,
            0.35,
            0.55,
            0.3,
            Anim::CastLong,
            one(Shot { explode: Some(2.5), root: 2.5, ..shot(ProjectileKind::Roots, 16.0, 20.0, 0.5, 6.0) }),
        )
        .hits(30.0, 0.0),
        skill(
            "Healing Bloom",
            35.0,
            14.0,
            0.0,
            0.3,
            0.6,
            Anim::CastLong,
            Effect::SelfStatus { kind: StatusKind::Regen(9.0), duration: 5.0 },
        ),
    ],
};

pub fn kit(class: ClassId) -> &'static ClassKit {
    match class {
        ClassId::Knight => &KNIGHT,
        ClassId::Barbarian => &BARBARIAN,
        ClassId::Rogue => &ROGUE,
        ClassId::Ranger => &RANGER,
        ClassId::Engineer => &ENGINEER,
        ClassId::Mage => &MAGE,
        ClassId::Druid => &DRUID,
    }
}
