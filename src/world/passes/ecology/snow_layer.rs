//! Pass 4c (Alpine Snow Blanket): places altitude & climate-driven snow cover
//! atop terrain, boulders, leaves, and structures using spatially coherent drifted snowlines
//! while keeping hot springs unfrozen.

#![allow(dead_code)]

use crate::maths::LcgRandom;
use crate::world::block::{BlockId, BlockShape};
use crate::world::chunk::{ChunkWindow, CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};
use crate::world::climate::Climate;
use crate::world::config::{REGION_SIZE, SNOW_LAYER_DEFAULT};
use crate::world::passes::terrain::landform_shaper::TerrainKernel;
use crate::world::regions::RegionCache;

pub fn run_snow_layer_pass(
    window: &mut ChunkWindow<'_>,
    kernel: &TerrainKernel,
    regions: &RegionCache,
) {
    let tgt_wx0 = window.target_cx * CHUNK_W as i32;
    let tgt_wz0 = window.target_cz * CHUNK_W as i32;
    let rx = window.target_cx.div_euclid(REGION_CHUNKS);
    let rz = window.target_cz.div_euclid(REGION_CHUNKS);
    let rlx = window.target_cx.rem_euclid(REGION_CHUNKS);
    let rlz = window.target_cz.rem_euclid(REGION_CHUNKS);
    let region = regions.get_region(rx, rz);
    let clim_step = region.climate_map.inner_size() as f32 / REGION_CHUNKS as f32;

    let mut rand = LcgRandom::new(kernel.seed.wrapping_add(5521));

    for lz in 0..CHUNK_W {
        let wz = tgt_wz0 + lz as i32;
        for lx in 0..CHUNK_W {
            let wx = tgt_wx0 + lx as i32;
            rand.init_position_seed_2d(wx, wz);

            // Scan top-down from highest rain height + canopy allowance down to terrain.
            let mut y = (window.get_rain_height(wx, wz).unwrap_or(WATER_LEVEL) + 18)
                .min(CHUNK_H as i32 - 3);
            while y > 2 {
                let b = window.get_block(wx, y, wz);
                if b != BlockId::Air && b.shape() != BlockShape::Cross {
                    break;
                }
                y -= 1;
            }
            if y <= 2 || y >= CHUNK_H as i32 - 2 {
                continue;
            }

            let surface_blk = window.get_block(wx, y, wz);
            if !surface_blk.is_solid_collision() && surface_blk != BlockId::LakeIce {
                continue;
            }
            if surface_blk == BlockId::Snow || surface_blk == BlockId::GlacierIce {
                continue;
            }

            // Respect warm buffer zone around active geothermal hot springs across 3x3 neighbors.
            let mut near_hot_spring = false;
            for slot in &window.neighbors {
                if let Some(s) = slot {
                    for &(hx, hy, hz, hrad) in &s.hot_springs {
                        let d2 = ((wx - hx).pow(2) + (wz - hz).pow(2)) as f32;
                        if d2 <= (hrad + 3.5).powi(2) && (y - hy).abs() <= 6 {
                            near_hot_spring = true;
                            break;
                        }
                    }
                }
            }
            if near_hot_spring {
                continue;
            }

            let rx_f = rlx as f32 + lx as f32 / CHUNK_W as f32;
            let rz_f = rlz as f32 + lz as f32 / CHUNK_W as f32;
            let c_val = region
                .climate_map
                .get_unpadded_color_lerped(rx_f * clim_step, rz_f * clim_step);
            let temp = Climate::get_scaled_adjusted_temperature_float(
                (c_val >> 16) & 0xFF,
                y - WATER_LEVEL,
            );
            let rain_rel = Climate::get_rainfall((c_val >> 8) & 0xFF, y) as f32 / 255.0;

            let trans = SNOW_LAYER_DEFAULT.transition_size;
            let max_temp = SNOW_LAYER_DEFAULT.max_temp;
            if temp > max_temp || rain_rel < 0.08 {
                continue;
            }

            let min_temp = max_temp - trans;
            // Subtle coherent edge variation strictly inside the sub-zero transition band.
            let organic = ((kernel.layer_distort_x.noise_2d(wx as f64, wz as f64) / 64.0) as f32)
                .clamp(-0.35, 0.35);
            let trans_dist = temp - min_temp + organic;
            if trans_dist > rand.next_float() * trans {
                continue;
            }

            let above = window.get_block(wx, y + 1, wz);
            let replace_grass = above == BlockId::Air
                || matches!(above, BlockId::TallGrassShort | BlockId::TallGrassMedium)
                || (above == BlockId::TallGrassTall && temp <= 0.5);
            if replace_grass {
                window.set_block(wx, y + 1, wz, SNOW_LAYER_DEFAULT.block);
                window.set_rain_height(wx, wz, y + 1);
            }
        }
    }
    let _ = REGION_SIZE;
}
