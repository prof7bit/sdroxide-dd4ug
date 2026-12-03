//! The transmit box shared by the text-mode, Hell and CW panels.
//!
//! The box sends text only up to the caret. Text after the caret is held
//! back, so the operator can type ahead or edit there. Three colours show
//! the state of each character:
//!
//! - green: handed to the modem. This cannot change any more.
//! - normal: before the caret, goes out next.
//! - grey: after the caret, held back.
//!
//! An RX mark ([`TX_RX_MARK`]) shows as an "R" on a yellow background.

use eframe::egui::{self, Color32, text::LayoutJob};
use sdroxide_types::{Command, TX_RX_MARK};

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

/// The text the modem may have: everything up to the caret, but never less
/// than what it has already.
pub(in crate::app) fn released(text: &str, caret: usize, fed: usize) -> String {
    text.chars().take(caret.max(fed)).collect()
}

/// Lay out the box text in its three colours.
///
/// The RX mark is drawn as one "R" on a coloured background. It stays one
/// character, so the caret and the green count still line up with the text.
pub(in crate::app) fn layout_job(text: &str, fed: usize, caret: usize, wrap: f32) -> LayoutJob {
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
    fn released_text_stops_at_the_caret() {
        assert_eq!(released("HELLO WORLD", 5, 0), "HELLO");
        assert_eq!(released("HELLO WORLD", 50, 0), "HELLO WORLD");
    }

    #[test]
    fn released_text_never_shrinks_below_what_the_modem_has() {
        assert_eq!(released("HELLO WORLD", 2, 7), "HELLO W");
    }
}
