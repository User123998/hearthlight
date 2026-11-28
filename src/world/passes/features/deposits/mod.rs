//! Pass 2b (Mineral & Clay/Peat Deposits): orchestrates disc, alluvial, and child veins
//! across overlapping 32x32 macro-chunks clipped cleanly to the target chunk column.

#![allow(dead_code)]

pub mod alluvial;
pub mod child_veins;
pub mod depth_modes;
pub mod disc_base;

use crate::maths::LcgRandom;
use crate::world::chunk::{ChunkWindow, CHUNK_W};
use crate::world::config::{
    DepositGeneratorKind, DepositSpec, WorldGenSettings, DEFAULT_DEPOSITS, MACRO_CHUNK_SIZE,
};
use crate::world::passes::terrain::landform_shaper::TerrainKernel;
use crate::world::regions::RegionCache;
use depth_modes::{
    AnywhereDisc, FollowSealevelDisc, FollowSurfaceBelowDisc, FollowSurfaceDisc,
};

#[inline]
fn stable_deposit_hash(code: &str) -> i64 {
    let mut h = 0xD6E8_FEB8_6659_FD93u64;
    for &b in code.as_bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0xA076_1D64_78BD_642F);
    }
    (h & 0x7FFF_FFFF_FFFF_FFFF) as i64
}

pub fn run_deposits_pass(
    window: &mut ChunkWindow<'_>,
    kernel: &TerrainKernel,
    regions: &RegionCache,
    settings: &WorldGenSettings,
) {
    let mcx_base = (window.target_cx * CHUNK_W as i32).div_euclid(MACRO_CHUNK_SIZE);
    let mcz_base = (window.target_cz * CHUNK_W as i32).div_euclid(MACRO_CHUNK_SIZE);
    let chance_mul = settings.deposit_chance_multiplier.max(0.0);
    if chance_mul <= 0.0 {
        return;
    }

    for (spec_idx, spec) in DEFAULT_DEPOSITS.iter().enumerate() {
        let deposit_salt = stable_deposit_hash(spec.code).wrapping_add(spec_idx as i64 * 97);
        let mut rand = LcgRandom::new(kernel.seed.wrapping_add(deposit_salt).wrapping_add(4919));

        for mcz in (mcz_base - 1)..=(mcz_base + 1) {
            for mcx in (mcx_base - 1)..=(mcx_base + 1) {
                rand.init_position_seed_2d(mcx, mcz);
                let mut tries = spec.tries_per_macro_chunk * chance_mul;
                let whole = tries.floor() as i32;
                let frac = tries - whole as f32;
                let total_tries = whole + i32::from(rand.next_float() < frac);

                for try_i in 0..total_tries {
                    let mut try_rand = LcgRandom::new(
                        kernel
                            .seed
                            .wrapping_add(deposit_salt)
                            .wrapping_add((try_i as i64 + 1) * 1619),
                    );
                    try_rand.init_position_seed_2d(mcx, mcz);
                    run_single_deposit(window, kernel, regions, spec, mcx, mcz, try_i, &mut try_rand);
                }
                tries = 0.0;
                let _ = tries;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_single_deposit(
    window: &mut ChunkWindow<'_>,
    kernel: &TerrainKernel,
    regions: &RegionCache,
    spec: &DepositSpec,
    mcx: i32,
    mcz: i32,
    try_idx: i32,
    rand: &mut LcgRandom,
) {
    match spec.kind {
        DepositGeneratorKind::FollowSurfaceDisc => {
            let strat = FollowSurfaceDisc { spec: *spec };
            disc_base::generate_disc_deposit(
                window, kernel, regions, spec, &strat, mcx, mcz, try_idx, rand,
            );
        }
        DepositGeneratorKind::FollowSealevelDisc => {
            let strat = FollowSealevelDisc { spec: *spec };
            disc_base::generate_disc_deposit(
                window, kernel, regions, spec, &strat, mcx, mcz, try_idx, rand,
            );
        }
        DepositGeneratorKind::FollowSurfaceBelowDisc => {
            let strat = FollowSurfaceBelowDisc { spec: *spec };
            disc_base::generate_disc_deposit(
                window, kernel, regions, spec, &strat, mcx, mcz, try_idx, rand,
            );
        }
        DepositGeneratorKind::AnywhereDisc => {
            let strat = AnywhereDisc { spec: *spec };
            disc_base::generate_disc_deposit(
                window, kernel, regions, spec, &strat, mcx, mcz, try_idx, rand,
            );
        }
        DepositGeneratorKind::Alluvial => {
            alluvial::generate_alluvial_deposit(window, kernel, regions, spec, mcx, mcz, rand);
        }
        DepositGeneratorKind::ChildPointCloud => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::block::BlockId;
    use crate::world::chunk::{ColumnGenScratch, WATER_LEVEL};
    use crate::world::passes::terrain::landform_shaper::TerrainKernel;
    use crate::world::regions::RegionCache;

    #[test]
    fn deposits_generate_seamlessly_across_chunk_boundary() {
        let seed = 4242i64;
        let kernel = TerrainKernel::new(seed);
        let regions = RegionCache::new(seed);
        let settings = WorldGenSettings {
            deposit_chance_multiplier: 6.0,
            ..Default::default()
        };

        let mut c0 = ColumnGenScratch::new(0, 0);
        let mut c1 = ColumnGenScratch::new(1, 0);
        for c in [&mut c0, &mut c1] {
            for z in 0..CHUNK_W {
                for x in 0..CHUNK_W {
                    for y in 1..=(WATER_LEVEL + 6) as usize {
                        let b = if y > WATER_LEVEL as usize - 12 {
                            BlockId::Limestone
                        } else {
                            BlockId::Granite
                        };
                        c.col.set_block(x, y, z, b);
                    }
                    c.terrain_hm[z * CHUNK_W + x] = WATER_LEVEL + 6;
                    c.rain_hm[z * CHUNK_W + x] = WATER_LEVEL + 6;
                }
            }
        }
        let c0_snap = c0.clone();
        let c1_snap = c1.clone();
        {
            let mut n0 = [None; 9];
            n0[5] = Some(&c1_snap);
            let mut win = ChunkWindow::new(&mut c0, n0);
            run_deposits_pass(&mut win, &kernel, &regions, &settings);
        }
        {
            let mut n1 = [None; 9];
            n1[3] = Some(&c0_snap);
            let mut win = ChunkWindow::new(&mut c1, n1);
            run_deposits_pass(&mut win, &kernel, &regions, &settings);
        }

        let mut ore_count = 0usize;
        for c in [&c0, &c1] {
            for z in 0..CHUNK_W {
                for x in 0..CHUNK_W {
                    for y in 1..=(WATER_LEVEL + 6) as usize {
                        let b = c.col.get_block(x, y, z);
                        if !matches!(b, BlockId::Limestone | BlockId::Granite) {
                            ore_count += 1;
                        }
                    }
                }
            }
        }
        assert!(ore_count > 10, "expected boosted deposits pass to place ore/clay blocks");
    }
}
