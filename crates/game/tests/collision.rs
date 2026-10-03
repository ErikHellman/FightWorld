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
