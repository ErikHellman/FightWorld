use fightworld_game::map::WorldMap;
use fightworld_game::talents::VIGOR_HEALTH;
use fightworld_game::tavern::TAVERN;
use fightworld_game::world::{Order, Progress, World};
use fightworld_protocol::{Appearance, ClassId, EntityId, Talent};

fn join(w: &mut World, level: u32) -> EntityId {
    let look = Appearance { class: ClassId::Knight, color_scheme: 0, show_headgear: true, show_back: true };
    w.join("Ada", look, Progress { level, ..Progress::new(ClassId::Knight) })
}

fn max_hp(w: &World, id: EntityId) -> u16 {
    w.info(id).unwrap().max_hp
}

fn talents(w: &World, id: EntityId) -> Vec<Option<Talent>> {
    w.inventory(id).unwrap().talents
}

#[test]
fn a_talent_is_chosen_once_its_tier_opens() {
    let mut w = World::new(WorldMap::empty(200.0));
    let id = join(&mut w, 12);
    let before = max_hp(&w, id);
    w.order(id, Order::ChooseTalent(1, Talent::Vigor));
    assert_eq!(talents(&w, id), vec![None, None], "the level 20 tier is still closed");
    w.order(id, Order::ChooseTalent(0, Talent::Vigor));
    assert_eq!(talents(&w, id), vec![Some(Talent::Vigor), None]);
    let expected = (f32::from(before) * (1.0 + VIGOR_HEALTH)).round();
    assert!((f32::from(max_hp(&w, id)) - expected).abs() <= 1.0, "Vigor raised max health");
    assert_eq!(w.progress(id).unwrap().talents, [Some(Talent::Vigor), None], "and it is saved");
}

#[test]
fn a_choice_is_changed_only_in_the_tavern() {
    let mut w = World::new(WorldMap::empty(200.0));
    let id = join(&mut w, 20);
    w.order(id, Order::ChooseTalent(0, Talent::Might));
    w.order(id, Order::ChooseTalent(0, Talent::Focus));
    assert_eq!(talents(&w, id), vec![Some(Talent::Might), None]);
    w.place(id, TAVERN.x, TAVERN.z, 0.0);
    w.order(id, Order::ChooseTalent(0, Talent::Focus));
    assert_eq!(talents(&w, id), vec![Some(Talent::Focus), None]);
}
