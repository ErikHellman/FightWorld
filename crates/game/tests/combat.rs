use std::f32::consts::{FRAC_PI_2, PI};

use fightworld_game::combat::defs::{Effect, MAX_RESOURCE, kit};
use fightworld_game::map::WorldMap;
use fightworld_game::world::{MoveInput, RESPAWN_SECONDS, SPAWN_PROTECTION_SECONDS, World};
use fightworld_protocol::{
    Action, Appearance, ClassId, DeployableKind, EntityId, EntityState, Event, FLAG_BLOCKING, FLAG_DEAD,
    FLAG_PROTECTED, FLAG_REGEN, FLAG_ROOTED, FLAG_SLOWED, FLAG_STEALTH, FLAG_STUNNED, SkillRef,
};

fn world() -> World {
    World::new(WorldMap::empty(200.0))
}

/// A player of `class` at (x, z) facing `facing` (0 is +Z), with spawn protection already over.
fn join(w: &mut World, class: ClassId, x: f32, z: f32, facing: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.set_level(id, 6);
    w.place(id, x, z, facing);
    w.end_protection(id);
    id
}

/// An input that keeps the current facing (zero aim) and does not move.
fn input(action: Action) -> MoveInput {
    MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action }
}

fn act(w: &mut World, id: EntityId, action: Action) {
    w.queue_input(id, input(action));
    w.tick();
}

fn run(w: &mut World, secs: f32) {
    for _ in 0..(secs * 20.0).round() as u32 {
        w.tick();
    }
}

fn state(w: &World, id: EntityId) -> EntityState {
    w.states().into_iter().find(|s| s.id == id).unwrap()
}

fn hp(w: &World, id: EntityId) -> u16 {
    state(w, id).hp
}

fn has(w: &World, id: EntityId, flag: u16) -> bool {
    state(w, id).flags & flag != 0
}

fn max_hp(class: ClassId) -> u16 {
    kit(class).max_hp as u16
}

/// What one hit of `effect` deals at level 1: an arc's or a nova's damage, a shot's, or a dash's landing blow.
fn damage_of(effect: &Effect) -> u16 {
    let damage = match *effect {
        Effect::Arc { damage, .. } | Effect::Nova { damage, .. } => damage,
        Effect::Shots { shot, .. } => shot.damage,
        Effect::Dash { then: Some(landing), .. } => return damage_of(landing),
        _ => panic!("{effect:?} deals no damage"),
    };
    damage.round() as u16
}

#[test]
fn melee_hits_what_is_in_front_after_the_windup() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let front = join(&mut w, ClassId::Knight, 0.0, 2.0, 0.0);
    let behind = join(&mut w, ClassId::Knight, 0.0, -2.0, 0.0);
    let slash = damage_of(&kit(ClassId::Knight).attack.effect);
    act(&mut w, knight, Action::Attack);
    assert_eq!(hp(&w, front), max_hp(ClassId::Knight), "the swing lands only after its wind-up");
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::Action { id, .. } if *id == knight)));
    run(&mut w, 0.3);
    assert_eq!(hp(&w, front), max_hp(ClassId::Knight) - slash);
    assert_eq!(hp(&w, behind), max_hp(ClassId::Knight));
    assert_eq!(hp(&w, knight), max_hp(ClassId::Knight));
    let events = w.drain_events();
    assert!(events.contains(&Event::Damage {
        target: front,
        attacker: Some(knight),
        source: Some(SkillRef::Class { class: ClassId::Knight, slot: 0 }),
        flags: 0,
        amount: slash,
        x: 0.0,
        z: 2.0
    }));
}

#[test]
fn cooldowns_gate_actions() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 2.0, 0.0);
    // Mashing attack for one second lands exactly two swings (cooldown 0.7 s).
    for _ in 0..20 {
        act(&mut w, knight, Action::Attack);
    }
    run(&mut w, 0.3);
    assert_eq!(hp(&w, target), max_hp(ClassId::Knight) - 28);
    let me = w.self_state(knight).unwrap();
    assert!(me.cooldowns[0] > 0.0 && me.cooldowns[1] == 0.0);
}

#[test]
fn skills_cost_resource_and_basic_attacks_do_not() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    act(&mut w, knight, Action::Attack);
    assert!((w.self_state(knight).unwrap().resource - MAX_RESOURCE).abs() < 1e-3);
    run(&mut w, 1.0);
    act(&mut w, knight, Action::Skill2);
    let after = w.self_state(knight).unwrap();
    assert!((after.resource - (MAX_RESOURCE - 35.0)).abs() < 1.0, "resource {}", after.resource);
    assert!(after.cooldowns[2] > 8.0);
}

#[test]
fn actions_are_refused_while_stunned_dead_or_unaffordable() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, PI);

    // Shield Bash stuns the mage.
    act(&mut w, knight, Action::Skill1);
    run(&mut w, 0.25);
    assert!(has(&w, mage, FLAG_STUNNED));
    w.drain_events();
    let before = w.self_state(mage).unwrap();
    w.queue_input(mage, MoveInput { seq: 1, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::Attack });
    w.tick();
    let after = w.self_state(mage).unwrap();
    assert_eq!(after.speed_factor, 0.0);
    assert_eq!(state(&w, mage).x, 0.0, "stunned players do not move");
    assert_eq!(state(&w, mage).facing, PI, "stunned players do not turn");
    assert_eq!(after.cooldowns, before.cooldowns.map(|c| (c - 0.05f32).max(0.0)));
    assert!(!w.drain_events().iter().any(|e| matches!(e, Event::Action { id, .. } if *id == mage)));

    // Drain the knight's resource: 100 - 25 already spent; Whirlwind 35 leaves 40ish, Block 20, then nothing for Whirlwind.
    run(&mut w, 0.6);
    act(&mut w, knight, Action::Skill2);
    run(&mut w, 0.8);
    act(&mut w, knight, Action::Skill3);
    run(&mut w, 0.3);
    let poor = w.self_state(knight).unwrap();
    assert!(poor.resource < 40.0);
}

#[test]
fn an_unaffordable_action_changes_nothing() {
    let mut w = world();
    let engineer = join(&mut w, ClassId::Engineer, 0.0, 0.0, 0.0);
    // Turret 40, Bomb 30 and Field Repair 35 cost more than a full bar, less what regenerates meanwhile.
    for action in [Action::Skill1, Action::Skill2, Action::Skill3] {
        act(&mut w, engineer, action);
        run(&mut w, 0.6);
    }
    let before = w.self_state(engineer).unwrap();
    assert!(before.resource < 20.0, "resource {}", before.resource);
    assert_eq!(before.cooldowns[4], 0.0, "the dodge itself is ready");
    w.drain_events();
    act(&mut w, engineer, Action::Dodge);
    assert!(!w.drain_events().iter().any(|e| matches!(e, Event::Action { .. })));
    let after = w.self_state(engineer).unwrap();
    assert!(after.resource >= before.resource);
    assert_eq!(after.cooldowns[4], 0.0);
    assert_eq!(after.speed_factor, 1.0);
}

#[test]
fn a_stun_interrupts_a_windup_and_a_dash() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 2.0, PI);
    // The barbarian starts a chop (0.35 s wind-up); the bash (0.2 s) lands first.
    act(&mut w, barbarian, Action::Attack);
    act(&mut w, knight, Action::Skill1);
    run(&mut w, 0.6);
    assert_eq!(hp(&w, knight), max_hp(ClassId::Knight), "the interrupted chop must not land");
    assert_eq!(hp(&w, barbarian), max_hp(ClassId::Barbarian) - 11);

    // A leap in progress stops where it is stunned and does not strike.
    let leaper = join(&mut w, ClassId::Barbarian, 50.0, -6.0, 0.0);
    let guard = join(&mut w, ClassId::Knight, 50.0, 2.0, PI);
    act(&mut w, leaper, Action::Skill1);
    // Timed so the charge meets the leaper in the air (its fifth of six steps) and the bash lands first.
    run(&mut w, 0.05);
    act(&mut w, guard, Action::Skill1);
    run(&mut w, 1.0);
    assert_eq!(hp(&w, guard), max_hp(ClassId::Knight));
    assert!(has(&w, leaper, FLAG_STUNNED));
    assert!(state(&w, leaper).z < 0.5, "the leap carried on to {}", state(&w, leaper).z);
}

#[test]
fn rooted_players_are_not_charged_for_movement_skills() {
    let mut w = world();
    let druid = join(&mut w, ClassId::Druid, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 5.0, PI);
    act(&mut w, druid, Action::Skill2);
    run(&mut w, 1.0);
    assert_eq!(w.self_state(mage).unwrap().speed_factor, 0.0);
    let before = w.self_state(mage).unwrap();
    w.drain_events();
    for action in [Action::Dodge, Action::Skill3] {
        act(&mut w, mage, action);
    }
    assert!(!w.drain_events().iter().any(|e| matches!(e, Event::Action { id, .. } if *id == mage)));
    let after = w.self_state(mage).unwrap();
    assert!(after.resource >= before.resource);
    assert_eq!((after.cooldowns[3], after.cooldowns[4]), (0.0, 0.0));
    assert_eq!(state(&w, mage).z, 5.0);
}

#[test]
fn a_skill_pressed_during_an_attack_fires_when_the_attack_is_over() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 2.0, 0.0);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.2);
    // Mid-swing: the press is remembered, not lost.
    act(&mut w, knight, Action::Skill2);
    assert!((w.self_state(knight).unwrap().resource - MAX_RESOURCE).abs() < 1e-3, "nothing is charged yet");
    run(&mut w, 0.8);
    assert_eq!(
        hp(&w, target),
        max_hp(ClassId::Knight)
            - damage_of(&kit(ClassId::Knight).attack.effect)
            - damage_of(&kit(ClassId::Knight).skills[1].effect)
    );
    let me = w.self_state(knight).unwrap();
    assert!(me.cooldowns[2] > 7.0);
    assert!(me.resource < MAX_RESOURCE - 25.0 && me.resource > MAX_RESOURCE - 36.0, "charged exactly once");

    // A press is only remembered briefly: one made long before the lock ends is dropped.
    let slow = join(&mut w, ClassId::Ranger, 80.0, 0.0, 0.0);
    act(&mut w, slow, Action::Skill1);
    act(&mut w, slow, Action::Skill2);
    run(&mut w, 2.0);
    assert_eq!(w.self_state(slow).unwrap().cooldowns[2], 0.0, "0.8 s of lock outlasts the 0.3 s memory");
}

#[test]
fn inputs_sent_while_dead_are_acknowledged_but_not_applied() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, 0.0);
    for _ in 0..5 {
        act(&mut w, barbarian, Action::Attack);
        run(&mut w, 0.95);
    }
    assert!(has(&w, mage, FLAG_DEAD));
    for seq in 40..43 {
        w.queue_input(mage, MoveInput { seq, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::None });
    }
    w.tick();
    // Acknowledging them lets the client forget them instead of replaying them after respawn.
    assert_eq!(w.last_input_seq(mage), Some(42));
    assert_eq!(state(&w, mage).x, 0.0);
}

#[test]
fn a_kill_by_someone_who_left_has_no_killer() {
    let mut w = world();
    let engineer = join(&mut w, ClassId::Engineer, 0.0, 0.0, 0.0);
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 8.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 10.0, 0.0);
    for _ in 0..4 {
        act(&mut w, barbarian, Action::Attack);
        run(&mut w, 0.95);
    }
    assert_eq!(hp(&w, mage), 90 - 72);
    act(&mut w, engineer, Action::Skill2);
    run(&mut w, 0.35);
    w.drain_events();
    w.remove_player(engineer);
    run(&mut w, 2.0);
    assert!(has(&w, mage, FLAG_DEAD));
    assert!(w.drain_events().contains(&Event::Died { id: mage, killer: None }));
}

#[test]
fn skills_unlock_at_levels_one_three_and_six() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    w.set_level(knight, 1);
    act(&mut w, knight, Action::Skill2);
    act(&mut w, knight, Action::Skill3);
    assert!(w.drain_events().is_empty());
    assert!((w.self_state(knight).unwrap().resource - MAX_RESOURCE).abs() < 1e-3);
    act(&mut w, knight, Action::Skill1);
    assert_eq!(w.drain_events().len(), 1);
    run(&mut w, 1.0);
    w.set_level(knight, 3);
    act(&mut w, knight, Action::Skill3);
    assert!(w.drain_events().is_empty());
    act(&mut w, knight, Action::Skill2);
    assert!(!w.drain_events().is_empty());
}

#[test]
fn arrows_fly_hit_the_first_target_and_stop() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    let near = join(&mut w, ClassId::Knight, 0.0, 10.0, 0.0);
    let far = join(&mut w, ClassId::Knight, 0.0, 14.0, 0.0);
    let aside = join(&mut w, ClassId::Knight, 5.0, 10.0, 0.0);
    act(&mut w, ranger, Action::Attack);
    run(&mut w, 1.0);
    assert_eq!(hp(&w, near), max_hp(ClassId::Knight) - damage_of(&kit(ClassId::Ranger).attack.effect));
    assert_eq!(hp(&w, far), max_hp(ClassId::Knight));
    assert_eq!(hp(&w, aside), max_hp(ClassId::Knight));
    let events = w.drain_events();
    let shot_id = events.iter().find_map(|e| match e {
        Event::Shot { id, dir_x, dir_z, .. } => {
            assert!(dir_x.abs() < 1e-5 && (*dir_z - 1.0).abs() < 1e-5);
            Some(*id)
        }
        _ => None,
    });
    let shot_id = shot_id.expect("a Shot event");
    assert!(events.iter().any(|e| matches!(e, Event::ShotEnded { id, burst, .. } if *id == shot_id && *burst == 0.0)));
}

#[test]
fn a_shot_that_hits_nothing_ends_at_its_range() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, FRAC_PI_2);
    act(&mut w, ranger, Action::Attack);
    run(&mut w, 2.0);
    let ended = w.drain_events().into_iter().find_map(|e| match e {
        Event::ShotEnded { x, z, .. } => Some((x, z)),
        _ => None,
    });
    let (x, z) = ended.expect("the arrow must end");
    assert!((x - 28.8).abs() < 0.1 && z.abs() < 1e-3, "ended at {x}, {z}");
}

#[test]
fn power_shot_pierces() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    let near = join(&mut w, ClassId::Knight, 0.0, 10.0, 0.0);
    let far = join(&mut w, ClassId::Knight, 0.0, 14.0, 0.0);
    act(&mut w, ranger, Action::Skill1);
    run(&mut w, 1.5);
    assert_eq!(hp(&w, near), max_hp(ClassId::Knight) - 32);
    assert_eq!(hp(&w, far), max_hp(ClassId::Knight) - 32);
}

#[test]
fn fireball_explodes_on_everyone_nearby_but_not_its_caster() {
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    let hit = join(&mut w, ClassId::Knight, 0.0, 3.0, 0.0);
    let beside = join(&mut w, ClassId::Knight, 2.0, 3.0, 0.0);
    let clear = join(&mut w, ClassId::Knight, 9.0, 3.0, 0.0);
    act(&mut w, mage, Action::Skill1);
    run(&mut w, 1.0);
    assert_eq!(hp(&w, hit), max_hp(ClassId::Knight) - 28);
    assert_eq!(hp(&w, beside), max_hp(ClassId::Knight) - 28);
    assert_eq!(hp(&w, clear), max_hp(ClassId::Knight));
    assert_eq!(hp(&w, mage), 90, "the blast is within reach of its caster but must not hurt them");
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::ShotEnded { burst, .. } if *burst == 3.0)));
}

#[test]
fn block_reduces_and_enrage_increases_damage() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 2.0, PI);
    act(&mut w, knight, Action::Skill3);
    assert!(has(&w, knight, FLAG_BLOCKING));
    act(&mut w, barbarian, Action::Attack);
    run(&mut w, 0.5);
    // 18 damage, 30% gets through: 5.4 rounds to 5.
    assert_eq!(hp(&w, knight), max_hp(ClassId::Knight) - 5);
    run(&mut w, 3.0);
    assert!(!has(&w, knight, FLAG_BLOCKING));
    act(&mut w, barbarian, Action::Skill3);
    run(&mut w, 0.4);
    act(&mut w, barbarian, Action::Attack);
    run(&mut w, 0.5);
    // 18 * 1.4 = 25.2 rounds to 25.
    assert_eq!(hp(&w, knight), max_hp(ClassId::Knight) - 5 - 25);
}

#[test]
fn dodge_moves_the_player_and_avoids_damage() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let rogue = join(&mut w, ClassId::Rogue, 0.0, 2.0, PI);
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.1);
    // The rogue rolls sideways just before the swing lands.
    w.queue_input(rogue, MoveInput { seq: 1, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::Dodge });
    w.tick();
    assert!(has(&w, rogue, FLAG_PROTECTED));
    assert_eq!(w.self_state(rogue).unwrap().speed_factor, 1.0, "the roll is the client's to predict, not a slow");
    run(&mut w, 0.5);
    assert_eq!(hp(&w, rogue), max_hp(ClassId::Rogue));
    let s = state(&w, rogue);
    // One walking step from the input that started the roll, then the 5-unit roll.
    assert!((s.x - 5.35).abs() < 0.05 && (s.z - 2.0).abs() < 1e-3, "rolled to {}, {}", s.x, s.z);
    assert!(!has(&w, rogue, FLAG_PROTECTED));
}

#[test]
fn dodge_without_a_direction_goes_where_the_player_faces() {
    let mut w = world();
    let rogue = join(&mut w, ClassId::Rogue, 0.0, 0.0, FRAC_PI_2);
    act(&mut w, rogue, Action::Dodge);
    run(&mut w, 0.5);
    let s = state(&w, rogue);
    assert!((s.x - 5.0).abs() < 0.3 && s.z.abs() < 1e-3);
}

#[test]
fn blink_teleports_and_dash_stab_strikes_where_it_lands() {
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 50.0, 0.0, 0.0);
    act(&mut w, mage, Action::Skill3);
    assert!((state(&w, mage).z - 9.0).abs() < 1e-3);

    let rogue = join(&mut w, ClassId::Rogue, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 8.0, 0.0);
    act(&mut w, rogue, Action::Skill1);
    run(&mut w, 0.4);
    assert!((state(&w, rogue).z - 6.0).abs() < 0.3);
    assert_eq!(hp(&w, target), max_hp(ClassId::Knight) - 30);
}

#[test]
fn leap_chop_lands_with_an_area_hit() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 1.5, 8.0, 0.0);
    act(&mut w, barbarian, Action::Skill1);
    run(&mut w, 0.6);
    assert!((state(&w, barbarian).z - 7.0).abs() < 0.3);
    assert_eq!(hp(&w, target), max_hp(ClassId::Knight) - 26);
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::Burst { radius, .. } if *radius == 3.0)));
}

#[test]
fn frost_nova_slows_and_roots_hold_in_place() {
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    let knight = join(&mut w, ClassId::Knight, 0.0, 3.0, 0.0);
    act(&mut w, mage, Action::Skill2);
    run(&mut w, 0.3);
    assert_eq!(hp(&w, knight), max_hp(ClassId::Knight) - 12);
    assert!(has(&w, knight, FLAG_SLOWED));
    assert!(!has(&w, knight, FLAG_ROOTED));
    assert_eq!(w.self_state(knight).unwrap().speed_factor, 0.5);
    let before = state(&w, knight).x;
    w.queue_input(knight, MoveInput { seq: 1, move_x: 1.0, move_z: 0.0, aim_x: 0.0, aim_z: 0.0, action: Action::None });
    w.tick();
    assert!((state(&w, knight).x - before - 7.0 * 0.05 * 0.5).abs() < 1e-4);

    let druid = join(&mut w, ClassId::Druid, 30.0, 0.0, 0.0);
    let victim = join(&mut w, ClassId::Knight, 30.0, 5.0, PI);
    act(&mut w, druid, Action::Skill2);
    run(&mut w, 1.0);
    assert_eq!(hp(&w, victim), max_hp(ClassId::Knight) - 6);
    assert_eq!(w.self_state(victim).unwrap().speed_factor, 0.0);
    assert!(has(&w, victim, FLAG_ROOTED));
    assert!(!has(&w, victim, FLAG_SLOWED));
    // Rooted players can still fight back.
    w.drain_events();
    act(&mut w, victim, Action::Attack);
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::Action { id, .. } if *id == victim)));
}

#[test]
fn stealth_hides_from_others_until_the_rogue_attacks() {
    let mut w = world();
    let rogue = join(&mut w, ClassId::Rogue, 0.0, 0.0, 0.0);
    let watcher = join(&mut w, ClassId::Knight, 0.0, 20.0, 0.0);
    act(&mut w, rogue, Action::Skill2);
    assert!(w.states_for(watcher).iter().all(|s| s.id != rogue));
    let own = w.states_for(rogue).into_iter().find(|s| s.id == rogue).unwrap();
    assert!(own.flags & FLAG_STEALTH != 0);
    run(&mut w, 0.3);
    act(&mut w, rogue, Action::Attack);
    assert!(w.states_for(watcher).iter().any(|s| s.id == rogue));
}

#[test]
fn healing_restores_health_but_never_above_the_maximum() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let druid = join(&mut w, ClassId::Druid, 0.0, 2.0, PI);
    for _ in 0..5 {
        act(&mut w, knight, Action::Attack);
        run(&mut w, 0.75);
    }
    assert_eq!(hp(&w, druid), 100 - 70);
    // Healing Bloom restores 45 over 5 seconds.
    act(&mut w, druid, Action::Skill3);
    assert!(has(&w, druid, FLAG_REGEN));
    run(&mut w, 2.0);
    let healing = hp(&w, druid);
    assert!(healing > 44 && healing < 52, "hp {healing}");
    run(&mut w, 4.0);
    assert!(!has(&w, druid, FLAG_REGEN));
    assert_eq!(hp(&w, druid), 30 + 45);
    // A second bloom, once the cooldown allows, would reach 120 and stops at the maximum.
    run(&mut w, 10.0);
    act(&mut w, druid, Action::Skill3);
    run(&mut w, 6.0);
    assert_eq!(hp(&w, druid), 100);
}

#[test]
fn health_stays_within_bounds() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, 0.0);
    for _ in 0..8 {
        act(&mut w, barbarian, Action::Attack);
        run(&mut w, 0.95);
        assert!(hp(&w, mage) <= max_hp(ClassId::Mage));
    }
    assert_eq!(hp(&w, mage), 0);
    let damage: u32 = w
        .drain_events()
        .iter()
        .map(|e| match e {
            Event::Damage { target, amount, .. } if *target == mage => u32::from(*amount),
            _ => 0,
        })
        .sum();
    assert_eq!(damage, 90, "the dead take no further damage");
}

#[test]
fn death_and_respawn() {
    let mut w = world();
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 2.0, 0.0);
    for _ in 0..5 {
        act(&mut w, barbarian, Action::Attack);
        run(&mut w, 0.95);
    }
    assert!(has(&w, mage, FLAG_DEAD));
    assert!(w.drain_events().contains(&Event::Died { id: mage, killer: Some(barbarian) }));
    assert_eq!(w.self_state(mage).unwrap().speed_factor, 0.0);

    // The dead neither move nor act.
    let corpse = state(&w, mage);
    w.queue_input(mage, MoveInput { seq: 9, move_x: 1.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0, action: Action::Attack });
    w.tick();
    assert_eq!((state(&w, mage).x, state(&w, mage).z), (corpse.x, corpse.z));
    assert!(w.drain_events().is_empty());

    run(&mut w, RESPAWN_SECONDS);
    assert!(!has(&w, mage, FLAG_DEAD));
    assert!(w.drain_events().contains(&Event::Respawned { id: mage }));
    assert_eq!(hp(&w, mage), 90);
    assert!(has(&w, mage, FLAG_PROTECTED));
    let me = w.self_state(mage).unwrap();
    assert!((me.resource - MAX_RESOURCE).abs() < 1e-3 && me.cooldowns == [0.0; 5]);
    let s = state(&w, mage);
    assert!(s.x.hypot(s.z) > 25.0, "respawned next to the killer at {}, {}", s.x, s.z);
}

#[test]
fn spawn_protection_blocks_damage_until_the_player_attacks() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let fresh =
        w.add_player("New", Appearance { class: ClassId::Mage, color_scheme: 0, show_headgear: true, show_back: true });
    w.place(fresh, 0.0, 2.0, PI);
    assert!(has(&w, fresh, FLAG_PROTECTED));
    act(&mut w, knight, Action::Attack);
    run(&mut w, 0.4);
    assert_eq!(hp(&w, fresh), 90);
    // Protection ends by itself…
    run(&mut w, SPAWN_PROTECTION_SECONDS);
    assert!(!has(&w, fresh, FLAG_PROTECTED));

    // …or as soon as the protected player attacks.
    let eager = w.add_player(
        "Eager",
        Appearance { class: ClassId::Mage, color_scheme: 0, show_headgear: true, show_back: true },
    );
    w.place(eager, 40.0, 0.0, 0.0);
    act(&mut w, eager, Action::Attack);
    assert!(!has(&w, eager, FLAG_PROTECTED));
    // Dodging does not give it up.
    let careful = w.add_player(
        "Careful",
        Appearance { class: ClassId::Mage, color_scheme: 0, show_headgear: true, show_back: true },
    );
    w.place(careful, 80.0, 0.0, 0.0);
    act(&mut w, careful, Action::Dodge);
    run(&mut w, 0.5);
    assert!(has(&w, careful, FLAG_PROTECTED));
}

#[test]
fn simultaneous_kills_both_count() {
    let mut w = world();
    let a = join(&mut w, ClassId::Barbarian, 0.0, 0.0, 0.0);
    let b = join(&mut w, ClassId::Barbarian, 0.0, 2.0, PI);
    // Trade blows in lockstep until both fall on the same tick.
    for _ in 0..max_hp(ClassId::Barbarian).div_ceil(18) {
        w.queue_input(a, input(Action::Attack));
        w.queue_input(b, input(Action::Attack));
        w.tick();
        run(&mut w, 0.9);
    }
    assert!(has(&w, a, FLAG_DEAD) && has(&w, b, FLAG_DEAD));
    let events = w.drain_events();
    assert!(events.contains(&Event::Died { id: a, killer: Some(b) }));
    assert!(events.contains(&Event::Died { id: b, killer: Some(a) }));
}

#[test]
fn traps_root_enemies_and_turrets_shoot_them() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, 0.0);
    act(&mut w, ranger, Action::Skill3);
    run(&mut w, 0.3);
    let trap = w.drain_events().into_iter().find_map(|e| match e {
        Event::Deployed { id, kind: DeployableKind::Trap, x, z } => Some((id, x, z)),
        _ => None,
    });
    let (trap_id, tx, tz) = trap.expect("a trap");
    assert!((tz - 1.5).abs() < 1e-3 && tx.abs() < 1e-3);
    assert_eq!(w.deployed().len(), 1);
    // The owner can stand on it; an enemy cannot.
    w.place(ranger, tx, tz, 0.0);
    run(&mut w, 0.2);
    assert_eq!(w.deployed().len(), 1);
    let victim = join(&mut w, ClassId::Knight, tx, tz + 1.0, 0.0);
    w.tick();
    assert_eq!(hp(&w, victim), max_hp(ClassId::Knight) - 8);
    assert_eq!(w.self_state(victim).unwrap().speed_factor, 0.0);
    assert!(w.drain_events().contains(&Event::Undeployed { id: trap_id }));
    assert!(w.deployed().is_empty());

    let engineer = join(&mut w, ClassId::Engineer, 60.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 60.0, 10.0, 0.0);
    act(&mut w, engineer, Action::Skill1);
    run(&mut w, 3.0);
    let hits = (max_hp(ClassId::Knight) - hp(&w, target)) / 7;
    assert!((2..=3).contains(&hits), "turret hit {hits} times in 3 seconds");
    assert_eq!(hp(&w, engineer), 110);
    run(&mut w, 12.0);
    assert!(w.deployed().is_empty(), "turrets expire");
}

#[test]
fn leaving_removes_deployables_and_keeps_shots_harmless() {
    let mut w = world();
    let engineer = join(&mut w, ClassId::Engineer, 0.0, 0.0, 0.0);
    let target = join(&mut w, ClassId::Knight, 0.0, 10.0, 0.0);
    act(&mut w, engineer, Action::Skill1);
    // Wait out the turret's action lock before throwing the bomb.
    run(&mut w, 0.6);
    act(&mut w, engineer, Action::Skill2);
    run(&mut w, 0.35);
    assert_eq!(w.deployed().len(), 1);
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::Shot { .. })), "the bomb is in the air");
    assert!(w.remove_player(engineer));
    assert!(w.deployed().is_empty());
    assert!(w.drain_events().iter().any(|e| matches!(e, Event::Undeployed { .. })));
    // The bomb already in the air still lands; nothing panics and nobody gets credit.
    run(&mut w, 2.0);
    assert!(hp(&w, target) < max_hp(ClassId::Knight));
}

#[test]
fn non_finite_aim_uses_the_last_facing() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 0.0, 0.0, FRAC_PI_2);
    w.queue_input(
        ranger,
        MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: f32::NAN, aim_z: f32::INFINITY, action: Action::Attack },
    );
    w.tick();
    run(&mut w, 0.4);
    let shot = w.drain_events().into_iter().find_map(|e| match e {
        Event::Shot { x, z, dir_x, dir_z, .. } => Some((x, z, dir_x, dir_z)),
        _ => None,
    });
    let (x, z, dx, dz) = shot.expect("the shot still fires");
    assert!(x.is_finite() && z.is_finite());
    assert!((dx - 1.0).abs() < 1e-5 && dz.abs() < 1e-5);
}

#[test]
fn kit_info_lists_attack_three_skills_and_dodge() {
    let info = World::kit_info(ClassId::Mage);
    let names: Vec<&str> = info.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Arcane Bolt", "Fireball", "Frost Nova", "Blink", "Dodge"]);
    assert_eq!(info[1].cost, 30.0);
    assert_eq!(info[1].cooldown, 5.28);
    let mut w = world();
    let mage = join(&mut w, ClassId::Mage, 0.0, 0.0, 0.0);
    assert_eq!(w.info(mage).unwrap().max_hp, 90);
}

#[test]
fn shield_bash_charges_and_stops_at_the_first_foe_in_its_way() {
    let mut w = world();
    // In the open it runs its full 5 m.
    let lone = join(&mut w, ClassId::Knight, 50.0, 0.0, 0.0);
    act(&mut w, lone, Action::Skill1);
    run(&mut w, 0.6);
    assert!((state(&w, lone).z - 5.0).abs() < 0.05, "charged to {}", state(&w, lone).z);

    // A foe 4 m ahead stops it a body's width short, and takes the bash.
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let mage = join(&mut w, ClassId::Mage, 0.0, 4.0, PI);
    act(&mut w, knight, Action::Skill1);
    run(&mut w, 0.4);
    assert!((state(&w, knight).z - 3.0).abs() < 0.05, "stopped at {}", state(&w, knight).z);
    assert!(has(&w, mage, FLAG_STUNNED));
    assert_eq!(hp(&w, mage), 90 - 11);
}

#[test]
fn shield_bash_hits_a_foe_already_at_arms_length() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let barbarian = join(&mut w, ClassId::Barbarian, 0.0, 1.5, PI);
    act(&mut w, knight, Action::Skill1);
    run(&mut w, 0.4);
    assert!(state(&w, knight).z < 0.6, "ran on to {}", state(&w, knight).z);
    assert!(has(&w, barbarian, FLAG_STUNNED));
    assert_eq!(hp(&w, barbarian), max_hp(ClassId::Barbarian) - 11);
}

#[test]
fn shield_bash_passes_those_beside_its_path() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    let aside = join(&mut w, ClassId::Mage, 2.0, 2.5, 0.0);
    act(&mut w, knight, Action::Skill1);
    run(&mut w, 0.6);
    assert!((state(&w, knight).z - 5.0).abs() < 0.05, "stopped at {}", state(&w, knight).z);
    assert_eq!(hp(&w, aside), 90, "the arc at the end of the charge is past them");
}

#[test]
fn shield_bash_is_not_spent_on_a_foe_at_its_flank() {
    let mut w = world();
    let knight = join(&mut w, ClassId::Knight, 0.0, 0.0, 0.0);
    // Touching the knight 84° off its facing: out of the bash's reach, so the charge runs on.
    let (a, d) = (84f32.to_radians(), 0.95);
    join(&mut w, ClassId::Mage, d * a.sin(), d * a.cos(), 0.0);
    act(&mut w, knight, Action::Skill1);
    run(&mut w, 0.6);
    assert!((state(&w, knight).z - 5.0).abs() < 0.05, "stopped at {}", state(&w, knight).z);
}
