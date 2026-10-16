use fightworld_game::crypt::{
    BOSS_NAME, COOLDOWN_SECONDS, CRYPT, EMPTY_SECONDS, ROOMS, WAVES, arrival, boss_spot, room_center, room_of,
};
use fightworld_game::map::{PLAYER_RADIUS, WorldMap};
use fightworld_game::models::model_index;
use fightworld_game::world::{MoveInput, RESPAWN_SECONDS, World, crypt_intro};
use fightworld_protocol::{Action, Appearance, Body, ClassId, EntityId, Event, MonsterKind};

fn world() -> World {
    World::new(WorldMap::empty(250.0))
}

fn join(w: &mut World, name: &str) -> EntityId {
    let look = Appearance { class: ClassId::Knight, color_scheme: 0, show_headgear: true, show_back: true };
    let id = w.add_player(name, look);
    w.place(id, 0.0, 0.0, 0.0);
    w.end_protection(id);
    id
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

/// Steps onto the crypt's door in the graveyard; the world sees to the rest on its next tick.
fn knock(w: &mut World, id: EntityId) {
    w.place(id, CRYPT.entrance.x, CRYPT.entrance.z, 0.0);
    w.tick();
}

fn told(w: &mut World, id: EntityId) -> Vec<String> {
    w.drain_notices().into_iter().filter(|(to, _)| *to == id).map(|(_, text)| text).collect()
}

fn position(w: &World, id: EntityId) -> (f32, f32) {
    w.states().into_iter().find(|s| s.id == id).map(|s| (s.x, s.z)).unwrap()
}

/// Ids of the monsters standing in room `slot`.
fn foes_in(w: &World, slot: usize) -> Vec<EntityId> {
    w.infos()
        .into_iter()
        .filter(|i| matches!(i.body, Body::Monster { .. }))
        .map(|i| i.id)
        .filter(|id| w.states().iter().any(|s| s.id == *id && s.hp > 0 && room_of(s.x, s.z) == Some(slot)))
        .collect()
}

/// Runs the room's fights to the end, `hero` felling each foe as soon as it stands up.
fn clear(w: &mut World, hero: EntityId, slot: usize) {
    for _ in 0..20 * 120 {
        for foe in foes_in(w, slot) {
            w.hit(hero, foe, 1.0e6);
        }
        w.tick();
        if w.crypt_run(slot).is_some_and(|r| r.cleared) {
            return;
        }
    }
    panic!("the run never ended: {:?}", w.crypt_run(slot));
}

#[test]
fn the_rooms_lie_apart_from_the_world_the_tavern_and_each_other() {
    for slot in 0..ROOMS {
        let (x, z) = room_center(slot);
        assert_eq!(room_of(x, z), Some(slot));
        assert!(x.hypot(z) > 250.0 + 30.0 + 80.0 + 100.0, "room {slot} is near the world");
        assert!((x - 0.0).hypot(z - 1000.0) > 300.0, "room {slot} is near the tavern");
        for other in 0..slot {
            let (ox, oz) = room_center(other);
            assert!((x - ox).hypot(z - oz) >= 200.0);
        }
        let (ax, az) = arrival(slot);
        assert_eq!(room_of(ax, az), Some(slot));
    }
    assert_eq!(room_of(CRYPT.entrance.x, CRYPT.entrance.z), None);
    assert_eq!(room_of(CRYPT.entrance.to_x, CRYPT.entrance.to_z), None);
}

#[test]
fn a_lone_player_gets_a_room_of_their_own_and_is_told_what_waits() {
    let mut w = world();
    let ada = join(&mut w, "Ada");
    knock(&mut w, ada);
    let slot = w.crypt_room(ada).expect("inside");
    assert_eq!(position(&w, ada), arrival(slot));
    assert_eq!(told(&mut w, ada), vec![crypt_intro()]);
    assert_eq!(crypt_intro(), format!("The Crypt: 3 waves, then the {BOSS_NAME}. Good luck."));
    let fresh = w.crypt_run(slot).unwrap();
    assert_eq!((fresh.fights_started, fresh.cleared), (0, false));
}

#[test]
fn a_party_shares_one_room_and_strangers_get_another() {
    let mut w = world();
    let (ada, bo, cy) = (join(&mut w, "Ada"), join(&mut w, "Bo"), join(&mut w, "Cy"));
    w.set_party(ada, Some(7));
    w.set_party(bo, Some(7));
    knock(&mut w, ada);
    knock(&mut w, cy);
    knock(&mut w, bo);
    let room = w.crypt_room(ada).unwrap();
    assert_eq!(w.crypt_room(bo), Some(room));
    assert_ne!(w.crypt_room(cy), Some(room));
    assert!(w.crypt_room(cy).is_some());
}

#[test]
fn rooms_are_closed_to_each_other_and_to_the_world() {
    let mut w = world();
    let (ada, cy) = (join(&mut w, "Ada"), join(&mut w, "Cy"));
    w.set_level(ada, 30);
    // A skeleton in the graveyard that has Ada in its sights loses her at the door.
    let stalker = w.add_monster(MonsterKind::SkeletonMinion, CRYPT.entrance.to_x + 3.0, CRYPT.entrance.to_z, 1);
    w.place(ada, CRYPT.entrance.to_x, CRYPT.entrance.to_z, 0.0);
    w.tick();
    assert_eq!(w.target_of(stalker), Some(ada));
    knock(&mut w, ada);
    knock(&mut w, cy);
    w.tick();
    assert_eq!(w.target_of(stalker), None);
    let (a_room, c_room) = (w.crypt_room(ada).unwrap(), w.crypt_room(cy).unwrap());
    assert_ne!(a_room, c_room);

    run(&mut w, 6.0);
    let a_foes = foes_in(&w, a_room);
    let c_foes = foes_in(&w, c_room);
    assert!(a_foes.len() >= WAVES[0].len() && c_foes.len() >= WAVES[0].len());
    // Every foe hunts the player in its own room, wherever they stand in it.
    for foe in &a_foes {
        assert_eq!(w.target_of(*foe), Some(ada));
    }
    for foe in &c_foes {
        assert_eq!(w.target_of(*foe), Some(cy));
    }
    // Nothing of one room is in sight of the other.
    let seen: Vec<EntityId> = w.states_for(ada).into_iter().map(|s| s.id).collect();
    assert!(!seen.contains(&cy) && c_foes.iter().all(|f| !seen.contains(f)));
}

#[test]
fn players_in_the_crypt_cannot_hurt_each_other() {
    let mut w = world();
    let (ada, bo) = (join(&mut w, "Ada"), join(&mut w, "Bo"));
    knock(&mut w, ada);
    let (x, z) = position(&w, ada);
    w.place(bo, x, z + 1.5, 0.0);
    let full = w.states().into_iter().find(|s| s.id == bo).unwrap().hp;
    for seq in 1..20 {
        w.queue_input(ada, MoveInput { seq, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action: Action::Attack });
        w.tick();
    }
    assert_eq!(w.states().into_iter().find(|s| s.id == bo).unwrap().hp, full);
}

#[test]
fn waves_then_the_boss_then_a_hoard_and_the_room_is_cleared() {
    let mut w = world();
    let ada = join(&mut w, "Ada");
    w.set_level(ada, 12);
    knock(&mut w, ada);
    let slot = w.crypt_room(ada).unwrap();
    w.drain_notices();
    w.drain_events();
    let xp_before = w.progress(ada).unwrap().xp;
    clear(&mut w, ada, slot);

    let done = w.crypt_run(slot).unwrap();
    assert_eq!((done.fights_started, done.cleared), (WAVES.len() + 1, true));
    let heard = told(&mut w, ada);
    assert!(heard.contains(&"Wave 1 of 3 rises from the graves.".to_string()), "{heard:?}");
    assert!(heard.contains(&"Wave 3 of 3 rises from the graves.".to_string()));
    assert!(heard.contains(&format!("The {BOSS_NAME} wakes.")));
    assert!(heard.last().unwrap().contains("the Crypt is cleared"));
    // The boss was a Skeleton Golem by the boss's name, two levels above Ada; it still lies there.
    let boss = w.infos().into_iter().find(|i| i.name == BOSS_NAME).expect("the boss's body");
    assert_eq!(boss.body, Body::Monster { kind: MonsterKind::SkeletonGolem });
    assert_eq!(boss.level, 14);
    // Its own loot and the hoard lie where it stood.
    let (bx, bz) = boss_spot(slot);
    let drops = w
        .drain_events()
        .into_iter()
        .filter(|e| matches!(e, Event::Dropped { x, z, .. } if (x - bx).hypot(z - bz) < 3.0))
        .count();
    assert!(drops >= 2, "{drops} drops by the boss");
    assert!(w.progress(ada).unwrap().xp > xp_before);

    // Nothing more comes once it is cleared.
    run(&mut w, 30.0);
    assert!(foes_in(&w, slot).is_empty());
}

#[test]
fn a_second_player_adds_a_foe_to_each_wave_and_shares_its_xp() {
    let mut w = world();
    let (ada, bo) = (join(&mut w, "Ada"), join(&mut w, "Bo"));
    w.set_party(ada, Some(1));
    w.set_party(bo, Some(1));
    w.set_level(ada, 10);
    w.set_level(bo, 10);
    knock(&mut w, ada);
    knock(&mut w, bo);
    let slot = w.crypt_room(ada).unwrap();
    run(&mut w, 5.0);
    let wave = foes_in(&w, slot);
    assert_eq!(wave.len(), WAVES[0].len() + 1, "one more foe for the second player");
    let bo_xp = w.progress(bo).unwrap().xp;
    for foe in wave {
        w.hit(ada, foe, 1.0e6);
    }
    assert!(w.progress(bo).unwrap().xp > bo_xp, "Bo shares what Ada earns");
}

#[test]
fn the_exit_leads_back_to_the_graveyard_and_an_empty_room_closes() {
    let mut w = world();
    let ada = join(&mut w, "Ada");
    knock(&mut w, ada);
    let slot = w.crypt_room(ada).unwrap();
    run(&mut w, 6.0);
    assert!(!foes_in(&w, slot).is_empty());
    let (cx, cz) = room_center(slot);
    w.place(ada, cx, cz - CRYPT.half_depth + 2.0, 0.0);
    for seq in 1..20 {
        w.queue_input(ada, MoveInput { seq, move_x: 0.0, move_z: -1.0, aim_x: 0.0, aim_z: -1.0, action: Action::None });
        w.tick();
        if w.crypt_room(ada).is_none() {
            break;
        }
    }
    assert_eq!(position(&w, ada), (CRYPT.exit.to_x, CRYPT.exit.to_z));
    assert!(w.crypt_run(slot).is_some(), "kept for a while");
    run(&mut w, EMPTY_SECONDS + 1.0);
    assert!(w.crypt_run(slot).is_none());
    assert!(foes_in(&w, slot).is_empty());
}

#[test]
fn the_walls_hold_players_and_monsters_in() {
    let map = WorldMap::empty(250.0);
    let (cx, cz) = room_center(3);
    let (mut x, mut z) = (cx, cz);
    for _ in 0..400 {
        (x, z) = map.step(x, z, 1.0, 1.0, 7.0, 0.05);
    }
    assert_eq!(room_of(x, z), Some(3));
    assert!(x <= cx + CRYPT.half_width - CRYPT.wall - PLAYER_RADIUS + 1e-4);
    assert!(!map.blocked(arrival(3).0, arrival(3).1, PLAYER_RADIUS + 0.5));
}

#[test]
fn dying_inside_rises_outside() {
    let mut w = world();
    let ada = join(&mut w, "Ada");
    knock(&mut w, ada);
    w.strike(ada, 1.0e6);
    run(&mut w, RESPAWN_SECONDS + 0.5);
    let (x, z) = position(&w, ada);
    assert_eq!(room_of(x, z), None);
    assert!(x.hypot(z) <= 250.0);
}

#[test]
fn a_character_may_open_a_new_room_only_after_the_cooldown_but_may_return_to_its_own() {
    let mut w = world();
    let ada = join(&mut w, "Ada");
    knock(&mut w, ada);
    let slot = w.crypt_room(ada).unwrap();
    w.place(ada, 0.0, 0.0, 0.0);
    w.drain_notices();
    // While the room is open, Ada may go back in.
    knock(&mut w, ada);
    assert_eq!(w.crypt_room(ada), Some(slot));
    assert_eq!(told(&mut w, ada), vec!["You return to the Crypt.".to_string()]);

    w.place(ada, 0.0, 0.0, 0.0);
    run(&mut w, EMPTY_SECONDS + 1.0);
    assert!(w.crypt_run(slot).is_none());
    knock(&mut w, ada);
    assert_eq!(w.crypt_room(ada), None);
    assert_eq!(position(&w, ada), (CRYPT.entrance.to_x, CRYPT.entrance.to_z));
    assert_eq!(told(&mut w, ada), vec!["The Crypt's door will not open for you for another 10 minutes.".to_string()]);
    // Pressing on is turned away without another word for a while.
    knock(&mut w, ada);
    assert!(told(&mut w, ada).is_empty());
    assert!(w.crypt_cooldown("ada") > 0.0);

    w.place(ada, 0.0, 0.0, 0.0);
    run(&mut w, COOLDOWN_SECONDS - EMPTY_SECONDS);
    assert_eq!(w.crypt_cooldown("Ada"), 0.0);
    knock(&mut w, ada);
    assert!(w.crypt_room(ada).is_some());
}

#[test]
fn a_member_on_cooldown_cannot_join_a_new_room_of_their_party() {
    let mut w = world();
    let (ada, bo) = (join(&mut w, "Ada"), join(&mut w, "Bo"));
    knock(&mut w, bo);
    w.place(bo, 0.0, 0.0, 0.0);
    run(&mut w, EMPTY_SECONDS + 1.0);
    w.set_party(ada, Some(2));
    w.set_party(bo, Some(2));
    knock(&mut w, ada);
    assert!(w.crypt_room(ada).is_some());
    knock(&mut w, bo);
    assert_eq!(w.crypt_room(bo), None, "Bo has been in a crypt within the last ten minutes");
}

#[test]
fn when_every_room_is_taken_the_door_says_so() {
    let mut w = world();
    for i in 0..ROOMS {
        let id = join(&mut w, &format!("P{i}"));
        knock(&mut w, id);
        assert!(w.crypt_room(id).is_some());
    }
    let late = join(&mut w, "Late");
    w.drain_notices();
    knock(&mut w, late);
    assert_eq!(w.crypt_room(late), None);
    assert_eq!(told(&mut w, late), vec!["Every crypt is taken. Try again in a little while.".to_string()]);
}

#[test]
fn the_door_is_at_the_front_of_the_graveyard_crypt_and_every_room_is_furnished() {
    let map = WorldMap::generate(1);
    let crypt = map
        .placements
        .iter()
        .find(|p| p.model == model_index("crypt") && (p.x - CRYPT.entrance.x).abs() < 0.01)
        .expect("the crypt with the door");
    // A player pressed against its front stands in the doorway ...
    let gap = (CRYPT.entrance.z - crypt.z) - (crypt.collider + PLAYER_RADIUS);
    assert!((0.0..CRYPT.entrance.radius).contains(&gap), "gap {gap}");
    // ... and walking straight at it from where the door puts people gets there.
    assert!(!map.blocked(CRYPT.entrance.to_x, CRYPT.entrance.to_z, PLAYER_RADIUS + 0.5));
    let (mut x, mut z) = (CRYPT.entrance.to_x, CRYPT.entrance.to_z);
    let mut reached = false;
    for _ in 0..40 {
        (x, z) = map.step(x, z, 0.0, -1.0, 7.0, 0.05);
        reached |= (x - CRYPT.entrance.x).hypot(z - CRYPT.entrance.z) < CRYPT.entrance.radius;
    }
    assert!(reached, "stopped at ({x}, {z})");
    for slot in 0..ROOMS {
        let inside = map.placements.iter().filter(|p| room_of(p.x, p.z) == Some(slot)).count();
        assert!(inside >= 40, "{inside} placements in room {slot}");
    }
}
