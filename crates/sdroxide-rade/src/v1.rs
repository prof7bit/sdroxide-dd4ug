//! What RADE V1 needs beyond V2: its callsign travels in the End-of-Over
//! frame, not alongside the speech. See [`crate::text_v1`] for the coding.

use crate::{Rade, RadeError, sys, text_v1};

impl Rade {
    /// Soft-decision bits carried by an End-of-Over frame. Zero on V2.
    pub fn n_eoo_bits(&self) -> usize {
        self.eoo_rx.len()
    }

    /// The End-of-Over bits, valid right after a [`Rade::rx`] that reported
    /// `has_eoo`. Empty on V2.
    pub fn eoo_bits(&self) -> &[f32] {
        &self.eoo_rx
    }

    /// Set the bits the next [`Rade::tx_eoo`] will carry. `bits` must be
    /// [`Rade::n_eoo_bits`] long; build it with [`text_v1::encode`].
    ///
    /// Set it on every V1 over, even for an empty callsign. Without it the
    /// frame is all zero, and the far end misses the known sequence it
    /// estimates its noise from.
    pub fn set_tx_eoo_bits(&mut self, bits: &[f32]) -> Result<(), RadeError> {
        if bits.len() != self.n_eoo_bits() {
            return Err(RadeError::BadLength { want: self.n_eoo_bits(), got: bits.len() });
        }
        // Safety: the C side copies exactly `n_eoo_bits` floats out of `bits`
        // and keeps no pointer to it.
        unsafe { sys::rade_tx_set_eoo_bits(self.r, bits.as_ptr() as *mut f32) };
        Ok(())
    }
}

/// The V1 callsign channel, as the worker drives it.
pub(crate) struct EooText {
    /// Our callsign as End-of-Over bits, encoded when it changes.
    tx: Vec<f32>,
}

impl EooText {
    /// `None` on V2, which has no such channel.
    pub(crate) fn new(rade: &Rade) -> Option<EooText> {
        (rade.n_eoo_bits() > 0).then(|| {
            let mut t = EooText { tx: vec![0.0; rade.n_eoo_bits()] };
            t.set("");
            t
        })
    }

    pub(crate) fn set(&mut self, call: &str) {
        text_v1::encode(call, &mut self.tx);
    }

    /// Put our callsign into the End-of-Over frame about to go out.
    pub(crate) fn load(&self, rade: &mut Rade) -> Result<(), RadeError> {
        rade.set_tx_eoo_bits(&self.tx)
    }

    /// The callsign in the End-of-Over frame just received.
    pub(crate) fn heard(&self, rade: &Rade) -> Option<String> {
        text_v1::decode(rade.eoo_bits())
    }
}
