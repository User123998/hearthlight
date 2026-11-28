//! Pass 2d (Highland & Cave Ponds): flood-containment BFS across neighbor chunks
//! producing frozen alpine tarns, temperate basins, and gravel/sand/mud pond beds.

#![allow(dead_code)]

use crate::maths::LcgRandom;
use crate::world::block::BlockId;
use crate::world::chunk::{ChunkWindow, CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};
use crate::world::climate::Climate;
use crate::world::config::{LakeBedRule, REGION_SIZE};
use crate::world::regions::RegionCache;

const MAP_OFFSET: i32 = 14;
const SEARCH_SIZE: usize = 29; // -14..=+14

pub fn run_ponds_pass(window: &mut ChunkWindow<'_>, seed: i64, regions: &RegionCache) {
    let mut rand = LcgRandom::new(seed.wrapping_add(6421));
    let mut pond_queue: Vec<usize> = Vec::with_capacity(256);
    let mut search_queue: Vec<usize> = Vec::with_capacity(256);
    let mut visited = [0u32; SEARCH_SIZE * SEARCH_SIZE];
    let mut iter_stamp = 0u32;

    for scz in (window.target_cz - 1)..=(window.target_cz + 1) {
        for scx in (window.target_cx - 1)..=(window.target_cx + 1) {
            rand.init_position_seed_2d(scx, scz);
            let base_wx = scx * CHUNK_W as i32;
            let base_wz = scz * CHUNK_W as i32;
            let mid_wx = base_wx + CHUNK_W as i32 / 2;
            let mid_wz = base_wz + CHUNK_W as i32 / 2;

            let rx = mid_wx.div_euclid(REGION_SIZE);
            let rz = mid_wz.div_euclid(REGION_SIZE);
            let region = regions.get_region(rx, rz);
            let rx_f = mid_wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
            let rz_f = mid_wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
            let clim_step = region.climate_map.inner_size() as f32 / REGION_CHUNKS as f32;
            let c_val = region
                .climate_map
                .get_unpadded_color_lerped(rx_f * clim_step, rz_f * clim_step);
            let rain = (c_val >> 8) & 0xFF;
            let temp = (c_val >> 16) & 0xFF;

            let rain_factor = (4.0 * (rain - 10) as f32 / 255.0).max(0.0);
            let sea_temp = Climate::get_scaled_adjusted_temperature_float(temp, 0);
            let mut max_tries = (rain_factor - (5.0 - sea_temp).max(0.0)) * 2.8;

            while max_tries > 0.0 {
                let roll = rand.next_float();
                let do_try = max_tries >= 1.0 || roll <= max_tries;
                max_tries -= 1.0;
                if !do_try {
                    continue;
                }
                let dx = rand.next_int_bounded(CHUNK_W as i32);
                let dz = rand.next_int_bounded(CHUNK_W as i32);
                let Some(rm_y) = window.get_rain_height(base_wx + dx, base_wz + dz) else {
                    continue;
                };
                let pond_y = rm_y + 1;
                if pond_y <= WATER_LEVEL || pond_y >= CHUNK_H as i32 - 3 {
                    continue;
                }
                try_place_pond_at(
                    window,
                    regions,
                    &mut rand,
                    &mut pond_queue,
                    &mut search_queue,
                    &mut visited,
                    &mut iter_stamp,
                    base_wx + dx,
                    pond_y,
                    base_wz + dz,
                    0,
                );
            }

            // Occasional subterranean karst pools in deep caves.
            for _ in 0..8 {
                let dx = rand.next_int_bounded(CHUNK_W as i32);
                let dz = rand.next_int_bounded(CHUNK_W as i32);
                let wx = base_wx + dx;
                let wz = base_wz + dz;
                let max_sy = window.get_terrain_height(wx, wz).unwrap_or(WATER_LEVEL) - 4;
                if max_sy <= 16 {
                    continue;
                }
                let mut py = 12 + rand.next_int_bounded(max_sy - 12);
                if window.get_block(wx, py, wz) == BlockId::Air {
                    while py > 12 && window.get_block(wx, py - 1, wz) == BlockId::Air {
                        py -= 1;
                    }
                    if py > 12 && window.get_block(wx, py - 1, wz).is_rock() {
                        try_place_pond_at(
                            window,
                            regions,
                            &mut rand,
                            &mut pond_queue,
                            &mut search_queue,
                            &mut visited,
                            &mut iter_stamp,
                            wx,
                            py,
                            wz,
                            0,
                        );
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn try_place_pond_at(
    window: &mut ChunkWindow<'_>,
    regions: &RegionCache,
    rand: &mut LcgRandom,
    pond_queue: &mut Vec<usize>,
    search_queue: &mut Vec<usize>,
    visited: &mut [u32; SEARCH_SIZE * SEARCH_SIZE],
    iter_stamp: &mut u32,
    start_wx: i32,
    pond_y: i32,
    start_wz: i32,
    depth: i32,
) {
    if depth > 2 || pond_y <= 2 || pond_y >= CHUNK_H as i32 - 3 {
        return;
    }
    let start_below = window.get_block(start_wx, pond_y - 1, start_wz);
    if !start_below.is_solid_collision() && !start_below.is_water_like() {
        return;
    }

    search_queue.clear();
    pond_queue.clear();
    *iter_stamp = iter_stamp.wrapping_add(1);
    let stamp = *iter_stamp;

    let start_idx = (MAP_OFFSET as usize) * SEARCH_SIZE + MAP_OFFSET as usize;
    visited[start_idx] = stamp;
    search_queue.push(start_idx);
    pond_queue.push(start_idx);

    let mut head = 0usize;
    let max_bound = MAP_OFFSET - 1;
    let min_bound = -(MAP_OFFSET - 1);

    while head < search_queue.len() {
        let idx = search_queue[head];
        head += 1;
        let px = (idx % SEARCH_SIZE) as i32 - MAP_OFFSET;
        let pz = (idx / SEARCH_SIZE) as i32 - MAP_OFFSET;

        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let ndx = px + dx;
            let ndz = pz + dz;
            if ndx <= min_bound || ndx >= max_bound || ndz <= min_bound || ndz >= max_bound {
                return;
            }
            let nidx = ((ndz + MAP_OFFSET) as usize) * SEARCH_SIZE + (ndx + MAP_OFFSET) as usize;
            if visited[nidx] == stamp {
                continue;
            }
            visited[nidx] = stamp;

            let wx = start_wx + ndx;
            let wz = start_wz + ndz;
            if depth == 0 && pond_y >= WATER_LEVEL - 1 && window.is_ocean(wx, wz) {
                return;
            }
            let below = window.get_block(wx, pond_y - 1, wz);
            if (!below.is_solid_collision() && !below.is_water_like())
                || below == BlockId::SaltWater
            {
                return;
            }
            let wall = window.get_block(wx, pond_y, wz);
            if wall == BlockId::SaltWater {
                return;
            }
            if !wall.is_solid_collision() && wall != BlockId::LakeIce {
                search_queue.push(nidx);
                pond_queue.push(nidx);
            }
        }
    }

    if pond_queue.len() < 4 {
        return;
    }

    let extra_depth = rand.next_float() > 0.5 && depth == 0;
    let with_seabed = extra_depth || pond_queue.len() > 16;

    for &idx in pond_queue.iter() {
        let ox = (idx % SEARCH_SIZE) as i32 - MAP_OFFSET;
        let oz = (idx / SEARCH_SIZE) as i32 - MAP_OFFSET;
        let wx = start_wx + ox;
        let wz = start_wz + oz;
        if !window.in_target(wx, wz) {
            continue;
        }

        let rx = wx.div_euclid(REGION_SIZE);
        let rz = wz.div_euclid(REGION_SIZE);
        let region = regions.get_region(rx, rz);
        let rx_f = wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
        let rz_f = wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
        let clim_step = region.climate_map.inner_size() as f32 / REGION_CHUNKS as f32;
        let c_val = region
            .climate_map
            .get_unpadded_color_lerped(rx_f * clim_step, rz_f * clim_step);
        let temp = Climate::get_scaled_adjusted_temperature_float((c_val >> 16) & 0xFF, pond_y - WATER_LEVEL);
        let rain_rel = Climate::get_rainfall((c_val >> 8) & 0xFF, pond_y) as f32 / 255.0;

        let fluid = if temp < -5.0 {
            BlockId::LakeIce
        } else {
            BlockId::Water
        };
        window.set_block(wx, pond_y, wz, fluid);
        let cur_rm = window.get_rain_height(wx, wz).unwrap_or(0);
        if pond_y > cur_rm {
            window.set_rain_height(wx, wz, pond_y);
        }

        if with_seabed {
            let below = window.get_block(wx, pond_y - 1, wz);
            if !below.is_water_like() && below != BlockId::LakeIce && below != BlockId::Mantle {
                let mut host_rock = BlockId::Granite;
                for dy in 1..6 {
                    let probe = window.get_block(wx, (pond_y - dy).max(1), wz);
                    if probe.is_rock() {
                        host_rock = probe;
                        break;
                    }
                }
                let bed = LakeBedRule::pick_for_basin(
                    temp,
                    rain_rel,
                    pond_y as f32 / CHUNK_H as f32,
                    false,
                    rand,
                    host_rock,
                );
                window.set_block(wx, pond_y - 1, wz, bed);
            }
        }
    }

    if extra_depth {
        try_place_pond_at(
            window,
            regions,
            rand,
            pond_queue,
            search_queue,
            visited,
            iter_stamp,
            start_wx,
            pond_y + 1,
            start_wz,
            depth + 1,
        );
    }
}
