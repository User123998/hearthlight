//! 2D simplex grid layers: scalar normalized, custom-threshold raw simplex, and dual-channel packed.

#![allow(dead_code)]

use super::super::fields::{NormalizedSimplex, SimplexNoise};
use super::pipeline::GridLayer2D;

pub struct SimplexGridLayer {
    noise: NormalizedSimplex,
    multiplier: f64,
    thresholds: Option<Vec<f64>>,
}

impl SimplexGridLayer {
    pub fn new(seed: i64, octaves: usize, persistence: f64, scale: i32, multiplier: i32) -> Self {
        Self {
            noise: NormalizedSimplex::from_default_octaves(
                octaves,
                1.0 / scale.max(1) as f64,
                persistence,
                seed.wrapping_add(12321),
            ),
            multiplier: multiplier as f64,
            thresholds: None,
        }
    }

    pub fn with_thresholds(
        seed: i64,
        octaves: usize,
        persistence: f64,
        scale: i32,
        multiplier: i32,
        thresholds: Vec<f64>,
    ) -> Self {
        Self {
            noise: NormalizedSimplex::from_default_octaves(
                octaves,
                1.0 / scale.max(1) as f64,
                persistence,
                seed.wrapping_add(12321),
            ),
            multiplier: multiplier as f64,
            thresholds: Some(thresholds),
        }
    }

    pub fn gen_with_thresholds(
        &self,
        x_coord: i32,
        z_coord: i32,
        size_x: usize,
        size_z: usize,
        thresholds: &[f64],
    ) -> Vec<i32> {
        let mut out = vec![0i32; size_x * size_z];
        for z in 0..size_z {
            for x in 0..size_x {
                let v = self.multiplier
                    * self.noise.noise_2d_with_thresholds(
                        (x_coord + x as i32) as f64,
                        (z_coord + z as i32) as f64,
                        thresholds,
                    );
                out[z * size_x + x] = v.clamp(0.0, 255.0) as i32;
            }
        }
        out
    }
}

impl GridLayer2D for SimplexGridLayer {
    fn gen_layer(&self, x_coord: i32, z_coord: i32, size_x: usize, size_z: usize) -> Vec<i32> {
        if let Some(ref th) = self.thresholds {
            return self.gen_with_thresholds(x_coord, z_coord, size_x, size_z, th);
        }
        let mut out = vec![0i32; size_x * size_z];
        for z in 0..size_z {
            for x in 0..size_x {
                let v = self.multiplier
                    * self
                        .noise
                        .noise_2d((x_coord + x as i32) as f64, (z_coord + z as i32) as f64);
                out[z * size_x + x] = v.clamp(0.0, 255.0) as i32;
            }
        }
        out
    }
}

/// Per-octave custom-threshold raw simplex grid generator.
pub struct CustomSimplexGridLayer {
    noise: SimplexNoise,
    thresholds: Vec<f64>,
    pub clamp_min: f64,
    pub clamp_max: f64,
}

impl CustomSimplexGridLayer {
    pub fn new(
        seed: i64,
        amplitudes: Vec<f64>,
        frequencies: Vec<f64>,
        thresholds: Vec<f64>,
    ) -> Self {
        Self {
            noise: SimplexNoise::new(amplitudes, frequencies, seed.wrapping_add(12321)),
            thresholds,
            clamp_min: 0.0,
            clamp_max: 255.0,
        }
    }
}

impl GridLayer2D for CustomSimplexGridLayer {
    fn gen_layer(&self, x_coord: i32, z_coord: i32, size_x: usize, size_z: usize) -> Vec<i32> {
        let mut out = vec![0i32; size_x * size_z];
        for z in 0..size_z {
            for x in 0..size_x {
                let v = self.noise.noise_2d_with_thresholds(
                    (x_coord + x as i32) as f64,
                    (z_coord + z as i32) as f64,
                    &self.thresholds,
                );
                out[z * size_x + x] = v.clamp(self.clamp_min, self.clamp_max) as i32;
            }
        }
        out
    }
}

/// Dual-channel independent normalized simplex layer packed as `ch0 | (ch1 << 8)`.
pub struct DualChannelSimplexLayer {
    noise_x: NormalizedSimplex,
    noise_y: NormalizedSimplex,
    multiplier: f64,
}

impl DualChannelSimplexLayer {
    pub fn new(seed: i64, octaves: usize, persistence: f64, scale: i32, multiplier: i32) -> Self {
        let freq = 1.0 / scale.max(1) as f64;
        Self {
            noise_x: NormalizedSimplex::from_default_octaves(octaves, freq, persistence, seed),
            noise_y: NormalizedSimplex::from_default_octaves(
                octaves,
                freq,
                persistence,
                seed.wrapping_add(1232),
            ),
            multiplier: multiplier as f64,
        }
    }
}

impl GridLayer2D for DualChannelSimplexLayer {
    fn gen_layer(&self, x_coord: i32, z_coord: i32, size_x: usize, size_z: usize) -> Vec<i32> {
        let mut out = vec![0i32; size_x * size_z];
        for z in 0..size_z {
            for x in 0..size_x {
                let wx = (x_coord + x as i32) as f64;
                let wz = (z_coord + z as i32) as f64;
                let c0 = (self.multiplier * self.noise_x.noise_2d(wx, wz)).clamp(0.0, 255.0) as i32;
                let c1 = (self.multiplier * self.noise_y.noise_2d(wx, wz)).clamp(0.0, 255.0) as i32;
                out[z * size_x + x] = c0 | (c1 << 8);
            }
        }
        out
    }
}
