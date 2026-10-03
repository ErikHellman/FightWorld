//! What may be said in the global chat, and how often.

/// Longest message, in characters.
pub const MAX_CHAT_CHARS: usize = 200;
/// Messages a player may send at once.
pub const CHAT_BURST: f32 = 4.0;
/// Seconds it takes to earn another.
pub const CHAT_REFILL_SECONDS: f32 = 2.0;

/// Characters that draw nothing or reorder what is around them: they would let a message pose
/// as something it is not.
fn invisible(c: char) -> bool {
    matches!(c,
        '\u{00AD}' | '\u{061C}' | '\u{180E}' | '\u{FEFF}'
        | '\u{200B}'..='\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}'
        | '\u{FFF9}'..='\u{FFFB}'
        | '\u{1D173}'..='\u{1D17A}'
        | '\u{E0000}'..='\u{E0FFF}')
}

/// A message as everyone will read it: one line, without control or invisible characters, runs
/// of whitespace as one space, at most `MAX_CHAT_CHARS` long. None when nothing is left to say.
pub fn clean_message(raw: &str) -> Option<String> {
    let mut kept = String::new();
    let mut count = 0;
    let mut space_pending = false;
    for c in raw.chars() {
        if c.is_whitespace() {
            space_pending = !kept.is_empty();
        } else if !c.is_control() && !invisible(c) {
            // The space counts too, so a message cut at the limit never ends in one.
            let needed = if space_pending { 2 } else { 1 };
            if count + needed > MAX_CHAT_CHARS {
                break;
            }
            if space_pending {
                kept.push(' ');
                space_pending = false;
            }
            kept.push(c);
            count += needed;
        }
    }
    if kept.is_empty() { None } else { Some(kept) }
}

/// How many messages a player may still send: a few at once, then one every couple of seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChatBudget {
    left: f32,
}

impl Default for ChatBudget {
    fn default() -> Self {
        Self { left: CHAT_BURST }
    }
}

impl ChatBudget {
    /// Takes one message from the budget; false when none is left.
    pub fn spend(&mut self) -> bool {
        // Refills arrive in ticks, whose sum falls a hair short of a whole message.
        if self.left >= 1.0 - 1e-3 {
            self.left = (self.left - 1.0).max(0.0);
            true
        } else {
            false
        }
    }

    pub fn refill(&mut self, dt: f32) {
        self.left = (self.left + dt / CHAT_REFILL_SECONDS).min(CHAT_BURST);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_trimmed_to_one_tidy_line() {
        assert_eq!(clean_message("  hello   there \n friend\t"), Some("hello there friend".into()));
        assert_eq!(clean_message("gg"), Some("gg".into()));
        assert_eq!(
            clean_message("Åsa says: 你好, <b>hi</b> & bye! 🙂"),
            Some("Åsa says: 你好, <b>hi</b> & bye! 🙂".into())
        );
    }

    #[test]
    fn nothing_to_say_is_no_message() {
        assert_eq!(clean_message(""), None);
        assert_eq!(clean_message(" \n\t "), None);
        assert_eq!(clean_message("\u{200B}\u{202E}\u{0007}"), None);
    }

    #[test]
    fn control_and_invisible_characters_are_dropped() {
        assert_eq!(clean_message("a\u{0007}b\u{001B}[31mc"), Some("ab[31mc".into()));
        assert_eq!(clean_message("\u{202E}evil\u{202C} te\u{200B}xt\u{FEFF}"), Some("evil text".into()));
        assert_eq!(clean_message("so\u{00AD}ft\u{2066}x\u{2069}"), Some("softx".into()));
    }

    #[test]
    fn long_messages_are_cut_at_the_limit() {
        let long = "é".repeat(500);
        assert_eq!(clean_message(&long).unwrap().chars().count(), MAX_CHAT_CHARS);
        let words = "ab ".repeat(200);
        let cut = clean_message(&words).unwrap();
        assert!(cut.chars().count() <= MAX_CHAT_CHARS);
        assert!(!cut.ends_with(' '));
    }

    #[test]
    fn a_burst_is_allowed_then_one_every_two_seconds() {
        let mut budget = ChatBudget::default();
        assert!((0..4).all(|_| budget.spend()));
        assert!(!budget.spend());
        budget.refill(1.9);
        assert!(!budget.spend());
        budget.refill(0.2);
        assert!(budget.spend());
        assert!(!budget.spend());
        for _ in 0..40 {
            budget.refill(0.05);
        }
        assert!(budget.spend(), "forty ticks are two seconds");
        budget.refill(1000.0);
        assert!((0..4).all(|_| budget.spend()), "the budget never grows past a burst");
        assert!(!budget.spend());
    }
}
