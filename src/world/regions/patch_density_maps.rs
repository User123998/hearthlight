//! Regional flora/patch density distribution maps keyed by `BlockPatchSpec::map_code`.

#![allow(dead_code)]

use crate::maths::noise::layers::{GridLayer2D, PaddedGrid2D, WarpedSimplexLayer};
use crate::world::config::{BLOCK_PATCHES_MAP_SCALE, DEFAULT_PATCHES, REGION_SIZE};
use std::collections::{HashMap, HashSet};

#[inline]
fn stable_patch_hash(code: &str) -> i64 {
    let mut h = 0x517C_C1B7_2722_0A95u64;
    for &b in code.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    (h & 0x7FFF_FFFF_FFFF_FFFF) as i64
}

pub struct PatchDensityMapsGenerator {
    layers: Vec<(&'static str, WarpedSimplexLayer)>,
}

impl PatchDensityMapsGenerator {
    pub fn new(seed: i64) -> Self {
        let mut seen = HashSet::new();
        let mut layers = Vec::new();
        let scale = BLOCK_PATCHES_MAP_SCALE as f32;

        for patch in DEFAULT_PATCHES {
            if let Some(code) = patch.map_code {
                if seen.insert(code) {
                    let layer_seed = seed.wrapping_add(9173).wrapping_add(stable_patch_hash(code));
                    layers.push((
                        code,
                        WarpedSimplexLayer::new(layer_seed, 2, 0.9, scale, 4000.0, -2500),
                    ));
                }
            }
        }

        Self { layers }
    }

    pub fn generate_region(
        &self,
        region_x: i32,
        region_z: i32,
    ) -> HashMap<&'static str, PaddedGrid2D> {
        let noise_size = REGION_SIZE / BLOCK_PATCHES_MAP_SCALE;
        let full_size = noise_size + 1;
        let x0 = region_x * noise_size;
        let z0 = region_z * noise_size;
        let side = full_size as usize;

        let mut out = HashMap::with_capacity(self.layers.len());
        for (code, layer) in &self.layers {
            let data = layer.gen_layer(x0, z0, side, side);
            out.insert(*code, PaddedGrid2D::from_bottom_right_padded(data, noise_size, 1));
        }
        out
    }
}
