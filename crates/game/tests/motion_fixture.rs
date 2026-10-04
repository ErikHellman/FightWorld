//! The shared motion fixture: how the server moves a player through rolls, leaps, a charge, blinks, locks
//! and a buffered press, tick by tick. client/src/game/motion.test.ts replays it through the
//! client's predictor and must land within 0.01 m. Regenerate with UPDATE_FIXTURES=1 after an
//! intended rule change.

use fightworld_game::map::{PLAYER_RADIUS, WorldMap};
use fightworld_game::movement::{PLAYER_SPEED, TICK_DT};
use fightworld_game::world::{MoveInput, World};
use fightworld_protocol::{Action, Appearance, ClassId, Event, SkillRef};
use serde_json::{Value, json};

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../client/src/game/__fixtures__/motion.json");
const RADIUS: f32 = 60.0;
const ROCK: (f32, f32, f32) = (0.0, 8.0, 1.5);

const N: (f32, f32) = (0.0, 1.0);
const E: (f32, f32) = (1.0, 0.0);
const S: (f32, f32) = (0.0, -1.0);
const STILL: (f32, f32) = (0.0, 0.0);

#[derive(Clone, Copy)]
struct Step {
    mv: (f32, f32),
    aim: (f32, f32),
    action: Action,
}

struct Scenario {
    name: &'static str,
    class: ClassId,
    x: f32,
    z: f32,
    steps: Vec<Step>,
}

fn walk(n: usize, mv: (f32, f32), aim: (f32, f32)) -> Vec<Step> {
    vec![Step { mv, aim, action: Action::None }; n]
}

fn press(mv: (f32, f32), aim: (f32, f32), action: Action) -> Vec<Step> {
    vec![Step { mv, aim, action }]
}

fn scenario(name: &'static str, class: ClassId, x: f32, z: f32, parts: Vec<Vec<Step>>) -> Scenario {
    Scenario { name, class, x, z, steps: parts.concat() }
}

/// Every press here is one the server starts, at once or from its buffer: the client only
/// predicts presses it expects to start, so refusals have no place in this fixture.
fn scenarios() -> Vec<Scenario> {
    use ClassId::{Barbarian, Knight, Mage, Ranger, Rogue};
    let (attack, leap_or_stab, blink, dodge) = (Action::Attack, Action::Skill1, Action::Skill3, Action::Dodge);
    vec![
        scenario("dodge sideways", Rogue, -20.0, -20.0, vec![walk(3, N, N), press(E, N, dodge), walk(12, E, N)]),
        scenario("dodge where the player faces", Knight, -20.0, 0.0, vec![press(STILL, N, dodge), walk(10, STILL, N)]),
        scenario("dodge into a rock", Rogue, 0.0, 3.0, vec![press(N, N, dodge), walk(10, STILL, N)]),
        scenario("dodge at the world's edge", Ranger, 57.0, 0.0, vec![press(E, E, dodge), walk(10, E, E)]),
        scenario("leap chop", Barbarian, 20.0, -20.0, vec![press(STILL, N, leap_or_stab), walk(16, N, N)]),
        scenario("dash stab", Rogue, 20.0, 0.0, vec![press(STILL, E, leap_or_stab), walk(14, N, E)]),
        scenario("shield bash charge", Knight, -30.0, -30.0, vec![press(STILL, N, Action::Skill1), walk(14, N, N)]),
        scenario("blink in the open", Mage, -20.0, 20.0, vec![press(STILL, E, blink), walk(6, E, E)]),
        scenario("blink into a rock", Mage, 0.0, 0.0, vec![press(STILL, N, blink), walk(6, STILL, N)]),
        scenario("walk slowed by a swing", Knight, -30.0, 10.0, vec![press(E, E, attack), walk(14, E, E)]),
        scenario(
            "dodge pressed during a swing",
            Knight,
            30.0,
            30.0,
            vec![press(STILL, N, attack), walk(4, STILL, N), press(S, N, dodge), walk(14, S, N)],
        ),
    ]
}

fn map() -> WorldMap {
    let mut map = WorldMap::empty(RADIUS);
    map.add_rock(ROCK.0, ROCK.1, ROCK.2);
    map
}

/// Plays a scenario on a fresh world: the rows of the fixture, and how many presses started.
fn play(s: &Scenario) -> (Value, usize) {
    let mut w = World::new(map());
    let id = w.add_player("P", Appearance { class: s.class, color_scheme: 0, show_headgear: true, show_back: true });
    w.set_level(id, 6);
    w.place(id, s.x, s.z, 0.0);
    w.end_protection(id);
    w.drain_events();
    let mut rows = Vec::new();
    let mut starts = 0;
    for (i, step) in s.steps.iter().enumerate() {
        w.queue_input(
            id,
            MoveInput {
                seq: i as u32 + 1,
                move_x: step.mv.0,
                move_z: step.mv.1,
                aim_x: step.aim.0,
                aim_z: step.aim.1,
                action: step.action,
            },
        );
        w.tick();
        let started: Vec<u8> = w
            .drain_events()
            .into_iter()
            .filter_map(|e| match e {
                Event::Action { id: who, skill: SkillRef::Class { slot, .. }, .. } if who == id => Some(slot),
                _ => None,
            })
            .collect();
        starts += started.len();
        let me = w.states().into_iter().find(|e| e.id == id).unwrap();
        rows.push(json!({
            "move": [step.mv.0, step.mv.1],
            "aim": [step.aim.0, step.aim.1],
            "action": step.action,
            "x": me.x,
            "z": me.z,
            "started": started,
        }));
    }
    let scenario = json!({ "name": s.name, "class": s.class, "x": s.x, "z": s.z, "facing": 0.0, "steps": rows });
    (scenario, starts)
}

fn fixture() -> String {
    let colliders: Vec<[f32; 3]> =
        map().placements.iter().filter(|p| p.collider > 0.0).map(|p| [p.x, p.z, p.collider]).collect();
    let kits: serde_json::Map<String, Value> = ClassId::ALL
        .iter()
        .map(|&class| (class.name().to_string(), serde_json::to_value(World::kit_info(class)).unwrap()))
        .collect();
    let scenarios: Vec<Value> = scenarios().iter().map(|s| play(s).0).collect();
    let json = json!({
        "dt": TICK_DT,
        "speed": PLAYER_SPEED,
        "radius": RADIUS,
        "player_radius": PLAYER_RADIUS,
        "colliders": colliders,
        "kits": kits,
        "scenarios": scenarios,
    });
    serde_json::to_string_pretty(&json).unwrap() + "\n"
}

#[test]
fn every_scripted_press_starts() {
    for s in scenarios() {
        let presses = s.steps.iter().filter(|step| step.action != Action::None).count();
        assert_eq!(play(&s).1, presses, "{}: a press was refused or lost", s.name);
    }
}

#[test]
fn the_rock_and_the_edge_stop_what_they_should() {
    let end = |name: &str| {
        let s = scenarios().into_iter().find(|s| s.name == name).unwrap();
        let (value, _) = play(&s);
        let last = value["steps"].as_array().unwrap().last().unwrap().clone();
        (last["x"].as_f64().unwrap() as f32, last["z"].as_f64().unwrap() as f32)
    };
    let stop = ROCK.1 - ROCK.2 - PLAYER_RADIUS;
    assert!((end("dodge into a rock").1 - stop).abs() < 0.05, "the roll goes through the rock");
    assert!((end("blink into a rock").1 - stop).abs() < 0.05, "the blink goes through the rock");
    assert!((end("dodge at the world's edge").0 - RADIUS).abs() < 0.05, "the roll leaves the world");
}

#[test]
fn motion_fixture_is_current() {
    let json = fixture();
    if std::env::var("UPDATE_FIXTURES").is_ok() {
        std::fs::create_dir_all(std::path::Path::new(FIXTURE).parent().unwrap()).unwrap();
        std::fs::write(FIXTURE, &json).unwrap();
    }
    let committed = std::fs::read_to_string(FIXTURE).expect("run with UPDATE_FIXTURES=1");
    assert!(committed == json, "client/src/game/__fixtures__/motion.json is stale: run with UPDATE_FIXTURES=1");
}
