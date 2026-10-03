use std::collections::BTreeMap;

use fightworld_game::clock::{DAWN_SECONDS, DAY_SECONDS, DUSK_SECONDS, START_SECONDS};
use fightworld_game::map::WorldMap;
use fightworld_game::monsters::defs::{level_at, monster};
use fightworld_game::monsters::spawn::{SPAWN_CLEARANCE, in_habitat, population_target};
use fightworld_game::movement::TICK_DT;
use fightworld_game::world::{VIEW_RADIUS, World};
use fightworld_protocol::{Appearance, Body, ClassId, EntityId, EntityInfo, EntityState, FLAG_DEAD, MonsterKind};

const NIGHT: f32 = DAWN_SECONDS + DAY_SECONDS + DUSK_SECONDS + 1.0;

fn world(map: WorldMap) -> World {
    let mut w = World::new(map);
    w.set_spawning(true);
    w
}

fn join(w: &mut World, x: f32, z: f32) -> EntityId {
    let id =
        w.add_player("P", Appearance { class: ClassId::Knight, color_scheme: 0, show_headgear: true, show_back: true });
    w.place(id, x, z, 0.0);
    id
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

fn kind_of(info: &EntityInfo) -> Option<MonsterKind> {
    match info.body {
        Body::Monster { kind } => Some(kind),
        Body::Player { .. } => None,
    }
}

fn state(w: &World, id: EntityId) -> EntityState {
    w.states().into_iter().find(|s| s.id == id).unwrap()
}

/// Living monsters by kind.
fn census(w: &World) -> BTreeMap<MonsterKind, usize> {
    let mut count = BTreeMap::new();
    for info in w.infos() {
        if let Some(kind) = kind_of(&info)
            && state(w, info.id).flags & FLAG_DEAD == 0
        {
            *count.entry(kind).or_default() += 1;
        }
    }
    count
}

fn living(w: &World) -> usize {
    census(w).values().sum()
}

#[test]
fn the_clock_runs_with_the_world() {
    let mut w = World::new(WorldMap::empty(100.0));
    assert_eq!(w.clock().seconds(), START_SECONDS);
    run(&mut w, 1.0);
    assert!((w.clock().seconds() - START_SECONDS - 1.0).abs() < 1e-3);
    w.set_clock(NIGHT);
    assert!(w.clock().is_night());
}

#[test]
fn nobody_online_means_no_monsters() {
    let mut w = world(WorldMap::empty(250.0));
    run(&mut w, 10.0);
    assert!(w.infos().is_empty());
    // Spawning is something a world is asked to do.
    let mut quiet = World::new(WorldMap::empty(250.0));
    join(&mut quiet, 0.0, 0.0);
    run(&mut quiet, 10.0);
    assert_eq!(quiet.infos().len(), 1);
}

#[test]
fn monsters_come_until_the_population_target_is_reached() {
    let mut w = world(WorldMap::empty(250.0));
    join(&mut w, 0.0, 0.0);
    run(&mut w, 20.0);
    let early = living(&w);
    assert!(early > 5 && early <= 21, "about one a second, got {early}");
    run(&mut w, 50.0);
    assert_eq!(living(&w), population_target(1, false));
    run(&mut w, 10.0);
    assert_eq!(living(&w), population_target(1, false), "and no more");
}

#[test]
fn spawns_keep_to_habitats_and_away_from_players_and_obstacles() {
    let mut w = world(WorldMap::generate(1));
    let players: Vec<EntityId> = [(0.0, 0.0), (115.0, -105.0), (150.0, 0.0), (-150.0, 0.0), (0.0, 220.0)]
        .map(|(x, z)| join(&mut w, x, z))
        .into();
    let mut seen = 0;
    for _ in 0..(90.0 / TICK_DT) as u32 {
        w.tick();
        for info in w.drain_roster().spawned {
            let kind = kind_of(&info).unwrap();
            let def = monster(kind);
            let at = state(&w, info.id);
            let map = w.map();
            assert!(in_habitat(def.habitat, at.x, at.z, map.radius), "{kind:?} outside its habitat at {at:?}");
            assert!(!map.blocked(at.x, at.z, def.radius), "{kind:?} inside something at {at:?}");
            assert!(!map.in_creek(at.x, at.z), "{kind:?} in a creek at {at:?}");
            for &p in &players {
                let p = state(&w, p);
                if p.flags & FLAG_DEAD == 0 {
                    assert!((p.x - at.x).hypot(p.z - at.z) >= SPAWN_CLEARANCE, "{kind:?} spawned in sight");
                }
            }
            assert_eq!(info.level, level_at(def, at.x, at.z, false));
            seen += 1;
        }
    }
    assert!(seen >= population_target(players.len(), false), "only {seen} spawned");
}

#[test]
fn limits_hold_and_a_slain_boss_stays_away_for_its_delay() {
    let mut w = world(WorldMap::empty(250.0));
    for i in 0..11 {
        join(&mut w, i as f32 * 2.0, 0.0);
    }
    let golem = w.add_monster(MonsterKind::SkeletonGolem, 115.0, -105.0, 9);
    w.strike(golem, 1e6);
    let mut golem_back = None;
    for second in 0..700 {
        run(&mut w, 1.0);
        let census = census(&w);
        for (kind, count) in &census {
            if let Some(limit) = monster(*kind).limit {
                assert!(*count as u32 <= limit, "{count} {kind:?} at once");
            }
        }
        if census.contains_key(&MonsterKind::SkeletonGolem) {
            assert!(second >= 295, "the golem came back after {second} s");
            golem_back = Some(second);
            break;
        }
        // Keep the spawner busy by slaying a monster every second.
        let victim = w.infos().into_iter().find(|i| kind_of(i).is_some() && state(&w, i.id).flags & FLAG_DEAD == 0);
        if let Some(victim) = victim {
            w.strike(victim.id, 1e6);
        }
    }
    assert!(golem_back.is_some(), "the golem never came back");
}

#[test]
fn night_brings_werewolves_and_stronger_monsters_and_dawn_sends_wolves_home() {
    let mut w = world(WorldMap::empty(250.0));
    for i in 0..11 {
        join(&mut w, i as f32 * 2.0, 0.0);
    }
    w.set_clock(NIGHT);
    for _ in 0..(90.0 / TICK_DT) as u32 {
        w.tick();
        for info in w.drain_roster().spawned {
            let at = state(&w, info.id);
            assert_eq!(info.level, level_at(monster(kind_of(&info).unwrap()), at.x, at.z, true));
        }
    }
    assert!(w.clock().is_night());
    assert_eq!(living(&w), population_target(11, true));
    let wolves: Vec<EntityId> =
        w.infos().into_iter().filter(|i| kind_of(i) == Some(MonsterKind::Werewolf)).map(|i| i.id).collect();
    assert!(!wolves.is_empty(), "no werewolves came out");

    w.set_clock(DAWN_SECONDS + 1.0);
    w.tick();
    assert!(!census(&w).contains_key(&MonsterKind::Werewolf), "werewolves linger by day");
    let gone = w.drain_roster().despawned;
    assert!(wolves.iter().all(|id| gone.contains(id)));
}

#[test]
fn nothing_spawns_where_a_player_could_see_it() {
    const { assert!(SPAWN_CLEARANCE >= VIEW_RADIUS, "monsters would pop into view") }
}

#[test]
fn a_spawn_with_no_free_spot_does_not_spend_the_interval() {
    let mut w = world(WorldMap::empty(250.0));
    // Players on a grid watch every spot of the map.
    let players: Vec<EntityId> = (-2..=2)
        .flat_map(|i| (-2..=2).map(move |j| (i as f32 * 100.0, j as f32 * 100.0)))
        .map(|(x, z)| join(&mut w, x, z))
        .collect();
    run(&mut w, 5.0);
    assert_eq!(living(&w), 0, "nothing can spawn in sight of everyone");
    // As soon as the ground clears, the next tick brings a monster instead of waiting out an interval.
    for &p in &players {
        w.place(p, 0.0, 0.0, 0.0);
    }
    run(&mut w, 0.1);
    assert!(living(&w) >= 1, "the failed tries held the spawner back");
}

#[test]
fn a_werewolf_in_sight_of_a_player_waits_for_dawn_to_pass_unseen() {
    let mut w = world(WorldMap::empty(250.0));
    let player = join(&mut w, 190.0, 0.0);
    w.set_clock(NIGHT);
    // Out of the werewolf's aggro range, within sight.
    let wolf = w.add_monster(MonsterKind::Werewolf, 150.0, 0.0, 1);
    w.set_clock(DAWN_SECONDS + 1.0);
    run(&mut w, 1.0);
    assert!(w.infos().iter().any(|i| i.id == wolf), "it vanished in front of the player");
    assert!(w.remove_player(player));
    w.tick();
    assert!(!w.infos().iter().any(|i| i.id == wolf), "and slips away once unobserved");
}
