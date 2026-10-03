use std::collections::{BTreeMap, VecDeque};

use fightworld_protocol::{Appearance, EntityId, EntityInfo, EntityState};

use crate::map::WorldMap;
use crate::movement::{PLAYER_SPEED, TICK_DT};

pub const MAX_QUEUED_INPUTS: usize = 10;
pub const MAX_INPUTS_PER_TICK: usize = 3;
/// Empty ticks tolerated before a player is shown as standing still.
pub const IDLE_TICKS_BEFORE_STOP: u32 = 3;
const MAX_NAME_CHARS: usize = 16;
const SPAWN_RADIUS: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveInput {
    pub seq: u32,
    pub move_x: f32,
    pub move_z: f32,
    pub aim_x: f32,
    pub aim_z: f32,
}

/// The visible part of a name: letters, digits, single spaces and `-`, `'`, `_`, starting and
/// ending with a letter or digit, at most 16 characters. Everything else is dropped, including
/// invisible and direction-changing characters that would let two names look alike. May be empty.
pub fn clean_name(raw: &str) -> String {
    let mut kept = String::new();
    let mut space_pending = false;
    for c in raw.chars() {
        if c.is_control() {
            continue;
        }
        if c.is_whitespace() {
            space_pending = !kept.is_empty();
        } else if c.is_alphanumeric() || matches!(c, '-' | '\'' | '_') {
            if space_pending {
                kept.push(' ');
                space_pending = false;
            }
            kept.push(c);
        }
    }
    let edge = |c: char| !c.is_alphanumeric();
    let shortened: String = kept.trim_matches(edge).chars().take(MAX_NAME_CHARS).collect();
    shortened.trim_end_matches(edge).to_string()
}

/// Two names with the same key are the same name to players.
pub fn name_key(name: &str) -> String {
    clean_name(name).to_lowercase()
}

pub fn sanitize_name(raw: &str) -> String {
    let name = clean_name(raw);
    if name.is_empty() { "Adventurer".to_string() } else { name }
}

struct Player {
    name: String,
    appearance: Appearance,
    x: f32,
    z: f32,
    facing: f32,
    moving: bool,
    last_input_seq: u32,
    inputs: VecDeque<MoveInput>,
    /// Inputs this player may still apply; earns one per tick so the average rate is one step per tick.
    input_credit: usize,
    idle_ticks: u32,
}

pub struct World {
    map: WorldMap,
    next_id: EntityId,
    tick: u32,
    players: BTreeMap<EntityId, Player>,
}

impl World {
    pub fn new(map: WorldMap) -> Self {
        Self { map, next_id: 1, tick: 0, players: BTreeMap::new() }
    }

    pub fn map(&self) -> &WorldMap {
        &self.map
    }

    pub fn tick_count(&self) -> u32 {
        self.tick
    }

    pub fn add_player(&mut self, name: &str, appearance: Appearance) -> EntityId {
        let id = self.next_id;
        self.next_id += 1;
        // Spread spawns on a small ring so new players do not stack.
        let angle = id as f32 * 2.4;
        self.players.insert(
            id,
            Player {
                name: sanitize_name(name),
                appearance,
                x: angle.cos() * SPAWN_RADIUS,
                z: angle.sin() * SPAWN_RADIUS,
                facing: 0.0,
                moving: false,
                last_input_seq: 0,
                inputs: VecDeque::new(),
                input_credit: MAX_INPUTS_PER_TICK,
                idle_ticks: 0,
            },
        );
        id
    }

    pub fn remove_player(&mut self, id: EntityId) -> bool {
        self.players.remove(&id).is_some()
    }

    pub fn queue_input(&mut self, id: EntityId, input: MoveInput) {
        if let Some(player) = self.players.get_mut(&id)
            && player.inputs.len() < MAX_QUEUED_INPUTS
        {
            player.inputs.push_back(input);
        }
    }

    pub fn tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        let map = &self.map;
        for player in self.players.values_mut() {
            player.input_credit = (player.input_credit + 1).min(MAX_INPUTS_PER_TICK);
            let mut applied = false;
            while player.input_credit > 0 {
                let Some(input) = player.inputs.pop_front() else { break };
                player.input_credit -= 1;
                applied = true;
                let (x, z) = map.step(player.x, player.z, input.move_x, input.move_z, PLAYER_SPEED, TICK_DT);
                player.moving = x != player.x || z != player.z;
                player.x = x;
                player.z = z;
                let aim_len = (input.aim_x * input.aim_x + input.aim_z * input.aim_z).sqrt();
                if aim_len.is_finite() && aim_len > 1e-4 {
                    player.facing = input.aim_x.atan2(input.aim_z);
                }
                player.last_input_seq = input.seq;
            }
            if applied {
                player.idle_ticks = 0;
            } else {
                player.idle_ticks += 1;
                if player.idle_ticks >= IDLE_TICKS_BEFORE_STOP {
                    player.moving = false;
                }
            }
        }
    }

    pub fn info(&self, id: EntityId) -> Option<EntityInfo> {
        self.players.get(&id).map(|p| EntityInfo { id, name: p.name.clone(), appearance: p.appearance, max_hp: 0 })
    }

    pub fn infos(&self) -> Vec<EntityInfo> {
        self.players
            .iter()
            .map(|(&id, p)| EntityInfo { id, name: p.name.clone(), appearance: p.appearance, max_hp: 0 })
            .collect()
    }

    pub fn states(&self) -> Vec<EntityState> {
        self.players
            .iter()
            .map(|(&id, p)| EntityState { id, x: p.x, z: p.z, facing: p.facing, moving: p.moving, hp: 0, flags: 0 })
            .collect()
    }

    pub fn last_input_seq(&self, id: EntityId) -> Option<u32> {
        self.players.get(&id).map(|p| p.last_input_seq)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movement::{PLAYER_SPEED, TICK_DT};
    use fightworld_protocol::ClassId;

    fn look(class: ClassId) -> Appearance {
        Appearance { class, color_scheme: 0, show_headgear: true, show_back: true }
    }

    fn input(seq: u32, move_x: f32) -> MoveInput {
        MoveInput { seq, move_x, move_z: 0.0, aim_x: 1.0, aim_z: 0.0 }
    }

    fn state(world: &World, id: EntityId) -> EntityState {
        world.states().into_iter().find(|s| s.id == id).unwrap()
    }

    #[test]
    fn players_get_distinct_ids_and_spawn_points() {
        let mut world = World::new(WorldMap::empty(100.0));
        let a = world.add_player("A", look(ClassId::Knight));
        let b = world.add_player("B", look(ClassId::Mage));
        assert_ne!(a, b);
        let (sa, sb) = (state(&world, a), state(&world, b));
        assert!((sa.x - sb.x).abs() + (sa.z - sb.z).abs() > 1.0);
    }

    #[test]
    fn input_moves_player_and_records_seq() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        let start = state(&world, id);
        world.queue_input(id, input(1, 1.0));
        world.tick();
        let after = state(&world, id);
        assert!((after.x - start.x - PLAYER_SPEED * TICK_DT).abs() < 1e-4);
        assert!(after.moving);
        assert_eq!(world.last_input_seq(id), Some(1));
        assert_eq!(world.tick_count(), 1);
    }

    #[test]
    fn facing_follows_aim() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        world.queue_input(id, MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0 });
        world.tick();
        let s = state(&world, id);
        assert!((s.facing - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        assert!(!s.moving);
    }

    #[test]
    fn non_finite_aim_keeps_previous_facing() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        world.queue_input(id, input(1, 0.0));
        world.tick();
        let before = state(&world, id).facing;
        world.queue_input(id, MoveInput { seq: 2, move_x: 0.0, move_z: 0.0, aim_x: f32::NAN, aim_z: 0.0 });
        world.tick();
        assert_eq!(state(&world, id).facing, before);
    }

    #[test]
    fn flooding_inputs_does_not_exceed_speed_cap() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        let start = state(&world, id);
        for seq in 1..=50 {
            world.queue_input(id, input(seq, 1.0));
        }
        world.tick();
        let after = state(&world, id);
        let max = MAX_INPUTS_PER_TICK as f32 * PLAYER_SPEED * TICK_DT;
        assert!(after.x - start.x <= max + 1e-4);
        // Only MAX_QUEUED_INPUTS were kept: 3 applied now, 7 left for later ticks.
        for _ in 0..10 {
            world.tick();
        }
        let total = state(&world, id).x - start.x;
        assert!((total - MAX_QUEUED_INPUTS as f32 * PLAYER_SPEED * TICK_DT).abs() < 1e-3);
    }

    #[test]
    fn sustained_flooding_averages_one_input_per_tick() {
        let mut world = World::new(WorldMap::empty(1000.0));
        let id = world.add_player("A", look(ClassId::Knight));
        let start = state(&world, id);
        let mut seq = 0;
        for _ in 0..100 {
            for _ in 0..5 {
                seq += 1;
                world.queue_input(id, input(seq, 1.0));
            }
            world.tick();
        }
        let moved = state(&world, id).x - start.x;
        let max = (100 + MAX_INPUTS_PER_TICK) as f32 * PLAYER_SPEED * TICK_DT;
        assert!(moved <= max + 1e-3, "moved {moved}, max {max}");
    }

    #[test]
    fn late_inputs_catch_up_after_an_empty_tick() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        for seq in 1..=3 {
            world.queue_input(id, input(seq, 1.0));
        }
        world.tick();
        world.tick(); // nothing arrived this tick
        let before = state(&world, id).x;
        world.queue_input(id, input(4, 1.0));
        world.queue_input(id, input(5, 1.0));
        world.tick();
        assert!((state(&world, id).x - before - 2.0 * PLAYER_SPEED * TICK_DT).abs() < 1e-4);
    }

    #[test]
    fn player_stops_running_when_inputs_stop_arriving() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        world.queue_input(id, input(1, 1.0));
        world.tick();
        world.tick();
        assert!(state(&world, id).moving, "one empty tick is network jitter");
        for _ in 0..IDLE_TICKS_BEFORE_STOP {
            world.tick();
        }
        assert!(!state(&world, id).moving);
    }

    #[test]
    fn removed_player_disappears_and_ignores_input() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("A", look(ClassId::Knight));
        assert!(world.remove_player(id));
        assert!(!world.remove_player(id));
        world.queue_input(id, input(1, 1.0));
        world.tick();
        assert!(world.states().is_empty());
        assert_eq!(world.last_input_seq(id), None);
    }

    #[test]
    fn names_are_sanitised() {
        assert_eq!(sanitize_name("  Ada  "), "Ada");
        assert_eq!(sanitize_name(""), "Adventurer");
        assert_eq!(sanitize_name(" \t\n "), "Adventurer");
        assert_eq!(sanitize_name("A\u{0007}d\na"), "Ada");
        assert_eq!(sanitize_name("abcdefghijklmnopqrstuvwxyz"), "abcdefghijklmnop");
        assert_eq!(sanitize_name("ÅÄÖåäö"), "ÅÄÖåäö");
    }

    #[test]
    fn names_keep_only_visible_name_characters() {
        // Zero-width and direction-override characters would make look-alike or blank names.
        assert_eq!(clean_name("Hero\u{200B}"), "Hero");
        assert_eq!(clean_name("\u{200B}\u{200D}\u{2060}"), "");
        assert_eq!(clean_name("\u{202E}Hero"), "Hero");
        assert_eq!(clean_name("So\u{00AD}ft"), "Soft");
        assert_eq!(clean_name("<b>Hi</b>"), "bHib");
        assert_eq!(clean_name("Sir   Jean-Luc  O'Neil_2"), "Sir Jean-Luc O'N");
        assert_eq!(clean_name("  - Åsa -  "), "Åsa");
        assert_eq!(clean_name("--''__"), "");
        assert_eq!(clean_name("李小龙"), "李小龙");
    }

    #[test]
    fn name_keys_ignore_case() {
        assert_eq!(name_key("ÅSA Hero"), name_key("åsa hero"));
        assert_ne!(name_key("Hero"), name_key("Hera"));
    }

    #[test]
    fn info_reports_sanitised_name_and_class() {
        let mut world = World::new(WorldMap::empty(100.0));
        let id = world.add_player("  Bo ", look(ClassId::Druid));
        assert_eq!(
            world.info(id),
            Some(EntityInfo { id, name: "Bo".into(), appearance: look(ClassId::Druid), max_hp: 0 })
        );
        assert_eq!(world.infos().len(), 1);
    }
}
