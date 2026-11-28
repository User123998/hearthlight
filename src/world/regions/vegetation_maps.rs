//! Regional domain-warped vegetation (forest, shrub, flower) and shoreline beach fields.

#![allow(dead_code)]

use crate::maths::noise::fields::NormalizedSimplex;
use crate::maths::noise::layers::PaddedGrid2D;
use crate::maths::positive_mod;
use crate::world::config::{
    WorldGenSettings, BEACH_MAP_SCALE, FOREST_MAP_SCALE, REGION_SIZE, SHRUB_MAP_SCALE,
};

struct WarpedVegetationField {
    scale: i32,
    noise: NormalizedSimplex,
    wobble_x: NormalizedSimplex,
    wobble_z: NormalizedSimplex,
}

impl WarpedVegetationField {
    fn new(seed: i64, scale: i32) -> Self {
        let s = scale as f64;
        Self {
            scale,
            noise: NormalizedSimplex::new(
                vec![1.0, 0.9, 0.81],
                vec![1.0 / s, 3.0 / s, 9.0 / s],
                seed.wrapping_add(1),
            ),
            wobble_x: NormalizedSimplex::from_default_octaves(
                3,
                1.0 / 128.0,
                0.9,
                seed.wrapping_add(3),
            ),
            wobble_z: NormalizedSimplex::from_default_octaves(
                3,
                1.0 / 128.0,
                0.9,
                seed.wrapping_add(1 + 1_231_296),
            ),
        }
    }

    fn generate(
        &self,
        region_x: i32,
        region_z: i32,
        climate_map: &PaddedGrid2D,
        global_forestation: f32,
    ) -> PaddedGrid2D {
        let noise_size = REGION_SIZE / self.scale;
        let full_size = noise_size + 1;
        let x_coord = region_x * noise_size;
        let z_coord = region_z * noise_size;
        let wobble_int = self.scale as f64 / 3.0;
        let c_inner = climate_map.inner_size();
        let bias = global_forestation as f64 * 255.0;

        let mut data = vec![0i32; (full_size * full_size) as usize];
        for z in 0..full_size {
            for x in 0..full_size {
                let wx = (x_coord + x) as f64;
                let wz = (z_coord + z) as f64;
                let ox = (wobble_int * self.wobble_x.noise_2d(wx, wz)) as i32;
                let oz = (wobble_int * self.wobble_z.noise_2d(wx, wz)) as i32;
                let base_val = -100.0
                    + bias
                    + 600.0
                        * self
                            .noise
                            .noise_2d((x_coord + x + ox) as f64, (z_coord + z + oz) as f64);
                let cx = (x * c_inner) / noise_size;
                let cz = (z * c_inner) / noise_size;
                let c_val = climate_map.get_unpadded_int(cx, cz);
                let rain = ((c_val >> 8) & 0xFF) as f32;
                let temp = ((c_val >> 16) & 0xFF) as f32;
                let arid_penalty = (128.0 * (1.0 - (rain * temp) / 65025.0)).clamp(0.0, 128.0) as f64;
                data[(z * full_size + x) as usize] =
                    (base_val - arid_penalty).clamp(0.0, 255.0) as i32;
            }
        }

        PaddedGrid2D::from_bottom_right_padded(data, noise_size, 1)
    }
}

pub struct VegetationMapsGenerator {
    global_forestation: f32,
    forest: WarpedVegetationField,
    shrub: WarpedVegetationField,
    flower: WarpedVegetationField,
    beach_noise: NormalizedSimplex,
    beach_wobble_x: NormalizedSimplex,
    beach_wobble_z: NormalizedSimplex,
}

impl VegetationMapsGenerator {
    pub fn new(seed: i64, settings: &WorldGenSettings) -> Self {
        let beach_scale = BEACH_MAP_SCALE as f64;
        Self {
            global_forestation: settings.global_forestation,
            forest: WarpedVegetationField::new(seed.wrapping_add(2), FOREST_MAP_SCALE),
            shrub: WarpedVegetationField::new(seed.wrapping_add(109), SHRUB_MAP_SCALE),
            flower: WarpedVegetationField::new(seed.wrapping_add(223), FOREST_MAP_SCALE),
            beach_noise: NormalizedSimplex::from_default_octaves(
                6,
                1.0 / (beach_scale / 3.0),
                0.9,
                seed.wrapping_add(2274 + 12321),
            ),
            beach_wobble_x: NormalizedSimplex::from_default_octaves(
                4,
                1.0 / (beach_scale / 2.0),
                0.9,
                seed.wrapping_add(2273 + 986_876),
            ),
            beach_wobble_z: NormalizedSimplex::from_default_octaves(
                4,
                1.0 / (beach_scale / 2.0),
                0.9,
                seed.wrapping_add(2273 + 986_876 + 1_231_296),
            ),
        }
    }

    pub fn generate_forest_region(
        &self,
        region_x: i32,
        region_z: i32,
        climate_map: &PaddedGrid2D,
    ) -> PaddedGrid2D {
        self.forest
            .generate(region_x, region_z, climate_map, self.global_forestation)
    }

    pub fn generate_shrub_region(
        &self,
        region_x: i32,
        region_z: i32,
        climate_map: &PaddedGrid2D,
    ) -> PaddedGrid2D {
        self.shrub
            .generate(region_x, region_z, climate_map, self.global_forestation * 0.5)
    }

    pub fn generate_flower_region(
        &self,
        region_x: i32,
        region_z: i32,
        climate_map: &PaddedGrid2D,
    ) -> PaddedGrid2D {
        self.flower.generate(region_x, region_z, climate_map, 0.0)
    }

    pub fn generate_beach_region(&self, region_x: i32, region_z: i32) -> PaddedGrid2D {
        let noise_size = REGION_SIZE / BEACH_MAP_SCALE;
        let full_size = noise_size + 1;
        let x0 = region_x * noise_size;
        let z0 = region_z * noise_size;
        let beach_thresh = [0.2f64; 6];
        let wobble = (BEACH_MAP_SCALE as f32) / 2.0;
        let margin = wobble.ceil() as i32;
        let padded_size = full_size + 2 * margin;

        let mut raw = vec![0i32; (padded_size * padded_size) as usize];
        for z in 0..padded_size {
            for x in 0..padded_size {
                let v = 255.0
                    * self.beach_noise.noise_2d_with_thresholds(
                        (x0 - margin + x) as f64,
                        (z0 - margin + z) as f64,
                        &beach_thresh,
                    );
                raw[(z * padded_size + x) as usize] = v.clamp(0.0, 255.0) as i32;
            }
        }

        let mut data = vec![0i32; (full_size * full_size) as usize];
        for y in 0..full_size {
            for x in 0..full_size {
                let wx = (x0 + x + margin) as f64;
                let wy = (z0 + y + margin) as f64;
                let ox = (wobble as f64 * self.beach_wobble_x.noise_2d(wx, wy)) as i32;
                let oy = (wobble as f64 * self.beach_wobble_z.noise_2d(wx, wy)) as i32;
                let nx = positive_mod(x + ox + margin / 2, padded_size);
                let ny = positive_mod(y + oy + margin / 2, padded_size);
                data[(y * full_size + x) as usize] = raw[(ny * padded_size + nx) as usize];
            }
        }

        PaddedGrid2D::from_bottom_right_padded(data, noise_size, 1)
    }
}
