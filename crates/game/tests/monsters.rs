use std::f32::consts::PI;

use fightworld_game::combat::defs::kit;
use fightworld_game::map::WorldMap;
use fightworld_game::monsters::defs::MAX_LEVEL;
use fightworld_game::monsters::spawn::WILDS_INNER;
use fightworld_game::movement::TICK_DT;
use fightworld_game::world::{CORPSE_SECONDS, MoveInput, WANDER_RADIUS, World};
use fightworld_protocol::{
    Action, Anim, Appearance, Body, ClassId, EntityId, EntityState, Event, FLAG_DEAD, FLAG_STUNNED, MonsterKind,
    ProjectileKind,
};

fn world() -> World {
    World::new(WorldMap::empty(250.0))
}

/// A player of `class` at (x, z) facing `facing` (0 is +Z), with spawn protection already over.
fn join(w: &mut World, class: ClassId, x: f32, z: f32, facing: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.set_level(id, 6);
    w.place(id, x, z, facing);
    w.end_protection(id);
    id
}

/// An input that keeps the current facing and does not move.
fn input(action: Action) -> MoveInput {
    MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action }
}

/// An attack aimed from `from` at wherever `at` stands now.
fn attack_at(w: &World, from: EntityId, at: EntityId, action: Action) -> MoveInput {
    let (a, b) = (state(w, from).unwrap(), state(w, at).unwrap());
    MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: b.x - a.x, aim_z: b.z - a.z, action }
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

fn state(w: &World, id: EntityId) -> Option<EntityState> {
    w.states().into_iter().find(|s| s.id == id)
}

fn hp(w: &World, id: EntityId) -> u16 {
    state(w, id).unwrap().hp
}

fn max_hp(class: ClassId) -> u16 {
    kit(class).max_hp as u16
}

fn dead(w: &World, id: EntityId) -> bool {
    state(w, id).is_some_and(|s| s.flags & FLAG_DEAD != 0)
}

fn distance(w: &World, a: EntityId, b: EntityId) -> f32 {
    let (a, b) = (state(w, a).unwrap(), state(w, b).unwrap());
    (a.x - b.x).hypot(a.z - b.z)
}

fn acted(events: &[Event], who: EntityId) -> bool {
    events.iter().any(|e| matches!(e, Event::Action { id, .. } if *id == who))
}

#[test]
fn a_monster_attacks_the_nearest_player_it_notices() {
    let mut w = world();
    let near = join(&mut w, ClassId::Knight, 0.0, 6.0, 0.0);
    let far = join(&mut w, ClassId::Knight, 0.0, -10.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    w.tick();
    assert_eq!(w.target_of(minion), Some(near));
    run(&mut w, 3.0);
    assert!(distance(&w, minion, near) < 2.5, "it closed in");
    assert!(hp(&w, near) < max_hp(ClassId::Knight), "and hit");
    assert_eq!(hp(&w, far), max_hp(ClassId::Knight));
    let events = w.drain_events();
    assert!(events.iter().any(|e| matches!(e, Event::Action { id, anim: Anim::Slash, .. } if *id == minion)));
}

#[test]
fn players_beyond_aggro_range_are_left_alone() {
    let mut w = world();
    let player = join(&mut w, ClassId::Knight, 30.0, 0.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    let mut strolled = false;
    for _ in 0..400 {
        w.tick();
        let s = state(&w, minion).unwrap();
        assert!(s.x.hypot(s.z) <= WANDER_RADIUS + 0.5, "it keeps near home");
        strolled |= s.moving;
    }
    assert!(strolled, "it strolls about");
    assert_eq!(w.target_of(minion), None);
    assert_eq!(hp(&w, player), max_hp(ClassId::Knight));
}

#[test]
fn a_monster_sticks_to_its_target_until_the_target_is_gone() {
    let mut w = world();
    let first = join(&mut w, ClassId::Knight, 0.0, 6.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    w.tick();
    assert_eq!(w.target_of(minion), Some(first));
    let second = join(&mut w, ClassId::Knight, 0.0, -1.0, 0.0);
    run(&mut w, 1.0);
    assert_eq!(w.target_of(minion), Some(first), "a closer player does not distract it");
    assert!(w.remove_player(first));
    w.tick();
    assert_eq!(w.target_of(minion), Some(second));
}

#[test]
fn a_dead_or_hidden_target_frees_the_monster() {
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 0.0, 6.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    w.tick();
    assert_eq!(w.target_of(minion), Some(mage));
    w.strike(mage, 1000.0);
    w.tick();
    assert_eq!(w.target_of(minion), None);

    let rogue = join(&mut w, ClassId::Rogue, 0.0, 6.0, 0.0);
    let wolf = w.add_monster(MonsterKind::Werewolf, 0.0, 0.0, 1);
    w.tick();
    assert_eq!(w.target_of(wolf), Some(rogue));
    // Smoke Bomb hides the rogue at once.
    w.queue_input(rogue, input(Action::Skill2));
    w.tick();
    w.tick();
    assert_eq!(w.target_of(wolf), None);
}

#[test]
fn hitting_a_monster_from_afar_makes_it_fight_back() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 25.0, PI);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    w.tick();
    assert_eq!(w.target_of(minion), None, "the ranger is out of its aggro range");
    // Keep shooting at it; it strolls, so some arrows may miss.
    for _ in 0..160 {
        let shot = attack_at(&w, ranger, minion, Action::Attack);
        w.queue_input(ranger, shot);
        w.tick();
        if w.target_of(minion).is_some() {
            break;
        }
    }
    assert_eq!(w.target_of(minion), Some(ranger));
    let before = distance(&w, minion, ranger);
    run(&mut w, 2.0);
    assert!(distance(&w, minion, ranger) < before - 3.0, "and comes for them");
}

#[test]
fn dead_monsters_lie_still_then_disappear() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    let roster = w.drain_roster();
    assert_eq!(roster.spawned.len(), 1);
    let info = &roster.spawned[0];
    assert_eq!(info.id, minion);
    assert_eq!(info.name, "Skeleton Minion");
    assert_eq!(info.body, Body::Monster { kind: MonsterKind::SkeletonMinion });
    assert_eq!((info.level, info.max_hp), (1, 30));
    assert!(roster.despawned.is_empty());

    for _ in 0..100 {
        let swing = attack_at(&w, knight, minion, Action::Attack);
        w.queue_input(knight, swing);
        w.tick();
        if dead(&w, minion) {
            break;
        }
    }
    assert!(dead(&w, minion));
    assert_eq!(w.target_of(minion), None, "a corpse hunts nobody");
    let events = w.drain_events();
    assert!(events.contains(&Event::Died { id: minion, killer: Some(knight) }));
    run(&mut w, CORPSE_SECONDS - 0.5);
    assert!(dead(&w, minion), "the body stays a while");
    assert!(w.drain_roster().despawned.is_empty());
    run(&mut w, 1.0);
    assert!(state(&w, minion).is_none());
    assert_eq!(w.drain_roster(), fightworld_game::world::Roster { spawned: vec![], despawned: vec![minion] });
    assert_eq!(w.target_of(minion), None);
}

#[test]
fn monster_strength_grows_with_level() {
    let mut w = world();
    let low = join(&mut w, ClassId::Knight, 0.0, 2.0, 0.0);
    let high = join(&mut w, ClassId::Knight, 100.0, 2.0, 0.0);
    let weak = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    let strong = w.add_monster(MonsterKind::SkeletonMinion, 100.0, 0.0, 11);
    assert_eq!(w.info(weak).unwrap().max_hp, 30);
    assert_eq!(w.info(strong).unwrap().max_hp, 75);
    assert_eq!(w.info(strong).unwrap().level, 11);
    let capped = w.add_monster(MonsterKind::SkeletonMinion, 50.0, 50.0, 99);
    assert_eq!(w.info(capped).unwrap().level, MAX_LEVEL);
    run(&mut w, 1.0);
    let hits: Vec<(EntityId, u16)> = w
        .drain_events()
        .into_iter()
        .filter_map(|e| match e {
            Event::Damage { target, amount, .. } => Some((target, amount)),
            _ => None,
        })
        .collect();
    assert!(hits.contains(&(low, 6)), "{hits:?}");
    assert!(hits.contains(&(high, 10)), "{hits:?}");
}

#[test]
fn monster_attacks_hurt_everyone_in_reach() {
    let mut w = world();
    let player = join(&mut w, ClassId::Knight, 0.0, 3.0, 0.0);
    let golem = w.add_monster(MonsterKind::SkeletonGolem, 0.0, 0.0, 1);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 1.0, 2.2, 1);
    run(&mut w, 2.0);
    assert!(hp(&w, player) < max_hp(ClassId::Knight));
    assert!(hp(&w, minion) < 30, "the golem's blow caught the minion too");
    assert_eq!(w.target_of(minion), Some(player), "but monsters only hunt players");
    assert_eq!(w.target_of(golem), Some(player));
}

#[test]
fn stunned_monsters_stand_still_and_lose_their_swing() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    // The minion starts its swing at once; Shield Bash lands first and interrupts it.
    w.queue_input(knight, input(Action::Skill1));
    // The bash lands, and its push (0.15 s) is over, while the 1.2 s stun holds.
    run(&mut w, 0.5);
    assert!(state(&w, minion).unwrap().flags & FLAG_STUNNED != 0);
    w.drain_events();
    let before = state(&w, minion).unwrap();
    run(&mut w, 0.8);
    let after = state(&w, minion).unwrap();
    assert_eq!((after.x, after.z), (before.x, before.z));
    assert!(!acted(&w.drain_events(), minion));
    assert_eq!(hp(&w, knight), max_hp(ClassId::Knight), "the interrupted swing never lands");
}

#[test]
fn ranged_monsters_keep_their_distance_and_shoot() {
    let mut w = world();
    let player = join(&mut w, ClassId::Knight, 0.0, 15.0, 0.0);
    let mage = w.add_monster(MonsterKind::SkeletonMage, 0.0, 0.0, 1);
    run(&mut w, 3.0);
    let events = w.drain_events();
    assert!(events.iter().any(|e| matches!(e, Event::Action { id, anim: Anim::Cast, .. } if *id == mage)));
    assert!(events.iter().any(|e| matches!(e, Event::Shot { kind: ProjectileKind::Bolt, .. })));
    let d = distance(&w, mage, player);
    assert!((11.0..13.0).contains(&d), "it stopped at casting range, {d}");
}

#[test]
fn specials_are_used_at_their_range() {
    let mut w = world();
    join(&mut w, ClassId::Knight, 0.0, 9.0, 0.0);
    w.add_monster(MonsterKind::PlantWarrior, 0.0, 0.0, 1);
    run(&mut w, 1.0);
    let events = w.drain_events();
    assert!(events.iter().any(|e| matches!(e, Event::Shot { kind: ProjectileKind::Thorn, .. })));
}

#[test]
fn views_cover_only_what_is_near() {
    let mut w = world();
    let me = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let near = join(&mut w, ClassId::Knight, 50.0, 0.0, 0.0);
    let far = join(&mut w, ClassId::Knight, 120.0, 0.0, 0.0);
    let monster = w.add_monster(MonsterKind::SkeletonMinion, -60.0, 0.0, 1);
    let seen: Vec<EntityId> = w.states_for(me).iter().map(|s| s.id).collect();
    assert!(seen.contains(&me) && seen.contains(&near) && seen.contains(&monster));
    assert!(!seen.contains(&far));
    assert_eq!(w.states().len(), 4, "the full list still has everyone");
    assert!(w.states_for(999).is_empty());
}

#[test]
fn wide_monsters_are_hit_at_their_edge() {
    // Held 3.9 in front of a knight whose Slash reaches 3.0: only a body wider than a player's is touched.
    let edge_hit = |kind: MonsterKind| {
        let mut w = world();
        let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
        let m = w.add_monster(kind, 0.0, 3.9, 1);
        w.queue_input(knight, input(Action::Attack));
        for _ in 0..8 {
            w.place(m, 0.0, 3.9, PI);
            w.tick();
        }
        w.drain_events().iter().any(|e| matches!(e, Event::Damage { target, .. } if *target == m))
    };
    assert!(edge_hit(MonsterKind::SkeletonGolem));
    assert!(!edge_hit(MonsterKind::SkeletonMinion));
}

#[test]
fn a_crowd_of_monsters_spreads_out() {
    let mut w = world();
    join(&mut w, ClassId::Knight, 0.0, 8.0, 0.0);
    let crowd: Vec<EntityId> = (0..3).map(|_| w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1)).collect();
    run(&mut w, 4.0);
    for (i, a) in crowd.iter().enumerate() {
        for b in &crowd[i + 1..] {
            assert!(distance(&w, *a, *b) >= 0.8, "{a} and {b} overlap");
        }
    }
}

#[test]
fn a_roaming_boss_keeps_out_of_the_village() {
    let mut w = world();
    let knight = w.add_monster(MonsterKind::BlackKnight, 150.0, 0.0, 1);
    let mut roamed = 0.0f32;
    for _ in 0..(600.0 / TICK_DT) as u32 {
        w.tick();
        let s = state(&w, knight).unwrap();
        let from_village = s.x.hypot(s.z);
        assert!(from_village >= WILDS_INNER - 1.0, "it strolled into the village, {from_village} from the centre");
        roamed = roamed.max((s.x - 150.0).hypot(s.z));
    }
    assert!(roamed > 40.0, "it roams, but got only {roamed} away");
}

#[test]
fn a_roaming_boss_inside_the_village_walks_back_out() {
    let mut w = world();
    let knight = w.add_monster(MonsterKind::BlackKnight, 20.0, 0.0, 1);
    for _ in 0..(300.0 / TICK_DT) as u32 {
        w.tick();
        let s = state(&w, knight).unwrap();
        assert!(s.x.hypot(s.z) >= 19.0, "it walked deeper into the village, {} from the centre", s.x.hypot(s.z));
    }
    let s = state(&w, knight).unwrap();
    assert!(s.x.hypot(s.z) >= WILDS_INNER - 1.0, "it is still in the village, {} from the centre", s.x.hypot(s.z));
}

#[test]
fn a_monster_winding_up_holds_its_aim_so_a_step_aside_escapes() {
    let mut w = world();
    // The knight stands to the minion's east and walks north while the minion winds up (0.4 s).
    let knight = join(&mut w, ClassId::Knight, 1.8, 0.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    let north = MoveInput { seq: 0, move_x: 0.0, move_z: 1.0, aim_x: 0.0, aim_z: 1.0, action: Action::None };
    let mut facings = Vec::new();
    let mut swung = false;
    for _ in 0..10 {
        w.queue_input(knight, north);
        w.tick();
        swung |= acted(&w.drain_events(), minion);
        facings.push(state(&w, minion).unwrap().facing);
    }
    assert!(swung, "the minion swung");
    // From its first tick (the press) until the swing goes off on its eighth, it does not turn.
    assert!(facings[..8].iter().all(|f| *f == facings[0]), "{facings:?}");
    assert_ne!(facings[9], facings[0], "once the swing is over it turns to its target again");
    assert_eq!(hp(&w, knight), max_hp(ClassId::Knight), "the swing went where the knight was");
}

/// Whom `monster` picked a fight with, in order.
fn aggros(events: &[Event], monster: EntityId) -> Vec<EntityId> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Aggro { id, target } if *id == monster => Some(*target),
            _ => None,
        })
        .collect()
}

#[test]
fn a_monster_says_once_whom_it_picks_a_fight_with() {
    let mut w = world();
    let first = join(&mut w, ClassId::Knight, 0.0, 6.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    w.tick();
    let second = join(&mut w, ClassId::Knight, 0.0, -1.0, 0.0);
    run(&mut w, 1.0);
    assert_eq!(aggros(&w.drain_events(), minion), vec![first], "once, and not again for a closer player");
    assert!(w.remove_player(first));
    w.tick();
    assert_eq!(aggros(&w.drain_events(), minion), vec![second], "a new target is news");
}

#[test]
fn a_strolling_monster_says_nothing() {
    let mut w = world();
    join(&mut w, ClassId::Knight, 30.0, 0.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    run(&mut w, 3.0);
    assert!(aggros(&w.drain_events(), minion).is_empty());
}

#[test]
fn a_monster_shot_from_afar_says_whom_it_turns_on() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 25.0, PI);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 0.0, 1);
    let mut heard = Vec::new();
    for _ in 0..160 {
        let shot = attack_at(&w, ranger, minion, Action::Attack);
        w.queue_input(ranger, shot);
        w.tick();
        heard.extend(w.drain_events());
        if w.target_of(minion).is_some() {
            break;
        }
    }
    run(&mut w, 1.0);
    heard.extend(w.drain_events());
    assert_eq!(aggros(&heard, minion), vec![ranger]);
}
