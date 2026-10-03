use fightworld_game::collision::{Circle, ColliderGrid};

fn grid(circles: &[(f32, f32, f32)]) -> ColliderGrid {
    let mut grid = ColliderGrid::default();
    for &(x, z, r) in circles {
        grid.insert(Circle { x, z, r });
    }
    grid
}

fn dist(a: (f32, f32), b: (f32, f32)) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

#[test]
fn far_point_is_unchanged() {
    assert_eq!(grid(&[(0.0, 0.0, 2.0)]).resolve(10.0, 0.0, 0.5), (10.0, 0.0));
}

#[test]
fn resolve_pushes_out_along_the_shortest_way() {
    let p = grid(&[(0.0, 0.0, 2.0)]).resolve(1.0, 0.0, 0.5);
    assert!((p.0 - 2.5).abs() < 1e-5 && p.1.abs() < 1e-5);
}

#[test]
fn point_at_centre_is_pushed_out() {
    let p = grid(&[(3.0, -4.0, 2.0)]).resolve(3.0, -4.0, 0.5);
    assert!(p.0.is_finite() && p.1.is_finite());
    assert!((dist(p, (3.0, -4.0)) - 2.5).abs() < 1e-4);
}

#[test]
fn wedged_between_two_circles_stays_finite() {
    let g = grid(&[(0.0, 0.0, 2.0), (4.0, 0.0, 2.0)]);
    let p = g.resolve(2.0, 0.0, 0.5);
    assert!(p.0.is_finite() && p.1.is_finite());
    // A second pass from the result keeps it within reach: no runaway.
    let q = g.resolve(p.0, p.1, 0.5);
    assert!(dist(p, q) < 3.0);
}

#[test]
fn works_across_cell_borders_and_negative_coordinates() {
    let g = grid(&[(15.9, 0.0, 3.0), (-33.0, -17.0, 4.0)]);
    assert!(g.overlaps(17.5, 0.0, 0.5));
    assert!((dist(g.resolve(17.5, 0.0, 0.5), (15.9, 0.0)) - 3.5).abs() < 1e-4);
    assert!(g.overlaps(-30.0, -15.5, 0.5));
    assert!(!g.overlaps(-20.0, -17.0, 0.5));
}

#[test]
fn overlaps_respects_the_query_radius() {
    let g = grid(&[(0.0, 0.0, 2.0)]);
    assert!(g.overlaps(3.0, 0.0, 1.5));
    assert!(!g.overlaps(3.0, 0.0, 0.5));
}

/// The rule both the server and the client must follow: circles in insertion order, two passes.
fn resolve_in_insertion_order(circles: &[(f32, f32, f32)], x: f32, z: f32, r: f32) -> (f32, f32) {
    let (mut x, mut z) = (x, z);
    for _ in 0..2 {
        for &(cx, cz, cr) in circles {
            let (dx, dz) = (x - cx, z - cz);
            let min = cr + r;
            let d = dx.hypot(dz);
            if d >= min {
                continue;
            }
            if d < 1e-5 {
                x = cx + min;
            } else {
                x = cx + dx / d * min;
                z = cz + dz / d * min;
            }
        }
    }
    (x, z)
}

#[test]
fn circles_are_visited_in_insertion_order_across_cells() {
    // The first circle lies in a later grid cell than the second.
    let circles = [(17.5, 0.0, 1.5), (14.5, 0.0, 1.5)];
    let expected = resolve_in_insertion_order(&circles, 16.0, 0.2, 0.5);
    assert_eq!(grid(&circles).resolve(16.0, 0.2, 0.5), expected);
    let reversed = [circles[1], circles[0]];
    assert_ne!(resolve_in_insertion_order(&reversed, 16.0, 0.2, 0.5), expected, "case must be order-sensitive");
}

const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/resolve_vectors.json");

/// Shared with client/src/game/prediction.test.ts so both sides resolve collisions identically.
/// Regenerate with UPDATE_FIXTURES=1 after an intended rule change, then update the client.
#[test]
fn resolve_matches_the_shared_vectors() {
    let circles = [(17.5, 0.0, 1.5), (14.5, 0.0, 1.5), (16.0, 3.2, 1.0), (-0.5, -15.8, 2.0), (0.5, -17.0, 0.6)];
    let g = grid(&circles);
    let mut queries = Vec::new();
    for i in 0..40 {
        let (x, z) = if i < 25 {
            (13.0 + (i % 5) as f32 * 1.3, -1.0 + (i / 5) as f32 * 1.1)
        } else {
            (-2.0 + (i % 5) as f32, -18.0 + ((i - 25) / 5) as f32 * 1.2)
        };
        let (ex, ez) = g.resolve(x, z, 0.5);
        queries.push(format!("[{x}, {z}, 0.5, {ex}, {ez}]"));
    }
    let circle_rows: Vec<String> = circles.iter().map(|c| format!("[{}, {}, {}]", c.0, c.1, c.2)).collect();
    let json = format!(
        "{{\n  \"circles\": [{}],\n  \"queries\": [\n    {}\n  ]\n}}\n",
        circle_rows.join(", "),
        queries.join(",\n    ")
    );
    if std::env::var("UPDATE_FIXTURES").is_ok() {
        std::fs::create_dir_all(std::path::Path::new(VECTORS).parent().unwrap()).unwrap();
        std::fs::write(VECTORS, &json).unwrap();
    }
    assert_eq!(std::fs::read_to_string(VECTORS).expect("run with UPDATE_FIXTURES=1"), json);
}
