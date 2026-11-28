//! Continuous 3D fractal column terrain shaper (`bound_min`/`bound_max` + exact `noise_sign`),
//! tectonic upheaval displacement, ocean/lake water fill, sea ice, and regional climate/height samplers.

#![allow(dead_code)]

use crate::maths::noise::fields::{FractalSimplexNoise, NormalizedSimplex, SimplexNoise};
use crate::maths::lerp;
use crate::world::block::BlockId;
use crate::world::chunk::{ColumnGenScratch, CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};
use crate::world::climate::Climate;
use crate::world::config::{
    get_terrain_octave_count, WorldGenSettings, LANDFORMS, NUM_LANDFORMS, REGION_SIZE,
    SEA_LEVEL, TERRAIN_NOISE_VERTICAL_SCALE, WATER_FREEZING_TEMP_ON_GEN,
};
use crate::world::regions::{RegionCache, RegionMap};

/// Authentic `0.5e-3 * OldToNewFrequency (0.6123724356957945)` base horizontal terrain frequency.
const TERRAIN_BASE_FREQUENCY: f64 = 0.00030618621784789723;
const TERRAIN_REL_Y_FREQUENCY: f64 = 0.5 / TERRAIN_NOISE_VERTICAL_SCALE; // 0.25

/// Shared coherent 2D/3D noise bank for base terrain, strata, caves, soil, and rivulets.
pub struct TerrainKernel {
    pub seed: i64,
    pub terrain_noise: FractalSimplexNoise,
    pub distort2dx: SimplexNoise,
    pub distort2dz: SimplexNoise,
    pub geo_upheaval_noise: NormalizedSimplex,
    pub strata_distort_x: SimplexNoise,
    pub strata_distort_z: SimplexNoise,
    pub layer_distort_x: SimplexNoise,
    pub layer_distort_z: SimplexNoise,
    pub cave_basalt_noise: NormalizedSimplex,
    pub cave_heightvar_noise: NormalizedSimplex,
    pub deposit_noise: SimplexNoise,
    pub rivulet_noise: SimplexNoise,
}

impl TerrainKernel {
    pub fn new(seed: i64) -> Self {
        let terrain_noise = FractalSimplexNoise::from_default_octaves(
            get_terrain_octave_count(CHUNK_H),
            TERRAIN_BASE_FREQUENCY,
            0.9,
            seed,
        );

        let distort_amps = vec![55.0, 40.0, 30.0, 10.0];
        let distort_freqs = vec![0.2, 0.4, 0.8, 1.5384615384615383];
        let distort2dx = SimplexNoise::new(
            distort_amps.clone(),
            distort_freqs.clone(),
            seed.wrapping_add(9876),
        );
        let distort2dz = SimplexNoise::new(distort_amps, distort_freqs, seed.wrapping_add(9878));

        let geo_upheaval_noise = NormalizedSimplex::new(
            vec![55.0, 40.0, 30.0, 15.0, 7.0, 4.0],
            vec![
                186.0 / 1023.0,
                0.4,
                48.0 / 55.0,
                1.6783216783216783,
                2.6666666666666665,
                4.8,
            ],
            seed.wrapping_add(9876 + 1),
        );

        let strata_amps = vec![14.0, 9.0, 6.0, 3.0];
        let strata_freqs = vec![0.01, 0.02, 0.04, 0.08];
        let strata_distort_x = SimplexNoise::new(
            strata_amps.clone(),
            strata_freqs.clone(),
            seed.wrapping_add(SEA_LEVEL as i64 + 9876),
        );
        let strata_distort_z = SimplexNoise::new(
            strata_amps,
            strata_freqs,
            seed.wrapping_add(SEA_LEVEL as i64 + 9877),
        );

        let layer_amps = vec![14.0, 9.0, 6.0, 3.0];
        let layer_freqs = vec![0.01, 0.02, 0.04, 0.08];
        let layer_distort_x = SimplexNoise::new(
            layer_amps.clone(),
            layer_freqs.clone(),
            seed.wrapping_add(SEA_LEVEL as i64 + 20980),
        );
        let layer_distort_z = SimplexNoise::new(
            layer_amps,
            layer_freqs,
            seed.wrapping_add(SEA_LEVEL as i64 + 20981),
        );

        let cave_basalt_noise = NormalizedSimplex::from_default_octaves(
            2,
            0.2857142984867096,
            0.9,
            seed.wrapping_add(12),
        );
        let cave_heightvar_noise =
            NormalizedSimplex::from_default_octaves(3, 0.05, 0.9, seed.wrapping_add(12));

        let deposit_noise =
            SimplexNoise::from_default_octaves(3, 1.0 / 3.0, 0.7, seed.wrapping_add(5501));
        let rivulet_noise =
            SimplexNoise::from_default_octaves(4, 1.0 / 48.0, 0.65, seed.wrapping_add(8891));

        Self {
            seed,
            terrain_noise,
            distort2dx,
            distort2dz,
            geo_upheaval_noise,
            strata_distort_x,
            strata_distort_z,
            layer_distort_x,
            layer_distort_z,
            cave_basalt_noise,
            cave_heightvar_noise,
            deposit_noise,
            rivulet_noise,
        }
    }

    #[inline]
    pub fn fair_warp_vector(&self, world_x: f64, world_z: f64) -> (f64, f64) {
        SimplexNoise::noise_fair_warp_vector(
            &self.distort2dx,
            &self.distort2dz,
            world_x / 400.0,
            world_z / 400.0,
        )
    }

    #[inline]
    pub fn apply_isotropic_distortion_threshold(
        mut dx: f64,
        mut dz: f64,
        threshold: f64,
        maximum: f64,
    ) -> (f64, f64) {
        let mag2 = dx * dx + dz * dz;
        let thresh2 = threshold * threshold;
        if mag2 <= thresh2 {
            return (0.0, 0.0);
        }
        let num = (mag2 - thresh2) / mag2;
        let max2 = maximum * maximum;
        let recip = max2 / (max2 - thresh2);
        let num3 = num * recip;
        let num4 = num3 * num3;
        let force_down = num4 * ((maximum - threshold) / maximum);
        dx *= force_down;
        dz *= force_down;
        (dx, dz)
    }

    #[inline]
    pub fn compute_ocean_and_upheaval_dist_y(
        &self,
        upheaval_strength: f32,
        world_x: f64,
        world_z: f64,
        dist_geo_x: f64,
        dist_geo_z: f64,
    ) -> f32 {
        let val = self
            .geo_upheaval_noise
            .noise_2d((world_x + dist_geo_x) / 400.0, (world_z + dist_geo_z) / 400.0)
            as f32
            * 0.9;
        let mul = (0.5 - val).min(0.0);
        upheaval_strength * mul
    }

    #[inline]
    pub fn compute_geo_upheaval_taper(
        pos_y: f64,
        dist_y: f64,
        taper_threshold: f64,
        geo_upheaval_amplitude: f64,
        map_size_y: f64,
        threshold: &mut f64,
    ) {
        if pos_y > taper_threshold && dist_y < -2.0 {
            let upheaval_amount = (-dist_y).clamp(pos_y - map_size_y, pos_y);
            let ceiling_delta = pos_y - taper_threshold;
            *threshold += ceiling_delta * upheaval_amount / (40.0 * geo_upheaval_amplitude);
        }
    }
}

pub fn interpolated_landform_octaves(weights: &[f32; NUM_LANDFORMS]) -> ([f64; 9], [f64; 9]) {
    let mut amps = [0.0f64; 9];
    let mut th = [0.0f64; 9];
    for (i, &w) in weights.iter().enumerate() {
        if w != 0.0 {
            let lf = &LANDFORMS[i];
            let wf = w as f64;
            for o in 0..9 {
                amps[o] += (lf.octaves[o] as f64) * wf;
                th[o] += (lf.octave_thresholds[o] as f64) * wf;
            }
        }
    }
    (amps, th)
}

#[inline]
pub fn sample_displaced_y_threshold(
    distorted_pos_y: f32,
    y_slide: f32,
    weights: &[f32; NUM_LANDFORMS],
) -> f64 {
    let map_ym2 = CHUNK_H as i32 - 2;
    let y_base = (distorted_pos_y.floor() as i32).clamp(0, map_ym2) as usize;
    let mut threshold = 0.0f64;
    for (i, &w) in weights.iter().enumerate() {
        if w != 0.0 {
            let th_arr = &LANDFORMS[i].thresholds;
            let t = lerp(th_arr[y_base], th_arr[y_base + 1], y_slide);
            threshold += (w as f64) * (t as f64);
        }
    }
    threshold
}

#[inline]
fn evaluate_voxel_solid(
    cnoise: &mut crate::maths::noise::fields::FractalColumnSampler,
    bound_min: f64,
    bound_max: f64,
    y: usize,
    dist_y: f32,
    y_slide: f32,
    lf_weights: &[f32; NUM_LANDFORMS],
    taper_threshold: f64,
) -> bool {
    let mut threshold = sample_displaced_y_threshold(y as f32 + dist_y, y_slide, lf_weights);
    TerrainKernel::compute_geo_upheaval_taper(
        y as f64,
        dist_y as f64,
        taper_threshold,
        255.0,
        CHUNK_H as f64,
        &mut threshold,
    );
    if threshold <= bound_min {
        true
    } else if threshold >= bound_max {
        false
    } else {
        let inv_th = -FractalSimplexNoise::noise_value_curve_inverse(threshold);
        cnoise.noise_sign(y as f64, inv_th) > 0.0
    }
}

#[inline]
fn make_column_sampler(
    kernel: &TerrainKernel,
    lf_weights: &[f32; NUM_LANDFORMS],
    wx: i32,
    wz: i32,
) -> crate::maths::noise::fields::FractalColumnSampler {
    let (amps, th) = interpolated_landform_octaves(lf_weights);
    let vxz = kernel.fair_warp_vector(wx as f64, wz as f64);
    let (vx, vz) = TerrainKernel::apply_isotropic_distortion_threshold(
        vxz.0 * 4.0,
        vxz.1 * 4.0,
        40.0,
        763.6753236814714,
    );
    kernel
        .terrain_noise
        .for_column(TERRAIN_REL_Y_FREQUENCY, &amps, &th, wx as f64 + vx, wz as f64 + vz)
}

#[inline]
pub fn column_terra_field(
    kernel: &TerrainKernel,
    region: &RegionMap,
    wx: i32,
    wz: i32,
) -> (i32, i32, f32, bool, f32, f32, [f32; NUM_LANDFORMS]) {
    let rx_f = wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
    let rz_f = wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
    let clim_step = region.climate_map.inner_size() as f32 / REGION_CHUNKS as f32;
    let oc_step = region.ocean_map.inner_size() as f32 / REGION_CHUNKS as f32;
    let up_step = region.upheaval_map.inner_size() as f32 / REGION_CHUNKS as f32;
    let lf_step = region.lerped_landforms_inner_size() as f32 / REGION_CHUNKS as f32;

    let c_lerped = region
        .climate_map
        .get_unpadded_color_lerped(rx_f * clim_step, rz_f * clim_step);
    let temp_unscaled = (c_lerped >> 16) & 0xFF;
    let rain_raw = (c_lerped >> 8) & 0xFF;

    let oc_val = region
        .ocean_map
        .get_int_lerped_correctly(rx_f * oc_step, rz_f * oc_step);
    let up_val = region
        .upheaval_map
        .get_int_lerped_correctly(rx_f * up_step, rz_f * up_step);

    let mut lf_weights = [0.0f32; NUM_LANDFORMS];
    region
        .lerped_landforms
        .weights_at(rx_f * lf_step, rz_f * lf_step, &mut lf_weights);

    let vxz = kernel.fair_warp_vector(wx as f64, wz as f64);
    let (gx_warp, gz_warp) = TerrainKernel::apply_isotropic_distortion_threshold(
        vxz.0 * 10.0,
        vxz.1 * 10.0,
        10.0,
        1909.1883092036783,
    );

    let ocean_dep = oc_val * 0.33333;
    let is_ocean = ocean_dep > 1.0;
    let dist_y = ocean_dep
        + kernel.compute_ocean_and_upheaval_dist_y(up_val, wx as f64, wz as f64, gx_warp, gz_warp);
    let y_slide = dist_y - dist_y.floor();

    (
        temp_unscaled,
        rain_raw,
        oc_val,
        is_ocean,
        dist_y,
        y_slide,
        lf_weights,
    )
}

pub fn terra_rock_y_with_region(
    kernel: &TerrainKernel,
    _regions: &RegionCache,
    region: &RegionMap,
    wx: i32,
    wz: i32,
) -> (i32, i32, i32, f32, bool) {
    let (temp_unscaled, rain_raw, oc_val, is_ocean, dist_y, y_slide, lf_weights) =
        column_terra_field(kernel, region, wx, wz);
    let mut cnoise = make_column_sampler(kernel, &lf_weights, wx, wz);
    let bound_min = cnoise.bound_min;
    let bound_max = cnoise.bound_max;

    let map_ym2 = CHUNK_H - 2;
    let taper_threshold = (CHUNK_H as f64) * 0.9;
    let mut rock_y = 0i32;

    for y in (1..=map_ym2).rev() {
        if evaluate_voxel_solid(
            &mut cnoise,
            bound_min,
            bound_max,
            y,
            dist_y,
            y_slide,
            &lf_weights,
            taper_threshold,
        ) {
            rock_y = y as i32;
            break;
        }
    }

    (rock_y, temp_unscaled, rain_raw, oc_val, is_ocean)
}

pub fn sample_column_profile(
    kernel: &TerrainKernel,
    regions: &RegionCache,
    wx: i32,
    wz: i32,
) -> (i32, i32, f32, f32, i32) {
    let rx = wx.div_euclid(REGION_SIZE);
    let rz = wz.div_euclid(REGION_SIZE);
    let region = regions.get_region(rx, rz);
    let (rock_y, temp_unscaled, rain_raw, oc_val, _is_ocean) =
        terra_rock_y_with_region(kernel, regions, &region, wx, wz);

    let rx_f = wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
    let rz_f = wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
    let for_step = region.forest_map.inner_size() as f32 / REGION_CHUNKS as f32;
    let forest_rel = (region
        .forest_map
        .get_unpadded_int_lerped(rx_f * for_step, rz_f * for_step)
        / 255.0)
        .clamp(0.0, 1.0);

    (
        rock_y,
        temp_unscaled,
        rain_raw as f32 / 255.0,
        forest_rel,
        oc_val as i32,
    )
}

pub fn sample_climate_at(regions: &RegionCache, wx: i32, wy: i32, wz: i32) -> (f32, f32) {
    let rx = wx.div_euclid(REGION_SIZE);
    let rz = wz.div_euclid(REGION_SIZE);
    let region = regions.get_region(rx, rz);
    let fx = wx.rem_euclid(REGION_SIZE) as f32 / REGION_SIZE as f32;
    let fz = wz.rem_euclid(REGION_SIZE) as f32 / REGION_SIZE as f32;
    let cx = fx * region.climate_map.inner_size() as f32;
    let cz = fz * region.climate_map.inner_size() as f32;
    let c_val = region.climate_map.get_unpadded_color_lerped(cx, cz);
    let temp_u = (c_val >> 16) & 0xFF;
    let rain_raw = (c_val >> 8) & 0xFF;
    let temp_c = Climate::get_scaled_adjusted_temperature_float(temp_u, wy - WATER_LEVEL);
    let rain_rel = Climate::get_rainfall(rain_raw, wy) as f32 / 255.0;
    (temp_c, rain_rel)
}

/// Fills bedrock, exact per-column 3D fractal terrain solids, oceans, freshwater lakes, and lake ice.
pub fn shape_landform_column(
    scratch: &mut ColumnGenScratch,
    kernel: &TerrainKernel,
    _regions: &RegionCache,
    region: &RegionMap,
    settings: &WorldGenSettings,
) {
    let _ = settings;
    let wx0 = scratch.col.cx * CHUNK_W as i32;
    let wz0 = scratch.col.cz * CHUNK_W as i32;

    let mut solidities = vec![false; 256 * CHUNK_H];
    let mut layer_fully_solid = [true; CHUNK_H];
    let mut layer_fully_empty = [true; CHUNK_H];
    layer_fully_empty[CHUNK_H - 1] = false;

    let mut unscaled_temps = [0i32; 256];
    let map_ym2 = CHUNK_H - 2;
    let taper_threshold = (CHUNK_H as f64) * 0.9;

    for lz in 0..CHUNK_W {
        let wz = wz0 + lz as i32;
        for lx in 0..CHUNK_W {
            let col_idx = lz * CHUNK_W + lx;
            let wx = wx0 + lx as i32;

            let (unscaled_temp, _rain_raw, _oc_val, is_ocean, dist_y, y_slide, lf_weights) =
                column_terra_field(kernel, region, wx, wz);
            unscaled_temps[col_idx] = unscaled_temp;
            scratch.ocean_flags[col_idx] = is_ocean;

            let mut cnoise = make_column_sampler(kernel, &lf_weights, wx, wz);
            let bound_min = cnoise.bound_min;
            let bound_max = cnoise.bound_max;

            for y in 1..=map_ym2 {
                if evaluate_voxel_solid(
                    &mut cnoise,
                    bound_min,
                    bound_max,
                    y,
                    dist_y,
                    y_slide,
                    &lf_weights,
                    taper_threshold,
                ) {
                    solidities[col_idx * CHUNK_H + y] = true;
                    layer_fully_empty[y] = false;
                } else {
                    layer_fully_solid[y] = false;
                }
            }
        }
    }

    for lz in 0..CHUNK_W {
        for lx in 0..CHUNK_W {
            scratch.col.set_block(lx, 0, lz, BlockId::Mantle);
        }
    }

    let mut y_base = 1usize;
    while y_base < CHUNK_H - 1 && layer_fully_solid[y_base] {
        for lz in 0..CHUNK_W {
            for lx in 0..CHUNK_W {
                scratch.col.set_block(lx, y_base, lz, BlockId::Granite);
            }
        }
        y_base += 1;
    }

    let mut y_top = map_ym2;
    while y_top >= y_base && layer_fully_empty[y_top] {
        y_top -= 1;
    }
    let sea_u = WATER_LEVEL as usize;
    if y_top < sea_u {
        y_top = sea_u;
    }
    y_top = (y_top + 1).min(CHUNK_H - 1);

    for lz in 0..CHUNK_W {
        let wz = wz0 + lz as i32;
        for lx in 0..CHUNK_W {
            let wx = wx0 + lx as i32;
            let col_idx = lz * CHUNK_W + lx;
            let is_ocean = scratch.ocean_flags[col_idx];
            let water_block = if is_ocean {
                BlockId::SaltWater
            } else {
                BlockId::Water
            };

            let mut surface_water = water_block;
            if y_base < sea_u && !is_ocean && !solidities[col_idx * CHUNK_H + sea_u - 1] {
                let unscaled_t = unscaled_temps[col_idx];
                let distort = (kernel.distort2dx.noise_2d(wx as f64, wz as f64) / 20.0) as f32;
                if Climate::get_scaled_adjusted_temperature_float(unscaled_t, 0) + distort
                    < WATER_FREEZING_TEMP_ON_GEN
                {
                    surface_water = BlockId::LakeIce;
                }
            }

            scratch.terrain_hm[col_idx] = (y_base - 1) as i32;
            scratch.rain_hm[col_idx] = (y_base - 1) as i32;

            for y in y_base..y_top {
                if solidities[col_idx * CHUNK_H + y] {
                    scratch.terrain_hm[col_idx] = y as i32;
                    scratch.rain_hm[col_idx] = y as i32;
                    scratch.col.set_block(lx, y, lz, BlockId::Granite);
                } else if y < sea_u {
                    if y == sea_u - 1 {
                        scratch.rain_hm[col_idx] = y as i32;
                        scratch.col.set_block(lx, y, lz, surface_water);
                    } else {
                        scratch.col.set_block(lx, y, lz, water_block);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::passes::terrain::landform_shaper::shape_landform_column;

    #[test]
    fn noise_sign_agrees_with_threshold_and_surface_is_smooth() {
        let seed = 1337i64;
        let kernel = TerrainKernel::new(seed);
        let regions = RegionCache::new(seed);
        let settings = WorldGenSettings::default();
        let region = regions.get_region(0, 0);

        // Verify `noise_sign(y, -inv(threshold)) > 0` matches `noise(y) > threshold` away from tie boundary.
        let mut weights = [0.0f32; NUM_LANDFORMS];
        region.lerped_landforms.weights_at(4.0, 4.0, &mut weights);
        let (amps, th) = interpolated_landform_octaves(&weights);
        let mut sampler = kernel.terrain_noise.for_column(TERRAIN_REL_Y_FREQUENCY, &amps, &th, 64.0, 64.0);
        for y in 85..155 {
            let t = 0.45f64;
            let n_val = sampler.noise(y as f64);
            if (n_val - t).abs() > 1e-4 {
                let s_val = sampler.noise_sign(y as f64, -FractalSimplexNoise::noise_value_curve_inverse(t));
                assert_eq!(n_val > t, s_val > 0.0, "mismatch at y={y}: n={n_val} vs sign={s_val}");
            }
        }

        // Verify generated terrain near origin has smooth realistic slopes (no high-frequency needle spikes)
        // and `terra_rock_y_with_region` agrees with full column evaluation.
        let mut max_step = 0i32;
        let mut total_steps = 0i32;
        let mut pairs = 0i32;
        for cz in 0..2 {
            for cx in 0..2 {
                let mut scratch = ColumnGenScratch::new(cx, cz);
                shape_landform_column(&mut scratch, &kernel, &regions, &region, &settings);
                for lz in 0..CHUNK_W {
                    for lx in 0..CHUNK_W {
                        let wx = cx * CHUNK_W as i32 + lx as i32;
                        let wz = cz * CHUNK_W as i32 + lz as i32;
                        let h = scratch.terrain_hm[lz * CHUNK_W + lx];
                        let (q_y, _, _, _, _) =
                            terra_rock_y_with_region(&kernel, &regions, &region, wx, wz);
                        assert_eq!(h, q_y, "surface query mismatch at ({wx}, {wz})");
                        if lx + 1 < CHUNK_W {
                            let h_e = scratch.terrain_hm[lz * CHUNK_W + lx + 1];
                            let d = (h - h_e).abs();
                            max_step = max_step.max(d);
                            total_steps += d;
                            pairs += 1;
                        }
                    }
                }
            }
        }
        let avg_step = total_steps as f32 / pairs.max(1) as f32;
        assert!(
            avg_step < 2.2 && max_step < 14,
            "terrain should be smooth rolling hills/cliffs, got avg_step={avg_step}, max_step={max_step}"
        );
    }
}
