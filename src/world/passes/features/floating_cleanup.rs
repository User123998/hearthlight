//! Pass 2a (Floating Cleanup): 3D BFS connected-component remover matching `GenTerraPostProcess`:
//! eliminates disconnected airborne terrain islands up to 40 blocks inside a 41x41x41 search cube
//! above `WATER_LEVEL - 1`, and resyncs terrain/rain heightmaps past air & water.

#![allow(dead_code)]

use crate::world::block::BlockId;
use crate::world::chunk::{ChunkWindow, CHUNK_H, CHUNK_W, WATER_LEVEL};
use std::collections::{HashSet, VecDeque};

const MAX_ISLAND_BLOCKS: usize = 40;
const MAX_SEARCH_HALF_EXTENT: i32 = 20;

#[inline]
fn is_terrain_cleanup_candidate(b: BlockId) -> bool {
    (b.is_rock() || b.is_plant_substrate() || matches!(
        b,
        BlockId::GraniteGravel
            | BlockId::LimestoneGravel
            | BlockId::BasaltGravel
            | BlockId::MuddyGravel
            | BlockId::GraniteSand
            | BlockId::SandstoneSand
            | BlockId::RedSandstoneSand
            | BlockId::GlacierIce
            | BlockId::Snow
    )) && b != BlockId::Mantle
}

#[inline]
fn is_solid_support(b: BlockId) -> bool {
    b != BlockId::Air && b.is_solid_collision()
}

/// Checks via bounded 3D BFS whether `(start_wx, start_wy, start_wz)` belongs to a
/// small disconnected floating terrain island (`<= MAX_ISLAND_BLOCKS` voxels).
fn collect_floating_island_if_unanchored(
    window: &ChunkWindow<'_>,
    start_wx: i32,
    start_wy: i32,
    start_wz: i32,
    cleared: &HashSet<(i32, i32, i32)>,
) -> Option<Vec<(i32, i32, i32)>> {
    let win_min_x = (window.target_cx - 1) * CHUNK_W as i32;
    let win_max_x = (window.target_cx + 2) * CHUNK_W as i32 - 1;
    let win_min_z = (window.target_cz - 1) * CHUNK_W as i32;
    let win_max_z = (window.target_cz + 2) * CHUNK_W as i32 - 1;

    let mut visited = HashSet::with_capacity(64);
    let mut component = Vec::with_capacity(48);
    let mut queue = VecDeque::with_capacity(48);

    let start = (start_wx, start_wy, start_wz);
    visited.insert(start);
    queue.push_back(start);

    while let Some((x, y, z)) = queue.pop_front() {
        component.push((x, y, z));
        if component.len() > MAX_ISLAND_BLOCKS {
            return None;
        }

        for &(dx, dy, dz) in &[
            (1i32, 0i32, 0i32),
            (-1, 0, 0),
            (0, 1, 0),
            (0, -1, 0),
            (0, 0, 1),
            (0, 0, -1),
        ] {
            let nx = x + dx;
            let ny = y + dy;
            let nz = z + dz;
            if ny <= 1 || ny >= CHUNK_H as i32 - 1 {
                return None;
            }
            if ny < WATER_LEVEL - 2
                || (nx - start_wx).abs() > MAX_SEARCH_HALF_EXTENT
                || (ny - start_wy).abs() > MAX_SEARCH_HALF_EXTENT
                || (nz - start_wz).abs() > MAX_SEARCH_HALF_EXTENT
                || nx < win_min_x
                || nx > win_max_x
                || nz < win_min_z
                || nz > win_max_z
            {
                return None;
            }
            let np = (nx, ny, nz);
            if cleared.contains(&np) || visited.contains(&np) {
                continue;
            }
            let b = window.get_block(nx, ny, nz);
            if b == BlockId::Mantle {
                return None;
            }
            if is_terrain_cleanup_candidate(b) || is_solid_support(b) {
                visited.insert(np);
                queue.push_back(np);
            }
        }
    }

    Some(component)
}

pub fn remove_floating_rock_and_soil(window: &mut ChunkWindow<'_>) {
    let wx0 = window.target_cx * CHUNK_W as i32;
    let wz0 = window.target_cz * CHUNK_W as i32;
    let mut cleared: HashSet<(i32, i32, i32)> = HashSet::new();
    let min_y = (WATER_LEVEL - 1).max(2);

    for lz in 0..CHUNK_W as i32 {
        let wz = wz0 + lz;
        for lx in 0..CHUNK_W as i32 {
            let wx = wx0 + lx;
            let hm_y = window
                .get_terrain_height(wx, wz)
                .unwrap_or(WATER_LEVEL)
                .min(CHUNK_H as i32 - 3);
            let max_y = (hm_y + 2).min(CHUNK_H as i32 - 2);
            for wy in min_y..=max_y {
                if cleared.contains(&(wx, wy, wz)) {
                    continue;
                }
                let here = window.get_block(wx, wy, wz);
                if !is_terrain_cleanup_candidate(here) {
                    continue;
                }
                let below = window.get_block(wx, wy - 1, wz);
                if is_solid_support(below) {
                    continue;
                }
                if let Some(island) =
                    collect_floating_island_if_unanchored(window, wx, wy, wz, &cleared)
                {
                    for pos in island {
                        cleared.insert(pos);
                    }
                }
            }
        }
    }

    for (wx, wy, wz) in cleared {
        if !window.in_target(wx, wz) {
            continue;
        }
        let near_water = wy < WATER_LEVEL
            && [
                window.get_block(wx + 1, wy, wz),
                window.get_block(wx - 1, wy, wz),
                window.get_block(wx, wy, wz + 1),
                window.get_block(wx, wy, wz - 1),
                window.get_block(wx, wy + 1, wz),
            ]
            .into_iter()
            .any(|b| b.is_water_like());
        let replacement = if near_water {
            if window.is_ocean(wx, wz) {
                BlockId::SaltWater
            } else {
                BlockId::Water
            }
        } else {
            BlockId::Air
        };
        window.set_block(wx, wy, wz, replacement);

        // Clear any ambient tallgrass perched on the pruned floating surface.
        let up = window.get_block(wx, wy + 1, wz);
        if matches!(
            up,
            BlockId::TallGrassShort | BlockId::TallGrassMedium | BlockId::TallGrassTall
        ) {
            window.set_block(wx, wy + 1, wz, BlockId::Air);
        }
    }

    // Re-sync terrain_hm to the topmost solid block (skipping Air AND Water) and rain_hm to sky-hit.
    for lz in 0..CHUNK_W {
        for lx in 0..CHUNK_W {
            let idx = lz * CHUNK_W + lx;
            let mut y = window.target.terrain_hm[idx].clamp(1, CHUNK_H as i32 - 2) as usize;
            while y > 1 && !window.target.col.get_block(lx, y, lz).is_solid_collision() {
                y -= 1;
            }
            window.target.terrain_hm[idx] = y as i32;

            let mut ry = window.target.rain_hm[idx].clamp(1, CHUNK_H as i32 - 2) as usize;
            while ry > 1 && window.target.col.get_block(lx, ry, lz) == BlockId::Air {
                ry -= 1;
            }
            window.target.rain_hm[idx] = ry as i32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::chunk::ColumnGenScratch;

    #[test]
    fn prunes_floating_island_cluster_and_resyncs_heightmaps_over_ocean() {
        let mut target = ColumnGenScratch::new(0, 0);
        for z in 0..CHUNK_W {
            for x in 0..CHUNK_W {
                for y in 1..=95 {
                    target.col.set_block(x, y, z, BlockId::Granite);
                }
                for y in 96..WATER_LEVEL as usize {
                    target.col.set_block(x, y, z, BlockId::SaltWater);
                }
                target.terrain_hm[z * CHUNK_W + x] = 95;
                target.rain_hm[z * CHUNK_W + x] = WATER_LEVEL - 1;
                target.ocean_flags[z * CHUNK_W + x] = true;
            }
        }
        // Build an 18-block disconnected floating stone cluster at y=125..126 above ocean.
        for dz in 0..3 {
            for dx in 0..3 {
                target.col.set_block(6 + dx, 125, 6 + dz, BlockId::Granite);
                target.col.set_block(6 + dx, 126, 6 + dz, BlockId::HighFertilityGrassSoil);
                target.terrain_hm[(6 + dz) * CHUNK_W + (6 + dx)] = 126;
                target.rain_hm[(6 + dz) * CHUNK_W + (6 + dx)] = 126;
            }
        }

        let neighbors = [None, None, None, None, None, None, None, None, None];
        let mut win = ChunkWindow::new(&mut target, neighbors);
        remove_floating_rock_and_soil(&mut win);

        for dz in 0..3 {
            for dx in 0..3 {
                assert_eq!(target.col.get_block(6 + dx, 125, 6 + dz), BlockId::Air);
                assert_eq!(target.col.get_block(6 + dx, 126, 6 + dz), BlockId::Air);
                assert_eq!(target.terrain_hm[(6 + dz) * CHUNK_W + (6 + dx)], 95);
                assert_eq!(target.rain_hm[(6 + dz) * CHUNK_W + (6 + dx)], WATER_LEVEL - 1);
            }
        }
        assert_eq!(target.col.get_block(8, 95, 8), BlockId::Granite);
        assert_eq!(target.col.get_block(8, 109, 8), BlockId::SaltWater);
    }
}
