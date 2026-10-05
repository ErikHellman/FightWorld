//! A blocking Knight stops projectiles from its front 120°; everything else gets through at a third.

use std::f32::consts::PI;

use fightworld_game::combat::defs::{BLOCK_FACTOR, Effect, kit};
use fightworld_game::map::WorldMap;
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{Action, Appearance, ClassId, EntityId, EntityState, Event, HIT_BLOCKED};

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

/// A knight's full health.
fn full() -> u16 {
    kit(ClassId::Knight).max_hp as u16
}

/// What one of the ranger's arrows does through a block, rounded as damage is.
fn through_block() -> u16 {
    let Effect::Shots { shot, .. } = kit(ClassId::Ranger).attack.effect else { panic!("the ranger shoots") };
    (shot.damage * BLOCK_FACTOR).round().max(1.0) as u16
}

/// A ranger at the origin looking along +Z, and a blocking knight 10 m ahead facing `facing`.
fn ranger_and_blocker(w: &mut World, facing: f32) -> (EntityId, EntityId) {
    let ranger = join(w, ClassId::Ranger, 0.0, 0.0, 0.0);
    let knight = join(w, ClassId::Knight, 0.0, 10.0, facing);
    act(w, knight, Action::Skill3);
    w.drain_events();
    (ranger, knight)
}

#[test]
fn a_blocking_knight_stops_arrows_from_the_front() {
    let mut w = world();
    let (ranger, knight) = ranger_and_blocker(&mut w, PI);
    act(&mut w, ranger, Action::Attack);
    run(&mut w, 1.0);
    assert_eq!(state(&w, knight).hp, full());
    assert_eq!(w.poise(knight), Some(kit(ClassId::Knight).poise));
    let events = w.drain_events();
    let absorbed = events.iter().find_map(|e| match *e {
        Event::Damage { target, attacker, amount, flags, .. } if target == knight => Some((attacker, amount, flags)),
        _ => None,
    });
    assert_eq!(absorbed, Some((Some(ranger), 0, HIT_BLOCKED)));
    let ended = events.iter().find_map(|e| match *e {
        Event::ShotEnded { z, burst, .. } => Some((z, burst)),
        _ => None,
    });
    let (z, burst) = ended.expect("the arrow ends");
    assert!((z - 10.0).abs() < 1.0 && burst == 0.0, "ended at {z}, burst {burst}");
}

#[test]
fn the_front_is_sixty_degrees_either_side() {
    // Turned 50° from facing the shot: still stopped.
    let mut w = world();
    let (ranger, knight) = ranger_and_blocker(&mut w, PI + 50f32.to_radians());
    act(&mut w, ranger, Action::Attack);
    run(&mut w, 1.0);
    assert_eq!(state(&w, knight).hp, full());

    // Turned 70°: the arrow gets through, cut as a block cuts it.
    let mut w = world();
    let (ranger, knight) = ranger_and_blocker(&mut w, PI + 70f32.to_radians());
    act(&mut w, ranger, Action::Attack);
    run(&mut w, 1.0);
    assert_eq!(state(&w, knight).hp, full() - through_block());
}

#[test]
fn arrows_from_behind_get_through_a_block_at_a_third() {
    let mut w = world();
    let (ranger, knight) = ranger_and_blocker(&mut w, 0.0);
    act(&mut w, ranger, Action::Attack);
    run(&mut w, 1.0);
    assert_eq!(state(&w, knight).hp, full() - through_block());
}

#[test]
fn a_block_stops_a_power_shot_and_whoever_stands_behind_is_safe() {
    let mut w = world();
    let (ranger, knight) = ranger_and_blocker(&mut w, PI);
    let behind = join(&mut w, ClassId::Knight, 0.0, 14.0, 0.0);
    act(&mut w, ranger, Action::Skill1);
    run(&mut w, 1.5);
    assert_eq!(state(&w, knight).hp, full());
    assert_eq!(state(&w, knight).z, 10.0, "an absorbed shot pushes nobody");
    assert_eq!(state(&w, behind).hp, full(), "the piercing arrow went through the shield");
}

#[test]
fn a_blocked_bomb_does_not_burst() {
    let mut w = world();
    let engineer = join(&mut w, ClassId::Engineer, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 10.0, PI);
    let beside = join(&mut w, ClassId::Knight, 2.0, 10.0, 0.0);
    act(&mut w, knight, Action::Skill3);
    act(&mut w, engineer, Action::Skill2);
    run(&mut w, 1.5);
    assert_eq!(state(&w, knight).hp, full());
    assert_eq!(state(&w, beside).hp, full());
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::ShotEnded { burst, .. } if *burst == 0.0)));
}
