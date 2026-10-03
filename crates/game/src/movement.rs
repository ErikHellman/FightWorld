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

pub fn step_position(x: f32, z: f32, dir_x: f32, dir_z: f32, speed: f32, dt: f32, half_size: f32) -> (f32, f32) {
    let (dx, dz) = sanitize_dir(dir_x, dir_z);
    ((x + dx * speed * dt).clamp(-half_size, half_size), (z + dz * speed * dt).clamp(-half_size, half_size))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn moves_at_speed_along_axis() {
        let (x, z) = step_position(0.0, 0.0, 1.0, 0.0, PLAYER_SPEED, TICK_DT, 100.0);
        assert!(close(x, 0.35) && close(z, 0.0));
    }

    #[test]
    fn long_direction_is_normalised() {
        let (x, z) = step_position(0.0, 0.0, 30.0, 40.0, 10.0, 1.0, 100.0);
        assert!(close(x, 6.0) && close(z, 8.0));
    }

    #[test]
    fn short_direction_is_kept() {
        let (x, _) = step_position(0.0, 0.0, 0.5, 0.0, 10.0, 1.0, 100.0);
        assert!(close(x, 5.0));
    }

    #[test]
    fn non_finite_direction_is_ignored() {
        assert_eq!(step_position(1.0, 2.0, f32::NAN, 1.0, 7.0, 0.05, 100.0), (1.0, 2.0));
        assert_eq!(step_position(1.0, 2.0, f32::INFINITY, 0.0, 7.0, 0.05, 100.0), (1.0, 2.0));
        assert_eq!(step_position(1.0, 2.0, f32::MAX, f32::MAX, 7.0, 0.05, 100.0), (1.0, 2.0));
    }

    #[test]
    fn position_is_clamped_to_world() {
        let (x, z) = step_position(99.9, -99.9, 1.0, -1.0, 100.0, 1.0, 100.0);
        assert_eq!((x, z), (100.0, -100.0));
    }
}
