use std::f32::consts::FRAC_PI_6;
use std::sync::OnceLock;

use fightworld_game::bridges::{BRIDGE_CLEARANCE, height_on, keep_off_sides, on_bridge};
use fightworld_game::creeks::dist_to_creeks;
use fightworld_game::map::{PLAYER_RADIUS, WADE_HALF_WIDTH, WADE_SPEED_FACTOR, WATER_ABOVE_BED, WorldMap};
use fightworld_game::models::{MODELS, model_index};
use fightworld_game::zones::ZONES;
use fightworld_protocol::Bridge;

fn world() -> &'static WorldMap {
    static MAP: OnceLock<WorldMap> = OnceLock::new();
    MAP.get_or_init(|| WorldMap::generate(1))
}

/// The point `along` the bridge from its middle and `across` to its side.
fn at(b: &Bridge, along: f32, across: f32) -> (f32, f32) {
    let (dx, dz) = (b.rot.sin(), b.rot.cos());
    (b.x + dx * along + dz * across, b.z + dz * along - dx * across)
}

/// A deck 10.8 long and 1.4 wide running along +Z through (10, -5). The same fixture as
/// client/src/world/bridges.test.ts.
fn straight() -> Bridge {
    Bridge {
        model: 0,
        x: 10.0,
        z: -5.0,
        rot: 0.0,
        model_rot: -FRAC_PI_6,
        scale: 6.0,
        half_length: 5.4,
        half_width: 0.7,
        base: 2.0,
        rise: 1.2,
    }
}

#[test]
fn a_bridge_is_a_rectangle_along_its_heading() {
    let b = [straight()];
    assert!(on_bridge(&b, 10.0, -5.0));
    assert!(on_bridge(&b, 10.69, 0.3));
    assert!(!on_bridge(&b, 10.71, -5.0), "beyond its side");
    assert!(!on_bridge(&b, 10.0, 0.41), "beyond its end");
    let turned = [Bridge { rot: std::f32::consts::FRAC_PI_2, ..straight() }];
    assert!(on_bridge(&turned, 15.3, -5.0), "it runs along +X now");
    assert!(!on_bridge(&turned, 10.0, -5.71));
    assert!(!on_bridge(&[], 10.0, -5.0));
}

#[test]
fn the_deck_arches_from_the_banks() {
    let b = straight();
    assert_eq!(height_on(&[b], 10.0, -5.0), Some(3.2));
    assert!((height_on(&[b], 10.0, 0.4).unwrap() - 2.0).abs() < 1e-5);
    let half = height_on(&[b], 10.5, -2.3).unwrap();
    assert!((half - (2.0 + 1.2 * 0.9375)).abs() < 1e-5, "{half}");
    assert_eq!(height_on(&[b], 20.0, -5.0), None);
}

#[test]
fn the_sides_of_a_deck_are_walls() {
    let b = [straight()];
    let r = 0.5;
    // From the middle of the deck, a step sideways ends at the kerb.
    assert_eq!(keep_off_sides(&b, 10.0, -5.0, 11.5, -5.0, r), (10.7, -5.0));
    assert_eq!(keep_off_sides(&b, 10.0, -5.0, 9.0, -4.0, r), (9.3, -4.0));
    // Along the deck, and off its end, the way is free.
    assert_eq!(keep_off_sides(&b, 10.0, -5.0, 10.0, -3.0, r), (10.0, -3.0));
    assert_eq!(keep_off_sides(&b, 10.5, -0.2, 10.9, 0.5, r), (10.9, 0.5));
    // Beside the bridge, nobody climbs over the kerb: the body stops against it.
    assert_eq!(keep_off_sides(&b, 12.0, -5.0, 11.0, -5.0, r), (11.2, -5.0));
    assert_eq!(keep_off_sides(&b, 8.0, -6.0, 9.4, -6.0, r), (8.8, -6.0));
    // The ends are open, in line with the deck.
    assert_eq!(keep_off_sides(&b, 10.0, -11.0, 10.0, -10.0, r), (10.0, -10.0));
    assert_eq!(keep_off_sides(&b, 10.6, 1.0, 10.6, 0.3, r), (10.6, 0.3));
    // Passing by the end, or far away, is nobody's business.
    assert_eq!(keep_off_sides(&b, 12.0, -11.0, 12.0, -10.0, r), (12.0, -10.0));
    assert_eq!(keep_off_sides(&b, 30.0, 30.0, 31.0, 31.0, r), (31.0, 31.0));
    assert_eq!(keep_off_sides(&[], 10.0, -5.0, 11.5, -5.0, r), (11.5, -5.0));
}

#[test]
fn walking_sideways_on_a_bridge_stops_at_the_kerb() {
    let map = world();
    let b = &map.bridges[0];
    let (dx, dz) = (b.rot.sin(), b.rot.cos());
    // Across the deck: to its side, and no further.
    let (mut x, mut z) = (b.x, b.z);
    for _ in 0..20 {
        (x, z) = map.step(x, z, dz, -dx, 7.0, 0.05);
    }
    let (kx, kz) = at(b, 0.0, b.half_width);
    assert!((x - kx).hypot(z - kz) < 1e-3, "stopped at ({x}, {z}), not the kerb ({kx}, {kz})");
    assert!(!map.in_creek(x, z), "still on the deck");
    // Wading beside it and walking at it: the body meets the side and stays in the water.
    let (mut x, mut z) = at(b, 1.0, b.half_width + 2.0);
    for _ in 0..20 {
        (x, z) = map.step(x, z, -dz, dx, 7.0, 0.05);
    }
    let (wx, wz) = at(b, 1.0, b.half_width + PLAYER_RADIUS);
    assert!((x - wx).hypot(z - wz) < 1e-3, "stopped at ({x}, {z}), not beside the kerb ({wx}, {wz})");
    assert!(map.in_creek(x, z));
}

#[test]
fn the_model_is_turned_so_its_deck_runs_along_the_heading() {
    // The hexagon-pack bridge's deck runs 30 degrees off the model's Z axis.
    for b in &world().bridges {
        assert!((b.rot - b.model_rot - FRAC_PI_6).abs() < 1e-5, "rot {} model_rot {}", b.rot, b.model_rot);
        assert!(b.half_width * 2.0 > 2.0 * PLAYER_RADIUS, "a player fits on the deck");
        assert!(b.half_length < b.scale, "the deck ends inside the model");
    }
}

#[test]
fn every_creek_has_a_bridge_across_it() {
    for seed in 0..40 {
        let map = WorldMap::generate(seed);
        assert_eq!(map.bridges.len(), map.creeks.len(), "seed {seed}");
        for (b, creek) in map.bridges.iter().zip(&map.creeks) {
            let own = std::slice::from_ref(creek);
            assert!(dist_to_creeks(own, b.x, b.z) < 0.1, "seed {seed}: it stands in the water");
            for end in [-1.0, 1.0] {
                let (x, z) = at(b, end * b.half_length, 0.0);
                assert!(dist_to_creeks(&map.creeks, x, z) > WADE_HALF_WIDTH, "seed {seed}: an end is in the water");
                assert!(ZONES.iter().all(|zone| (x - zone.x).hypot(z - zone.z) > zone.radius), "seed {seed}");
            }
            assert!(b.x.hypot(b.z) < map.radius - 20.0, "seed {seed}: it is in the forest");
            // The deck clears the water.
            let water = map.terrain.height_at(b.x, b.z) + WATER_ABOVE_BED;
            assert!(height_on(&map.bridges, b.x, b.z).unwrap() > water + 0.5, "seed {seed}");
            assert_eq!(MODELS[b.model as usize].name, "building_bridge_A");
        }
    }
}

#[test]
fn nobody_wades_on_a_bridge() {
    let map = world();
    let b = &map.bridges[0];
    assert!(!map.in_creek(b.x, b.z));
    let (dx, dz) = (b.rot.sin(), b.rot.cos());
    let (x, z) = map.step(b.x, b.z, dx, dz, 7.0, 0.05);
    assert!(((x - b.x).hypot(z - b.z) - 0.35).abs() < 1e-4, "full speed on the deck");
    // Beside it the water is as slow as ever.
    let (sx, sz) = at(b, 0.0, b.half_width + 1.0);
    assert!(map.in_creek(sx, sz));
    let (x, z) = map.step(sx, sz, dx, dz, 7.0, 0.05);
    assert!(((x - sx).hypot(z - sz) - 0.35 * WADE_SPEED_FACTOR).abs() < 1e-4);
}

#[test]
fn a_bridge_can_be_walked_from_bank_to_bank() {
    for seed in 0..40 {
        let map = WorldMap::generate(seed);
        for b in &map.bridges {
            let (dx, dz) = (b.rot.sin(), b.rot.cos());
            let reach = b.half_length + BRIDGE_CLEARANCE;
            let (mut x, mut z) = at(b, -reach, 0.0);
            let steps = (2.0 * reach / 0.35).round() as usize;
            for _ in 0..steps {
                (x, z) = map.step(x, z, dx, dz, 7.0, 0.05);
            }
            let (ex, ez) = at(b, reach, 0.0);
            assert!((x - ex).hypot(z - ez) < 0.5, "seed {seed}: something stands in the way");
        }
    }
}

#[test]
fn bridges_are_the_same_for_the_same_seed() {
    assert_eq!(WorldMap::generate(7).bridges, WorldMap::generate(7).bridges);
    assert_eq!(world().to_world_data().bridges, world().bridges);
    assert!(WorldMap::empty(100.0).bridges.is_empty());
    let _ = model_index("building_bridge_A");
}
