use crate::items::loot::mean_gold;
use crate::monsters::defs::LootTier;
use crate::progress::{monster_xp_base, xp_to_next};

/// Seconds between kills spent finding the next monster and catching breath.
pub const TRAVEL_SECONDS: f32 = 15.0;

/// Equal-level common monsters a new character kills to reach `level`.
pub fn kills_to_reach(level: u32) -> f32 {
    (1..level).map(kills_at).sum()
}

/// Minutes to reach `level` when a kill at level `l` takes `fight_seconds(l)` plus travel.
pub fn minutes_to_reach(level: u32, fight_seconds: impl Fn(u32) -> f32) -> f32 {
    (1..level).map(|l| kills_at(l) * (fight_seconds(l) + TRAVEL_SECONDS)).sum::<f32>() / 60.0
}

/// Equal-level common kills whose gold pays `price` at `level`.
pub fn kills_to_afford(price: u32, level: u32) -> f32 {
    price as f32 / mean_gold(LootTier::Common, level)
}

/// Equal-level common kills from `level` to the next.
fn kills_at(level: u32) -> f32 {
    xp_to_next(level) as f32 / monster_xp_base(LootTier::Common, level)
}
