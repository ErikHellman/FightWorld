//! The time of day. A day lasts 24 real minutes: dawn 3, day 12, dusk 3, night 6.

use fightworld_protocol::DayLengths;

pub const DAWN_SECONDS: f32 = 180.0;
pub const DAY_SECONDS: f32 = 720.0;
pub const DUSK_SECONDS: f32 = 180.0;
pub const NIGHT_SECONDS: f32 = 360.0;
pub const FULL_DAY_SECONDS: f32 = DAWN_SECONDS + DAY_SECONDS + DUSK_SECONDS + NIGHT_SECONDS;
/// A new world starts in full daylight.
pub const START_SECONDS: f32 = DAWN_SECONDS;

/// The four phases' lengths, for clients to draw the sky by.
pub const DAY_LENGTHS: DayLengths =
    DayLengths { dawn: DAWN_SECONDS, day: DAY_SECONDS, dusk: DUSK_SECONDS, night: NIGHT_SECONDS };

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Dawn,
    Day,
    Dusk,
    Night,
}

/// Seconds since the last dawn began.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clock {
    seconds: f32,
}

impl Clock {
    /// The clock `seconds` after a dawn began; any value wraps into one day, and a non-finite one is dawn.
    pub fn at(seconds: f32) -> Self {
        let seconds = if seconds.is_finite() { seconds.rem_euclid(FULL_DAY_SECONDS) } else { 0.0 };
        Self { seconds }
    }

    pub fn seconds(&self) -> f32 {
        self.seconds
    }

    pub fn advance(&mut self, dt: f32) {
        *self = Self::at(self.seconds + dt);
    }

    pub fn phase(&self) -> Phase {
        let s = self.seconds;
        if s < DAWN_SECONDS {
            Phase::Dawn
        } else if s < DAWN_SECONDS + DAY_SECONDS {
            Phase::Day
        } else if s < DAWN_SECONDS + DAY_SECONDS + DUSK_SECONDS {
            Phase::Dusk
        } else {
            Phase::Night
        }
    }

    pub fn is_night(&self) -> bool {
        self.phase() == Phase::Night
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_twenty_four_minutes_in_four_phases() {
        assert_eq!(FULL_DAY_SECONDS, 24.0 * 60.0);
        assert_eq!(Clock::at(0.0).phase(), Phase::Dawn);
        assert_eq!(Clock::at(DAWN_SECONDS).phase(), Phase::Day);
        assert_eq!(Clock::at(DAWN_SECONDS + DAY_SECONDS - 0.1).phase(), Phase::Day);
        assert_eq!(Clock::at(DAWN_SECONDS + DAY_SECONDS).phase(), Phase::Dusk);
        assert_eq!(Clock::at(FULL_DAY_SECONDS - NIGHT_SECONDS).phase(), Phase::Night);
        assert!(Clock::at(FULL_DAY_SECONDS - 0.1).is_night());
        assert!(!Clock::at(START_SECONDS).is_night());
    }

    #[test]
    fn time_wraps_into_one_day() {
        let mut clock = Clock::at(FULL_DAY_SECONDS - 1.0);
        clock.advance(3.0);
        assert!((clock.seconds() - 2.0).abs() < 1e-3);
        assert_eq!(clock.phase(), Phase::Dawn);
        assert!((Clock::at(-10.0).seconds() - (FULL_DAY_SECONDS - 10.0)).abs() < 1e-3);
        assert_eq!(Clock::at(f32::NAN).seconds(), 0.0);
        assert_eq!(Clock::at(f32::INFINITY).seconds(), 0.0);
    }
}
