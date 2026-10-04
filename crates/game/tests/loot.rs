use fightworld_game::items::defs::{find, starter_offhand, starter_weapon};
use fightworld_game::map::WorldMap;
use fightworld_game::world::{DROP_SECONDS, MoveInput, Order, POTION_COOLDOWN, World};
use fightworld_protocol::{
    Action, Appearance, ClassId, EntityId, EntityState, EquipSlot, Event, INVENTORY_SLOTS, InventoryView, ItemStack,
    MonsterKind, PotionKind, SkillRef,
};

fn world() -> World {
    World::new(WorldMap::empty(250.0))
}

fn join(w: &mut World, class: ClassId, x: f32, z: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.place(id, x, z, 0.0);
    w.end_protection(id);
    id
}

fn id(key: &str) -> u16 {
    find(key).unwrap()
}

fn state(w: &World, id: EntityId) -> EntityState {
    w.states().into_iter().find(|s| s.id == id).unwrap()
}

fn bag(w: &World, id: EntityId) -> InventoryView {
    w.inventory(id).unwrap()
}

/// (drop id, x, z, gold, item, count) of every `Dropped` event.
fn dropped(events: &[Event]) -> Vec<(u32, f32, f32, u32, Option<u16>, u8)> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Dropped { id, x, z, gold, item, count } => Some((id, x, z, gold, item, count)),
            _ => None,
        })
        .collect()
}

#[test]
fn slain_monsters_leave_gold_at_the_body_and_bosses_leave_more() {
    let mut w = world();
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 10.0, 0.0, 5);
    let golem = w.add_monster(MonsterKind::SkeletonGolem, 40.0, 0.0, 5);
    w.drain_events();
    w.strike(minion, 1e6);
    let drops = dropped(&w.drain_events());
    let gold: Vec<_> = drops.iter().filter(|d| d.3 > 0).collect();
    assert_eq!(gold.len(), 1);
    assert_eq!((gold[0].1, gold[0].2), (10.0, 0.0));
    w.strike(golem, 1e6);
    let boss = dropped(&w.drain_events());
    assert_eq!(boss.iter().filter(|d| d.4.is_some()).count(), 4);
    for d in boss.iter().filter(|d| d.4.is_some()) {
        assert!((d.1 - 40.0).hypot(d.2) <= 1.5, "items lie around the body");
    }
    assert_eq!(dropped(&w.drop_events()).len(), drops.len() + boss.len(), "joiners are told what lies about");
}

#[test]
fn picking_up_takes_the_nearest_drop_within_reach() {
    let mut w = world();
    let me = join(&mut w, ClassId::Knight, 0.0, 0.0);
    let them = join(&mut w, ClassId::Knight, 30.0, 0.0);
    w.give_gold(them, 41);
    w.give(them, id("gem"), 1);
    w.order(them, Order::Drop(0));
    w.drain_events();
    w.order(me, Order::PickUp);
    assert_eq!(bag(&w, me).slots[0], None, "too far away");
    w.place(me, 29.0, 0.0, 0.0);
    w.order(me, Order::PickUp);
    assert_eq!(bag(&w, me).slots[0], Some(ItemStack { item: id("gem"), count: 1 }));
    assert_eq!(bag(&w, them).slots[0], None);
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::DropGone { .. })));
    let changed: Vec<EntityId> = w.drain_inventories().into_iter().map(|(id, _)| id).collect();
    assert!(changed.contains(&me) && changed.contains(&them));
}

#[test]
fn a_full_bag_leaves_items_on_the_ground() {
    let mut w = world();
    let me = join(&mut w, ClassId::Rogue, 0.0, 0.0);
    w.give(me, id("small_gem"), 1);
    w.order(me, Order::Drop(0));
    for _ in 0..INVENTORY_SLOTS {
        w.give(me, id("copper_bar"), 5);
    }
    w.drain_events();
    w.order(me, Order::PickUp);
    assert!(!w.drain_events().iter().any(|e| matches!(e, Event::DropGone { .. })));
    assert_eq!(dropped(&w.drop_events()).len(), 1);
}

#[test]
fn drops_crumble_after_two_minutes() {
    let mut w = world();
    let me = join(&mut w, ClassId::Mage, 0.0, 0.0);
    w.give(me, id("gem"), 1);
    w.order(me, Order::Drop(0));
    for _ in 0..((DROP_SECONDS - 1.0) * 20.0) as u32 {
        w.tick();
    }
    assert_eq!(w.drop_events().len(), 1);
    w.drain_events();
    for _ in 0..40 {
        w.tick();
    }
    assert!(w.drop_events().is_empty());
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::DropGone { .. })));
}

#[test]
fn wearing_better_gear_shows_and_hits_harder() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0);
    let dummy = join(&mut w, ClassId::Knight, 0.0, 2.0);
    w.give(knight, id("knight_blade"), 1);
    w.drain_changed();
    w.order(knight, Order::Equip(0));
    assert_eq!(w.info(knight).unwrap().weapon, Some(id("knight_blade")));
    assert_eq!(bag(&w, knight).slots[0], Some(ItemStack { item: starter_weapon(ClassId::Knight), count: 1 }));
    assert!(w.drain_changed().iter().any(|info| info.id == knight));
    w.drain_events();
    w.queue_input(
        knight,
        MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action: Action::Attack },
    );
    for _ in 0..10 {
        w.tick();
    }
    // Slash does 14; a Rare weapon adds 15%.
    assert!(w.drain_events().contains(&Event::Damage {
        target: dummy,
        attacker: Some(knight),
        source: Some(SkillRef::Class { class: ClassId::Knight, slot: 0 }),
        flags: 0,
        amount: 16,
        x: 0.0,
        z: 2.0
    }));
    w.give(knight, id("tower_shield"), 1);
    let before = w.info(knight).unwrap().max_hp;
    w.order(knight, Order::Equip(1));
    assert_eq!(w.info(knight).unwrap().max_hp, before + 20);
}

#[test]
fn orders_that_make_no_sense_change_nothing() {
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 0.0, 0.0);
    w.give(mage, id("knight_blade"), 1);
    w.give(mage, id("health_potion"), 1);
    let before = bag(&w, mage);
    for order in [
        Order::Equip(0),
        Order::Equip(1),
        Order::Equip(9),
        Order::Equip(200),
        Order::Drop(9),
        Order::Drop(255),
        Order::Unequip(EquipSlot::Trinket),
        Order::PickUp,
    ] {
        w.order(mage, order);
    }
    assert_eq!(bag(&w, mage), before);
    w.order(999, Order::PickUp);
    w.strike(mage, 1e6);
    w.order(mage, Order::Drop(0));
    w.order(mage, Order::UsePotion(PotionKind::Health));
    assert!(bag(&w, mage).slots.iter().flatten().count() <= before.slots.iter().flatten().count());
    assert_eq!(w.self_state(mage).unwrap().potion_cooldown, 0.0, "the dead drink nothing");
}

#[test]
fn potions_heal_and_share_a_cooldown() {
    let mut w = world();
    let me = join(&mut w, ClassId::Knight, 0.0, 0.0);
    w.give(me, id("health_potion"), 2);
    w.give(me, id("resource_potion"), 1);
    let max = w.info(me).unwrap().max_hp;
    w.strike(me, 80.0);
    w.order(me, Order::UsePotion(PotionKind::Health));
    assert_eq!(state(&w, me).hp, max - 30);
    assert_eq!(w.self_state(me).unwrap().potion_cooldown, POTION_COOLDOWN);
    w.order(me, Order::UsePotion(PotionKind::Health));
    assert_eq!(state(&w, me).hp, max - 30, "not again so soon");
    w.order(me, Order::UsePotion(PotionKind::Resource));
    assert_eq!(bag(&w, me).slots[1], Some(ItemStack { item: id("resource_potion"), count: 1 }), "nor another kind");
    // One tick more than the cooldown, so rounding cannot leave a sliver of it.
    for _ in 0..=(POTION_COOLDOWN * 20.0) as u32 {
        w.tick();
    }
    w.order(me, Order::UsePotion(PotionKind::Health));
    assert_eq!(state(&w, me).hp, max, "never above the maximum");
    assert_eq!(bag(&w, me).slots[0], None);
}

#[test]
fn unequipping_needs_room() {
    let mut w = world();
    let me = join(&mut w, ClassId::Druid, 0.0, 0.0);
    for _ in 0..INVENTORY_SLOTS {
        w.give(me, id("silver_bar"), 5);
    }
    w.order(me, Order::Unequip(EquipSlot::OffHand));
    assert_eq!(bag(&w, me).offhand, Some(starter_offhand(ClassId::Druid)));
}

#[test]
fn dying_players_drop_half_their_gold_half_their_bags_and_some_gear() {
    let mut w = world();
    let victim = join(&mut w, ClassId::Knight, 0.0, 0.0);
    w.give_gold(victim, 101);
    for key in ["gem", "fang", "copper_bar", "lucky_coin"] {
        w.give(victim, id(key), 1);
    }
    w.give(victim, id("dawnblade"), 1);
    w.order(victim, Order::Equip(4));
    w.drain_events();
    w.drain_inventories();
    w.strike(victim, 1e6);
    let drops = dropped(&w.drain_events());
    assert!(drops.contains(&(drops[0].0, 0.0, 0.0, 50, None, 0)), "half the gold, where they fell");
    let after = bag(&w, victim);
    assert_eq!(after.gold, 51);
    let bags_left = after.slots.iter().flatten().count();
    let worn_lost = drops.iter().filter(|d| d.4.is_some()).count() - (5 - bags_left);
    assert_eq!(bags_left, 2, "five filled slots: three lost");
    assert!((1..=2).contains(&worn_lost));
    assert!(after.weapon.is_some());
    assert!(w.drain_inventories().iter().any(|(id, _)| *id == victim));
}

fn slot_of(w: &World, who: EntityId, item: u16) -> u8 {
    bag(w, who).slots.iter().position(|s| s.is_some_and(|s| s.item == item)).unwrap() as u8
}

#[test]
fn toggling_gear_does_not_heal() {
    let mut w = world();
    let me = join(&mut w, ClassId::Knight, 0.0, 0.0);
    let shield = id("tower_shield");
    w.give(me, shield, 1);
    let max = w.info(me).unwrap().max_hp;
    w.strike(me, f32::from(max) - 50.0);
    assert_eq!(state(&w, me).hp, 50);
    for _ in 0..3 {
        w.order(me, Order::Equip(slot_of(&w, me, shield)));
        assert_eq!(state(&w, me).hp, 70, "the missing health stays the same while worn");
        w.order(me, Order::Unequip(EquipSlot::OffHand));
        assert_eq!(state(&w, me).hp, 50);
    }
}

#[test]
fn taking_off_gear_that_would_kill_is_refused() {
    let mut w = world();
    let me = join(&mut w, ClassId::Knight, 0.0, 0.0);
    let shield = id("tower_shield");
    w.give(me, shield, 1);
    w.order(me, Order::Equip(slot_of(&w, me, shield)));
    let max = w.info(me).unwrap().max_hp;
    w.strike(me, f32::from(max) - 5.0);
    assert_eq!(state(&w, me).hp, 5);
    w.drain_events();
    // Repeatedly toggling must never raise health: the shield stays on while it holds the player up.
    for _ in 0..3 {
        w.order(me, Order::Unequip(EquipSlot::OffHand));
        assert_eq!(bag(&w, me).offhand, Some(shield), "refused: the shield stays worn");
        assert_eq!(state(&w, me).hp, 5);
        w.order(me, Order::Equip(0));
        assert_eq!(state(&w, me).hp, 5);
    }
    assert!(!w.drain_events().iter().any(|e| matches!(e, Event::Died { id, .. } if *id == me)));
}

#[test]
fn a_swap_that_would_kill_is_refused_too() {
    let mut w = world();
    let me = join(&mut w, ClassId::Knight, 0.0, 0.0);
    let (tower, round) = (id("tower_shield"), id("round_shield"));
    w.give(me, tower, 1);
    w.give(me, round, 1);
    w.order(me, Order::Equip(slot_of(&w, me, tower)));
    let max = w.info(me).unwrap().max_hp;
    w.strike(me, f32::from(max) - 5.0);
    w.order(me, Order::Equip(slot_of(&w, me, round)));
    assert_eq!(bag(&w, me).offhand, Some(tower));
    assert_eq!(state(&w, me).hp, 5);
}

#[test]
fn a_trinket_changing_max_health_is_announced() {
    let mut w = world();
    let me = join(&mut w, ClassId::Rogue, 0.0, 0.0);
    let before = w.info(me).unwrap().max_hp;
    w.give(me, id("iron_key"), 1);
    w.drain_changed();
    w.order(me, Order::Equip(0));
    let told = w.drain_changed();
    assert_eq!(told.iter().find(|i| i.id == me).map(|i| i.max_hp), Some(before + 10));
    w.order(me, Order::Unequip(EquipSlot::Trinket));
    assert_eq!(w.drain_changed().iter().find(|i| i.id == me).map(|i| i.max_hp), Some(before));
}

#[test]
fn a_full_bag_does_not_stop_picking_up_gold() {
    let mut w = world();
    let me = join(&mut w, ClassId::Rogue, 0.0, 0.0);
    w.give(me, id("gem"), 1);
    w.order(me, Order::Drop(0)); // a gem at the player's feet
    for _ in 0..INVENTORY_SLOTS {
        w.give(me, id("copper_bar"), 5);
    }
    let other = join(&mut w, ClassId::Knight, 2.0, 0.0);
    w.give_gold(other, 100);
    w.strike(other, 1e6); // half their gold lands 2 units away
    w.drain_events();
    let before = bag(&w, me).gold;
    w.order(me, Order::PickUp);
    assert_eq!(bag(&w, me).gold, before + 50, "the gold fits though the nearer gem does not");
    assert_eq!(dropped(&w.drop_events()).iter().filter(|d| d.4 == Some(id("gem"))).count(), 1);
}

#[test]
fn potions_are_not_wasted_on_a_full_bar() {
    let mut w = world();
    let me = join(&mut w, ClassId::Knight, 0.0, 0.0);
    w.give(me, id("health_potion"), 1);
    w.give(me, id("resource_potion"), 1);
    let before = bag(&w, me);
    w.order(me, Order::UsePotion(PotionKind::Health));
    w.order(me, Order::UsePotion(PotionKind::Resource));
    assert_eq!(bag(&w, me), before, "nothing is used up");
    assert_eq!(w.self_state(me).unwrap().potion_cooldown, 0.0, "and no cooldown starts");
}

#[test]
fn the_weapon_cannot_be_taken_off() {
    let mut w = world();
    let me = join(&mut w, ClassId::Knight, 0.0, 0.0);
    let before = bag(&w, me);
    w.order(me, Order::Unequip(EquipSlot::Weapon));
    assert_eq!(bag(&w, me), before);
    assert_eq!(bag(&w, me).weapon, Some(starter_weapon(ClassId::Knight)));
}

#[test]
fn mean_gold_is_the_middle_of_the_roll() {
    use fightworld_game::items::loot::{mean_gold, monster_loot};
    use fightworld_game::monsters::defs::LootTier;
    use fightworld_game::rng::Rng;
    assert_eq!(mean_gold(LootTier::Common, 10), 20.0);
    assert_eq!(mean_gold(LootTier::Boss, 1), 15.0);
    let mut rng = Rng::new(9);
    let rolls = 4000;
    let total: u32 = (0..rolls).map(|_| monster_loot(&mut rng, LootTier::Common, 10).gold).sum();
    let average = total as f32 / rolls as f32;
    assert!((19.0..=21.0).contains(&average), "rolled {average} on average");
}
