use std::f32::consts::PI;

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
        action_seq: 0,
    }
}

/// What a `class` player at the origin does with a foe `foe_x` away along +X.
fn choose(class: ClassId, you: &SelfState, health: f32, foe_x: f32) -> MoveInput {
    let (me, foe) = (at(1, 0.0, 0.0), at(2, foe_x, 0.0));
    decide(&View { class, me: &me, you, health, foe: Some(&foe), allies: &[], threats: &[], dodges: true })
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

/// What a `class` player at the origin does with a foe at `foe_at` and allies standing at `allies`.
fn choose_among(class: ClassId, you: &SelfState, foe_at: (f32, f32), allies: &[(f32, f32)]) -> MoveInput {
    let (me, foe) = (at(1, 0.0, 0.0), at(2, foe_at.0, foe_at.1));
    let allies: Vec<EntityState> = allies.iter().zip(3..).map(|(&(x, z), id)| at(id, x, z)).collect();
    decide(&View { class, me: &me, you, health: 1.0, foe: Some(&foe), allies: &allies, threats: &[], dodges: true })
}

#[test]
fn a_party_member_keeps_its_distance_from_an_ally() {
    let input = choose_among(ClassId::Knight, &ready(1), (10.0, 0.0), &[(0.0, 1.0)]);
    assert!(input.move_x > 0.0, "still heads for the foe");
    assert!(input.move_z < 0.0, "and away from the ally: {}", input.move_z);
    assert!(input.move_x.hypot(input.move_z) <= 1.0 + 1e-5, "never faster than a step");
    // An ally further off than the spacing changes nothing.
    let far = choose_among(ClassId::Knight, &ready(1), (10.0, 0.0), &[(0.0, 4.0)]);
    assert_eq!((far.move_x, far.move_z), (1.0, 0.0));
}

#[test]
fn no_nova_on_top_of_an_ally() {
    // Whirlwind is a 3.6 nova: an ally one unit behind would be hit.
    let input = choose_among(ClassId::Knight, &ready(6), (2.0, 0.0), &[(-1.0, 0.0)]);
    assert_ne!(input.action, Action::Skill2);
    // Out of its reach, the ally is spared nothing.
    let clear = choose_among(ClassId::Knight, &ready(6), (2.0, 0.0), &[(-5.0, 0.0)]);
    assert_eq!(clear.action, Action::Skill2);
}

#[test]
fn no_swing_through_an_ally() {
    let mut cooling = ready(6);
    cooling.cooldowns = [0.0, 5.0, 5.0, 5.0, 0.0];
    let input = choose_among(ClassId::Knight, &cooling, (2.0, 0.0), &[(1.0, 0.0)]);
    assert_eq!(input.action, Action::None);
    // An ally behind it is out of the swing.
    let behind = choose_among(ClassId::Knight, &cooling, (2.0, 0.0), &[(-1.0, 0.0)]);
    assert_eq!(behind.action, Action::Attack);
}

#[test]
fn a_spread_party_of_fighters_beats_a_boss_its_members_cannot() {
    let boss_level = 24 + fightworld_game::monsters::defs::monster(MonsterKind::SkeletonGolem).level_bonus;
    let knight = Contender::typical(ClassId::Knight, 24).steady();
    let alone = hunt(knight, MonsterKind::SkeletonGolem, boss_level, 10.0);
    assert_eq!(alone.won, Some(false));
    let party = raid(&[knight; 3], MonsterKind::SkeletonGolem, boss_level);
    assert_eq!(party.won, Some(true), "{party:?}");
}

#[test]
fn nobody_in_sight_means_standing_still() {
    let me = at(1, 0.0, 0.0);
    let input = decide(&View {
        class: ClassId::Rogue,
        me: &me,
        you: &ready(6),
        health: 1.0,
        foe: None,
        allies: &[],
        threats: &[],
        dodges: true,
    });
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
    // It barely scratches it. A novice who rolls out of the boss's telegraphs lives three times as
    // long (about 27 s, not 9) and so chips away more, but still leaves it with three quarters.
    assert!(fight.foe_health_left > 0.75, "left {}", fight.foe_health_left);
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
    record.add(Fight { won: Some(true), seconds: 4.0, health_left: 0.75, foe_health_left: 0.0, ..Fight::default() });
    record.add(Fight { won: Some(false), seconds: 9.0, health_left: 0.0, foe_health_left: 0.5, ..Fight::default() });
    record.add(Fight { won: None, seconds: 90.0, health_left: 0.5, foe_health_left: 0.5, ..Fight::default() });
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

use fightworld_game::balance::{REACTION, Windup, Windups, move_def};
use fightworld_game::combat::defs::area;
use fightworld_protocol::{Event, FLAG_DEAD, FLAG_STAGGERED, FLAG_STUNNED, SkillRef};

const GOLEM_SMASH: SkillRef = SkillRef::Monster { kind: MonsterKind::SkeletonGolem, special: false };
const LEAP_CHOP: SkillRef = SkillRef::Class { class: ClassId::Barbarian, slot: 1 };
const POWER_SHOT: SkillRef = SkillRef::Class { class: ClassId::Ranger, slot: 1 };

/// The `Action` a server sends when `id` begins `skill` along `dir`.
fn action(id: u32, skill: SkillRef, dir: (f32, f32)) -> Event {
    let def = move_def(skill).expect("a move");
    Event::Action {
        id,
        anim: def.anim,
        skill,
        windup: def.windup,
        lock: def.lock,
        area: area(&def.effect),
        dir_x: dir.0,
        dir_z: dir.1,
    }
}

/// `state` with `flags` set.
fn flagged(mut state: EntityState, flags: u16) -> EntityState {
    state.flags = flags;
    state
}

/// The move `skill` by `by` standing at (x, z), heard `age` seconds ago.
fn windup(by: u32, skill: SkillRef, x: f32, z: f32, dir: (f32, f32), age: f32) -> Windup {
    let mut heard = Windups::default();
    heard.hear(&[action(by, skill, dir)], &[at(by, x, z)]);
    let mut w = heard.all()[0];
    w.age = age;
    w
}

#[test]
fn a_heard_move_knows_its_maker_ground_weight_and_landing() {
    let smash = windup(7, GOLEM_SMASH, 1.0, 2.0, (0.0, -1.0), 0.0);
    let def = move_def(GOLEM_SMASH).unwrap();
    assert_eq!((smash.by, smash.x, smash.z, smash.dir_x, smash.dir_z), (7, 1.0, 2.0, 0.0, -1.0));
    assert_eq!(smash.area, area(&def.effect));
    assert!(smash.heavy && !smash.shoots);
    assert_eq!((smash.age, smash.lands, smash.landing), (0.0, def.windup, 0.0));

    // A leap lands after its wind-up and its run, and its blow reaches past the line's end.
    let leap = windup(8, LEAP_CHOP, 0.0, 0.0, (0.0, 1.0), 0.0);
    assert!((leap.lands - 0.4).abs() < 1e-5, "lands at {}", leap.lands);
    assert_eq!(leap.landing, 3.0);

    let shot = windup(9, POWER_SHOT, 0.0, 0.0, (0.0, 1.0), 0.0);
    assert!(shot.shoots && shot.heavy && shot.area.is_none());
}

#[test]
fn a_move_is_seen_until_it_lands() {
    let mut heard = Windups::default();
    let golem = at(7, 0.0, 0.0);
    let windup = move_def(GOLEM_SMASH).unwrap().windup;
    // The last whole tick before it lands, and the tick after.
    let before = ((windup / 0.05) - 0.5).floor() as usize;
    heard.hear(&[action(7, GOLEM_SMASH, (0.0, 1.0))], std::slice::from_ref(&golem));
    for _ in 0..before {
        heard.hear(&[], std::slice::from_ref(&golem));
    }
    assert_eq!(heard.all().len(), 1, "still winding up after {} ticks", before);
    assert!((heard.all()[0].age - before as f32 * 0.05).abs() < 1e-4);
    for _ in 0..2 {
        heard.hear(&[], std::slice::from_ref(&golem));
    }
    assert!(heard.all().is_empty(), "landed once its {windup} s wind-up is over");
}

#[test]
fn forgets_a_move_whose_maker_fell_reels_or_is_gone() {
    for flags in [FLAG_DEAD, FLAG_STUNNED, FLAG_STAGGERED] {
        let mut heard = Windups::default();
        heard.hear(&[action(7, GOLEM_SMASH, (0.0, 1.0))], &[at(7, 0.0, 0.0)]);
        heard.hear(&[], &[flagged(at(7, 0.0, 0.0), flags)]);
        assert!(heard.all().is_empty(), "flags {flags:#b}");
    }
    let mut heard = Windups::default();
    heard.hear(&[action(7, GOLEM_SMASH, (0.0, 1.0))], &[at(7, 0.0, 0.0)]);
    heard.hear(&[], &[]);
    assert!(heard.all().is_empty(), "a maker out of sight takes its move with it");
}

#[test]
fn a_new_move_ends_the_last_and_a_swing_follows_its_maker() {
    let mut heard = Windups::default();
    heard.hear(&[action(7, GOLEM_SMASH, (0.0, 1.0))], &[at(7, 0.0, 0.0)]);
    heard.hear(&[action(7, GOLEM_SMASH, (1.0, 0.0))], &[at(7, 0.0, 0.0)]);
    assert_eq!(heard.all().len(), 1);
    assert_eq!(heard.all()[0].dir_x, 1.0);
    heard.hear(&[], &[at(7, 3.0, 4.0)]);
    assert_eq!((heard.all()[0].x, heard.all()[0].z), (3.0, 4.0), "a swing goes off where its maker stands");

    let mut heard = Windups::default();
    heard.hear(&[action(8, LEAP_CHOP, (0.0, 1.0))], &[at(8, 0.0, 0.0)]);
    heard.hear(&[], &[at(8, 0.0, 2.0)]);
    assert_eq!((heard.all()[0].x, heard.all()[0].z), (0.0, 0.0), "a charge's line starts where it began");
}

#[test]
fn what_a_move_covers() {
    let smash = windup(7, GOLEM_SMASH, 0.0, 0.0, (0.0, 1.0), 0.0);
    assert!(smash.covers(0.0, 3.0, 0.5), "in front");
    assert!(!smash.covers(0.0, -3.0, 0.5), "behind");
    assert!(!smash.covers(0.0, 6.0, 0.5), "out of reach");

    let leap = windup(8, LEAP_CHOP, 0.0, 0.0, (0.0, 1.0), 0.0);
    assert!(leap.covers(2.0, 7.0, 0.5), "beside the landing, inside its blow");
    assert!(!leap.covers(5.0, 3.0, 0.5), "well to the side of the line");
    assert!(!windup(9, POWER_SHOT, 0.0, 0.0, (0.0, 1.0), 0.0).covers(0.0, 3.0, 0.5), "a shot has no ground");
}

#[test]
fn rolling_clear_goes_away_from_a_swing_and_aside_from_a_charge() {
    let smash = windup(7, GOLEM_SMASH, 0.0, 0.0, (0.0, 1.0), 0.0);
    let (x, z) = smash.escape(0.0, 2.0);
    assert!(x.abs() < 1e-5 && (z - 1.0).abs() < 1e-5, "({x}, {z})");

    let leap = windup(8, LEAP_CHOP, 0.0, 0.0, (0.0, 1.0), 0.0);
    let (x, z) = leap.escape(1.0, 4.0);
    assert!((x - 1.0).abs() < 1e-5 && z.abs() < 1e-5, "to its own side, ({x}, {z})");
    let (x, _) = leap.escape(-1.0, 4.0);
    assert!((x + 1.0).abs() < 1e-5);
}

#[test]
fn a_shot_aims_at_what_lies_along_its_direction() {
    let shot = windup(9, POWER_SHOT, 0.0, 0.0, (0.0, 1.0), REACTION);
    assert!(shot.aims_at(1.0, 10.0));
    assert!(!shot.aims_at(10.0, 1.0));
    assert!(!shot.aims_at(0.0, -10.0));
}

use fightworld_protocol::{FLAG_BLOCKING, FLAG_ROOTED};

/// What a `class` player at the origin, with `me_flags`, does against `foe` with `threats` under way.
fn react(class: ClassId, you: &SelfState, me_flags: u16, foe: EntityState, threats: &[Windup]) -> MoveInput {
    let me = flagged(at(1, 0.0, 0.0), me_flags);
    decide(&View { class, me: &me, you, health: 1.0, foe: Some(&foe), allies: &[], threats, dodges: true })
}

#[test]
fn a_fighter_rolls_out_of_a_heavy_swing_it_sees_coming() {
    let smash = windup(2, GOLEM_SMASH, 0.0, 2.5, (0.0, -1.0), REACTION);
    let input = react(ClassId::Knight, &ready(6), 0, at(2, 0.0, 2.5), &[smash]);
    assert_eq!(input.action, Action::Dodge);
    assert!(input.move_z < -0.9, "away from the golem: {}", input.move_z);
}

#[test]
fn but_not_before_it_could_react_nor_from_what_misses_it_nor_from_a_light_blow() {
    let golem = at(2, 0.0, 2.5);
    let early = windup(2, GOLEM_SMASH, 0.0, 2.5, (0.0, -1.0), REACTION - 0.1);
    assert_ne!(react(ClassId::Knight, &ready(6), 0, golem.clone(), &[early]).action, Action::Dodge);
    let wide = windup(2, GOLEM_SMASH, 0.0, 2.5, (0.0, 1.0), REACTION);
    assert_ne!(react(ClassId::Knight, &ready(6), 0, golem.clone(), &[wide]).action, Action::Dodge);
    let slash = SkillRef::Monster { kind: MonsterKind::SkeletonMinion, special: false };
    let light = windup(2, slash, 0.0, 2.0, (0.0, -1.0), REACTION);
    assert_ne!(react(ClassId::Knight, &ready(6), 0, at(2, 0.0, 2.0), &[light]).action, Action::Dodge);
}

#[test]
fn nor_without_a_roll_to_spend() {
    let golem = at(2, 0.0, 2.5);
    let smash = windup(2, GOLEM_SMASH, 0.0, 2.5, (0.0, -1.0), REACTION);
    let mut cooling = ready(6);
    cooling.cooldowns[4] = 0.5;
    assert_ne!(react(ClassId::Knight, &cooling, 0, golem.clone(), &[smash]).action, Action::Dodge);
    let mut spent = ready(6);
    spent.resource = 10.0;
    assert_ne!(react(ClassId::Knight, &spent, 0, golem.clone(), &[smash]).action, Action::Dodge);
    assert_ne!(react(ClassId::Knight, &ready(6), FLAG_ROOTED, golem.clone(), &[smash]).action, Action::Dodge);
    let me = at(1, 0.0, 0.0);
    let steady = View {
        class: ClassId::Knight,
        me: &me,
        you: &ready(6),
        health: 1.0,
        foe: Some(&golem),
        allies: &[],
        threats: &[smash],
        dodges: false,
    };
    assert_ne!(decide(&steady).action, Action::Dodge);
}

#[test]
fn a_charge_is_rolled_out_of_sideways() {
    let leap = windup(2, LEAP_CHOP, 0.0, 8.0, (0.0, -1.0), REACTION);
    let input = react(ClassId::Mage, &ready(6), 0, at(2, 0.0, 8.0), &[leap]);
    // The mage stands on the line itself, so either side will do.
    assert_eq!(input.action, Action::Dodge);
    assert!(input.move_x.abs() > 0.9, "aside: ({}, {})", input.move_x, input.move_z);
}

#[test]
fn a_knight_turns_its_block_to_a_shot_being_wound_up_at_it() {
    let shoot = SkillRef::Class { class: ClassId::Ranger, slot: 0 };
    let ranger = at(2, 0.0, 12.0);
    let aimed = windup(2, shoot, 0.0, 12.0, (0.0, -1.0), REACTION);
    let input = react(ClassId::Knight, &ready(6), 0, ranger.clone(), &[aimed]);
    assert_eq!(input.action, Action::Skill3);
    assert!(input.aim_z > 0.9, "toward the shooter");

    let elsewhere = windup(2, shoot, 0.0, 12.0, (1.0, 0.0), REACTION);
    assert_ne!(react(ClassId::Knight, &ready(6), 0, ranger.clone(), &[elsewhere]).action, Action::Skill3);
    assert_ne!(
        react(ClassId::Knight, &ready(3), 0, ranger.clone(), &[aimed]).action,
        Action::Skill3,
        "no Block before 6"
    );
    assert_ne!(react(ClassId::Mage, &ready(6), 0, ranger, &[aimed]).action, Action::Skill3, "a mage has no Block");
}

#[test]
fn nobody_shoots_into_a_raised_shields_front() {
    let mut knight = flagged(at(2, 0.0, 10.0), FLAG_BLOCKING);
    knight.facing = PI; // looking along -Z, at the mage
    assert_eq!(react(ClassId::Mage, &ready(6), 0, knight.clone(), &[]).action, Action::None);
    knight.facing = 0.0; // its back to the mage
    assert_eq!(react(ClassId::Mage, &ready(6), 0, knight, &[]).action, Action::Skill1, "Fireball into its back");
}

#[test]
fn a_rooted_fighter_does_not_try_to_charge() {
    let foe = at(2, 0.0, 4.0);
    assert_eq!(react(ClassId::Knight, &ready(1), 0, foe.clone(), &[]).action, Action::Skill1);
    assert_eq!(react(ClassId::Knight, &ready(1), FLAG_ROOTED, foe, &[]).action, Action::None);
}

#[test]
fn a_steady_fighter_is_the_same_fighter_that_never_rolls() {
    let typical = Contender::typical(ClassId::Rogue, 6);
    assert!(typical.dodges);
    assert_eq!(typical.steady(), Contender { dodges: false, ..typical });
}

use fightworld_game::balance::{HUNT_DISTANCE, Heavy, heavy_pressure, telegraph_trials};
use fightworld_game::monsters::defs::monster;

#[test]
fn heavy_tallies_add_up_and_divide() {
    let mut a = Heavy { faced: 3, taken: 20.0 };
    a.merge(Heavy { faced: 1, taken: 10.0 });
    assert_eq!(a, Heavy { faced: 4, taken: 30.0 });
    assert_eq!(a.per_move(), 7.5);
    assert_eq!(Heavy::default().per_move(), 0.0);
}

#[test]
fn a_fight_counts_the_heavy_moves_each_side_faced_and_what_they_did() {
    let knight = Contender::typical(ClassId::Knight, 6).steady();
    let fight = duel(knight, knight, 6.0);
    assert!(fight.heavy.faced > 0 && fight.foe_heavy.faced > 0, "{fight:?}");
    assert!(fight.heavy.taken + fight.foe_heavy.taken > 0.0, "{fight:?}");
    let flipped = fight.flipped();
    assert_eq!((flipped.heavy, flipped.foe_heavy), (fight.foe_heavy, fight.heavy));
}

#[test]
fn rolling_takes_the_sting_out_of_a_golems_heavy_blows() {
    let golem = 24 + monster(MonsterKind::SkeletonGolem).level_bonus;
    let knight = Contender::typical(ClassId::Knight, 24);
    let steady = hunt(knight.steady(), MonsterKind::SkeletonGolem, golem, HUNT_DISTANCE).heavy;
    let rolling = hunt(knight, MonsterKind::SkeletonGolem, golem, HUNT_DISTANCE).heavy;
    assert!(steady.faced > 0 && rolling.faced > 0, "steady {steady:?}, rolling {rolling:?}");
    assert!(rolling.per_move() < steady.per_move(), "steady {steady:?}, rolling {rolling:?}");
}

#[test]
fn heavy_pressure_sums_every_class_at_every_level() {
    let kind = MonsterKind::OrcBrute;
    let mut sum = Heavy::default();
    for class in ClassId::ALL {
        let fight = hunt(Contender::typical(class, 3).steady(), kind, 3 + monster(kind).level_bonus, HUNT_DISTANCE);
        sum.merge(fight.heavy);
    }
    assert_eq!(heavy_pressure(kind, &[3], false), sum);
    assert!(sum.faced > 0);
}

#[test]
fn every_elite_and_boss_is_tried() {
    let kinds: Vec<MonsterKind> = telegraph_trials().iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds.len(), 5);
    for kind in [
        MonsterKind::Necromancer,
        MonsterKind::OrcBrute,
        MonsterKind::Werewolf,
        MonsterKind::SkeletonGolem,
        MonsterKind::BlackKnight,
    ] {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
}

#[test]
fn a_fighter_still_held_by_its_own_move_rolls_only_once_free() {
    let smash = windup(2, GOLEM_SMASH, 0.0, 2.5, (0.0, -1.0), REACTION);
    let golem = at(2, 0.0, 2.5);
    let slash = &fightworld_game::combat::defs::kit(ClassId::Knight).attack;
    // A slash begun a tenth of a second ago still holds the knight: a roll pressed now would only wait.
    let mut swinging = ready(6);
    swinging.cooldowns[0] = slash.cooldown - 0.1;
    assert_ne!(react(ClassId::Knight, &swinging, 0, golem.clone(), &[smash]).action, Action::Dodge);
    // Once the slash's lock is over, it rolls.
    swinging.cooldowns[0] = slash.cooldown - slash.lock - 0.05;
    assert_eq!(react(ClassId::Knight, &swinging, 0, golem, &[smash]).action, Action::Dodge);
}
