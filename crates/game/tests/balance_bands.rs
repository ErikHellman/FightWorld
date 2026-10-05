//! The balance targets of `docs/balance.md`, measured by `fightworld_game::balance::targets`. When
//! one fails, the measured tables are one command away:
//! cargo run --release -p fightworld-game --example balance > docs/balance-report.md
//! and what misses each target, and by how much:
//! cargo run --release -p fightworld-game --example balance -- --score

use std::sync::OnceLock;

use fightworld_game::balance::{DUEL_LEVELS, DuelGrid, Miss, targets};

/// The duels take a while, so every test shares one run of them.
fn grids() -> &'static [DuelGrid] {
    static GRIDS: OnceLock<Vec<DuelGrid>> = OnceLock::new();
    GRIDS.get_or_init(|| DUEL_LEVELS.into_iter().map(DuelGrid::run).collect())
}

fn report(misses: Vec<Miss>, target: &str) {
    let lines: Vec<String> = misses.into_iter().map(|m| m.what).collect();
    assert!(lines.is_empty(), "{target}:\n  {}", lines.join("\n  "));
}

#[test]
#[ignore = "out of band until Plan 15's tuning (docs/balance.md)"]
fn every_class_wins_between_a_third_and_two_thirds_of_its_duels() {
    report(targets::duel_shares(grids()), "duel win shares outside 30-70%");
}

#[test]
#[ignore = "out of band until Plan 15's tuning (docs/balance.md)"]
fn no_class_is_a_hard_counter_to_another() {
    report(targets::hard_counters(grids()), "match-ups one class never wins");
}

#[test]
fn duels_take_long_enough_to_react_to_and_rarely_run_out_of_time() {
    report(targets::duel_lengths(grids()), "duel lengths outside 6-30 s or over 10% draws");
}

#[test]
fn every_class_beats_equal_level_commons_without_much_trouble() {
    report(targets::commons(), "commons: want wins >= 90%, 1-10 s, health lost <= 50%");
}

#[test]
#[ignore = "out of band until Plan 15's tuning (docs/balance.md)"]
fn elites_are_a_real_fight_but_a_fair_one() {
    report(targets::elites(), "elites: want wins >= 50%, and health lost >= 20% for melee classes");
}

#[test]
#[ignore = "out of band until Plan 15's tuning (docs/balance.md)"]
fn bosses_need_a_party() {
    report(targets::bosses(), "bosses: want no melee class winning alone and at least 5/7 in a party of 3");
}

#[test]
#[ignore = "out of band until Plan 15's tuning (docs/balance.md)"]
fn telegraphs_give_time_to_roll_out_of_heavy_moves() {
    report(targets::telegraphs(), "telegraphs: want rolling to cut each elite's and boss's heavy damage by 25%");
}

#[test]
fn levelling_gets_going_in_an_evening_and_the_cap_takes_many() {
    report(targets::levelling(), "levelling pace");
}

#[test]
fn gold_buys_potions_quickly_and_better_gear_slowly() {
    report(targets::gold(), "gold");
}
