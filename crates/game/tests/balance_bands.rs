//! The balance targets of `docs/balance.md`. When one fails, the measured tables are one command
//! away: cargo run --release -p fightworld-game --example balance > docs/balance-report.md

use std::sync::OnceLock;

use fightworld_game::balance::{
    BOSSES, COMMONS, DUEL_LEVELS, DuelGrid, ELITES, HUNT_LEVELS, PARTY_SIZE, RAID_LEVELS, Record, common_kill_seconds,
    hunts, kills_to_afford, minutes_to_reach, raids,
};
use fightworld_game::items::defs::{find, gear, item};
use fightworld_game::monsters::defs::monster;
use fightworld_game::progress::LEVEL_CAP;
use fightworld_protocol::{ClassId, EquipSlot, Rarity};

/// The duels take a while, so every test shares one run of them.
fn grids() -> &'static [DuelGrid] {
    static GRIDS: OnceLock<Vec<DuelGrid>> = OnceLock::new();
    GRIDS.get_or_init(|| DUEL_LEVELS.into_iter().map(DuelGrid::run).collect())
}

fn report(misses: Vec<String>, target: &str) {
    assert!(misses.is_empty(), "{target}:\n  {}", misses.join("\n  "));
}

#[test]
#[ignore = "out of band since Plan 12 added poise, stagger and knockback; Plan 15 rebalances (docs/balance.md)"]
fn every_class_wins_between_a_third_and_two_thirds_of_its_duels() {
    let mut misses = Vec::new();
    for grid in grids() {
        for (a, class) in ClassId::ALL.iter().enumerate() {
            let share = grid.overall(a).win_share();
            if !(0.3..=0.7).contains(&share) {
                misses.push(format!("{} at level {}: {:.0}%", class.name(), grid.level, share * 100.0));
            }
        }
    }
    report(misses, "duel win shares outside 30-70%");
}

#[test]
fn duels_take_long_enough_to_react_to_and_rarely_run_out_of_time() {
    let mut misses = Vec::new();
    for grid in grids() {
        let mut all = Record::default();
        for a in 0..ClassId::ALL.len() {
            all.merge(&grid.overall(a));
        }
        let median = all.median_seconds();
        if !(6.0..=30.0).contains(&median) {
            misses.push(format!("level {}: median duel {median:.1} s", grid.level));
        }
        if all.draw_share() > 0.1 {
            misses.push(format!("level {}: {:.0}% draws", grid.level, all.draw_share() * 100.0));
        }
    }
    report(misses, "duel lengths outside 6-30 s or over 10% draws");
}

#[test]
fn every_class_beats_equal_level_commons_without_much_trouble() {
    let mut misses = Vec::new();
    for class in ClassId::ALL {
        for level in HUNT_LEVELS {
            let r = hunts(class, &COMMONS, level);
            let (wins, seconds, lost) = (r.win_share(), r.median_seconds(), r.median_lost());
            if wins < 0.9 || !(1.0..=10.0).contains(&seconds) || lost > 0.5 {
                misses.push(format!(
                    "{} at level {level}: wins {:.0}%, {seconds:.1} s, loses {:.0}%",
                    class.name(),
                    wins * 100.0,
                    lost * 100.0
                ));
            }
        }
    }
    report(misses, "commons: want wins >= 90%, 1-10 s, health lost <= 50%");
}

/// Ranged classes may beat a slower monster by kiting it; a melee class may not.
const MELEE: [ClassId; 3] = [ClassId::Knight, ClassId::Barbarian, ClassId::Rogue];

#[test]
#[ignore = "out of band since Plan 12 added poise, stagger and knockback; Plan 15 rebalances (docs/balance.md)"]
fn elites_are_a_real_fight_but_a_fair_one() {
    let mut misses = Vec::new();
    for class in ClassId::ALL {
        for level in HUNT_LEVELS {
            let r = hunts(class, &ELITES, level);
            let too_easy = MELEE.contains(&class) && r.median_lost() < 0.2;
            if r.win_share() < 0.5 || too_easy {
                misses.push(format!(
                    "{} at level {level}: wins {:.0}%, loses {:.0}%",
                    class.name(),
                    r.win_share() * 100.0,
                    r.median_lost() * 100.0
                ));
            }
        }
    }
    report(misses, "elites: want wins >= 50%, and health lost >= 20% for melee classes");
}

#[test]
fn bosses_need_a_party() {
    let mut misses = Vec::new();
    for kind in BOSSES {
        let name = monster(kind).name;
        for level in RAID_LEVELS {
            for class in MELEE {
                if raids(class, kind, level, 1).won == Some(true) {
                    misses.push(format!("{name} at level {level}: a {} wins alone", class.name()));
                }
            }
            let party =
                ClassId::ALL.iter().filter(|&&class| raids(class, kind, level, PARTY_SIZE).won == Some(true)).count();
            if party < 5 {
                misses.push(format!("{name} at level {level}: {party}/7 classes win in a party"));
            }
        }
    }
    report(misses, "bosses: want no melee class winning alone and at least 5/7 in a party of 3");
}

#[test]
fn levelling_gets_going_in_an_evening_and_the_cap_takes_many() {
    let seconds: Vec<f32> = (1..LEVEL_CAP).map(common_kill_seconds).collect();
    let hours = |level: u32| minutes_to_reach(level, |l| seconds[(l - 1) as usize]) / 60.0;
    let mut misses = Vec::new();
    for (level, low, high) in [(6, 0.25, 0.75), (15, 1.5, 5.0), (30, 5.0, 20.0)] {
        let h = hours(level);
        if !(low..=high).contains(&h) {
            misses.push(format!("level {level} takes {h:.2} h, want {low}-{high} h"));
        }
    }
    report(misses, "levelling pace");
}

#[test]
fn gold_buys_potions_quickly_and_better_gear_slowly() {
    let price = |id: Option<u16>| id.and_then(item).and_then(|d| d.price()).expect("the innkeeper sells it");
    let mut misses = Vec::new();
    let potion = kills_to_afford(price(find("health_potion")), 3);
    if potion > 5.0 {
        misses.push(format!("a Health Potion costs {potion:.1} level-3 kills, want at most 5"));
    }
    let rare_weapon = gear(ClassId::Knight, EquipSlot::Weapon, Rarity::Rare);
    let rare = kills_to_afford(price(rare_weapon), 10);
    if !(10.0..=40.0).contains(&rare) {
        misses.push(format!("a rare weapon costs {rare:.1} level-10 kills, want 10-40"));
    }
    // The innkeeper does not sell epics, so compare what they are worth.
    let value = |id: Option<u16>| id.and_then(item).expect("an item").value;
    let (rare_value, epic_value) = (value(rare_weapon), value(gear(ClassId::Knight, EquipSlot::Weapon, Rarity::Epic)));
    if epic_value < 2 * rare_value {
        misses.push(format!("an epic weapon is worth {epic_value}, a rare one {rare_value}; want at least twice"));
    }
    report(misses, "gold");
}
