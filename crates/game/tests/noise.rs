use fightworld_game::noise::{fbm, smoothstep, value_noise};
use fightworld_game::rng::Rng;

#[test]
fn rng_is_deterministic_and_in_range() {
    let mut a = Rng::new(42);
    let mut b = Rng::new(42);
    for _ in 0..1000 {
        let v = a.unit();
        assert_eq!(v, b.unit());
        assert!((0.0..1.0).contains(&v));
    }
    let r = a.range(-3.0, 5.0);
    assert!((-3.0..5.0).contains(&r));
    assert!(a.pick(7) < 7);
    assert_ne!(Rng::new(1).next_u64(), Rng::new(2).next_u64());
}

#[test]
fn noise_is_deterministic_and_bounded() {
    for i in 0..500 {
        let (x, z) = (i as f32 * 0.37 - 90.0, i as f32 * 0.73 - 40.0);
        let v = value_noise(9, x, z);
        assert_eq!(v, value_noise(9, x, z));
        assert!((0.0..=1.0).contains(&v));
        assert!((0.0..=1.0).contains(&fbm(9, x, z, 4)));
    }
}

#[test]
fn noise_is_continuous() {
    for i in 0..500 {
        let x = i as f32 * 0.123 - 30.0;
        assert!((value_noise(3, x + 0.01, 1.7) - value_noise(3, x, 1.7)).abs() < 0.05);
    }
}

#[test]
fn different_seeds_give_different_noise() {
    let differing =
        (0..50).filter(|&i| value_noise(1, i as f32 * 1.3, 0.5) != value_noise(2, i as f32 * 1.3, 0.5)).count();
    assert!(differing > 40);
}

#[test]
fn smoothstep_clamps_and_handles_infinity() {
    assert_eq!(smoothstep(1.0, 3.0, 0.0), 0.0);
    assert_eq!(smoothstep(1.0, 3.0, 9.0), 1.0);
    assert_eq!(smoothstep(1.0, 3.0, f32::INFINITY), 1.0);
    assert!((smoothstep(1.0, 3.0, 2.0) - 0.5).abs() < 1e-6);
}
