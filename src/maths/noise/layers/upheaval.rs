//! High-pass clipped tectonic uplift intensity scalar grid layer.

#![allow(dead_code)]

use super::super::fields::NormalizedSimplex;
use super::pipeline::GridLayer2D;

pub struct UpliftMaskLayer {
    noise: NormalizedSimplex,
    noise_offset: f64,
    multiplier: f64,
    offset: f64,
}

impl UpliftMaskLayer {
    pub fn new(seed: i64, commonness: f32, scale: f32, multiplier: f32, offset: i32) -> Self {
        let s = scale.max(1.0) as f64;
        let noise = NormalizedSimplex::new(
            vec![1.0, 0.5, 0.25, 0.15],
            vec![0.5 / s, 1.0 / s, 2.0 / s, 4.0 / s],
            seed.wrapping_add(1685),
        );
        Self {
            noise,
            noise_offset: 1.0 - commonness as f64,
            multiplier: multiplier as f64,
            offset: offset as f64,
        }
    }
}

impl GridLayer2D for UpliftMaskLayer {
    fn gen_layer(&self, x_coord: i32, z_coord: i32, size_x: usize, size_z: usize) -> Vec<i32> {
        let mut out = vec![0i32; size_x * size_z];
        let out_span = self.offset + self.multiplier;
        for z in 0..size_z {
            for x in 0..size_x {
                let lowres = ((self
                    .noise
                    .noise_2d((x_coord + x as i32) as f64, (z_coord + z as i32) as f64)
                    - self.noise_offset)
                    * 15.0)
                    .clamp(0.0, 1.0);
                out[z * size_x + x] = (lowres * out_span).clamp(0.0, 255.0) as i32;
            }
        }
        out
    }
}
