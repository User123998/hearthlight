//! Pass 2c (Structures): seeded procedural ruins, megalith rings, and buried cellars
//! with local cobblestone adaptation, terrain slope validation, and tree/rivulet suppression.

#![allow(dead_code)]

use crate::maths::LcgRandom;
use crate::world::block::BlockId;
use crate::world::chunk::{ChunkWindow, SuppressionBox, CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};
use crate::world::climate::Climate;
use crate::world::config::{
    SchematicBlockKind, StructureArchetype, StructurePlacementMode, WorldGenSettings,
    DEFAULT_STRUCTURES, MACRO_CHUNK_SIZE, REGION_SIZE,
};
use crate::world::regions::RegionCache;

#[inline]
fn rotate_footprint(dx: i32, dz: i32, sx: i32, sz: i32, rot: i32) -> (i32, i32) {
    match rot & 3 {
        1 => (sz - 1 - dz, dx),
        2 => (sx - 1 - dx, sz - 1 - dz),
        3 => (dz, sx - 1 - dx),
        _ => (dx, dz),
    }
}

pub fn run_structures_pass(
    window: &mut ChunkWindow<'_>,
    seed: i64,
    regions: &RegionCache,
    settings: &WorldGenSettings,
) {
    if !settings.generate_structures {
        return;
    }

    let mcx_base = (window.target_cx * CHUNK_W as i32).div_euclid(MACRO_CHUNK_SIZE);
    let mcz_base = (window.target_cz * CHUNK_W as i32).div_euclid(MACRO_CHUNK_SIZE);
    let tgt_wx0 = window.target_cx * CHUNK_W as i32;
    let tgt_wz0 = window.target_cz * CHUNK_W as i32;

    for (arch_idx, arch) in DEFAULT_STRUCTURES.iter().enumerate() {
        let arch_seed = seed.wrapping_add(1090).wrapping_add(arch_idx as i64 * 4999);
        let mut rand = LcgRandom::new(arch_seed);

        for mcz in (mcz_base - 1)..=(mcz_base + 1) {
            for mcx in (mcx_base - 1)..=(mcx_base + 1) {
                rand.init_position_seed_2d(mcx, mcz);
                if rand.next_float() > arch.chance {
                    continue;
                }

                // Enforce macro-grid group spacing across `min_group_distance`.
                let spacing_cells = (arch.min_group_distance / MACRO_CHUNK_SIZE).max(2);
                let gcx = mcx.div_euclid(spacing_cells);
                let gcz = mcz.div_euclid(spacing_cells);
                let mut cell_rng = LcgRandom::new(arch_seed.wrapping_add(317));
                cell_rng.init_position_seed_2d(gcx, gcz);
                let win_mx = gcx * spacing_cells + cell_rng.next_int_bounded(spacing_cells);
                let win_mz = gcz * spacing_cells + cell_rng.next_int_bounded(spacing_cells);
                if mcx != win_mx || mcz != win_mz {
                    continue;
                }

                let rot = rand.next_int_bounded(4);
                let origin_wx = mcx * MACRO_CHUNK_SIZE + rand.next_int_bounded(MACRO_CHUNK_SIZE - arch.size_x.max(arch.size_z));
                let origin_wz = mcz * MACRO_CHUNK_SIZE + rand.next_int_bounded(MACRO_CHUNK_SIZE - arch.size_x.max(arch.size_z));

                let span_x = if (rot & 1) == 0 { arch.size_x } else { arch.size_z };
                let span_z = if (rot & 1) == 0 { arch.size_z } else { arch.size_x };

                if origin_wx + span_x + 2 < tgt_wx0
                    || origin_wz + span_z + 2 < tgt_wz0
                    || origin_wx - 2 >= tgt_wx0 + CHUNK_W as i32
                    || origin_wz - 2 >= tgt_wz0 + CHUNK_W as i32
                {
                    continue;
                }

                try_place_structure(window, regions, arch, origin_wx, origin_wz, span_x, span_z, rot, &mut rand);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn try_place_structure(
    window: &mut ChunkWindow<'_>,
    regions: &RegionCache,
    arch: &StructureArchetype,
    origin_wx: i32,
    origin_wz: i32,
    span_x: i32,
    span_z: i32,
    rot: i32,
    rand: &mut LcgRandom,
) {
    let mid_wx = origin_wx + span_x / 2;
    let mid_wz = origin_wz + span_z / 2;
    let Some(mid_surf) = window.get_terrain_height(mid_wx, mid_wz) else {
        return;
    };

    let rx = mid_wx.div_euclid(REGION_SIZE);
    let rz = mid_wz.div_euclid(REGION_SIZE);
    let region = regions.get_region(rx, rz);
    let rx_f = mid_wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
    let rz_f = mid_wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
    let clim_step = region.climate_map.inner_size() as f32 / REGION_CHUNKS as f32;
    let c_val = region
        .climate_map
        .get_unpadded_color_lerped(rx_f * clim_step, rz_f * clim_step);
    let temp = Climate::get_scaled_adjusted_temperature_float((c_val >> 16) & 0xFF, mid_surf - WATER_LEVEL);
    let rain_rel = Climate::get_rainfall((c_val >> 8) & 0xFF, mid_surf) as f32 / 255.0;
    if temp < arch.min_temp || temp > arch.max_temp || rain_rel < arch.min_rain || rain_rel > arch.max_rain {
        return;
    }

    let mut min_y = i32::MAX;
    let mut max_y = i32::MIN;
    let mut submerged = false;
    for dz in 0..span_z {
        for dx in 0..span_x {
            let wx = origin_wx + dx;
            let wz = origin_wz + dz;
            let Some(sy) = window.get_terrain_height(wx, wz) else {
                return;
            };
            min_y = min_y.min(sy);
            max_y = max_y.max(sy);
            if sy <= WATER_LEVEL || window.get_block(wx, sy + 1, wz).is_water_like() {
                submerged = true;
            }
        }
    }

    let base_y = match arch.placement {
        StructurePlacementMode::Surface | StructurePlacementMode::SurfaceRuin => {
            if submerged || max_y - min_y > arch.max_slope || min_y <= WATER_LEVEL + 1 {
                return;
            }
            min_y + 1 - arch.bury_depth
        }
        StructurePlacementMode::Underground => {
            let y = (mid_surf - arch.bury_depth).clamp(14, (CHUNK_H as i32 - 20).max(16));
            if y + arch.size_y + 4 >= mid_surf || !window.get_block(mid_wx, y, mid_wz).is_rock() {
                return;
            }
            y
        }
    };

    if base_y < 4 || base_y + arch.size_y >= CHUNK_H as i32 - 2 {
        return;
    }

    let local_rock = find_local_rock(window, mid_wx, min_y, mid_wz);

    window.add_suppression_box(SuppressionBox {
        min_x: origin_wx - 2,
        min_y: base_y - 2,
        min_z: origin_wz - 2,
        max_x: origin_wx + span_x + 2,
        max_y: base_y + arch.size_y + 4,
        max_z: origin_wz + span_z + 2,
        suppress_trees: arch.suppress_trees,
        suppress_rivulets: arch.suppress_rivulets,
    });

    // Clear surface grass inside footprint for surface builds & lay foundation infill down to solid ground.
    if matches!(
        arch.placement,
        StructurePlacementMode::Surface | StructurePlacementMode::SurfaceRuin
    ) {
        let cobble = SchematicBlockKind::Cobblestone.resolve(local_rock);
        for dz in 0..span_z {
            for dx in 0..span_x {
                let wx = origin_wx + dx;
                let wz = origin_wz + dz;
                if !window.in_target(wx, wz) {
                    continue;
                }
                for cy in base_y..=(base_y + arch.size_y) {
                    let cur = window.get_block(wx, cy, wz);
                    if cur != BlockId::Air && !cur.is_solid_collision() {
                        window.set_block(wx, cy, wz, BlockId::Air);
                    }
                }
                for fy in (min_y - 2).max(2)..base_y {
                    if !window.get_block(wx, fy, wz).is_solid_collision() {
                        window.set_block(wx, fy, wz, cobble);
                    }
                }
            }
        }
    }

    for vox in arch.voxels {
        let keep = rand.next_float() <= vox.decay_keep_prob;
        if !keep {
            continue;
        }
        let (rx_o, rz_o) = rotate_footprint(vox.dx, vox.dz, arch.size_x, arch.size_z, rot);
        let wx = origin_wx + rx_o;
        let wy = base_y + vox.dy;
        let wz = origin_wz + rz_o;
        let blk = vox.kind.resolve(local_rock);
        if blk == BlockId::Air {
            window.set_block(wx, wy, wz, BlockId::Air);
        } else {
            window.set_block(wx, wy, wz, blk);
            if window.in_target(wx, wz) {
                let prev_rm = window.get_rain_height(wx, wz).unwrap_or(0);
                if wy > prev_rm {
                    window.set_rain_height(wx, wz, wy);
                }
            }
        }
    }
}

#[inline]
fn find_local_rock(window: &ChunkWindow<'_>, wx: i32, start_y: i32, wz: i32) -> BlockId {
    for dy in 0..10 {
        let y = (start_y - dy).max(2);
        let b = window.get_block(wx, y, wz);
        if b.is_rock() {
            return b;
        }
    }
    BlockId::Granite
}
