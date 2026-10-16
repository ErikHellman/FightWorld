//! Parties: a few players who fight side by side, cannot hurt each other and share their XP.

/// Most players a party holds.
pub const PARTY_SIZE: usize = 4;
/// Members this close to a kill share its XP, in metres.
pub const PARTY_XP_RANGE: f32 = 40.0;
/// Seconds an invitation stays open.
pub const INVITE_SECONDS: u32 = 60;
