/// A circle of flattened land reserved for a group of buildings. Creeks keep out.
pub struct Zone {
    pub x: f32,
    pub z: f32,
    pub radius: f32,
}

const fn zone(x: f32, z: f32, radius: f32) -> Zone {
    Zone { x, z, radius }
}

pub const VILLAGE: usize = 0;
pub const FARM: usize = 1;
pub const TEMPLE: usize = 2;
pub const GRAVEYARD: usize = 3;
pub const HOMESTEADS: [usize; 5] = [4, 5, 6, 7, 8];
pub const TOWERS: [usize; 2] = [9, 10];

pub const ZONES: [Zone; 11] = [
    zone(0.0, 0.0, 40.0),
    zone(95.0, 70.0, 38.0),
    zone(-110.0, 60.0, 26.0),
    zone(115.0, -105.0, 30.0),
    zone(-60.0, -120.0, 14.0),
    zone(40.0, -170.0, 14.0),
    zone(-170.0, -40.0, 14.0),
    zone(-90.0, 170.0, 14.0),
    zone(160.0, 150.0, 14.0),
    zone(-180.0, 110.0, 8.0),
    zone(10.0, 200.0, 8.0),
];
