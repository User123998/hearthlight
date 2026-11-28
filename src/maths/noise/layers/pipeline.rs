//! Composable 2D integer map synthesis trait.

#![allow(dead_code)]

use std::sync::Arc;

/// Any 2D spatial integer-field generator or filter transform.
pub trait GridLayer2D: Send + Sync {
    fn gen_layer(&self, x_coord: i32, z_coord: i32, size_x: usize, size_z: usize) -> Vec<i32>;
}

pub type SharedGridLayer = Arc<dyn GridLayer2D>;
