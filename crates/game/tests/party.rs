use fightworld_game::map::WorldMap;
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{Action, Appearance, ClassId, EntityId, MonsterKind};

fn world() -> World {
    World::new(WorldMap::empty(200.0))
}

fn join(w: &mut World, x: f32, z: f32) -> EntityId {
    let id =
        w.add_player("P", Appearance { class: ClassId::Knight, color_scheme: 0, show_headgear: true, show_back: true });
    w.set_level(id, 6);
    w.place(id, x, z, 0.0);
    w.end_protection(id);
    id
}

fn hp(w: &World, id: EntityId) -> u16 {
    w.states().into_iter().find(|s| s.id == id).unwrap().hp
}

fn xp(w: &World, id: EntityId) -> u32 {
    w.progress(id).unwrap().xp
}

#[test]
fn party_members_cannot_hurt_each_other() {
    let mut w = world();
    let a = join(&mut w, 0.0, 0.0);
    let b = join(&mut w, 0.0, 2.0);
    w.set_party(a, Some(1));
    w.set_party(b, Some(1));
    let full = hp(&w, b);
    for _ in 0..20 {
        w.queue_input(
            a,
            MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action: Action::Attack },
        );
        w.tick();
    }
    assert_eq!(hp(&w, b), full);
    w.set_party(b, None);
    for _ in 0..20 {
        w.queue_input(
            a,
            MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action: Action::Attack },
        );
        w.tick();
    }
    assert!(hp(&w, b) < full, "out of the party, the swing lands");
}

#[test]
fn a_kill_shares_its_xp_with_members_close_by_and_no_more() {
    let mut solo = world();
    let alone = join(&mut solo, 0.0, 0.0);
    let prey = solo.add_monster(MonsterKind::SkeletonMinion, 0.0, 2.0, 6);
    solo.hit(alone, prey, 9999.0);
    let earned = xp(&solo, alone);
    assert!(earned > 1);

    let mut w = world();
    let hitter = join(&mut w, 0.0, 0.0);
    let near = join(&mut w, 10.0, 0.0);
    let far = join(&mut w, 150.0, 0.0);
    for id in [hitter, near, far] {
        w.set_party(id, Some(7));
    }
    let prey = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 2.0, 6);
    w.hit(hitter, prey, 9999.0);
    assert_eq!(xp(&w, hitter) + xp(&w, near), earned, "the party earns what one player alone would");
    assert!(xp(&w, near) >= earned / 2 && xp(&w, hitter) >= xp(&w, near));
    assert_eq!(xp(&w, far), 0, "too far away to share");
}
