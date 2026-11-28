//! Continuous latitude-banded and warped 2D climate field generation
//! encoding unscaled temperature (bits 16..23), rainfall (bits 8..15), and geologic activity (bits 0..7).

#![allow(dead_code)]

use crate::maths::noise::fields::NormalizedSimplex;
use crate::maths::noise::layers::PaddedGrid2D;
use crate::maths::{bi_serp_rgb_color, clamp_i32, positive_mod, LcgRandom};
use crate::world::climate::Climate;
use crate::world::config::{
    WorldGenSettings, CLIMATE_MAP_SCALE, CLIMATE_PADDING, CLIMATE_SUB_SCALE, CLIMATE_WOBBLE_SCALE,
    REGION_SIZE,
};

pub struct ClimateMapGenerator {
    seed: i64,
    realistic: bool,
    half_range: f64,
    z_offset: f64,
    temp_mul: f32,
    rain_mul: f32,
    geologic_activity_inv: f32,
    wobble_x: NormalizedSimplex,
    wobble_z: NormalizedSimplex,
}

impl ClimateMapGenerator {
    pub fn new(seed: i64, settings: &WorldGenSettings) -> Self {
        let mut rng = LcgRandom::new(seed.wrapping_add(1));
        rng.init_position_seed_2d(0, 0);
        let half_range = (settings.polar_equator_distance.max(1000) as f64)
            / (CLIMATE_MAP_SCALE as f64)
            / (CLIMATE_SUB_SCALE as f64);
        let min_temp = Climate::descale_temperature(6.0);
        let max_temp = Climate::descale_temperature(14.0);
        let rnd_temp = (min_temp + rng.next_int_bounded(max_temp - min_temp + 1)) as f64;
        let z_per_deg = half_range / 255.0;
        let z_offset = rnd_temp * z_per_deg;

        let scale = CLIMATE_WOBBLE_SCALE as f64;
        let activity = settings.geologic_activity.max(0.005);

        Self {
            seed: seed.wrapping_add(1),
            realistic: settings.realistic_climate,
            half_range,
            z_offset,
            temp_mul: settings.global_temperature,
            rain_mul: settings.global_precipitation,
            geologic_activity_inv: 1.0 / activity,
            wobble_x: NormalizedSimplex::from_default_octaves(
                6,
                1.0 / scale,
                0.7,
                seed.wrapping_add(3),
            ),
            wobble_z: NormalizedSimplex::from_default_octaves(
                6,
                1.0 / scale,
                0.7,
                seed.wrapping_add(3 + 1_231_296),
            ),
        }
    }

    #[inline]
    fn random_climate_with_rng(&self, rng: &mut LcgRandom, pos_x: i32, pos_z: i32) -> i32 {
        rng.init_position_seed_2d(pos_x, pos_z);

        let temp = if self.realistic {
            let temp_rnd = rng.next_int_bounded(51) - 35;
            let p = self.half_range;
            let z = pos_z as f64 + self.z_offset;
            let wrapped = ((z.abs().rem_euclid(2.0 * p)) - p).abs();
            let lat_temp = (255.0 / p * (p - wrapped)) as i32;
            clamp_i32(((lat_temp + temp_rnd) as f32 * self.temp_mul) as i32, 0, 255)
        } else {
            let patchy = rng.next_int_bounded(256) as f32 * self.temp_mul;
            clamp_i32(patchy as i32, 0, 255)
        };

        let rain = ((rng.next_int_bounded(256) as f32) * self.rain_mul).clamp(0.0, 255.0) as i32;
        let geo = ((((rng.next_int_bounded(256) as f32) / 255.0).powf(self.geologic_activity_inv)
            * 255.0)
            .clamp(0.0, 255.0)) as i32;

        (temp << 16) + (rain << 8) + geo
    }

    #[inline]
    pub fn random_climate(&self, pos_x: i32, pos_z: i32) -> i32 {
        let mut rng = LcgRandom::new(self.seed);
        self.random_climate_with_rng(&mut rng, pos_x, pos_z)
    }

    pub fn lerped_climate_at(&self, pos_x: f64, pos_z: f64) -> i32 {
        let ix = pos_x.floor() as i32;
        let iz = pos_z.floor() as i32;
        let fx = (pos_x - ix as f64) as f32;
        let fz = (pos_z - iz as f64) as f32;
        let mut rng = LcgRandom::new(self.seed);
        let tl = self.random_climate_with_rng(&mut rng, ix, iz);
        let tr = self.random_climate_with_rng(&mut rng, ix + 1, iz);
        let bl = self.random_climate_with_rng(&mut rng, ix, iz + 1);
        let br = self.random_climate_with_rng(&mut rng, ix + 1, iz + 1);
        bi_serp_rgb_color(fx, fz, tl, tr, bl, br)
    }

    pub fn gen_climate_grid(&self, x_coord: i32, z_coord: i32, size_x: i32, size_z: i32) -> Vec<i32> {
        let intensity = (CLIMATE_WOBBLE_SCALE as f32) * 0.15;
        let margin = intensity.ceil() as i32;
        let padded_x = size_x + 2 * margin;
        let padded_z = size_z + 2 * margin;
        let base_x = x_coord - margin;
        let base_z = z_coord - margin;

        let sub_scale = CLIMATE_SUB_SCALE as f64;
        let cache_start_x = (base_x as f64 / sub_scale).floor() as i32;
        let cache_start_z = (base_z as f64 / sub_scale).floor() as i32;
        let cache_end_x = ((base_x + padded_x) as f64 / sub_scale).ceil() as i32 + 1;
        let cache_end_z = ((base_z + padded_z) as f64 / sub_scale).ceil() as i32 + 1;
        let cw = (cache_end_x - cache_start_x + 1) as usize;
        let ch = (cache_end_z - cache_start_z + 1) as usize;

        let mut rng = LcgRandom::new(self.seed);
        let mut cache = vec![0i32; cw * ch];
        for cz in 0..ch {
            for cx in 0..cw {
                cache[cz * cw + cx] = self.random_climate_with_rng(
                    &mut rng,
                    cache_start_x + cx as i32,
                    cache_start_z + cz as i32,
                );
            }
        }

        let mut raw = vec![0i32; (padded_x * padded_z) as usize];
        for z in 0..padded_z {
            for x in 0..padded_x {
                let fx_world = (base_x + x) as f64 / sub_scale - cache_start_x as f64;
                let fz_world = (base_z + z) as f64 / sub_scale - cache_start_z as f64;
                let ix = fx_world.floor() as usize;
                let iz = fz_world.floor() as usize;
                let lx = (fx_world - ix as f64) as f32;
                let lz = (fz_world - iz as f64) as f32;
                let idx = iz * cw + ix;
                raw[(z * padded_x + x) as usize] = bi_serp_rgb_color(
                    lx,
                    lz,
                    cache[idx],
                    cache[idx + 1],
                    cache[idx + cw],
                    cache[idx + cw + 1],
                );
            }
        }

        let mut out = vec![0i32; (size_x * size_z) as usize];
        for y in 0..size_z {
            for x in 0..size_x {
                let wx = (x_coord + x + margin) as f64;
                let wy = (z_coord + y + margin) as f64;
                let offset_x = (intensity as f64 * self.wobble_x.noise_2d(wx, wy)) as i32;
                let offset_y = (intensity as f64 * self.wobble_z.noise_2d(wx, wy)) as i32;
                let nx = positive_mod(x + offset_x + margin / 2, padded_x);
                let ny = positive_mod(y + offset_y + margin / 2, padded_z);
                out[(y * size_x + x) as usize] = raw[(ny * padded_x + nx) as usize];
            }
        }
        out
    }

    pub fn generate_region(&self, region_x: i32, region_z: i32) -> PaddedGrid2D {
        let noise_size = REGION_SIZE / CLIMATE_MAP_SCALE;
        let full_size = noise_size + 2 * CLIMATE_PADDING;
        let data = self.gen_climate_grid(
            region_x * noise_size - CLIMATE_PADDING,
            region_z * noise_size - CLIMATE_PADDING,
            full_size,
            full_size,
        );
        PaddedGrid2D::from_padded(data, noise_size, CLIMATE_PADDING)
    }
}
