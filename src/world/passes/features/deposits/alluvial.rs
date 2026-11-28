//! Climate-gated surface alluvial deposit lenses for blue clay, red clay, and peat bogs.

#![allow(dead_code)]

use crate::maths::LcgRandom;
use crate::world::chunk::{ChunkWindow, CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};
use crate::world::climate::Climate;
use crate::world::config::{DepositSpec, MACRO_CHUNK_SIZE, REGION_SIZE};
use crate::world::passes::terrain::landform_shaper::TerrainKernel;
use crate::world::regions::RegionCache;

pub fn generate_alluvial_deposit(
    window: &mut ChunkWindow<'_>,
    kernel: &TerrainKernel,
    regions: &RegionCache,
    spec: &DepositSpec,
    mcx: i32,
    mcz: i32,
    rand: &mut LcgRandom,
) {
    let center_wx = mcx * MACRO_CHUNK_SIZE + rand.next_int_bounded(MACRO_CHUNK_SIZE);
    let center_wz = mcz * MACRO_CHUNK_SIZE + rand.next_int_bounded(MACRO_CHUNK_SIZE);

    let mut rad_dist = spec.radius;
    let radius = rad_dist.next_float(1.0, rand).clamp(2.0, 14.0);
    let radius_i = radius.ceil() as i32;
    let tgt_wx0 = window.target_cx * CHUNK_W as i32;
    let tgt_wz0 = window.target_cz * CHUNK_W as i32;
    if center_wx + radius_i < tgt_wx0
        || center_wz + radius_i < tgt_wz0
        || center_wx - radius_i >= tgt_wx0 + CHUNK_W as i32
        || center_wz - radius_i >= tgt_wz0 + CHUNK_W as i32
    {
        return;
    }

    let Some(center_y) = window.get_terrain_height(center_wx, center_wz) else {
        return;
    };
    if center_y < WATER_LEVEL || center_y >= CHUNK_H as i32 - 4 || window.is_ocean(center_wx, center_wz) {
        return;
    }

    // Climate and altitude eligibility check at deposit origin.
    if let Some(ref clim_rules) = spec.climate {
        let rx = center_wx.div_euclid(REGION_SIZE);
        let rz = center_wz.div_euclid(REGION_SIZE);
        let region = regions.get_region(rx, rz);
        let rx_f = center_wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
        let rz_f = center_wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
        let clim_step = region.climate_map.inner_size() as f32 / REGION_CHUNKS as f32;
        let c_val = region
            .climate_map
            .get_unpadded_color_lerped(rx_f * clim_step, rz_f * clim_step);
        let temp_u = (c_val >> 16) & 0xFF;
        let rain_raw = (c_val >> 8) & 0xFF;
        let temp = Climate::get_scaled_adjusted_temperature_float(temp_u, center_y - WATER_LEVEL);
        let rain_i = Climate::get_rainfall(rain_raw, center_y);
        let rain_rel = rain_i as f32 / 255.0;
        let y_rel_above_sea = ((center_y - WATER_LEVEL) as f32 / (CHUNK_H as i32 - WATER_LEVEL) as f32)
            .clamp(-0.5, 1.0);
        let fert_rel = Climate::get_fertility(rain_i, temp, (center_y as f32 / CHUNK_H as f32).clamp(0.0, 1.0)) as f32 / 255.0;
        let for_step = region.forest_map.inner_size() as f32 / REGION_CHUNKS as f32;
        let forest_rel = (region.forest_map.get_unpadded_int_lerped(rx_f * for_step, rz_f * for_step) / 255.0).clamp(0.0, 1.0);
        let sh_step = region.shrub_map.inner_size() as f32 / REGION_CHUNKS as f32;
        let shrub_rel = (region.shrub_map.get_unpadded_int_lerped(rx_f * sh_step, rz_f * sh_step) / 255.0).clamp(0.0, 1.0);
        if !clim_rules.matches(temp, rain_rel, forest_rel, shrub_rel, fert_rel, y_rel_above_sea) {
            return;
        }
    }

    let mut th_dist = spec.thickness;
    let thickness = th_dist.next_float(1.0, rand).round().max(1.0) as i32;
    let inv_r2 = 1.0 / (radius * radius);

    let min_x = (center_wx - radius_i).max(tgt_wx0);
    let max_x = (center_wx + radius_i).min(tgt_wx0 + CHUNK_W as i32 - 1);
    let min_z = (center_wz - radius_i).max(tgt_wz0);
    let max_z = (center_wz + radius_i).min(tgt_wz0 + CHUNK_W as i32 - 1);

    for wx in min_x..=max_x {
        let dx = (wx - center_wx) as f32;
        for wz in min_z..=max_z {
            let dz = (wz - center_wz) as f32;
            let edge_wobble = kernel.deposit_noise.noise_2d(wx as f64 / 3.0, wz as f64 / 3.0) * 0.20;
            let edge = 1.0 - edge_wobble - ((dx * dx + dz * dz) * inv_r2) as f64;
            if edge <= 0.0 {
                continue;
            }
            let Some(surf_y) = window.get_terrain_height(wx, wz) else {
                continue;
            };
            if (surf_y - center_y).abs() > spec.max_y_roughness {
                continue;
            }
            let top_blk = window.get_block(wx, surf_y, wz);
            if !top_blk.is_plant_substrate() {
                continue;
            }
            let above = window.get_block(wx, surf_y + 1, wz);
            if above.is_water_like() {
                continue;
            }
            let col_thick = (thickness as f64 * edge.sqrt().clamp(0.4, 1.0)).ceil() as i32;
            for d in 0..col_thick {
                let wy = surf_y - d;
                if wy <= 2 {
                    break;
                }
                let blk = window.get_block(wx, wy, wz);
                if blk.is_plant_substrate() || blk.is_rock() {
                    window.set_block(wx, wy, wz, spec.place_block);
                }
            }
        }
    }
}
