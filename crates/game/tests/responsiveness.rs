//! What the server tells a client so it can predict the player's own moves.

use fightworld_game::combat::defs::{DODGE, kit, motion, volley};
use fightworld_game::map::WorldMap;
use fightworld_game::movement::{PLAYER_SPEED, TICK_DT};
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{Action, Appearance, ClassId, EntityId, EntityState, Event, Motion, ProjectileKind, Volley};

fn world() -> World {
    World::new(WorldMap::empty(200.0))
}

/// A level-6 player of `class` at (x, z) facing `facing`, with spawn protection already over.
fn join(w: &mut World, class: ClassId, x: f32, z: f32, facing: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.set_level(id, 6);
    w.place(id, x, z, facing);
    w.end_protection(id);
    id
}

/// One tick with an input numbered `seq` that stands still and keeps the facing.
fn press(w: &mut World, id: EntityId, seq: u32, action: Action) {
    w.queue_input(id, MoveInput { seq, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action });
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

#[test]
fn kit_info_carries_what_the_client_predicts_with() {
    for class in ClassId::ALL {
        let k = kit(class);
        let defs = [&k.attack, &k.skills[0], &k.skills[1], &k.skills[2], &DODGE];
        for (info, def) in World::kit_info(class).iter().zip(defs) {
            assert_eq!((info.windup, info.lock, info.lock_move), (def.windup, def.lock, def.lock_move), "{}", def.name);
            assert_eq!((info.anim, info.heavy), (def.anim, def.heavy), "{}", def.name);
            assert_eq!(info.motion, motion(&def.effect), "{}", def.name);
            assert_eq!(info.volley, volley(&def.effect), "{}", def.name);
        }
    }
    let rogue = World::kit_info(ClassId::Rogue);
    assert!(matches!(rogue[1].motion, Some(Motion::Dash { .. })), "Dash Stab dashes");
    assert!(matches!(rogue[3].volley, Some(Volley { kind: ProjectileKind::Knife, count: 5, .. })), "Knife Fan");
    assert!(matches!(rogue[4].motion, Some(Motion::Dash { .. })), "the dodge dashes");
    assert_eq!((rogue[0].motion, rogue[0].volley), (None, None), "Stab neither moves nor shoots");
    assert!(matches!(World::kit_info(ClassId::Mage)[3].motion, Some(Motion::Teleport { .. })), "Blink");
}

#[test]
fn action_seq_names_the_press_that_started_the_move() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    assert_eq!(w.self_state(knight).unwrap().action_seq, 0, "nothing started yet");
    press(&mut w, knight, 5, Action::Attack);
    assert_eq!(w.self_state(knight).unwrap().action_seq, 5);

    // On cooldown: refused, acknowledged, and not named.
    press(&mut w, knight, 6, Action::Attack);
    assert_eq!(w.last_input_seq(knight), Some(6));
    assert_eq!(w.self_state(knight).unwrap().action_seq, 5);

    // Pressed while the slash still locks the knight: remembered, and named once it starts.
    for seq in 7..=10 {
        press(&mut w, knight, seq, Action::None);
    }
    press(&mut w, knight, 11, Action::Skill2);
    assert_eq!(w.self_state(knight).unwrap().action_seq, 5, "the slash still locks the knight");
    run(&mut w, 0.3);
    assert_eq!(w.self_state(knight).unwrap().action_seq, 11);
}

#[test]
fn speed_factor_leaves_the_players_own_moves_to_the_client() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    press(&mut w, knight, 1, Action::Attack);
    assert_eq!(w.self_state(knight).unwrap().speed_factor, 1.0);
    // The server still slows the walk while the slash locks.
    let before = state(&w, knight).x;
    w.queue_input(knight, MoveInput { seq: 2, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::None });
    w.tick();
    let lock_move = kit(ClassId::Knight).attack.lock_move;
    assert!((state(&w, knight).x - before - PLAYER_SPEED * TICK_DT * lock_move).abs() < 1e-4);

    let rogue = join(&mut w, ClassId::Rogue, 30.0, 0.0, 0.0);
    press(&mut w, rogue, 1, Action::Dodge);
    w.tick();
    assert_eq!(w.self_state(rogue).unwrap().speed_factor, 1.0, "mid-roll");
}

#[test]
fn an_action_tells_how_long_its_maker_is_locked() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    press(&mut w, knight, 1, Action::Skill2);
    let lock = w.drain_events().into_iter().find_map(|e| match e {
        Event::Action { id, lock, .. } if id == knight => Some(lock),
        _ => None,
    });
    assert_eq!(lock, Some(kit(ClassId::Knight).skills[1].lock));
}

#[test]
fn shots_and_bursts_name_who_made_them() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    press(&mut w, ranger, 1, Action::Attack);
    run(&mut w, 0.4);
    let knight = join(&mut w, ClassId::Knight, 40.0, 0.0, 0.0);
    press(&mut w, knight, 1, Action::Skill2);
    run(&mut w, 0.4);
    let events = w.drain_events();
    assert!(events.iter().any(|e| matches!(e, Event::Shot { owner, .. } if *owner == ranger)), "{events:?}");
    assert!(events.iter().any(|e| matches!(e, Event::Burst { owner, .. } if *owner == knight)), "{events:?}");
}
