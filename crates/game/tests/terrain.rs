use fightworld_game::creeks::{self, CREEK_POINTS, Creek, dist_to_creeks, dist_to_segment};
use fightworld_game::rng::Rng;
use fightworld_game::terrain::{CREEK_DEPTH, Heightmap};
use fightworld_game::zones::{VILLAGE, ZONES};

const OUTER: f32 = 285.0;
const EXTENT: f32 = 290.0;

fn avoid() -> Vec<(f32, f32, f32)> {
    ZONES.iter().map(|z| (z.x, z.z, z.radius + 12.0)).collect()
}

fn creeks_for(seed: u64) -> Vec<Creek> {
    creeks::generate(&mut Rng::new(seed), OUTER, &avoid())
}

#[test]
fn dist_to_segment_handles_ends_and_middle() {
    assert!((dist_to_segment(5.0, 3.0, 0.0, 0.0, 10.0, 0.0) - 3.0).abs() < 1e-5);
    assert!((dist_to_segment(-4.0, 3.0, 0.0, 0.0, 10.0, 0.0) - 5.0).abs() < 1e-5);
    assert!((dist_to_segment(13.0, 4.0, 0.0, 0.0, 10.0, 0.0) - 5.0).abs() < 1e-5);
    // Degenerate segment.
    assert!((dist_to_segment(3.0, 4.0, 0.0, 0.0, 0.0, 0.0) - 5.0).abs() < 1e-5);
}

#[test]
fn no_creeks_means_infinite_distance() {
    assert_eq!(dist_to_creeks(&[], 1.0, 2.0), f32::INFINITY);
}

#[test]
fn creeks_are_deterministic_and_avoid_zones() {
    for seed in (0..12).chain([u64::MAX]) {
        let creeks = creeks_for(seed);
        assert_eq!(creeks, creeks_for(seed));
        assert!(creeks.len() <= 2);
        assert!(!creeks.is_empty(), "seed {seed} produced no creek");
        for creek in &creeks {
            assert_eq!(creek.len(), CREEK_POINTS);
            for &(x, z) in creek {
                assert!(x.is_finite() && z.is_finite());
                for &(zx, zz, r) in &avoid() {
                    assert!((x - zx).hypot(z - zz) > r, "seed {seed}: creek point inside a zone");
                }
            }
        }
    }
}

#[test]
fn creek_generation_gives_up_when_nothing_fits() {
    let everything = [(0.0, 0.0, 1000.0)];
    assert!(creeks::generate(&mut Rng::new(1), OUTER, &everything).is_empty());
}

#[test]
fn terrain_is_deterministic_gentle_and_seed_dependent() {
    let a = Heightmap::generate(7, EXTENT, &ZONES, &[]);
    let b = Heightmap::generate(7, EXTENT, &ZONES, &[]);
    assert_eq!(a.size, 291);
    assert_eq!(a.heights.len(), 291 * 291);
    assert_eq!(a.heights, b.heights);
    assert_ne!(a.heights, Heightmap::generate(8, EXTENT, &ZONES, &[]).heights);
    for iz in 0..a.size {
        for ix in 0..a.size - 1 {
            let d = (a.heights[iz * a.size + ix + 1] - a.heights[iz * a.size + ix]).abs();
            assert!(d < 1.0, "step of {d} between neighbouring vertices");
        }
    }
    assert!(a.heights.iter().all(|h| h.abs() <= 5.0));
}

#[test]
fn zones_are_flat_in_their_core() {
    let map = Heightmap::generate(7, EXTENT, &ZONES, &[]);
    let v = &ZONES[VILLAGE];
    let centre = map.height_at(v.x, v.z);
    for (dx, dz) in [(15.0, 0.0), (0.0, -15.0), (-10.0, 10.0), (20.0, 12.0)] {
        assert!((map.height_at(v.x + dx, v.z + dz) - centre).abs() < 0.15);
    }
}

#[test]
fn creek_bed_is_lower_than_the_land_it_cuts() {
    let creeks = creeks_for(3);
    let plain = Heightmap::generate(3, EXTENT, &ZONES, &[]);
    let carved = Heightmap::generate(3, EXTENT, &ZONES, &creeks);
    let (x, z) = creeks[0][CREEK_POINTS / 2];
    let drop = plain.height_at(x, z) - carved.height_at(x, z);
    assert!(drop > 0.9 && drop <= CREEK_DEPTH + 1e-4, "drop {drop}");
    // Far from any creek the land is untouched.
    let far = (0..40)
        .map(|i| (i as f32 * 13.0 - 250.0, i as f32 * 7.0 - 140.0))
        .filter(|&(fx, fz)| dist_to_creeks(&creeks, fx, fz) > 12.0)
        .collect::<Vec<_>>();
    assert!(far.len() > 10);
    for (fx, fz) in far {
        assert!((plain.height_at(fx, fz) - carved.height_at(fx, fz)).abs() < 1e-5);
    }
}

#[test]
fn height_at_matches_grid_and_interpolates() {
    let map =
        Heightmap { size: 3, cell: 2.0, origin: -2.0, heights: vec![0.0, 0.0, 0.0, 0.0, 4.0, 0.0, 0.0, 0.0, 0.0] };
    assert_eq!(map.height_at(0.0, 0.0), 4.0);
    assert!((map.height_at(1.0, 0.0) - 2.0).abs() < 1e-6);
    assert!((map.height_at(1.0, 1.0) - 1.0).abs() < 1e-6);
    // Outside the grid the edge value is used.
    assert_eq!(map.height_at(100.0, -100.0), 0.0);
    assert!(map.height_at(f32::MAX, f32::MIN).is_finite());
}

#[test]
fn quantize_round_trips_within_a_centimetre() {
    let map = Heightmap::generate(5, EXTENT, &ZONES, &creeks_for(5));
    let (min, max, bytes) = map.quantize();
    assert_eq!(bytes.len(), map.heights.len() * 2);
    for (i, &h) in map.heights.iter().enumerate() {
        let q = u16::from_le_bytes([bytes[i * 2], bytes[i * 2 + 1]]) as f32;
        assert!((min + q / 65535.0 * (max - min) - h).abs() < 0.01);
    }
    let (fmin, fmax, _) = Heightmap::flat(10.0).quantize();
    assert!(fmin.is_finite() && fmax > fmin);
}
