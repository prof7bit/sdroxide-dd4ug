//! The operator's transmit text, handed to a modem only as fast as it sends.
//!
//! The panel sends the whole transmit box on every change. If the controller
//! gave all of it to the modem at once, the modem would queue it, and later
//! edits could not reach it any more. So the controller keeps the text here
//! and gives the modem a few characters at a time. Text not yet handed over
//! can still change. Text already handed over is final, and the panel shows
//! it green.

/// Transmit text and how much of it the modem has.
#[derive(Debug, Default)]
pub struct TxFeed {
    text: Vec<char>,
    fed: usize,
}

impl TxFeed {
    pub fn new() -> Self {
        Self::default()
    }

    /// Take the panel's text. The part already handed over does not change:
    /// the panel does not allow edits there.
    pub fn set_text(&mut self, text: &str) {
        self.text = text.chars().collect();
        self.fed = self.fed.min(self.text.len());
    }

    /// How many characters of the text the modem has. This is what the panel
    /// colours green.
    pub fn fed(&self) -> usize {
        self.fed
    }

    /// True while some text is not handed over yet.
    pub fn has_unfed(&self) -> bool {
        self.fed < self.text.len()
    }

    /// Hand over up to `max` more characters.
    pub fn take(&mut self, max: usize) -> String {
        let end = self.fed.saturating_add(max).min(self.text.len());
        let out: String = self.text[self.fed..end].iter().collect();
        self.fed = end;
        out
    }

    /// Forget the text and start again from nothing.
    pub fn clear(&mut self) {
        self.text.clear();
        self.fed = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hands_over_only_what_is_asked_for() {
        let mut f = TxFeed::new();
        f.set_text("HELLO");
        assert_eq!(f.take(2), "HE");
        assert_eq!(f.fed(), 2);
        assert!(f.has_unfed());
        assert_eq!(f.take(10), "LLO");
        assert!(!f.has_unfed());
        assert_eq!(f.take(1), "");
    }

    #[test]
    fn text_not_handed_over_can_still_change() {
        let mut f = TxFeed::new();
        f.set_text("HELLO");
        assert_eq!(f.take(2), "HE");
        f.set_text("HEY THERE");
        assert_eq!(f.take(10), "Y THERE");
    }
}
