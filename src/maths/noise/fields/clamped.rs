//! Clamped [0, 1] 2D simplex field centered around `0.5 + offset`.

#![allow(dead_code)]

use super::super::primitives::SimplexOctave;

#[derive(Clone)]
pub struct ClampedSimplex {
    pub octaves: Vec<SimplexOctave>,
    pub amplitudes: Vec<f64>,
    pub frequencies: Vec<f64>,
}

impl ClampedSimplex {
    pub fn new(amplitudes: Vec<f64>, frequencies: Vec<f64>, seed: i64) -> Self {
        let count = amplitudes.len().min(frequencies.len());
        let octaves = (0..count)
            .map(|i| SimplexOctave::new(seed.wrapping_mul(65599).wrapping_add(i as i64)))
            .collect();
        Self {
            octaves,
            amplitudes: amplitudes[..count].to_vec(),
            frequencies: frequencies[..count].to_vec(),
        }
    }

    #[inline]
    pub fn noise(&self, x: f64, y: f64, offset: f64) -> f64 {
        let mut value = 1.0;
        for i in 0..self.octaves.len() {
            value += self.octaves[i].evaluate_2d(x * self.frequencies[i], y * self.frequencies[i])
                * self.amplitudes[i];
        }
        (value / 2.0 + offset).clamp(0.0, 1.0)
    }
}
