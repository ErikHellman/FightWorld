/// A model the world can place. `scale` and `collider` are for a placement of size 1.
pub struct ModelSpec {
    /// Key in the client's asset manifest, or `proc_*` for shapes the client builds itself.
    pub name: &'static str,
    pub scale: f32,
    /// Collision circle radius in world units at `scale`; 0 is walk-through.
    pub collider: f32,
    /// Tall enough to hide a player.
    pub fade: bool,
}

pub const PROCEDURAL_PREFIX: &str = "proc_";

const fn model(name: &'static str, scale: f32, collider: f32, fade: bool) -> ModelSpec {
    ModelSpec { name, scale, collider, fade }
}

/// Hexagon-pack models are tabletop scale, so they are enlarged to stand beside characters.
const HEX: f32 = 6.0;

pub const MODELS: &[ModelSpec] = &[
    model("building_tavern_blue", HEX, 4.2, true),
    model("building_home_A_blue", HEX, 2.8, true),
    model("building_home_B_blue", HEX, 3.1, true),
    model("building_windmill_blue", HEX, 3.0, true),
    model("building_watermill_blue", HEX, 3.6, true),
    model("building_church_blue", HEX, 3.4, true),
    model("building_shrine_blue", HEX, 3.4, true),
    model("building_blacksmith_blue", HEX, 3.8, true),
    model("building_market_blue", HEX, 4.4, true),
    model("building_well_blue", HEX, 2.0, true),
    model("building_watchtower_blue", HEX, 3.1, true),
    model("building_grain", HEX, 0.0, true),
    model("haybale", HEX, 1.1, false),
    model("wheelbarrow", HEX, 0.9, false),
    model("barrel", HEX, 0.6, false),
    model("crate_A_big", HEX, 0.7, false),
    model("trough", HEX, 0.6, false),
    model("crypt", 1.0, 4.2, true),
    model("grave_A", 1.0, 0.9, false),
    model("grave_B", 1.0, 0.9, false),
    model("gravestone", 1.0, 0.6, false),
    model("scarecrow", 1.0, 0.4, false),
    model("Tree_1_A_Color1", 1.3, 0.6, true),
    model("Tree_2_A_Color1", 1.3, 0.6, true),
    model("Tree_3_A_Color1", 1.3, 0.6, true),
    model("Tree_4_A_Color1", 1.3, 0.6, true),
    model("Tree_5_A_Color1", 1.3, 0.6, true),
    model("Tree_7_A_Color1", 1.3, 0.6, true),
    model("Bush_2_A_Color1", 3.0, 0.0, false),
    model("Bush_4_A_Color1", 3.0, 0.0, false),
    model("Rock_1_A_Color1", 2.2, 0.6, false),
    model("Rock_3_A_Color1", 2.0, 0.8, false),
    model("Grass_1_A_Color1", 1.6, 0.0, false),
    model("Grass_2_A_Color1", 1.2, 0.0, false),
    model("flax_flower_A", 1.0, 0.0, false),
    model("flax_flower_B", 1.0, 0.0, false),
    model("proc_flower", 1.0, 0.0, false),
    // The tavern's room (Dungeon Pack). The room's walls are kept by `tavern::keep_inside`, not colliders.
    model("floor_wood_large", 1.0, 0.0, false),
    model("wall", 1.0, 0.0, true),
    model("wall_doorway", 1.0, 0.0, true),
    model("wall_window_closed", 1.0, 0.0, true),
    model("wall_inset_shelves_decoratedA", 1.0, 0.0, true),
    model("pillar", 1.0, 0.0, true),
    model("bar_straight_A", 1.0, 1.0, false),
    model("keg", 1.0, 1.0, false),
    model("barrel_large", 1.0, 0.9, false),
    model("table_round_medium", 1.0, 1.0, false),
    model("stool_round", 1.0, 0.0, false),
    // Drawn from `WorldData::bridges`, not from a placement.
    model("building_bridge_A", HEX, 0.0, false),
];

/// Index of a model by name. Panics on an unknown name: that is a programming error.
pub fn model_index(name: &str) -> u16 {
    MODELS.iter().position(|m| m.name == name).unwrap_or_else(|| panic!("unknown model {name}")) as u16
}
