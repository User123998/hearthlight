//! Multi-octave OpenSimplex noise with thresholded and fair domain-warp variants.

#![allow(dead_code)]

use super::super::primitives::SimplexOctave;

#[derive(Clone)]
pub struct SimplexNoise {
    pub octaves: Vec<SimplexOctave>,
    pub amplitudes: Vec<f64>,
    pub frequencies: Vec<f64>,
    seed: i64,
}

impl SimplexNoise {
    pub fn new(amplitudes: Vec<f64>, frequencies: Vec<f64>, seed: i64) -> Self {
        let count = amplitudes.len().min(frequencies.len());
        let octaves = (0..count)
            .map(|i| SimplexOctave::new(seed.wrapping_mul(65599).wrapping_add(i as i64)))
            .collect();
        Self {
            octaves,
            amplitudes: amplitudes[..count].to_vec(),
            frequencies: frequencies[..count].to_vec(),
            seed,
        }
    }

    /// Generates geometric octaves with `freq[i] = base_frequency * 2^i`, `amp[i] = persistence^i`.
    pub fn from_default_octaves(
        quantity_octaves: usize,
        base_frequency: f64,
        persistence: f64,
        seed: i64,
    ) -> Self {
        let mut frequencies = Vec::with_capacity(quantity_octaves);
        let mut amplitudes = Vec::with_capacity(quantity_octaves);
        for i in 0..quantity_octaves {
            frequencies.push(2.0f64.powi(i as i32) * base_frequency);
            amplitudes.push(persistence.powi(i as i32));
        }
        Self::new(amplitudes, frequencies, seed)
    }

    #[inline]
    pub fn noise_2d(&self, x: f64, y: f64) -> f64 {
        let mut value = 0.0;
        for i in 0..self.octaves.len() {
            let f = self.frequencies[i];
            value += self.octaves[i].evaluate_2d(x * f, y * f) * self.amplitudes[i];
        }
        value
    }

    /// Evaluates fair-warped 2D displacement vector across paired octave banks.
    pub fn noise_fair_warp_vector(warp_x: &Self, warp_y: &Self, x: f64, y: f64) -> (f64, f64) {
        let mut dist_x = 0.0;
        let mut dist_y = 0.0;
        let n = warp_x.amplitudes.len().min(warp_y.octaves.len());
        for i in 0..n {
            let f = warp_x.frequencies[i];
            let (dx, dy) = SimplexOctave::evaluate_fair_warp_vector(
                &warp_x.octaves[i],
                &warp_y.octaves[i],
                x * f,
                y * f,
            );
            dist_x += dx * warp_x.amplitudes[i];
            dist_y += dy * warp_x.amplitudes[i];
        }
        (dist_x, dist_y)
    }

    #[inline]
    pub fn noise_2d_with_thresholds(&self, x: f64, y: f64, thresholds: &[f64]) -> f64 {
        let mut value = 0.0;
        for i in 0..self.octaves.len() {
            let f = self.frequencies[i];
            let val = self.octaves[i].evaluate_2d(x * f, y * f) * self.amplitudes[i];
            let t = thresholds[i];
            value += if val > 0.0 {
                (val - t).max(0.0)
            } else {
                (val + t).min(0.0)
            };
        }
        value
    }

    #[inline]
    pub fn noise_2d_with_uniform_threshold(&self, x: f64, y: f64, threshold: f64) -> f64 {
        let mut value = 0.0;
        for i in 0..self.octaves.len() {
            let f = self.frequencies[i];
            let offset = threshold * self.amplitudes[i];
            let val = self.octaves[i].evaluate_2d(x * f, y * f) * self.amplitudes[i];
            value += if val > 0.0 {
                (val - offset).max(0.0)
            } else {
                (val + offset).min(0.0)
            };
        }
        value
    }

    #[inline]
    pub fn noise_3d(&self, x: f64, y: f64, z: f64) -> f64 {
        let mut value = 0.0;
        for i in 0..self.octaves.len() {
            let f = self.frequencies[i];
            value += self.octaves[i].evaluate_3d(x * f, y * f, z * f) * self.amplitudes[i];
        }
        value
    }

    #[inline]
    pub fn abs_noise_3d(&self, x: f64, y: f64, z: f64) -> f64 {
        let mut value = 0.0;
        for i in 0..self.octaves.len() {
            let f = self.frequencies[i];
            value += (self.octaves[i].evaluate_3d(x * f, y * f, z * f) * self.amplitudes[i]).abs();
        }
        value
    }
}
