//! Pedology top-layer horizons, coastal sand/gravel beaches, lake/ocean beds,
//! continuous foliage chromatic tinting, and height-graded meadow tallgrass.

#![allow(dead_code)]

use super::landform_shaper::TerrainKernel;
use crate::maths::LcgRandom;
use crate::world::block::BlockId;
use crate::world::chunk::{ColumnGenScratch, CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};
use crate::world::climate::{climate_foliage_tint, Climate};
use crate::world::config::{pick_soil_block, soil_thickness, LakeBedRule};
use crate::world::regions::RegionMap;

pub fn apply_soil_and_beaches_column(
    scratch: &mut ColumnGenScratch,
    kernel: &TerrainKernel,
    region: &RegionMap,
    rlx: i32,
    rlz: i32,
) {
    let wx0 = scratch.col.cx * CHUNK_W as i32;
    let wz0 = scratch.col.cz * CHUNK_W as i32;

    let clim_step = region.climate_map.inner_size() as f32 / REGION_CHUNKS as f32;
    let bch_step = region.beach_map.inner_size() as f32 / REGION_CHUNKS as f32;

    let mut pos_rnd = LcgRandom::new(kernel.seed.wrapping_add(1999));

    for lz in 0..CHUNK_W {
        let wz = wz0 + lz as i32;
        for lx in 0..CHUNK_W {
            let wx = wx0 + lx as i32;
            let col_idx = lz * CHUNK_W + lx;
            pos_rnd.init_position_seed_2d(wx, wz);

            let y_top = scratch.terrain_hm[col_idx];
            if y_top <= 2 || y_top >= CHUNK_H as i32 - 3 {
                continue;
            }

            let rx_f = rlx as f32 + lx as f32 / CHUNK_W as f32;
            let rz_f = rlz as f32 + lz as f32 / CHUNK_W as f32;
            let c_val = region
                .climate_map
                .get_unpadded_color_lerped(rx_f * clim_step, rz_f * clim_step);
            let temp_u = (c_val >> 16) & 0xFF;
            let rain_raw = (c_val >> 8) & 0xFF;
            let temp = Climate::get_scaled_adjusted_temperature_float(temp_u, y_top - WATER_LEVEL);
            let rain_adjusted = Climate::get_rainfall(rain_raw, y_top);
            let rain_rel = rain_adjusted as f32 / 255.0;
            let y_rel = (y_top as f32 / CHUNK_H as f32).clamp(0.0, 1.0);
            let fertility_i = Climate::get_fertility(rain_adjusted, temp, y_rel);
            let fertility_rel = fertility_i as f32 / 255.0;
            let beach_rel = (region
                .beach_map
                .get_unpadded_int_lerped(rx_f * bch_step, rz_f * bch_step)
                / 255.0)
                .clamp(0.0, 1.0);
            let is_ocean = scratch.ocean_flags[col_idx];

            scratch.col.biome_tints[col_idx] = climate_foliage_tint(temp, rain_rel, is_ocean);

            let top_blk = scratch.col.get_block(lx, y_top as usize, lz);
            if !top_blk.is_rock() {
                continue;
            }
            let mother_rock = top_blk;
            let above_blk = scratch.col.get_block(lx, (y_top + 1) as usize, lz);
            let underwater = above_blk.is_water_like() || matches!(above_blk, BlockId::LakeIce);

            let thickness = soil_thickness(
                y_top - WATER_LEVEL,
                ((pos_rnd.next_float() + pos_rnd.next_float()) * 0.5).clamp(0.0, 1.0),
            );
            let cold_depth_bonus = if temp < -16.0 { 1 } else { 0 };
            let layers = (thickness.round() as i32 + cold_depth_bonus).clamp(1, 4);

            if underwater {
                let bed_blk =
                    LakeBedRule::pick_for_basin(temp, rain_rel, y_rel, is_ocean, &mut pos_rnd, mother_rock);
                scratch.col.set_block(lx, y_top as usize, lz, bed_blk);
                if layers >= 2 && y_top >= 3 && scratch.col.get_block(lx, (y_top - 1) as usize, lz).is_rock() {
                    let sub_bed = if matches!(bed_blk, BlockId::MuddyGravel) {
                        mother_rock.to_gravel()
                    } else {
                        bed_blk
                    };
                    scratch.col.set_block(lx, (y_top - 1) as usize, lz, sub_bed);
                }
                continue;
            }

            let distort_x = kernel.layer_distort_x.noise_2d(wx as f64, wz as f64) as f32;
            let distort_z = kernel.layer_distort_z.noise_2d(wx as f64, wz as f64) as f32;
            let rnd_y = (distort_x / 5.0) as i32;
            let clim_inner = region.climate_map.inner_size() as f32;
            let cx_d = ((rx_f + distort_x / CHUNK_W as f32) * clim_step)
                .clamp(-1.5, clim_inner + 0.5);
            let cz_d = ((rz_f + distort_z / CHUNK_W as f32) * clim_step)
                .clamp(-1.5, clim_inner + 0.5);
            let c_val_d = region.climate_map.get_unpadded_color_lerped(cx_d, cz_d);
            let temp_u_d = (c_val_d >> 16) & 0xFF;
            let rain_raw_d = (c_val_d >> 8) & 0xFF;
            let temp_d = Climate::get_scaled_adjusted_temperature_float(
                temp_u_d,
                y_top - WATER_LEVEL + rnd_y,
            );
            let rain_d = Climate::get_rainfall(rain_raw_d, y_top + rnd_y) as f32 / 255.0;
            let fert_d =
                Climate::get_fertility((rain_d * 255.0) as i32, temp_d, y_rel) as f32 / 255.0;
            let layer_var = (0.5 + distort_x / 64.0 + distort_z / 64.0).clamp(0.0, 1.0);

            for depth_idx in 0..layers {
                let wy = y_top - depth_idx;
                if wy <= 2 {
                    break;
                }
                if !scratch.col.get_block(lx, wy as usize, lz).is_rock() {
                    break;
                }
                if let Some(blk) = pick_soil_block(
                    depth_idx,
                    wy,
                    temp_d,
                    rain_d,
                    fert_d,
                    beach_rel,
                    layer_var,
                    mother_rock,
                    &mut pos_rnd,
                ) {
                    scratch.col.set_block(lx, wy as usize, lz, blk);
                }
            }

            // Ambient tallgrass on open temperate soil surfaces outside snow/ice/water.
            let surf_blk = scratch.col.get_block(lx, y_top as usize, lz);
            if surf_blk.is_grass_soil()
                && !matches!(surf_blk, BlockId::Snow | BlockId::GlacierIce)
                && above_blk == BlockId::Air
                && temp > -1.0
                && rain_rel > 0.22
            {
                let d_noise = kernel.deposit_noise.noise_2d(wx as f64 * 0.2, wz as f64 * 0.2) as f32;
                let grass_prob = (0.12 + rain_rel * 0.36 + fertility_rel * 0.14 + d_noise * 0.18)
                    .clamp(0.04, 0.65);
                if pos_rnd.next_float() < grass_prob {
                    let h_roll = pos_rnd.next_float() + fertility_rel * 0.35;
                    let grass = if h_roll > 0.92 {
                        BlockId::TallGrassTall
                    } else if h_roll > 0.56 {
                        BlockId::TallGrassMedium
                    } else {
                        BlockId::TallGrassShort
                    };
                    scratch.col.set_block(lx, (y_top + 1) as usize, lz, grass);
                    scratch.rain_hm[col_idx] = y_top + 1;
                }
            }
        }
    }
}
