//! Tanh-normalized [0, 1] coherent simplex noise with fast uncertainty-pruned 3D column sampling.

#![allow(dead_code)]

use super::super::primitives::simplex_octave::MAX_VALUE_2D;
use super::super::primitives::SimplexOctave;

const VALUE_MULTIPLIER: f64 = 1.2;

#[inline]
fn apply_thresholding(value: f64, threshold: f64) -> f64 {
    if value > 0.0 {
        (value - threshold).max(0.0)
    } else {
        (value + threshold).min(0.0)
    }
}

#[derive(Clone)]
pub struct NormalizedSimplex {
    pub scaled_amplitudes_2d: Vec<f64>,
    pub scaled_amplitudes_3d: Vec<f64>,
    pub input_amplitudes: Vec<f64>,
    pub frequencies: Vec<f64>,
    pub octaves: Vec<SimplexOctave>,
}

impl NormalizedSimplex {
    pub fn new(input_amplitudes: Vec<f64>, frequencies: Vec<f64>, seed: i64) -> Self {
        let count = input_amplitudes.len().min(frequencies.len());
        let input_amplitudes = input_amplitudes[..count].to_vec();
        let frequencies = frequencies[..count].to_vec();
        let octaves = (0..count)
            .map(|i| SimplexOctave::new(seed.wrapping_mul(65599).wrapping_add(i as i64)))
            .collect();
        let (scaled_amplitudes_2d, scaled_amplitudes_3d) =
            Self::calculate_amplitudes(&input_amplitudes);
        Self {
            scaled_amplitudes_2d,
            scaled_amplitudes_3d,
            input_amplitudes,
            frequencies,
            octaves,
        }
    }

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

    fn calculate_amplitudes(input_amplitudes: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let mut norm_3d = 0.0;
        let mut norm_2d = 0.0;
        for (i, &amp) in input_amplitudes.iter().enumerate() {
            norm_3d += amp * 0.64f64.powi((i + 1) as i32);
            norm_2d += amp * 0.73f64.powi((i + 1) as i32);
        }
        let s2d = input_amplitudes.iter().map(|&a| a / norm_2d).collect();
        let s3d = input_amplitudes.iter().map(|&a| a / norm_3d).collect();
        (s2d, s3d)
    }

    #[inline]
    pub fn noise_value_curve(value: f64) -> f64 {
        value.tanh() * 0.5 + 0.5
    }

    #[inline]
    pub fn noise_value_curve_inverse(value: f64) -> f64 {
        if value <= 0.0 {
            return f64::NEG_INFINITY;
        }
        if value >= 1.0 {
            return f64::INFINITY;
        }
        0.5 * (value / (1.0 - value)).ln()
    }

    #[inline]
    pub fn noise_2d(&self, x: f64, y: f64) -> f64 {
        let mut value = 0.0;
        for i in 0..self.octaves.len() {
            let f = self.frequencies[i];
            value += VALUE_MULTIPLIER
                * self.octaves[i].evaluate_2d(x * f, y * f)
                * self.scaled_amplitudes_2d[i];
        }
        Self::noise_value_curve(value)
    }

    #[inline]
    pub fn noise_2d_with_thresholds(&self, x: f64, y: f64, thresholds: &[f64]) -> f64 {
        let mut value = 0.0;
        for i in 0..self.octaves.len() {
            let f = self.frequencies[i];
            let val = self.octaves[i].evaluate_2d(x * f, y * f) * self.scaled_amplitudes_2d[i];
            value += VALUE_MULTIPLIER * apply_thresholding(val, thresholds[i]);
        }
        Self::noise_value_curve(value)
    }

    #[inline]
    pub fn noise_3d(&self, x: f64, y: f64, z: f64) -> f64 {
        let mut value = 0.0;
        for i in 0..self.octaves.len() {
            let f = self.frequencies[i];
            value += VALUE_MULTIPLIER
                * self.octaves[i].evaluate_3d(x * f, y * f, z * f)
                * self.scaled_amplitudes_3d[i];
        }
        Self::noise_value_curve(value)
    }

    #[inline]
    pub fn noise_3d_with_amplitudes(&self, x: f64, y: f64, z: f64, amplitudes: &[f64]) -> f64 {
        let mut value = 0.0;
        for i in 0..self.octaves.len() {
            let f = self.frequencies[i];
            value += VALUE_MULTIPLIER
                * self.octaves[i].evaluate_3d(x * f, y * f, z * f)
                * amplitudes[i];
        }
        Self::noise_value_curve(value)
    }

    #[inline]
    pub fn noise_3d_with_thresholds(
        &self,
        x: f64,
        y: f64,
        z: f64,
        amplitudes: &[f64],
        thresholds: &[f64],
    ) -> f64 {
        let mut value = 0.0;
        for i in 0..self.octaves.len() {
            let f = self.frequencies[i];
            let val = self.octaves[i].evaluate_3d(x * f, y * f, z * f) * amplitudes[i];
            value += VALUE_MULTIPLIER * apply_thresholding(val, thresholds[i]);
        }
        Self::noise_value_curve(value)
    }

    pub fn for_column(
        &self,
        relative_y_frequency: f64,
        amplitudes: &[f64],
        thresholds: &[f64],
        noise_x: f64,
        noise_z: f64,
    ) -> NormalizedColumnSampler<'_> {
        NormalizedColumnSampler::new(
            self,
            relative_y_frequency,
            amplitudes,
            thresholds,
            noise_x,
            noise_z,
        )
    }
}

struct NormalizedOctaveEntry<'a> {
    octave: &'a SimplexOctave,
    x: f64,
    frequency_y: f64,
    z: f64,
    amplitude: f64,
    threshold: f64,
    stop_bound: f64,
}

/// Fast column-coherent evaluator for `NormalizedSimplex` ordered by remaining uncertainty bound.
pub struct NormalizedColumnSampler<'a> {
    entries: Vec<NormalizedOctaveEntry<'a>>,
    pub uncurved_bound: f64,
    pub bound_min: f64,
    pub bound_max: f64,
}

impl<'a> NormalizedColumnSampler<'a> {
    pub fn new(
        source: &'a NormalizedSimplex,
        relative_y_frequency: f64,
        amplitudes: &[f64],
        thresholds: &[f64],
        noise_x: f64,
        noise_z: f64,
    ) -> Self {
        let num = source.frequencies.len();
        let mut max_values = vec![0.0; num];
        let mut order = Vec::with_capacity(num);
        let mut bound = 0.0;
        for i in (0..num).rev() {
            let mv = (amplitudes[i].abs() - thresholds[i]).max(0.0)
                * 1.1845758506756423
                * (1.0 / (MAX_VALUE_2D / 0.8659203889141831)); // exact 1.1845758506756423 factor
            max_values[i] = mv;
            bound += mv;
            if mv != 0.0 {
                order.push(i);
                let mut j = order.len() - 1;
                while j > 0 && max_values[order[j]] > max_values[order[j - 1]] {
                    order.swap(j, j - 1);
                    j -= 1;
                }
            }
        }
        let n_used = order.len();
        let mut entries = Vec::with_capacity(n_used);
        let mut stop_bounds = vec![0.0; n_used];
        let mut uncertainty_sum = 0.0;
        for j in (0..n_used).rev() {
            uncertainty_sum += max_values[order[j]];
            stop_bounds[j] = uncertainty_sum;
        }
        for (j, &idx) in order.iter().enumerate() {
            let freq = source.frequencies[idx];
            entries.push(NormalizedOctaveEntry {
                octave: &source.octaves[idx],
                x: noise_x * freq,
                z: noise_z * freq,
                frequency_y: freq * relative_y_frequency,
                amplitude: amplitudes[idx] * VALUE_MULTIPLIER,
                threshold: thresholds[idx] * VALUE_MULTIPLIER,
                stop_bound: stop_bounds[j],
            });
        }
        Self {
            entries,
            uncurved_bound: bound,
            bound_min: NormalizedSimplex::noise_value_curve(-bound),
            bound_max: NormalizedSimplex::noise_value_curve(bound),
        }
    }

    pub fn noise_sign(&self, y: f64, inverse_curved_thresholder: f64) -> f64 {
        let mut value = inverse_curved_thresholder;
        for entry in &self.entries {
            if value >= entry.stop_bound || value <= -entry.stop_bound {
                break;
            }
            let nv = entry
                .octave
                .evaluate_3d(entry.x, y * entry.frequency_y, entry.z)
                * entry.amplitude;
            value += apply_thresholding(nv, entry.threshold);
        }
        value
    }

    pub fn noise(&self, y: f64) -> f64 {
        let mut value = 0.0;
        for entry in &self.entries {
            let nv = entry
                .octave
                .evaluate_3d(entry.x, y * entry.frequency_y, entry.z)
                * entry.amplitude;
            value += apply_thresholding(nv, entry.threshold);
        }
        NormalizedSimplex::noise_value_curve(value)
    }
}
