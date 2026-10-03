pub const TICK_RATE: u32 = 20;
pub const TICK_DT: f32 = 1.0 / TICK_RATE as f32;
pub const PLAYER_SPEED: f32 = 7.0;

/// Returns a direction with length at most 1. Non-finite input means no movement.
pub fn sanitize_dir(x: f32, z: f32) -> (f32, f32) {
    let len = (x * x + z * z).sqrt();
    if !len.is_finite() || len < 1e-4 {
        (0.0, 0.0)
    } else if len > 1.0 {
        (x / len, z / len)
    } else {
        (x, z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_direction_is_normalised() {
        let (x, z) = sanitize_dir(30.0, 40.0);
        assert!((x - 0.6).abs() < 1e-6 && (z - 0.8).abs() < 1e-6);
    }

    #[test]
    fn short_direction_is_kept() {
        assert_eq!(sanitize_dir(0.5, 0.0), (0.5, 0.0));
    }

    #[test]
    fn non_finite_direction_is_no_movement() {
        assert_eq!(sanitize_dir(f32::NAN, 1.0), (0.0, 0.0));
        assert_eq!(sanitize_dir(f32::INFINITY, 0.0), (0.0, 0.0));
        assert_eq!(sanitize_dir(f32::MAX, f32::MAX), (0.0, 0.0));
    }
}
