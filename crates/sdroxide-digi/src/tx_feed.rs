//! The operator's transmit text, handed to a modem only as fast as it sends.
//!
//! The panel sends the whole transmit box on every change. If the controller
//! gave all of it to the modem at once, the modem would queue it, and later
//! edits could not reach it any more. So the controller keeps the text here
//! and gives the modem a few characters at a time. Text not yet handed over
//! can still change. Text already handed over is final, and the panel shows
//! it green.
//!
//! The panel sends the whole box with a mark at the caret ([`TX_HOLD_MARK`]).
//! Only the text before the caret is handed over.
//!
//! The text may hold RX marks ([`TX_RX_MARK`]). Feeding stops at a mark. When
//! the controller has passed the mark, nothing more is handed over until the
//! operator starts the next transmission.

use sdroxide_dsp::{CwTx, HellTx};
use sdroxide_types::{TX_HOLD_MARK, TX_RX_MARK};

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
///
/// The text is always the panel's text, and all counts are positions in it.
/// So the panel and the controller never disagree about the text, only, for
/// a moment, about how much of it was handed over.
#[derive(Debug, Default)]
pub struct TxFeed {
    text: Vec<char>,
    /// Where the panel's caret is: nothing from here on is handed over.
    hold: usize,
    /// Characters handed over, RX marks passed included.
    fed: usize,
    /// RX marks passed so far.
    marks: usize,
    /// Set when a mark was passed: the transmission ends. Cleared by
    /// [`Self::resume`].
    stopped: bool,
    /// An RX mark was typed into the part already handed over: end the
    /// transmission at once.
    end_now: bool,
}

impl TxFeed {
    pub fn new() -> Self {
        Self::default()
    }

    /// Take the panel's text: the whole box, with [`TX_HOLD_MARK`] at the
    /// caret. Without that mark, all of the text may be sent.
    ///
    /// The panel learns how much was handed over only from the next status,
    /// so for a moment it may still allow edits in that part. What was handed
    /// over is on the air as it was, so such an edit counts as sent: it is
    /// not sent, and nothing after it is sent twice. An RX mark typed there
    /// ends the transmission at once. An edit that reaches the end of the
    /// part handed over is new text, and goes out after it.
    pub fn set_text(&mut self, text: &str) {
        let mut new = Vec::new();
        let mut hold = None;
        for c in text.chars() {
            if c == TX_HOLD_MARK {
                hold.get_or_insert(new.len());
            } else {
                new.push(c);
            }
        }
        let hold = hold.unwrap_or(new.len());
        // Find the edit: the old text and the new one share a start and an
        // end. Between them, old[start..old_end] became new[start..new_end].
        let old = &self.text;
        let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let room = old.len().min(new.len()) - start;
        let end =
            old.iter().rev().zip(new.iter().rev()).take(room).take_while(|(a, b)| a == b).count();
        let (old_end, new_end) = (old.len() - end, new.len() - end);
        if self.fed > start {
            if old_end < self.fed {
                // Inside the part handed over: it counts as sent.
                let marks = |s: &[char]| s.iter().filter(|&&c| c == TX_RX_MARK).count();
                if marks(&new[start..new_end]) > marks(&old[start..old_end]) {
                    self.end_now = true;
                }
                self.fed = self.fed - old_end + new_end;
            } else {
                // At its end or across it: the new text goes out after it.
                self.fed = start;
            }
        }
        self.text = new;
        self.hold = hold;
    }

    /// The text, without the caret mark.
    pub fn text(&self) -> String {
        self.text.iter().collect()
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

    /// True while some text for this transmission is not handed over yet.
    /// Text after the caret or after the next RX mark does not count.
    pub fn has_unfed(&self) -> bool {
        !self.stopped
            && !self.end_now
            && self.fed < self.hold.min(self.text.len())
            && self.text[self.fed] != TX_RX_MARK
    }

    /// True when the transmission should end here: the next character is an
    /// RX mark before the caret, or a mark was typed into the part handed
    /// over.
    pub fn at_mark(&self) -> bool {
        !self.stopped
            && (self.end_now
                || (self.fed < self.hold && self.text.get(self.fed) == Some(&TX_RX_MARK)))
    }

    /// Step over the RX mark and stop handing over text. Call this when
    /// [`Self::at_mark`] is true, and release transmit.
    pub fn pass_mark(&mut self) {
        if !self.at_mark() {
            return;
        }
        // A mark typed into the part handed over is counted there already.
        if !std::mem::take(&mut self.end_now) {
            self.fed += 1;
        }
        self.marks += 1;
        self.stopped = true;
    }

    /// A new transmission starts: hand over text again.
    pub fn resume(&mut self) {
        self.stopped = false;
    }

    /// Hand over up to `max` more characters. Stops before an RX mark and
    /// at the caret.
    pub fn take(&mut self, max: usize) -> String {
        if self.stopped || self.end_now || self.fed >= self.hold {
            return String::new();
        }
        let limit = self.fed.saturating_add(max).min(self.hold).min(self.text.len());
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
    fn nothing_after_the_caret_is_handed_over() {
        let mut f = TxFeed::new();
        f.set_text("HELLO\u{13} WORLD");
        assert_eq!(f.take(20), "HELLO");
        assert!(!f.has_unfed());
        assert_eq!(f.text(), "HELLO WORLD", "the caret mark is not text");
        // An RX mark after the caret does not end anything yet.
        f.set_text("HELLO\u{13}\u{12}");
        assert!(!f.at_mark());
        f.set_text("HELLO\u{12}");
        assert!(f.at_mark());
    }

    #[test]
    fn moving_the_caret_back_sends_nothing_twice() {
        // The panel's status lags: it still thinks 5 characters went out
        // when the modem already has 7.
        let mut f = TxFeed::new();
        f.set_text("HELLO WORLD");
        assert_eq!(f.take(7), "HELLO W");
        // The caret moves back to the green edge the panel sees.
        f.set_text("HELLO\u{13} WORLD");
        assert_eq!(f.fed(), 7);
        assert_eq!(f.take(10), "");
        // And to the end again.
        f.set_text("HELLO WORLD");
        assert_eq!(f.take(10), "ORLD");
    }

    #[test]
    fn typing_where_the_modem_already_is_counts_as_sent() {
        let mut f = TxFeed::new();
        f.set_text("HELLO WORLD");
        assert_eq!(f.take(7), "HELLO W");
        // The X is typed into what the modem has. It is not sent, and the
        // rest is not sent twice.
        f.set_text("HELXLO WORLD");
        assert_eq!(f.fed(), 8);
        assert_eq!(f.take(10), "ORLD");
        // Typing goes on as usual: the feed has the panel's text.
        f.set_text("HELXLO WORLD!");
        assert_eq!(f.take(10), "!");
    }

    #[test]
    fn typing_at_the_edge_is_sent() {
        let mut f = TxFeed::new();
        f.set_text("HELLO W");
        assert_eq!(f.take(10), "HELLO W");
        // " W" deleted and X typed, before the panel knew " W" was gone.
        f.set_text("HELLOX");
        assert_eq!(f.take(10), "X");
        f.set_text("HELLOXY");
        assert_eq!(f.take(10), "Y");
    }

    #[test]
    fn an_edit_across_the_edge_is_sent_from_where_it_starts() {
        let mut f = TxFeed::new();
        f.set_text("HELLO WORLD");
        assert_eq!(f.take(7), "HELLO W");
        // "O WO" replaced by "-": starts in the modem's part, ends after it.
        f.set_text("HELL-RLD");
        assert_eq!(f.take(10), "-RLD");
    }

    #[test]
    fn an_rx_mark_typed_where_the_modem_already_is_ends_at_once() {
        let mut f = TxFeed::new();
        f.set_text("HELLO WORLD");
        assert_eq!(f.take(7), "HELLO W");
        f.set_text("HELLO \u{12}WORLD");
        assert_eq!(f.fed(), 8, "the mark and the W count as sent");
        assert_eq!(f.take(10), "");
        assert!(f.at_mark());
        f.pass_mark();
        assert_eq!(f.fed(), 8);
        assert_eq!(f.marks(), 1);
        assert_eq!(f.take(10), "");
        f.resume();
        assert_eq!(f.take(10), "ORLD");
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
