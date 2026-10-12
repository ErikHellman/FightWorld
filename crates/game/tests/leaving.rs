use fightworld_game::combat::defs::kit;
use fightworld_game::items::defs::find;
use fightworld_game::items::inventory::Inventory;
use fightworld_game::map::WorldMap;
use fightworld_game::progress::LEVEL_CAP;
use fightworld_game::world::{LINGER_SECONDS, LOW_HEALTH, MoveInput, Progress, World};
use fightworld_protocol::{Action, Appearance, ClassId, EntityId, Event, FLAG_DEAD};

fn world() -> World {
    World::new(WorldMap::empty(250.0))
}

fn look(class: ClassId) -> Appearance {
    Appearance { class, color_scheme: 0, show_headgear: true, show_back: true }
}

fn join(w: &mut World, class: ClassId) -> EntityId {
    let id = w.add_player("P", look(class));
    w.end_protection(id);
    id
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

fn dead(w: &World, id: EntityId) -> bool {
    w.states().iter().any(|s| s.id == id && s.flags & FLAG_DEAD != 0)
}

fn rich_progress() -> Progress {
    let mut inventory = Inventory::starter(ClassId::Knight);
    inventory.gold = 500;
    inventory.add(find("gem").unwrap(), 3);
    inventory.weapon = find("dawnblade");
    Progress { level: 7, xp: 120, kills: 4, inventory, talents: [None; 2] }
}

#[test]
fn joining_restores_saved_progress() {
    let mut w = world();
    let id = w.join("Ada", look(ClassId::Knight), rich_progress());
    let info = w.info(id).unwrap();
    assert_eq!(info.level, 7);
    assert_eq!(info.weapon, find("dawnblade"));
    // 195 × (1 + 0.06 × 6) = 265.2
    assert_eq!(info.max_hp, 265);
    assert_eq!(w.self_state(id).unwrap().xp, 120);
    assert_eq!(w.kills(id), Some(4));
    assert_eq!(w.progress(id), Some(rich_progress()));
    let silly = w.join("Bo", look(ClassId::Mage), Progress { level: 999, ..Progress::new(ClassId::Mage) });
    assert_eq!(w.info(silly).unwrap().level, LEVEL_CAP);
    let zero = w.join("Cy", look(ClassId::Mage), Progress { level: 0, ..Progress::new(ClassId::Mage) });
    assert_eq!(w.info(zero).unwrap().level, 1);
}

#[test]
fn a_disconnected_character_stands_vulnerable_then_dies_and_departs() {
    let mut w = world();
    let id = w.join("Ada", look(ClassId::Knight), rich_progress());
    w.end_protection(id);
    w.disconnect(id);
    assert!(w.lingering(id));
    w.strike(id, 10.0);
    assert!(w.states().iter().any(|s| s.id == id && s.hp == 256), "it can still be hurt");
    run(&mut w, LINGER_SECONDS - 1.0);
    assert!(w.drain_departed().is_empty());
    w.drain_events();
    run(&mut w, 1.5);
    let events = w.drain_events();
    assert!(events.contains(&Event::Died { id, killer: None }));
    assert!(events.iter().any(|e| matches!(e, Event::Dropped { gold: 250, .. })));
    let departed = w.drain_departed();
    assert_eq!(departed.len(), 1);
    let (gone, progress) = &departed[0];
    assert_eq!(*gone, id);
    assert_eq!(progress.inventory.gold, 250, "saved with its losses");
    assert_eq!(progress.level, 7);
    assert!(w.info(id).is_none(), "and gone from the world");
    assert!(w.drain_departed().is_empty());
}

#[test]
fn reconnecting_in_time_resumes_the_character() {
    let mut w = world();
    let id = join(&mut w, ClassId::Rogue);
    for seq in 1..=5 {
        w.queue_input(id, MoveInput { seq, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::None });
    }
    run(&mut w, 1.0);
    assert_eq!(w.last_input_seq(id), Some(5));
    w.disconnect(id);
    run(&mut w, LINGER_SECONDS - 2.0);
    assert!(w.reconnect(id));
    assert!(!w.lingering(id));
    assert_eq!(w.last_input_seq(id), Some(0), "the new connection counts its inputs from the start");
    run(&mut w, 5.0);
    assert!(w.drain_departed().is_empty());
    assert!(!dead(&w, id));
    assert!(!w.reconnect(id), "nothing to resume when it never left");
}

#[test]
fn taking_over_from_a_live_connection_resets_the_input_state() {
    let mut w = world();
    let id = join(&mut w, ClassId::Rogue);
    for seq in 1..=5 {
        w.queue_input(id, MoveInput { seq, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::None });
    }
    run(&mut w, 1.0);
    assert_eq!(w.last_input_seq(id), Some(5));
    // The old window's inputs are still queued when the new connection takes over.
    w.queue_input(id, MoveInput { seq: 6, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::None });
    assert!(!w.reconnect(id), "it was not lingering");
    assert_eq!(w.last_input_seq(id), Some(0), "the new connection counts its inputs from the start");
    let x = w.states_for(id).iter().find(|e| e.id == id).map(|e| e.x).unwrap();
    run(&mut w, 0.1);
    assert_eq!(
        w.states_for(id).iter().find(|e| e.id == id).map(|e| e.x),
        Some(x),
        "the old window's queued input was dropped"
    );
}

#[test]
fn leaving_with_health_to_spare_pays_attackers_nothing() {
    let mut w = world();
    let attacker = join(&mut w, ClassId::Mage);
    let healthy = join(&mut w, ClassId::Knight);
    let wounded = join(&mut w, ClassId::Knight);
    // Leave a tenth of the maximum above the low-health line, then a tenth below it.
    let full = kit(ClassId::Knight).max_hp;
    let (above, below) = ((LOW_HEALTH + 0.1) * full, (LOW_HEALTH - 0.1) * full);
    w.hit(attacker, healthy, full - above);
    w.leave(healthy);
    w.tick();
    assert_eq!(w.self_state(attacker).unwrap().xp, 0, "{above} left of {full} is above the low-health line");
    w.hit(attacker, wounded, full - below);
    w.leave(wounded);
    w.tick();
    assert_eq!(w.self_state(attacker).unwrap().xp, 30, "{below} left of {full} is below the low-health line");
    assert_eq!(w.drain_departed().len(), 2);
}

#[test]
fn a_character_killed_while_away_pays_once() {
    let mut w = world();
    let killer = join(&mut w, ClassId::Mage);
    let id = w.join("Ada", look(ClassId::Knight), rich_progress());
    w.end_protection(id);
    w.disconnect(id);
    w.hit(killer, id, 1000.0);
    let first_drops = w.drain_events().iter().filter(|e| matches!(e, Event::Dropped { .. })).count();
    assert!(first_drops > 0);
    // It stays down while away, and is not killed again when the grace runs out.
    run(&mut w, LINGER_SECONDS + 1.0);
    let events = w.drain_events();
    assert!(!events.iter().any(|e| matches!(e, Event::Dropped { .. } | Event::Died { .. } | Event::Respawned { .. })));
    let departed = w.drain_departed();
    assert_eq!(departed[0].1.inventory.gold, 250);
}

#[test]
fn disconnecting_ends_spawn_protection() {
    let mut w = world();
    let attacker = join(&mut w, ClassId::Mage);
    let id = w.add_player("Ada", look(ClassId::Knight));
    w.disconnect(id);
    w.hit(attacker, id, 10.0);
    assert!(
        w.states().iter().any(|s| s.id == id && f32::from(s.hp) < kit(ClassId::Knight).max_hp),
        "protection does not outlast the connection"
    );
}

#[test]
fn a_disconnected_rogue_is_no_longer_hidden() {
    let mut w = world();
    let rogue = join(&mut w, ClassId::Rogue);
    let watcher = join(&mut w, ClassId::Knight);
    w.set_level(rogue, 6);
    w.queue_input(
        rogue,
        MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::Skill2 },
    );
    run(&mut w, 1.0);
    assert!(!w.states_for(watcher).iter().any(|s| s.id == rogue), "hidden while connected");
    w.disconnect(rogue);
    assert!(w.states_for(watcher).iter().any(|s| s.id == rogue), "visible once its player is gone");
}

#[test]
fn a_lingering_character_still_runs_down_its_cooldowns() {
    let mut w = world();
    let id = join(&mut w, ClassId::Knight);
    w.queue_input(id, MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::Dodge });
    w.tick();
    assert!(w.self_state(id).unwrap().cooldowns.iter().any(|c| *c > 0.0));
    w.disconnect(id);
    run(&mut w, 5.0);
    assert!(w.lingering(id));
    assert!(w.self_state(id).unwrap().cooldowns.iter().all(|c| *c == 0.0));
}

#[test]
fn a_character_that_left_cannot_be_disconnected_or_resumed() {
    let mut w = world();
    let id = join(&mut w, ClassId::Knight);
    w.leave(id);
    w.disconnect(id);
    assert!(!w.lingering(id));
    assert!(!w.reconnect(id));
}

#[test]
fn disconnecting_a_monster_does_nothing() {
    let mut w = world();
    let monster = w.add_monster(fightworld_protocol::MonsterKind::SkeletonMinion, 10.0, 0.0, 1);
    let before = w.states();
    w.disconnect(monster);
    assert!(!w.lingering(monster));
    assert!(!w.reconnect(monster));
    assert_eq!(w.states(), before);
}
