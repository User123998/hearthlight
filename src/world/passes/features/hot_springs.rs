//! Pass 2e (Geothermal Hot Springs): tectonically active SludgyGravel terraces
//! and BoilingWater thermal basins with cross-chunk border continuity.

#![allow(dead_code)]

use crate::maths::LcgRandom;
use crate::world::block::BlockId;
use crate::world::chunk::{ChunkWindow, CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};
use crate::world::config::REGION_SIZE;
use crate::world::regions::RegionCache;

pub fn run_hot_springs_pass(window: &mut ChunkWindow<'_>, seed: i64, regions: &RegionCache) {
    let mut rand = LcgRandom::new(seed.wrapping_add(4451));

    for scz in (window.target_cz - 1)..=(window.target_cz + 1) {
        for scx in (window.target_cx - 1)..=(window.target_cx + 1) {
            rand.init_position_seed_2d(scx, scz);
            let center_wx = scx * CHUNK_W as i32 + 4 + rand.next_int_bounded(8);
            let center_wz = scz * CHUNK_W as i32 + 4 + rand.next_int_bounded(8);

            let rx = center_wx.div_euclid(REGION_SIZE);
            let rz = center_wz.div_euclid(REGION_SIZE);
            let region = regions.get_region(rx, rz);
            let rx_f = center_wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
            let rz_f = center_wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
            let clim_step = region.climate_map.inner_size() as f32 / REGION_CHUNKS as f32;
            let c_val = region
                .climate_map
                .get_unpadded_color_lerped(rx_f * clim_step, rz_f * clim_step);
            let geo_activity = (c_val & 0xFF) as f32 / 255.0;

            if rand.next_float() >= 0.045 * geo_activity + 0.002 {
                continue;
            }

            let radius = 4.5 + rand.next_float() * 4.5;
            let rad_i = radius.ceil() as i32;

            let mut min_y = i32::MAX;
            let mut max_y = i32::MIN;
            let mut sum_y = 0i32;
            let mut checks = 0i32;
            let mut has_water = false;

            for dz in (-rad_i..=rad_i).step_by(2) {
                for dx in (-rad_i..=rad_i).step_by(2) {
                    if (dx * dx + dz * dz) as f32 > radius * radius {
                        continue;
                    }
                    let wx = center_wx + dx;
                    let wz = center_wz + dz;
                    let Some(sy) = window.get_terrain_height(wx, wz) else {
                        has_water = true;
                        break;
                    };
                    if window.is_ocean(wx, wz)
                        || window.get_block(wx, sy + 1, wz).is_water_like()
                    {
                        has_water = true;
                        break;
                    }
                    min_y = min_y.min(sy);
                    max_y = max_y.max(sy);
                    sum_y += sy;
                    checks += 1;
                }
                if has_water {
                    break;
                }
            }

            if has_water
                || checks == 0
                || max_y - min_y >= 4
                || min_y < WATER_LEVEL + 1
                || (min_y as f32) > (CHUNK_H as f32) * 0.88
            {
                continue;
            }

            let avg_y = (sum_y as f32 / checks as f32).round() as i32;
            if window.in_target(center_wx, center_wz) {
                window.target.hot_springs.push((center_wx, avg_y, center_wz, radius));
            }

            let tgt_wx0 = window.target_cx * CHUNK_W as i32;
            let tgt_wz0 = window.target_cz * CHUNK_W as i32;
            let min_x = (center_wx - rad_i).max(tgt_wx0);
            let max_x = (center_wx + rad_i).min(tgt_wx0 + CHUNK_W as i32 - 1);
            let min_z = (center_wz - rad_i).max(tgt_wz0);
            let max_z = (center_wz + rad_i).min(tgt_wz0 + CHUNK_W as i32 - 1);
            let r2 = radius * radius;

            for wz in min_z..=max_z {
                for wx in min_x..=max_x {
                    let dx = (wx - center_wx) as f32;
                    let dz = (wz - center_wz) as f32;
                    let mut xz_dist = (dx * dx + dz * dz) / r2;
                    let mut col_rnd = LcgRandom::new(seed.wrapping_add(4459));
                    col_rnd.init_position_seed_2d(wx, wz);
                    xz_dist += (col_rnd.next_float() - 0.5) * 0.14;
                    if xz_dist >= 1.0 {
                        continue;
                    }

                    let surf_y = window.get_terrain_height(wx, wz).unwrap_or(avg_y);
                    for cy in (avg_y + 1)..=(surf_y + 1).min(CHUNK_H as i32 - 2) {
                        window.set_block(wx, cy, wz, BlockId::Air);
                    }
                    for dy in 0..=2 {
                        let by = (avg_y - dy).max(2);
                        if !window.get_block(wx, by, wz).is_water_like() {
                            window.set_block(wx, by, wz, BlockId::SludgyGravel);
                        }
                    }

                    if xz_dist < 0.28 {
                        window.set_block(wx, avg_y, wz, BlockId::BoilingWater);
                    } else if col_rnd.next_float() > xz_dist - 0.35 {
                        window.set_block(wx, avg_y, wz, BlockId::SludgyGravel);
                    }
                    window.set_rain_height(wx, wz, avg_y);
                }
            }
        }
    }
}
