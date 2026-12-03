//! The other station of the contact, in CW and the keyboard modes.
//!
//! These modes have no sequencer that knows the other station. So the operator
//! picks it from the received text. A click on a callsign makes it the DX
//! station. A right click on any word offers it as the DX call or as the name.
//! The message buttons send them as `{DX}` and `{NAME}`.
//!
//! The pick is screen state. It is not sent to the server, and each client
//! has its own.

use crate::i18n::tr;
use eframe::egui::text::CCursor;
use eframe::egui::{self, Color32, RichText};
use sdroxide_speech::text::phonetic::looks_like_callsign;

use crate::app::SdroxideApp;
use crate::app::logbook::LogEditForm;
use crate::time::now_unix;

/// The station being worked: its callsign and the name to call it by.
#[derive(Default)]
pub(in crate::app) struct DxPartner {
    pub(in crate::app) call: String,
    pub(in crate::app) name: String,
}

/// A word the operator picked in the received text.
pub(in crate::app) enum RxPick {
    Call(String),
    Name(String),
}

/// The received text, with clickable words.
///
/// It is still the label it replaces, so the text can be selected and copied
/// as before. A callsign under the mouse is underlined, and a click on it
/// picks it as DX. A right click on any word opens a small menu. There the
/// word can be taken as DX or as the name.
pub(in crate::app) fn rx_text(
    ui: &mut egui::Ui,
    text: &str,
    size: f32,
    color: Color32,
) -> Option<RxPick> {
    // The label is laid out here, not added. That way the galley is at hand
    // to find the word under the mouse. The rest is what `Label` does itself.
    let label = egui::Label::new(RichText::new(text).monospace().size(size).color(color))
        .wrap()
        .sense(egui::Sense::click());
    let (origin, galley, resp) = label.layout_in_ui(ui);
    if ui.is_rect_visible(resp.rect) {
        egui::text_selection::LabelSelectionState::label_text_selection(
            ui,
            &resp,
            origin,
            galley.clone(),
            color,
            egui::Stroke::NONE,
        );
    }

    let mut pick = None;
    let hovered = resp.hover_pos().and_then(|p| word_at(&galley, text, p - origin));
    if let Some((start, end, word)) = &hovered {
        if is_call(word) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            // Underline the word. A word broken over two rows is not
            // underlined. That is rare, and the click still works.
            let a = galley.pos_from_cursor(CCursor::new(*start));
            let b = galley.pos_from_cursor(CCursor::new(*end));
            if a.min.y == b.min.y {
                let y = origin.y + a.max.y - 1.0;
                ui.painter().hline(
                    (origin.x + a.min.x)..=(origin.x + b.min.x),
                    y,
                    egui::Stroke::new(1.0, color),
                );
            }
            if resp.clicked() {
                pick = Some(RxPick::Call(word.to_uppercase()));
            }
        }
    }

    // The menu stays open after the mouse moves on. So the word under the
    // mouse at the right click is kept in memory for it.
    let menu_id = resp.id.with("dx-word");
    if resp.secondary_clicked() {
        let word = hovered.map(|(_, _, w)| w).unwrap_or_default();
        ui.memory_mut(|m| m.data.insert_temp(menu_id, word));
    }
    resp.context_menu(|ui| {
        let word: String = ui.memory(|m| m.data.get_temp(menu_id)).unwrap_or_default();
        if word.is_empty() {
            ui.close();
            return;
        }
        let call = word.to_uppercase();
        if ui.button(tr!("dx-take-as-dx", word = call.as_str())).clicked() {
            pick = Some(RxPick::Call(call.clone()));
            ui.close();
        }
        if ui.button(tr!("dx-take-as-name", word = word.as_str())).clicked() {
            pick = Some(RxPick::Name(word.clone()));
            ui.close();
        }
    });
    pick
}

/// The word under `pos`, as its character range and its cleaned-up text.
///
/// Punctuation at the edges is cut off, so `dl1abc,` gives `dl1abc`. A `/`
/// inside the word stays, because `/P` belongs to the callsign. The range
/// covers the raw word.
fn word_at(galley: &egui::Galley, text: &str, pos: egui::Vec2) -> Option<(usize, usize, String)> {
    let at = char_at(galley, pos)?;
    let chars: Vec<char> = text.chars().collect();
    if chars.get(at).is_none_or(|c| c.is_whitespace()) {
        return None;
    }
    let mut start = at;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    let mut end = at + 1;
    while end < chars.len() && !chars[end].is_whitespace() {
        end += 1;
    }
    let raw: String = chars[start..end].iter().collect();
    let word = raw.trim_matches(|c: char| !c.is_alphanumeric());
    (!word.is_empty()).then(|| (start, end, word.to_string()))
}

/// The index of the character whose box holds `pos`.
///
/// The galley gives the gap between two characters nearest to `pos`. The
/// character is the one on the left or the right of that gap.
fn char_at(galley: &egui::Galley, pos: egui::Vec2) -> Option<usize> {
    let gap = galley.cursor_from_pos(pos).index.0;
    [gap.checked_sub(1), Some(gap)].into_iter().flatten().find(|&i| {
        let left = galley.pos_from_cursor(CCursor::new(i));
        let right = galley.pos_from_cursor(CCursor::new(i + 1));
        left.min.y == right.min.y
            && left.y_range().contains(pos.y)
            && (left.min.x..right.min.x).contains(&pos.x)
    })
}

/// Whether a word from the received text looks like a callsign.
///
/// PSK text often comes in small letters, so `dl1abc` counts too.
fn is_call(word: &str) -> bool {
    looks_like_callsign(word)
}

/// The DX station in the message row: call, name and a button to clear both.
///
/// With nothing picked, a grey `DX —` says that there is something to pick.
pub(in crate::app) fn dx_chip(ui: &mut egui::Ui, dx: &mut DxPartner) {
    if dx.call.is_empty() && dx.name.is_empty() {
        ui.label(RichText::new("DX —").size(11.0).color(crate::theme::gray(110)))
            .on_hover_text(tr!("dx-none-hint"));
        return;
    }
    let call = if dx.call.is_empty() { "—" } else { dx.call.as_str() };
    let mut text = format!("DX {call}");
    if !dx.name.is_empty() {
        text.push_str(" · ");
        text.push_str(&dx.name);
    }
    ui.label(RichText::new(text).size(11.0).strong().color(crate::theme::CYAN()))
        .on_hover_text(tr!("dx-hint"));
    if crate::chrome::chip(ui, false, "×").on_hover_text(tr!("dx-clear")).clicked() {
        *dx = DxPartner::default();
    }
}

impl SdroxideApp {
    /// Use a word the operator picked in the received text.
    pub(in crate::app) fn apply_rx_pick(&mut self, pick: RxPick) {
        match pick {
            RxPick::Call(call) => self.set_dx_call(call),
            RxPick::Name(name) => self.set_dx_name(name),
        }
    }

    /// Make `call` the DX station and open a log entry for it.
    ///
    /// This works like a click on a spot. The log entry gets the frequency,
    /// the mode and the call, and a lookup starts if auto-lookup is on.
    ///
    /// A new call clears the old name. Otherwise the last station's name
    /// would go out with the new call. The new name comes from the own log,
    /// if this station was worked before (see [`Self::logged_name`]).
    fn set_dx_call(&mut self, call: String) {
        if call != self.dx.call {
            self.dx.name = self.logged_name(&call).unwrap_or_default();
            self.dx.call = call.clone();
        }
        // A second click on the same call keeps the open entry and its edits.
        let open_for_call =
            self.log_edit.as_ref().is_some_and(|f| f.call.trim().eq_ignore_ascii_case(&call));
        if !open_for_call {
            let mode = self.state.rx[0].mode.label();
            let mut form = LogEditForm::new_entry(now_unix(), self.on_air_freq_hz(), mode);
            form.call = call.clone();
            form.name = self.dx.name.clone();
            self.log_edit = Some(form);
            self.queue_lookup(call);
        }
        self.show_logbook = true;
    }

    /// Set the name for `{NAME}`. The open log entry gets it too.
    ///
    /// The operator picked this name on purpose. So it replaces a name that
    /// is already in the entry, for example a long one from the lookup.
    fn set_dx_name(&mut self, name: String) {
        self.dx.name = name.clone();
        if let Some(f) = self.log_edit.as_mut() {
            let call = f.call.trim();
            if call.is_empty() || call.eq_ignore_ascii_case(&self.dx.call) {
                f.name = name;
            }
        }
    }

    /// The name from the last QSO with `call` in the own log.
    ///
    /// Only a name of one word is used. A lookup also fills the log with
    /// names, and those are often long: first name, family name, nickname.
    /// Nobody wants to send all of that. A single word is most likely the
    /// first name that the operator chose.
    fn logged_name(&self, call: &str) -> Option<String> {
        let rec = self
            .qso_log
            .iter()
            .filter(|q| q.call.eq_ignore_ascii_case(call))
            .max_by_key(|q| q.start_utc)?;
        let name = rec.name.trim();
        (!name.is_empty() && !name.contains(char::is_whitespace)).then(|| name.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_in_received_text_are_recognised() {
        for w in ["DL1ABC", "dl1abc", "OE3JJS/P", "DL/K1ABC", "9A1A", "K3LR"] {
            assert!(is_call(w), "{w} should be a call");
        }
        for w in ["CQ", "de", "599", "5NN", "73", "Hans", "TNX"] {
            assert!(!is_call(w), "{w} should not be a call");
        }
    }
}
