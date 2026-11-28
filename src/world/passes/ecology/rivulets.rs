//! Pass 4b (Mountain Springs & Cave Rivulets): aligns with `GenRivulets`:
//! spawns mountain-side springs (`min_y = WATER_LEVEL * 1.1 + 10 = 131`) bursting from cliff
//! walls, plus enclosed subterranean cave water/lava springs in solid rock walls.

#![allow(dead_code)]

use crate::maths::LcgRandom;
use crate::world::block::BlockId;
use crate::world::chunk::{ChunkWindow, CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};
use crate::world::climate::Climate;
use crate::world::config::REGION_SIZE;
use crate::world::passes::terrain::landform_shaper::TerrainKernel;
use crate::world::regions::RegionCache;

pub fn run_rivulets_pass(
    window: &mut ChunkWindow<'_>,
    kernel: &TerrainKernel,
    regions: &RegionCache,
) {
    let mut rand = LcgRandom::new(kernel.seed.wrapping_add(98321));
    let mountain_min_y = (WATER_LEVEL as f32 * 1.1 + 10.0) as i32;

    for scz in (window.target_cz - 1)..=(window.target_cz + 1) {
        for scx in (window.target_cx - 1)..=(window.target_cx + 1) {
            rand.init_position_seed_2d(scx, scz);

            // 1. Subterranean cave rock-wall springs (`tryGenRivulet`: 5 solid rock + 1 air opening).
            let mid_wx = scx * CHUNK_W as i32 + 8;
            let mid_wz = scz * CHUNK_W as i32 + 8;
            let region = regions.get_region(mid_wx.div_euclid(REGION_SIZE), mid_wz.div_euclid(REGION_SIZE));
            let rx_f = mid_wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
            let rz_f = mid_wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
            let clim_step = region.climate_map.inner_size() as f32 / REGION_CHUNKS as f32;
            let c_mid = region
                .climate_map
                .get_unpadded_color_lerped(rx_f * clim_step, rz_f * clim_step);
            let geo_activity = (c_mid & 0xFF) as f32 / 255.0;

            for _ in 0..16 {
                let wx = scx * CHUNK_W as i32 + rand.next_int_bounded(CHUNK_W as i32);
                let wz = scz * CHUNK_W as i32 + rand.next_int_bounded(CHUNK_W as i32);
                if !window.in_target(wx, wz) {
                    continue;
                }
                let Some(surf_y) = window.get_terrain_height(wx, wz) else {
                    continue;
                };
                if surf_y <= 14 {
                    continue;
                }
                let wy = 8 + rand.next_int_bounded((surf_y - 10).max(2));
                if !window.get_block(wx, wy, wz).is_rock()
                    || window.is_rivulet_suppressed(wx, wy, wz)
                {
                    continue;
                }
                let up = window.get_block(wx, wy + 1, wz);
                let dn = window.get_block(wx, wy - 1, wz);
                if !up.is_rock() || !dn.is_rock() {
                    continue;
                }
                let mut air_sides = 0;
                let mut rock_sides = 0;
                for &(dx, dz) in &[(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let b = window.get_block(wx + dx, wy, wz + dz);
                    if b == BlockId::Air {
                        air_sides += 1;
                    } else if b.is_rock() {
                        rock_sides += 1;
                    }
                }
                if air_sides == 1 && rock_sides == 3 {
                    let liquid = if wy <= 22 && geo_activity > 0.35 {
                        BlockId::Lava
                    } else if wy > WATER_LEVEL - 8 && Climate::get_scaled_adjusted_temperature_float((c_mid >> 16) & 0xFF, wy - WATER_LEVEL) < -1.0 {
                        continue;
                    } else {
                        BlockId::Water
                    };
                    window.set_block(wx, wy, wz, liquid);
                }
            }

            // 2. Mountain-side flowing brooks starting at slope faces (`wy >= 131`).
            for _ in 0..3 {
                if rand.next_float() > 0.18 {
                    continue;
                }
                let start_wx = scx * CHUNK_W as i32 + rand.next_int_bounded(CHUNK_W as i32);
                let start_wz = scz * CHUNK_W as i32 + rand.next_int_bounded(CHUNK_W as i32);
                let Some(start_y) = window.get_terrain_height(start_wx, start_wz) else {
                    continue;
                };
                if start_y < mountain_min_y || start_y >= CHUNK_H as i32 - 8 {
                    continue;
                }
                if !window.get_block(start_wx, start_y, start_wz).is_rock() {
                    continue;
                }

                let rx = start_wx.div_euclid(REGION_SIZE);
                let rz = start_wz.div_euclid(REGION_SIZE);
                let region = regions.get_region(rx, rz);
                let rx_f = start_wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
                let rz_f = start_wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
                let clim_step = region.climate_map.inner_size() as f32 / REGION_CHUNKS as f32;
                let c_val = region
                    .climate_map
                    .get_unpadded_color_lerped(rx_f * clim_step, rz_f * clim_step);
                let temp = Climate::get_scaled_adjusted_temperature_float(
                    (c_val >> 16) & 0xFF,
                    start_y - WATER_LEVEL,
                );
                let rain_rel = Climate::get_rainfall((c_val >> 8) & 0xFF, start_y) as f32 / 255.0;
                if temp < 0.5 || rain_rel < 0.36 {
                    continue;
                }
                if window.is_rivulet_suppressed(start_wx, start_y, start_wz) {
                    continue;
                }

                trace_rivulet(window, kernel, start_wx, start_y, start_wz);
            }
        }
    }
}

fn trace_rivulet(
    window: &mut ChunkWindow<'_>,
    kernel: &TerrainKernel,
    start_wx: i32,
    start_y: i32,
    start_wz: i32,
) {
    // Require a downhill drop adjacent to the spring eye and a solid rock floor/backstop.
    let mut drop_dir = None;
    let mut best_y = start_y;
    for &(dx, dz) in &[(1i32, 0i32), (-1, 0), (0, 1), (0, -1)] {
        let Some(ny) = window.get_terrain_height(start_wx + dx, start_wz + dz) else {
            return;
        };
        if ny < best_y {
            best_y = ny;
            drop_dir = Some((dx, dz));
        }
    }
    let Some((ddx, ddz)) = drop_dir else {
        return;
    };
    if !window.get_block(start_wx, start_y - 1, start_wz).is_rock()
        || !window.get_block(start_wx - ddx, start_y, start_wz - ddz).is_solid_collision()
    {
        return;
    }

    let mut cur_x = start_wx;
    let mut cur_y = start_y;
    let mut cur_z = start_wz;
    let mut prev_x = start_wx;
    let mut prev_z = start_wz;

    for step in 0..16 {
        if cur_y <= WATER_LEVEL || window.is_rivulet_suppressed(cur_x, cur_y, cur_z) {
            break;
        }
        if step == 0 || window.get_block(cur_x, cur_y - 1, cur_z).is_solid_collision() {
            if window.in_target(cur_x, cur_z) {
                window.set_block(cur_x, cur_y, cur_z, BlockId::Water);
                let up = window.get_block(cur_x, cur_y + 1, cur_z);
                if matches!(
                    up,
                    BlockId::TallGrassShort | BlockId::TallGrassMedium | BlockId::TallGrassTall
                ) {
                    window.set_block(cur_x, cur_y + 1, cur_z, BlockId::Air);
                }
            }
        } else {
            break;
        }

        let mut next = None;
        let mut next_best_score = i32::MAX;
        for &(dx, dz) in &[(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let nx = cur_x + dx;
            let nz = cur_z + dz;
            if nx == prev_x && nz == prev_z {
                continue;
            }
            let Some(ny) = window.get_terrain_height(nx, nz) else {
                next = None;
                break;
            };
            if ny <= cur_y && ny < next_best_score {
                let wobble = (kernel.rivulet_noise.noise_2d(nx as f64, nz as f64) * 0.5) as i32;
                next_best_score = ny + wobble;
                next = Some((nx, ny.min(cur_y - 1).max(WATER_LEVEL), nz));
            }
        }
        match next {
            Some((nx, ny, nz)) => {
                prev_x = cur_x;
                prev_z = cur_z;
                cur_x = nx;
                cur_y = ny;
                cur_z = nz;
            }
            None => break,
        }
    }
}
