//! Levels and XP: the curve, the shares, and what a level is worth.

use fightworld_protocol::ClassId;

use crate::combat::defs::kit;
use crate::monsters::defs::LootTier;

pub const LEVEL_CAP: u32 = 30;
/// Damage counts toward a kill until its victim has gone this long without being hurt.
pub const COMBAT_MEMORY: f32 = 30.0;
/// Each level above 1 adds this share of a class's base health ...
const HP_PER_LEVEL: f32 = 0.06;
/// ... and this share of its damage.
const DAMAGE_PER_LEVEL: f32 = 0.04;

/// XP needed to go from `level` to the next: `100 × level^1.5`.
pub fn xp_to_next(level: u32) -> u32 {
    (100.0 * (level.max(1) as f32).powf(1.5)).round() as u32
}

/// `clamp(1 + 0.2 × (victim level − own level), 0, 2)`.
pub fn level_factor(victim_level: u32, own_level: u32) -> f32 {
    (1.0 + 0.2 * (victim_level as f32 - own_level as f32)).clamp(0.0, 2.0)
}

/// `base × (own damage ÷ total player damage) × level factor`, rounded.
pub fn xp_share(base: f32, own: f32, total: f32, victim_level: u32, own_level: u32) -> u32 {
    if !(total > 0.0 && own > 0.0 && base > 0.0) {
        return 0;
    }
    (base * (own / total).min(1.0) * level_factor(victim_level, own_level)).round() as u32
}

pub fn player_xp_base(level: u32) -> f32 {
    30.0 * level.max(1) as f32
}

pub fn monster_xp_base(tier: LootTier, level: u32) -> f32 {
    let worth = match tier {
        LootTier::Common => 1.0,
        LootTier::Elite => 3.0,
        LootTier::Boss => 12.0,
    };
    10.0 * level.max(1) as f32 * worth
}

/// A player's health before gear.
pub fn player_max_hp(class: ClassId, level: u32) -> f32 {
    kit(class).max_hp * (1.0 + HP_PER_LEVEL * level.saturating_sub(1) as f32)
}

/// A player's damage multiplier before gear.
pub fn player_power(level: u32) -> f32 {
    1.0 + DAMAGE_PER_LEVEL * level.saturating_sub(1) as f32
}

/// Adds `amount` and levels up as far as it goes; returns the levels gained. XP keeps counting at
/// the cap, where it still orders the leaderboard.
pub fn gain_xp(level: &mut u32, xp: &mut u32, amount: u32) -> u32 {
    *xp = xp.saturating_add(amount);
    let mut gained = 0;
    while *level < LEVEL_CAP && *xp >= xp_to_next(*level) {
        *xp -= xp_to_next(*level);
        *level += 1;
        gained += 1;
    }
    gained
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_xp_curve_is_one_hundred_times_level_to_the_one_and_a_half() {
        assert_eq!([xp_to_next(1), xp_to_next(2), xp_to_next(4), xp_to_next(9)], [100, 283, 800, 2700]);
        assert_eq!(xp_to_next(30), 16432);
    }

    #[test]
    fn shares_follow_the_spec_formula() {
        assert_eq!(level_factor(5, 5), 1.0);
        assert!((level_factor(4, 5) - 0.8).abs() < 1e-6);
        assert_eq!(level_factor(12, 5), 2.0);
        assert_eq!(level_factor(1, 10), 0.0);
        assert_eq!(xp_share(100.0, 50.0, 100.0, 5, 5), 50);
        assert_eq!(xp_share(100.0, 50.0, 0.0, 5, 5), 0);
        assert_eq!(xp_share(100.0, 150.0, 100.0, 5, 5), 100, "never more than the whole");
        assert_eq!(xp_share(f32::NAN, 1.0, 1.0, 1, 1), 0);
    }

    #[test]
    fn gaining_xp_levels_up_as_far_as_it_goes() {
        let (mut level, mut xp) = (1, 0);
        assert_eq!(gain_xp(&mut level, &mut xp, 250), 1);
        assert_eq!((level, xp), (2, 150));
        assert_eq!(gain_xp(&mut level, &mut xp, 0), 0);
    }

    #[test]
    fn players_grow_with_level() {
        let base = kit(ClassId::Knight).max_hp;
        assert_eq!(player_max_hp(ClassId::Knight, 1), base);
        assert!((player_max_hp(ClassId::Knight, 11) - base * 1.6).abs() < 1e-3);
        assert!((player_power(11) - 1.4).abs() < 1e-6);
        assert_eq!(monster_xp_base(LootTier::Boss, 2), 240.0);
        assert_eq!(player_xp_base(3), 90.0);
    }
}
