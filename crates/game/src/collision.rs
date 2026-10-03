use std::collections::HashMap;

/// Cell size of the lookup grid. A circle's radius plus the query radius must not exceed it.
const GRID_CELL: f32 = 16.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Circle {
    pub x: f32,
    pub z: f32,
    pub r: f32,
}

/// Static circular obstacles, bucketed by the cell their centre is in.
#[derive(Default)]
pub struct ColliderGrid {
    cells: HashMap<(i32, i32), Vec<Circle>>,
}

fn cell_of(x: f32, z: f32) -> (i32, i32) {
    ((x / GRID_CELL).floor() as i32, (z / GRID_CELL).floor() as i32)
}

impl ColliderGrid {
    pub fn insert(&mut self, circle: Circle) {
        self.cells.entry(cell_of(circle.x, circle.z)).or_default().push(circle);
    }

    /// Circles in the 3x3 block of cells around a point, in a fixed order.
    fn nearby(&self, x: f32, z: f32) -> impl Iterator<Item = &Circle> {
        let (cx, cz) = cell_of(x, z);
        (-1..=1)
            .flat_map(move |dz| (-1..=1).map(move |dx| (cx + dx, cz + dz)))
            .filter_map(|key| self.cells.get(&key))
            .flatten()
    }

    pub fn overlaps(&self, x: f32, z: f32, r: f32) -> bool {
        self.nearby(x, z).any(|c| (x - c.x).hypot(z - c.z) < c.r + r)
    }

    /// Moves a circle of radius `r` at (x, z) out of every obstacle it touches.
    pub fn resolve(&self, x: f32, z: f32, r: f32) -> (f32, f32) {
        let (mut x, mut z) = (x, z);
        // Two passes settle the common case of touching two obstacles at once.
        for _ in 0..2 {
            for c in self.nearby(x, z) {
                let (dx, dz) = (x - c.x, z - c.z);
                let min = c.r + r;
                let d = dx.hypot(dz);
                if d >= min {
                    continue;
                }
                if d < 1e-5 {
                    x = c.x + min;
                } else {
                    x = c.x + dx / d * min;
                    z = c.z + dz / d * min;
                }
            }
        }
        (x, z)
    }
}
