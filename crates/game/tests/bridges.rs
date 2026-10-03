use std::sync::OnceLock;

use fightworld_game::bridges::{BRIDGE_CLEARANCE, height_on, on_bridge};
use fightworld_game::creeks::dist_to_creeks;
use fightworld_game::map::{WADE_HALF_WIDTH, WADE_SPEED_FACTOR, WATER_ABOVE_BED, WorldMap};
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

fn straight() -> Bridge {
    Bridge { model: 0, x: 10.0, z: -5.0, rot: 0.0, scale: 6.0, half_length: 6.0, half_width: 3.0, base: 2.0, rise: 1.5 }
}

#[test]
fn a_bridge_is_a_rectangle_along_its_heading() {
    let b = [straight()];
    assert!(on_bridge(&b, 10.0, -5.0));
    assert!(on_bridge(&b, 12.9, 0.9));
    assert!(!on_bridge(&b, 13.1, -5.0), "beyond its side");
    assert!(!on_bridge(&b, 10.0, 1.1), "beyond its end");
    let turned = [Bridge { rot: std::f32::consts::FRAC_PI_2, ..straight() }];
    assert!(on_bridge(&turned, 15.9, -5.0), "it runs along +X now");
    assert!(!on_bridge(&turned, 10.0, -0.9));
    assert!(!on_bridge(&[], 10.0, -5.0));
}

#[test]
fn the_deck_arches_from_the_banks() {
    let b = straight();
    assert_eq!(height_on(&[b], 10.0, -5.0), Some(3.5));
    assert!((height_on(&[b], 10.0, 1.0).unwrap() - 2.0).abs() < 1e-5);
    let half = height_on(&[b], 11.0, -2.0).unwrap();
    assert!((half - (2.0 + 1.5 * 0.9375)).abs() < 1e-5, "{half}");
    assert_eq!(height_on(&[b], 20.0, -5.0), None);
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
