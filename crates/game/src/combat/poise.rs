//! Poise: how much battering a fighter takes before it staggers.

/// Seconds without poise damage after which poise is full again.
pub const POISE_REFILL_SECONDS: f32 = 2.0;
/// How long a stagger holds a fighter ...
pub const STAGGER_SECONDS: f32 = 0.6;
/// ... and a monster with a `limit`: a window for a group that presses it together.
pub const LONG_STAGGER_SECONDS: f32 = 1.5;
/// Seconds after a stagger ends during which poise takes nothing.
pub const STAGGER_IMMUNITY_SECONDS: f32 = 2.0;

/// A fighter's poise meter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Poise {
    pub max: f32,
    pub left: f32,
    /// How long a stagger holds this fighter.
    pub stagger_seconds: f32,
    /// Seconds since poise last took damage, up to `POISE_REFILL_SECONDS`.
    quiet: f32,
    /// Seconds before poise can take damage again.
    immune: f32,
}

impl Poise {
    pub fn new(max: f32, stagger_seconds: f32) -> Self {
        Self { max, left: max, stagger_seconds, quiet: 0.0, immune: 0.0 }
    }

    /// Takes `amount` of poise. Returns true when that empties it: the fighter staggers, poise is
    /// full again, and it takes nothing more until `STAGGER_IMMUNITY_SECONDS` after the stagger.
    pub fn take(&mut self, amount: f32) -> bool {
        if amount <= 0.0 || self.immune > 1e-4 {
            return false;
        }
        self.quiet = 0.0;
        self.left -= amount;
        if self.left > 1e-4 {
            return false;
        }
        self.left = self.max;
        self.immune = self.stagger_seconds + STAGGER_IMMUNITY_SECONDS;
        true
    }

    /// Time passing: the hold after a stagger runs down, and a quiet spell refills.
    pub fn tick(&mut self, dt: f32) {
        self.immune = (self.immune - dt).max(0.0);
        self.quiet = (self.quiet + dt).min(POISE_REFILL_SECONDS);
        if self.quiet + 1e-4 >= POISE_REFILL_SECONDS {
            self.left = self.max;
        }
    }

    /// Full and ready, as after a respawn.
    pub fn reset(&mut self) {
        (self.left, self.quiet, self.immune) = (self.max, 0.0, 0.0);
    }

    /// Worn down to `left`, as if just hit. For tests and tools.
    pub fn wear_to(&mut self, left: f32) {
        (self.left, self.quiet) = (left.clamp(0.0, self.max), 0.0);
    }
}
