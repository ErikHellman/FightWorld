use fightworld_game::collision::ColliderGrid;
use fightworld_game::creeks::{self, Creek, dist_to_creeks};
use fightworld_game::crypt;
use fightworld_game::layout;
use fightworld_game::models::{MODELS, PROCEDURAL_PREFIX, model_index};
use fightworld_game::rng::Rng;
use fightworld_game::tavern::in_room;
use fightworld_game::terrain::CREEK_OUTER;
use fightworld_game::zones::ZONES;
use fightworld_protocol::Placement;

const RADIUS: f32 = 250.0;
const DEPTH: f32 = 30.0;

fn build(seed: u64) -> (Vec<Placement>, ColliderGrid, Vec<Creek>) {
    let mut rng = Rng::new(seed);
    let avoid: Vec<_> = ZONES.iter().map(|z| (z.x, z.z, z.radius + 12.0)).collect();
    let creeks = creeks::generate(&mut rng, RADIUS + DEPTH + 5.0, &avoid);
    let (placements, colliders) = layout::generate(&mut rng, RADIUS, DEPTH, &creeks, &[]);
    (placements, colliders, creeks)
}

fn count(placements: &[Placement], name: &str) -> usize {
    let index = model_index(name);
    placements.iter().filter(|p| p.model == index).count()
}

#[test]
fn layout_is_deterministic() {
    assert_eq!(build(4).0, build(4).0);
    assert_ne!(build(4).0, build(5).0);
}

#[test]
fn landmarks_exist() {
    let (p, _, creeks) = build(1);
    assert_eq!(count(&p, "building_tavern_blue"), 1);
    assert_eq!(count(&p, "building_windmill_blue"), 1);
    assert_eq!(count(&p, "building_church_blue"), 1);
    assert_eq!(count(&p, "building_well_blue"), 1);
    assert_eq!(count(&p, "building_watermill_blue"), usize::from(!creeks.is_empty()));
    assert_eq!(count(&p, "crypt"), 2);
    assert_eq!(count(&p, "building_shrine_blue"), 2);
    assert_eq!(count(&p, "building_watchtower_blue"), 2);
    assert!(count(&p, "building_home_A_blue") + count(&p, "building_home_B_blue") >= 11);
    assert!(count(&p, "building_grain") >= 6);
    assert!(count(&p, "proc_flower") > 400);
}

#[test]
fn plaza_is_clear_for_spawning() {
    for seed in 0..6 {
        assert!(!build(seed).1.overlaps(0.0, 0.0, 8.0));
    }
}

#[test]
fn buildings_do_not_overlap_each_other() {
    let (p, _, _) = build(2);
    let big: Vec<&Placement> = p.iter().filter(|p| p.collider >= 2.0).collect();
    assert!(big.len() > 20);
    for (i, a) in big.iter().enumerate() {
        for b in &big[i + 1..] {
            let d = (a.x - b.x).hypot(a.z - b.z);
            assert!(
                d >= a.collider + b.collider,
                "{} and {} overlap",
                MODELS[a.model as usize].name,
                MODELS[b.model as usize].name
            );
        }
    }
}

#[test]
fn forest_ring_surrounds_the_world() {
    let (p, _, _) = build(3);
    // The tavern's room and the Crypt's lie beyond the forest and are no part of the ring.
    let ring: Vec<&Placement> = p
        .iter()
        .filter(|p| p.x.hypot(p.z) > RADIUS && !in_room(p.x, p.z) && crypt::room_of(p.x, p.z).is_none())
        .collect();
    assert!(ring.len() > 1200, "only {} ring trees", ring.len());
    let mut sectors = [0u32; 72];
    for t in &ring {
        let angle = t.z.atan2(t.x).rem_euclid(std::f32::consts::TAU);
        sectors[((angle / std::f32::consts::TAU * 72.0) as usize).min(71)] += 1;
    }
    // Creeks cut a few gaps; everywhere else the wall is dense.
    assert!(sectors.iter().filter(|&&n| n >= 10).count() >= 62);
    assert!(ring.iter().all(|t| t.x.hypot(t.z) < RADIUS + DEPTH + 2.0));
}

#[test]
fn nothing_solid_stands_in_a_creek() {
    for seed in 0..80 {
        let (p, _, creeks) = build(seed);
        for placement in p.iter().filter(|p| p.collider > 0.0) {
            let d = dist_to_creeks(&creeks, placement.x, placement.z);
            let name = MODELS[placement.model as usize].name;
            assert!(d >= CREEK_OUTER + placement.collider, "seed {seed}: {name} reaches the creek bank ({d})");
        }
    }
}

#[test]
fn buildings_stay_out_of_other_zones_buildings() {
    for seed in 0..80 {
        let (p, _, _) = build(seed);
        let big: Vec<&Placement> = p.iter().filter(|p| p.collider >= 2.0).collect();
        for (i, a) in big.iter().enumerate() {
            for b in &big[i + 1..] {
                assert!((a.x - b.x).hypot(a.z - b.z) >= a.collider + b.collider, "seed {seed}: buildings overlap");
            }
        }
    }
}

#[test]
fn colliders_match_placements() {
    let (p, colliders, _) = build(1);
    for placement in p.iter().filter(|p| p.collider > 0.0).take(200) {
        assert!(colliders.overlaps(placement.x, placement.z, 0.01));
    }
}

#[test]
fn extreme_seeds_work() {
    for seed in [0, u64::MAX] {
        let (p, _, _) = build(seed);
        assert!(p.len() > 2000);
        assert!(p.iter().all(|p| p.x.is_finite() && p.z.is_finite() && p.scale > 0.0));
    }
}

#[test]
fn every_model_is_in_the_client_manifest() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../client/public/assets/manifest.json");
    let manifest = std::fs::read_to_string(path).expect("run node tools/import-assets/import.mjs");
    for model in MODELS.iter().filter(|m| !m.name.starts_with(PROCEDURAL_PREFIX)) {
        assert!(manifest.contains(&format!("\"{}\":", model.name)), "{} missing from manifest", model.name);
    }
}
