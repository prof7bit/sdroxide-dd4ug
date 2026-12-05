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
//! operator starts the next transmission.

use sdroxide_dsp::{CwTx, HellTx};
use sdroxide_types::TX_RX_MARK;

/// A modem that takes text: what [`TxFeed::top_up`] needs to feed it.
pub trait TxSink {
    /// Characters it was given so far.
    fn total_chars(&self) -> usize;
    /// Characters of those it has sent.
    fn sent_chars(&self) -> usize;
    fn push_text(&mut self, text: &str);
}

impl TxSink for CwTx {
    fn total_chars(&self) -> usize {
        CwTx::total_chars(self)
    }
    fn sent_chars(&self) -> usize {
        CwTx::sent_chars(self)
    }
    fn push_text(&mut self, text: &str) {
        CwTx::push_text(self, text)
    }
}

impl TxSink for HellTx {
    fn total_chars(&self) -> usize {
        HellTx::total_chars(self)
    }
    fn sent_chars(&self) -> usize {
        HellTx::sent_chars(self)
    }
    fn push_text(&mut self, text: &str) {
        HellTx::push_text(self, text)
    }
}

/// Transmit text and how much of it the modem has.
#[derive(Debug, Default)]
pub struct TxFeed {
    text: Vec<char>,
    /// Characters handed over, RX marks passed included.
    fed: usize,
    /// RX marks passed so far.
    marks: usize,
    /// Set when a mark was passed: the transmission ends. Cleared by
    /// [`Self::resume`].
    stopped: bool,
}

impl TxFeed {
    pub fn new() -> Self {
        Self::default()
    }

    /// Take the panel's text. The part already handed over stays as it is.
    ///
    /// The panel learns how much was handed over only from the next status,
    /// so for a moment it may still allow edits there, or send a shorter
    /// text. Those changes are ignored. Otherwise characters could be sent
    /// twice or skipped, and an RX mark could be missed. To start over with
    /// other text, call [`Self::clear`] first.
    pub fn set_text(&mut self, text: &str) {
        let new: Vec<char> = text.chars().collect();
        let old = &self.text;
        let fed = self.fed;
        // Find the edit: the old text and the new one share a start and an end.
        // The part between them was replaced.
        let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let room = old.len().min(new.len()) - start;
        let end =
            old.iter().rev().zip(new.iter().rev()).take(room).take_while(|(a, b)| a == b).count();
        // Where the new text goes on after the part the modem has. An edit
        // that reaches into that part is dropped, as far as it goes there.
        let resume = if fed <= start {
            fed
        } else if fed >= old.len() - end {
            new.len() - (old.len() - fed)
        } else {
            new.len() - end
        };
        // An RX mark put where the modem already is cannot go there any more.
        // It goes right after it, so the transmission still ends.
        let marks = |s: &[char]| s.iter().filter(|&&c| c == TX_RX_MARK).count();
        let lost_mark = marks(&new[..resume]) > marks(&old[..fed]);
        let mut text: Vec<char> = old[..fed].to_vec();
        if lost_mark && new.get(resume) != Some(&TX_RX_MARK) {
            text.push(TX_RX_MARK);
        }
        text.extend_from_slice(&new[resume..]);
        self.text = text;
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

    /// True while some text for this transmission is not handed over yet. Text after
    /// the next RX mark does not count.
    pub fn has_unfed(&self) -> bool {
        !self.stopped && self.fed < self.text.len() && self.text[self.fed] != TX_RX_MARK
    }

    /// True when the next character is an RX mark and the transmission has not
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

    /// A new transmission starts: hand over text again.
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

    /// Give `sink` more text, so that it holds `ahead` characters not sent
    /// yet. Returns true when an RX mark was passed: the transmission ends. The sink
    /// still sends what it holds.
    pub fn top_up(&mut self, sink: &mut impl TxSink, ahead: usize) -> bool {
        let waiting = sink.total_chars().saturating_sub(sink.sent_chars());
        let text = self.take(ahead.saturating_sub(waiting));
        if !text.is_empty() {
            sink.push_text(&text);
        }
        let at_mark = self.at_mark();
        self.pass_mark();
        at_mark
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
        assert_eq!(f.take(10), "", "text after the mark went into the same transmission");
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

    /// A modem that sends nothing on its own; the test moves `sent`.
    #[derive(Default)]
    struct Sink {
        got: String,
        sent: usize,
    }

    impl TxSink for Sink {
        fn total_chars(&self) -> usize {
            self.got.chars().count()
        }
        fn sent_chars(&self) -> usize {
            self.sent
        }
        fn push_text(&mut self, text: &str) {
            self.got.push_str(text);
        }
    }

    #[test]
    fn top_up_keeps_the_sink_just_ahead() {
        let mut f = TxFeed::new();
        let mut sink = Sink::default();
        f.set_text("HELLO\u{12}MORE");
        assert!(!f.top_up(&mut sink, 3));
        assert_eq!(sink.got, "HEL");
        // Nothing sent yet: nothing more is given.
        assert!(!f.top_up(&mut sink, 3));
        assert_eq!(sink.got, "HEL");
        sink.sent = 2;
        assert!(f.top_up(&mut sink, 3), "the RX mark was not passed");
        assert_eq!(sink.got, "HELLO");
        // The transmission has ended: the text after the mark waits.
        sink.sent = 5;
        assert!(!f.top_up(&mut sink, 3));
        assert_eq!(sink.got, "HELLO");
        f.resume();
        assert!(!f.top_up(&mut sink, 3));
        assert_eq!(sink.got, "HELLOMOR");
    }

    #[test]
    fn text_already_handed_over_does_not_change() {
        // The panel's status lags: it still thinks 5 characters went out
        // when the modem already has 7.
        let mut f = TxFeed::new();
        f.set_text("HELLO WORLD");
        assert_eq!(f.take(7), "HELLO W");
        // The caret moves back to the green edge the panel sees.
        f.set_text("HELLO");
        assert_eq!(f.fed(), 7);
        assert_eq!(f.take(10), "");
        // And to the end again: nothing is sent twice.
        f.set_text("HELLO WORLD");
        assert_eq!(f.take(10), "ORLD");
    }

    #[test]
    fn an_rx_mark_put_where_the_modem_already_is_is_not_skipped() {
        let mut f = TxFeed::new();
        f.set_text("HELLO WORLD");
        assert_eq!(f.take(7), "HELLO W");
        // A mark lands inside what the modem has. Nothing may be sent twice,
        // and the transmission must still end: the mark moves right after it.
        f.set_text("HELLO \u{12}WORLD");
        assert_eq!(f.take(10), "");
        assert!(f.at_mark());
        f.pass_mark();
        f.resume();
        assert_eq!(f.take(10), "ORLD");
    }

    #[test]
    fn typing_where_the_modem_already_is_shifts_nothing() {
        let mut f = TxFeed::new();
        f.set_text("HELLO WORLD");
        assert_eq!(f.take(7), "HELLO W");
        // Text typed and deleted inside the modem's part is dropped.
        f.set_text("HELXLO WORLD");
        assert_eq!(f.take(10), "ORLD");
        f.set_text("HELLO WORLD!");
        assert_eq!(f.take(10), "!");
    }

    #[test]
    fn an_edit_across_the_edge_keeps_the_part_after_it() {
        let mut f = TxFeed::new();
        f.set_text("HELLO WORLD");
        assert_eq!(f.take(7), "HELLO W");
        // "O WO" replaced by "-": starts in the modem's part, ends after it.
        f.set_text("HELL-RLD");
        assert_eq!(f.take(10), "RLD");
    }

    #[test]
    fn clear_allows_new_text() {
        let mut f = TxFeed::new();
        f.set_text("HELLO");
        assert_eq!(f.take(10), "HELLO");
        f.clear();
        f.set_text("CQ CQ");
        assert_eq!(f.take(10), "CQ CQ");
    }
}
