//! Asymmetric offset-clamped multi-octave simplex noise field.

#![allow(dead_code)]

use super::normalized::NormalizedSimplex;

#[derive(Clone)]
pub struct WeightedOctavedSimplex {
    base: NormalizedSimplex,
    offsets: Vec<f64>,
}

impl WeightedOctavedSimplex {
    pub fn new(
        offsets: Vec<f64>,
        input_amplitudes: Vec<f64>,
        frequencies: Vec<f64>,
        seed: i64,
    ) -> Self {
        Self {
            base: NormalizedSimplex::new(input_amplitudes, frequencies, seed),
            offsets,
        }
    }

    #[inline]
    pub fn noise_2d(&self, x: f64, y: f64) -> f64 {
        let mut value = 1.0;
        for i in 0..self.base.input_amplitudes.len() {
            let amp = self.base.input_amplitudes[i];
            let freq = self.base.frequencies[i];
            let off = self.offsets.get(i).copied().unwrap_or(0.0);
            let sample = self.base.octaves[i].evaluate_2d(x * freq, y * freq) * amp - off;
            value += sample.clamp(-amp, amp);
        }
        value * 0.5
    }

    #[inline]
    pub fn noise_3d(&self, x: f64, y: f64, z: f64) -> f64 {
        let mut value = 1.0;
        for i in 0..self.base.input_amplitudes.len() {
            let amp = self.base.input_amplitudes[i];
            let freq = self.base.frequencies[i];
            let sample = self.base.octaves[i].evaluate_3d(x * freq, y * freq, z * freq) * amp;
            value += sample.clamp(-amp, amp);
        }
        value * 0.5
    }
}
