//! Regional mineral ore density province maps (billboarded per deposit spec code)
//! using bilinear sub-cell lattices warped by continuous 3-octave simplex fields.

#![allow(dead_code)]

use crate::maths::noise::fields::NormalizedSimplex;
use crate::maths::noise::layers::{GridLayer2D, PaddedGrid2D, SimplexGridLayer};
use crate::maths::{bi_lerp_f32, positive_mod, LcgRandom};
use crate::world::config::{
    DEFAULT_DEPOSITS, DEPOSIT_VERTICAL_DISTORT_SCALE, ORE_MAP_SCALE, ORE_MAP_SUB_SCALE,
    ORE_MAP_WOBBLE_SCALE, REGION_SIZE,
};
use std::collections::HashMap;

#[inline]
fn stable_code_hash(code: &str) -> i64 {
    let mut h = 0x9E37_79B9_7F4A_7C15u64;
    for &b in code.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    }
    (h & 0x7FFF_FFFF_FFFF_FFFF) as i64
}

struct SingleOreMapGenerator {
    code: &'static str,
    layer_seed: i64,
    contrast_mul: f32,
    sub: f32,
    scale_mul: f32,
    wobble_x: NormalizedSimplex,
    wobble_z: NormalizedSimplex,
}

impl SingleOreMapGenerator {
    fn new(
        world_seed: i64,
        code: &'static str,
        scale_mul: f32,
        contrast_mul: f32,
        sub: f32,
    ) -> Self {
        let code_salt = stable_code_hash(code);
        let layer_seed = world_seed.wrapping_add(code_salt).wrapping_add(4129);
        let wobble_scale = (ORE_MAP_WOBBLE_SCALE as f32 * scale_mul.max(0.25)) as f64;
        Self {
            code,
            layer_seed,
            contrast_mul,
            sub,
            scale_mul: scale_mul.max(0.25),
            wobble_x: NormalizedSimplex::from_default_octaves(
                3,
                1.0 / wobble_scale,
                0.9,
                layer_seed.wrapping_add(7),
            ),
            wobble_z: NormalizedSimplex::from_default_octaves(
                3,
                1.0 / wobble_scale,
                0.9,
                layer_seed.wrapping_add(7 + 1_231_296),
            ),
        }
    }

    #[inline]
    fn sample_cell(&self, cx: i32, cz: i32) -> f32 {
        let mut rng = LcgRandom::new(self.layer_seed);
        rng.init_position_seed_2d(cx, cz);
        // Discrete ore province probability distribution (`NoiseOre`).
        let rnd = rng.next_int_bounded(256);
        if rnd < 1 {
            255.0
        } else if rnd < 30 {
            255.0
        } else if rnd < 105 {
            (75 + rng.next_int_bounded(100)) as f32
        } else if rnd < 190 {
            (20 + rng.next_int_bounded(20)) as f32
        } else {
            0.0
        }
    }

    fn generate_region(&self, region_x: i32, region_z: i32) -> PaddedGrid2D {
        let noise_size = REGION_SIZE / ORE_MAP_SCALE;
        let full_size = noise_size + 1;
        let x0 = region_x * noise_size;
        let z0 = region_z * noise_size;

        let intensity = (ORE_MAP_WOBBLE_SCALE as f32 * self.scale_mul) * 0.15;
        let margin = intensity.ceil() as i32;
        let padded_size = full_size + 2 * margin;
        let base_x = x0 - margin;
        let base_z = z0 - margin;

        let sub_scale = (ORE_MAP_SUB_SCALE as f32 * self.scale_mul) as f64;
        let c_start_x = (base_x as f64 / sub_scale).floor() as i32;
        let c_start_z = (base_z as f64 / sub_scale).floor() as i32;
        let c_end_x = ((base_x + padded_size) as f64 / sub_scale).ceil() as i32 + 1;
        let c_end_z = ((base_z + padded_size) as f64 / sub_scale).ceil() as i32 + 1;
        let cw = (c_end_x - c_start_x + 1) as usize;
        let ch = (c_end_z - c_start_z + 1) as usize;

        let mut cache = vec![0.0f32; cw * ch];
        for cz in 0..ch {
            for cx in 0..cw {
                cache[cz * cw + cx] = self.sample_cell(c_start_x + cx as i32, c_start_z + cz as i32);
            }
        }

        let mut raw = vec![0i32; (padded_size * padded_size) as usize];
        for z in 0..padded_size {
            for x in 0..padded_size {
                let fx_world = (base_x + x) as f64 / sub_scale - c_start_x as f64;
                let fz_world = (base_z + z) as f64 / sub_scale - c_start_z as f64;
                let ix = fx_world.floor() as usize;
                let iz = fz_world.floor() as usize;
                let lx = (fx_world - ix as f64) as f32;
                let lz = (fz_world - iz as f64) as f32;
                let idx = iz * cw + ix;
                let v = bi_lerp_f32(
                    cache[idx],
                    cache[idx + 1],
                    cache[idx + cw],
                    cache[idx + cw + 1],
                    lx,
                    lz,
                );
                let contrasted = (v - 128.0) * self.contrast_mul + 128.0 - self.sub;
                raw[(z * padded_size + x) as usize] = contrasted.clamp(0.0, 255.0) as i32;
            }
        }

        let mut data = vec![0i32; (full_size * full_size) as usize];
        for y in 0..full_size {
            for x in 0..full_size {
                let wx = (x0 + x + margin) as f64;
                let wy = (z0 + y + margin) as f64;
                let ox = (intensity as f64 * self.wobble_x.noise_2d(wx, wy)) as i32;
                let oy = (intensity as f64 * self.wobble_z.noise_2d(wx, wy)) as i32;
                let nx = positive_mod(x + ox + margin / 2, padded_size);
                let ny = positive_mod(y + oy + margin / 2, padded_size);
                data[(y * full_size + x) as usize] = raw[(ny * padded_size + nx) as usize];
            }
        }

        PaddedGrid2D::from_bottom_right_padded(data, noise_size, 1)
    }
}

pub struct OreMapsGenerator {
    generators: Vec<SingleOreMapGenerator>,
    distort_top: SimplexGridLayer,
    distort_bottom: SimplexGridLayer,
}

impl OreMapsGenerator {
    pub fn new(seed: i64) -> Self {
        let mut generators = Vec::new();
        for spec in DEFAULT_DEPOSITS {
            if spec.with_ore_map {
                generators.push(SingleOreMapGenerator::new(
                    seed,
                    spec.code,
                    spec.ore_map_scale,
                    spec.ore_map_contrast,
                    spec.ore_map_sub,
                ));
            }
        }
        Self {
            generators,
            distort_top: SimplexGridLayer::with_thresholds(
                seed.wrapping_add(1119),
                4,
                0.8,
                50,
                40,
                vec![0.1, 0.1, 0.1, 0.1],
            ),
            distort_bottom: SimplexGridLayer::with_thresholds(
                seed.wrapping_add(1120),
                4,
                0.8,
                50,
                40,
                vec![0.1, 0.1, 0.1, 0.1],
            ),
        }
    }

    pub fn generate_region(
        &self,
        region_x: i32,
        region_z: i32,
    ) -> HashMap<&'static str, PaddedGrid2D> {
        let mut out = HashMap::with_capacity(self.generators.len());
        for gen in &self.generators {
            out.insert(gen.code, gen.generate_region(region_x, region_z));
        }
        out
    }

    pub fn generate_vertical_distort(&self, region_x: i32, region_z: i32) -> (PaddedGrid2D, PaddedGrid2D) {
        let noise_size = REGION_SIZE / DEPOSIT_VERTICAL_DISTORT_SCALE;
        let pad = 2;
        let full_size = noise_size + 2 * pad;
        let x0 = region_x * noise_size - pad;
        let z0 = region_z * noise_size - pad;
        let top_data = self
            .distort_top
            .gen_layer(x0, z0, full_size as usize, full_size as usize);
        let bot_data = self
            .distort_bottom
            .gen_layer(x0, z0, full_size as usize, full_size as usize);
        (
            PaddedGrid2D::from_padded(top_data, noise_size, pad),
            PaddedGrid2D::from_padded(bot_data, noise_size, pad),
        )
    }
}
