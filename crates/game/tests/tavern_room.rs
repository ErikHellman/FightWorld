use std::sync::OnceLock;

use fightworld_game::layout;
use fightworld_game::map::{PLAYER_RADIUS, WORLD_RADIUS, WorldMap};
use fightworld_game::models::model_index;
use fightworld_game::tavern::{BUILDING_X, BUILDING_Z, TAVERN, in_room, keep_inside, passage};

fn world() -> &'static WorldMap {
    static MAP: OnceLock<WorldMap> = OnceLock::new();
    MAP.get_or_init(|| WorldMap::generate(1))
}

#[test]
fn the_room_lies_beyond_sight_of_the_world() {
    // Snapshots reach 80 units; nothing in the playable circle may see into the room.
    let nearest = (TAVERN.z - TAVERN.half_depth) - WORLD_RADIUS;
    assert!(nearest > 80.0 + 50.0, "the room is {nearest} units from the world's edge");
    assert!(in_room(TAVERN.x, TAVERN.z));
    assert!(!in_room(0.0, 0.0));
    assert!(!in_room(TAVERN.entrance.x, TAVERN.entrance.z));
    assert!(in_room(TAVERN.exit.x, TAVERN.exit.z));
}

#[test]
fn walls_keep_a_player_inside() {
    let map = WorldMap::empty(WORLD_RADIUS);
    let (mut x, mut z) = (TAVERN.x, TAVERN.z);
    for _ in 0..200 {
        (x, z) = map.step(x, z, 1.0, 1.0, 7.0, 0.05);
    }
    let reach_x = TAVERN.half_width - TAVERN.wall - PLAYER_RADIUS;
    let reach_z = TAVERN.half_depth - TAVERN.wall - PLAYER_RADIUS;
    assert!(x <= TAVERN.x + reach_x + 1e-4 && z <= TAVERN.z + reach_z + 1e-4, "got ({x}, {z})");
    assert!(in_room(x, z));
    assert_eq!(keep_inside(TAVERN.x - 50.0, TAVERN.z, PLAYER_RADIUS), (TAVERN.x - reach_x, TAVERN.z));
}

#[test]
fn doorways_lead_in_and_out() {
    let inside = passage(TAVERN.entrance.x, TAVERN.entrance.z).expect("the entrance");
    assert!(in_room(inside.to_x, inside.to_z));
    let outside = passage(TAVERN.exit.x, TAVERN.exit.z).expect("the exit");
    assert!(!in_room(outside.to_x, outside.to_z));
    assert_eq!(passage(TAVERN.x, TAVERN.z), None);
}

#[test]
fn arrivals_are_not_doorways() {
    for door in [TAVERN.entrance, TAVERN.exit] {
        assert_eq!(passage(door.to_x, door.to_z), None, "arriving at ({}, {})", door.to_x, door.to_z);
    }
}

#[test]
fn the_tavern_stands_where_its_entrance_expects() {
    let map = world();
    let tavern = map.placements.iter().find(|p| p.model == model_index("building_tavern_blue")).unwrap();
    assert_eq!((tavern.x, tavern.z), (BUILDING_X, BUILDING_Z));
    // A player pressed against the front of the building stands in the entrance.
    let closest = tavern.collider + PLAYER_RADIUS;
    let gap = (TAVERN.entrance.x - tavern.x).hypot(TAVERN.entrance.z - tavern.z) - closest;
    assert!((0.0..TAVERN.entrance.radius).contains(&gap), "gap {gap}");
    // ...and walking straight at the door gets there.
    let (mut x, mut z) = (TAVERN.entrance.to_x, -16.0);
    assert!(!map.blocked(TAVERN.exit.to_x, TAVERN.exit.to_z, PLAYER_RADIUS + 0.5));
    for _ in 0..100 {
        (x, z) = map.step(x, z, 0.0, -1.0, 7.0, 0.05);
        if passage(x, z).is_some() {
            return;
        }
    }
    panic!("never reached the entrance; stopped at ({x}, {z})");
}

#[test]
fn every_map_has_the_furnished_room() {
    for map in [world(), &WorldMap::empty(100.0)] {
        let inside = map.placements.iter().filter(|p| in_room(p.x, p.z)).count();
        assert!(inside >= 40, "{inside} placements in the room");
        assert!(map.placements.iter().any(|p| p.model == model_index("bar_straight_A")));
        // Nothing solid stands on either side of a doorway.
        for door in [TAVERN.entrance, TAVERN.exit] {
            assert!(!map.blocked(door.to_x, door.to_z, PLAYER_RADIUS));
        }
    }
    let (placements, _) = layout::tavern_room();
    assert!(placements.iter().all(|p| in_room(p.x, p.z)));
}

#[test]
fn the_innkeeper_can_be_reached_across_the_bar() {
    let map = WorldMap::empty(WORLD_RADIUS);
    let (mut x, mut z) = (TAVERN.innkeeper_x, TAVERN.z);
    for _ in 0..100 {
        (x, z) = map.step(x, z, 0.0, 1.0, 7.0, 0.05);
    }
    let distance = (x - TAVERN.innkeeper_x).hypot(z - TAVERN.innkeeper_z);
    assert!(distance < 4.0, "stopped {distance} from the innkeeper at ({x}, {z})");
}
