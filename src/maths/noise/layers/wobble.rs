//! Domain-warping transform layer and self-warped scalar simplex layer.

#![allow(dead_code)]

use super::super::fields::NormalizedSimplex;
use super::pipeline::{GridLayer2D, SharedGridLayer};

/// Warps the coordinates sampled from a parent `GridLayer2D` using 2D simplex displacement fields.
pub struct DomainWarpTransform {
    parent: SharedGridLayer,
    noise_x: NormalizedSimplex,
    noise_y: NormalizedSimplex,
    intensity: f64,
}

impl DomainWarpTransform {
    pub fn new(
        seed: i64,
        parent: SharedGridLayer,
        octaves: usize,
        persistence: f32,
        scale: f32,
        intensity: f32,
    ) -> Self {
        let freq = 1.0 / scale.max(1e-4) as f64;
        let pers = persistence as f64;
        Self {
            parent,
            noise_x: NormalizedSimplex::from_default_octaves(octaves, freq, pers, seed),
            noise_y: NormalizedSimplex::from_default_octaves(
                octaves,
                freq,
                pers,
                seed.wrapping_add(1231296),
            ),
            intensity: intensity as f64,
        }
    }
}

impl GridLayer2D for DomainWarpTransform {
    fn gen_layer(&self, x_coord: i32, z_coord: i32, size_x: usize, size_z: usize) -> Vec<i32> {
        let margin = self.intensity.ceil().max(0.0) as i32;
        let m = margin as usize;
        let padded_w = size_x + 2 * m;
        let padded_h = size_z + 2 * m;
        let in_data = self
            .parent
            .gen_layer(x_coord - margin, z_coord - margin, padded_w, padded_h);
        let mut out = vec![0i32; size_x * size_z];
        let half_margin = margin / 2;
        let pw_i = padded_w as i32;
        let ph_i = padded_h as i32;

        for z in 0..size_z {
            for x in 0..size_x {
                let sx = (x_coord + x as i32 + margin) as f64;
                let sz = (z_coord + z as i32 + margin) as f64;
                let ox = (self.intensity * self.noise_x.noise_2d(sx, sz)) as i32;
                let oy = (self.intensity * self.noise_y.noise_2d(sx, sz)) as i32;
                let nx = (x as i32 + ox + half_margin).rem_euclid(pw_i) as usize;
                let ny = (z as i32 + oy + half_margin).rem_euclid(ph_i) as usize;
                out[z * size_x + x] = in_data[ny * padded_w + nx];
            }
        }
        out
    }
}

/// Self-contained domain-warped scalar noise layer output in `[0..=255]`.
pub struct WarpedSimplexLayer {
    noise: NormalizedSimplex,
    warp_x: NormalizedSimplex,
    warp_y: NormalizedSimplex,
    multiplier: f64,
    offset: f64,
    wobble_intensity: f64,
}

impl WarpedSimplexLayer {
    pub fn new(
        seed: i64,
        octaves: usize,
        persistence: f32,
        scale: f32,
        multiplier: f32,
        offset: i32,
    ) -> Self {
        let count = octaves.min(3);
        let mut freqs = vec![0.0; 3];
        let mut amps = vec![0.0; 3];
        for i in 0..count {
            freqs[i] = 3.0f64.powi(i as i32) / scale as f64;
            amps[i] = (persistence as f64).powi(i as i32);
        }
        Self {
            noise: NormalizedSimplex::new(amps, freqs, seed),
            warp_x: NormalizedSimplex::from_default_octaves(
                3,
                1.0 / 128.0,
                0.9,
                seed.wrapping_add(2),
            ),
            warp_y: NormalizedSimplex::from_default_octaves(
                3,
                1.0 / 128.0,
                0.9,
                seed.wrapping_add(1231296),
            ),
            multiplier: multiplier as f64,
            offset: offset as f64,
            wobble_intensity: scale as f64 / 3.0,
        }
    }
}

impl GridLayer2D for WarpedSimplexLayer {
    fn gen_layer(&self, x_coord: i32, z_coord: i32, size_x: usize, size_z: usize) -> Vec<i32> {
        let mut out = vec![0i32; size_x * size_z];
        for z in 0..size_z {
            for x in 0..size_x {
                let wx = (x_coord + x as i32) as f64;
                let wz = (z_coord + z as i32) as f64;
                let ox = (self.wobble_intensity * self.warp_x.noise_2d(wx, wz)) as i32;
                let oy = (self.wobble_intensity * self.warp_y.noise_2d(wx, wz)) as i32;
                let v = self.offset
                    + self.multiplier
                        * self
                            .noise
                            .noise_2d((x_coord + x as i32 + ox) as f64, (z_coord + z as i32 + oy) as f64);
                out[z * size_x + x] = v.clamp(0.0, 255.0) as i32;
            }
        }
        out
    }
}
