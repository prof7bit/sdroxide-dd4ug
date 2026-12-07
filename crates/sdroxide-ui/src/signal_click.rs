//! What a click on a signal does. All the rules are in this file.
//!
//! A signal can be clicked in three places: on the waterfall in a text mode,
//! on a skimmer box (CW, PSK, RTTY) and on an RSID box. The panadapter only
//! says what was clicked, as a [`SignalClick`]. The app then asks [`tuning`]
//! where the dial and the audio cursor must go. The app does this, not the
//! panadapter, because only the app knows the digital settings, for example
//! how wide a signal is.
//!
//! The rule in the text modes ([`is_text_mode`]): a click puts the clicked
//! signal under the audio cursor. If the signal fits between [`SAFE_LO_HZ`]
//! and [`SAFE_HI_HZ`] in the audio, only the cursor moves. If it does not fit,
//! the dial moves as far as needed, to a round 100 Hz. This is the same for
//! a click on the waterfall, on a skimmer box and on an RSID box.
//!
//! From any other mode, a click tunes the dial so the signal lands where the
//! new mode listens: CW on the sidetone pitch, RTTY on its standard tones,
//! the others about 1500 Hz above a round 100 Hz.

use eframe::egui;
use sdroxide_types::{DigiConfig, Mode, SkimmerKind};

/// Where the panadapter leaves a [`SignalClick`] for the app, in egui's
/// temporary data.
const CLICK_ID: &str = "sdroxide-signal-click";

/// The panadapter leaves a click here for the app.
pub fn leave(ctx: &egui::Context, click: SignalClick) {
    // In an `Option`, because egui wants a default value to take it out.
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(CLICK_ID), Some(click)));
}

/// The app takes the click the panadapter left, if there is one.
pub fn take(ctx: &egui::Context) -> Option<SignalClick> {
    ctx.data_mut(|d| d.remove_temp::<Option<SignalClick>>(egui::Id::new(CLICK_ID))).flatten()
}

/// A click on a signal, as the panadapter saw it.
#[derive(Clone, Debug, PartialEq)]
pub enum SignalClick {
    /// A click on the waterfall in a text mode, at `hz`.
    Waterfall { hz: f64 },
    /// A click on a CW, PSK or RTTY skimmer box.
    Skimmer { kind: SkimmerKind, hz: f64 },
    /// A click on an RSID box. `name` is fldigi's name of the mode.
    Rsid { name: String, hz: f64 },
}

/// The audio range a signal's outer edges must stay in. Not the receive
/// filter: the signal also goes out through the radio's SSB filter, and on
/// many radios (the Xiegu G90, for one) that passes only about 300 to 2700 Hz,
/// also in the data modes.
pub const SAFE_LO_HZ: f64 = 300.0;
pub const SAFE_HI_HZ: f64 = 2700.0;

/// The keyboard modes that keep their signal under a movable audio cursor.
/// Not [`Mode::is_text_modem`]: that one also has RTTY on FM, which sits on
/// the carrier and not in an SSB filter, and FSQ, and it does not have Hell.
pub fn is_text_mode(mode: Mode) -> bool {
    matches!(
        mode,
        Mode::Psk
            | Mode::Rtty
            | Mode::Olivia
            | Mode::Contestia
            | Mode::Thor
            | Mode::Mt63
            | Mode::Mfsk
            | Mode::DominoEx
            | Mode::Hell
    )
}

/// Where a click on a signal at `hz` puts the dial (`None`: it stays) and
/// the audio cursor. The radio is in `now` at `dial`, and the click asks for
/// `mode`. `own_af` is the operator's audio cursor at the moment, and
/// `cw_pitch` the sidetone pitch.
pub fn tuning(
    now: Mode,
    mode: Mode,
    cfg: &DigiConfig,
    hz: f64,
    dial: f64,
    own_af: Option<f32>,
    cw_pitch: f64,
) -> (Option<f64>, f64) {
    let lsb = now.is_lower_sideband_at(dial);
    if is_text_mode(now) && is_text_mode(mode) {
        // Fits as it is: only the cursor moves. Too close to an edge: tune
        // just far enough, to a round 100 Hz.
        let new_dial = keep_inside(signal_width_hz(mode, cfg), hz, dial, lsb);
        let d = new_dial.unwrap_or(dial);
        return (new_dial, if lsb { d - hz } else { hz - d });
    }
    // CW listens at the sidetone pitch and RTTY on its standard tones, so
    // their dial is exact. The others go about 1500 Hz above a dial on a
    // round 100 Hz.
    if mode == Mode::Cw {
        return (Some(hz - cw_pitch), cw_pitch);
    }
    match mode.standard_tone_offset_hz() {
        Some(standard) => {
            // Already in the mode, the operator's own offset stays.
            let af = f64::from(own_af.filter(|_| now == mode).unwrap_or(standard));
            (Some(hz - af), af)
        }
        None => {
            let d = ((hz - 1500.0) / 100.0).round() * 100.0;
            (Some(d), hz - d)
        }
    }
}

/// The dial to tune to, so that a signal `width` Hz wide at `hz` keeps its
/// edges between [`SAFE_LO_HZ`] and [`SAFE_HI_HZ`] in the audio. `None` if
/// they already are at the current `dial`. Otherwise the round 100 Hz closest
/// to the current dial that keeps them there.
fn keep_inside(width: f64, hz: f64, dial: f64, lsb: bool) -> Option<f64> {
    let half = width / 2.0;
    // Where the centre of the signal may be in the audio.
    let (min, max) = (SAFE_LO_HZ + half, SAFE_HI_HZ - half);
    let af = if lsb { dial - hz } else { hz - dial };
    if min <= max && (min..=max).contains(&af) {
        return None;
    }
    // The dials that put the centre there.
    let (lo, hi) = if min > max {
        // Wider than the window: the middle is the best there is.
        let mid = (SAFE_LO_HZ + SAFE_HI_HZ) / 2.0;
        let d = if lsb { hz + mid } else { hz - mid };
        (d, d)
    } else if lsb {
        (hz + min, hz + max)
    } else {
        (hz - max, hz - min)
    };
    // The round 100 Hz in that range closest to the current dial. If none
    // fits in the range, the round 100 Hz closest to its middle.
    let step = 100.0;
    let first = (lo / step).ceil() * step;
    let last = (hi / step).floor() * step;
    if first > last {
        return Some(((lo + hi) / 2.0 / step).round() * step);
    }
    Some((dial / step).round().clamp(first / step, last / step) * step)
}

/// About how wide a signal of `mode` is, with the current settings, in Hz.
fn signal_width_hz(mode: Mode, cfg: &DigiConfig) -> f64 {
    use sdroxide_types::PskCoded;
    match mode {
        Mode::Olivia | Mode::Contestia => f64::from(cfg.olivia_bw_hz),
        Mode::Mfsk => f64::from(cfg.mfsk_mode.bandwidth_hz()),
        Mode::Mt63 => f64::from(cfg.mt63_mode.bandwidth_hz()),
        Mode::DominoEx => f64::from(cfg.domino_mode.bandwidth_hz()),
        Mode::Thor => f64::from(cfg.thor_mode.bandwidth_hz()),
        Mode::Hell => cfg.hell_variant.bandwidth_hz(),
        Mode::Rtty => f64::from(cfg.rtty_shift_hz) + 2.0 * f64::from(cfg.rtty_baud),
        Mode::Psk if cfg.psk_coded != PskCoded::Off => cfg.psk_coded.bandwidth_hz(),
        Mode::Psk => 2.0 * cfg.psk_speed.baud(),
        _ => 500.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PITCH: f64 = 600.0;

    fn olivia(tones: u8, bw: f32) -> DigiConfig {
        DigiConfig { olivia_tones: tones, olivia_bw_hz: bw, ..DigiConfig::default() }
    }

    fn olivia_inside(cfg: &DigiConfig, hz: f64, dial: f64) -> Option<f64> {
        keep_inside(signal_width_hz(Mode::Olivia, cfg), hz, dial, false)
    }

    #[test]
    fn a_signal_well_inside_stays_where_it_is() {
        let cfg = olivia(8, 250.0);
        assert_eq!(olivia_inside(&cfg, 14_071_000.0, 14_070_000.0), None);
    }

    #[test]
    fn a_signal_near_an_edge_moves_to_a_round_100_hz() {
        // Olivia 8/250: the centre may be from 425 to 2575 Hz above the dial.
        let cfg = olivia(8, 250.0);
        // At 2650 Hz: the dial must come up at least 75 Hz, to 14 070 100.
        assert_eq!(olivia_inside(&cfg, 14_072_650.0, 14_070_000.0), Some(14_070_100.0));
        // At 380 Hz: the dial must go down at least 45 Hz, to 14 069 900.
        assert_eq!(olivia_inside(&cfg, 14_070_380.0, 14_070_000.0), Some(14_069_900.0));
    }

    #[test]
    fn a_signal_wider_than_the_window_goes_to_the_middle() {
        let cfg = olivia(32, 2500.0);
        assert_eq!(olivia_inside(&cfg, 14_071_000.0, 14_070_000.0), Some(14_069_500.0));
    }

    /// From PSK to Olivia only the cursor moves; the dial stays.
    #[test]
    fn a_text_mode_moves_only_the_cursor() {
        let cfg = olivia(8, 250.0);
        let t =
            tuning(Mode::Psk, Mode::Olivia, &cfg, 14_071_000.0, 14_070_000.0, Some(800.0), PITCH);
        assert_eq!(t, (None, 1000.0));
    }

    /// From PSK to RTTY only the cursor moves, as a click on the waterfall
    /// moves the RTTY tone pair.
    #[test]
    fn rtty_from_a_text_mode_moves_only_the_cursor() {
        let cfg = DigiConfig::default();
        let t = tuning(Mode::Psk, Mode::Rtty, &cfg, 14_071_200.0, 14_070_000.0, Some(800.0), PITCH);
        assert_eq!(t, (None, 1200.0));
    }

    /// From SSB to RTTY the dial moves, so the signal lands on the standard
    /// tones.
    #[test]
    fn rtty_from_ssb_lands_on_the_standard_tones() {
        let cfg = DigiConfig::default();
        let af = f64::from(sdroxide_types::RTTY_CENTER_HZ);
        let t = tuning(Mode::Usb, Mode::Rtty, &cfg, 14_081_000.0, 14_070_000.0, None, PITCH);
        assert_eq!(t, (Some(14_081_000.0 - af), af));
    }

    /// A click in PSK far beside the passband: the dial follows, so the
    /// signal is just inside 2700 Hz, on a round 100 Hz.
    #[test]
    fn a_click_beside_the_passband_tunes_the_dial() {
        let cfg = DigiConfig::default();
        let t = tuning(Mode::Psk, Mode::Psk, &cfg, 14_080_000.0, 14_070_000.0, Some(1000.0), PITCH);
        // PSK31 is about 63 Hz wide: the centre may be up to about 2668 Hz.
        // The round 100 Hz closest to the old dial is 14 077 400.
        assert_eq!(t, (Some(14_077_400.0), 2600.0));
        // Below the dial, the same: the centre must be at least about 332 Hz.
        let t = tuning(Mode::Psk, Mode::Psk, &cfg, 14_065_000.0, 14_070_000.0, Some(1000.0), PITCH);
        assert_eq!(t, (Some(14_064_600.0), 400.0));
    }

    /// Clicks at 2800 Hz and at 250 Hz are inside the receive filter, but
    /// outside what the radio's SSB filter sends well. The dial follows.
    #[test]
    fn a_click_near_the_edge_of_the_filter_tunes_the_dial() {
        let cfg = DigiConfig::default();
        let t = tuning(Mode::Psk, Mode::Psk, &cfg, 14_072_800.0, 14_070_000.0, Some(1000.0), PITCH);
        assert_eq!(t, (Some(14_070_200.0), 2600.0));
        let t = tuning(Mode::Psk, Mode::Psk, &cfg, 14_070_250.0, 14_070_000.0, Some(1000.0), PITCH);
        assert_eq!(t, (Some(14_069_900.0), 350.0));
    }

    /// On the lower sideband, the audio is below the dial.
    #[test]
    fn on_lsb_the_signal_is_below_the_dial() {
        let dial = 7_040_000.0;
        // 1000 Hz below the dial fits: the dial stays.
        assert_eq!(keep_inside(500.0, dial - 1000.0, dial, true), None);
        // 3000 Hz below does not: the dial goes down, so the centre of the
        // 500 Hz signal is at most 2450 Hz below it. That is 7 039 450 or
        // lower; the round 100 Hz closest to the old dial is 7 039 400.
        assert_eq!(keep_inside(500.0, dial - 3000.0, dial, true), Some(7_039_400.0));
    }

    /// A PSK skimmer box clicked in PSK follows the same rule as a click
    /// beside it on the waterfall.
    #[test]
    fn a_skimmer_box_in_its_own_mode_is_a_waterfall_click() {
        let cfg = DigiConfig::default();
        let t = tuning(Mode::Psk, Mode::Psk, &cfg, 14_071_000.0, 14_070_000.0, Some(1500.0), PITCH);
        assert_eq!(t, (None, 1000.0));
    }

    /// From SSB, a CW box tunes so the signal is on the sidetone pitch, and
    /// a PSK box puts the signal near 1500 Hz on a round 100 Hz dial.
    #[test]
    fn from_ssb_a_box_tunes_where_the_mode_listens() {
        let cfg = DigiConfig::default();
        let t = tuning(Mode::Usb, Mode::Cw, &cfg, 14_030_000.0, 14_020_000.0, None, PITCH);
        assert_eq!(t, (Some(14_030_000.0 - PITCH), PITCH));
        let t = tuning(Mode::Usb, Mode::Psk, &cfg, 14_070_520.0, 14_060_000.0, None, PITCH);
        assert_eq!(t, (Some(14_069_000.0), 1520.0));
    }
}
