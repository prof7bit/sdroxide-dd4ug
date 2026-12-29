//! A narrow bandpass for the transmit audio.
//!
//! RADE V2 has a filter of its own, but a wide one, 300 to 2700 Hz. A sideband
//! transmitter passes much of what is left beside the carriers on to the
//! neighbours, so this narrows it to little more than the carriers.
//!
//! The filter is linear phase, which the OFDM carriers need, and works on the
//! real audio at the modem rate.

use crate::MODEM_RATE;

/// Odd, so that the delay is a whole number of samples. At 8 kHz this gives
/// about 60 dB of stop band with a transition [`TRANSITION_HZ`] wide.
const TAPS: usize = 195;
const TRANSITION_HZ: f64 = 150.0;
/// The Kaiser window's shape for 60 dB.
const KAISER_BETA: f64 = 0.1102 * (60.0 - 8.7);
/// The flat part of the passband, 100 Hz or a little more beyond the outermost
/// carriers at 1062.5 and 1875 Hz.
const FLAT_HZ: (f64, f64) = (950.0, 2000.0);

pub(crate) struct TxFilter {
    taps: Vec<f32>,
    /// The last [`TAPS`] input samples, written twice over so that they can
    /// always be read as one slice.
    history: Vec<f32>,
    at: usize,
}

impl TxFilter {
    pub(crate) fn new() -> TxFilter {
        // The -6 dB points lie half a transition outside the flat part.
        let (lo, hi) = (FLAT_HZ.0 - TRANSITION_HZ / 2.0, FLAT_HZ.1 + TRANSITION_HZ / 2.0);
        let half_width = (hi - lo) / 2.0 / MODEM_RATE;
        let centre = (hi + lo) / 2.0 / MODEM_RATE;
        let mid = (TAPS / 2) as f64;

        // A windowed-sinc lowpass of half the width ...
        let lowpass: Vec<f64> = (0..TAPS)
            .map(|i| {
                let n = i as f64 - mid;
                let x = std::f64::consts::TAU * half_width * n;
                let sinc = if n == 0.0 { 1.0 } else { x.sin() / x };
                let r = n / mid;
                sinc * bessel_i0(KAISER_BETA * (1.0 - r * r).sqrt())
            })
            .collect();
        // ... with unit gain, moved up to the middle of the band. Twice the
        // gain, because the shift halves it.
        let sum: f64 = lowpass.iter().sum();
        let taps = lowpass
            .iter()
            .enumerate()
            .map(|(i, &h)| {
                let phase = std::f64::consts::TAU * centre * (i as f64 - mid);
                (2.0 * h / sum * phase.cos()) as f32
            })
            .collect();
        TxFilter { taps, history: vec![0.0; 2 * TAPS], at: 0 }
    }

    /// Forget what went through, ready for a new over.
    pub(crate) fn reset(&mut self) {
        self.history.fill(0.0);
        self.at = 0;
    }

    /// How many samples of silence push the last of the signal out.
    pub(crate) fn tail_len(&self) -> usize {
        TAPS - 1
    }

    /// Filter in place. The output runs 12 ms behind the input.
    pub(crate) fn process(&mut self, audio: &mut [f32]) {
        for s in audio.iter_mut() {
            self.history[self.at] = *s;
            self.history[self.at + TAPS] = *s;
            self.at = (self.at + 1) % TAPS;
            // Oldest first. The taps are the same read either way round.
            *s = self.history[self.at..self.at + TAPS]
                .iter()
                .zip(&self.taps)
                .map(|(x, h)| x * h)
                .sum();
        }
    }
}

/// The modified Bessel function of the first kind, order zero.
fn bessel_i0(x: f64) -> f64 {
    let (mut term, mut sum) = (1.0, 1.0);
    for k in 1..40 {
        term *= (x / (2.0 * k as f64)).powi(2);
        sum += term;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The level coming out for a steady tone going in, in dB.
    fn gain_db(hz: f64) -> f64 {
        let mut f = TxFilter::new();
        let mut x: Vec<f32> = (0..4_000)
            .map(|n| 0.1 * (std::f64::consts::TAU * hz * n as f64 / MODEM_RATE).sin() as f32)
            .collect();
        f.process(&mut x);
        // Past the filling of the filter.
        let settled = &x[f.tail_len()..];
        let rms = (settled.iter().map(|&s| (s as f64).powi(2)).sum::<f64>() / settled.len() as f64)
            .sqrt();
        20.0 * (rms / (0.1 / std::f64::consts::SQRT_2)).log10()
    }

    #[test]
    fn carriers_pass_flat_and_the_neighbours_are_stopped() {
        let (first, last) = (1062.5, 1875.0);
        for hz in [first, (first + last) / 2.0, last] {
            let g = gain_db(hz);
            assert!(g.abs() < 0.1, "{g:.2} dB at carrier {hz} Hz");
        }
        for hz in [first - 300.0, last + 300.0] {
            let g = gain_db(hz);
            assert!(g < -55.0, "only {g:.1} dB at {hz} Hz");
        }
    }

    #[test]
    fn the_tail_brings_out_what_the_delay_held_back() {
        let mut f = TxFilter::new();
        let mut x = vec![0.0f32; 10];
        x[9] = 0.4;
        f.process(&mut x);
        let mut tail = vec![0.0f32; f.tail_len()];
        f.process(&mut tail);
        // The impulse comes out half the filter's length later.
        let peak = (0..tail.len()).max_by(|&a, &b| tail[a].abs().total_cmp(&tail[b].abs()));
        assert_eq!(peak, Some(TAPS / 2 - 1));
        // And reset leaves nothing behind.
        f.reset();
        let mut silence = vec![0.0f32; TAPS];
        f.process(&mut silence);
        assert!(silence.iter().all(|&s| s == 0.0));
    }
}
