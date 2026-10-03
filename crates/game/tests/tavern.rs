use fightworld_game::items::defs::find;
use fightworld_game::map::WorldMap;
use fightworld_game::tavern::TAVERN;
use fightworld_game::world::{LINGER_SECONDS, MoveInput, SPAWN_PROTECTION_SECONDS, World};
use fightworld_protocol::{Action, Appearance, ClassId, EntityId, EntityState, Event, FLAG_PROTECTED, MonsterKind};

fn world() -> World {
    World::new(WorldMap::empty(250.0))
}

fn look(class: ClassId) -> Appearance {
    Appearance { class, color_scheme: 0, show_headgear: true, show_back: true }
}

/// A knight with its spawn protection over, standing at (x, z).
fn join_at(w: &mut World, x: f32, z: f32) -> EntityId {
    let id = w.add_player("P", look(ClassId::Knight));
    w.place(id, x, z, 0.0);
    w.end_protection(id);
    id
}

/// A knight already in the tavern, a little apart from anyone else put there.
fn join_inside(w: &mut World, dx: f32) -> EntityId {
    join_at(w, TAVERN.x + dx, TAVERN.z)
}

fn walk(w: &mut World, id: EntityId, seq: u32, move_x: f32, move_z: f32) {
    w.queue_input(id, MoveInput { seq, move_x, move_z, aim_x: move_x, aim_z: move_z, action: Action::None });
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
fn walking_through_the_door_leads_in_and_back_out_with_protection() {
    let mut w = world();
    let id = join_at(&mut w, TAVERN.entrance.x, TAVERN.entrance.z + 1.0);
    assert!(!w.in_tavern(id));
    walk(&mut w, id, 1, 0.0, -1.0);
    let s = state(&w, id);
    assert_eq!((s.x, s.z), (TAVERN.entrance.to_x, TAVERN.entrance.to_z));
    assert!(w.in_tavern(id));
    assert_eq!(s.flags & FLAG_PROTECTED, 0, "no protection is needed inside");

    w.place(id, TAVERN.exit.x, TAVERN.exit.z + 1.0, 0.0);
    walk(&mut w, id, 2, 0.0, -1.0);
    let s = state(&w, id);
    assert_eq!((s.x, s.z), (TAVERN.exit.to_x, TAVERN.exit.to_z));
    assert!(!w.in_tavern(id));
    assert_ne!(s.flags & FLAG_PROTECTED, 0, "protected on the way out");
    run(&mut w, SPAWN_PROTECTION_SECONDS + 0.1);
    assert_eq!(state(&w, id).flags & FLAG_PROTECTED, 0);
}

#[test]
fn nobody_fights_in_the_tavern() {
    let mut w = world();
    let a = join_inside(&mut w, 0.0);
    let b = join_inside(&mut w, 1.2);
    w.drain_events();
    for seq in 1..=40 {
        w.queue_input(a, MoveInput { seq, move_x: 0.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::Attack });
        w.tick();
    }
    w.hit(a, b, 30.0);
    w.strike(b, 30.0);
    let events = w.drain_events();
    assert!(!events.iter().any(|e| matches!(e, Event::Action { .. } | Event::Damage { .. })), "{events:?}");
    assert_eq!(state(&w, b).hp, w.info(b).unwrap().max_hp);
}

#[test]
fn a_swing_started_outside_lands_on_no_one_inside() {
    let mut w = world();
    let attacker = join_at(&mut w, TAVERN.entrance.x - 1.0, TAVERN.entrance.z + 1.0);
    let victim = join_at(&mut w, TAVERN.entrance.x, TAVERN.entrance.z + 1.0);
    w.queue_input(
        attacker,
        MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::Attack },
    );
    w.tick();
    walk(&mut w, victim, 1, 0.0, -1.0);
    assert!(w.in_tavern(victim));
    run(&mut w, 1.0);
    assert_eq!(state(&w, victim).hp, w.info(victim).unwrap().max_hp);
}

#[test]
fn monsters_lose_interest_in_a_player_who_enters() {
    // Out in the wilds, where monsters hunt freely; then the player is moved into the room as if
    // they had walked through the door.
    let mut w = world();
    let id = join_at(&mut w, 100.0, 100.0);
    let orc = w.add_monster(MonsterKind::OrcRaider, 104.0, 100.0, 1);
    run(&mut w, 0.5);
    assert_eq!(w.target_of(orc), Some(id));
    w.place(id, TAVERN.x, TAVERN.z, 0.0);
    assert!(w.in_tavern(id));
    run(&mut w, 0.5);
    assert_eq!(w.target_of(orc), None);
}

#[test]
fn a_player_inside_cannot_dodge_or_use_skills_either() {
    let mut w = world();
    let id = join_inside(&mut w, 0.0);
    w.set_level(id, 6);
    w.drain_events();
    for (seq, action) in [Action::Skill1, Action::Skill2, Action::Skill3, Action::Dodge].into_iter().enumerate() {
        w.queue_input(id, MoveInput { seq: seq as u32 + 1, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action });
        w.tick();
    }
    assert!(!w.drain_events().iter().any(|e| matches!(e, Event::Action { .. })));
    assert_eq!(w.self_state(id).unwrap().cooldowns, [0.0; 5]);
}

#[test]
fn a_character_that_drops_or_signs_out_in_the_tavern_departs_unharmed() {
    for sign_out in [false, true] {
        let mut w = world();
        let id = join_inside(&mut w, 0.0);
        w.give_gold(id, 200);
        w.give(id, find("gem").unwrap(), 3);
        let before = w.progress(id).unwrap();
        if sign_out {
            w.leave(id);
        } else {
            w.disconnect(id);
            run(&mut w, LINGER_SECONDS + 0.5);
        }
        let departed = w.drain_departed();
        assert_eq!(departed, vec![(id, before)], "sign_out = {sign_out}");
        assert!(!w.drain_events().iter().any(|e| matches!(e, Event::Died { .. })));
    }
}

#[test]
fn signing_out_outside_still_costs_the_death_drops() {
    let mut w = world();
    let id = join_at(&mut w, 0.0, 0.0);
    w.give_gold(id, 200);
    w.leave(id);
    let (_, progress) = w.drain_departed().pop().unwrap();
    assert_eq!(progress.inventory.gold, 100);
}
