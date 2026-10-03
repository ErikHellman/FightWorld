use crate::creeks::{Creek, dist_to_creeks};
use crate::noise::{fbm, smoothstep};
use crate::zones::Zone;

pub const CELL: f32 = 2.0;
const HEIGHT_AMPLITUDE: f32 = 5.0;
const HILL_SIZE: f32 = 90.0;
/// Within this distance of a creek centreline the bed is at full depth.
pub const CREEK_INNER: f32 = 1.5;
/// Beyond this distance the land is untouched by the creek.
pub const CREEK_OUTER: f32 = 6.0;
pub const CREEK_DEPTH: f32 = 1.4;

/// Square grid of heights centred on the origin.
pub struct Heightmap {
    pub size: usize,
    pub cell: f32,
    /// World coordinate of index 0 on both axes.
    pub origin: f32,
    pub heights: Vec<f32>,
}

fn base_height(seed: u32, x: f32, z: f32) -> f32 {
    (fbm(seed, x / HILL_SIZE, z / HILL_SIZE, 4) - 0.5) * 2.0 * HEIGHT_AMPLITUDE
}

impl Heightmap {
    pub fn flat(extent: f32) -> Self {
        let size = (extent * 2.0 / CELL) as usize + 1;
        Self { size, cell: CELL, origin: -extent, heights: vec![0.0; size * size] }
    }

    /// Rolling hills, flattened inside zones and cut by creeks.
    pub fn generate(seed: u32, extent: f32, zones: &[Zone], creeks: &[Creek]) -> Self {
        let mut map = Self::flat(extent);
        let zone_heights: Vec<f32> = zones.iter().map(|zone| base_height(seed, zone.x, zone.z)).collect();
        for iz in 0..map.size {
            for ix in 0..map.size {
                let (x, z) = (map.origin + ix as f32 * CELL, map.origin + iz as f32 * CELL);
                let mut h = base_height(seed, x, z);
                for (zone, &zone_height) in zones.iter().zip(&zone_heights) {
                    let d = (x - zone.x).hypot(z - zone.z);
                    let weight = 1.0 - smoothstep(zone.radius * 0.7, zone.radius * 1.15, d);
                    h += (zone_height - h) * weight;
                }
                let d = dist_to_creeks(creeks, x, z);
                h -= CREEK_DEPTH * (1.0 - smoothstep(CREEK_INNER, CREEK_OUTER, d));
                map.heights[iz * map.size + ix] = h;
            }
        }
        map
    }

    /// Bilinear height; positions outside the grid use the nearest edge.
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        let last = (self.size - 1) as f32;
        let fx = ((x - self.origin) / self.cell).clamp(0.0, last);
        let fz = ((z - self.origin) / self.cell).clamp(0.0, last);
        let ix = (fx as usize).min(self.size - 2);
        let iz = (fz as usize).min(self.size - 2);
        let (tx, tz) = (fx - ix as f32, fz - iz as f32);
        let at = |cx: usize, cz: usize| self.heights[cz * self.size + cx];
        let top = at(ix, iz) + (at(ix + 1, iz) - at(ix, iz)) * tx;
        let bottom = at(ix, iz + 1) + (at(ix + 1, iz + 1) - at(ix, iz + 1)) * tx;
        top + (bottom - top) * tz
    }

    /// Returns (min, max, bytes): one little-endian u16 per vertex spanning min..=max.
    pub fn quantize(&self) -> (f32, f32, Vec<u8>) {
        let min = self.heights.iter().copied().fold(f32::INFINITY, f32::min);
        let max = self.heights.iter().copied().fold(f32::NEG_INFINITY, f32::max).max(min + 1e-3);
        let mut bytes = Vec::with_capacity(self.heights.len() * 2);
        for &h in &self.heights {
            let q = ((h - min) / (max - min) * 65535.0).round().clamp(0.0, 65535.0) as u16;
            bytes.extend_from_slice(&q.to_le_bytes());
        }
        (min, max, bytes)
    }
}
