//! Deterministic diagnostic test pattern 2D grid layer.

#![allow(dead_code)]

use super::pipeline::GridLayer2D;

pub struct StripePatternLayer;

impl GridLayer2D for StripePatternLayer {
    fn gen_layer(&self, _x_coord: i32, z_coord: i32, size_x: usize, size_z: usize) -> Vec<i32> {
        let mut out = vec![0i32; size_x * size_z];
        for z in 0..size_z {
            let stripe = ((z_coord + z as i32).rem_euclid(20) <= 2) as i32 * 255;
            for x in 0..size_x {
                out[z * size_x + x] = stripe;
            }
        }
        out
    }
}
