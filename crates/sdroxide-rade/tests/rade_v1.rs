//! What this build adds to the original's RADE: V1 next to V2, and an over
//! that gets out whole. Kept apart from `roundtrip.rs`, which is the
//! original's.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use num_complex::Complex32;
use sdroxide_rade::{
    MODEM_RATE, RX_REAL_SCALE, Rade, RadeVersion, RadeWorker, SPEECH_RATE, text_v1,
};

/// Deliberately not a real one.
const TEST_CALL: &str = "AA1ZZZZZ";
const AUDIO_RATE: f64 = 48_000.0;

/// The library allows one context per process, so these take turns.
static LOCK: Mutex<()> = Mutex::new(());
fn exclusive() -> MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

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
/// leaves in the transmit resampler's last block, on both versions, with the
/// transmit filter and without it, and a short silence must follow it.
#[test]
fn the_end_of_every_over_gets_out() {
    let _g = exclusive();
    /// 100 ms, give or take what the resampler's interpolation smears into it.
    const SILENCE: std::ops::RangeInclusive<usize> = 4_700..=4_900;
    let mic = mic();

    for version in [RadeVersion::V1, RadeVersion::V2] {
        for filter in [false, true] {
            let mut worker =
                RadeWorker::with_version(version, AUDIO_RATE, AUDIO_RATE).expect("worker");
            worker.set_callsign(TEST_CALL);
            worker.set_tx_filter(filter);
            // Overs of different lengths each leave a different remainder; the
            // same worker, so a leftover would also spoil the next one.
            let overs: Vec<Vec<f32>> =
                (0..6).map(|k| send(&mut worker, &mic[..3 * 48_000 + k * 5_760])).collect();
            drop(worker);

            for (k, mut modem) in overs.into_iter().enumerate() {
                let what = format!("{version:?}, over {k}, filter {filter}");
                let silence = modem.iter().rev().take_while(|s| s.abs() < 1e-4).count();
                assert!(SILENCE.contains(&silence), "{what}: {silence} samples of silence");
                modem.resize(modem.len() + AUDIO_RATE as usize / 2, 0.0);
                let mut down = Vec::new();
                sdroxide_dsp::MonoResampler::new(AUDIO_RATE, MODEM_RATE)
                    .expect("downsampler")
                    .push(&modem, &mut down);
                let mut rade = Rade::open_version(version).expect("open");
                let (mut feats, mut pos, mut ended, mut heard) = (Vec::new(), 0, false, None);
                while pos < down.len() {
                    let nin = rade.nin();
                    let mut blk = vec![Complex32::default(); nin];
                    for (dst, &src) in blk.iter_mut().zip(&down[pos..]) {
                        *dst = Complex32::new(src * RX_REAL_SCALE, 0.0);
                    }
                    pos += nin;
                    if rade.rx(&blk, &mut feats).expect("rx").has_eoo {
                        ended = true;
                        heard = heard.or_else(|| text_v1::decode(rade.eoo_bits()));
                    }
                }
                assert!(ended, "{what}: no End-of-Over frame");
                if version == RadeVersion::V1 {
                    assert_eq!(heard.as_deref(), Some(TEST_CALL), "{what}");
                }
            }
        }
    }
}

/// V1 end to end through the worker, both ways, with V2 opened before and
/// after it in the same process, as the panel's switch does it.
#[test]
fn a_v1_over_decodes_back_with_its_callsign() {
    let _g = exclusive();
    let mic = mic();
    assert_eq!(Rade::open().expect("V2").n_eoo_bits(), 0);

    let v1 = || RadeWorker::with_version(RadeVersion::V1, AUDIO_RATE, AUDIO_RATE).expect("worker");
    let mut worker = v1();
    worker.set_callsign(TEST_CALL);
    let mut modem = send(&mut worker, &mic);
    drop(worker);
    modem.resize(modem.len() + AUDIO_RATE as usize, 0.0);

    let mut worker = v1();
    let (mut speech, mut calls, mut synced) = (Vec::new(), Vec::new(), false);
    for chunk in modem.chunks(480) {
        // A second of ring; stay well inside it, and give the worker time.
        while worker.rx_free() < AUDIO_RATE as usize / 2 {
            std::thread::sleep(Duration::from_millis(1));
        }
        worker.push_rx(chunk);
        std::thread::sleep(Duration::from_millis(1));
        synced |= worker.stats().sync;
        worker.pop_rx(&mut speech);
        calls.extend(worker.poll_text());
    }
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(5));
        worker.pop_rx(&mut speech);
        calls.extend(worker.poll_text());
    }
    assert!(synced, "the V1 over never synced");
    assert!(speech.len() > mic.len() * 8 / 10, "too little speech decoded");
    assert!(speech.iter().any(|s| s.abs() > 0.05), "decoded speech is silent");
    assert!(worker.stats().eoo_count > 0, "the end-of-over frame was not detected");
    let calls: Vec<_> = calls.iter().map(|c| c.call.as_str()).collect();
    assert_eq!(calls, [TEST_CALL], "one callsign per over");
    drop(worker);

    drop(Rade::open().expect("V2 after V1"));
}
