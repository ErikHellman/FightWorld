//! Knockback: heavy hits push their target straight away from where they came from.

use std::f32::consts::PI;

use fightworld_game::combat::defs::{BLOCK_FACTOR, BLOCK_KNOCKBACK_FACTOR, kit};
use fightworld_game::map::WorldMap;
use fightworld_game::tavern::TAVERN;
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{
    Action, Appearance, ClassId, EntityId, EntityState, Event, FLAG_DEAD, FLAG_STAGGERED, HIT_BLOCKED, HIT_HEAVY,
    HIT_KNOCKBACK, HIT_STAGGER, MonsterKind,
};

fn world() -> World {
    World::new(WorldMap::empty(200.0))
}

fn join(w: &mut World, class: ClassId, x: f32, z: f32, facing: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.set_level(id, 6);
    w.place(id, x, z, facing);
    w.end_protection(id);
    id
}

fn act(w: &mut World, id: EntityId, action: Action) {
    w.queue_input(id, MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action });
    w.tick();
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

fn state(w: &World, id: EntityId) -> EntityState {
    w.states().into_iter().find(|s| s.id == id).unwrap()
}

fn hit_flags(events: &[Event], who: EntityId) -> Vec<u8> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Damage { target, flags, .. } if target == who => Some(flags),
            _ => None,
        })
        .collect()
}

/// Metres Spin (the Barbarian's second skill) pushes.
fn spin_push() -> f32 {
    kit(ClassId::Barbarian).skills[1].knockback
}

/// Metres Whirlwind (the Knight's second skill) pushes.
fn whirlwind_push() -> f32 {
    kit(ClassId::Knight).skills[1].knockback
}

#[test]
fn a_heavy_hit_pushes_its_target_straight_away() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 3.0, PI);
    act(&mut w, barbarian, Action::Skill2);
    run(&mut w, 0.6);
    let s = state(&w, knight);
    assert!((s.z - (3.0 + spin_push())).abs() < 0.05 && s.x == 0.0, "pushed to {}, {}", s.x, s.z);
    assert_eq!(hit_flags(&w.drain_events(), knight), vec![HIT_HEAVY | HIT_KNOCKBACK]);
}

#[test]
fn basic_attacks_do_not_push() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.5);
    assert_eq!(state(&w, target).z, 2.0);
    assert_eq!(hit_flags(&w.drain_events(), target), vec![0]);
}

#[test]
fn a_rock_and_the_world_edge_stop_a_push() {
    let mut map = WorldMap::empty(200.0);
    map.add_rock(0.0, 6.0, 1.0);
    let mut w = World::new(map);
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 3.0, PI);
    act(&mut w, barbarian, Action::Skill2);
    run(&mut w, 0.6);
    // The rock's edge is at 5.0; the knight's body (0.5) stops against it, short of a full push.
    assert!(3.0 + spin_push() > 4.5, "a push this short never reaches the rock");
    assert!((state(&w, knight).z - 4.5).abs() < 0.05, "pushed to {}", state(&w, knight).z);

    // Half a push from the world's edge, a full push would carry the knight past it.
    let edge = join(&mut w, ClassId::Barbarian, 0.0, 197.0 - spin_push() / 2.0, 0.0);
    let pushed = join(&mut w, ClassId::Knight, 0.0, 200.0 - spin_push() / 2.0, PI);
    act(&mut w, edge, Action::Skill2);
    run(&mut w, 0.6);
    let z = state(&w, pushed).z;
    assert!(z <= 200.0 + 1e-3 && z > 199.9, "pushed to {z}");
}

#[test]
fn a_push_never_carries_anyone_through_the_tavern_door() {
    let mut w = world();
    let door = TAVERN.entrance;
    let push = whirlwind_push();
    assert!(push > door.radius + 0.5, "a push this short never reaches the doorway");
    // A knight on the plaza whirls a mage toward the tavern's door: the full push would end in the doorway's middle.
    let knight = join(&mut w, ClassId::Knight, door.x, door.z + push + 2.5, PI);
    let mage = join(&mut w, ClassId::Mage, door.x, door.z + push, 0.0);
    act(&mut w, knight, Action::Skill2);
    run(&mut w, 0.6);
    assert!(!w.in_tavern(mage), "the push took the mage inside");
    let s = state(&w, mage);
    assert!((s.x - door.x).hypot(s.z - door.z) >= door.radius, "left in the doorway at {}, {}", s.x, s.z);
    assert!(s.z < door.z + push - 0.5, "the push still moved it, to {}", s.z);
}

#[test]
fn a_block_halves_the_push() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 3.0, PI);
    act(&mut w, knight, Action::Skill3);
    act(&mut w, barbarian, Action::Skill2);
    run(&mut w, 0.6);
    let spin = &kit(ClassId::Barbarian).skills[1];
    let landed = 3.0 + spin.knockback * BLOCK_KNOCKBACK_FACTOR;
    assert!((state(&w, knight).z - landed).abs() < 0.05, "pushed to {}", state(&w, knight).z);
    assert_eq!(hit_flags(&w.drain_events(), knight), vec![HIT_HEAVY | HIT_BLOCKED | HIT_KNOCKBACK]);
    // And Spin's poise, cut as damage is.
    let left = kit(ClassId::Knight).poise - spin.poise * BLOCK_FACTOR;
    assert!((w.poise(knight).unwrap() - left).abs() < 1e-3);
}

#[test]
fn bosses_stand_their_ground() {
    // A golem and a brute, each next to a whirling knight (in their own worlds, so they do not crowd).
    let pushed_by_whirlwind = |kind: MonsterKind| {
        let mut w = world();
        let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
        let m = w.add_monster(kind, 0.0, 2.5, 1);
        act(&mut w, knight, Action::Skill2);
        run(&mut w, 0.6);
        let flags = hit_flags(&w.drain_events(), m);
        (state(&w, m).z - 2.5, flags)
    };
    let (golem_moved, golem_flags) = pushed_by_whirlwind(MonsterKind::SkeletonGolem);
    assert!(golem_moved.abs() < 0.01, "the golem moved {golem_moved}");
    assert_eq!(golem_flags, vec![HIT_HEAVY]);
    let (brute_moved, brute_flags) = pushed_by_whirlwind(MonsterKind::OrcBrute);
    assert!(brute_moved > whirlwind_push() * 0.9, "the brute moved {brute_moved}");
    assert_eq!(brute_flags, vec![HIT_HEAVY | HIT_KNOCKBACK]);
}

#[test]
fn shots_push_along_their_flight_and_blasts_away_from_their_centre() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 10.0, 0.0);
    // Power Shot pushes along +Z.
    let power_push = kit(ClassId::Ranger).skills[0].knockback;
    act(&mut w, ranger, Action::Skill1);
    run(&mut w, 1.5);
    let s = state(&w, knight);
    assert!((s.z - (10.0 + power_push)).abs() < 0.05 && s.x == 0.0, "pushed to {}, {}", s.x, s.z);

    let engineer = join(&mut w, ClassId::Engineer, 60.0, 0.0, 0.0);
    let struck = join(&mut w, ClassId::Knight, 60.0, 10.0, 0.0);
    let beside = join(&mut w, ClassId::Knight, 62.0, 10.0, 0.0);
    // The bomb bursts on the knight it strikes: it pushes that one along its flight, the other away from the burst.
    let push = kit(ClassId::Engineer).skills[1].knockback;
    act(&mut w, engineer, Action::Skill2);
    run(&mut w, 1.5);
    assert!((state(&w, struck).z - (10.0 + push)).abs() < 0.05, "struck pushed to {}", state(&w, struck).z);
    let b = state(&w, beside);
    assert!((b.x - (62.0 + push)).abs() < 0.05 && (b.z - 10.0).abs() < 1e-3, "beside pushed to {}, {}", b.x, b.z);
}

#[test]
fn a_dodge_takes_no_poise_and_no_push() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let rogue = join(&mut w, ClassId::Rogue, 0.0, 2.0, PI);
    act(&mut w, knight, Action::Skill2);
    run(&mut w, 0.15);
    // The rogue rolls along +X just before the whirlwind lands.
    w.queue_input(rogue, MoveInput { seq: 1, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::Dodge });
    w.tick();
    run(&mut w, 0.6);
    let s = state(&w, rogue);
    assert!((s.z - 2.0).abs() < 1e-3, "pushed along z to {}", s.z);
    assert_eq!(w.poise(rogue), Some(kit(ClassId::Rogue).poise));
    assert!(hit_flags(&w.drain_events(), rogue).is_empty());
}

#[test]
fn a_killing_blow_neither_staggers_nor_pushes_and_respawn_restores_poise() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 3.0, PI);
    w.strike(mage, kit(ClassId::Mage).max_hp - 1.0);
    w.set_poise(mage, 1.0);
    w.drain_events();
    act(&mut w, barbarian, Action::Skill2);
    run(&mut w, 0.6);
    let s = state(&w, mage);
    assert!(s.flags & FLAG_DEAD != 0);
    assert_eq!(s.z, 3.0, "the corpse was pushed");
    let flags = hit_flags(&w.drain_events(), mage);
    assert_eq!(flags.len(), 1);
    assert_eq!(flags[0] & (HIT_STAGGER | HIT_KNOCKBACK), 0);
    run(&mut w, 6.0);
    assert!(state(&w, mage).flags & (FLAG_DEAD | FLAG_STAGGERED) == 0);
    assert_eq!(w.poise(mage), Some(kit(ClassId::Mage).poise));
}
