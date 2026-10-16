use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI, TAU};

use fightworld_protocol::{Bridge, Placement};

use crate::bridges::crowds;
use crate::collision::{Circle, ColliderGrid};
use crate::creeks::{CREEK_POINTS, Creek, dist_to_creeks};
use crate::crypt::{CRYPT, ROOMS, room_center};
use crate::models::{MODELS, model_index};
use crate::rng::Rng;
use crate::tavern::{BUILDING_X, BUILDING_Z, TAVERN};
use crate::terrain::CREEK_OUTER;
use crate::zones::{FARM, GRAVEYARD, HOMESTEADS, TEMPLE, TOWERS, VILLAGE, ZONES};

const TREES: [&str; 6] =
    ["Tree_1_A_Color1", "Tree_2_A_Color1", "Tree_3_A_Color1", "Tree_4_A_Color1", "Tree_5_A_Color1", "Tree_7_A_Color1"];
const ROCKS: [&str; 2] = ["Rock_1_A_Color1", "Rock_3_A_Color1"];
const BUSHES: [&str; 2] = ["Bush_2_A_Color1", "Bush_4_A_Color1"];
const GRASS: [&str; 2] = ["Grass_1_A_Color1", "Grass_2_A_Color1"];
const FLAX: [&str; 2] = ["flax_flower_A", "flax_flower_B"];
const HOMES: [&str; 2] = ["building_home_A_blue", "building_home_B_blue"];

/// (model, angle in degrees, distance from the village centre)
const VILLAGE_RING: [(&str, f32, f32); 8] = [
    ("building_market_blue", 200.0, 27.0),
    ("building_blacksmith_blue", 340.0, 27.0),
    ("building_home_A_blue", 20.0, 27.0),
    ("building_home_B_blue", 62.0, 27.0),
    ("building_home_A_blue", 110.0, 27.0),
    ("building_home_B_blue", 152.0, 27.0),
    ("building_home_A_blue", 238.0, 33.0),
    ("building_home_B_blue", 303.0, 33.0),
];

/// One kind of scattered decoration.
struct Scatter<'a> {
    count: usize,
    names: &'a [&'a str],
    /// Smallest and largest size multiplier.
    sizes: (f32, f32),
    /// Free space required around each one.
    clearance: f32,
    avoid_zones: bool,
}

struct Builder<'a> {
    placements: Vec<Placement>,
    colliders: ColliderGrid,
    creeks: &'a [Creek],
    bridges: &'a [Bridge],
}

/// Rotation that turns a model's front (+Z) at (x, z) toward (tx, tz).
fn facing(x: f32, z: f32, tx: f32, tz: f32) -> f32 {
    (tx - x).atan2(tz - z)
}

impl Builder<'_> {
    fn add(&mut self, name: &str, x: f32, z: f32, rot: f32, size: f32) {
        let index = model_index(name);
        let spec = &MODELS[index as usize];
        let collider = spec.collider * size;
        self.placements.push(Placement { model: index, x, z, rot, scale: spec.scale * size, collider });
        if collider > 0.0 {
            self.colliders.insert(Circle { x, z, r: collider });
        }
    }

    /// True when a circle of radius `r` touches no obstacle and no creek bank, and crowds no bridge.
    fn free(&self, x: f32, z: f32, r: f32) -> bool {
        !self.colliders.overlaps(x, z, r)
            && dist_to_creeks(self.creeks, x, z) > CREEK_OUTER + r
            && !crowds(self.bridges, x, z, r)
    }

    fn village(&mut self) {
        let (cx, cz) = (ZONES[VILLAGE].x, ZONES[VILLAGE].z);
        self.add("building_tavern_blue", BUILDING_X, BUILDING_Z, facing(BUILDING_X, BUILDING_Z, cx, cz), 1.0);
        for (name, degrees, distance) in VILLAGE_RING {
            let angle = degrees.to_radians();
            let (x, z) = (cx + angle.cos() * distance, cz + angle.sin() * distance);
            self.add(name, x, z, facing(x, z, cx, cz), 1.0);
        }
        self.add("building_well_blue", cx, cz + 11.0, 0.0, 1.0);
        self.add("barrel", cx + 5.5, cz - 20.5, 0.4, 1.0);
        self.add("barrel", cx + 7.0, cz - 20.0, 1.9, 1.0);
        self.add("crate_A_big", cx - 5.8, cz - 20.6, 0.3, 1.0);
    }

    /// Inside the tavern: floor, walls with the door in the south one, the bar along the north
    /// side with kegs behind it, barrels in the corners, and three tables with stools.
    fn tavern_room(&mut self) {
        let (cx, cz) = (TAVERN.x, TAVERN.z);
        let (hw, hd) = (TAVERN.half_width, TAVERN.half_depth);
        for dx in [-8.0, -4.0, 0.0, 4.0, 8.0] {
            for dz in [-6.0, -2.0, 2.0, 6.0] {
                self.add("floor_wood_large", cx + dx, cz + dz, 0.0, 1.0);
            }
        }
        for dx in [-8.0, -4.0, 0.0, 4.0, 8.0] {
            let (south, north) =
                if dx == 0.0 { ("wall_doorway", "wall_inset_shelves_decoratedA") } else { ("wall", "wall") };
            self.add(south, cx + dx, cz - hd, 0.0, 1.0);
            self.add(north, cx + dx, cz + hd, PI, 1.0);
        }
        for (i, dz) in [-6.0, -2.0, 2.0, 6.0].into_iter().enumerate() {
            let name = if i == 1 || i == 2 { "wall_window_closed" } else { "wall" };
            self.add(name, cx - hw, cz + dz, FRAC_PI_2, 1.0);
            self.add(name, cx + hw, cz + dz, -FRAC_PI_2, 1.0);
        }
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            self.add("pillar", cx + sx * hw, cz + sz * hd, 0.0, 1.0);
        }
        for dx in [-5.0, -3.0, -1.0, 1.0] {
            self.add("bar_straight_A", cx + dx, cz + 4.5, PI, 1.0);
        }
        self.add("keg", cx - 7.0, cz + 6.0, PI, 1.0);
        for (dx, dz) in [(3.2, 6.0), (8.5, 6.5), (-8.5, -6.5)] {
            self.add("barrel_large", cx + dx, cz + dz, 0.0, 1.0);
        }
        for (dx, dz) in [(-5.0, -2.0), (4.0, -3.0), (6.0, 2.0)] {
            let (x, z) = (cx + dx, cz + dz);
            self.add("table_round_medium", x, z, 0.0, 1.0);
            for k in 0..4 {
                let angle = k as f32 * FRAC_PI_2 + FRAC_PI_4;
                self.add("stool_round", x + angle.cos() * 1.6, z + angle.sin() * 1.6, angle, 1.0);
            }
        }
    }

    /// One of the Crypt's rooms: a stone-walled hall with the way out in the south wall, graves
    /// along the sides and barrels in the far corners. Kept free of anything solid in the middle,
    /// where the waves stand up.
    fn crypt_room(&mut self, slot: usize) {
        let (cx, cz) = room_center(slot);
        let (hw, hd) = (CRYPT.half_width, CRYPT.half_depth);
        let rows = [-12.0, -8.0, -4.0, 0.0, 4.0, 8.0, 12.0];
        for dx in [-8.0, -4.0, 0.0, 4.0, 8.0] {
            for dz in rows {
                self.add("floor_wood_large", cx + dx, cz + dz, 0.0, 1.0);
            }
            self.add(if dx == 0.0 { "wall_doorway" } else { "wall" }, cx + dx, cz - hd, 0.0, 1.0);
            self.add("wall", cx + dx, cz + hd, PI, 1.0);
        }
        for dz in rows {
            self.add("wall", cx - hw, cz + dz, FRAC_PI_2, 1.0);
            self.add("wall", cx + hw, cz + dz, -FRAC_PI_2, 1.0);
        }
        for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            self.add("pillar", cx + sx * hw, cz + sz * hd, 0.0, 1.0);
        }
        for (i, dz) in [-5.0, 1.0].into_iter().enumerate() {
            let (left, right) = if i == 0 { ("grave_A", "grave_B") } else { ("grave_B", "grave_A") };
            self.add(left, cx - 7.0, cz + dz, FRAC_PI_2, 1.0);
            self.add(right, cx + 7.0, cz + dz, -FRAC_PI_2, 1.0);
        }
        for sx in [-1.0, 1.0] {
            self.add("barrel_large", cx + sx * 8.2, cz + hd - 1.8, 0.0, 1.0);
        }
    }

    fn crypt_rooms(&mut self) {
        for slot in 0..ROOMS {
            self.crypt_room(slot);
        }
    }

    fn farm(&mut self, rng: &mut Rng) {
        let (cx, cz) = (ZONES[FARM].x, ZONES[FARM].z);
        self.add("building_windmill_blue", cx, cz - 16.0, facing(cx, cz - 16.0, cx, cz), 1.0);
        self.add("building_home_A_blue", cx - 18.0, cz - 8.0, facing(cx - 18.0, cz - 8.0, cx, cz), 1.0);
        for i in 0..3 {
            for j in 0..2 {
                self.add("building_grain", cx - 10.0 + i as f32 * 12.5, cz + 4.0 + j as f32 * 14.0, 0.0, 1.0);
            }
        }
        self.add("scarecrow", cx - 3.7, cz + 11.0, 0.3, 1.0);
        self.add("wheelbarrow", cx + 4.0, cz - 10.0, 1.2, 1.0);
        self.add("trough", cx - 13.0, cz - 1.0, 0.0, 1.0);
        for _ in 0..6 {
            for _ in 0..20 {
                let (x, z) = (cx + rng.range(-28.0, 28.0), cz + rng.range(-24.0, 0.0));
                if self.free(x, z, 1.4) {
                    self.add("haybale", x, z, rng.range(0.0, TAU), 1.0);
                    break;
                }
            }
        }
    }

    fn temple(&mut self) {
        let (cx, cz) = (ZONES[TEMPLE].x, ZONES[TEMPLE].z);
        let (vx, vz) = (ZONES[VILLAGE].x, ZONES[VILLAGE].z);
        self.add("building_church_blue", cx, cz, facing(cx, cz, vx, vz), 1.0);
        for side in [-1.0, 1.0] {
            let (x, z) = (cx + side * 14.0, cz + 7.0);
            self.add("building_shrine_blue", x, z, facing(x, z, vx, vz), 1.0);
        }
    }

    fn graveyard(&mut self) {
        let (cx, cz) = (ZONES[GRAVEYARD].x, ZONES[GRAVEYARD].z);
        self.add("crypt", cx - 10.0, cz - 9.0, 0.0, 1.0);
        self.add("crypt", cx + 10.0, cz - 9.0, 0.0, 1.0);
        let stones = ["grave_A", "gravestone", "grave_B"];
        for i in 0..5 {
            for j in 0..3 {
                self.add(stones[(i + j) % 3], cx - 12.5 + i as f32 * 6.25, cz + 3.0 + j as f32 * 5.5, 0.0, 1.0);
            }
        }
    }

    fn homesteads(&mut self, rng: &mut Rng) {
        for (k, index) in HOMESTEADS.into_iter().enumerate() {
            let (x, z) = (ZONES[index].x, ZONES[index].z);
            self.add(HOMES[k % 2], x, z, rng.range(0.0, TAU), 1.0);
            self.add("barrel", x + 4.6, z + 1.0, rng.range(0.0, TAU), 1.0);
            self.add("crate_A_big", x + 4.4, z - 1.4, rng.range(0.0, TAU), 1.0);
            self.add("haybale", x - 5.2, z + 2.0, rng.range(0.0, TAU), 1.0);
        }
        for index in TOWERS {
            self.add("building_watchtower_blue", ZONES[index].x, ZONES[index].z, 0.0, 1.0);
        }
    }

    /// A mill beside the first creek, as near the village as a free spot allows.
    /// Left out when no spot is clear of the water, other buildings and every zone.
    fn watermill(&mut self) {
        let Some(creek) = self.creeks.first() else { return };
        let (vx, vz) = (ZONES[VILLAGE].x, ZONES[VILLAGE].z);
        let spec = &MODELS[model_index("building_watermill_blue") as usize];
        let offset = CREEK_OUTER + spec.collider + 1.0;
        let mut order: Vec<usize> = (10..CREEK_POINTS - 10).collect();
        order.sort_by(|&a, &b| {
            let da = (creek[a].0 - vx).hypot(creek[a].1 - vz);
            let db = (creek[b].0 - vx).hypot(creek[b].1 - vz);
            da.total_cmp(&db)
        });
        for i in order {
            let (px, pz) = creek[i];
            let (tx, tz) = (creek[i + 1].0 - creek[i - 1].0, creek[i + 1].1 - creek[i - 1].1);
            let len = tx.hypot(tz).max(1e-3);
            let (nx, nz) = (-tz / len, tx / len);
            for side in [1.0, -1.0] {
                let (x, z) = (px + nx * side * offset, pz + nz * side * offset);
                let in_zone = ZONES.iter().any(|zone| (x - zone.x).hypot(z - zone.z) < zone.radius + spec.collider);
                if !in_zone && self.free(x, z, spec.collider) {
                    self.add("building_watermill_blue", x, z, facing(x, z, px, pz), 1.0);
                    return;
                }
            }
        }
    }

    fn forest_ring(&mut self, rng: &mut Rng, radius: f32, depth: f32) {
        let mut r = radius + 3.0;
        while r < radius + depth {
            let count = (TAU * r / 5.5) as usize;
            for i in 0..count {
                let angle = i as f32 / count as f32 * TAU + rng.range(-0.004, 0.004);
                let distance = r + rng.range(-1.5, 1.5);
                let (x, z) = (angle.cos() * distance, angle.sin() * distance);
                let name = TREES[rng.pick(TREES.len())];
                let (rot, size) = (rng.range(0.0, TAU), rng.range(0.9, 1.5));
                if dist_to_creeks(self.creeks, x, z) > CREEK_OUTER + 1.0 {
                    self.add(name, x, z, rot, size);
                }
            }
            r += 5.0;
        }
    }

    /// Places up to `count` models at random free spots inside the playable circle.
    fn scatter(&mut self, rng: &mut Rng, radius: f32, what: Scatter) {
        let Scatter { count, names, sizes, clearance, avoid_zones } = what;
        let mut placed = 0;
        for _ in 0..count * 20 {
            if placed == count {
                break;
            }
            let (angle, distance) = (rng.range(0.0, TAU), (radius - 4.0) * rng.unit().sqrt());
            let (x, z) = (angle.cos() * distance, angle.sin() * distance);
            let name = names[rng.pick(names.len())];
            let (rot, size) = (rng.range(0.0, TAU), rng.range(sizes.0, sizes.1));
            let in_zone = ZONES.iter().any(|zone| (x - zone.x).hypot(z - zone.z) < zone.radius + 3.0);
            if (avoid_zones && in_zone) || !self.free(x, z, clearance) {
                continue;
            }
            self.add(name, x, z, rot, size);
            placed += 1;
        }
    }
}

/// Everything standing in the world: buildings by zone, the forest wall, then scattered nature.
pub fn generate(
    rng: &mut Rng,
    radius: f32,
    forest_depth: f32,
    creeks: &[Creek],
    bridges: &[Bridge],
) -> (Vec<Placement>, ColliderGrid) {
    let mut b = Builder { placements: Vec::new(), colliders: ColliderGrid::default(), creeks, bridges };
    b.village();
    b.farm(rng);
    b.temple();
    b.graveyard();
    b.homesteads(rng);
    b.watermill();
    b.forest_ring(rng, radius, forest_depth);
    b.scatter(rng, radius, Scatter { count: 260, names: &TREES, sizes: (0.9, 1.5), clearance: 1.5, avoid_zones: true });
    b.scatter(rng, radius, Scatter { count: 90, names: &ROCKS, sizes: (0.7, 1.4), clearance: 1.2, avoid_zones: true });
    b.scatter(
        rng,
        radius,
        Scatter { count: 160, names: &BUSHES, sizes: (0.7, 1.3), clearance: 0.8, avoid_zones: true },
    );
    b.scatter(
        rng,
        radius,
        Scatter { count: 1100, names: &GRASS, sizes: (0.8, 1.4), clearance: 0.3, avoid_zones: false },
    );
    b.scatter(rng, radius, Scatter { count: 300, names: &FLAX, sizes: (0.8, 1.2), clearance: 0.3, avoid_zones: false });
    b.scatter(
        rng,
        radius,
        Scatter { count: 800, names: &["proc_flower"], sizes: (0.8, 1.3), clearance: 0.3, avoid_zones: false },
    );
    b.tavern_room();
    b.crypt_rooms();
    (b.placements, b.colliders)
}

/// Only the tavern's room, for maps without a generated world.
pub fn tavern_room() -> (Vec<Placement>, ColliderGrid) {
    let mut b = Builder { placements: Vec::new(), colliders: ColliderGrid::default(), creeks: &[], bridges: &[] };
    b.tavern_room();
    (b.placements, b.colliders)
}

/// The tavern's room and the Crypt's rooms, for maps without a generated world.
pub fn rooms() -> (Vec<Placement>, ColliderGrid) {
    let mut b = Builder { placements: Vec::new(), colliders: ColliderGrid::default(), creeks: &[], bridges: &[] };
    b.tavern_room();
    b.crypt_rooms();
    (b.placements, b.colliders)
}
