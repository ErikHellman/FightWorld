//! Who stands highest: characters by level, then by XP.

use std::collections::BTreeMap;

use fightworld_protocol::LeaderboardEntry;

/// Rows the leaderboard shows.
pub const BOARD_SIZE: usize = 20;

/// Every character the server knows the standing of, by the account that owns it.
#[derive(Debug, Default)]
pub struct Board {
    rows: BTreeMap<i64, LeaderboardEntry>,
}

impl Board {
    /// Adds the account's character, or replaces what was known of it.
    pub fn upsert(&mut self, account: i64, entry: LeaderboardEntry) {
        self.rows.insert(account, entry);
    }

    /// What the account's character has earned by now.
    pub fn record(&mut self, account: i64, level: u32, xp: u32, kills: u32) {
        if let Some(row) = self.rows.get_mut(&account) {
            (row.level, row.xp, row.kills) = (level, xp, kills);
        }
    }

    pub fn set_online(&mut self, account: i64, online: bool) {
        if let Some(row) = self.rows.get_mut(&account) {
            row.online = online;
        }
    }

    /// Forgets the account's character, as when it is replaced by a new one.
    pub fn remove(&mut self, account: i64) {
        self.rows.remove(&account);
    }

    /// The `n` highest: by level, then XP, then name, so the order never flickers between equals.
    pub fn top(&self, n: usize) -> Vec<LeaderboardEntry> {
        let mut rows: Vec<(&i64, &LeaderboardEntry)> = self.rows.iter().collect();
        rows.sort_by(|(ka, a), (kb, b)| {
            (b.level, b.xp).cmp(&(a.level, a.xp)).then_with(|| a.name.cmp(&b.name)).then_with(|| ka.cmp(kb))
        });
        rows.into_iter().take(n).map(|(_, row)| row.clone()).collect()
    }
}

#[cfg(test)]
mod tests {
    use fightworld_protocol::ClassId;

    use super::*;

    fn entry(name: &str, level: u32, xp: u32) -> LeaderboardEntry {
        LeaderboardEntry { name: name.into(), class: ClassId::Mage, level, xp, kills: 0, online: false }
    }

    fn names(board: &Board, n: usize) -> Vec<String> {
        board.top(n).into_iter().map(|row| row.name).collect()
    }

    #[test]
    fn the_highest_level_leads_and_xp_breaks_ties() {
        let mut board = Board::default();
        board.upsert(1, entry("Ada", 3, 50));
        board.upsert(2, entry("Bo", 7, 0));
        board.upsert(3, entry("Cy", 3, 90));
        assert_eq!(names(&board, 20), ["Bo", "Cy", "Ada"]);
    }

    #[test]
    fn equals_are_listed_by_name() {
        let mut board = Board::default();
        board.upsert(9, entry("Zed", 1, 0));
        board.upsert(4, entry("Amy", 1, 0));
        board.upsert(6, entry("Moe", 1, 0));
        assert_eq!(names(&board, 20), ["Amy", "Moe", "Zed"]);
    }

    #[test]
    fn only_the_top_rows_are_shown() {
        let mut board = Board::default();
        for i in 0..30 {
            board.upsert(i, entry(&format!("P{i:02}"), 1 + i as u32, 0));
        }
        let top = names(&board, BOARD_SIZE);
        assert_eq!(top.len(), 20);
        assert_eq!(top[0], "P29");
        assert_eq!(top[19], "P10");
        assert!(Board::default().top(BOARD_SIZE).is_empty());
    }

    #[test]
    fn a_row_follows_its_character() {
        let mut board = Board::default();
        board.upsert(1, entry("Ada", 1, 0));
        board.upsert(2, entry("Bo", 2, 0));
        board.record(1, 5, 10, 3);
        board.set_online(1, true);
        let first = &board.top(20)[0];
        assert_eq!((first.name.as_str(), first.level, first.xp, first.kills, first.online), ("Ada", 5, 10, 3, true));
        // A new character under the same account takes the old one's place.
        board.upsert(1, entry("Ada II", 1, 0));
        assert_eq!(names(&board, 20), ["Bo", "Ada II"]);
        board.remove(2);
        assert_eq!(names(&board, 20), ["Ada II"]);
        // Nothing is known of account 7: nothing happens.
        board.record(7, 9, 9, 9);
        board.set_online(7, true);
        board.remove(7);
        assert_eq!(board.top(20).len(), 1);
    }
}
