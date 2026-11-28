//! Regional landform selection and sparse bilinear-blended weight field generation.

#![allow(dead_code)]

use super::climate_map::ClimateMapGenerator;
use crate::maths::noise::fields::NormalizedSimplex;
use crate::maths::noise::layers::WeightedIndexField2D;
use crate::maths::LcgRandom;
use crate::world::climate::Climate;
use crate::world::config::{
    WorldGenSettings, CLIMATE_MAP_SCALE, LANDFORMS, LANDFORM_MAP_SCALE, LANDFORM_PADDING,
    LANDFORM_SMOOTHING_RADIUS, NUM_LANDFORMS, REGION_SIZE,
};

pub struct LandformMapGenerator {
    seed: i64,
    scale: f32,
    wobble_x: NormalizedSimplex,
    wobble_z: NormalizedSimplex,
}

impl LandformMapGenerator {
    pub fn new(seed: i64, settings: &WorldGenSettings) -> Self {
        let lf_scale = LANDFORM_MAP_SCALE as f32 * settings.landform_scale.max(0.25);
        let wscale = 2.0 * lf_scale as f64;
        Self {
            seed: seed.wrapping_add(16),
            scale: lf_scale,
            wobble_x: NormalizedSimplex::from_default_octaves(
                2,
                1.0 / wscale,
                0.9,
                seed.wrapping_add(16 + 2),
            ),
            wobble_z: NormalizedSimplex::from_default_octaves(
                2,
                1.0 / wscale,
                0.9,
                seed.wrapping_add(16 + 1_231_296),
            ),
        }
    }

    pub fn generate_region(
        &self,
        region_x: i32,
        region_z: i32,
        climate: &ClimateMapGenerator,
    ) -> WeightedIndexField2D {
        let noise_size = REGION_SIZE / LANDFORM_MAP_SCALE;
        let full_size = noise_size + 2 * LANDFORM_PADDING;
        let x0 = region_x * noise_size - LANDFORM_PADDING;
        let z0 = region_z * noise_size - LANDFORM_PADDING;
        let wobble = self.scale as f64 * 1.5;

        let mut raw = vec![0i32; (full_size * full_size) as usize];
        let mut rng = LcgRandom::new(self.seed);
        let mut weights = [0.0f64; NUM_LANDFORMS];

        for x in 0..full_size {
            for z in 0..full_size {
                let wx = (x0 + x) as f64;
                let wz = (z0 + z) as f64;
                let ox = (wobble * self.wobble_x.noise_2d(wx, wz) * 1.2) as i32;
                let oz = (wobble * self.wobble_z.noise_2d(wx, wz) * 1.2) as i32;
                let final_x = x0 + x + ox;
                let final_z = z0 + z + oz;

                let c_val = climate.lerped_climate_at(
                    final_x as f64 / CLIMATE_MAP_SCALE as f64,
                    final_z as f64 / CLIMATE_MAP_SCALE as f64,
                );
                let rain = (c_val >> 8) & 0xFF;
                let temp =
                    Climate::get_scaled_adjusted_temperature((c_val >> 16) & 0xFF, 0) as f32;

                let xpos = (final_x as f32 / self.scale).floor() as i32;
                let zpos = (final_z as f32 / self.scale).floor() as i32;
                rng.init_position_seed_2d(xpos, zpos);

                let mut weight_sum = 0.0f64;
                for (i, lf) in LANDFORMS.iter().enumerate() {
                    let mut w = lf.weight as f64;
                    if lf.use_climate_map
                        && (rain < lf.min_rain
                            || rain > lf.max_rain
                            || temp < lf.min_temp
                            || temp > lf.max_temp)
                    {
                        w = 0.0;
                    }
                    weights[i] = w;
                    weight_sum += w;
                }

                let mut r = weight_sum * (rng.next_int_bounded(10000) as f64 / 10000.0);
                let mut chosen = 0i32;
                for (i, &w) in weights.iter().enumerate() {
                    r -= w;
                    if r <= 0.0 {
                        chosen = i as i32;
                        break;
                    }
                }
                raw[(z * full_size + x) as usize] = chosen;
            }
        }

        WeightedIndexField2D::new(
            &raw,
            full_size as usize,
            LANDFORM_SMOOTHING_RADIUS,
            LANDFORM_PADDING,
            LANDFORM_PADDING,
        )
    }
}
