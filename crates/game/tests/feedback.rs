//! What the game tells clients about a fight, beyond the numbers: who, with what, and how.

use std::f32::consts::PI;

use fightworld_game::combat::defs::{DODGE, Effect, kit};
use fightworld_game::items::defs::find;
use fightworld_game::map::WorldMap;
use fightworld_game::world::{MoveInput, Order, World};
use fightworld_protocol::{
    Action, Appearance, Area, ClassId, DeployableKind, EntityId, Event, HIT_BLOCKED, HIT_HEAVY, HIT_KNOCKBACK,
    MonsterKind, PotionKind, SkillRef,
};

fn world() -> World {
    World::new(WorldMap::empty(200.0))
}

/// A level-6 player of `class` at (x, z) facing `facing` (0 is +Z), with spawn protection already over.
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

/// The `Action` events `id` started, as (skill, windup, area, dir_x, dir_z).
fn actions(events: &[Event], who: EntityId) -> Vec<(SkillRef, f32, Option<Area>, f32, f32)> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Action { id, skill, windup, area, dir_x, dir_z, .. } if id == who => {
                Some((skill, windup, area, dir_x, dir_z))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn an_action_names_the_class_slot_windup_area_and_direction() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, PI / 2.0);
    act(&mut w, knight, Action::Attack);
    let slash = &kit(ClassId::Knight).attack;
    let got = actions(&w.drain_events(), knight);
    assert_eq!(got.len(), 1);
    let (skill, windup, area, dir_x, dir_z) = got[0];
    assert_eq!(skill, SkillRef::Class { class: ClassId::Knight, slot: 0 });
    assert_eq!(windup, slash.windup);
    let Effect::Arc { range, half_angle, .. } = slash.effect else { panic!("the slash is an arc") };
    assert_eq!(area, Some(Area::Arc { range, half_angle }));
    // Facing +X.
    assert!((dir_x - 1.0).abs() < 1e-5 && dir_z.abs() < 1e-5, "({dir_x}, {dir_z})");

    run(&mut w, 1.0);
    w.drain_events();
    act(&mut w, knight, Action::Skill2);
    let got = actions(&w.drain_events(), knight);
    assert_eq!(got[0].0, SkillRef::Class { class: ClassId::Knight, slot: 2 });
    let Effect::Nova { radius, .. } = kit(ClassId::Knight).skills[1].effect else { panic!("Whirlwind is a nova") };
    assert_eq!(got[0].2, Some(Area::Circle { radius }));
}

#[test]
fn a_dodge_is_slot_four_and_goes_where_the_player_heads() {
    let mut w = world();
    let rogue = join(&mut w, ClassId::Rogue, 0.0, 0.0, 0.0);
    w.queue_input(
        rogue,
        MoveInput { seq: 1, move_x: -1.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::Dodge },
    );
    w.tick();
    let got = actions(&w.drain_events(), rogue);
    let (skill, windup, area, dir_x, _) = got[0];
    assert_eq!(skill, SkillRef::Class { class: ClassId::Rogue, slot: 4 });
    assert_eq!(windup, DODGE.windup);
    let Effect::Dash { distance, .. } = DODGE.effect else { panic!("the dodge is a dash") };
    assert!(matches!(area, Some(Area::Line { length, .. }) if length == distance));
    assert!((dir_x + 1.0).abs() < 1e-5);
}

#[test]
fn a_projectile_skill_has_no_area() {
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    act(&mut w, mage, Action::Attack);
    let got = actions(&w.drain_events(), mage);
    assert_eq!(got[0].0, SkillRef::Class { class: ClassId::Mage, slot: 0 });
    assert_eq!(got[0].2, None);
}

#[test]
fn monster_actions_name_the_kind_and_whether_it_is_the_special() {
    let mut w = world();
    // The golem needs someone to swing at.
    let _target = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    // The golem's Slam is its special, used when its target is close.
    let golem = w.add_monster(MonsterKind::SkeletonGolem, 0.0, 2.5, 5);
    let mut seen = Vec::new();
    for _ in 0..200 {
        w.tick();
        seen.extend(actions(&w.drain_events(), golem).into_iter().map(|a| a.0));
        if seen.len() >= 2 {
            break;
        }
    }
    assert!(seen.contains(&SkillRef::Monster { kind: MonsterKind::SkeletonGolem, special: true }), "{seen:?}");
    assert!(seen.contains(&SkillRef::Monster { kind: MonsterKind::SkeletonGolem, special: false }), "{seen:?}");
    assert!(seen.iter().all(|s| matches!(s, SkillRef::Monster { kind: MonsterKind::SkeletonGolem, .. })));
}

/// The `Damage` events that hit `target`, as (attacker, source, flags, amount).
fn hits(events: &[Event], who: EntityId) -> Vec<(Option<EntityId>, Option<SkillRef>, u8, u16)> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Damage { target, attacker, source, flags, amount, .. } if target == who => {
                Some((attacker, source, flags, amount))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_basic_hit_names_its_attacker_and_move_and_is_not_heavy() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.4);
    let got = hits(&w.drain_events(), target);
    assert_eq!(got, vec![(Some(knight), Some(SkillRef::Class { class: ClassId::Knight, slot: 0 }), 0, 14)]);
}

#[test]
fn a_heavy_skill_is_flagged_heavy_and_a_blocked_hit_blocked() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    // Whirlwind is heavy.
    act(&mut w, knight, Action::Skill2);
    run(&mut w, 0.5);
    let got = hits(&w.drain_events(), target);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].2, HIT_HEAVY | HIT_KNOCKBACK);

    // The target blocks; the next slash is blocked, not heavy. The whirlwind pushed it out of reach.
    run(&mut w, 1.0);
    w.place(target, 0.0, 2.0, PI);
    act(&mut w, target, Action::Skill3);
    w.drain_events();
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.4);
    let got = hits(&w.drain_events(), target);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].2, HIT_BLOCKED);
}

#[test]
fn a_projectile_hit_carries_the_move_that_fired_it() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 10.0, PI);
    // Power Shot: heavy, and a projectile.
    act(&mut w, ranger, Action::Skill1);
    run(&mut w, 1.2);
    let got = hits(&w.drain_events(), target);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].0, Some(ranger));
    assert_eq!(got[0].1, Some(SkillRef::Class { class: ClassId::Ranger, slot: 1 }));
    assert_eq!(got[0].2, HIT_HEAVY | HIT_KNOCKBACK);
}

#[test]
fn turret_and_trap_hits_name_the_deploying_skill() {
    let mut w = world();
    let engineer = join(&mut w, ClassId::Engineer, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 10.0, 0.0);
    act(&mut w, engineer, Action::Skill1);
    run(&mut w, 2.0);
    let got = hits(&w.drain_events(), target);
    assert!(!got.is_empty());
    assert!(got.iter().all(|h| h.0 == Some(engineer)
        && h.1 == Some(SkillRef::Class { class: ClassId::Engineer, slot: 1 })
        && h.2 == 0));

    // Snare Trap: laid in front of the ranger, it hits whoever steps on it.
    let ranger = join(&mut w, ClassId::Ranger, 60.0, 0.0, 0.0);
    act(&mut w, ranger, Action::Skill3);
    run(&mut w, 0.3);
    let (tx, tz) = w
        .drain_events()
        .into_iter()
        .find_map(|e| match e {
            Event::Deployed { kind: DeployableKind::Trap, x, z, .. } => Some((x, z)),
            _ => None,
        })
        .expect("a trap");
    let victim = join(&mut w, ClassId::Knight, tx, tz + 1.0, 0.0);
    w.tick();
    assert_eq!(
        hits(&w.drain_events(), victim),
        vec![(Some(ranger), Some(SkillRef::Class { class: ClassId::Ranger, slot: 3 }), 0, 8)]
    );
}

#[test]
fn a_hit_from_someone_who_has_left_names_nobody() {
    let mut w = world();
    let engineer = join(&mut w, ClassId::Engineer, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 10.0, 0.0);
    act(&mut w, engineer, Action::Skill2);
    run(&mut w, 0.35);
    assert!(w.remove_player(engineer));
    w.drain_events();
    run(&mut w, 2.0);
    let got = hits(&w.drain_events(), target);
    assert!(!got.is_empty(), "the bomb still lands");
    assert!(got.iter().all(|h| h.0.is_none() && h.1.is_none()), "{got:?}");
    // The bomb is heavy and pushes, and the hit still says so.
    assert!(got.iter().all(|h| h.2 == HIT_HEAVY | HIT_KNOCKBACK), "{got:?}");
}

#[test]
fn damage_from_the_world_names_nobody() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    w.strike(knight, 5.0);
    assert_eq!(hits(&w.drain_events(), knight), vec![(None, None, 0, 5)]);
}

/// The `Healed` amounts `who` received.
fn heals(events: &[Event], who: EntityId) -> Vec<u16> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Healed { target, amount, .. } if target == who => Some(amount),
            _ => None,
        })
        .collect()
}

fn hp(w: &World, id: EntityId) -> u16 {
    w.states().into_iter().find(|s| s.id == id).unwrap().hp
}

#[test]
fn regeneration_is_reported_about_once_a_second_and_adds_up() {
    let mut w = world();
    let druid = join(&mut w, ClassId::Druid, 0.0, 0.0, 0.0);
    w.strike(druid, 70.0);
    let before = hp(&w, druid);
    w.drain_events();
    // Healing Bloom: 9 a second for 5 seconds.
    act(&mut w, druid, Action::Skill3);
    let mut got = Vec::new();
    for _ in 0..(7.0 / 0.05) as u32 {
        w.tick();
        got.extend(heals(&w.drain_events(), druid));
    }
    let total: u32 = got.iter().map(|&a| u32::from(a)).sum();
    assert_eq!(total, u32::from(hp(&w, druid) - before));
    // One report per HEAL_REPORT_SECONDS of the 5-second bloom, and possibly one for the tail.
    assert!((5..=6).contains(&got.len()), "{got:?}");
}

#[test]
fn nothing_is_healed_after_the_death() {
    let mut w = world();
    let druid = join(&mut w, ClassId::Druid, 0.0, 0.0, 0.0);
    w.strike(druid, 70.0);
    act(&mut w, druid, Action::Skill3);
    // Part-way through the bloom, with some regeneration not yet reported.
    run(&mut w, 0.5);
    w.drain_events();
    w.strike(druid, 1000.0);
    let mut seen = w.drain_events();
    run_collecting(&mut w, 3.0, &mut seen);
    assert!(seen.iter().any(|e| matches!(e, Event::Died { id, .. } if *id == druid)));
    assert!(heals(&seen, druid).is_empty(), "{seen:?}");
}

/// Runs `secs` of ticks, appending the events they produce.
fn run_collecting(w: &mut World, secs: f32, into: &mut Vec<Event>) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
        into.extend(w.drain_events());
    }
}

#[test]
fn regeneration_at_full_health_reports_nothing() {
    let mut w = world();
    let druid = join(&mut w, ClassId::Druid, 0.0, 0.0, 0.0);
    act(&mut w, druid, Action::Skill3);
    run(&mut w, 6.0);
    assert!(heals(&w.drain_events(), druid).is_empty());
}

#[test]
fn a_potion_reports_what_it_healed() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    w.give(knight, find("health_potion").unwrap(), 1);
    w.strike(knight, 20.0);
    w.drain_events();
    w.order(knight, Order::UsePotion(PotionKind::Health));
    // A 50 potion, but only 20 were missing.
    assert_eq!(heals(&w.drain_events(), knight), vec![20]);
}

/// The moves that `who`'s bursts name, in order.
fn bursts(events: &[Event], who: EntityId) -> Vec<SkillRef> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Burst { owner, source, .. } if owner == who => Some(source),
            _ => None,
        })
        .collect()
}

#[test]
fn a_burst_names_the_move_that_made_it() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    act(&mut w, knight, Action::Skill2);
    run(&mut w, 1.0);
    assert_eq!(bursts(&w.drain_events(), knight), [SkillRef::Class { class: ClassId::Knight, slot: 2 }]);

    let mage = join(&mut w, ClassId::Mage, 40.0, 0.0, 0.0);
    act(&mut w, mage, Action::Skill2);
    run(&mut w, 1.0);
    assert_eq!(bursts(&w.drain_events(), mage), [SkillRef::Class { class: ClassId::Mage, slot: 2 }]);
}

#[test]
fn a_sprung_trap_names_the_snare_trap() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    act(&mut w, ranger, Action::Skill3);
    run(&mut w, 0.3);
    let (tx, tz) = w
        .drain_events()
        .into_iter()
        .find_map(|e| match e {
            Event::Deployed { kind: DeployableKind::Trap, x, z, .. } => Some((x, z)),
            _ => None,
        })
        .expect("a trap");
    join(&mut w, ClassId::Knight, tx, tz + 1.0, 0.0);
    w.tick();
    assert_eq!(bursts(&w.drain_events(), ranger), [SkillRef::Class { class: ClassId::Ranger, slot: 3 }]);
}

#[test]
fn the_kit_tells_each_moves_area() {
    let knight = World::kit_info(ClassId::Knight);
    assert_eq!(knight[0].area, Some(Area::Arc { range: 3.0, half_angle: 0.96 }));
    assert!(matches!(knight[1].area, Some(Area::Line { length, .. }) if length == 5.0));
    assert_eq!(knight[2].area, Some(Area::Circle { radius: 3.6 }));
    assert_eq!(knight[3].area, None, "Block covers no ground");
    assert!(matches!(knight[4].area, Some(Area::Line { .. })), "the dodge");
    assert_eq!(World::kit_info(ClassId::Mage)[0].area, None, "a shot covers no ground");
}
