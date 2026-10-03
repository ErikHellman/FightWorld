use fightworld_game::combat::defs::Effect;
use fightworld_game::map::WORLD_RADIUS;
use fightworld_game::monsters::defs::{
    Habitat, LEVEL_DISTANCE, MAX_LEVEL, MONSTERS, damage_factor, level_at, max_hp_at, monster,
};
use fightworld_game::monsters::spawn::{
    FOREST_EDGE_DEPTH, MAX_POPULATION, MIN_POPULATION, WILDS_INNER, choose_kind, habitat_point, in_habitat,
    population_target, spawn_interval,
};
use fightworld_game::movement::PLAYER_SPEED;
use fightworld_game::rng::Rng;
use fightworld_game::zones::{FARM, GRAVEYARD, ZONES};
use fightworld_protocol::MonsterKind;

#[test]
fn the_table_has_one_entry_per_kind_in_order() {
    for (i, kind) in MonsterKind::ALL.into_iter().enumerate() {
        assert_eq!(MONSTERS[i].kind, kind);
        assert_eq!(monster(kind).kind, kind);
    }
}

#[test]
fn every_monster_can_reach_what_it_attacks_and_be_outrun() {
    for def in &MONSTERS {
        assert!(def.max_hp > 0.0 && def.radius > 0.0 && def.radius <= 1.2, "{}", def.name);
        assert!(def.speed > 0.0 && def.speed < PLAYER_SPEED, "{} must be slower than a player", def.name);
        assert!(def.aggro >= def.reach, "{} attacks from beyond where it notices", def.name);
        assert!(def.weight > 0 && def.attack.cooldown > 0.0, "{}", def.name);
        // It stops closing in at `reach`, so its attack must reach at least that far.
        match def.attack.effect {
            Effect::Arc { range, .. } => assert!(range > def.reach, "{} swings short", def.name),
            Effect::Shots { shot, .. } => assert!(shot.range > def.reach + 2.0, "{} shoots short", def.name),
            _ => panic!("{} attacks with something other than a swing or a shot", def.name),
        }
        if let Some(special) = &def.special {
            assert!(special.min_range <= special.max_range && special.skill.cooldown > 0.0, "{}", def.name);
        }
    }
}

#[test]
fn the_kinds_live_where_the_spec_puts_them() {
    use MonsterKind::*;
    for kind in [SkeletonMinion, SkeletonRogue, SkeletonWarrior, SkeletonMage, Necromancer, SkeletonGolem] {
        assert_eq!(monster(kind).habitat, Habitat::Graveyard);
    }
    assert_eq!(monster(OrcRaider).habitat, Habitat::Wilds);
    assert_eq!(monster(OrcBrute).habitat, Habitat::Wilds);
    assert_eq!(monster(PlantWarrior).habitat, Habitat::ForestEdge);
    assert!(monster(Werewolf).night_only);
    assert!(MONSTERS.iter().filter(|d| d.night_only).all(|d| d.kind == Werewolf));
    assert!(monster(BlackKnight).roams && monster(BlackKnight).limit == Some(1));
    assert_eq!(monster(SkeletonGolem).limit, Some(1));
    assert!(monster(SkeletonGolem).respawn_delay > 0.0 && monster(BlackKnight).respawn_delay > 0.0);
}

#[test]
fn levels_rise_with_distance_and_at_night_up_to_the_cap() {
    let minion = monster(MonsterKind::SkeletonMinion);
    assert_eq!(level_at(minion, 0.0, 0.0, false), 1);
    assert_eq!(level_at(minion, 0.0, 0.0, true), 2);
    assert_eq!(level_at(minion, 5.0 * LEVEL_DISTANCE + 1.0, 0.0, false), 6);
    let golem = monster(MonsterKind::SkeletonGolem);
    assert_eq!(level_at(golem, 0.0, 0.0, false), 1 + golem.level_bonus);
    assert_eq!(level_at(minion, 1e9, 0.0, true), MAX_LEVEL);
    assert_eq!(level_at(minion, f32::INFINITY, 0.0, false), MAX_LEVEL);
    assert_eq!(level_at(minion, f32::NAN, 0.0, false), 1);
}

#[test]
fn health_and_damage_grow_with_level() {
    let minion = monster(MonsterKind::SkeletonMinion);
    assert_eq!(max_hp_at(minion, 1), minion.max_hp);
    assert_eq!(max_hp_at(minion, 11), (minion.max_hp * 2.5).round());
    assert_eq!(max_hp_at(minion, 0), minion.max_hp);
    assert_eq!(damage_factor(1), 1.0);
    assert!((damage_factor(11) - 1.6).abs() < 1e-5);
}

#[test]
fn population_follows_players_online_and_night() {
    assert_eq!(population_target(0, false), 0);
    assert_eq!(population_target(0, true), 0);
    assert_eq!(population_target(1, false), MIN_POPULATION);
    assert_eq!(population_target(11, false), MAX_POPULATION);
    assert_eq!(population_target(30, false), MAX_POPULATION);
    assert_eq!(population_target(1, true), 44);
    assert_eq!(population_target(30, true), 66);
    assert!(spawn_interval(true) < spawn_interval(false));
}

#[test]
fn choosing_a_kind_respects_night_limits_and_delays() {
    let mut rng = Rng::new(3);
    let mut by_day = std::collections::BTreeSet::new();
    for _ in 0..3000 {
        by_day.insert(choose_kind(&mut rng, false, |_| 0, |_| false).unwrap());
    }
    assert!(!by_day.contains(&MonsterKind::Werewolf));
    assert_eq!(by_day.len(), MonsterKind::ALL.len() - 1, "every day kind turns up: {by_day:?}");

    let mut at_night = std::collections::BTreeSet::new();
    for _ in 0..3000 {
        at_night.insert(choose_kind(&mut rng, true, |_| 0, |_| false).unwrap());
    }
    assert!(at_night.contains(&MonsterKind::Werewolf));

    for _ in 0..3000 {
        let kind = choose_kind(
            &mut rng,
            false,
            |kind| u32::from(kind == MonsterKind::BlackKnight),
            |kind| kind == MonsterKind::SkeletonGolem,
        );
        assert_ne!(kind, Some(MonsterKind::BlackKnight), "the one Black Knight is already out");
        assert_ne!(kind, Some(MonsterKind::SkeletonGolem), "the golem is still waiting to return");
    }
    assert_eq!(choose_kind(&mut rng, false, |_| 0, |_| true), None);
}

#[test]
fn habitat_points_land_in_their_areas() {
    let mut rng = Rng::new(9);
    let graveyard = &ZONES[GRAVEYARD];
    for _ in 0..500 {
        let (x, z) = habitat_point(&mut rng, Habitat::Graveyard, WORLD_RADIUS);
        assert!((x - graveyard.x).hypot(z - graveyard.z) <= graveyard.radius + 10.0 + 1e-3);
        assert!(in_habitat(Habitat::Graveyard, x, z, WORLD_RADIUS));

        let (x, z) = habitat_point(&mut rng, Habitat::ForestEdge, WORLD_RADIUS);
        let d = x.hypot(z);
        assert!((WORLD_RADIUS - FOREST_EDGE_DEPTH - 1e-3..=WORLD_RADIUS - 6.0 + 1e-3).contains(&d), "{d}");

        for habitat in [Habitat::Wilds, Habitat::Anywhere] {
            let (x, z) = habitat_point(&mut rng, habitat, WORLD_RADIUS);
            assert!(x.hypot(z) >= WILDS_INNER - 1e-3 && x.hypot(z) <= WORLD_RADIUS - 6.0 + 1e-3);
        }
    }
    // The wilds keep out of the village, the farm and the graveyard; the graveyard is its own habitat.
    assert!(!in_habitat(Habitat::Wilds, 0.0, 0.0, WORLD_RADIUS));
    assert!(!in_habitat(Habitat::Wilds, ZONES[FARM].x, ZONES[FARM].z, WORLD_RADIUS));
    assert!(!in_habitat(Habitat::Wilds, graveyard.x, graveyard.z, WORLD_RADIUS));
    assert!(in_habitat(Habitat::Graveyard, graveyard.x, graveyard.z, WORLD_RADIUS));
    assert!(!in_habitat(Habitat::ForestEdge, 0.0, 100.0, WORLD_RADIUS));
}

#[test]
fn every_monster_is_in_the_client_manifest() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../client/public/assets/manifest.json");
    let manifest = std::fs::read_to_string(path).expect("run node tools/import-assets/import.mjs");
    for kind in MonsterKind::ALL {
        assert!(manifest.contains(&format!("\"{kind:?}\":")), "{kind:?} missing from manifest");
    }
}
