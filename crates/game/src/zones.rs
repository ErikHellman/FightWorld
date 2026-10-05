use fightworld_protocol::ZoneKind;

/// A circle of flattened land reserved for a group of buildings. Creeks keep out.
pub struct Zone {
    pub kind: ZoneKind,
    pub x: f32,
    pub z: f32,
    pub radius: f32,
}

const fn zone(kind: ZoneKind, x: f32, z: f32, radius: f32) -> Zone {
    Zone { kind, x, z, radius }
}

pub const VILLAGE: usize = 0;
pub const FARM: usize = 1;
pub const TEMPLE: usize = 2;
pub const GRAVEYARD: usize = 3;
pub const HOMESTEADS: [usize; 5] = [4, 5, 6, 7, 8];
pub const TOWERS: [usize; 2] = [9, 10];

pub const ZONES: [Zone; 11] = [
    zone(ZoneKind::Village, 0.0, 0.0, 40.0),
    zone(ZoneKind::Farm, 95.0, 70.0, 38.0),
    zone(ZoneKind::Temple, -110.0, 60.0, 26.0),
    zone(ZoneKind::Graveyard, 115.0, -105.0, 30.0),
    zone(ZoneKind::Homestead, -60.0, -120.0, 14.0),
    zone(ZoneKind::Homestead, 40.0, -170.0, 14.0),
    zone(ZoneKind::Homestead, -170.0, -40.0, 14.0),
    zone(ZoneKind::Homestead, -90.0, 170.0, 14.0),
    zone(ZoneKind::Homestead, 160.0, 150.0, 14.0),
    zone(ZoneKind::Tower, -180.0, 110.0, 8.0),
    zone(ZoneKind::Tower, 10.0, 200.0, 8.0),
];
