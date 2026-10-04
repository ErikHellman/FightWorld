use std::f32::consts::PI;

use fightworld_game::combat::defs::kit;
use fightworld_game::items::defs::{starter_offhand, starter_weapon};
use fightworld_game::map::WorldMap;
use fightworld_game::monsters::defs::MAX_LEVEL;
use fightworld_game::progress::{LEVEL_CAP, player_max_hp, xp_to_next};
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{Action, Appearance, ClassId, EntityId, EntityState, Event, MonsterKind, SkillRef};

fn world() -> World {
    World::new(WorldMap::empty(250.0))
}

fn join(w: &mut World, class: ClassId, x: f32, z: f32, facing: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.place(id, x, z, facing);
    w.end_protection(id);
    id
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

fn state(w: &World, id: EntityId) -> EntityState {
    w.states().into_iter().find(|s| s.id == id).unwrap()
}

fn xp(w: &World, id: EntityId) -> u32 {
    w.self_state(id).unwrap().xp
}

fn level(w: &World, id: EntityId) -> u32 {
    w.self_state(id).unwrap().level
}

#[test]
fn new_characters_start_at_level_one_with_their_starter_kit() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let info = w.info(knight).unwrap();
    assert_eq!(info.level, 1);
    assert_eq!(info.weapon, Some(starter_weapon(ClassId::Knight)));
    assert_eq!(info.offhand, Some(starter_offhand(ClassId::Knight)));
    assert_eq!(f32::from(info.max_hp), kit(ClassId::Knight).max_hp);
    let me = w.self_state(knight).unwrap();
    assert_eq!((me.level, me.xp, me.xp_next), (1, 0, 100));
    // Whirlwind unlocks at level 3.
    w.queue_input(
        knight,
        MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::Skill2 },
    );
    w.tick();
    assert!(!w.drain_events().iter().any(|e| matches!(e, Event::Action { id, .. } if *id == knight)));
}

#[test]
fn a_lone_killer_earns_the_victims_full_worth() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    for _ in 0..100 {
        let (k, m) = (state(&w, knight), state(&w, minion));
        let swing =
            MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: m.x - k.x, aim_z: m.z - k.z, action: Action::Attack };
        w.queue_input(knight, swing);
        w.tick();
        if xp(&w, knight) > 0 {
            break;
        }
    }
    // A level 1 common monster is worth 10 XP to a level 1 player.
    assert_eq!(xp(&w, knight), 10);
    assert_eq!(w.kills(knight), Some(0), "only players count as kills");
}

#[test]
fn xp_is_shared_by_damage_dealt_and_kills_go_to_the_killer() {
    let mut w = world();
    let a = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    let b = join(&mut w, ClassId::Mage, 5.0, 0.0, 0.0);
    let victim = join(&mut w, ClassId::Knight, 10.0, 0.0, 0.0);
    w.hit(a, victim, 60.0);
    w.hit(b, victim, 39.0);
    w.hit(a, victim, 96.0);
    // A level 1 player is worth 30: A dealt 156 of 195, B 39 of 195.
    assert_eq!(xp(&w, a), 24);
    assert_eq!(xp(&w, b), 6);
    assert_eq!(w.kills(a), Some(1));
    assert_eq!(w.kills(b), Some(0));
}

#[test]
fn damage_from_monsters_and_the_world_does_not_dilute_shares() {
    let mut w = world();
    let a = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    let victim = join(&mut w, ClassId::Knight, 10.0, 0.0, 0.0);
    w.hit(a, victim, 40.0);
    w.strike(victim, 115.0);
    w.hit(a, victim, 40.0);
    assert_eq!(xp(&w, a), 30);
}

#[test]
fn level_differences_scale_xp_and_level_ups_are_announced() {
    let mut w = world();
    let a = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    let victim = join(&mut w, ClassId::Knight, 10.0, 0.0, 0.0);
    w.set_level(victim, 6);
    w.drain_changed();
    w.hit(a, victim, 1000.0);
    // 30 × 6 × 2 = 360: level 2 costs 100, and 260 of the 283 for level 3 remain.
    assert_eq!((level(&w, a), xp(&w, a)), (2, 260));
    assert!(w.drain_events().contains(&Event::LevelUp { id: a, level: 2 }));
    let changed = w.drain_changed();
    assert!(changed.iter().any(|info| info.id == a && info.level == 2));
}

#[test]
fn old_damage_is_forgotten_after_thirty_quiet_seconds() {
    let mut w = world();
    let early = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    let late = join(&mut w, ClassId::Mage, 5.0, 0.0, 0.0);
    let forgotten = join(&mut w, ClassId::Knight, 10.0, 0.0, 0.0);
    let remembered = join(&mut w, ClassId::Knight, 20.0, 0.0, 0.0);
    w.hit(early, forgotten, 50.0);
    w.hit(early, remembered, 50.0);
    run(&mut w, 20.0);
    w.hit(late, remembered, 1.0);
    run(&mut w, 11.0);
    w.hit(late, forgotten, 1000.0);
    assert_eq!(xp(&w, early), 0, "the quiet victim forgot its first attacker");
    w.hit(late, remembered, 1000.0);
    assert!(xp(&w, early) > 0, "the other victim was hurt again in time");
}

#[test]
fn full_health_shows_as_the_maximum_when_the_maximum_has_a_fraction() {
    let (class, at) = ClassId::ALL
        .into_iter()
        .flat_map(|class| (1..=LEVEL_CAP).map(move |at| (class, at)))
        .find(|&(class, at)| player_max_hp(class, at).fract() >= 0.5)
        .expect("some class and level has a maximum health with a fraction of .5 or more; the case needs one");
    let max = player_max_hp(class, at);
    let mut w = world();
    let fighter = join(&mut w, class, 0.0, 0.0, 0.0);
    w.grant_xp(fighter, (1..at).map(xp_to_next).sum());
    assert_eq!(level(&w, fighter), at);
    let shown = w.info(fighter).unwrap().max_hp;
    assert_eq!(shown, max.round() as u16, "{class:?} at level {at}, maximum {max}");
    assert_eq!(state(&w, fighter).hp, shown, "full health is the whole bar");
}

#[test]
fn levelling_up_makes_a_player_tougher_and_stronger() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let dummy = join(&mut w, ClassId::Knight, 0.0, 2.0, 0.0);
    w.hit(dummy, knight, 30.0);
    w.grant_xp(knight, 100);
    assert_eq!(level(&w, knight), 2);
    let info = w.info(knight).unwrap();
    assert_eq!(info.max_hp, player_max_hp(ClassId::Knight, 2).round() as u16);
    assert_eq!(state(&w, knight).hp, info.max_hp, "a level-up heals");
    w.drain_events();
    w.queue_input(
        knight,
        MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action: Action::Attack },
    );
    run(&mut w, 0.5);
    // Slash does 14 at level 1 and 4% more per level.
    assert!(w.drain_events().contains(&Event::Damage {
        target: dummy,
        attacker: Some(knight),
        source: Some(SkillRef::Class { class: ClassId::Knight, slot: 0 }),
        flags: 0,
        amount: 15,
        x: 0.0,
        z: 2.0
    }));

    let fast = join(&mut w, ClassId::Rogue, 40.0, 0.0, 0.0);
    w.grant_xp(fast, 10_000);
    assert_eq!((level(&w, fast), xp(&w, fast)), (9, 1594));
    assert!(w.drain_events().contains(&Event::LevelUp { id: fast, level: 9 }));
}

#[test]
fn the_level_cap_is_thirty_and_xp_keeps_counting() {
    let mut w = world();
    let p = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    w.grant_xp(p, 1_000_000);
    assert_eq!(level(&w, p), LEVEL_CAP);
    let before = xp(&w, p);
    w.grant_xp(p, 500);
    assert_eq!((level(&w, p), xp(&w, p)), (LEVEL_CAP, before + 500));
    assert_eq!(LEVEL_CAP, MAX_LEVEL);
}
