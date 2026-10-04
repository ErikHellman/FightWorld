use std::f32::consts::{FRAC_PI_2, PI};

use fightworld_game::combat::defs::{DASH_AREA_WIDTH, DODGE, Effect, MAX_RESOURCE, SkillDef, area, kit};
use fightworld_game::combat::geometry::{first_contact, in_arc};
use fightworld_game::combat::poise::{LONG_STAGGER_SECONDS, Poise, STAGGER_IMMUNITY_SECONDS, STAGGER_SECONDS};
use fightworld_game::combat::status::{STAGGER_SPEED, StatusKind, Statuses};
use fightworld_game::monsters::defs::{LootTier, MONSTERS, pushed, stagger_seconds};
use fightworld_protocol::{Area, ClassId, MonsterKind};

#[test]
fn arc_hits_in_front_and_misses_behind() {
    // Facing 0 looks along +Z.
    assert!(in_arc(0.0, 0.0, 0.0, 3.0, 0.9, 0.0, 2.0, 0.5));
    assert!(!in_arc(0.0, 0.0, 0.0, 3.0, 0.9, 0.0, -2.0, 0.5));
    // Facing +X.
    assert!(in_arc(0.0, 0.0, FRAC_PI_2, 3.0, 0.9, 2.0, 0.0, 0.5));
    assert!(!in_arc(0.0, 0.0, FRAC_PI_2, 3.0, 0.9, 0.0, 2.0, 0.0));
}

#[test]
fn arc_respects_range_and_the_targets_size() {
    assert!(!in_arc(0.0, 0.0, 0.0, 3.0, 0.9, 0.0, 3.6, 0.5));
    assert!(in_arc(0.0, 0.0, 0.0, 3.0, 0.9, 0.0, 3.4, 0.5));
    // Just outside the cone by angle, but the target's body reaches into it.
    let (x, z) = (2.0 * 1.0f32.sin(), 2.0 * 1.0f32.cos());
    assert!(!in_arc(0.0, 0.0, 0.0, 3.0, 0.9, x, z, 0.0));
    assert!(in_arc(0.0, 0.0, 0.0, 3.0, 0.9, x, z, 0.5));
}

#[test]
fn arc_handles_wrap_around_and_coincident_targets() {
    assert!(in_arc(0.0, 0.0, PI - 0.1, 3.0, 0.5, -0.4, -2.0, 0.0));
    assert!(in_arc(1.0, 1.0, 2.0, 3.0, 0.1, 1.0, 1.0, 0.5));
}

#[test]
fn statuses_expire_and_report_speed() {
    let mut s = Statuses::default();
    assert_eq!(s.speed_factor(), 1.0);
    s.add(StatusKind::Slow(0.5), 2.0);
    assert_eq!(s.speed_factor(), 0.5);
    s.add(StatusKind::Root, 1.0);
    assert_eq!(s.speed_factor(), 0.0);
    assert!(s.has(StatusKind::Root) && s.has(StatusKind::Slow(0.0)) && !s.has(StatusKind::Stun));
    s.tick(1.0);
    assert!(!s.has(StatusKind::Root));
    assert_eq!(s.speed_factor(), 0.5);
    s.tick(1.0);
    assert_eq!(s.speed_factor(), 1.0);
}

#[test]
fn the_same_status_is_not_stacked_and_keeps_the_longer_time() {
    let mut s = Statuses::default();
    s.add(StatusKind::Stun, 2.0);
    s.add(StatusKind::Stun, 0.5);
    s.tick(1.0);
    assert!(s.has(StatusKind::Stun));
    s.add(StatusKind::Stun, 3.0);
    s.tick(2.5);
    assert!(s.has(StatusKind::Stun));
    s.remove(StatusKind::Stun);
    assert!(!s.has(StatusKind::Stun));
}

#[test]
fn regeneration_heals_only_for_its_duration() {
    let mut s = Statuses::default();
    s.add(StatusKind::Regen(10.0), 1.0);
    let healed = s.tick(0.4) + s.tick(0.4) + s.tick(0.4) + s.tick(0.4);
    assert!((healed - 10.0).abs() < 1e-4, "healed {healed}");
    s.add(StatusKind::Enrage, 5.0);
    s.clear();
    assert!(!s.has(StatusKind::Enrage));
}

#[test]
fn every_kit_is_usable() {
    for class in ClassId::ALL {
        let kit = kit(class);
        assert!(kit.max_hp >= 80.0 && kit.max_hp <= 200.0);
        assert_eq!(kit.attack.cost, 0.0, "{class:?} basic attack must be free");
        let mut names = vec![kit.attack.name];
        for skill in kit.skills.iter().chain([&kit.attack, &DODGE]) {
            assert!(!skill.name.is_empty());
            assert!(skill.cost <= MAX_RESOURCE);
            assert!(skill.lock >= skill.windup, "{} would fire after its lock ends", skill.name);
            assert!(skill.cooldown >= skill.lock, "{} cooldown shorter than its lock", skill.name);
            assert!((0.0..=1.0).contains(&skill.lock_move));
        }
        for skill in &kit.skills {
            assert!(skill.cost > 0.0, "{} must cost something", skill.name);
            names.push(skill.name);
        }
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 4, "{class:?} has duplicate skill names");
    }
    assert!(matches!(DODGE.effect, Effect::Dash { invulnerable: true, .. }));
}

/// Every move in the game: each class's attack, skills and the dodge, and every monster's attacks.
fn every_move() -> Vec<&'static SkillDef> {
    let mut moves: Vec<&'static SkillDef> = vec![&DODGE];
    for class in ClassId::ALL {
        let k = kit(class);
        moves.push(&k.attack);
        moves.extend(k.skills.iter());
    }
    for m in &MONSTERS {
        moves.push(&m.attack);
        moves.extend(m.special.as_ref().map(|s| &s.skill));
    }
    moves
}

#[test]
fn arcs_novas_and_dashes_have_an_area_and_nothing_else_does() {
    for def in every_move() {
        let expected = match def.effect {
            Effect::Arc { range, half_angle, .. } => Some(Area::Arc { range, half_angle }),
            Effect::Nova { radius, .. } => Some(Area::Circle { radius }),
            Effect::Dash { distance, .. } => Some(Area::Line { length: distance, width: DASH_AREA_WIDTH }),
            _ => None,
        };
        assert_eq!(area(&def.effect), expected, "{}", def.name);
    }
}

#[test]
fn exactly_the_listed_moves_are_heavy() {
    let heavy: Vec<&str> = every_move().into_iter().filter(|d| d.heavy).map(|d| d.name).collect();
    let mut expected = vec![
        "Shield Bash",
        "Whirlwind",
        "Leap Chop",
        "Spin",
        "Dash Stab",
        "Power Shot",
        "Bomb",
        "Fireball",
        "Frost Nova",
        "Smash",
        "Cleave",
        "Dark Slash",
    ];
    // Every monster special is heavy too.
    expected.extend(MONSTERS.iter().filter_map(|m| m.special.as_ref()).map(|s| s.skill.name));
    let mut heavy = heavy;
    heavy.sort_unstable();
    expected.sort_unstable();
    assert_eq!(heavy, expected);
}

/// The poise one press can take from a target: each hit's, times the projectiles it fires.
fn press_poise(def: &SkillDef) -> f32 {
    match def.effect {
        Effect::Shots { count, .. } => def.poise * f32::from(count),
        _ => def.poise,
    }
}

/// Whether an effect can hurt anyone, at once or where it lands.
fn hurts(effect: &Effect) -> bool {
    match *effect {
        Effect::Arc { .. } | Effect::Nova { .. } | Effect::Shots { .. } | Effect::Deploy { .. } => true,
        Effect::Dash { then, .. } => then.is_some_and(hurts),
        Effect::Teleport { .. } | Effect::SelfStatus { .. } => false,
    }
}

#[test]
fn heavy_moves_batter_hard_and_push_and_no_other_move_pushes() {
    for def in every_move() {
        if def.heavy {
            assert!((60.0..=100.0).contains(&press_poise(def)), "{} poise {}", def.name, press_poise(def));
            assert!((1.5..=4.0).contains(&def.knockback), "{} knockback {}", def.name, def.knockback);
        } else {
            assert_eq!(def.knockback, 0.0, "{} pushes but is not heavy", def.name);
        }
        assert_eq!(def.poise > 0.0, hurts(&def.effect), "{}: poise only for moves that hurt", def.name);
    }
}

#[test]
fn basic_attacks_take_twenty_to_thirty_poise_a_press() {
    let class_attacks = ClassId::ALL.iter().map(|&c| &kit(c).attack);
    let monster_attacks = MONSTERS.iter().map(|m| &m.attack).filter(|a| !a.heavy);
    for def in class_attacks.chain(monster_attacks) {
        assert!((20.0..=30.0).contains(&press_poise(def)), "{} poise {}", def.name, press_poise(def));
    }
}

#[test]
fn poise_meters_follow_the_spec() {
    for class in ClassId::ALL {
        let expected = if class == ClassId::Knight { 140.0 } else { 100.0 };
        assert_eq!(kit(class).poise, expected, "{class:?}");
    }
    for m in &MONSTERS {
        assert!(m.poise > 0.0, "{}", m.name);
        if matches!(m.kind, MonsterKind::SkeletonGolem | MonsterKind::BlackKnight | MonsterKind::Necromancer) {
            assert!((300.0..=500.0).contains(&m.poise), "{} poise {}", m.name, m.poise);
        }
        let expected = if m.limit.is_some() { LONG_STAGGER_SECONDS } else { STAGGER_SECONDS };
        assert_eq!(stagger_seconds(m), expected, "{}", m.name);
        assert_eq!(pushed(m), m.loot != LootTier::Boss, "{}", m.name);
    }
}

#[test]
fn poise_breaks_at_zero_and_is_full_again() {
    let mut p = Poise::new(100.0, STAGGER_SECONDS);
    for _ in 0..3 {
        assert!(!p.take(25.0));
    }
    assert_eq!(p.left, 25.0);
    assert!(p.take(25.0), "the fourth 25 empties it");
    assert_eq!(p.left, 100.0);
}

#[test]
fn poise_refills_after_two_quiet_seconds() {
    let mut p = Poise::new(100.0, STAGGER_SECONDS);
    p.take(60.0);
    for _ in 0..39 {
        p.tick(0.05);
    }
    assert_eq!(p.left, 40.0, "1.95 s is not long enough");
    p.tick(0.05);
    assert_eq!(p.left, 100.0);
}

#[test]
fn a_broken_poise_takes_nothing_until_two_seconds_after_the_stagger() {
    let mut p = Poise::new(100.0, STAGGER_SECONDS);
    assert!(p.take(100.0));
    let ticks = ((STAGGER_SECONDS + STAGGER_IMMUNITY_SECONDS) / 0.05).round() as u32;
    for _ in 0..ticks - 1 {
        p.tick(0.05);
        assert!(!p.take(100.0));
    }
    assert_eq!(p.left, 100.0, "nothing was taken while it held");
    p.tick(0.05);
    assert!(p.take(100.0));
}

#[test]
fn a_hit_without_poise_does_not_hold_off_the_refill() {
    let mut p = Poise::new(100.0, STAGGER_SECONDS);
    p.take(50.0);
    for _ in 0..30 {
        p.tick(0.05);
        p.take(0.0);
    }
    for _ in 0..10 {
        p.tick(0.05);
    }
    assert_eq!(p.left, 100.0);
}

#[test]
fn worn_poise_counts_as_just_hit() {
    let mut p = Poise::new(100.0, STAGGER_SECONDS);
    for _ in 0..60 {
        p.tick(0.05);
    }
    p.wear_to(1.0);
    p.tick(0.05);
    assert_eq!(p.left, 1.0, "a long quiet spell before does not refill it at once");
    p.reset();
    assert_eq!(p.left, 100.0);
}

#[test]
fn a_stagger_slows_to_a_crawl() {
    let mut s = Statuses::default();
    s.add(StatusKind::Stagger, 0.6);
    assert_eq!(s.speed_factor(), STAGGER_SPEED);
    s.add(StatusKind::Slow(0.5), 1.0);
    assert_eq!(s.speed_factor(), STAGGER_SPEED, "the stronger slow wins");
}

#[test]
fn a_charge_meets_the_first_body_ahead_of_it() {
    // A body 4 m ahead along +Z: two radii of 0.5 touch 1 m short of it.
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 5.0, 0.5, PI, &[(0.0, 4.0, 0.5)]), Some(3.0));
    // The nearer of two.
    let two = [(0.0, 4.0, 0.5), (0.2, 2.5, 0.5)];
    let s = first_contact(0.0, 0.0, 0.0, 1.0, 5.0, 0.5, PI, &two).unwrap();
    assert!((s - (2.5 - (1.0f32 - 0.04).sqrt())).abs() < 1e-5, "{s}");
    // Already touching, ahead: it stops at once.
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 5.0, 0.5, PI, &[(0.0, 0.8, 0.5)]), Some(0.0));
}

#[test]
fn a_charge_passes_bodies_beside_behind_and_beyond_it() {
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 5.0, 0.5, PI, &[(1.2, 3.0, 0.5)]), None, "beside");
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 5.0, 0.5, PI, &[(0.0, -0.8, 0.5)]), None, "behind, even touching");
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 1.25, 0.5, PI, &[(0.0, 4.0, 0.5)]), None, "beyond this step");
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 5.0, 0.5, PI, &[]), None);
}

#[test]
fn a_charge_stops_only_for_a_body_its_blow_can_reach() {
    // Overlapping at 84° off the heading: a bash of half-angle 0.87 cannot reach it, so the charge goes on.
    let (a, d) = (84f32.to_radians(), 0.95);
    let flank = [(d * a.sin(), d * a.cos(), 0.5)];
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 1.25, 0.5, 0.87, &flank), None);
    // The same body 30° off is within reach: it stops the charge at once.
    let (a, d) = (30f32.to_radians(), 0.95);
    let ahead = [(d * a.sin(), d * a.cos(), 0.5)];
    assert_eq!(first_contact(0.0, 0.0, 0.0, 1.0, 1.25, 0.5, 0.87, &ahead), Some(0.0));
}
