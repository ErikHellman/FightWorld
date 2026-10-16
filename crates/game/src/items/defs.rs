use fightworld_protocol::{ClassId, EquipSlot, ItemId, ItemInfo, PotionKind, Rarity};

/// The innkeeper sells for this many times what they pay.
pub const SHOP_MARKUP: u32 = 2;

/// What wearing an item adds.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Bonus {
    /// Extra share of damage: 0.15 is +15%.
    pub damage: f32,
    pub health: f32,
    /// Extra resource per second.
    pub regen: f32,
}

impl Bonus {
    pub fn plus(self, other: Bonus) -> Bonus {
        Bonus {
            damage: self.damage + other.damage,
            health: self.health + other.health,
            regen: self.regen + other.regen,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ItemKind {
    /// Worn in `slot`; `class` is the only class that may wear it, `None` for anyone.
    Gear { slot: EquipSlot, class: Option<ClassId>, bonus: Bonus },
    /// Restores `amount` health or resource.
    Potion { kind: PotionKind, amount: f32 },
    /// Worth gold and nothing else.
    Valuable,
}

#[derive(Debug, PartialEq)]
pub struct ItemDef {
    /// Names the item in saves. Never rename or reuse one.
    pub key: &'static str,
    pub name: &'static str,
    /// Asset manifest model.
    pub model: &'static str,
    pub rarity: Rarity,
    pub kind: ItemKind,
    /// Gold an innkeeper pays for one; they sell for `SHOP_MARKUP` times this.
    pub value: u32,
}

impl ItemDef {
    pub fn max_stack(&self) -> u8 {
        match self.kind {
            ItemKind::Gear { .. } => 1,
            ItemKind::Potion { .. } | ItemKind::Valuable => 5,
        }
    }

    /// What the innkeeper asks for one, if they sell it: potions short of the huge ones, and common
    /// and rare class gear. They pay `value`, half of it, for anything.
    pub fn price(&self) -> Option<u32> {
        let stocked = match self.kind {
            ItemKind::Potion { .. } | ItemKind::Gear { class: Some(_), .. } => {
                matches!(self.rarity, Rarity::Common | Rarity::Rare)
            }
            _ => false,
        };
        stocked.then_some(self.value * SHOP_MARKUP)
    }

    pub fn slot(&self) -> Option<EquipSlot> {
        match self.kind {
            ItemKind::Gear { slot, .. } => Some(slot),
            _ => None,
        }
    }

    pub fn bonus(&self) -> Bonus {
        match self.kind {
            ItemKind::Gear { bonus, .. } => bonus,
            _ => Bonus::default(),
        }
    }

    pub fn wearable_by(&self, class: ClassId) -> bool {
        matches!(self.kind, ItemKind::Gear { class: allowed, .. } if allowed.is_none_or(|c| c == class))
    }

    /// What it does, in a few words.
    fn effect(&self) -> String {
        match self.kind {
            ItemKind::Gear { bonus, .. } => {
                let mut parts = Vec::new();
                if bonus.damage > 0.0 {
                    parts.push(format!("+{}% damage", (bonus.damage * 100.0).round()));
                }
                if bonus.health > 0.0 {
                    parts.push(format!("+{} health", bonus.health.round()));
                }
                if bonus.regen > 0.0 {
                    parts.push(format!("+{} resource/s", bonus.regen));
                }
                if parts.is_empty() { "Standard issue".to_string() } else { parts.join(", ") }
            }
            ItemKind::Potion { kind: PotionKind::Health, amount } => format!("Restores {amount} health"),
            ItemKind::Potion { kind: PotionKind::Resource, amount } => format!("Restores {amount} resource"),
            ItemKind::Valuable => "Worth selling".to_string(),
        }
    }

    pub fn info(&self, id: ItemId) -> ItemInfo {
        let (slot, class, potion) = match self.kind {
            ItemKind::Gear { slot, class, .. } => (Some(slot), class, None),
            ItemKind::Potion { kind, .. } => (None, None, Some(kind)),
            ItemKind::Valuable => (None, None, None),
        };
        ItemInfo {
            id,
            name: self.name.to_string(),
            model: self.model.to_string(),
            rarity: self.rarity,
            slot,
            class,
            potion,
            max_stack: self.max_stack(),
            value: self.value,
            price: self.price(),
            effect: self.effect(),
        }
    }
}

const fn gear_value(rarity: Rarity) -> u32 {
    match rarity {
        Rarity::Common => 10,
        Rarity::Rare => 150,
        Rarity::Epic => 300,
        Rarity::Legendary => 600,
    }
}

/// A class weapon: Rare and Epic ones hit harder.
const fn weapon(key: &'static str, name: &'static str, model: &'static str, class: ClassId, rarity: Rarity) -> ItemDef {
    let damage = match rarity {
        Rarity::Common => 0.0,
        Rarity::Rare => 0.15,
        Rarity::Epic => 0.3,
        Rarity::Legendary => 0.45,
    };
    // A legendary weapon also steadies its wielder.
    let health = if matches!(rarity, Rarity::Legendary) { 25.0 } else { 0.0 };
    let bonus = Bonus { damage, health, regen: 0.0 };
    ItemDef {
        key,
        name,
        model,
        rarity,
        kind: ItemKind::Gear { slot: EquipSlot::Weapon, class: Some(class), bonus },
        value: gear_value(rarity),
    }
}

/// A class off-hand: Rare and Epic ones add health and resource regeneration.
const fn offhand(
    key: &'static str,
    name: &'static str,
    model: &'static str,
    class: ClassId,
    rarity: Rarity,
) -> ItemDef {
    let bonus = match rarity {
        Rarity::Common => Bonus { damage: 0.0, health: 0.0, regen: 0.0 },
        Rarity::Rare => Bonus { damage: 0.0, health: 20.0, regen: 1.0 },
        Rarity::Epic => Bonus { damage: 0.0, health: 40.0, regen: 2.0 },
        Rarity::Legendary => Bonus { damage: 0.0, health: 60.0, regen: 3.0 },
    };
    ItemDef {
        key,
        name,
        model,
        rarity,
        kind: ItemKind::Gear { slot: EquipSlot::OffHand, class: Some(class), bonus },
        value: gear_value(rarity),
    }
}

const fn trinket(
    key: &'static str,
    name: &'static str,
    model: &'static str,
    rarity: Rarity,
    bonus: Bonus,
    value: u32,
) -> ItemDef {
    ItemDef { key, name, model, rarity, kind: ItemKind::Gear { slot: EquipSlot::Trinket, class: None, bonus }, value }
}

const fn potion(
    key: &'static str,
    name: &'static str,
    model: &'static str,
    kind: PotionKind,
    amount: f32,
    rarity: Rarity,
    value: u32,
) -> ItemDef {
    ItemDef { key, name, model, rarity, kind: ItemKind::Potion { kind, amount }, value }
}

const fn valuable(key: &'static str, name: &'static str, model: &'static str, rarity: Rarity, value: u32) -> ItemDef {
    ItemDef { key, name, model, rarity, kind: ItemKind::Valuable, value }
}

use ClassId::{Barbarian, Druid, Engineer, Knight, Mage, Ranger, Rogue};
use PotionKind::{Health, Resource};
use Rarity::{Common, Epic, Legendary, Rare};

/// Every item. An item's id is its index here; saves use `key`, so entries may be added anywhere.
pub static ITEMS: [ItemDef; 67] = [
    weapon("knight_sword", "Sword", "sword_1handed", Knight, Common),
    weapon("knight_blade", "Knight's Blade", "sword_A", Knight, Rare),
    weapon("dawnblade", "Dawnblade", "sword_E", Knight, Epic),
    offhand("round_shield", "Round Shield", "shield_round", Knight, Common),
    offhand("tower_shield", "Tower Shield", "shield_square", Knight, Rare),
    offhand("spiked_shield", "Spiked Shield", "shield_spikes", Knight, Epic),
    weapon("barbarian_axe", "Axe", "axe_1handed", Barbarian, Common),
    weapon("war_axe", "War Axe", "axe_A", Barbarian, Rare),
    weapon("skullsplitter", "Skullsplitter", "axe_C", Barbarian, Epic),
    offhand("hand_axe", "Hand Axe", "axe_1handed", Barbarian, Common),
    offhand("twin_axe", "Twin Axe", "axe_B", Barbarian, Rare),
    offhand("raiders_axe", "Raider's Axe", "axe_D", Barbarian, Epic),
    weapon("rogue_dagger", "Dagger", "dagger", Rogue, Common),
    weapon("fang", "Fang", "dagger_A", Rogue, Rare),
    weapon("nightblade", "Nightblade", "dagger_C", Rogue, Epic),
    offhand("smoke_bomb", "Smoke Bomb", "smokebomb", Rogue, Common),
    offhand("thick_smoke_bomb", "Thick Smoke Bomb", "smokebomb", Rogue, Rare),
    offhand("shadow_bomb", "Shadow Bomb", "smokebomb", Rogue, Epic),
    weapon("ranger_bow", "Bow", "bow_withString", Ranger, Common),
    weapon("hunters_bow", "Hunter's Bow", "bow_A_withString", Ranger, Rare),
    weapon("longbow", "Longbow", "bow_C_withString", Ranger, Epic),
    offhand("quiver", "Quiver", "quiver", Ranger, Common),
    offhand("full_quiver", "Full Quiver", "quiver", Ranger, Rare),
    offhand("elven_quiver", "Elven Quiver", "quiver", Ranger, Epic),
    weapon("blunderbuss", "Blunderbuss", "shotgun", Engineer, Common),
    weapon("scattergun", "Scattergun", "shotgun", Engineer, Rare),
    weapon("thunderer", "Thunderer", "shotgun", Engineer, Epic),
    offhand("wrench", "Wrench", "engineer_Wrench", Engineer, Common),
    offhand("hammer", "Hammer", "hammer_A", Engineer, Rare),
    offhand("sledge", "Sledge", "hammer_B", Engineer, Epic),
    weapon("mage_staff", "Staff", "staff", Mage, Common),
    weapon("oak_staff", "Oak Staff", "staff_A", Mage, Rare),
    weapon("archstaff", "Archstaff", "staff_C", Mage, Epic),
    offhand("spellbook", "Spellbook", "spellbook_open", Mage, Common),
    offhand("tome", "Tome", "spellbook_closed", Mage, Rare),
    offhand("grimoire", "Grimoire", "spellbook_open", Mage, Epic),
    weapon("druid_staff", "Druid Staff", "druid_staff", Druid, Common),
    weapon("thornwood_staff", "Thornwood Staff", "staff_B", Druid, Rare),
    weapon("elder_staff", "Elder Staff", "staff_D", Druid, Epic),
    offhand("herb_flask", "Herb Flask", "potion_small_green", Druid, Common),
    offhand("herbal_draught", "Herbal Draught", "potion_medium_green", Druid, Rare),
    offhand("verdant_flask", "Verdant Flask", "potion_large_green", Druid, Epic),
    trinket("iron_key", "Iron Key", "key", Common, Bonus { damage: 0.0, health: 10.0, regen: 0.0 }, 15),
    trinket("lucky_coin", "Lucky Coin", "coin", Rare, Bonus { damage: 0.0, health: 0.0, regen: 2.0 }, 50),
    trinket("golden_key", "Golden Key", "key_gold", Epic, Bonus { damage: 0.1, health: 15.0, regen: 0.0 }, 150),
    potion("small_health_potion", "Small Health Potion", "potion_small_red", Health, 25.0, Common, 5),
    potion("health_potion", "Health Potion", "potion_medium_red", Health, 50.0, Common, 10),
    potion("large_health_potion", "Large Health Potion", "potion_large_red", Health, 90.0, Rare, 20),
    potion("huge_health_potion", "Huge Health Potion", "potion_huge_red", Health, 150.0, Epic, 40),
    potion("small_resource_potion", "Small Resource Potion", "potion_small_blue", Resource, 20.0, Common, 5),
    potion("resource_potion", "Resource Potion", "potion_medium_blue", Resource, 40.0, Common, 10),
    potion("large_resource_potion", "Large Resource Potion", "potion_large_blue", Resource, 70.0, Rare, 20),
    potion("huge_resource_potion", "Huge Resource Potion", "potion_huge_blue", Resource, 100.0, Epic, 40),
    valuable("copper_bar", "Copper Bar", "Copper_Bar", Common, 15),
    valuable("silver_bar", "Silver Bar", "Silver_Bar", Common, 30),
    valuable("small_gem", "Small Gem", "Gem_Small", Common, 25),
    valuable("gold_bar", "Gold Bar", "Gold_Bar", Rare, 60),
    valuable("gem", "Gem", "Gem_Medium", Rare, 50),
    valuable("large_gem", "Large Gem", "Gem_Large", Epic, 100),
    weapon("oathkeeper", "Oathkeeper", "sword_E", Knight, Legendary),
    weapon("worldbreaker", "Worldbreaker", "axe_D", Barbarian, Legendary),
    weapon("whisper", "Whisper", "dagger_C", Rogue, Legendary),
    weapon("starfall_bow", "Starfall Bow", "bow_C_withString", Ranger, Legendary),
    weapon("dragons_breath", "Dragon's Breath", "shotgun", Engineer, Legendary),
    weapon("staff_of_ages", "Staff of Ages", "staff_C", Mage, Legendary),
    weapon("heartwood", "Heartwood", "staff_D", Druid, Legendary),
    trinket(
        "golem_heart",
        "Golem Heart",
        "Gem_Large",
        Legendary,
        Bonus { damage: 0.15, health: 30.0, regen: 2.0 },
        400,
    ),
];

/// Chance that one of a boss's item rolls is a legendary instead.
pub const LEGENDARY_CHANCE: f32 = 0.04;

pub fn item(id: ItemId) -> Option<&'static ItemDef> {
    ITEMS.get(usize::from(id))
}

pub fn find(key: &str) -> Option<ItemId> {
    ITEMS.iter().position(|d| d.key == key).map(|i| i as ItemId)
}

/// Every item as clients see it, in id order.
pub fn catalog() -> Vec<ItemInfo> {
    ITEMS.iter().enumerate().map(|(i, d)| d.info(i as ItemId)).collect()
}

/// The class item for a slot and rarity.
pub fn gear(class: ClassId, slot: EquipSlot, rarity: Rarity) -> Option<ItemId> {
    ITEMS
        .iter()
        .position(|d| {
            d.rarity == rarity
                && matches!(d.kind, ItemKind::Gear { slot: s, class: Some(c), .. } if s == slot && c == class)
        })
        .map(|i| i as ItemId)
}

/// The weapon a character starts with, and gets back after losing theirs.
pub fn starter_weapon(class: ClassId) -> ItemId {
    gear(class, EquipSlot::Weapon, Rarity::Common).expect("every class has a common weapon")
}

/// The off-hand a character starts with.
pub fn starter_offhand(class: ClassId) -> ItemId {
    gear(class, EquipSlot::OffHand, Rarity::Common).expect("every class has a common off-hand")
}
