use std::f32::consts::TAU;

use fightworld_protocol::MonsterKind;

use super::defs::{Habitat, MONSTERS};
use crate::rng::Rng;
use crate::zones::{GRAVEYARD, VILLAGE, ZONES};

pub const MIN_POPULATION: usize = 40;
pub const MAX_POPULATION: usize = 60;
/// Each player online beyond the first adds this many monsters, up to the maximum.
const PER_PLAYER: usize = 2;
/// Seconds between spawns while the world is below its population.
pub const SPAWN_INTERVAL: f32 = 1.0;
pub const NIGHT_SPAWN_INTERVAL: f32 = 0.6;
/// No monster appears closer than this to a living player: as far as the client draws (`VIEW_RADIUS`),
/// so they never pop into view.
pub const SPAWN_CLEARANCE: f32 = 80.0;
/// The wilds, and the ground roaming bosses cover, start this far from the village centre.
pub const WILDS_INNER: f32 = 70.0;
/// Depth of the forest-edge band inside the playable radius.
pub const FOREST_EDGE_DEPTH: f32 = 40.0;
/// Spawns keep this far inside the playable radius ...
const BORDER_MARGIN: f32 = 6.0;
/// ... and, outside the graveyard, this far from every zone.
const ZONE_MARGIN: f32 = 6.0;
/// The graveyard habitat reaches this far beyond the graveyard zone.
const GRAVEYARD_SPREAD: f32 = 10.0;

/// How many living monsters the world wants. Nobody online, nobody to fight: none.
pub fn population_target(players: usize, night: bool) -> usize {
    if players == 0 {
        return 0;
    }
    let base = (MIN_POPULATION + PER_PLAYER * (players - 1)).min(MAX_POPULATION);
    if night { base + base / 10 } else { base }
}

pub fn spawn_interval(night: bool) -> f32 {
    if night { NIGHT_SPAWN_INTERVAL } else { SPAWN_INTERVAL }
}

/// The next kind to spawn, by weight among those allowed now: night-only kinds only at night, kinds
/// with a limit only below it (`present` counts those in the world, corpses included), and none
/// whose respawn delay is running (`waiting`).
pub fn choose_kind(
    rng: &mut Rng,
    night: bool,
    present: impl Fn(MonsterKind) -> u32,
    waiting: impl Fn(MonsterKind) -> bool,
) -> Option<MonsterKind> {
    let allowed: Vec<(MonsterKind, u32)> = MONSTERS
        .iter()
        .filter(|d| night || !d.night_only)
        .filter(|d| d.limit.is_none_or(|limit| present(d.kind) < limit))
        .filter(|d| !waiting(d.kind))
        .map(|d| (d.kind, d.weight))
        .collect();
    let total: u32 = allowed.iter().map(|(_, weight)| weight).sum();
    if total == 0 {
        return None;
    }
    let mut roll = (rng.next_u64() % u64::from(total)) as u32;
    for (kind, weight) in allowed {
        if roll < weight {
            return Some(kind);
        }
        roll -= weight;
    }
    None
}

/// Centre, inner radius and outer radius of the ring a habitat covers.
fn area(habitat: Habitat, world_radius: f32) -> (f32, f32, f32, f32) {
    let village = &ZONES[VILLAGE];
    let edge = world_radius - BORDER_MARGIN;
    match habitat {
        Habitat::Graveyard => {
            let graveyard = &ZONES[GRAVEYARD];
            (graveyard.x, graveyard.z, 0.0, graveyard.radius + GRAVEYARD_SPREAD)
        }
        Habitat::Wilds => (village.x, village.z, WILDS_INNER, world_radius - FOREST_EDGE_DEPTH),
        Habitat::ForestEdge => (village.x, village.z, world_radius - FOREST_EDGE_DEPTH, edge),
        Habitat::Anywhere => (village.x, village.z, WILDS_INNER, edge),
    }
}

/// A random spot in a habitat's ring, evenly spread over its area. It may still lie in a zone the
/// habitat avoids; `in_habitat` says.
pub fn habitat_point(rng: &mut Rng, habitat: Habitat, world_radius: f32) -> (f32, f32) {
    let (cx, cz, inner, outer) = area(habitat, world_radius);
    let angle = rng.range(0.0, TAU);
    let distance = (inner * inner + rng.unit() * (outer * outer - inner * inner)).sqrt();
    (cx + angle.cos() * distance, cz + angle.sin() * distance)
}

pub fn in_habitat(habitat: Habitat, x: f32, z: f32, world_radius: f32) -> bool {
    let (cx, cz, inner, outer) = area(habitat, world_radius);
    let distance = (x - cx).hypot(z - cz);
    if !(inner..=outer).contains(&distance) {
        return false;
    }
    // Outside the graveyard, monsters keep out of every zone: nobody's yard is a spawn point.
    habitat == Habitat::Graveyard
        || ZONES.iter().all(|zone| (x - zone.x).hypot(z - zone.z) >= zone.radius + ZONE_MARGIN)
}
