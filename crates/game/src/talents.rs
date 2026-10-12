//! Talents: a lasting bonus a character picks at each of a few levels, changeable in the tavern.

use fightworld_protocol::Talent;

/// The level each tier opens at.
pub const TALENT_LEVELS: [u32; 2] = [10, 20];
/// Extra share of damage from Might.
pub const MIGHT_DAMAGE: f32 = 0.08;
/// Extra share of maximum health from Vigor.
pub const VIGOR_HEALTH: f32 = 0.10;
/// Extra resource per second from Focus.
pub const FOCUS_REGEN: f32 = 1.5;

/// The talents a character has chosen, by tier.
pub type Talents = [Option<Talent>; TALENT_LEVELS.len()];

/// What chosen talents add up to: multipliers on damage and health, and extra regen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TalentBonus {
    pub damage: f32,
    pub health: f32,
    pub regen: f32,
}

pub fn bonus(talents: &Talents, level: u32) -> TalentBonus {
    let mut sum = TalentBonus { damage: 1.0, health: 1.0, regen: 0.0 };
    // A tier above the character's level does nothing, so a save from before a level cut stays fair.
    for (talent, open_at) in talents.iter().zip(TALENT_LEVELS) {
        match talent {
            Some(_) if level < open_at => {}
            Some(Talent::Might) => sum.damage += MIGHT_DAMAGE,
            Some(Talent::Vigor) => sum.health += VIGOR_HEALTH,
            Some(Talent::Focus) => sum.regen += FOCUS_REGEN,
            None => {}
        }
    }
    sum
}

/// Whether a character of `level` may set `tier` to a talent: the tier must be open, and a choice
/// already made may only be changed in the tavern.
pub fn may_choose(talents: &Talents, level: u32, tier: usize, in_tavern: bool) -> bool {
    match (TALENT_LEVELS.get(tier), talents.get(tier)) {
        (Some(&open_at), Some(chosen)) => level >= open_at && (chosen.is_none() || in_tavern),
        _ => false,
    }
}

/// A talent's saved name.
pub fn key(talent: Talent) -> &'static str {
    match talent {
        Talent::Might => "might",
        Talent::Vigor => "vigor",
        Talent::Focus => "focus",
    }
}

/// The talent saved under `key`, if there is one.
pub fn from_key(key: &str) -> Option<Talent> {
    [Talent::Might, Talent::Vigor, Talent::Focus].into_iter().find(|&t| self::key(t) == key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiers_open_with_level_and_change_only_in_the_tavern() {
        let none: Talents = [None, None];
        assert!(!may_choose(&none, 9, 0, false));
        assert!(may_choose(&none, 10, 0, false));
        assert!(!may_choose(&none, 19, 1, true));
        assert!(!may_choose(&none, 30, 2, true), "there is no third tier");
        let chosen: Talents = [Some(Talent::Might), None];
        assert!(!may_choose(&chosen, 12, 0, false));
        assert!(may_choose(&chosen, 12, 0, true));
    }

    #[test]
    fn talents_add_up_and_closed_tiers_count_for_nothing() {
        let talents: Talents = [Some(Talent::Might), Some(Talent::Might)];
        assert!((bonus(&talents, 20).damage - (1.0 + 2.0 * MIGHT_DAMAGE)).abs() < 1e-6);
        assert_eq!(bonus(&talents, 15).damage, 1.0 + MIGHT_DAMAGE);
        let talents: Talents = [Some(Talent::Vigor), Some(Talent::Focus)];
        let b = bonus(&talents, 20);
        assert_eq!((b.health, b.regen), (1.0 + VIGOR_HEALTH, FOCUS_REGEN));
    }

    #[test]
    fn keys_round_trip() {
        for t in [Talent::Might, Talent::Vigor, Talent::Focus] {
            assert_eq!(from_key(key(t)), Some(t));
        }
        assert_eq!(from_key("luck"), None);
    }
}
