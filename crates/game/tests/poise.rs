//! Poise and stagger in the world: hard or repeated hits break a fighter's poise, and it reels.

use std::f32::consts::PI;

use fightworld_game::map::WorldMap;
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{
    Action, Appearance, ClassId, EntityId, EntityState, Event, FLAG_STAGGERED, HIT_STAGGER, MonsterKind,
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

fn input(action: Action) -> MoveInput {
    MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action }
}

fn act(w: &mut World, id: EntityId, action: Action) {
    w.queue_input(id, input(action));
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

fn staggered(w: &World, id: EntityId) -> bool {
    state(w, id).flags & FLAG_STAGGERED != 0
}

/// The flags of every `Damage` event that hit `who`.
fn hit_flags(events: &[Event], who: EntityId) -> Vec<u8> {
    events
        .iter()
        .filter_map(|e| match *e {
            Event::Damage { target, flags, .. } if target == who => Some(flags),
            _ => None,
        })
        .collect()
}

fn acted(events: &[Event], who: EntityId) -> bool {
    events.iter().any(|e| matches!(e, Event::Action { id, .. } if *id == who))
}

/// Ticks until `id` stops being staggered, at most `limit`.
fn stagger_ticks(w: &mut World, id: EntityId, limit: u32) -> u32 {
    let mut ticks = 0;
    while staggered(w, id) && ticks < limit {
        w.tick();
        ticks += 1;
    }
    ticks
}

#[test]
fn a_fighter_staggers_when_its_poise_runs_out() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    // A mage has 100 poise; each slash takes 25, well within the 2 s refill.
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, PI);
    for _ in 0..3 {
        act(&mut w, knight, Action::Attack);
        run(&mut w, 0.75);
    }
    assert!(!staggered(&w, mage));
    assert_eq!(w.poise(mage), Some(25.0));
    assert!(hit_flags(&w.drain_events(), mage).iter().all(|f| f & HIT_STAGGER == 0));

    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert!(staggered(&w, mage));
    assert_eq!(hit_flags(&w.drain_events(), mage), vec![HIT_STAGGER]);
    assert_eq!(w.poise(mage), Some(100.0), "full again at once");
}

#[test]
fn poise_refills_after_two_quiet_seconds() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, PI);
    for _ in 0..3 {
        act(&mut w, knight, Action::Attack);
        run(&mut w, 0.75);
    }
    run(&mut w, 2.0);
    assert_eq!(w.poise(mage), Some(100.0));
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert!(!staggered(&w, mage), "the count started again");
}

#[test]
fn a_stagger_holds_a_fighter_for_a_moment() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, PI);
    w.set_poise(mage, 1.0);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert!(staggered(&w, mage));
    w.drain_events();

    // It cannot act, and walks at 30%.
    let before = state(&w, mage).x;
    w.queue_input(
        mage,
        MoveInput { seq: 1, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: -1.0, action: Action::Attack },
    );
    w.tick();
    assert!(!acted(&w.drain_events(), mage), "a staggered fighter starts nothing");
    assert_eq!(w.self_state(mage).unwrap().speed_factor, 0.3);
    assert!((state(&w, mage).x - before - 7.0 * 0.05 * 0.3).abs() < 1e-4);

    run(&mut w, 0.6);
    assert!(!staggered(&w, mage), "0.6 s and it is over");
    act(&mut w, mage, Action::Attack);
    assert!(acted(&w.drain_events(), mage));
}

#[test]
fn a_stagger_loses_the_swing_being_wound_up() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 2.0, PI);
    w.set_poise(barbarian, 1.0);
    // Both swing at once: the slash (0.25 s) lands before the chop (0.35 s) and staggers the barbarian.
    w.queue_input(knight, input(Action::Attack));
    w.queue_input(barbarian, input(Action::Attack));
    w.tick();
    run(&mut w, 1.0);
    assert_eq!(state(&w, knight).hp, 195, "the chop never lands");
}

#[test]
fn a_stagger_stops_a_leap_in_the_air() {
    let mut w = world();
    let leaper = join(&mut w, ClassId::Barbarian, 50.0, -6.0, 0.0);
    let guard = join(&mut w, ClassId::Knight, 50.0, 2.0, PI);
    w.set_poise(leaper, 1.0);
    // The leap starts its dash on tick 2; the guard's slash, pressed on tick 2, lands on tick 6
    // with the leaper part-way, about 3.3 m off.
    act(&mut w, leaper, Action::Skill1);
    act(&mut w, guard, Action::Attack);
    run(&mut w, 1.0);
    assert!(state(&w, leaper).z < -1.0, "the leap carried on to {}", state(&w, leaper).z);
    assert_eq!(state(&w, guard).hp, 195, "the leap's blow never lands");
}

#[test]
fn after_a_stagger_poise_holds_for_two_seconds() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, PI);
    w.set_poise(mage, 1.0);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.75);
    // A slash about 0.95 s after the stagger takes nothing.
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert_eq!(w.poise(mage), Some(100.0));
    // One well after the 0.6 s stagger and its 2 s hold takes its 25.
    run(&mut w, 2.5);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert_eq!(w.poise(mage), Some(75.0));
}

#[test]
fn capped_monsters_stagger_longer() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let golem = w.add_monster(MonsterKind::SkeletonGolem, 0.0, 3.0, 1);
    w.set_poise(golem, 1.0);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert!(staggered(&w, golem));
    // Counted from the tick after the hit: about 29 of the 30 ticks remain.
    assert!((28..=31).contains(&stagger_ticks(&mut w, golem, 100)), "a capped monster reels for 1.5 s");

    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 2.0, 1);
    w.set_poise(minion, 1.0);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.25);
    assert!(staggered(&w, minion));
    assert!((10..=13).contains(&stagger_ticks(&mut w, minion, 100)), "others reel for 0.6 s");
}

#[test]
fn a_staggered_monster_stands_still_then_returns_to_its_target() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 9.0, PI);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    w.set_poise(minion, 1.0);
    act(&mut w, ranger, Action::Attack);
    for _ in 0..40 {
        if staggered(&w, minion) {
            break;
        }
        w.tick();
    }
    assert!(staggered(&w, minion), "the arrow staggers it");
    w.drain_events();
    let held = state(&w, minion);
    run(&mut w, 0.5);
    let still = state(&w, minion);
    assert_eq!((still.x, still.z), (held.x, held.z), "it reels where it stands");
    assert!(!acted(&w.drain_events(), minion));
    run(&mut w, 1.0);
    assert_eq!(w.target_of(minion), Some(ranger));
    let after = state(&w, minion);
    let gap = |s: &EntityState| (s.x - 0.0).hypot(s.z - 9.0);
    assert!(gap(&after) < gap(&still) - 1.0, "and comes on again");
}

#[test]
fn a_block_takes_a_third_of_the_poise() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    act(&mut w, knight, Action::Skill3);
    act(&mut w, barbarian, Action::Attack);
    run(&mut w, 0.5);
    // A chop takes 30; through a block, 9 of the knight's 140.
    let left = w.poise(knight).unwrap();
    assert!((left - 131.0).abs() < 1e-3, "poise {left}");
}
