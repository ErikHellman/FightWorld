use fightworld_game::map::WorldMap;
use fightworld_game::pvp::PUBLIC;
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{Action, Appearance, ClassId, EntityId, MonsterKind};

fn world() -> World {
    let mut w = World::new(WorldMap::empty(200.0));
    w.set_pvp(PUBLIC);
    w
}

/// A player of `class` at level `level`, standing at (x, z) facing +Z, with spawn protection over.
fn join(w: &mut World, class: ClassId, level: u32, x: f32, z: f32) -> EntityId {
    let id = w.add_player("P", Appearance { class, color_scheme: 0, show_headgear: true, show_back: true });
    w.set_level(id, level);
    w.place(id, x, z, 0.0);
    w.end_protection(id);
    id
}

fn hp(w: &World, id: EntityId) -> u16 {
    w.states().into_iter().find(|s| s.id == id).unwrap().hp
}

/// Attacks straight ahead for a second.
fn swing(w: &mut World, id: EntityId) {
    for _ in 0..20 {
        w.queue_input(
            id,
            MoveInput { seq: 0, move_x: 0.0, move_z: 0.0, aim_x: 0.0, aim_z: 1.0, action: Action::Attack },
        );
        w.tick();
    }
}

#[test]
fn a_newcomer_cannot_be_hurt_by_a_player_and_cannot_hurt_one() {
    let mut w = world();
    let veteran = join(&mut w, ClassId::Knight, 6, 0.0, 0.0);
    let newcomer = join(&mut w, ClassId::Knight, 2, 0.0, 2.0);
    let full = hp(&w, newcomer);
    swing(&mut w, veteran);
    assert_eq!(hp(&w, newcomer), full, "a swing passes a newcomer by");
    w.place(newcomer, 0.0, -2.0, 0.0);
    let full = hp(&w, veteran);
    swing(&mut w, newcomer);
    assert_eq!(hp(&w, veteran), full, "and a newcomer's swing passes others by");
}

#[test]
fn a_shot_flies_through_a_sheltered_player() {
    let mut w = world();
    let ranger = join(&mut w, ClassId::Ranger, 6, 0.0, 0.0);
    let newcomer = join(&mut w, ClassId::Knight, 1, 0.0, 4.0);
    let rival = join(&mut w, ClassId::Knight, 6, 0.0, 8.0);
    let (newcomer_hp, rival_hp) = (hp(&w, newcomer), hp(&w, rival));
    swing(&mut w, ranger);
    assert_eq!(hp(&w, newcomer), newcomer_hp);
    assert!(hp(&w, rival) < rival_hp, "the arrow went on to the player behind");
}

#[test]
fn players_too_far_apart_in_level_cannot_fight() {
    let mut w = world();
    let high = join(&mut w, ClassId::Knight, 20, 0.0, 0.0);
    let low = join(&mut w, ClassId::Knight, 9, 0.0, 2.0);
    let full = hp(&w, low);
    swing(&mut w, high);
    assert_eq!(hp(&w, low), full);
    w.set_level(low, 10);
    swing(&mut w, high);
    assert!(hp(&w, low) < full, "ten levels apart is close enough");
}

#[test]
fn newcomers_still_fight_monsters() {
    let mut w = world();
    let newcomer = join(&mut w, ClassId::Knight, 1, 0.0, 0.0);
    let minion = w.add_monster(MonsterKind::SkeletonMinion, 0.0, 2.0, 1);
    let full = hp(&w, minion);
    swing(&mut w, newcomer);
    let left = w.states().into_iter().find(|s| s.id == minion).map(|s| s.hp);
    assert!(left.is_none_or(|left| left < full), "the newcomer's swing hurt the monster");
}
