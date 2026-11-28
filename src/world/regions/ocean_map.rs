//! Regional oceanicity field generator with domain-warped continents,
//! guaranteed starting landmass near world origin, and separable smoothing.

#![allow(dead_code)]

use crate::maths::noise::fields::NormalizedSimplex;
use crate::maths::noise::layers::{PaddedGrid2D, SeparableBoxBlur};
use crate::maths::LcgRandom;
use crate::world::config::{WorldGenSettings, OCEAN_MAP_SCALE, OCEAN_PADDING, REGION_SIZE};

pub struct OceanMapGenerator {
    seed: i64,
    landcover: f64,
    wobble_intensity: f64,
    ocean_scale: f32,
    wobble_x: NormalizedSimplex,
    wobble_z: NormalizedSimplex,
}

impl OceanMapGenerator {
    pub fn new(seed: i64, settings: &WorldGenSettings) -> Self {
        let ocean_scale = (OCEAN_MAP_SCALE as f32 * settings.ocean_scale.max(0.25)) as f64;
        Self {
            seed: seed.wrapping_add(1873),
            landcover: (0.94 * settings.landcover as f64).clamp(0.05, 0.999),
            wobble_intensity: OCEAN_MAP_SCALE as f64,
            ocean_scale: ocean_scale as f32,
            wobble_x: NormalizedSimplex::from_default_octaves(
                3,
                1.0 / ocean_scale,
                0.9,
                seed.wrapping_add(1873 + 2),
            ),
            wobble_z: NormalizedSimplex::from_default_octaves(
                3,
                1.0 / ocean_scale,
                0.9,
                seed.wrapping_add(1873 + 1_231_296),
            ),
        }
    }

    pub fn generate_region(&self, region_x: i32, region_z: i32) -> PaddedGrid2D {
        let noise_size = REGION_SIZE / OCEAN_MAP_SCALE;
        let full_size = noise_size + 2 * OCEAN_PADDING;
        let x0 = region_x * noise_size - OCEAN_PADDING;
        let z0 = region_z * noise_size - OCEAN_PADDING;

        let mut data = vec![0i32; (full_size * full_size) as usize];
        let mut rng = LcgRandom::new(self.seed);

        for x in 0..full_size {
            for z in 0..full_size {
                let nx = x0 + x;
                let nz = z0 + z;
                let ox = (self.wobble_intensity * self.wobble_x.noise_2d(nx as f64, nz as f64)) as i32;
                let oz = (self.wobble_intensity * self.wobble_z.noise_2d(nx as f64, nz as f64)) as i32;
                let ux = nx + ox;
                let uz = nz + oz;
                let cell_x = (ux as f32 / self.ocean_scale).floor() as i32;
                let cell_z = (uz as f32 / self.ocean_scale).floor() as i32;
                rng.init_position_seed_2d(cell_x, cell_z);
                let mut oceanicity =
                    if (rng.next_int_bounded(10000) as f64 / 10000.0) < self.landcover {
                        0
                    } else {
                        255
                    };
                // Organic perturbed radius-5 starting landmass around origin (avoids square coastlines).
                let dist2 = (nx * nx + nz * nz) as f64;
                if dist2 <= 42.0 {
                    let radial_wobble =
                        12.0 * (self.wobble_x.noise_2d(nx as f64 * 0.25, nz as f64 * 0.25) - 0.5);
                    if dist2 <= 25.0 + radial_wobble {
                        oceanicity = 0;
                    }
                }
                data[(z * full_size + x) as usize] = oceanicity;
            }
        }

        let side = full_size as usize;
        SeparableBoxBlur::box_blur_horizontal(&mut data, 5, side, side);
        SeparableBoxBlur::box_blur_vertical(&mut data, 5, side, side);

        PaddedGrid2D::from_padded(data, noise_size, OCEAN_PADDING)
    }
}
