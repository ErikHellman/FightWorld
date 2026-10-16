use std::collections::BTreeSet;

use fightworld_game::items::defs::{
    ITEMS, ItemKind, SHOP_MARKUP, catalog, find, gear, item, starter_offhand, starter_weapon,
};
use fightworld_game::items::inventory::Inventory;
use fightworld_game::items::loot::{death_losses, monster_loot, roll_item};
use fightworld_game::monsters::defs::LootTier;
use fightworld_game::rng::Rng;
use fightworld_protocol::{ClassId, EquipSlot, INVENTORY_SLOTS, ItemStack, PotionKind, Rarity};

fn id(key: &str) -> u16 {
    find(key).unwrap_or_else(|| panic!("no item {key}"))
}

#[test]
fn the_catalogue_is_complete_and_consistent() {
    let keys: BTreeSet<&str> = ITEMS.iter().map(|d| d.key).collect();
    assert_eq!(keys.len(), ITEMS.len(), "item keys are unique");
    for (i, info) in catalog().iter().enumerate() {
        assert_eq!(info.id as usize, i);
        assert_eq!(find(ITEMS[i].key), Some(info.id));
    }
    for class in ClassId::ALL {
        for slot in [EquipSlot::Weapon, EquipSlot::OffHand] {
            for rarity in [Rarity::Common, Rarity::Rare, Rarity::Epic] {
                let g = gear(class, slot, rarity).unwrap_or_else(|| panic!("{class:?} {slot:?} {rarity:?}"));
                assert!(item(g).unwrap().wearable_by(class));
            }
        }
        let starter = item(starter_weapon(class)).unwrap();
        assert_eq!((starter.rarity, starter.slot()), (Rarity::Common, Some(EquipSlot::Weapon)));
        assert!(starter.wearable_by(class));
        assert_eq!(starter.bonus(), Default::default(), "common gear is the baseline");
        assert!(item(starter_offhand(class)).unwrap().wearable_by(class));
    }
    let potion = item(id("health_potion")).unwrap();
    assert_eq!((potion.max_stack(), item(id("knight_sword")).unwrap().max_stack()), (5, 1));
    assert!(matches!(potion.kind, ItemKind::Potion { kind: PotionKind::Health, .. }));
    assert!(item(id("golden_key")).unwrap().wearable_by(ClassId::Druid), "anyone may wear a trinket");
    assert!(!item(id("knight_sword")).unwrap().wearable_by(ClassId::Mage));
    assert!(!potion.wearable_by(ClassId::Mage));
    assert_eq!(item(9999), None);
    assert_eq!(catalog()[id("knight_blade") as usize].effect, "+15% damage");
}

#[test]
fn bags_fill_stacks_first_and_report_what_does_not_fit() {
    let mut bag = Inventory::empty();
    assert_eq!(bag.add(id("health_potion"), 7), 0);
    assert_eq!(bag.slots[0], Some(ItemStack { item: id("health_potion"), count: 5 }));
    assert_eq!(bag.slots[1], Some(ItemStack { item: id("health_potion"), count: 2 }));
    assert_eq!(bag.add(id("health_potion"), 3), 0);
    assert_eq!(bag.slots[1].unwrap().count, 5);
    for _ in 2..INVENTORY_SLOTS {
        assert_eq!(bag.add(id("fang"), 1), 0);
    }
    assert_eq!(bag.add(id("fang"), 1), 1, "the bag is full");
    assert_eq!(bag.add(id("health_potion"), 1), 1, "and so are the potion stacks");
    assert_eq!(bag.add(9999, 2), 2, "unknown items never fit");
    assert_eq!(bag.count(id("health_potion")), 10);
    assert_eq!(bag.take(0), Some(ItemStack { item: id("health_potion"), count: 5 }));
    assert_eq!(bag.take(0), None);
    assert_eq!(bag.take(99), None);
    bag.add_gold(u32::MAX);
    bag.add_gold(5);
    assert_eq!(bag.gold, u32::MAX, "gold saturates");
}

#[test]
fn equipping_swaps_and_respects_class() {
    let mut bag = Inventory::starter(ClassId::Knight);
    assert_eq!(bag.weapon, Some(starter_weapon(ClassId::Knight)));
    bag.add(id("knight_blade"), 1);
    bag.add(id("oak_staff"), 1);
    bag.add(id("health_potion"), 1);
    assert!(bag.equip(0, ClassId::Knight));
    assert_eq!(bag.weapon, Some(id("knight_blade")));
    assert_eq!(
        bag.slots[0],
        Some(ItemStack { item: starter_weapon(ClassId::Knight), count: 1 }),
        "the old one takes its slot"
    );
    assert!(!bag.equip(1, ClassId::Knight), "a mage's staff");
    assert!(!bag.equip(2, ClassId::Knight), "a potion");
    assert!(!bag.equip(7, ClassId::Knight), "an empty slot");
    assert!(!bag.equip(200, ClassId::Knight), "no such slot");
    assert!((bag.bonus().damage - 0.15).abs() < 1e-6);
    assert!(bag.unequip(EquipSlot::Weapon));
    assert_eq!(bag.weapon, None);
    assert!(!bag.unequip(EquipSlot::Trinket), "nothing worn there");
}

#[test]
fn unequipping_needs_room() {
    let mut bag = Inventory::starter(ClassId::Mage);
    for _ in 0..INVENTORY_SLOTS {
        bag.add(id("copper_bar"), 5);
    }
    assert!(!bag.unequip(EquipSlot::OffHand));
    assert_eq!(bag.offhand, Some(starter_offhand(ClassId::Mage)));
}

#[test]
fn potions_are_drunk_from_the_first_stack_of_their_kind() {
    let mut bag = Inventory::empty();
    bag.add(id("small_resource_potion"), 1);
    bag.add(id("large_health_potion"), 2);
    bag.add(id("small_health_potion"), 1);
    assert_eq!(bag.take_potion(PotionKind::Health), Some(90.0));
    assert_eq!(bag.slots[1].unwrap().count, 1);
    assert_eq!(bag.take_potion(PotionKind::Health), Some(90.0));
    assert_eq!(bag.slots[1], None, "an emptied stack frees its slot");
    assert_eq!(bag.take_potion(PotionKind::Health), Some(25.0));
    assert_eq!(bag.take_potion(PotionKind::Health), None);
    assert_eq!(bag.take_potion(PotionKind::Resource), Some(20.0));
}

#[test]
fn death_costs_half_the_gold_half_the_bags_and_some_gear_but_never_the_starter_weapon() {
    let mut rng = Rng::new(7);
    for round in 0..200 {
        let mut bag = Inventory::starter(ClassId::Knight);
        bag.gold = 7;
        bag.weapon = Some(id("dawnblade"));
        bag.trinket = Some(id("iron_key"));
        for _ in 0..5 {
            bag.add(id("copper_bar"), 1);
            bag.add(id("fang"), 1);
        }
        let filled = bag.slots.iter().filter(|s| s.is_some()).count();
        let losses = death_losses(&mut rng, &mut bag, ClassId::Knight);
        assert_eq!((losses.gold, bag.gold), (3, 4));
        let lost_bags = filled - bag.slots.iter().filter(|s| s.is_some()).count();
        assert_eq!(lost_bags, filled.div_ceil(2), "round {round}");
        let worn_lost = losses.items.len() - lost_bags;
        assert!((1..=2).contains(&worn_lost), "round {round}: {worn_lost} worn items lost");
        assert!(bag.weapon.is_some(), "a lost weapon is replaced");
        if bag.weapon != Some(id("dawnblade")) {
            assert_eq!(bag.weapon, Some(starter_weapon(ClassId::Knight)));
        }
    }
    // Nothing to lose but the starter weapon: nothing is lost.
    let mut bare = Inventory::empty();
    bare.weapon = Some(starter_weapon(ClassId::Rogue));
    let losses = death_losses(&mut rng, &mut bare, ClassId::Rogue);
    assert_eq!((losses.gold, losses.items.len()), (0, 0));
    assert_eq!(bare.weapon, Some(starter_weapon(ClassId::Rogue)));
}

#[test]
fn monsters_drop_gold_by_level_and_bosses_drop_the_most() {
    let mut rng = Rng::new(11);
    for _ in 0..200 {
        let common = monster_loot(&mut rng, LootTier::Common, 10);
        assert!((10..=30).contains(&common.gold), "{}", common.gold);
        assert!(common.items.len() <= 1);
        let boss = monster_loot(&mut rng, LootTier::Boss, 10);
        assert_eq!(boss.items.len(), 4);
        assert!(boss.gold >= 100);
    }
}

#[test]
fn item_rolls_cover_every_category_and_rarity_follows_level() {
    let mut rng = Rng::new(5);
    let mut kinds = BTreeSet::new();
    let mut low_rarities = BTreeSet::new();
    let mut high_rarities = BTreeSet::new();
    for _ in 0..4000 {
        let low = item(roll_item(&mut rng, 1, false)).unwrap();
        kinds.insert(match low.kind {
            ItemKind::Gear { slot: EquipSlot::Trinket, .. } => "trinket",
            ItemKind::Gear { .. } => "gear",
            ItemKind::Potion { .. } => "potion",
            ItemKind::Valuable => "valuable",
        });
        if !matches!(low.kind, ItemKind::Potion { .. }) {
            low_rarities.insert(low.rarity);
        }
        high_rarities.insert(item(roll_item(&mut rng, 25, true)).unwrap().rarity);
    }
    assert_eq!(kinds.len(), 4, "{kinds:?}");
    assert!(!low_rarities.contains(&Rarity::Epic), "level 1 monsters drop no epics");
    assert!(high_rarities.contains(&Rarity::Epic));
}

#[test]
fn every_item_model_is_in_the_client_manifest() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../client/public/assets/manifest.json");
    let manifest = std::fs::read_to_string(path).expect("run node tools/import-assets/import.mjs");
    for model in ITEMS.iter().map(|d| d.model).chain(["coin_stack_small", "coin_stack_medium", "coin_stack_large"]) {
        assert!(manifest.contains(&format!("\"{model}\":")), "{model} missing from manifest");
    }
}

#[test]
fn the_innkeeper_stocks_everyday_potions_and_common_and_rare_class_gear() {
    for def in ITEMS.iter() {
        let stocked = match def.kind {
            ItemKind::Potion { .. } | ItemKind::Gear { class: Some(_), .. } => {
                matches!(def.rarity, Rarity::Common | Rarity::Rare)
            }
            _ => false,
        };
        assert_eq!(def.price(), stocked.then_some(def.value * SHOP_MARKUP), "{}", def.key);
    }
    for class in ClassId::ALL {
        for slot in [EquipSlot::Weapon, EquipSlot::OffHand] {
            for rarity in [Rarity::Common, Rarity::Rare] {
                let id = gear(class, slot, rarity).unwrap();
                assert!(catalog()[usize::from(id)].price.is_some(), "{class:?} {slot:?} {rarity:?}");
            }
        }
    }
}

#[test]
fn taking_one_leaves_the_rest_of_the_stack() {
    let mut bags = Inventory::empty();
    let gem = find("gem").unwrap();
    bags.add(gem, 2);
    assert_eq!(bags.take_one(0), Some(gem));
    assert_eq!(bags.count(gem), 1);
    assert_eq!(bags.take_one(0), Some(gem));
    assert_eq!(bags.slots[0], None);
    assert_eq!(bags.take_one(0), None);
    assert_eq!(bags.take_one(99), None);
}

#[test]
fn only_bosses_drop_legendaries_and_every_class_has_one() {
    for class in ClassId::ALL {
        assert!(gear(class, EquipSlot::Weapon, Rarity::Legendary).is_some(), "{class:?}");
    }
    let mut rng = Rng::new(9);
    let legendary = |id: fightworld_protocol::ItemId| catalog()[usize::from(id)].rarity == Rarity::Legendary;
    let from_commons = (0..5000).map(|_| roll_item(&mut rng, 30, false)).filter(|&id| legendary(id)).count();
    assert_eq!(from_commons, 0);
    let from_bosses = (0..5000).map(|_| roll_item(&mut rng, 30, true)).filter(|&id| legendary(id)).count();
    assert!((100..=300).contains(&from_bosses), "{from_bosses} in 5000 boss rolls");
}
