use std::mem::discriminant;

/// Movement speed multiplier while staggered.
pub const STAGGER_SPEED: f32 = 0.3;

/// A temporary condition on a character.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StatusKind {
    /// Cannot move, turn or act.
    Stun,
    /// Reeling from a hit that broke its poise: cannot act, and moves at `STAGGER_SPEED`.
    Stagger,
    /// Cannot move, but can still turn and act.
    Root,
    /// Movement speed is multiplied by this factor.
    Slow(f32),
    /// Damage taken is reduced.
    Block,
    /// Damage dealt is increased.
    Enrage,
    /// Not shown to other players.
    Stealth,
    /// Takes no damage and no harmful statuses.
    Invulnerable,
    /// Heals this much per second.
    Regen(f32),
}

/// The statuses on one character, each with the seconds it has left.
#[derive(Default)]
pub struct Statuses(Vec<(StatusKind, f32)>);

impl Statuses {
    /// Adds a status. A second status of the same kind replaces the first only if it lasts longer.
    pub fn add(&mut self, kind: StatusKind, secs: f32) {
        match self.0.iter_mut().find(|(k, _)| discriminant(k) == discriminant(&kind)) {
            Some(entry) if secs >= entry.1 => *entry = (kind, secs),
            Some(_) => {}
            None => self.0.push((kind, secs)),
        }
    }

    /// Advances time and returns the health regenerated during it.
    pub fn tick(&mut self, dt: f32) -> f32 {
        let mut healed = 0.0;
        for (kind, left) in &mut self.0 {
            if let StatusKind::Regen(rate) = kind {
                healed += *rate * dt.min(*left);
            }
            *left -= dt;
        }
        self.0.retain(|(_, left)| *left > 1e-4);
        healed
    }

    /// Whether a status of this kind is active; the payload of `kind` is ignored.
    pub fn has(&self, kind: StatusKind) -> bool {
        self.0.iter().any(|(k, _)| discriminant(k) == discriminant(&kind))
    }

    pub fn remove(&mut self, kind: StatusKind) {
        self.0.retain(|(k, _)| discriminant(k) != discriminant(&kind));
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// 0 while stunned or rooted, otherwise the strongest slow (a stagger counts as one), otherwise 1.
    pub fn speed_factor(&self) -> f32 {
        if self.has(StatusKind::Stun) || self.has(StatusKind::Root) {
            return 0.0;
        }
        self.0.iter().fold(1.0, |factor, (kind, _)| match kind {
            StatusKind::Slow(slow) => factor.min(*slow),
            StatusKind::Stagger => factor.min(STAGGER_SPEED),
            _ => factor,
        })
    }
}
