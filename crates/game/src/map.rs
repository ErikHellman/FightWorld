use fightworld_protocol::{Bridge, ModelDef, Placement, WorldData, ZoneInfo};

use crate::bridges::{self, keep_off_sides, on_bridge};
use crate::clock::DAY_LENGTHS;
use crate::collision::{Circle, ColliderGrid};
use crate::creeks::{self, Creek, dist_to_creeks};
use crate::crypt::{self, CRYPT};
use crate::layout;
use crate::models::MODELS;
use crate::movement::sanitize_dir;
use crate::rng::Rng;
use crate::tavern::{self, TAVERN};
use crate::terrain::Heightmap;
use crate::zones::ZONES;

pub const WORLD_RADIUS: f32 = 250.0;
pub const FOREST_DEPTH: f32 = 30.0;
/// Within this distance of a creek centreline a player is wading.
pub const WADE_HALF_WIDTH: f32 = 3.5;
pub const WADE_SPEED_FACTOR: f32 = 0.55;
/// Half the width of the water surface the client draws.
pub const WATER_HALF_WIDTH: f32 = 4.2;
/// Height of the water surface above the creek bed.
pub const WATER_ABOVE_BED: f32 = 0.95;
pub const PLAYER_RADIUS: f32 = 0.5;
/// Creeks keep this far from the edge of every zone.
const CREEK_ZONE_MARGIN: f32 = 12.0;

/// The static world: land, water and everything standing on it.
pub struct WorldMap {
    pub radius: f32,
    pub terrain: Heightmap,
    pub creeks: Vec<Creek>,
    pub bridges: Vec<Bridge>,
    pub placements: Vec<Placement>,
    colliders: ColliderGrid,
}

impl WorldMap {
    /// The full game world. The same seed always gives the same world.
    pub fn generate(seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let avoid: Vec<_> = ZONES.iter().map(|z| (z.x, z.z, z.radius + CREEK_ZONE_MARGIN)).collect();
        let creeks = creeks::generate(&mut rng, WORLD_RADIUS + FOREST_DEPTH + 5.0, &avoid);
        let noise_seed = (seed ^ (seed >> 32)) as u32;
        let terrain = Heightmap::generate(noise_seed, WORLD_RADIUS + FOREST_DEPTH + 10.0, &ZONES, &creeks);
        let bridges = bridges::place(&creeks, &terrain, WORLD_RADIUS);
        let (placements, colliders) = layout::generate(&mut rng, WORLD_RADIUS, FOREST_DEPTH, &creeks, &bridges);
        Self { radius: WORLD_RADIUS, terrain, creeks, bridges, placements, colliders }
    }

    /// Flat, bare ground. For tests.
    pub fn empty(radius: f32) -> Self {
        let (placements, colliders) = layout::rooms();
        Self {
            radius,
            terrain: Heightmap::flat(radius + FOREST_DEPTH + 10.0),
            creeks: Vec::new(),
            bridges: Vec::new(),
            placements,
            colliders,
        }
    }

    /// Whether a circle of radius `r` at (x, z) touches something solid.
    pub fn blocked(&self, x: f32, z: f32, r: f32) -> bool {
        self.colliders.overlaps(x, z, r)
    }

    /// Whether a body at (x, z) is wading: in the water and not on a bridge over it.
    pub fn in_creek(&self, x: f32, z: f32) -> bool {
        dist_to_creeks(&self.creeks, x, z) < WADE_HALF_WIDTH && !on_bridge(&self.bridges, x, z)
    }

    /// One movement step for a player. Mirrored by `stepPosition` in client/src/game/prediction.ts (and `keepInside`
    /// in client/src/world/tavern.ts, `keepInCrypt` in client/src/world/crypt.ts).
    pub fn step(&self, x: f32, z: f32, dir_x: f32, dir_z: f32, speed: f32, dt: f32) -> (f32, f32) {
        self.step_with(x, z, dir_x, dir_z, speed, dt, PLAYER_RADIUS)
    }

    /// One movement step for a body of radius `radius`.
    #[allow(clippy::too_many_arguments)]
    pub fn step_with(&self, x: f32, z: f32, dir_x: f32, dir_z: f32, speed: f32, dt: f32, radius: f32) -> (f32, f32) {
        let (dx, dz) = sanitize_dir(dir_x, dir_z);
        let speed = if self.in_creek(x, z) { speed * WADE_SPEED_FACTOR } else { speed };
        let (nx, nz) = self.colliders.resolve(x + dx * speed * dt, z + dz * speed * dt, radius);
        let (nx, nz) = keep_off_sides(&self.bridges, x, z, nx, nz, radius);
        // A room's walls hold whoever is in it; the world circle holds everyone else.
        if tavern::in_room(x, z) {
            return tavern::keep_inside(nx, nz, radius);
        }
        if let Some(slot) = crypt::room_of(x, z) {
            return crypt::keep_inside(slot, nx, nz, radius);
        }
        let distance = nx.hypot(nz);
        if distance > self.radius { (nx / distance * self.radius, nz / distance * self.radius) } else { (nx, nz) }
    }

    pub fn to_world_data(&self) -> WorldData {
        let (min_height, max_height, heights) = self.terrain.quantize();
        WorldData {
            radius: self.radius,
            grid_size: self.terrain.size as u32,
            cell: self.terrain.cell,
            origin: self.terrain.origin,
            min_height,
            max_height,
            heights,
            creeks: self.creeks.iter().map(|creek| creek.iter().map(|&(x, z)| [x, z]).collect()).collect(),
            wade_half_width: WADE_HALF_WIDTH,
            wade_speed_factor: WADE_SPEED_FACTOR,
            water_half_width: WATER_HALF_WIDTH,
            water_above_bed: WATER_ABOVE_BED,
            player_radius: PLAYER_RADIUS,
            models: MODELS.iter().map(|m| ModelDef { name: m.name.to_string(), fade: m.fade }).collect(),
            placements: self.placements.clone(),
            tavern: TAVERN,
            crypt: CRYPT,
            bridges: self.bridges.clone(),
            day: DAY_LENGTHS,
            zones: ZONES.iter().map(|z| ZoneInfo { kind: z.kind, x: z.x, z: z.z, radius: z.radius }).collect(),
        }
    }

    /// Puts a solid rock of radius `r` at (x, z), after everything already standing. For tests and tools.
    pub fn add_rock(&mut self, x: f32, z: f32, r: f32) {
        self.placements.push(Placement { model: 0, x, z, rot: 0.0, scale: 1.0, collider: r });
        self.colliders.insert(Circle { x, z, r });
    }
}
