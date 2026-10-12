//! Who may fight whom among players: newcomers are sheltered, and nobody preys on players far
//! below them. Monsters fight everyone regardless.

use fightworld_protocol::PvpRules;

/// The rules a public server plays by: players fight each other from level 5, and only within
/// 10 levels of each other.
pub const PUBLIC: PvpRules = PvpRules { min_level: 5, max_gap: 10 };

/// Every player may fight every other, whatever their levels. For tests and tools.
pub const OPEN: PvpRules = PvpRules { min_level: 1, max_gap: u32::MAX };

/// Whether two players of these levels may hurt each other. The rule is symmetric, so a
/// sheltered player cannot hurt those who cannot hurt them.
pub fn may_fight(rules: PvpRules, a: u32, b: u32) -> bool {
    a >= rules.min_level && b >= rules.min_level && a.abs_diff(b) <= rules.max_gap
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newcomers_neither_hurt_nor_are_hurt_by_players() {
        assert!(!may_fight(PUBLIC, 1, 5));
        assert!(!may_fight(PUBLIC, 5, 4));
        assert!(may_fight(PUBLIC, 5, 5));
    }

    #[test]
    fn players_far_apart_in_level_leave_each_other_alone() {
        assert!(may_fight(PUBLIC, 5, 15));
        assert!(!may_fight(PUBLIC, 5, 16));
        assert!(!may_fight(PUBLIC, 30, 19));
    }

    #[test]
    fn open_rules_let_everyone_fight() {
        assert!(may_fight(OPEN, 1, 30));
    }
}
