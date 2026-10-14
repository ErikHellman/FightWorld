use fightworld_protocol::{Anim, MonsterKind, ProjectileKind};

use crate::combat::defs::{Effect, Shot, SkillDef, arc, one, shot, skill};
use crate::combat::poise::{LONG_STAGGER_SECONDS, STAGGER_SECONDS};
use crate::zones::{VILLAGE, ZONES};

/// How rich a monster's loot is, and how much XP it is worth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LootTier {
    Common,
    Elite,
    Boss,
}

pub const MAX_LEVEL: u32 = 30;
/// A monster gains a level for every this many units between where it spawns and the village centre.
pub const LEVEL_DISTANCE: f32 = 20.0;
/// Monsters that spawn at night are this many levels higher.
pub const NIGHT_LEVEL_BONUS: u32 = 1;
/// Each level above 1 adds this share of the level-1 health ...
const HP_PER_LEVEL: f32 = 0.15;
/// ... and this share of the level-1 damage.
const DAMAGE_PER_LEVEL: f32 = 0.06;

/// Where a kind of monster spawns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Habitat {
    /// Around the graveyard and its crypts.
    Graveyard,
    /// Open country away from the village and every other zone.
    Wilds,
    /// The band of land just inside the border forest.
    ForestEdge,
    /// Anywhere away from the village.
    Anywhere,
}

/// A second attack, used when the target is between `min_range` and `max_range` away (edge to edge).
pub struct Special {
    pub skill: SkillDef,
    pub min_range: f32,
    pub max_range: f32,
}

pub struct MonsterDef {
    pub kind: MonsterKind,
    pub name: &'static str,
    /// Health at level 1.
    pub max_hp: f32,
    pub speed: f32,
    /// Body radius, for walking into things and for being hit.
    pub radius: f32,
    /// Poise at every level: how much battering it takes before it staggers.
    pub poise: f32,
    /// Players this close (centre to centre) are noticed.
    pub aggro: f32,
    /// It stops closing in and attacks once its target's edge is this close.
    pub reach: f32,
    /// Levels above what its spawn point gives.
    pub level_bonus: u32,
    /// Damage is for level 1.
    pub attack: SkillDef,
    pub special: Option<Special>,
    pub habitat: Habitat,
    /// Relative chance of being the next to spawn.
    pub weight: u32,
    /// At most this many in the world at once.
    pub limit: Option<u32>,
    /// Seconds before another can spawn after one dies; 0 for none.
    pub respawn_delay: f32,
    pub night_only: bool,
    /// Wanders the whole map instead of staying near where it spawned.
    pub roams: bool,
    /// How rich its loot is.
    pub loot: LootTier,
}

const fn bolt(speed: f32, range: f32, damage: f32) -> Shot {
    shot(ProjectileKind::Bolt, speed, range, 0.4, damage)
}

/// Indexed by `MonsterKind as usize`; a test checks the order.
pub static MONSTERS: [MonsterDef; 11] = [
    MonsterDef {
        kind: MonsterKind::SkeletonMinion,
        name: "Skeleton Minion",
        max_hp: 30.0,
        speed: 4.2,
        radius: 0.5,
        poise: 60.0,
        aggro: 12.0,
        reach: 1.6,
        level_bonus: 0,
        attack: skill("Slash", 0.0, 1.3, 0.4, 0.8, 0.0, Anim::Slash, arc(2.4, 0.9, 6.0)).hits(20.0, 0.0),
        special: None,
        habitat: Habitat::Graveyard,
        weight: 5,
        limit: None,
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
        loot: LootTier::Common,
    },
    MonsterDef {
        kind: MonsterKind::SkeletonRogue,
        name: "Skeleton Rogue",
        max_hp: 26.0,
        speed: 5.0,
        radius: 0.5,
        poise: 50.0,
        aggro: 14.0,
        reach: 1.4,
        level_bonus: 0,
        attack: skill("Stab", 0.0, 0.9, 0.25, 0.5, 0.0, Anim::Stab, arc(2.2, 0.7, 5.0)).hits(20.0, 0.0),
        special: None,
        habitat: Habitat::Graveyard,
        weight: 3,
        limit: None,
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
        loot: LootTier::Common,
    },
    MonsterDef {
        kind: MonsterKind::SkeletonWarrior,
        name: "Skeleton Warrior",
        max_hp: 50.0,
        speed: 3.8,
        radius: 0.55,
        poise: 100.0,
        aggro: 12.0,
        reach: 1.8,
        level_bonus: 0,
        attack: skill("Chop", 0.0, 1.6, 0.5, 0.9, 0.0, Anim::Chop, arc(2.8, 1.0, 9.0)).hits(30.0, 0.0),
        special: Some(Special {
            skill: skill(
                "Shield Bash",
                0.0,
                8.0,
                0.35,
                0.7,
                0.0,
                Anim::Stab,
                Effect::Arc { range: 2.6, half_angle: 0.8, damage: 5.0, stun: 0.8 },
            )
            .heavy()
            .hits(70.0, 1.5),
            min_range: 0.0,
            max_range: 1.8,
        }),
        habitat: Habitat::Graveyard,
        weight: 3,
        limit: None,
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
        loot: LootTier::Common,
    },
    MonsterDef {
        kind: MonsterKind::SkeletonMage,
        name: "Skeleton Mage",
        max_hp: 24.0,
        speed: 3.6,
        radius: 0.5,
        poise: 50.0,
        aggro: 18.0,
        reach: 12.0,
        level_bonus: 0,
        attack: skill("Bolt", 0.0, 2.2, 0.6, 0.9, 0.0, Anim::Cast, one(bolt(14.0, 18.0, 7.0))).hits(20.0, 0.0),
        special: None,
        habitat: Habitat::Graveyard,
        weight: 2,
        limit: None,
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
        loot: LootTier::Common,
    },
    MonsterDef {
        kind: MonsterKind::Necromancer,
        name: "Necromancer",
        max_hp: 110.0,
        speed: 3.6,
        radius: 0.55,
        poise: 300.0,
        aggro: 18.0,
        reach: 11.0,
        level_bonus: 2,
        attack: skill(
            "Dark Bolts",
            0.0,
            1.6,
            0.5,
            0.8,
            0.0,
            Anim::Cast,
            Effect::Shots { count: 3, spread: 0.25, shot: bolt(15.0, 18.0, 6.0) },
        )
        .hits(8.0, 0.0),
        special: Some(Special {
            skill: skill(
                "Chill",
                0.0,
                9.0,
                0.5,
                0.9,
                0.0,
                Anim::CastLong,
                Effect::Nova { radius: 4.5, damage: 8.0, slow: Some((0.5, 2.5)) },
            )
            .heavy()
            .hits(60.0, 2.0),
            min_range: 0.0,
            max_range: 4.0,
        }),
        habitat: Habitat::Graveyard,
        weight: 1,
        limit: Some(2),
        respawn_delay: 60.0,
        night_only: false,
        roams: false,
        loot: LootTier::Elite,
    },
    MonsterDef {
        kind: MonsterKind::SkeletonGolem,
        name: "Skeleton Golem",
        max_hp: 500.0,
        speed: 3.4,
        radius: 1.1,
        poise: 500.0,
        aggro: 14.0,
        reach: 2.2,
        level_bonus: 4,
        attack: skill("Smash", 0.0, 2.0, 0.52, 1.2, 0.0, Anim::Chop, arc(3.8, 1.0, 16.0)).heavy().hits(100.0, 3.0),
        special: Some(Special {
            skill: skill(
                "Slam",
                0.0,
                10.0,
                0.8,
                1.4,
                0.0,
                Anim::Spin,
                Effect::Nova { radius: 5.0, damage: 20.0, slow: None },
            )
            .heavy()
            .hits(100.0, 4.0),
            min_range: 0.0,
            max_range: 4.0,
        }),
        habitat: Habitat::Graveyard,
        weight: 1,
        limit: Some(1),
        respawn_delay: 300.0,
        night_only: false,
        roams: false,
        loot: LootTier::Boss,
    },
    MonsterDef {
        kind: MonsterKind::OrcRaider,
        name: "Orc Raider",
        max_hp: 44.0,
        speed: 4.6,
        radius: 0.5,
        poise: 80.0,
        aggro: 13.0,
        reach: 1.6,
        level_bonus: 0,
        attack: skill("Chop", 0.0, 1.2, 0.4, 0.75, 0.0, Anim::Chop, arc(2.6, 0.9, 8.0)).hits(25.0, 0.0),
        special: None,
        habitat: Habitat::Wilds,
        weight: 6,
        limit: None,
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
        loot: LootTier::Common,
    },
    MonsterDef {
        kind: MonsterKind::OrcBrute,
        name: "Orc Brute",
        max_hp: 110.0,
        speed: 3.6,
        radius: 0.9,
        poise: 200.0,
        aggro: 12.0,
        reach: 2.0,
        level_bonus: 1,
        attack: skill("Cleave", 0.0, 2.0, 0.65, 1.1, 0.0, Anim::Chop, arc(3.4, 1.0, 14.0)).heavy().hits(80.0, 2.5),
        special: Some(Special {
            skill: skill(
                "Stomp",
                0.0,
                9.0,
                0.5,
                1.0,
                0.0,
                Anim::Spin,
                Effect::Arc { range: 3.2, half_angle: 1.2, damage: 8.0, stun: 1.0 },
            )
            .heavy()
            .hits(70.0, 1.5),
            min_range: 0.0,
            max_range: 2.5,
        }),
        habitat: Habitat::Wilds,
        weight: 2,
        limit: Some(6),
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
        loot: LootTier::Elite,
    },
    MonsterDef {
        kind: MonsterKind::PlantWarrior,
        name: "Plant Warrior",
        max_hp: 36.0,
        speed: 4.0,
        radius: 0.5,
        poise: 70.0,
        aggro: 15.0,
        reach: 2.0,
        level_bonus: 0,
        attack: skill("Spear", 0.0, 1.3, 0.4, 0.8, 0.0, Anim::Stab, arc(3.0, 0.5, 7.0)).hits(25.0, 0.0),
        special: Some(Special {
            skill: skill(
                "Thorn Shot",
                0.0,
                4.0,
                0.45,
                0.8,
                0.0,
                Anim::Throw,
                one(shot(ProjectileKind::Thorn, 18.0, 16.0, 0.4, 6.0)),
            )
            .heavy()
            .hits(60.0, 1.5),
            min_range: 4.0,
            max_range: 14.0,
        }),
        habitat: Habitat::ForestEdge,
        weight: 5,
        limit: None,
        respawn_delay: 0.0,
        night_only: false,
        roams: false,
        loot: LootTier::Common,
    },
    MonsterDef {
        kind: MonsterKind::Werewolf,
        name: "Werewolf",
        max_hp: 98.0,
        speed: 6.0,
        radius: 0.6,
        poise: 150.0,
        aggro: 18.0,
        reach: 1.5,
        level_bonus: 1,
        attack: skill("Claw", 0.0, 0.9, 0.25, 0.55, 0.0, Anim::Slash, arc(2.4, 1.0, 9.0)).hits(25.0, 0.0),
        special: Some(Special {
            skill: skill(
                "Pounce",
                0.0,
                7.0,
                0.1,
                0.5,
                0.0,
                Anim::Chop,
                Effect::Dash {
                    distance: 6.0,
                    duration: 0.3,
                    invulnerable: false,
                    stops_at_foe: false,
                    then: Some(&arc(2.6, 0.9, 12.0)),
                },
            )
            .heavy()
            .hits(80.0, 2.0),
            min_range: 5.5,
            max_range: 8.0,
        }),
        habitat: Habitat::Wilds,
        weight: 4,
        limit: Some(8),
        respawn_delay: 0.0,
        night_only: true,
        roams: false,
        loot: LootTier::Elite,
    },
    MonsterDef {
        kind: MonsterKind::BlackKnight,
        name: "Black Knight",
        max_hp: 450.0,
        speed: 4.4,
        radius: 1.0,
        poise: 450.0,
        aggro: 16.0,
        reach: 2.2,
        level_bonus: 5,
        attack: skill("Dark Slash", 0.0, 1.5, 0.5, 0.9, 0.0, Anim::Slash, arc(3.6, 1.0, 18.0)).heavy().hits(90.0, 3.0),
        special: Some(Special {
            skill: skill(
                "Whirlwind",
                0.0,
                9.0,
                0.4,
                1.0,
                0.0,
                Anim::Spin,
                Effect::Nova { radius: 4.5, damage: 16.5, slow: None },
            )
            .heavy()
            .hits(100.0, 3.5),
            min_range: 0.0,
            max_range: 3.5,
        }),
        habitat: Habitat::Anywhere,
        weight: 1,
        limit: Some(1),
        respawn_delay: 900.0,
        night_only: false,
        roams: true,
        loot: LootTier::Boss,
    },
];

pub fn monster(kind: MonsterKind) -> &'static MonsterDef {
    &MONSTERS[kind as usize]
}

/// The level a monster of this kind has when it spawns at (x, z).
pub fn level_at(def: &MonsterDef, x: f32, z: f32, night: bool) -> u32 {
    let village = &ZONES[VILLAGE];
    let distance = (x - village.x).hypot(z - village.z);
    // `as` maps NaN to 0 and saturates huge values; the cap keeps the sum from overflowing.
    let by_distance = ((distance / LEVEL_DISTANCE) as u32).min(MAX_LEVEL);
    let night = if night { NIGHT_LEVEL_BONUS } else { 0 };
    (1 + by_distance + def.level_bonus + night).min(MAX_LEVEL)
}

pub fn max_hp_at(def: &MonsterDef, level: u32) -> f32 {
    (def.max_hp * (1.0 + HP_PER_LEVEL * level.saturating_sub(1) as f32)).round()
}

/// Multiplier on a monster's level-1 damage.
pub fn damage_factor(level: u32) -> f32 {
    1.0 + DAMAGE_PER_LEVEL * level.saturating_sub(1) as f32
}

/// How long a stagger holds this kind: longer for the few that are capped, a window for a group pressing them together.
pub fn stagger_seconds(def: &MonsterDef) -> f32 {
    if def.limit.is_some() { LONG_STAGGER_SECONDS } else { STAGGER_SECONDS }
}

/// Whether hits push this kind back; bosses stand their ground.
pub fn pushed(def: &MonsterDef) -> bool {
    def.loot != LootTier::Boss
}
