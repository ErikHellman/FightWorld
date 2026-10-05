use std::sync::OnceLock;

use fightworld_game::creeks::CREEK_POINTS;
use fightworld_game::map::{PLAYER_RADIUS, WADE_SPEED_FACTOR, WORLD_RADIUS, WorldMap};
use fightworld_game::models::{MODELS, model_index};
use fightworld_game::zones::{FARM, GRAVEYARD, HOMESTEADS, TEMPLE, TOWERS, VILLAGE, ZONES};
use fightworld_protocol::ZoneKind;

fn world() -> &'static WorldMap {
    static MAP: OnceLock<WorldMap> = OnceLock::new();
    MAP.get_or_init(|| WorldMap::generate(1))
}

#[test]
fn empty_map_moves_freely() {
    let map = WorldMap::empty(100.0);
    let (x, z) = map.step(0.0, 0.0, 1.0, 0.0, 7.0, 0.05);
    assert!((x - 0.35).abs() < 1e-5 && z == 0.0);
    assert!(!map.in_creek(0.0, 0.0));
}

#[test]
fn position_is_clamped_to_the_world_circle() {
    let map = WorldMap::empty(100.0);
    let (x, z) = map.step(70.0, 70.0, 1.0, 1.0, 100.0, 1.0);
    assert!((x.hypot(z) - 100.0).abs() < 1e-3);
    assert!((x - z).abs() < 1e-3);
}

#[test]
fn non_finite_direction_is_ignored() {
    let map = WorldMap::empty(100.0);
    assert_eq!(map.step(1.0, 2.0, f32::NAN, 1.0, 7.0, 0.05), (1.0, 2.0));
    assert_eq!(map.step(1.0, 2.0, f32::MAX, f32::MAX, 7.0, 0.05), (1.0, 2.0));
}

#[test]
fn buildings_block_movement() {
    let map = world();
    let tavern = map.placements.iter().find(|p| p.model == model_index("building_tavern_blue")).unwrap();
    let (mut x, mut z) = (tavern.x, tavern.z + tavern.collider + PLAYER_RADIUS + 1.0);
    for _ in 0..60 {
        (x, z) = map.step(x, z, 0.0, -1.0, 7.0, 0.05);
    }
    let gap = (x - tavern.x).hypot(z - tavern.z);
    assert!(gap >= tavern.collider + PLAYER_RADIUS - 1e-3, "walked into the tavern: {gap}");
    assert!(gap < tavern.collider + PLAYER_RADIUS + 0.5, "never reached the wall: {gap}");
}

#[test]
fn wading_is_slower() {
    let map = world();
    let (x, z) = map.creeks[0][CREEK_POINTS / 2];
    assert!(map.in_creek(x, z));
    let (nx, nz) = map.step(x, z, 1.0, 0.0, 7.0, 0.05);
    assert!(((nx - x).hypot(nz - z) - 7.0 * 0.05 * WADE_SPEED_FACTOR).abs() < 1e-4);
}

#[test]
fn spawn_area_is_open_ground() {
    let map = world();
    for i in 0..16 {
        let angle = i as f32 * 0.4;
        let (x, z) = (angle.cos() * 4.0, angle.sin() * 4.0);
        assert_eq!(map.step(x, z, 0.0, 0.0, 7.0, 0.05), (x, z));
        assert!(!map.in_creek(x, z));
    }
}

#[test]
fn world_data_describes_the_map() {
    let map = world();
    let data = map.to_world_data();
    assert_eq!(data.radius, WORLD_RADIUS);
    assert_eq!(data.grid_size, 291);
    assert_eq!(data.heights.len(), 291 * 291 * 2);
    assert_eq!(data.origin, -290.0);
    assert!(data.max_height > data.min_height);
    assert_eq!(data.models.len(), MODELS.len());
    assert_eq!(data.models[model_index("crypt") as usize].name, "crypt");
    assert_eq!(data.placements, map.placements);
    assert_eq!(data.creeks.len(), map.creeks.len());
    assert_eq!(data.creeks[0].len(), CREEK_POINTS);
    assert_eq!(data.player_radius, PLAYER_RADIUS);
}

#[test]
fn world_data_names_every_zone() {
    let data = world().to_world_data();
    assert_eq!(data.zones.len(), ZONES.len());
    for (info, zone) in data.zones.iter().zip(ZONES.iter()) {
        assert_eq!((info.kind, info.x, info.z, info.radius), (zone.kind, zone.x, zone.z, zone.radius));
    }
    assert_eq!(data.zones[VILLAGE].kind, ZoneKind::Village);
    assert_eq!(data.zones[FARM].kind, ZoneKind::Farm);
    assert_eq!(data.zones[TEMPLE].kind, ZoneKind::Temple);
    assert_eq!(data.zones[GRAVEYARD].kind, ZoneKind::Graveyard);
    assert!(HOMESTEADS.iter().all(|&i| data.zones[i].kind == ZoneKind::Homestead));
    assert!(TOWERS.iter().all(|&i| data.zones[i].kind == ZoneKind::Tower));
}

#[test]
fn generation_is_deterministic() {
    assert_eq!(WorldMap::generate(5).to_world_data(), WorldMap::generate(5).to_world_data());
}

#[test]
fn wider_bodies_stop_further_from_obstacles() {
    let map = world();
    let tavern = map.placements.iter().find(|p| p.model == model_index("building_tavern_blue")).unwrap();
    let stop = |radius: f32| {
        let (mut x, mut z) = (tavern.x, tavern.z + tavern.collider + 4.0);
        for _ in 0..60 {
            (x, z) = map.step_with(x, z, 0.0, -1.0, 7.0, 0.05, radius);
        }
        (x - tavern.x).hypot(z - tavern.z)
    };
    assert!(stop(PLAYER_RADIUS) >= tavern.collider + PLAYER_RADIUS - 1e-3);
    assert!(stop(1.1) >= tavern.collider + 1.1 - 1e-3);
    assert!(stop(1.1) > stop(PLAYER_RADIUS) + 0.5);
    // A player-sized body moves exactly as before.
    assert_eq!(map.step_with(1.0, 2.0, 0.3, 0.4, 7.0, 0.05, PLAYER_RADIUS), map.step(1.0, 2.0, 0.3, 0.4, 7.0, 0.05));
}
