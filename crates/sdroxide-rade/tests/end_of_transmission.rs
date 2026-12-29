//! An over gets out whole, to the end of its End-of-Over frame.

use std::path::PathBuf;
use std::time::Duration;

use num_complex::Complex32;
use sdroxide_rade::{MODEM_RATE, RX_REAL_SCALE, Rade, RadeWorker, SPEECH_RATE};

/// Deliberately not a real one.
const TEST_CALL: &str = "AA1ZZZZZ";
const AUDIO_RATE: f64 = 48_000.0;

/// A speech sample at the engine's rate, as a microphone delivers it.
fn mic() -> Vec<f32> {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../vendor/rade_c/wav/david_vk5dgr.wav");
    let mut r = hound::WavReader::open(&path).expect("sample");
    assert_eq!(r.spec().sample_rate as f64, SPEECH_RATE);
    let speech: Vec<f32> = r.samples::<i16>().map(|s| s.unwrap() as f32 / 32768.0).collect();
    let mut mic = Vec::new();
    sdroxide_dsp::MonoResampler::new(SPEECH_RATE, AUDIO_RATE)
        .expect("upsampler")
        .push(&speech, &mut mic);
    mic
}

/// One over through the worker: microphone in, modulated audio out.
fn send(worker: &mut RadeWorker, mic: &[f32]) -> Vec<f32> {
    worker.set_tx(true);
    // One sample at a time: a longer buffer can come back with silence in the
    // middle while the worker is still writing.
    let (mut one, mut modem) = ([0.0f32; 1], Vec::new());
    for chunk in mic.chunks(480) {
        while worker.tx_pending() > 4_800 {
            while worker.pop_tx(&mut one) == 1 {
                modem.push(one[0]);
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        worker.push_mic(chunk);
    }
    worker.set_tx(false);
    for _ in 0..1_000 {
        while worker.pop_tx(&mut one) == 1 {
            modem.push(one[0]);
        }
        if worker.tx_drained() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(worker.tx_drained(), "transmit never drained after releasing");
    modem
}

/// The End-of-Over frame must get out whole, whatever the length of the over
/// leaves in the transmit resampler's last block, with the transmit filter and
/// without it, and a short silence must follow it.
#[test]
fn the_end_of_every_over_gets_out() {
    /// 100 ms, give or take what the resampler's interpolation smears into it.
    const SILENCE: std::ops::RangeInclusive<usize> = 4_700..=4_900;
    let mic = mic();

    for filter in [false, true] {
        let mut worker = RadeWorker::new(AUDIO_RATE, AUDIO_RATE).expect("worker");
        worker.set_callsign(TEST_CALL);
        worker.set_tx_filter(filter);
        // Overs of different lengths each leave a different remainder; the
        // same worker, so a leftover would also spoil the next one.
        let overs: Vec<Vec<f32>> =
            (0..6).map(|k| send(&mut worker, &mic[..3 * 48_000 + k * 5_760])).collect();
        drop(worker);

        for (k, mut modem) in overs.into_iter().enumerate() {
            let what = format!("over {k}, filter {filter}");
            let silence = modem.iter().rev().take_while(|s| s.abs() < 1e-4).count();
            assert!(SILENCE.contains(&silence), "{what}: {silence} samples of silence");
            modem.resize(modem.len() + AUDIO_RATE as usize / 2, 0.0);
            let mut down = Vec::new();
            sdroxide_dsp::MonoResampler::new(AUDIO_RATE, MODEM_RATE)
                .expect("downsampler")
                .push(&modem, &mut down);
            let mut rade = Rade::open().expect("open");
            let (mut feats, mut pos, mut ended) = (Vec::new(), 0, false);
            while pos < down.len() {
                let nin = rade.nin();
                let mut blk = vec![Complex32::default(); nin];
                for (dst, &src) in blk.iter_mut().zip(&down[pos..]) {
                    *dst = Complex32::new(src * RX_REAL_SCALE, 0.0);
                }
                pos += nin;
                ended |= rade.rx(&blk, &mut feats).expect("rx").has_eoo;
            }
            assert!(ended, "{what}: no End-of-Over frame");
        }
    }
}
