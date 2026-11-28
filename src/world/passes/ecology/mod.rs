//! Pass 3 (Shrubs, Recursive Branching Trees & Canopy Forest Floor)
//! and Pass 4 Ecological Finish (Post-Tree Understory/Shore Patches, Rivulets & Alpine Snow).

#![allow(dead_code)]

pub mod block_patches;
pub mod canopy_floor;
pub mod rivulets;
pub mod snow_layer;
pub mod tree_generator;
pub mod tree_selector;

use crate::maths::LcgRandom;
use crate::world::block::BlockId;
use crate::world::chunk::{ChunkWindow, ColumnGenScratch, CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};
use crate::world::climate::Climate;
use crate::world::config::{WorldGenSettings, REGION_SIZE};
use crate::world::passes::terrain::landform_shaper::TerrainKernel;
use crate::world::regions::RegionCache;
use canopy_floor::CanopyOutline;

/// Pass 3: reads 3x3 Pass-2 neighbors, places pre-tree patches, shrubs, trees, and canopy floors into target.
pub fn run_ecology_pre_pass(
    center: ColumnGenScratch,
    neighbors: [Option<&ColumnGenScratch>; 9],
    seed: i64,
    regions: &RegionCache,
    settings: &WorldGenSettings,
) -> ColumnGenScratch {
    let mut target = center;
    if !settings.generate_vegetation {
        return target;
    }

    let mut window = ChunkWindow::new(&mut target, neighbors);
    block_patches::run_block_patches_pass(&mut window, seed, regions, settings, true);

    let mut outline = CanopyOutline::new();

    for scz in (window.target_cz - 1)..=(window.target_cz + 1) {
        for scx in (window.target_cx - 1)..=(window.target_cx + 1) {
            let base_wx = scx * CHUNK_W as i32;
            let base_wz = scz * CHUNK_W as i32;

            let mid_wx = base_wx + 8;
            let mid_wz = base_wz + 8;
            let rx = mid_wx.div_euclid(REGION_SIZE);
            let rz = mid_wz.div_euclid(REGION_SIZE);
            let region = regions.get_region(rx, rz);
            let rx_f = mid_wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
            let rz_f = mid_wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
            let clim_step = region.climate_map.inner_size() as f32 / REGION_CHUNKS as f32;
            let for_step = region.forest_map.inner_size() as f32 / REGION_CHUNKS as f32;
            let sh_step = region.shrub_map.inner_size() as f32 / REGION_CHUNKS as f32;

            let center_climate = region
                .climate_map
                .get_unpadded_color_lerped(rx_f * clim_step, rz_f * clim_step);
            let center_y = window.get_terrain_height(mid_wx, mid_wz).unwrap_or(WATER_LEVEL);
            let wetrel = Climate::get_rainfall((center_climate >> 8) & 0xFF, center_y) as f32 / 255.0;
            let temprel = ((center_climate >> 16) & 0xFF) as f32 / 255.0;
            let dryrel = 1.0 - wetrel;
            let drypenalty =
                1.0 - (2.0 * (dryrel - 0.5 + 1.5 * (temprel - 0.6).max(0.0))).clamp(0.0, 0.8);
            let wetboost = 1.0 + 3.0 * (wetrel - 0.75).max(0.0);

            let mut chunk_rand = LcgRandom::new(seed.wrapping_sub(87698));
            chunk_rand.init_position_seed_2d(scx, scz);

            // 1. Shrubs per 16x16 engine chunk
            let shrub_tries = (1.5 + chunk_rand.next_float() * 2.5).round() as i32;
            for t in 1..=shrub_tries {
                let mut try_rand = LcgRandom::new(seed.wrapping_sub(87698).wrapping_add(t as i64));
                try_rand.init_position_seed_2d(scx, scz);
                let dx = try_rand.next_int_bounded(CHUNK_W as i32);
                let dz = try_rand.next_int_bounded(CHUNK_W as i32);
                let wx = base_wx + dx;
                let wz = base_wz + dz;
                let Some(mut wy) = window.get_terrain_height(wx, wz) else {
                    continue;
                };
                if wy <= 2 || wy >= CHUNK_H as i32 - 15 {
                    continue;
                }
                if window.get_block(wx, wy + 1, wz).is_water_like()
                    || !window.get_block(wx, wy, wz).is_plant_substrate()
                    || window.is_tree_suppressed(wx, wy, wz)
                {
                    continue;
                }
                let p_rx_f = wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
                let p_rz_f = wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
                let p_reg = regions.get_region(wx.div_euclid(REGION_SIZE), wz.div_euclid(REGION_SIZE));
                let sh_val = (p_reg.shrub_map.get_unpadded_int_lerped(p_rx_f * sh_step, p_rz_f * sh_step)
                    + settings.global_forestation * 128.0)
                    .clamp(0.0, 255.0);
                let sh_norm = sh_val / 255.0;
                if try_rand.next_float() > (sh_norm * sh_norm).max(0.0025) {
                    continue;
                }
                let clim = p_reg
                    .climate_map
                    .get_unpadded_color_lerped(p_rx_f * clim_step, p_rz_f * clim_step);
                if let Some((species, size)) = tree_selector::pick_shrub_for_climate(&mut try_rand, clim, sh_val as i32, wy) {
                    wy += 1;
                    tree_generator::grow_tree_windowed(&mut window, None, wx, wy, wz, species, size, seed);
                }
            }

            // 2. Trees & canopy floor projection per 16x16 engine chunk
            let base_trees = 1.0 + chunk_rand.next_float() * 4.5;
            let tries_trees = (base_trees * drypenalty * wetboost).round().max(0.0) as i32;
            let mut trees_generated = 0i32;

            for t in (1..=tries_trees).rev() {
                let mut try_rand = LcgRandom::new(seed.wrapping_sub(87698).wrapping_add(t as i64));
                try_rand.init_position_seed_2d(scx, scz);
                let dx = try_rand.next_int_bounded(CHUNK_W as i32);
                let dz = try_rand.next_int_bounded(CHUNK_W as i32);
                let wx = base_wx + dx;
                let wz = base_wz + dz;
                let Some(mut wy) = window.get_terrain_height(wx, wz) else {
                    continue;
                };
                if wy <= 2 || wy >= CHUNK_H as i32 - 15 {
                    continue;
                }
                let mut underwater = false;
                let above_root = window.get_block(wx, wy + 1, wz);
                if above_root == BlockId::Water {
                    underwater = true;
                    if window.get_block(wx, wy + 2, wz).is_water_like() {
                        continue;
                    }
                } else if above_root.is_water_like() {
                    continue;
                }
                if !window.get_block(wx, wy, wz).is_plant_substrate()
                    || window.is_tree_suppressed(wx, wy, wz)
                {
                    continue;
                }

                let p_rx_f = wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
                let p_rz_f = wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
                let p_reg = regions.get_region(wx.div_euclid(REGION_SIZE), wz.div_euclid(REGION_SIZE));
                let tree_density = (p_reg
                    .forest_map
                    .get_unpadded_int_lerped(p_rx_f * for_step, p_rz_f * for_step)
                    + settings.global_forestation * 255.0)
                    .clamp(0.0, 255.0);
                let td_norm = tree_density / 255.0;
                if try_rand.next_float() > (td_norm * td_norm).max(0.0025)
                    || settings.global_forestation <= -1.0
                {
                    continue;
                }
                let clim = p_reg
                    .climate_map
                    .get_unpadded_color_lerped(p_rx_f * clim_step, p_rz_f * clim_step);

                if let Some((species, size)) = tree_selector::pick_tree_for_climate(
                    &mut try_rand,
                    clim,
                    tree_density as i32,
                    wy,
                    underwater,
                ) {
                    let root_surf_y = wy;
                    let temp_t = Climate::get_scaled_adjusted_temperature_float(
                        (clim >> 16) & 0xFF,
                        root_surf_y - WATER_LEVEL,
                    );
                    let rain_i = Climate::get_rainfall((clim >> 8) & 0xFF, root_surf_y);
                    let rain_rel_t = rain_i as f32 / 255.0;
                    let fert_h = ((root_surf_y - WATER_LEVEL) as f32
                        / (CHUNK_H as i32 - WATER_LEVEL) as f32)
                        .max(0.0);
                    let fert_rel_t =
                        Climate::get_fertility(rain_i, temp_t, fert_h) as f32 / 255.0;

                    outline.clear();
                    wy += 1;
                    tree_generator::grow_tree_windowed(
                        &mut window,
                        Some(&mut outline),
                        wx,
                        wy,
                        wz,
                        species,
                        size,
                        seed,
                    );
                    canopy_floor::apply_forest_floor_from_canopy(
                        &mut window,
                        &mut outline,
                        wx,
                        root_surf_y,
                        wz,
                        td_norm,
                        fert_rel_t,
                        temp_t,
                        rain_rel_t,
                    );
                    let _ = trees_generated;
                    trees_generated += 1;
                }
            }
        }
    }

    target
}

/// Pass 4 ecological finish: reads 3x3 Pass-3 neighbors (with full tree canopies),
/// runs post-tree block patches, mountain rivulets, and snow cover into target.
pub fn run_ecology_post_pass(
    window: &mut ChunkWindow<'_>,
    kernel: &TerrainKernel,
    regions: &RegionCache,
    settings: &WorldGenSettings,
) {
    block_patches::run_block_patches_pass(window, kernel.seed, regions, settings, false);
    rivulets::run_rivulets_pass(window, kernel, regions);
    snow_layer::run_snow_layer_pass(window, kernel, regions);
}
