//! The operator's transmit text, handed to a modem only as fast as it sends.
//!
//! The panel sends the whole transmit box on every change. If the controller
//! gave all of it to the modem at once, the modem would queue it, and later
//! edits could not reach it any more. So the controller keeps the text here
//! and gives the modem a few characters at a time. Text not yet handed over
//! can still change. Text already handed over is final, and the panel shows
//! it green.
//!
//! The text may hold RX marks ([`TX_RX_MARK`]). Feeding stops at a mark. When
//! the controller has passed the mark, nothing more is handed over until the
//! operator starts the next over.

use sdroxide_types::TX_RX_MARK;

/// Transmit text and how much of it the modem has.
#[derive(Debug, Default)]
pub struct TxFeed {
    text: Vec<char>,
    /// Characters handed over, RX marks passed included.
    fed: usize,
    /// RX marks passed so far.
    marks: usize,
    /// Set when a mark was passed: the over is over. Cleared by [`Self::resume`].
    stopped: bool,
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

    /// How many RX marks were passed. The rig-keyed CW path needs this to
    /// line up its own count with the text.
    pub fn marks(&self) -> usize {
        self.marks
    }

    /// True while some text for this over is not handed over yet. Text after
    /// the next RX mark does not count.
    pub fn has_unfed(&self) -> bool {
        !self.stopped && self.fed < self.text.len() && self.text[self.fed] != TX_RX_MARK
    }

    /// True when the next character is an RX mark and the over has not
    /// stopped there yet.
    pub fn at_mark(&self) -> bool {
        !self.stopped && self.text.get(self.fed) == Some(&TX_RX_MARK)
    }

    /// Step over the RX mark and stop handing over text. Call this when
    /// [`Self::at_mark`] is true, and release transmit.
    pub fn pass_mark(&mut self) {
        if self.at_mark() {
            self.fed += 1;
            self.marks += 1;
            self.stopped = true;
        }
    }

    /// A new over starts: hand over text again.
    pub fn resume(&mut self) {
        self.stopped = false;
    }

    /// Hand over up to `max` more characters. Stops before an RX mark.
    pub fn take(&mut self, max: usize) -> String {
        if self.stopped {
            return String::new();
        }
        let limit = self.fed.saturating_add(max).min(self.text.len());
        let end = self.text[self.fed..limit]
            .iter()
            .position(|&c| c == TX_RX_MARK)
            .map_or(limit, |i| self.fed + i);
        let out: String = self.text[self.fed..end].iter().collect();
        self.fed = end;
        out
    }

    /// Forget the text and start again from nothing.
    pub fn clear(&mut self) {
        *self = Self::default();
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
    fn stops_at_an_rx_mark_until_the_next_over() {
        let mut f = TxFeed::new();
        f.set_text("HI\u{12}MORE");
        assert_eq!(f.take(10), "HI");
        assert!(!f.has_unfed());
        assert!(f.at_mark());
        f.pass_mark();
        assert_eq!(f.fed(), 3);
        assert_eq!(f.marks(), 1);
        assert!(!f.at_mark());
        assert_eq!(f.take(10), "", "text after the mark went into the same over");
        f.resume();
        assert!(f.has_unfed());
        assert_eq!(f.take(10), "MORE");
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
