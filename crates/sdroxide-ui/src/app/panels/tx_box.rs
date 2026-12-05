//! The transmit box shared by the text-mode, Hell and CW panels.
//!
//! The box sends text only up to the caret. Text after the caret is held
//! back, so the operator can type ahead or edit there. The panel hands the
//! whole text to the engine, with [`TX_HOLD_MARK`] at the caret. Three colours show
//! the state of each character:
//!
//! - green: handed to the modem. This cannot change any more.
//! - normal: before the caret, goes out next.
//! - grey: after the caret, held back.
//!
//! When transmit waits at the caret while text is held back after it, the
//! held text blinks red and the caret is drawn bright. A caret left in the
//! wrong place is easy to miss otherwise: the transmitter just idles.
//!
//! An RX mark ([`TX_RX_MARK`]) shows as an "R" on a yellow background.

use eframe::egui::{self, Color32, text::LayoutJob};
use sdroxide_types::{Command, TX_HOLD_MARK, TX_RX_MARK};

use crate::app::{SdroxideApp, tx_gated};
use crate::i18n::tr;

/// The caret of the box as a character index. Without a stored caret it is
/// at the end of the text.
pub(in crate::app) fn caret(ctx: &egui::Context, id: egui::Id, text: &str) -> usize {
    let len = text.chars().count();
    egui::text_edit::TextEditState::load(ctx, id)
        .and_then(|s| s.cursor.char_range())
        .map_or(len, |r| r.primary.index.0.min(len))
}

/// Put the caret of the box at character `index`.
fn set_caret(ctx: &egui::Context, id: egui::Id, index: usize) {
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let at = egui::text::CCursor::new(index);
    state.cursor.set_char_range(Some(egui::text_selection::CCursorRange::one(at)));
    state.store(ctx, id);
}

/// Take Ctrl+R from the input while the box has focus.
fn take_rx_key(ctx: &egui::Context, id: egui::Id) -> bool {
    if !ctx.memory(|m| m.has_focus(id)) {
        return false;
    }
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::CTRL, egui::Key::R))
}

/// True when only blanks and RX marks follow the caret: the caret is at the
/// end of what was typed.
pub(in crate::app) fn at_end(text: &str, caret: usize) -> bool {
    text.chars().skip(caret).all(|c| c.is_whitespace() || c == TX_RX_MARK)
}

/// True when the caret's line holds only blanks before the caret.
pub(in crate::app) fn on_empty_line(text: &str, caret: usize) -> bool {
    let before: Vec<char> = text.chars().take(caret).collect();
    before.iter().rev().take_while(|&&c| c != '\n').all(|c| c.is_whitespace())
}

/// True when something was typed after the text already handed over and
/// after the last RX mark. Blanks do not count.
fn has_new_text(text: &str, fed: usize) -> bool {
    let chars: Vec<char> = text.chars().collect();
    let after_mark = chars.iter().rposition(|&c| c == TX_RX_MARK).map_or(0, |i| i + 1);
    chars.iter().skip(after_mark.max(fed)).any(|c| !c.is_whitespace())
}

/// The text without the RX marks the modem has not reached yet.
fn drop_open_marks(text: &str, fed: usize) -> String {
    text.chars().enumerate().filter(|&(i, c)| i < fed || c != TX_RX_MARK).map(|(_, c)| c).collect()
}

/// True when transmit waits at the caret: transmit is on, the modem has
/// everything up to the caret, and real text (or an RX mark) waits after it.
pub(in crate::app) fn stalled(text: &str, caret: usize, fed: usize, tx_on: bool) -> bool {
    tx_on && fed >= caret && text.chars().skip(caret.max(fed)).any(|c| !c.is_whitespace())
}

/// The phase of the warning blink: on for half a second, off for half a
/// second. Asks for the next frame, so the blink keeps going.
pub(in crate::app) fn blink_on(ctx: &egui::Context) -> bool {
    ctx.request_repaint_after(std::time::Duration::from_millis(100));
    (ctx.input(|i| i.time) * 2.0) as i64 % 2 == 0
}

/// What the panel sends: the whole text, with [`TX_HOLD_MARK`] at the caret.
/// The modem may have everything before the mark. The mark is never put
/// before what the modem has already, and not at the end of the text, where
/// it would hold nothing back.
pub(in crate::app) fn released(text: &str, caret: usize, fed: usize) -> String {
    let at = caret.max(fed);
    let mut out = String::with_capacity(text.len() + 1);
    for (i, c) in text.chars().enumerate() {
        if i == at {
            out.push(TX_HOLD_MARK);
        }
        out.push(c);
    }
    out
}

/// Lay out the box text in its three colours.
///
/// The RX mark is drawn as one "R" on a coloured background. It stays one
/// character, so the caret and the green count still line up with the text.
/// `alarm` draws the held-back text in the warning colour instead of grey.
pub(in crate::app) fn layout_job(
    text: &str,
    fed: usize,
    caret: usize,
    alarm: bool,
    wrap: f32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap;
    let mono = egui::FontId::monospace(13.0);
    let mut run = String::new();
    let mut run_color = None;
    let flush = |job: &mut LayoutJob, run: &mut String, color: Option<Color32>| {
        if let Some(color) = color
            && !run.is_empty()
        {
            job.append(
                run,
                0.0,
                egui::TextFormat { font_id: mono.clone(), color, ..Default::default() },
            );
        }
        run.clear();
    };
    for (i, ch) in text.chars().enumerate() {
        let color = if i < fed {
            crate::theme::GREEN()
        } else if i < caret {
            crate::theme::TEXT_STRONG()
        } else if alarm {
            crate::theme::ALERT()
        } else {
            crate::theme::gray(110)
        };
        if ch == TX_RX_MARK {
            flush(&mut job, &mut run, run_color);
            run_color = None;
            // A sent mark is green like the text around it.
            let background = if i < fed { crate::theme::GREEN() } else { crate::theme::YELLOW() };
            job.append(
                "R",
                0.0,
                egui::TextFormat {
                    font_id: mono.clone(),
                    color: crate::theme::INK_ON_BRIGHT(),
                    background,
                    ..Default::default()
                },
            );
            continue;
        }
        if run_color != Some(color) {
            flush(&mut job, &mut run, run_color);
            run_color = Some(color);
        }
        run.push(ch);
    }
    flush(&mut job, &mut run, run_color);
    job
}

impl SdroxideApp {
    /// Call before the box is drawn. Returns the caret.
    ///
    /// When something other than typing changed the text (a message button,
    /// CALL CQ, CLEAR, Return), the caret goes to the end. Otherwise a caret
    /// left in the middle would hold back the new text.
    ///
    /// Ctrl+R in the box puts an RX mark at the caret. `fed` is how much of
    /// the text the modem has.
    pub(in crate::app) fn tx_box_begin(
        &mut self,
        ctx: &egui::Context,
        id: egui::Id,
        fed: usize,
    ) -> usize {
        if self.text_tx != self.text_tx_seen {
            set_caret(ctx, id, self.text_tx.chars().count());
            self.text_tx_seen = self.text_tx.clone();
        }
        if take_rx_key(ctx, id) {
            self.insert_rx_mark(ctx, id, fed);
        }
        caret(ctx, id, &self.text_tx)
    }

    /// Put an RX mark at the caret. Inside the green text it goes right after
    /// it, because that text cannot change any more.
    pub(in crate::app) fn insert_rx_mark(&mut self, ctx: &egui::Context, id: egui::Id, fed: usize) {
        let len = self.text_tx.chars().count();
        let at = caret(ctx, id, &self.text_tx).max(fed).min(len);
        let byte = self.text_tx.char_indices().nth(at).map_or(self.text_tx.len(), |(b, _)| b);
        self.text_tx.insert(byte, TX_RX_MARK);
        set_caret(ctx, id, at + 1);
        // Typed, in effect: the caret must stay behind the mark.
        self.text_tx_seen = self.text_tx.clone();
    }

    /// Return in the box. Call it before the box is built: a Return taken
    /// here does not reach the box as a line break.
    ///
    /// Only at the end of the text. In the middle, Return is a plain line
    /// break, so the operator can rearrange text that is not sent yet.
    /// Shift+Return is always a plain line break.
    ///
    /// - Send on Return: the line gets a line break and an RX mark, and
    ///   transmit starts. Without new text Return does nothing. While
    ///   transmit is on, RX marks not reached yet go away: the new line goes
    ///   out in the same transmission, which ends after it.
    /// - Live typing: Return on an empty last line puts an RX mark. So two
    ///   Returns after the last word end the transmission. Only when text was
    ///   typed since the last mark: otherwise there is nothing to end, and
    ///   Return is a plain line break.
    pub(in crate::app) fn tx_box_return(
        &mut self,
        ui: &egui::Ui,
        id: egui::Id,
        enabled: bool,
        caret: usize,
        fed: usize,
        tx_on: bool,
        cmds: &mut Vec<Command>,
    ) {
        if !enabled || !at_end(&self.text_tx, caret) {
            return;
        }
        if self.digi_cfg_edit.send_on_enter {
            if !crate::chrome::take_return(ui, id) || !has_new_text(&self.text_tx, fed) {
                return;
            }
            if tx_on {
                self.text_tx = drop_open_marks(&self.text_tx, fed);
            }
            if !self.text_tx.ends_with('\n') {
                self.text_tx.push('\n');
            }
            self.text_tx.push(TX_RX_MARK);
            let len = self.text_tx.chars().count();
            set_caret(ui.ctx(), id, len);
            self.text_tx_seen = self.text_tx.clone();
            self.text_tx_released = self.text_tx.clone();
            cmds.push(Command::DigiTxText(self.text_tx.clone()));
            cmds.push(Command::DigiTxActive(true));
        } else if on_empty_line(&self.text_tx, caret)
            && has_new_text(&self.text_tx, 0)
            && crate::chrome::take_return(ui, id)
        {
            self.insert_rx_mark(ui.ctx(), id, fed);
        }
    }

    /// The TX button: switch transmit on or off. Switching it on also sends
    /// the released text again. The engine may have dropped its copy, after a
    /// refused key-up or an abort, while the box still shows it unsent. Sent
    /// twice does no harm: the part the modem already has stays as it is.
    pub(in crate::app) fn tx_box_switch(&mut self, on: bool, cmds: &mut Vec<Command>) {
        if on {
            cmds.push(Command::DigiTxText(self.text_tx_released.clone()));
        }
        cmds.push(Command::DigiTxActive(on));
    }

    /// The RX chip beside CLEAR. It does what Ctrl+R does, for a screen
    /// without a keyboard.
    pub(in crate::app) fn rx_mark_chip(
        &mut self,
        ui: &mut egui::Ui,
        enabled: bool,
        id: egui::Id,
        fed: usize,
    ) {
        if tx_gated(ui, enabled, |ui| {
            crate::chrome::chip(ui, false, tr!("panels-rx-mark"))
                .on_hover_text(tr!("panels-rx-mark-hint"))
        })
        .clicked()
        {
            self.insert_rx_mark(ui.ctx(), id, fed);
        }
    }

    /// Undo an edit that touched the green text. The text and the caret go
    /// back to where they were, so the green text works as a stop: Backspace
    /// at its edge does nothing, and the caret does not move into it.
    pub(in crate::app) fn tx_box_undo(
        &mut self,
        ctx: &egui::Context,
        id: egui::Id,
        prev: String,
        caret: usize,
    ) {
        self.text_tx = prev;
        set_caret(ctx, id, caret);
    }

    /// Call after the box is drawn. Hands the text up to the caret to the
    /// modem when it changed. `drawn_caret` is the caret the colours were
    /// drawn with. If it has moved since, the box is drawn again.
    pub(in crate::app) fn tx_box_end(
        &mut self,
        ctx: &egui::Context,
        id: egui::Id,
        fed: usize,
        drawn_caret: usize,
        cmds: &mut Vec<Command>,
    ) {
        self.text_tx_seen = self.text_tx.clone();
        let caret = caret(ctx, id, &self.text_tx);
        if caret != drawn_caret {
            ctx.request_repaint();
        }
        let out = released(&self.text_tx, caret, fed);
        if out != self.text_tx_released {
            self.text_tx_released = out.clone();
            cmds.push(Command::DigiTxText(out));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_acts_only_at_the_end() {
        assert!(at_end("HELLO", 5));
        assert!(at_end("HELLO \n\u{12}", 5));
        assert!(!at_end("HELLO WORLD", 5));
    }

    #[test]
    fn an_empty_line_is_blank_up_to_the_caret() {
        assert!(on_empty_line("", 0));
        assert!(on_empty_line("HELLO\n", 6));
        assert!(on_empty_line("HELLO\n  ", 8));
        assert!(!on_empty_line("HELLO", 5));
        assert!(!on_empty_line("HELLO\n\u{12}", 7));
    }

    #[test]
    fn new_text_is_what_follows_the_sent_part_and_the_last_mark() {
        assert!(has_new_text("HELLO", 0));
        assert!(!has_new_text("HELLO\n", 5));
        assert!(!has_new_text("HELLO\n\u{12}", 0));
        assert!(has_new_text("HELLO\n\u{12}MORE", 0));
        assert!(!has_new_text("", 0));
    }

    #[test]
    fn an_rx_mark_needs_text_since_the_last_one() {
        // What Return on an empty line checks in live typing. Text already
        // sent counts too: two Returns after it end the transmission.
        assert!(has_new_text("HELLO\n", 0));
        // An empty box: nothing to end.
        assert!(!has_new_text("\n", 0));
        // A third Return after the mark: still nothing new.
        assert!(!has_new_text("HELLO\n\u{12}\n", 0));
    }

    #[test]
    fn a_line_added_while_sending_drops_the_open_mark() {
        // HELLO is on its way, its mark not reached yet.
        assert_eq!(drop_open_marks("HELLO\n\u{12}WORLD", 3), "HELLO\nWORLD");
        // A mark the modem has passed stays.
        assert_eq!(drop_open_marks("HELLO\n\u{12}WORLD", 7), "HELLO\n\u{12}WORLD");
    }

    #[test]
    fn released_text_stops_at_the_caret() {
        assert_eq!(released("HELLO WORLD", 5, 0), "HELLO\u{13} WORLD");
        assert_eq!(released("HELLO WORLD", 11, 0), "HELLO WORLD");
        assert_eq!(released("HELLO WORLD", 50, 0), "HELLO WORLD");
    }

    #[test]
    fn released_text_never_shrinks_below_what_the_modem_has() {
        assert_eq!(released("HELLO WORLD", 2, 7), "HELLO W\u{13}ORLD");
    }
}
