use std::f32::consts::{FRAC_PI_2, PI};

use fightworld_game::combat::defs::{DASH_AREA_WIDTH, DODGE, Effect, MAX_RESOURCE, SkillDef, area, kit};
use fightworld_game::combat::geometry::in_arc;
use fightworld_game::combat::status::{StatusKind, Statuses};
use fightworld_game::monsters::defs::MONSTERS;
use fightworld_protocol::{Area, ClassId};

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
