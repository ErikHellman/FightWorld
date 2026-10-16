//! Client <-> server messages.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub type EntityId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum ClassId {
    Knight,
    Barbarian,
    Rogue,
    Ranger,
    Engineer,
    Mage,
    Druid,
}

impl ClassId {
    pub const ALL: [ClassId; 7] = [
        ClassId::Knight,
        ClassId::Barbarian,
        ClassId::Rogue,
        ClassId::Ranger,
        ClassId::Engineer,
        ClassId::Mage,
        ClassId::Druid,
    ];

    /// The name used on the wire and in the database.
    pub fn name(self) -> &'static str {
        match self {
            ClassId::Knight => "Knight",
            ClassId::Barbarian => "Barbarian",
            ClassId::Rogue => "Rogue",
            ClassId::Ranger => "Ranger",
            ClassId::Engineer => "Engineer",
            ClassId::Mage => "Mage",
            ClassId::Druid => "Druid",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|class| class.name() == name)
    }
}

/// A label on the character sheet; it does not change the model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Gender {
    She,
    He,
    They,
}

impl Gender {
    pub const ALL: [Gender; 3] = [Gender::She, Gender::He, Gender::They];

    pub fn name(self) -> &'static str {
        match self {
            Gender::She => "She",
            Gender::He => "He",
            Gender::They => "They",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|gender| gender.name() == name)
    }
}

/// Number of colour schemes per class: 0 is the default texture, 1-3 the alternates.
pub const COLOR_SCHEMES: u8 = 4;

/// Everything needed to draw a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Appearance {
    pub class: ClassId,
    pub color_scheme: u8,
    /// Helmet, hat, bear hat or goggles.
    pub show_headgear: bool,
    /// Cape, backpack or quiver.
    pub show_back: bool,
}

/// Every kind of monster. The names are also the keys of `monsters` in the client's asset manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum MonsterKind {
    SkeletonMinion,
    SkeletonRogue,
    SkeletonWarrior,
    SkeletonMage,
    Necromancer,
    SkeletonGolem,
    OrcRaider,
    OrcBrute,
    PlantWarrior,
    Werewolf,
    BlackKnight,
}

impl MonsterKind {
    pub const ALL: [MonsterKind; 11] = [
        MonsterKind::SkeletonMinion,
        MonsterKind::SkeletonRogue,
        MonsterKind::SkeletonWarrior,
        MonsterKind::SkeletonMage,
        MonsterKind::Necromancer,
        MonsterKind::SkeletonGolem,
        MonsterKind::OrcRaider,
        MonsterKind::OrcBrute,
        MonsterKind::PlantWarrior,
        MonsterKind::Werewolf,
        MonsterKind::BlackKnight,
    ];
}

/// What an entity is, which decides how it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum Body {
    Player { appearance: Appearance },
    Monster { kind: MonsterKind },
}

/// Index of an item in the catalogue sent in `Welcome`.
pub type ItemId = u16;

/// Bag slots a character has.
pub const INVENTORY_SLOTS: usize = 16;

/// Where an item is worn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum EquipSlot {
    Weapon,
    OffHand,
    Trinket,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Rarity {
    Common,
    Rare,
    Epic,
    /// Only bosses drop these, and rarely.
    Legendary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum PotionKind {
    Health,
    Resource,
}

/// One entry of the item catalogue; `id` is its index there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ItemInfo {
    pub id: ItemId,
    pub name: String,
    /// Asset manifest model, drawn in hand and on the ground.
    pub model: String,
    pub rarity: Rarity,
    /// Where it is worn; `None` for potions and valuables.
    pub slot: Option<EquipSlot>,
    /// The only class that may wear it; `None` when anyone may (trinkets) or nobody wears it.
    pub class: Option<ClassId>,
    pub potion: Option<PotionKind>,
    pub max_stack: u8,
    /// Gold an innkeeper pays for one; they sell for `SHOP_MARKUP` times this.
    pub value: u32,
    /// What the innkeeper asks for one; None when they do not sell it.
    pub price: Option<u32>,
    /// What it does, in a few words: "+15% damage", "Restores 50 health".
    pub effect: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ItemStack {
    pub item: ItemId,
    pub count: u8,
}

/// What a player carries. Sent only to them, whole, whenever it changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct InventoryView {
    pub gold: u32,
    /// Always `INVENTORY_SLOTS` long; `None` is an empty slot.
    pub slots: Vec<Option<ItemStack>>,
    pub weapon: Option<ItemId>,
    pub offhand: Option<ItemId>,
    pub trinket: Option<ItemId>,
    /// The talent chosen at each tier, lowest first; `None` where none is chosen yet.
    pub talents: Vec<Option<Talent>>,
}

/// A lasting bonus a character picks at levels 10 and 20.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Talent {
    /// More damage.
    Might,
    /// More health.
    Vigor,
    /// Faster resource regeneration.
    Focus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Character {
    pub name: String,
    pub gender: Gender,
    pub appearance: Appearance,
}

/// One row of the leaderboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LeaderboardEntry {
    pub name: String,
    pub class: ClassId,
    pub level: u32,
    /// XP earned toward the next level.
    pub xp: u32,
    /// Players this character has slain.
    pub kills: u32,
    /// In the world right now.
    pub online: bool,
}

/// A way to sign in, as listed by `GET /auth/providers`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ProviderInfo {
    pub id: String,
    pub name: String,
}

/// One of the server's worlds, as listed by `GET /api/worlds`. Each world is a copy of the same
/// land with its own players, monsters, chat and parties; characters and the leaderboard are
/// shared by all of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorldInfo {
    /// What the game socket is opened with, as `/ws?world=<id>`.
    pub id: u32,
    pub name: String,
    /// Characters in the world now, including those whose player has just dropped out.
    pub online: u32,
    /// How many it takes in; a full world refuses newcomers.
    pub capacity: u32,
}

/// The signed-in account, as returned by `GET /api/me`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Me {
    pub display_name: String,
    pub provider: String,
    pub character: Option<Character>,
}

/// What a player asks to do in one input step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Action {
    #[default]
    None,
    Attack,
    Skill1,
    Skill2,
    Skill3,
    Dodge,
}

/// The animation a client plays when an entity starts an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum Anim {
    Slash,
    Chop,
    Spin,
    Stab,
    Block,
    Bow,
    Gun,
    Cast,
    CastLong,
    Throw,
    Dodge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum ProjectileKind {
    Arrow,
    Pellet,
    Bolt,
    Fireball,
    Thorn,
    Knife,
    Bomb,
    Roots,
    TurretShot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum DeployableKind {
    Turret,
    Trap,
}

/// Which move an action or hit came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum SkillRef {
    /// `slot` is 0 for the attack, 1-3 for the skills and 4 for the dodge.
    Class { class: ClassId, slot: u8 },
    /// `special` is the monster's second attack.
    Monster { kind: MonsterKind, special: bool },
}

/// The ground an action's effect covers, measured from the actor along its direction.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum Area {
    /// A cone `range` long, `half_angle` radians either side of the direction.
    Arc {
        range: f32,
        half_angle: f32,
    },
    Circle {
        radius: f32,
    },
    /// A strip `length` long and `width` wide, starting at the actor.
    Line {
        length: f32,
        width: f32,
    },
}

/// How a move carries the one who makes it, starting when its wind-up ends.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum Motion {
    /// Pushed `distance` along the move's direction over `duration` seconds.
    Dash { distance: f32, duration: f32 },
    /// Put down `distance` ahead at once; walls stop it as they stop a walk.
    Teleport { distance: f32 },
}

/// The projectiles a move fires when its wind-up ends, fanned evenly from -spread to +spread radians.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Volley {
    pub kind: ProjectileKind,
    pub count: u8,
    pub spread: f32,
    pub speed: f32,
    pub range: f32,
}

/// One entry of a class's kit, for the skill bar and for predicting the move: attack, three skills, dodge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SkillInfo {
    pub name: String,
    pub cost: f32,
    pub cooldown: f32,
    /// The level at which it can be used.
    pub unlock_level: u32,
    /// Seconds from the press until the move takes effect.
    pub windup: f32,
    /// Seconds from the press until another move can start.
    pub lock: f32,
    /// Walking speed multiplier while locked.
    pub lock_move: f32,
    pub anim: Anim,
    /// Hits hard; the client's cue table must agree.
    pub heavy: bool,
    /// The ground the move covers, as its `Action` will say; None for shots, self statuses and deploys.
    pub area: Option<Area>,
    pub motion: Option<Motion>,
    pub volley: Option<Volley>,
}

/// What only the player themself is told each snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SelfState {
    pub resource: f32,
    /// Seconds until each slot is ready: attack, skill 1-3, dodge.
    pub cooldowns: [f32; 5],
    /// Multiplier on walking speed from statuses: 0 while stunned, rooted or dead. The lock and
    /// dash of the player's own move are left out; the client predicts those.
    pub speed_factor: f32,
    pub level: u32,
    /// XP earned toward the next level.
    pub xp: u32,
    /// XP the next level needs.
    pub xp_next: u32,
    /// Seconds before another potion may be drunk.
    pub potion_cooldown: f32,
    /// The input `seq` that started the player's current or latest move; 0 before the first.
    pub action_seq: u32,
}

pub const FLAG_DEAD: u16 = 1;
pub const FLAG_STUNNED: u16 = 2;
/// Cannot be damaged: spawn protection or mid-dodge.
pub const FLAG_PROTECTED: u16 = 4;
pub const FLAG_BLOCKING: u16 = 8;
pub const FLAG_ENRAGED: u16 = 16;
pub const FLAG_ROOTED: u16 = 32;
/// Only ever sent to the stealthed player; others do not receive the entity at all.
pub const FLAG_STEALTH: u16 = 64;
pub const FLAG_SLOWED: u16 = 128;
/// Reeling from a hit that broke its poise.
pub const FLAG_STAGGERED: u16 = 256;
/// Healing over time.
pub const FLAG_REGEN: u16 = 512;

/// Bits of `Event::Damage::flags`.
/// The move that landed is a heavy one.
pub const HIT_HEAVY: u8 = 1;
/// The target was blocking.
pub const HIT_BLOCKED: u8 = 2;
/// This hit broke the target's poise and staggered it.
pub const HIT_STAGGER: u8 = 4;
/// This hit pushed the target back.
pub const HIT_KNOCKBACK: u8 = 8;

/// Something that happened once. Events are delivered reliably and in order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum Event {
    /// A fighter started a move; its effect comes `windup` seconds later along (dir_x, dir_z),
    /// and it can act again `lock` seconds after the start.
    Action {
        id: EntityId,
        anim: Anim,
        skill: SkillRef,
        windup: f32,
        lock: f32,
        area: Option<Area>,
        dir_x: f32,
        dir_z: f32,
    },
    /// `attacker` and `source` are `None` for the world's own damage and for an attacker who has left the game.
    Damage {
        target: EntityId,
        attacker: Option<EntityId>,
        source: Option<SkillRef>,
        /// Bitwise OR of the `HIT_*` constants.
        flags: u8,
        /// 0 for a projectile a block stopped.
        amount: u16,
        x: f32,
        z: f32,
    },
    /// Health came back: a potion, or healing over time summed over about a second.
    Healed {
        target: EntityId,
        amount: u16,
        x: f32,
        z: f32,
    },
    Died {
        id: EntityId,
        killer: Option<EntityId>,
    },
    Respawned {
        id: EntityId,
    },
    /// A monster picked `target` to fight: its first, or someone new after the last one was gone.
    Aggro {
        id: EntityId,
        target: EntityId,
    },
    /// A projectile left (x, z) in a straight line; clients move it themselves. `owner` fired it,
    /// or deployed the turret that did.
    Shot {
        id: u32,
        owner: EntityId,
        kind: ProjectileKind,
        x: f32,
        z: f32,
        dir_x: f32,
        dir_z: f32,
        speed: f32,
        range: f32,
    },
    /// The projectile stopped at (x, z); `burst` is its explosion radius, 0 for none.
    ShotEnded {
        id: u32,
        x: f32,
        z: f32,
        burst: f32,
    },
    /// An area effect went off around (x, z); `owner` made it with `source`.
    Burst {
        owner: EntityId,
        source: SkillRef,
        x: f32,
        z: f32,
        radius: f32,
    },
    Deployed {
        id: u32,
        kind: DeployableKind,
        x: f32,
        z: f32,
    },
    Undeployed {
        id: u32,
    },
    LevelUp {
        id: EntityId,
        level: u32,
    },
    /// Something lies on the ground: `gold` coins, or `count` of `item`.
    Dropped {
        id: u32,
        x: f32,
        z: f32,
        gold: u32,
        item: Option<ItemId>,
        count: u8,
    },
    /// It was picked up or crumbled away.
    DropGone {
        id: u32,
    },
    /// A champion, a boss stronger than its kind, arrived at (x, z) as a world event. A joiner
    /// hears of one still abroad, where it stands now.
    Champion {
        id: EntityId,
        kind: MonsterKind,
        x: f32,
        z: f32,
    },
}

/// Someone the world log names. Names are kept, not ids, so a line still reads after they are gone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LogName {
    pub name: String,
    pub kind: LogNameKind,
}

/// What kind of fighter the world log names; there is one of each boss, so its fall is news.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum LogNameKind {
    Player,
    Monster,
    Boss,
}

/// A line in the world log: something that happened to a player, for everyone to read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum LogEntry {
    Kill { killer: LogName, victim: LogName },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum ClientMsg {
    Input {
        seq: u32,
        move_x: f32,
        move_z: f32,
        aim_x: f32,
        aim_z: f32,
        action: Action,
    },
    /// Picks up the nearest thing on the ground within reach.
    PickUp,
    /// Wears what is in a bag slot, putting what was worn there in its place.
    Equip {
        slot: u8,
    },
    /// Moves worn gear into a free bag slot.
    Unequip {
        slot: EquipSlot,
    },
    /// Drops a whole bag slot on the ground.
    DropItem {
        slot: u8,
    },
    UsePotion {
        kind: PotionKind,
    },
    /// Buys one from the innkeeper.
    Buy {
        item: ItemId,
    },
    /// Sells one of what is in a bag slot to the innkeeper.
    Sell {
        slot: u8,
    },
    /// Saves and leaves the world; only heeded in the tavern.
    LeaveGame,
    /// Says something to everyone.
    Chat {
        text: String,
    },
    /// Picks the talent for a tier (0 for level 10, 1 for level 20). Changing a choice is only
    /// heeded in the tavern.
    ChooseTalent {
        tier: u8,
        talent: Talent,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EntityInfo {
    pub id: EntityId,
    pub name: String,
    pub body: Body,
    pub level: u32,
    pub max_hp: u16,
    /// What it holds; monsters hold nothing the catalogue knows.
    pub weapon: Option<ItemId>,
    pub offhand: Option<ItemId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EntityState {
    pub id: EntityId,
    pub x: f32,
    pub z: f32,
    pub facing: f32,
    pub moving: bool,
    pub hp: u16,
    /// Bitwise OR of the `FLAG_*` constants.
    pub flags: u16,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ModelDef {
    pub name: String,
    /// Tall enough to hide a player; the client fades it when it blocks the view.
    pub fade: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Placement {
    /// Index into `WorldData::models`.
    pub model: u16,
    pub x: f32,
    pub z: f32,
    pub rot: f32,
    pub scale: f32,
    /// Collision circle radius in world units; 0 means walk-through.
    pub collider: f32,
}

/// A spot that takes whoever steps within `radius` of it to (`to_x`, `to_z`), facing `to_facing`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Doorway {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
    pub to_x: f32,
    pub to_z: f32,
    /// 0 looks along +Z.
    pub to_facing: f32,
}

/// The tavern's room, which lies far beyond the forest, and the doors in and out of it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TavernData {
    /// Centre of the room.
    pub x: f32,
    pub z: f32,
    /// From the centre to the middle of the side and end walls.
    pub half_width: f32,
    pub half_depth: f32,
    /// Half a wall's thickness.
    pub wall: f32,
    /// In the village, in front of the tavern's door.
    pub entrance: Doorway,
    /// Inside, at the door.
    pub exit: Doorway,
    pub innkeeper_x: f32,
    pub innkeeper_z: f32,
    pub innkeeper_facing: f32,
}

/// The Crypt: a door in the graveyard and a row of identical rooms far beyond the world, one for
/// each party inside. Room `i` has its centre at (`x` + (i % `columns`) * `spacing`,
/// `z` + (i / `columns`) * `spacing`); its walls are as in `TavernData`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CryptData {
    pub x: f32,
    pub z: f32,
    pub spacing: f32,
    pub columns: u32,
    pub rooms: u32,
    pub half_width: f32,
    pub half_depth: f32,
    pub wall: f32,
    /// In the graveyard, at the crypt's door. Where it leads is the server's choice; `to_*` is
    /// where someone the door turns away is put back.
    pub entrance: Doorway,
    /// Inside the first room, at its door; every room's is in the same place in it. It leads
    /// back out into the graveyard.
    pub exit: Doorway,
}

/// A bridge over a creek: its deck is a rectangle lying along `rot` in which nobody wades, which
/// rises from `base` at both ends to `base + rise` over the water, and whose sides nobody crosses.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Bridge {
    /// Index into `WorldData::models`.
    pub model: u16,
    pub x: f32,
    pub z: f32,
    /// The way the deck runs; 0 is along +Z.
    pub rot: f32,
    /// The rotation to draw the model with. Its deck need not run along its own Z axis.
    pub model_rot: f32,
    pub scale: f32,
    /// Half the length of the deck, from its middle to where it meets the ground.
    pub half_length: f32,
    /// Half the width of the deck between its kerbs.
    pub half_width: f32,
    /// Height of the ground at its ends.
    pub base: f32,
    pub rise: f32,
}

/// How long each part of a day lasts, in seconds. A day begins at dawn.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct DayLengths {
    pub dawn: f32,
    pub day: f32,
    pub dusk: f32,
    pub night: f32,
}

/// What a zone of the map is, so the client can tell where the player is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum ZoneKind {
    Village,
    Farm,
    Temple,
    Graveyard,
    Homestead,
    Tower,
}

/// A circle of the map given over to a group of buildings.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ZoneInfo {
    pub kind: ZoneKind,
    pub x: f32,
    pub z: f32,
    pub radius: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct WorldData {
    pub radius: f32,
    /// Heights form a `grid_size` x `grid_size` grid, row-major (z rows, x columns).
    pub grid_size: u32,
    pub cell: f32,
    /// World coordinate of grid index 0 on both axes.
    pub origin: f32,
    pub min_height: f32,
    pub max_height: f32,
    /// One little-endian u16 per grid vertex, mapping 0..=65535 to min_height..=max_height.
    #[serde(with = "serde_bytes")]
    #[ts(type = "Uint8Array")]
    pub heights: Vec<u8>,
    pub creeks: Vec<Vec<[f32; 2]>>,
    pub wade_half_width: f32,
    pub wade_speed_factor: f32,
    pub water_half_width: f32,
    pub water_above_bed: f32,
    pub player_radius: f32,
    pub models: Vec<ModelDef>,
    pub placements: Vec<Placement>,
    pub tavern: TavernData,
    pub crypt: CryptData,
    pub bridges: Vec<Bridge>,
    pub day: DayLengths,
    /// Every zone, in the order of `ZONES` in crates/game/src/zones.rs.
    pub zones: Vec<ZoneInfo>,
}

/// Who may fight whom among players: both at least `min_level`, and at most `max_gap` levels apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct PvpRules {
    pub min_level: u32,
    pub max_gap: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type")]
pub enum ServerMsg {
    Welcome {
        your_id: EntityId,
        tick_rate: u32,
        player_speed: f32,
        max_resource: f32,
        kit: Vec<SkillInfo>,
        items: Vec<ItemInfo>,
        pvp: PvpRules,
    },
    World {
        // Boxed: it is sent once per connection and is far larger than every other message.
        world: Box<WorldData>,
    },
    Spawned {
        info: EntityInfo,
    },
    Despawned {
        id: EntityId,
    },
    Snapshot {
        tick: u32,
        last_input_seq: u32,
        you: SelfState,
        entities: Vec<EntityState>,
    },
    Events {
        events: Vec<Event>,
    },
    Rejected {
        reason: String,
    },
    /// An entity's level or held gear changed.
    Changed {
        info: EntityInfo,
    },
    Inventory {
        inventory: InventoryView,
    },
    /// New lines for the world log, oldest first; a joiner gets the recent ones.
    Log {
        entries: Vec<LogEntry>,
    },
    /// The time of day, in seconds since dawn began, and the weather. Sent on joining, every few
    /// seconds, and when the rain starts or stops; clients run the clock on in between.
    Sky {
        seconds: f32,
        raining: bool,
    },
    /// Someone said something to everyone.
    Chat {
        from: String,
        text: String,
    },
    /// The server tells this player something: the answer to a command, a warning, a mute.
    Notice {
        text: String,
    },
    /// The player's party, sent whenever it changes; no members means no party.
    Party {
        leader: EntityId,
        members: Vec<EntityId>,
    },
    /// A party member said something to the party.
    PartyChat {
        from: String,
        text: String,
    },
    /// The highest characters, best first. Sent on joining and whenever it changes.
    Leaderboard {
        entries: Vec<LeaderboardEntry>,
    },
}

pub fn encode<T: Serialize>(msg: &T) -> Vec<u8> {
    rmp_serde::to_vec_named(msg).expect("protocol messages always serialise")
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, rmp_serde::decode::Error> {
    rmp_serde::from_slice(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_msg_round_trips() {
        let msg = ClientMsg::Input { seq: 7, move_x: 1.0, move_z: -0.5, aim_x: 0.0, aim_z: 1.0, action: Action::None };
        assert_eq!(decode::<ClientMsg>(&encode(&msg)).unwrap(), msg);
    }

    #[test]
    fn server_msg_round_trips() {
        let msg = ServerMsg::Snapshot {
            tick: 3,
            last_input_seq: 9,
            you: SelfState {
                resource: 0.0,
                cooldowns: [0.0; 5],
                speed_factor: 1.0,
                level: 1,
                xp: 0,
                xp_next: 100,
                potion_cooldown: 0.0,
                action_seq: 0,
            },
            entities: vec![EntityState { id: 1, x: 1.5, z: -2.0, facing: 0.3, moving: true, hp: 1, flags: 0 }],
        };
        assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
    }

    #[test]
    fn log_round_trips() {
        let killer = LogName { name: "Ada".into(), kind: LogNameKind::Player };
        let victim = LogName { name: "Skeleton Minion".into(), kind: LogNameKind::Monster };
        let msg = ServerMsg::Log { entries: vec![LogEntry::Kill { killer, victim }] };
        assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
    }

    #[test]
    fn encoding_uses_named_fields_and_type_tag() {
        let bytes = encode(&ClientMsg::Input {
            seq: 1,
            move_x: 0.0,
            move_z: 0.0,
            aim_x: 0.0,
            aim_z: 1.0,
            action: Action::None,
        });
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("type") && text.contains("Input") && text.contains("move_x"));
    }

    #[test]
    fn integers_are_accepted_for_float_fields() {
        // JavaScript encodes whole numbers such as 1 as MessagePack integers.
        #[derive(serde::Serialize)]
        struct JsInput {
            r#type: &'static str,
            seq: u32,
            move_x: i32,
            move_z: i32,
            aim_x: i32,
            aim_z: i32,
            action: &'static str,
        }
        let js = JsInput { r#type: "Input", seq: 1, move_x: 1, move_z: 0, aim_x: 0, aim_z: 1, action: "None" };
        let bytes = rmp_serde::to_vec_named(&js).unwrap();
        let msg: ClientMsg = decode(&bytes).unwrap();
        assert_eq!(
            msg,
            ClientMsg::Input { seq: 1, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action: Action::None }
        );
    }

    #[test]
    fn garbage_fails_to_decode() {
        assert!(decode::<ClientMsg>(&[0xff, 0x00, 0x13]).is_err());
    }

    fn sample_world() -> WorldData {
        WorldData {
            radius: 250.0,
            grid_size: 2,
            cell: 2.0,
            origin: -1.0,
            min_height: -3.0,
            max_height: 4.0,
            heights: vec![200; 1000],
            creeks: vec![vec![[0.0, 1.0], [2.0, 3.0]]],
            wade_half_width: 3.5,
            wade_speed_factor: 0.55,
            water_half_width: 4.2,
            water_above_bed: 0.95,
            player_radius: 0.5,
            models: vec![ModelDef { name: "crypt".into(), fade: true }],
            placements: vec![Placement { model: 0, x: 1.0, z: 2.0, rot: 0.5, scale: 1.0, collider: 4.2 }],
            tavern: TavernData {
                x: 0.0,
                z: 1000.0,
                half_width: 10.0,
                half_depth: 8.0,
                wall: 0.5,
                entrance: Doorway { x: -1.1, z: -21.1, radius: 1.2, to_x: 0.0, to_z: 995.5, to_facing: 0.0 },
                exit: Doorway { x: 0.0, z: 993.2, radius: 1.2, to_x: -1.1, to_z: -18.0, to_facing: 0.0 },
                innkeeper_x: -2.0,
                innkeeper_z: 1006.3,
                innkeeper_facing: 3.0,
            },
            crypt: CryptData {
                x: 2000.0,
                z: 0.0,
                spacing: 200.0,
                columns: 4,
                rooms: 8,
                half_width: 10.0,
                half_depth: 14.0,
                wall: 0.5,
                entrance: Doorway { x: 105.0, z: -109.2, radius: 1.2, to_x: 105.0, to_z: -106.0, to_facing: 0.0 },
                exit: Doorway { x: 2000.0, z: -12.8, radius: 1.2, to_x: 105.0, to_z: -106.0, to_facing: 0.0 },
            },
            bridges: vec![Bridge {
                model: 0,
                x: 1.0,
                z: 2.0,
                rot: 0.5,
                model_rot: -0.02,
                scale: 6.0,
                half_length: 5.4,
                half_width: 0.7,
                base: 1.0,
                rise: 1.2,
            }],
            day: DayLengths { dawn: 180.0, day: 720.0, dusk: 180.0, night: 360.0 },
            zones: vec![ZoneInfo { kind: ZoneKind::Village, x: 0.0, z: 0.0, radius: 40.0 }],
        }
    }

    #[test]
    fn world_msg_round_trips() {
        let msg = ServerMsg::World { world: Box::new(sample_world()) };
        assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
    }

    #[test]
    fn heights_are_encoded_as_binary_not_as_an_integer_array() {
        // 1000 bytes of value 200 take 2000 bytes as an integer array but about 1000 as bin.
        let with = encode(&ServerMsg::World { world: Box::new(sample_world()) }).len();
        let without =
            encode(&ServerMsg::World { world: Box::new(WorldData { heights: Vec::new(), ..sample_world() }) }).len();
        assert!(with - without < 1100, "the heights took {} bytes", with - without);
    }

    #[test]
    fn class_and_gender_names_round_trip() {
        for class in ClassId::ALL {
            assert_eq!(ClassId::from_name(class.name()), Some(class));
        }
        for gender in Gender::ALL {
            assert_eq!(Gender::from_name(gender.name()), Some(gender));
        }
        assert_eq!(ClassId::Mage.name(), "Mage");
        assert_eq!(ClassId::from_name("mage"), None);
        assert_eq!(Gender::from_name(""), None);
    }

    #[test]
    fn character_json_uses_the_same_names() {
        let character = Character {
            name: "Ada".into(),
            gender: Gender::She,
            appearance: Appearance { class: ClassId::Mage, color_scheme: 2, show_headgear: true, show_back: false },
        };
        let json = serde_json::to_value(&character).unwrap();
        assert_eq!(json["gender"], "She");
        assert_eq!(json["appearance"]["class"], "Mage");
        assert_eq!(serde_json::from_value::<Character>(json).unwrap(), character);
    }

    #[test]
    fn kit_entries_carry_motion_and_volleys_tagged_by_type() {
        let blink = SkillInfo {
            name: "Blink".into(),
            cost: 20.0,
            cooldown: 8.0,
            unlock_level: 6,
            windup: 0.0,
            lock: 0.15,
            lock_move: 1.0,
            anim: Anim::Cast,
            heavy: false,
            area: None,
            motion: Some(Motion::Teleport { distance: 9.0 }),
            volley: None,
        };
        let fan = SkillInfo {
            name: "Knife Fan".into(),
            motion: None,
            volley: Some(Volley { kind: ProjectileKind::Knife, count: 5, spread: 0.44, speed: 24.0, range: 12.0 }),
            ..blink.clone()
        };
        let msg = ServerMsg::Welcome {
            your_id: 1,
            tick_rate: 20,
            player_speed: 7.0,
            max_resource: 100.0,
            kit: vec![blink, fan],
            items: vec![],
            pvp: PvpRules { min_level: 5, max_gap: 10 },
        };
        assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
        let dash = serde_json::to_value(Motion::Dash { distance: 5.0, duration: 0.25 }).unwrap();
        assert_eq!(dash["type"], "Dash");
    }

    #[test]
    fn events_round_trip() {
        let msg = ServerMsg::Events {
            events: vec![
                Event::Action {
                    id: 1,
                    anim: Anim::Slash,
                    skill: SkillRef::Class { class: ClassId::Knight, slot: 0 },
                    windup: 0.25,
                    lock: 0.45,
                    area: Some(Area::Arc { range: 3.0, half_angle: 0.96 }),
                    dir_x: 0.0,
                    dir_z: 1.0,
                },
                Event::Action {
                    id: 5,
                    anim: Anim::Spin,
                    skill: SkillRef::Monster { kind: MonsterKind::SkeletonGolem, special: true },
                    windup: 0.8,
                    lock: 1.2,
                    area: Some(Area::Circle { radius: 5.0 }),
                    dir_x: 1.0,
                    dir_z: 0.0,
                },
                Event::Damage {
                    target: 2,
                    attacker: Some(1),
                    source: Some(SkillRef::Class { class: ClassId::Knight, slot: 0 }),
                    flags: HIT_HEAVY | HIT_BLOCKED,
                    amount: 14,
                    x: 1.0,
                    z: 2.0,
                },
                Event::Damage { target: 2, attacker: None, source: None, flags: 0, amount: 3, x: 1.0, z: 2.0 },
                Event::Healed { target: 2, amount: 9, x: 1.0, z: 2.0 },
                Event::Died { id: 2, killer: Some(1) },
                Event::Died { id: 3, killer: None },
                Event::Shot {
                    id: 9,
                    owner: 1,
                    kind: ProjectileKind::Fireball,
                    x: 0.0,
                    z: 0.0,
                    dir_x: 0.0,
                    dir_z: 1.0,
                    speed: 18.0,
                    range: 26.0,
                },
                Event::ShotEnded { id: 9, x: 0.0, z: 5.0, burst: 3.0 },
                Event::Burst {
                    owner: 1,
                    source: SkillRef::Class { class: ClassId::Knight, slot: 2 },
                    x: 0.0,
                    z: 0.0,
                    radius: 3.6,
                },
                Event::Deployed { id: 4, kind: DeployableKind::Turret, x: 1.0, z: 1.0 },
            ],
        };
        assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
    }

    #[test]
    fn input_carries_an_action_named_like_the_enum() {
        let msg = ClientMsg::Input { seq: 3, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action: Action::Skill2 };
        let bytes = encode(&msg);
        assert!(String::from_utf8_lossy(&bytes).contains("Skill2"));
        assert_eq!(decode::<ClientMsg>(&bytes).unwrap(), msg);
        assert_eq!(Action::default(), Action::None);
    }

    #[test]
    fn snapshot_carries_the_players_own_state() {
        let msg = ServerMsg::Snapshot {
            tick: 1,
            last_input_seq: 2,
            you: SelfState {
                resource: 55.5,
                cooldowns: [0.0, 1.5, 0.0, 9.0, 0.25],
                speed_factor: 0.5,
                level: 1,
                xp: 0,
                xp_next: 100,
                potion_cooldown: 0.0,
                action_seq: 4,
            },
            entities: vec![EntityState {
                id: 1,
                x: 0.0,
                z: 0.0,
                facing: 0.0,
                moving: false,
                hp: 90,
                flags: FLAG_DEAD | FLAG_PROTECTED,
            }],
        };
        assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
    }

    #[test]
    fn spawned_monsters_and_players_round_trip() {
        let rogue = Appearance { class: ClassId::Rogue, color_scheme: 1, show_headgear: false, show_back: true };
        for body in [Body::Monster { kind: MonsterKind::SkeletonGolem }, Body::Player { appearance: rogue }] {
            let info = EntityInfo {
                id: 9,
                name: "Skeleton Golem".into(),
                body,
                level: 12,
                max_hp: 1060,
                weapon: None,
                offhand: None,
            };
            let msg = ServerMsg::Spawned { info };
            assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
        }
    }

    #[test]
    fn bodies_are_tagged_by_type_and_monsters_go_by_name() {
        let bytes = encode(&Body::Monster { kind: MonsterKind::OrcBrute });
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("type") && text.contains("Monster") && text.contains("OrcBrute"));
        assert_eq!(MonsterKind::ALL.len(), 11);
        assert_eq!(MonsterKind::ALL[0], MonsterKind::SkeletonMinion);
        assert_eq!(MonsterKind::ALL[10], MonsterKind::BlackKnight);
    }

    #[test]
    fn inventory_and_catalogue_round_trip() {
        let sword = ItemInfo {
            id: 3,
            name: "Knight's Blade".into(),
            model: "sword_A".into(),
            rarity: Rarity::Rare,
            slot: Some(EquipSlot::Weapon),
            class: Some(ClassId::Knight),
            potion: None,
            max_stack: 1,
            value: 40,
            price: Some(80),
            effect: "+15% damage".into(),
        };
        let mut slots = vec![None; INVENTORY_SLOTS];
        slots[2] = Some(ItemStack { item: 50, count: 4 });
        let inventory = InventoryView {
            gold: 1234,
            slots,
            weapon: Some(3),
            offhand: None,
            trinket: Some(44),
            talents: vec![Some(Talent::Focus), None],
        };
        for msg in [
            ServerMsg::Inventory { inventory },
            ServerMsg::Welcome {
                your_id: 1,
                tick_rate: 20,
                player_speed: 7.0,
                max_resource: 100.0,
                kit: vec![SkillInfo {
                    name: "Slash".into(),
                    cost: 0.0,
                    cooldown: 0.7,
                    unlock_level: 1,
                    windup: 0.25,
                    lock: 0.45,
                    lock_move: 0.4,
                    anim: Anim::Slash,
                    heavy: false,
                    area: None,
                    motion: None,
                    volley: None,
                }],
                items: vec![sword],
                pvp: PvpRules { min_level: 1, max_gap: u32::MAX },
            },
            ServerMsg::Notice { text: "You are muted.".into() },
            ServerMsg::Party { leader: 3, members: vec![3, 9] },
            ServerMsg::PartyChat { from: "Ada".into(), text: "left!".into() },
        ] {
            assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
        }
    }

    #[test]
    fn orders_round_trip_and_are_named_like_the_enum() {
        for msg in [
            ClientMsg::PickUp,
            ClientMsg::Equip { slot: 3 },
            ClientMsg::Unequip { slot: EquipSlot::OffHand },
            ClientMsg::DropItem { slot: 15 },
            ClientMsg::UsePotion { kind: PotionKind::Health },
            ClientMsg::Buy { item: 4 },
            ClientMsg::Sell { slot: 2 },
            ClientMsg::LeaveGame,
        ] {
            assert_eq!(decode::<ClientMsg>(&encode(&msg)).unwrap(), msg);
        }
        assert!(String::from_utf8_lossy(&encode(&ClientMsg::PickUp)).contains("PickUp"));
    }

    #[test]
    fn drops_level_ups_and_changes_round_trip() {
        let info = EntityInfo {
            id: 5,
            name: "Ada".into(),
            body: Body::Player {
                appearance: Appearance { class: ClassId::Mage, color_scheme: 0, show_headgear: true, show_back: true },
            },
            level: 7,
            max_hp: 120,
            weapon: Some(30),
            offhand: None,
        };
        for msg in [
            ServerMsg::Events {
                events: vec![
                    Event::LevelUp { id: 5, level: 7 },
                    Event::Aggro { id: 9, target: 5 },
                    Event::Dropped { id: 9, x: 1.0, z: 2.0, gold: 37, item: None, count: 0 },
                    Event::Dropped { id: 10, x: 1.5, z: 2.0, gold: 0, item: Some(12), count: 2 },
                    Event::DropGone { id: 9 },
                    Event::Champion { id: 12, kind: MonsterKind::BlackKnight, x: 1.5, z: -2.0 },
                ],
            },
            ServerMsg::Changed { info },
        ] {
            assert_eq!(decode::<ServerMsg>(&encode(&msg)).unwrap(), msg);
        }
    }
}
