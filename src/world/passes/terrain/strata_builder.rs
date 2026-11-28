//! Geologic rock strata column synthesis across provinces, groups, and spectral thickness maps.

#![allow(dead_code)]

use super::landform_shaper::TerrainKernel;
use crate::world::block::BlockId;
use crate::world::chunk::{ColumnGenScratch, CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};
use crate::world::config::{
    RockGroup, StratumDirection, GEOLOGIC_PROVINCES, NUM_PROVINCES, NUM_STRATA, ROCK_STRATA_SPECS,
};
use crate::world::regions::RegionMap;

pub fn build_rock_strata_column(
    scratch: &mut ColumnGenScratch,
    kernel: &TerrainKernel,
    region: &RegionMap,
    rlx: i32,
    rlz: i32,
) {
    let gp_inner = region.lerped_provinces_inner_size() as f32;
    let gp_step = gp_inner / REGION_CHUNKS as f32;
    let chunk_gp_x = rlx as f32 * gp_step;
    let chunk_gp_z = rlz as f32 * gp_step;
    let wx0 = scratch.col.cx * CHUNK_W as i32;
    let wz0 = scratch.col.cz * CHUNK_W as i32;

    let mut prov_weights = [0.0f32; NUM_PROVINCES];
    let mut group_max = [0.0f32; 4];
    let mut group_cur = [0i32; 4];

    for lz in 0..CHUNK_W {
        for lx in 0..CHUNK_W {
            let col_idx = lz * CHUNK_W + lx;
            let mut y_lower = 1i32;
            let mut y_upper = scratch.terrain_hm[col_idx];
            if y_upper <= 1 {
                continue;
            }

            group_max.fill(0.0);
            group_cur.fill(0);

            region.lerped_provinces.weights_at(
                chunk_gp_x + (lx as f32 / CHUNK_W as f32) * gp_step,
                chunk_gp_z + (lz as f32 / CHUNK_W as f32) * gp_step,
                &mut prov_weights,
            );
            for (pi, &w) in prov_weights.iter().enumerate() {
                if w != 0.0 {
                    for g in 0..4 {
                        group_max[g] += GEOLOGIC_PROVINCES[pi].max_thickness[g] * w;
                    }
                }
            }

            let wx = (wx0 + lx as i32) as f64;
            let wz = (wz0 + lz as i32) as f64;
            let dist_x = kernel.strata_distort_x.noise_2d(wx, wz) as f32;
            let dist_z = kernel.strata_distort_z.noise_2d(wx, wz) as f32;
            let thick_distort = (1.0 + (dist_x + dist_z) / 90.0).clamp(0.9, 1.1);

            let mut stratum_id = -1i32;
            let mut stratum_idx = 0usize;
            let mut grp = 0usize;
            let mut strata_thick = 0.0f32;

            while y_lower <= y_upper {
                strata_thick -= 1.0;
                if strata_thick <= 0.0 {
                    stratum_id += 1;
                    if stratum_id as usize >= NUM_STRATA {
                        break;
                    }
                    stratum_idx = stratum_id as usize;
                    let spec = &ROCK_STRATA_SPECS[stratum_idx];
                    let rock_map = &region.rock_strata[stratum_idx];
                    let step = rock_map.inner_size() as f32 / REGION_CHUNKS as f32;
                    grp = spec.rock_group as usize;
                    let val = group_max[grp] * thick_distort - group_cur[grp] as f32;
                    let nx = (rlx as f32 * step + step * (lx as f32 + dist_x) / 16.0).max(-1.499);
                    let nz = (rlz as f32 * step + step * (lz as f32 + dist_z) / 16.0).max(-1.499);
                    strata_thick = val.min(rock_map.get_int_lerped_correctly(nx, nz));
                    if spec.rock_group == RockGroup::Sedimentary {
                        strata_thick -= ((y_upper - WATER_LEVEL).max(0) as f32) * 0.5;
                    }
                    if strata_thick < 2.0 {
                        strata_thick = -1.0;
                        continue;
                    }
                    if spec.block == BlockId::Granite {
                        let t = strata_thick as i32;
                        group_cur[grp] += t;
                        match spec.gen_dir {
                            StratumDirection::BottomUp => y_lower += t,
                            StratumDirection::TopDown => y_upper -= t,
                        }
                        continue;
                    }
                }

                group_cur[grp] += 1;
                let spec = &ROCK_STRATA_SPECS[stratum_idx];
                match spec.gen_dir {
                    StratumDirection::BottomUp => {
                        let y = y_lower as usize;
                        if y < CHUNK_H && scratch.col.get_block(lx, y, lz) == BlockId::Granite {
                            scratch.col.set_block(lx, y, lz, spec.block);
                        }
                        y_lower += 1;
                    }
                    StratumDirection::TopDown => {
                        let y = y_upper as usize;
                        if y < CHUNK_H && scratch.col.get_block(lx, y, lz) == BlockId::Granite {
                            scratch.col.set_block(lx, y, lz, spec.block);
                        }
                        y_upper -= 1;
                    }
                }
            }
        }
    }
}
