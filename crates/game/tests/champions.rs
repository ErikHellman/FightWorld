use fightworld_game::map::WorldMap;
use fightworld_game::monsters::defs::{level_at, monster};
use fightworld_game::world::{CHAMPION_LEVELS, World};
use fightworld_protocol::{Appearance, ClassId, EntityId, Event, MonsterKind};

fn world() -> (World, EntityId) {
    let mut w = World::new(WorldMap::empty(250.0));
    w.set_spawning(true);
    let id =
        w.add_player("P", Appearance { class: ClassId::Knight, color_scheme: 0, show_headgear: true, show_back: true });
    (w, id)
}

/// Ticks until a champion arrives, for at most `secs`; returns the announcement.
fn await_champion(w: &mut World, secs: f32) -> Option<(EntityId, MonsterKind, f32, f32)> {
    for _ in 0..(secs * 20.0) as u32 {
        w.tick();
        for event in w.drain_events() {
            if let Event::Champion { id, kind, x, z } = event {
                return Some((id, kind, x, z));
            }
        }
    }
    None
}

#[test]
fn a_champion_comes_when_its_time_is_up_and_is_announced() {
    let (mut w, _) = world();
    w.set_champion_timer(1.0);
    let (id, kind, x, z) = await_champion(&mut w, 5.0).expect("a champion arrived");
    let info = w.info(id).unwrap();
    assert_eq!(info.name, format!("Champion {}", monster(kind).name));
    assert!(info.level >= level_at(monster(kind), x, z, false) + CHAMPION_LEVELS - 1, "a few levels up");
    assert_eq!(w.champion(), Some(Event::Champion { id, kind, x, z }), "joiners hear of it too");
}

#[test]
fn only_one_champion_is_abroad_at_a_time() {
    let (mut w, _) = world();
    w.set_champion_timer(0.1);
    assert!(await_champion(&mut w, 5.0).is_some());
    w.set_champion_timer(0.1);
    assert!(await_champion(&mut w, 5.0).is_none(), "the next one waits for the first to fall");
}

#[test]
fn nobody_online_brings_no_champion() {
    let mut w = World::new(WorldMap::empty(250.0));
    w.set_spawning(true);
    w.set_champion_timer(0.1);
    assert!(await_champion(&mut w, 2.0).is_none());
}
