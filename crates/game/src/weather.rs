//! Rain comes and goes: showers of 3 to 6 minutes, a few times an hour. It changes nothing but
//! how the world looks.

use crate::rng::Rng;

pub const RAIN_SECONDS: (f32, f32) = (180.0, 360.0);
/// Dry spells between showers; with the showers this gives about three an hour.
pub const DRY_SECONDS: (f32, f32) = (480.0, 1200.0);

pub struct Weather {
    /// Its own source of chance, so the weather never disturbs what else is rolled.
    rng: Rng,
    raining: bool,
    /// Seconds until the weather turns.
    left: f32,
}

impl Weather {
    /// Dry to begin with.
    pub fn new(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let left = rng.range(DRY_SECONDS.0, DRY_SECONDS.1);
        Self { rng, raining: false, left }
    }

    pub fn raining(&self) -> bool {
        self.raining
    }

    /// Starts or stops the rain now, for as long as a shower or a dry spell lasts.
    pub fn set_raining(&mut self, raining: bool) {
        let (lo, hi) = if raining { RAIN_SECONDS } else { DRY_SECONDS };
        self.raining = raining;
        self.left = self.rng.range(lo, hi);
    }

    pub fn step(&mut self, dt: f32) {
        self.left -= dt;
        if self.left <= 0.0 {
            self.set_raining(!self.raining);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lengths of the showers and of the dry spells between them over `hours`.
    fn spells(seed: u64, hours: f32) -> (Vec<f32>, Vec<f32>) {
        let mut weather = Weather::new(seed);
        let (mut wet, mut dry) = (Vec::new(), Vec::new());
        let (mut was, mut length) = (false, 0.0);
        for _ in 0..(hours * 3600.0) as u32 {
            weather.step(1.0);
            if weather.raining() == was {
                length += 1.0;
            } else {
                if was {
                    wet.push(length)
                } else {
                    dry.push(length)
                }
                (was, length) = (weather.raining(), 1.0);
            }
        }
        (wet, dry)
    }

    #[test]
    fn the_world_starts_dry() {
        assert!(!Weather::new(1).raining());
    }

    #[test]
    fn showers_last_three_to_six_minutes() {
        for seed in 0..5 {
            let (wet, dry) = spells(seed, 20.0);
            assert!(wet.len() > 20);
            assert!(wet.iter().all(|&s| (179.0..=361.0).contains(&s)), "{wet:?}");
            // The first dry spell is cut short by nothing, so it counts too.
            assert!(dry.iter().all(|&s| (479.0..=1201.0).contains(&s)), "{dry:?}");
        }
    }

    #[test]
    fn it_rains_a_few_times_an_hour() {
        let (wet, _) = spells(3, 100.0);
        let per_hour = wet.len() as f32 / 100.0;
        assert!((2.0..=5.0).contains(&per_hour), "{per_hour} showers an hour");
    }

    #[test]
    fn the_same_seed_gives_the_same_weather() {
        assert_eq!(spells(9, 5.0), spells(9, 5.0));
        assert_ne!(spells(9, 5.0), spells(10, 5.0));
    }

    #[test]
    fn rain_can_be_called_for() {
        let mut weather = Weather::new(1);
        weather.set_raining(true);
        assert!(weather.raining());
        for _ in 0..179 {
            weather.step(1.0);
        }
        assert!(weather.raining(), "a shower called for lasts as long as any other");
        for _ in 0..200 {
            weather.step(1.0);
        }
        assert!(!weather.raining());
    }
}
