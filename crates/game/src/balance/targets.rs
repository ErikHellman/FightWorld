//! The balance targets of `docs/balance.md`, measured. Each lists what misses it and by how much,
//! so the band tests (`tests/balance_bands.rs`) and the tuning score (`examples/balance.rs --
//! --score`) read the same numbers.

use fightworld_protocol::{ClassId, EquipSlot, Rarity};

use super::pace::{kills_to_afford, minutes_to_reach};
use super::survey::{
    BOSSES, COMMONS, DuelGrid, ELITES, HUNT_LEVELS, PARTY_SIZE, RAID_LEVELS, Record, common_kill_seconds,
    heavy_pressure, hunts, raids, telegraph_trials,
};
use crate::items::defs::{find, gear, item};
use crate::monsters::defs::monster;
use crate::progress::LEVEL_CAP;

/// Ranged classes may beat a slower monster by kiting it; a melee class may not.
pub const MELEE: [ClassId; 3] = [ClassId::Knight, ClassId::Barbarian, ClassId::Rogue];

/// One way a target is missed.
#[derive(Debug, Clone, PartialEq)]
pub struct Miss {
    pub what: String,
    /// How far outside its band, in points: percentage points for a share; for a time, a count of
    /// kills or a ratio, its distance from the band's nearer edge as a percent of that edge.
    pub by: f32,
}

/// Percentage points `share` lies outside `low..=high`; 0 inside.
fn points(share: f32, low: f32, high: f32) -> f32 {
    ((low - share).max(0.0) + (share - high).max(0.0)) * 100.0
}

/// How far `value` lies outside `low..=high`, as a percent of the nearer edge; 0 inside.
fn relative(value: f32, low: f32, high: f32) -> f32 {
    if value < low {
        (low - value) / low * 100.0
    } else if value > high {
        (value - high) / high * 100.0
    } else {
        0.0
    }
}

/// Adds a miss of `by` points, described by `what`, unless `by` is 0.
fn note(misses: &mut Vec<Miss>, by: f32, what: impl FnOnce() -> String) {
    if by > 0.0 {
        misses.push(Miss { what: what(), by });
    }
}

/// Every class wins 30-70% of its duels at every duel level.
pub fn duel_shares(grids: &[DuelGrid]) -> Vec<Miss> {
    let mut misses = Vec::new();
    for grid in grids {
        for (a, class) in ClassId::ALL.iter().enumerate() {
            let share = grid.overall(a).win_share();
            note(&mut misses, points(share, 0.3, 0.7), || {
                format!("{} at level {}: {:.0}%", class.name(), grid.level, share * 100.0)
            });
        }
    }
    misses
}

/// No hard counters: every class wins at least one duel against every other, at every duel level.
pub fn hard_counters(grids: &[DuelGrid]) -> Vec<Miss> {
    let mut misses = Vec::new();
    for grid in grids {
        for (a, class) in ClassId::ALL.iter().enumerate() {
            for (b, foe) in ClassId::ALL.iter().enumerate() {
                let record = &grid.cells[a][b];
                if a != b && record.wins == 0 {
                    // One win more is one fight's share.
                    let by = 100.0 / record.fights().max(1) as f32;
                    note(&mut misses, by, || {
                        format!("{} never beats {} at level {}", class.name(), foe.name(), grid.level)
                    });
                }
            }
        }
    }
    misses
}

/// Duels last 6-30 s at the median, and at most a tenth run out of time.
pub fn duel_lengths(grids: &[DuelGrid]) -> Vec<Miss> {
    let mut misses = Vec::new();
    for grid in grids {
        let mut all = Record::default();
        for a in 0..ClassId::ALL.len() {
            all.merge(&grid.overall(a));
        }
        let median = all.median_seconds();
        note(&mut misses, relative(median, 6.0, 30.0), || format!("level {}: median duel {median:.1} s", grid.level));
        let draws = all.draw_share();
        note(&mut misses, points(draws, 0.0, 0.1), || format!("level {}: {:.0}% draws", grid.level, draws * 100.0));
    }
    misses
}

/// Equal-level commons: every class wins at least 90%, in 1-10 s, losing at most half its health.
pub fn commons() -> Vec<Miss> {
    let mut misses = Vec::new();
    for class in ClassId::ALL {
        for level in HUNT_LEVELS {
            let r = hunts(class, &COMMONS, level);
            let (wins, seconds, lost) = (r.win_share(), r.median_seconds(), r.median_lost());
            let by = points(wins, 0.9, 1.0) + relative(seconds, 1.0, 10.0) + points(lost, 0.0, 0.5);
            note(&mut misses, by, || {
                format!(
                    "{} at level {level}: wins {:.0}%, {seconds:.1} s, loses {:.0}%",
                    class.name(),
                    wins * 100.0,
                    lost * 100.0
                )
            });
        }
    }
    misses
}

/// Equal-level elites: every class wins at least half; a melee class loses at least 20% health.
pub fn elites() -> Vec<Miss> {
    let mut misses = Vec::new();
    for class in ClassId::ALL {
        for level in HUNT_LEVELS {
            let r = hunts(class, &ELITES, level);
            let too_easy = if MELEE.contains(&class) { points(r.median_lost(), 0.2, 1.0) } else { 0.0 };
            note(&mut misses, points(r.win_share(), 0.5, 1.0) + too_easy, || {
                format!(
                    "{} at level {level}: wins {:.0}%, loses {:.0}%",
                    class.name(),
                    r.win_share() * 100.0,
                    r.median_lost() * 100.0
                )
            });
        }
    }
    misses
}

/// Bosses: no melee class wins alone, and at least 5 of 7 classes win in a party of 3.
pub fn bosses() -> Vec<Miss> {
    let class_share = 100.0 / ClassId::ALL.len() as f32;
    let mut misses = Vec::new();
    for kind in BOSSES {
        let name = monster(kind).name;
        for level in RAID_LEVELS {
            for class in MELEE {
                if raids(class, kind, level, 1).won == Some(true) {
                    note(&mut misses, class_share, || {
                        format!("{name} at level {level}: a {} wins alone", class.name())
                    });
                }
            }
            let party =
                ClassId::ALL.iter().filter(|&&class| raids(class, kind, level, PARTY_SIZE).won == Some(true)).count();
            let short = 5usize.saturating_sub(party) as f32 * class_share;
            note(&mut misses, short, || format!("{name} at level {level}: {party}/7 classes win in a party"));
        }
    }
    misses
}

/// Telegraphs work: against each elite and boss, rolling cuts the damage per heavy move by 25%.
pub fn telegraphs() -> Vec<Miss> {
    let mut misses = Vec::new();
    for (kind, levels) in telegraph_trials() {
        let name = monster(kind).name;
        let steady = heavy_pressure(kind, levels, false).per_move();
        let rolling = heavy_pressure(kind, levels, true).per_move();
        if steady <= 0.0 {
            note(&mut misses, 25.0, || format!("{name}: its heavy moves never land, so rolling cannot be measured"));
            continue;
        }
        let cut = 1.0 - rolling / steady;
        note(&mut misses, points(cut, 0.25, 1.0), || {
            format!("{name}: rolling cuts its heavy damage by {:.0}% ({steady:.1} to {rolling:.1} a move)", cut * 100.0)
        });
    }
    misses
}

/// Levelling on equal-level commons: level 6 in 15-45 min, 15 in 1.5-5 h, 30 in 5-20 h.
pub fn levelling() -> Vec<Miss> {
    let seconds: Vec<f32> = (1..LEVEL_CAP).map(common_kill_seconds).collect();
    let hours = |level: u32| minutes_to_reach(level, |l| seconds[(l - 1) as usize]) / 60.0;
    let mut misses = Vec::new();
    for (level, low, high) in [(6, 0.25, 0.75), (15, 1.5, 5.0), (30, 5.0, 20.0)] {
        let h = hours(level);
        note(&mut misses, relative(h, low, high), || format!("level {level} takes {h:.2} h, want {low}-{high} h"));
    }
    misses
}

/// Gold from equal-level commons: a Health Potion within 5 level-3 kills, a rare class weapon in
/// 10-40 level-10 kills, and an epic one worth at least twice a rare one.
pub fn gold() -> Vec<Miss> {
    let price = |id: Option<u16>| id.and_then(item).and_then(|d| d.price()).expect("the innkeeper sells it");
    let mut misses = Vec::new();
    let potion = kills_to_afford(price(find("health_potion")), 3);
    note(&mut misses, relative(potion, 0.0, 5.0), || {
        format!("a Health Potion costs {potion:.1} level-3 kills, want at most 5")
    });
    let rare_weapon = gear(ClassId::Knight, EquipSlot::Weapon, Rarity::Rare);
    let rare = kills_to_afford(price(rare_weapon), 10);
    note(&mut misses, relative(rare, 10.0, 40.0), || {
        format!("a rare weapon costs {rare:.1} level-10 kills, want 10-40")
    });
    // The innkeeper does not sell epics, so compare what they are worth.
    let value = |id: Option<u16>| id.and_then(item).expect("an item").value;
    let (rare_value, epic_value) = (value(rare_weapon), value(gear(ClassId::Knight, EquipSlot::Weapon, Rarity::Epic)));
    note(&mut misses, relative(epic_value as f32 / rare_value as f32, 2.0, f32::INFINITY), || {
        format!("an epic weapon is worth {epic_value}, a rare one {rare_value}; want at least twice")
    });
    misses
}

/// Every target by name, with what misses it.
pub fn all(grids: &[DuelGrid]) -> Vec<(&'static str, Vec<Miss>)> {
    vec![
        ("duel win shares", duel_shares(grids)),
        ("hard counters", hard_counters(grids)),
        ("duel lengths", duel_lengths(grids)),
        ("commons", commons()),
        ("elites", elites()),
        ("bosses", bosses()),
        ("telegraphs", telegraphs()),
        ("levelling", levelling()),
        ("gold", gold()),
    ]
}

#[cfg(test)]
mod tests {
    use super::{points, relative};

    #[test]
    fn a_share_misses_by_percentage_points() {
        assert_eq!(points(0.5, 0.3, 0.7), 0.0);
        assert!((points(0.25, 0.3, 0.7) - 5.0).abs() < 1e-4);
        assert!((points(0.8, 0.3, 0.7) - 10.0).abs() < 1e-4);
    }

    #[test]
    fn a_time_misses_by_a_percent_of_the_nearer_edge() {
        assert_eq!(relative(8.0, 6.0, 30.0), 0.0);
        assert!((relative(4.5, 6.0, 30.0) - 25.0).abs() < 1e-4);
        assert!((relative(45.0, 6.0, 30.0) - 50.0).abs() < 1e-4);
        assert_eq!(relative(3.0, 2.0, f32::INFINITY), 0.0);
    }
}
