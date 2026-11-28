//! Pre-tree and post-tree ecological patches: meadow wildflowers, shaded ferns,
//! forest mushrooms, shoreline reeds/papyrus/tule, spiny dry shrubs, and desert cacti.

#![allow(dead_code)]

use crate::maths::LcgRandom;
use crate::world::block::BlockId;
use crate::world::chunk::{ChunkWindow, CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};
use crate::world::climate::Climate;
use crate::world::config::{BlockPatchSpec, PatchPlacement, WorldGenSettings, DEFAULT_PATCHES, REGION_SIZE};
use crate::world::regions::RegionCache;

pub fn run_block_patches_pass(
    window: &mut ChunkWindow<'_>,
    seed: i64,
    regions: &RegionCache,
    settings: &WorldGenSettings,
    pre_tree_pass: bool,
) {
    if !settings.generate_vegetation {
        return;
    }

    for scz in (window.target_cz - 1)..=(window.target_cz + 1) {
        for scx in (window.target_cx - 1)..=(window.target_cx + 1) {
            let chunk_wx0 = scx * CHUNK_W as i32;
            let chunk_wz0 = scz * CHUNK_W as i32;

            for (pi, patch) in DEFAULT_PATCHES.iter().enumerate() {
                if patch.pre_tree_pass != pre_tree_pass || patch.blocks.is_empty() {
                    continue;
                }
                let mut iter_rand = LcgRandom::new(seed.wrapping_sub(87698).wrapping_add(pi as i64));
                iter_rand.init_position_seed_2d(scx, scz);

                // Scale per-chunk chance from 32x32 reference -> 16x16 engine chunks (* 0.25)
                let mut chance = patch.chance * 0.25;
                while chance > 0.0 {
                    let r = iter_rand.next_float();
                    let run = chance >= 1.0 || r < chance;
                    chance -= 1.0;
                    if !run {
                        continue;
                    }
                    let dx = iter_rand.next_int_bounded(CHUNK_W as i32);
                    let dz = iter_rand.next_int_bounded(CHUNK_W as i32);
                    let center_wx = chunk_wx0 + dx;
                    let center_wz = chunk_wz0 + dz;

                    let Some(center_y) = window.get_terrain_height(center_wx, center_wz) else {
                        continue;
                    };
                    if center_y <= 2 || center_y >= CHUNK_H as i32 - 12 {
                        continue;
                    }

                    let rx = center_wx.div_euclid(REGION_SIZE);
                    let rz = center_wz.div_euclid(REGION_SIZE);
                    let region = regions.get_region(rx, rz);
                    let rx_f = center_wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
                    let rz_f = center_wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
                    let clim_step = region.climate_map.inner_size() as f32 / REGION_CHUNKS as f32;
                    let c_val = region
                        .climate_map
                        .get_unpadded_color_lerped(rx_f * clim_step, rz_f * clim_step);
                    let temp = Climate::get_scaled_adjusted_temperature_float(
                        (c_val >> 16) & 0xFF,
                        center_y - WATER_LEVEL,
                    );
                    let rain_i = Climate::get_rainfall((c_val >> 8) & 0xFF, center_y);
                    let rain_rel = rain_i as f32 / 255.0;
                    let fert_rel = Climate::get_fertility(
                        rain_i,
                        temp,
                        (center_y as f32 / CHUNK_H as f32).clamp(0.0, 1.0),
                    ) as f32
                        / 255.0;
                    let for_step = region.forest_map.inner_size() as f32 / REGION_CHUNKS as f32;
                    let forest_rel = ((region
                        .forest_map
                        .get_unpadded_int_lerped(rx_f * for_step, rz_f * for_step)
                        / 255.0)
                        + settings.global_forestation)
                        .clamp(0.0, 1.0);
                    let sh_step = region.shrub_map.inner_size() as f32 / REGION_CHUNKS as f32;
                    let shrub_rel = (region
                        .shrub_map
                        .get_unpadded_int_lerped(rx_f * sh_step, rz_f * sh_step)
                        / 255.0)
                        .clamp(0.0, 1.0);
                    let y_rel = ((center_y - WATER_LEVEL) as f32
                        / (CHUNK_H as i32 - WATER_LEVEL) as f32)
                        .clamp(-0.5, 1.0);

                    if !patch
                        .climate
                        .matches(temp, rain_rel, forest_rel, shrub_rel, fert_rel, y_rel)
                    {
                        continue;
                    }

                    if let Some(code) = patch.map_code {
                        let density = region.sample_patch_density(code, center_wx, center_wz);
                        if iter_rand.next_float() > density {
                            continue;
                        }
                    }

                    if !matches_placement_at(window, patch, center_wx, center_y, center_wz) {
                        continue;
                    }

                    place_patch_cluster(window, patch, center_wx, center_wz, &mut iter_rand);
                }
            }
        }
    }
}

fn matches_placement_at(
    window: &ChunkWindow<'_>,
    patch: &BlockPatchSpec,
    wx: i32,
    surf_y: i32,
    wz: i32,
) -> bool {
    match patch.placement {
        PatchPlacement::OnSurface => {
            if surf_y < WATER_LEVEL {
                return false;
            }
            let ground = window.get_block(wx, surf_y, wz);
            let above = window.get_block(wx, surf_y + 1, wz);
            (ground.is_plant_substrate()
                || matches!(
                    ground,
                    BlockId::GraniteSand | BlockId::SandstoneSand | BlockId::RedSandstoneSand
                ))
                && (above == BlockId::Air || matches!(above, BlockId::TallGrassShort))
        }
        PatchPlacement::UnderTrees | PatchPlacement::OnTrees => {
            if surf_y < WATER_LEVEL {
                return false;
            }
            let ground = window.get_block(wx, surf_y, wz);
            if !ground.is_plant_substrate() {
                return false;
            }
            for dy in 2..=16 {
                let b = window.get_block(wx, (surf_y + dy).min(CHUNK_H as i32 - 2), wz);
                if b.is_leaves() || b.is_log() {
                    return true;
                }
            }
            false
        }
        PatchPlacement::NearWater | PatchPlacement::NearSeaWater => {
            if surf_y < WATER_LEVEL - 1 || window.is_ocean(wx, wz) {
                return false;
            }
            let mut near_freshwater = false;
            for &(dx, dz) in &[(1, 0), (-1, 0), (0, 1), (0, -1), (2, 0), (0, 2)] {
                let ny = window.get_terrain_height(wx + dx, wz + dz).unwrap_or(surf_y);
                let up = window.get_block(wx + dx, ny + 1, wz + dz);
                if up == BlockId::Water {
                    near_freshwater = true;
                    break;
                }
            }
            near_freshwater && window.get_block(wx, surf_y, wz).is_plant_substrate()
        }
        PatchPlacement::UnderWater | PatchPlacement::UnderSeaWater => {
            window.get_block(wx, surf_y + 1, wz).is_water_like()
        }
        PatchPlacement::OnSurfacePlusUnderTrees => {
            surf_y >= WATER_LEVEL && window.get_block(wx, surf_y, wz).is_plant_substrate()
        }
    }
}

fn place_patch_cluster(
    window: &mut ChunkWindow<'_>,
    patch: &BlockPatchSpec,
    center_wx: i32,
    center_wz: i32,
    rand: &mut LcgRandom,
) {
    let mut off_x = patch.offset_x;
    let mut off_z = patch.offset_z;
    let mut qty_gen = patch.quantity;
    let count = qty_gen.next_float(1.0, rand).round().max(1.0) as i32;

    for _ in 0..count {
        let wx = center_wx + off_x.next_float(1.0, rand).round() as i32;
        let wz = center_wz + off_z.next_float(1.0, rand).round() as i32;
        let idx = rand.next_int_bounded(patch.blocks.len() as i32) as usize;
        let block = patch.blocks[idx];

        if !window.in_target(wx, wz) {
            continue;
        }
        let Some(surf_y) = window.get_terrain_height(wx, wz) else {
            continue;
        };
        if surf_y <= 2 || surf_y >= CHUNK_H as i32 - 3 {
            continue;
        }
        if !matches_placement_at(window, patch, wx, surf_y, wz) {
            continue;
        }
        let above = window.get_block(wx, surf_y + 1, wz);
        if above != BlockId::Air
            && !matches!(
                above,
                BlockId::TallGrassShort | BlockId::TallGrassMedium | BlockId::TallGrassTall
            )
        {
            continue;
        }
        if matches!(block, BlockId::SaguaroCactus) {
            let h = 2 + rand.next_int_bounded(3);
            for dy in 1..=h {
                if surf_y + dy < CHUNK_H as i32 - 2
                    && window.get_block(wx, surf_y + dy, wz) == BlockId::Air
                {
                    window.set_block(wx, surf_y + dy, wz, BlockId::SaguaroCactus);
                }
            }
            window.set_rain_height(wx, wz, surf_y + h);
        } else {
            window.set_block(wx, surf_y + 1, wz, block);
            window.set_rain_height(wx, wz, surf_y + 1);
        }
    }
}
