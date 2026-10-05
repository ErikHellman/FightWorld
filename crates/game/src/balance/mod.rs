//! Tools for tuning the numbers: scripted fighters that play whole fights inside a `World`, and the
//! arithmetic of levelling and gold. Used by `examples/balance.rs` and the balance tests; the server
//! never calls it. Targets and the history of changes: `docs/balance.md`; the targets as code: `targets`.

mod bot;
mod fights;
mod pace;
mod survey;
pub mod targets;
mod threats;

pub use bot::{ALLY_SPACING, View, decide, preferred_range};
pub use fights::{Contender, FIGHT_LIMIT, Fight, Heavy, duel, hunt, raid};
pub use pace::{TRAVEL_SECONDS, kills_to_afford, kills_to_reach, minutes_to_reach};
pub use survey::{
    BOSSES, COMMONS, DUEL_LEVELS, DuelGrid, ELITES, HUNT_DISTANCE, HUNT_LEVELS, PARTY_SIZE, RAID_LEVELS, Record,
    STARTS, common_kill_seconds, heavy_pressure, hunts, median, raids, telegraph_trials,
};
pub use targets::Miss;
pub use threats::{AIM_CONE, REACTION, Windup, Windups, move_def};
