//! Regional geology maps: tectonic upheaval mask, blended geologic province weights,
//! and multi-octave spectral rock stratum thickness fields.

#![allow(dead_code)]

use crate::maths::noise::fields::NormalizedSimplex;
use crate::maths::noise::layers::{
    CustomSimplexGridLayer, GridLayer2D, PaddedGrid2D, SeparableBoxBlur, UpliftMaskLayer,
    WeightedIndexField2D,
};
use crate::maths::LcgRandom;
use crate::world::config::{
    WorldGenSettings, CLIMATE_MAP_SCALE, GEOLOGIC_PROVINCES, GEO_PROV_MAP_SCALE,
    GEO_PROV_PADDING, GEO_PROV_SMOOTHING_RADIUS, GEO_UPHEAVAL_MAP_SCALE, REGION_SIZE,
    ROCK_STRATA_OCTAVE_SCALE, ROCK_STRATA_PADDING, ROCK_STRATA_SCALE, ROCK_STRATA_SPECS,
    UPHEAVAL_PADDING,
};

pub struct GeologyMapGenerator {
    seed: i64,
    upheaval_layer: UpliftMaskLayer,
    province_wobble_x: NormalizedSimplex,
    province_wobble_z: NormalizedSimplex,
    province_weight_sum: i32,
    strata_layers: Vec<CustomSimplexGridLayer>,
}

impl GeologyMapGenerator {
    pub fn new(seed: i64, settings: &WorldGenSettings) -> Self {
        let upheaval_layer = UpliftMaskLayer::new(
            seed.wrapping_add(873),
            settings.upheaval_commonness,
            GEO_UPHEAVAL_MAP_SCALE as f32,
            600.0,
            -300,
        );

        let gp_wscale = 1.5 * GEO_PROV_MAP_SCALE as f64;
        let province_wobble_x = NormalizedSimplex::from_default_octaves(
            4,
            0.4 / gp_wscale,
            0.9,
            seed.wrapping_add(8 + 2),
        );
        let province_wobble_z = NormalizedSimplex::from_default_octaves(
            4,
            0.4 / gp_wscale,
            0.9,
            seed.wrapping_add(8 + 1_231_296),
        );
        let province_weight_sum = GEOLOGIC_PROVINCES.iter().map(|p| p.weight).sum();

        let strata_layers = ROCK_STRATA_SPECS
            .iter()
            .enumerate()
            .map(|(j, spec)| {
                let freqs: Vec<f64> = spec
                    .frequencies
                    .iter()
                    .map(|&f| f / ROCK_STRATA_OCTAVE_SCALE)
                    .collect();
                let amps: Vec<f64> = spec.amplitudes.iter().map(|&a| a * 256.0).collect();
                let th: Vec<f64> = spec.thresholds.iter().map(|&t| t * 256.0).collect();
                CustomSimplexGridLayer::new(seed.wrapping_add(23423 + j as i64), amps, freqs, th)
            })
            .collect();

        Self {
            seed: seed.wrapping_add(8),
            upheaval_layer,
            province_wobble_x,
            province_wobble_z,
            province_weight_sum,
            strata_layers,
        }
    }

    pub fn generate_upheaval_region(&self, region_x: i32, region_z: i32) -> PaddedGrid2D {
        let noise_size = REGION_SIZE / CLIMATE_MAP_SCALE;
        let full_size = noise_size + 2 * UPHEAVAL_PADDING;
        let x0 = region_x * noise_size - UPHEAVAL_PADDING;
        let z0 = region_z * noise_size - UPHEAVAL_PADDING;

        let side = full_size as usize;
        let mut data = self.upheaval_layer.gen_layer(x0, z0, side, side);
        SeparableBoxBlur::box_blur_horizontal(&mut data, 3, side, side);
        SeparableBoxBlur::box_blur_vertical(&mut data, 3, side, side);
        PaddedGrid2D::from_padded(data, noise_size, UPHEAVAL_PADDING)
    }

    pub fn generate_provinces_region(&self, region_x: i32, region_z: i32) -> WeightedIndexField2D {
        let noise_size = REGION_SIZE / GEO_PROV_MAP_SCALE;
        let full_size = noise_size + 2 * GEO_PROV_PADDING;
        let x0 = region_x * noise_size - GEO_PROV_PADDING;
        let z0 = region_z * noise_size - GEO_PROV_PADDING;
        let wobble = (GEO_PROV_MAP_SCALE as f64) * 1.5;

        let mut data = vec![0i32; (full_size * full_size) as usize];
        let mut rng = LcgRandom::new(self.seed);

        for x in 0..full_size {
            for z in 0..full_size {
                let wx = (x0 + x) as f64;
                let wz = (z0 + z) as f64;
                let ox = (wobble * self.province_wobble_x.noise_2d(wx, wz)) as i32;
                let oz = (wobble * self.province_wobble_z.noise_2d(wx, wz)) as i32;
                let fx = (x0 + x + ox).div_euclid(GEO_PROV_MAP_SCALE);
                let fz = (z0 + z + oz).div_euclid(GEO_PROV_MAP_SCALE);
                rng.init_position_seed_2d(fx, fz);
                let mut r = rng.next_int_bounded(self.province_weight_sum);
                let mut picked = 0i32;
                for (idx, p) in GEOLOGIC_PROVINCES.iter().enumerate() {
                    r -= p.weight;
                    if r <= 0 {
                        picked = idx as i32;
                        break;
                    }
                }
                data[(z * full_size + x) as usize] = picked;
            }
        }

        WeightedIndexField2D::new(
            &data,
            full_size as usize,
            GEO_PROV_SMOOTHING_RADIUS,
            GEO_PROV_PADDING,
            GEO_PROV_PADDING,
        )
    }

    pub fn generate_strata_regions(&self, region_x: i32, region_z: i32) -> Vec<PaddedGrid2D> {
        let noise_size = REGION_SIZE / ROCK_STRATA_SCALE;
        let full_size = noise_size + 2 * ROCK_STRATA_PADDING;
        let x0 = region_x * noise_size - ROCK_STRATA_PADDING;
        let z0 = region_z * noise_size - ROCK_STRATA_PADDING;
        let side = full_size as usize;

        self.strata_layers
            .iter()
            .map(|layer| {
                let data = layer.gen_layer(x0, z0, side, side);
                PaddedGrid2D::from_padded(data, noise_size, ROCK_STRATA_PADDING)
            })
            .collect()
    }
}
