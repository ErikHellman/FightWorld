use std::collections::{BTreeMap, VecDeque};

use fightworld_protocol::{ClassId, EntityId, EntityInfo, EntityState};

use crate::movement::{PLAYER_SPEED, TICK_DT, step_position};

pub const MAX_QUEUED_INPUTS: usize = 10;
pub const MAX_INPUTS_PER_TICK: usize = 3;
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

pub fn sanitize_name(raw: &str) -> String {
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).collect();
    let name: String = cleaned.trim().chars().take(MAX_NAME_CHARS).collect();
    if name.is_empty() { "Adventurer".to_string() } else { name }
}

struct Player {
    name: String,
    class: ClassId,
    x: f32,
    z: f32,
    facing: f32,
    moving: bool,
    last_input_seq: u32,
    inputs: VecDeque<MoveInput>,
}

pub struct World {
    half_size: f32,
    next_id: EntityId,
    tick: u32,
    players: BTreeMap<EntityId, Player>,
}

impl World {
    pub fn new(half_size: f32) -> Self {
        Self { half_size, next_id: 1, tick: 0, players: BTreeMap::new() }
    }

    pub fn half_size(&self) -> f32 {
        self.half_size
    }

    pub fn tick_count(&self) -> u32 {
        self.tick
    }

    pub fn add_player(&mut self, name: &str, class: ClassId) -> EntityId {
        let id = self.next_id;
        self.next_id += 1;
        // Spread spawns on a small ring so new players do not stack.
        let angle = id as f32 * 2.4;
        self.players.insert(
            id,
            Player {
                name: sanitize_name(name),
                class,
                x: angle.cos() * SPAWN_RADIUS,
                z: angle.sin() * SPAWN_RADIUS,
                facing: 0.0,
                moving: false,
                last_input_seq: 0,
                inputs: VecDeque::new(),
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
        let half_size = self.half_size;
        for player in self.players.values_mut() {
            for _ in 0..MAX_INPUTS_PER_TICK {
                let Some(input) = player.inputs.pop_front() else { break };
                let (x, z) =
                    step_position(player.x, player.z, input.move_x, input.move_z, PLAYER_SPEED, TICK_DT, half_size);
                player.moving = x != player.x || z != player.z;
                player.x = x;
                player.z = z;
                let aim_len = (input.aim_x * input.aim_x + input.aim_z * input.aim_z).sqrt();
                if aim_len.is_finite() && aim_len > 1e-4 {
                    player.facing = input.aim_x.atan2(input.aim_z);
                }
                player.last_input_seq = input.seq;
            }
        }
    }

    pub fn info(&self, id: EntityId) -> Option<EntityInfo> {
        self.players.get(&id).map(|p| EntityInfo { id, name: p.name.clone(), class: p.class })
    }

    pub fn infos(&self) -> Vec<EntityInfo> {
        self.players.iter().map(|(&id, p)| EntityInfo { id, name: p.name.clone(), class: p.class }).collect()
    }

    pub fn states(&self) -> Vec<EntityState> {
        self.players
            .iter()
            .map(|(&id, p)| EntityState { id, x: p.x, z: p.z, facing: p.facing, moving: p.moving })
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

    fn input(seq: u32, move_x: f32) -> MoveInput {
        MoveInput { seq, move_x, move_z: 0.0, aim_x: 1.0, aim_z: 0.0 }
    }

    fn state(world: &World, id: EntityId) -> EntityState {
        world.states().into_iter().find(|s| s.id == id).unwrap()
    }

    #[test]
    fn players_get_distinct_ids_and_spawn_points() {
        let mut world = World::new(100.0);
        let a = world.add_player("A", ClassId::Knight);
        let b = world.add_player("B", ClassId::Mage);
        assert_ne!(a, b);
        let (sa, sb) = (state(&world, a), state(&world, b));
        assert!((sa.x - sb.x).abs() + (sa.z - sb.z).abs() > 1.0);
    }

    #[test]
    fn input_moves_player_and_records_seq() {
        let mut world = World::new(100.0);
        let id = world.add_player("A", ClassId::Knight);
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
        let mut world = World::new(100.0);
        let id = world.add_player("A", ClassId::Knight);
        world.queue_input(id, MoveInput { seq: 1, move_x: 0.0, move_z: 0.0, aim_x: 1.0, aim_z: 0.0 });
        world.tick();
        let s = state(&world, id);
        assert!((s.facing - std::f32::consts::FRAC_PI_2).abs() < 1e-4);
        assert!(!s.moving);
    }

    #[test]
    fn non_finite_aim_keeps_previous_facing() {
        let mut world = World::new(100.0);
        let id = world.add_player("A", ClassId::Knight);
        world.queue_input(id, input(1, 0.0));
        world.tick();
        let before = state(&world, id).facing;
        world.queue_input(id, MoveInput { seq: 2, move_x: 0.0, move_z: 0.0, aim_x: f32::NAN, aim_z: 0.0 });
        world.tick();
        assert_eq!(state(&world, id).facing, before);
    }

    #[test]
    fn flooding_inputs_does_not_exceed_speed_cap() {
        let mut world = World::new(100.0);
        let id = world.add_player("A", ClassId::Knight);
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
    fn removed_player_disappears_and_ignores_input() {
        let mut world = World::new(100.0);
        let id = world.add_player("A", ClassId::Knight);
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
    fn info_reports_sanitised_name_and_class() {
        let mut world = World::new(100.0);
        let id = world.add_player("  Bo ", ClassId::Druid);
        assert_eq!(world.info(id), Some(EntityInfo { id, name: "Bo".into(), class: ClassId::Druid }));
        assert_eq!(world.infos().len(), 1);
    }
}
