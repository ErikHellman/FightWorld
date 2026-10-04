//! Tools for tuning the numbers: scripted fighters that play whole fights inside a `World`, and the
//! arithmetic of levelling and gold. Used by `examples/balance.rs` and the balance tests; the server
//! never calls it. Targets and the history of changes: `docs/balance.md`.

mod bot;
mod fights;

pub use bot::{View, decide, preferred_range};
pub use fights::{Contender, FIGHT_LIMIT, Fight, duel, hunt, raid};
