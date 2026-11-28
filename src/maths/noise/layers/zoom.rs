//! Exact integer grid upscaling and seeded 2x stochastic fuzzy zoom layers.

#![allow(dead_code)]

use super::pipeline::{GridLayer2D, SharedGridLayer};
use super::spatial_rng::SpatialHashRng;
use std::sync::Arc;

pub struct ExactZoomLayer {
    parent: SharedGridLayer,
    zoom_level: usize,
}

impl ExactZoomLayer {
    pub fn new(parent: SharedGridLayer, zoom_level: usize) -> Self {
        Self {
            parent,
            zoom_level: zoom_level.max(1),
        }
    }
}

impl GridLayer2D for ExactZoomLayer {
    fn gen_layer(&self, x_coord: i32, z_coord: i32, size_x: usize, size_z: usize) -> Vec<i32> {
        let zoom = self.zoom_level;
        let zoom_i = zoom as i32;
        let px0 = x_coord.div_euclid(zoom_i) - 1;
        let pz0 = z_coord.div_euclid(zoom_i) - 1;
        let ox = x_coord.rem_euclid(zoom_i) as usize + zoom;
        let oz = z_coord.rem_euclid(zoom_i) as usize + zoom;
        let small_x = (ox + size_x + zoom - 1) / zoom;
        let small_z = (oz + size_z + zoom - 1) / zoom;
        let parent_ints = self.parent.gen_layer(px0, pz0, small_x, small_z);
        let full_w = small_x * zoom;
        let mut out = vec![0i32; size_x * size_z];
        for z in 0..size_z {
            let pz = (oz + z) / zoom;
            for x in 0..size_x {
                let px = (ox + x) / zoom;
                let val = parent_ints[pz * small_x + px];
                out[z * size_x + x] = val;
            }
        }
        let _ = full_w;
        out
    }
}

pub struct StochasticZoomLayer {
    rng_base: SpatialHashRng,
    parent: SharedGridLayer,
}

impl StochasticZoomLayer {
    pub fn new(seed: i64, parent: SharedGridLayer) -> Self {
        Self {
            rng_base: SpatialHashRng::new(seed),
            parent,
        }
    }

    pub fn magnify(seed: i64, parent: SharedGridLayer, zoom_levels: usize) -> SharedGridLayer {
        let mut layer = parent;
        for i in 0..zoom_levels {
            layer = Arc::new(Self::new(seed.wrapping_add(i as i64), layer));
        }
        layer
    }
}

impl GridLayer2D for StochasticZoomLayer {
    fn gen_layer(&self, x_pos: i32, z_pos: i32, size_x: usize, size_z: usize) -> Vec<i32> {
        let x_coord = x_pos >> 1;
        let z_coord = z_pos >> 1;
        let new_x_size = (size_x >> 1) + 2;
        let new_z_size = (size_z >> 1) + 2;
        let parent_ints = self
            .parent
            .gen_layer(x_coord, z_coord, new_x_size, new_z_size);
        let out_x_size = (new_x_size - 1) << 1;
        let out_z_size = (new_z_size - 1) << 1;
        let mut fuzzy = vec![0i32; out_x_size * out_z_size];
        let mut rng = self.rng_base;

        for z in 0..(new_z_size - 1) {
            let mut idx = (z << 1) * out_x_size;
            for x in 0..(new_x_size - 1) {
                rng.init_position_seed(x_coord + x as i32, z_coord + z as i32);
                let tl = parent_ints[x + z * new_x_size];
                let tr = parent_ints[x + 1 + z * new_x_size];
                let bl = parent_ints[x + (z + 1) * new_x_size];
                let br = parent_ints[x + 1 + (z + 1) * new_x_size];
                fuzzy[idx] = tl;
                let c1 = [tl, bl][rng.next_int(2) as usize];
                let c2 = [tl, tr][rng.next_int(2) as usize];
                let c3 = [tl, tr, bl, br][rng.next_int(4) as usize];
                fuzzy[idx + out_x_size] = c1;
                fuzzy[idx + 1] = c2;
                fuzzy[idx + 1 + out_x_size] = c3;
                idx += 2;
            }
        }

        let mut out = vec![0i32; size_x * size_z];
        let x_off = (x_pos & 1) as usize;
        let z_off = (z_pos & 1) as usize;
        for i in 0..size_z {
            let src = (i + z_off) * out_x_size + x_off;
            out[i * size_x..(i + 1) * size_x].copy_from_slice(&fuzzy[src..src + size_x]);
        }
        out
    }
}
