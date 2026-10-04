use fightworld_game::balance::{Contender, FIGHT_LIMIT, View, decide, duel, hunt, preferred_range, raid};
use fightworld_game::world::{MoveInput, VIEW_RADIUS};
use fightworld_protocol::{Action, ClassId, EntityState, MonsterKind, SelfState};

fn at(id: u32, x: f32, z: f32) -> EntityState {
    EntityState { id, x, z, facing: 0.0, moving: false, hp: 100, flags: 0 }
}

/// A player of `level` with a full resource bar and nothing cooling down.
fn ready(level: u32) -> SelfState {
    SelfState {
        resource: 100.0,
        cooldowns: [0.0; 5],
        speed_factor: 1.0,
        level,
        xp: 0,
        xp_next: 100,
        potion_cooldown: 0.0,
    }
}

/// What a `class` player at the origin does with a foe `foe_x` away along +X.
fn choose(class: ClassId, you: &SelfState, health: f32, foe_x: f32) -> MoveInput {
    let (me, foe) = (at(1, 0.0, 0.0), at(2, foe_x, 0.0));
    decide(&View { class, me: &me, you, health, foe: Some(&foe) })
}

#[test]
fn melee_closes_in_and_ranged_keeps_its_distance() {
    assert!(choose(ClassId::Knight, &ready(1), 1.0, 10.0).move_x > 0.9, "a knight walks at a far foe");
    assert!(choose(ClassId::Mage, &ready(1), 1.0, 5.0).move_x < -0.9, "a mage backs away from a near one");
    let holding = choose(ClassId::Mage, &ready(1), 1.0, preferred_range(ClassId::Mage));
    assert_eq!((holding.move_x, holding.move_z), (0.0, 0.0), "and holds at its range");
    assert!(holding.aim_x > 0.9, "facing the foe");
}

#[test]
fn a_ready_skill_that_fits_comes_before_the_basic_attack() {
    // Next to its foe at level 6, a knight has Whirlwind (a 3.6 nova) ready; Block waits until it is hurt.
    assert_eq!(choose(ClassId::Knight, &ready(6), 1.0, 2.0).action, Action::Skill2);
    assert_eq!(choose(ClassId::Knight, &ready(6), 0.5, 2.0).action, Action::Skill3);
}

#[test]
fn skills_wait_for_their_level_their_cooldown_and_resource() {
    assert_eq!(choose(ClassId::Knight, &ready(1), 1.0, 2.0).action, Action::Skill1, "only Shield Bash at level 1");
    let mut cooling = ready(6);
    cooling.cooldowns = [0.0, 5.0, 5.0, 5.0, 0.0];
    assert_eq!(choose(ClassId::Knight, &cooling, 1.0, 2.0).action, Action::Attack);
    let mut spent = ready(6);
    spent.resource = 5.0;
    assert_eq!(choose(ClassId::Knight, &spent, 1.0, 2.0).action, Action::Attack);
    let mut swinging = cooling.clone();
    swinging.cooldowns[0] = 0.3;
    assert_eq!(choose(ClassId::Knight, &swinging, 1.0, 2.0).action, Action::None);
}

#[test]
fn blink_jumps_away_from_the_foe() {
    let mage = choose(ClassId::Mage, &ready(6), 1.0, 2.0);
    assert_eq!(mage.action, Action::Skill3);
    assert!(mage.aim_x < -0.9);
}

#[test]
fn nobody_in_sight_means_standing_still() {
    let me = at(1, 0.0, 0.0);
    let input = decide(&View { class: ClassId::Rogue, me: &me, you: &ready(6), health: 1.0, foe: None });
    assert_eq!((input.move_x, input.move_z, input.action), (0.0, 0.0, Action::None));
}

#[test]
fn a_veteran_cuts_down_a_fresh_skeleton_quickly() {
    let fight = hunt(Contender::typical(ClassId::Knight, 20), MonsterKind::SkeletonMinion, 1, 6.0);
    assert_eq!(fight.won, Some(true));
    assert!(fight.seconds < 5.0, "took {} s", fight.seconds);
    assert!(fight.health_left > 0.8);
    assert_eq!(fight.foe_health_left, 0.0);
}

#[test]
fn a_novice_falls_to_a_boss() {
    let fight = hunt(Contender::typical(ClassId::Knight, 1), MonsterKind::BlackKnight, 20, 6.0);
    assert_eq!(fight.won, Some(false));
    assert_eq!(fight.health_left, 0.0);
    assert!(fight.foe_health_left > 0.9);
}

#[test]
fn fights_are_repeatable_and_report_both_sides() {
    let (a, b) = (Contender::typical(ClassId::Ranger, 6), Contender::typical(ClassId::Barbarian, 6));
    let fight = duel(a, b, 14.0);
    assert_eq!(fight, duel(a, b, 14.0), "the same fight twice ends the same way");
    let flipped = fight.flipped();
    assert_eq!(flipped.won, fight.won.map(|won| !won));
    assert_eq!((flipped.health_left, flipped.foe_health_left), (fight.foe_health_left, fight.health_left));
}

#[test]
fn typical_gear_follows_level() {
    use fightworld_protocol::Rarity;
    assert_eq!(Contender::typical(ClassId::Druid, 9).gear, Rarity::Common);
    assert_eq!(Contender::typical(ClassId::Druid, 10).gear, Rarity::Rare);
    assert_eq!(Contender::typical(ClassId::Druid, 20).gear, Rarity::Epic);
}

#[test]
fn fighters_who_never_see_each_other_draw_at_the_limit() {
    let knight = Contender::typical(ClassId::Knight, 6);
    let fight = duel(knight, knight, VIEW_RADIUS * 2.5);
    assert_eq!(fight.won, None);
    assert_eq!(fight.seconds, FIGHT_LIMIT);
    assert_eq!((fight.health_left, fight.foe_health_left), (1.0, 1.0));
}

#[test]
fn a_strong_party_overwhelms_a_weak_monster() {
    let party = [Contender::typical(ClassId::Knight, 20); 4];
    let fight = raid(&party, MonsterKind::SkeletonMinion, 1);
    assert_eq!(fight.won, Some(true));
    assert_eq!(fight.foe_health_left, 0.0);
    // Party members can hurt each other with arcs, so not full health.
    assert!(fight.health_left > 0.5, "left {}", fight.health_left);
}

use fightworld_game::balance::{Fight, Record, kills_to_afford, kills_to_reach, median, minutes_to_reach};

#[test]
fn a_record_tallies_wins_draws_and_the_health_lost_in_wins() {
    let mut record = Record::default();
    record.add(Fight { won: Some(true), seconds: 4.0, health_left: 0.75, foe_health_left: 0.0 });
    record.add(Fight { won: Some(false), seconds: 9.0, health_left: 0.0, foe_health_left: 0.5 });
    record.add(Fight { won: None, seconds: 90.0, health_left: 0.5, foe_health_left: 0.5 });
    assert_eq!((record.wins, record.losses, record.draws, record.fights()), (1, 1, 1, 3));
    assert!((record.win_share() - 1.0 / 3.0).abs() < 1e-6);
    assert_eq!(record.median_seconds(), 9.0);
    assert_eq!(record.median_lost(), 0.25);
    assert_eq!(Record::default().median_lost(), 1.0, "no wins counts as losing everything");
    assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
}

#[test]
fn levelling_and_gold_arithmetic() {
    // Level 1 to 2 needs 100 XP; an equal-level common monster at level 1 is worth 10.
    assert_eq!(kills_to_reach(2), 10.0);
    // Ten kills of 5 s each, plus travel.
    let minutes = minutes_to_reach(2, |_| 5.0);
    let expected = 10.0 * (5.0 + fightworld_game::balance::TRAVEL_SECONDS) / 60.0;
    assert!((minutes - expected).abs() < 1e-4);
    // A level-10 common drops 20 gold on average, so 80 gold takes 4 kills.
    assert_eq!(kills_to_afford(80, 10), 4.0);
}
