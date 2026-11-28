//! Smooth-thresholded 3D fractal simplex terrain noise with vertical extrapolation pruning.

#![allow(dead_code)]

use super::super::primitives::gradient_lattice_3d::{GradientLattice3d, MAX_Y_SLOPE_IMPROVED_XZ};
use crate::maths::{smooth_max_f64, smooth_min_f64};

const VALUE_MULTIPLIER: f64 = 1.1845758506756423;
const THRESHOLD_RESCALE: f64 = 1.0130208203346036;
const AMP_FREQ_SMOOTHING: f64 = 3.5;

#[inline]
fn apply_thresholding(value: f64, threshold: f64, smoothing_factor: f64) -> f64 {
    if smoothing_factor <= 0.0 {
        return (value - threshold).max(0.0) + (value + threshold).min(0.0);
    }
    smooth_max_f64(0.0, value - threshold, smoothing_factor)
        + smooth_min_f64(0.0, value + threshold, smoothing_factor)
}

#[derive(Clone)]
pub struct FractalSimplexNoise {
    pub scaled_amplitudes_2d: Vec<f64>,
    pub scaled_amplitudes_3d: Vec<f64>,
    pub input_amplitudes: Vec<f64>,
    pub frequencies: Vec<f64>,
    pub octave_seeds: Vec<i64>,
}

impl FractalSimplexNoise {
    pub fn new(input_amplitudes: Vec<f64>, frequencies: Vec<f64>, seed: i64) -> Self {
        let count = input_amplitudes.len().min(frequencies.len());
        let input_amplitudes = input_amplitudes[..count].to_vec();
        let frequencies = frequencies[..count].to_vec();
        let octave_seeds = (0..count)
            .map(|i| seed.wrapping_mul(65599).wrapping_add(i as i64))
            .collect();
        let (scaled_amplitudes_2d, scaled_amplitudes_3d) =
            Self::calculate_amplitudes(&input_amplitudes);
        Self {
            scaled_amplitudes_2d,
            scaled_amplitudes_3d,
            input_amplitudes,
            frequencies,
            octave_seeds,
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
        value / (1.0 + value * value).sqrt() * 0.5 + 0.5
    }

    #[inline]
    pub fn noise_value_curve_inverse(value: f64) -> f64 {
        if value <= 0.0 {
            return f64::NEG_INFINITY;
        }
        if value >= 1.0 {
            return f64::INFINITY;
        }
        let v = value * 2.0 - 1.0;
        v / (1.0 - v * v).sqrt()
    }

    #[inline]
    pub fn noise_3d(&self, x: f64, y: f64, z: f64, amplitudes: &[f64], thresholds: &[f64]) -> f64 {
        let mut value = 0.0;
        for i in 0..self.scaled_amplitudes_3d.len() {
            let freq = self.frequencies[i];
            let val = GradientLattice3d::evaluate_improved_xz(
                self.octave_seeds[i],
                x * freq,
                y * freq,
                z * freq,
            ) as f64
                * amplitudes[i];
            let smoothing = amplitudes[i] * freq * AMP_FREQ_SMOOTHING;
            value += VALUE_MULTIPLIER * apply_thresholding(val, thresholds[i] * THRESHOLD_RESCALE, smoothing);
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
    ) -> FractalColumnSampler {
        FractalColumnSampler::new(
            self,
            relative_y_frequency,
            amplitudes,
            thresholds,
            noise_x,
            noise_z,
        )
    }
}

struct FractalOctaveEntry {
    seed: i64,
    x: f64,
    frequency_y: f64,
    z: f64,
    amplitude: f64,
    threshold: f64,
    smoothing_factor: f64,
    stop_bound: f64,
}

#[derive(Clone, Copy)]
struct PastEvaluation {
    value: f64,
    y: f64,
}

/// Fast stateful column evaluator exploiting vertical gradient Lipschitz bounds and octave ordering.
pub struct FractalColumnSampler {
    entries: Vec<FractalOctaveEntry>,
    past_evaluations: Vec<PastEvaluation>,
    pub uncurved_bound: f64,
    pub bound_min: f64,
    pub bound_max: f64,
}

impl FractalColumnSampler {
    pub fn new(
        source: &FractalSimplexNoise,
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
            let mv = (amplitudes[i].abs() - thresholds[i]).max(0.0) * VALUE_MULTIPLIER;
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
        let mut stop_bounds = vec![0.0; n_used];
        let mut uncertainty_sum = 0.0;
        for j in (0..n_used).rev() {
            uncertainty_sum += max_values[order[j]];
            stop_bounds[j] = uncertainty_sum;
        }
        let mut entries = Vec::with_capacity(n_used);
        let mut past_evaluations = Vec::with_capacity(n_used);
        for (j, &idx) in order.iter().enumerate() {
            let freq = source.frequencies[idx];
            entries.push(FractalOctaveEntry {
                seed: source.octave_seeds[idx],
                x: noise_x * freq,
                z: noise_z * freq,
                frequency_y: freq * relative_y_frequency,
                amplitude: amplitudes[idx] * VALUE_MULTIPLIER,
                threshold: thresholds[idx] * 1.2,
                smoothing_factor: amplitudes[idx] * freq * AMP_FREQ_SMOOTHING,
                stop_bound: stop_bounds[j],
            });
            past_evaluations.push(PastEvaluation {
                value: 0.0,
                y: f64::NAN,
            });
        }
        Self {
            entries,
            past_evaluations,
            uncurved_bound: bound,
            bound_min: FractalSimplexNoise::noise_value_curve(-bound),
            bound_max: FractalSimplexNoise::noise_value_curve(bound),
        }
    }

    pub fn noise_sign(&mut self, y: f64, inverse_curved_thresholder: f64) -> f64 {
        let mut value_min = inverse_curved_thresholder;
        let mut value_max = inverse_curved_thresholder;
        for (j, entry) in self.entries.iter().enumerate() {
            if !(value_max <= 0.0) && !(value_min >= 0.0) {
                break;
            }
            if value_min >= entry.stop_bound {
                return value_min;
            }
            if value_max <= -entry.stop_bound {
                return value_max;
            }
            let past = self.past_evaluations[j];
            if past.y.is_nan() {
                break;
            }
            let eval_y = y * entry.frequency_y;
            let delta_y = (past.y - eval_y).abs();
            value_min += apply_thresholding(
                (past.value - delta_y * MAX_Y_SLOPE_IMPROVED_XZ).max(-1.0) * entry.amplitude,
                entry.threshold,
                entry.smoothing_factor,
            );
            value_max += apply_thresholding(
                (past.value + delta_y * MAX_Y_SLOPE_IMPROVED_XZ).min(1.0) * entry.amplitude,
                entry.threshold,
                entry.smoothing_factor,
            );
        }

        let mut value = inverse_curved_thresholder;
        for (i, entry) in self.entries.iter().enumerate() {
            if value >= entry.stop_bound || value <= -entry.stop_bound {
                break;
            }
            let eval_y = y * entry.frequency_y;
            let nv = GradientLattice3d::evaluate_improved_xz(entry.seed, entry.x, eval_y, entry.z)
                as f64;
            self.past_evaluations[i] = PastEvaluation { value: nv, y: eval_y };
            value += apply_thresholding(
                nv * entry.amplitude,
                entry.threshold,
                entry.smoothing_factor,
            );
        }
        value
    }

    pub fn noise(&self, y: f64) -> f64 {
        let mut value = 0.0;
        for entry in &self.entries {
            let nv = GradientLattice3d::evaluate_improved_xz(
                entry.seed,
                entry.x,
                y * entry.frequency_y,
                entry.z,
            ) as f64
                * entry.amplitude;
            value += apply_thresholding(nv, entry.threshold, entry.smoothing_factor);
        }
        FractalSimplexNoise::noise_value_curve(value)
    }
}
