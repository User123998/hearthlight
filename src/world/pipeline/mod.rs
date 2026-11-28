//! Multi-pass world generation pipeline orchestration, synchronous staged synthesis
//! helper (`WorldPipeline`), spawn finder, staging cache, and async coordinator.

#![allow(dead_code)]

pub mod coordinator;
pub mod spawn;
pub mod stages;
pub mod staging_cache;

use crate::world::chunk::ChunkColumn;
use crate::world::config::WorldGenSettings;
use crate::world::passes::terrain::landform_shaper::sample_climate_at as sample_terrain_climate;
use stages::StageExecutor;
use staging_cache::{to_borrowed, StagingCache};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct WorldPipeline {
    pub executor: Arc<StageExecutor>,
    sync_cache: Arc<Mutex<StagingCache>>,
}

impl WorldPipeline {
    pub fn new(seed: u64) -> Self {
        Self::with_settings(seed, WorldGenSettings::default())
    }

    pub fn with_settings(seed: u64, settings: WorldGenSettings) -> Self {
        Self {
            executor: Arc::new(StageExecutor::new(seed as i64, settings)),
            sync_cache: Arc::new(Mutex::new(StagingCache::new())),
        }
    }

    pub fn set_region_cache_limit(&self, cap: usize) {
        self.executor.regions.set_max_entries(cap);
    }

    pub fn cached_region_count(&self) -> usize {
        self.executor.regions.len()
    }

    pub fn sample_climate_at(&self, wx: i32, wy: i32, wz: i32) -> (f32, f32) {
        sample_terrain_climate(&self.executor.regions, wx, wy, wz)
    }

    pub fn find_safe_spawn(&self) -> (f32, f32, f32) {
        spawn::find_scenic_spawn(&self.executor.kernel, &self.executor.regions)
    }

    /// Synchronously executes full 4-pass neighborhood-aware generation for chunk `(cx, cz)`,
    /// memoizing intermediate Pass 1/2/3 rings cleanly across nearby calls.
    pub fn generate_chunk_staged(&self, cx: i32, cz: i32) -> ChunkColumn {
        let mut p1_needed = Vec::new();
        let mut p2_needed = Vec::new();
        let mut p3_needed = Vec::new();

        {
            let guard = self.sync_cache.lock().unwrap();
            for dz in -3..=3 {
                for dx in -3..=3 {
                    let k = (cx + dx, cz + dz);
                    if !guard.pass1.contains_key(&k) {
                        p1_needed.push(k);
                    }
                }
            }
            for dz in -2..=2 {
                for dx in -2..=2 {
                    let k = (cx + dx, cz + dz);
                    if !guard.pass2.contains_key(&k) {
                        p2_needed.push(k);
                    }
                }
            }
            for dz in -1..=1 {
                for dx in -1..=1 {
                    let k = (cx + dx, cz + dz);
                    if !guard.pass3.contains_key(&k) {
                        p3_needed.push(k);
                    }
                }
            }
        }

        if !p1_needed.is_empty() {
            let mut computed = Vec::with_capacity(p1_needed.len());
            for k in p1_needed {
                computed.push((k, Arc::new(self.executor.run_pass_1(k.0, k.1))));
            }
            let mut guard = self.sync_cache.lock().unwrap();
            for (k, v) in computed {
                guard.pass1.insert(k, v);
            }
        }

        for k in p2_needed {
            let (center, neighbors) = {
                let guard = self.sync_cache.lock().unwrap();
                let c = (*guard.pass1[&k]).clone();
                let n = StagingCache::gather_3x3(&guard.pass1, k.0, k.1).unwrap();
                (c, n)
            };
            let out = Arc::new(self.executor.run_pass_2(center, to_borrowed(&neighbors)));
            self.sync_cache.lock().unwrap().pass2.insert(k, out);
        }

        for k in p3_needed {
            let (center, neighbors) = {
                let guard = self.sync_cache.lock().unwrap();
                let c = (*guard.pass2[&k]).clone();
                let n = StagingCache::gather_3x3(&guard.pass2, k.0, k.1).unwrap();
                (c, n)
            };
            let out = Arc::new(self.executor.run_pass_3(center, to_borrowed(&neighbors)));
            self.sync_cache.lock().unwrap().pass3.insert(k, out);
        }

        let (center, neighbors) = {
            let mut guard = self.sync_cache.lock().unwrap();
            let c = (*guard.pass3[&(cx, cz)]).clone();
            let n = StagingCache::gather_3x3(&guard.pass3, cx, cz).unwrap();
            guard.finalized.insert((cx, cz));
            (c, n)
        };
        let col = self.executor.run_pass_4(center, to_borrowed(&neighbors));

        // Keep synchronous cache bounded across large unit-test sweeps.
        let mut guard = self.sync_cache.lock().unwrap();
        if guard.pass1.len() > 256 || guard.pass2.len() > 196 || guard.pass3.len() > 144 {
            guard.prune(cx, cz, 5);
        }
        col
    }

    pub fn generate_grid_staged(
        &self,
        min_cx: i32,
        max_cx: i32,
        min_cz: i32,
        max_cz: i32,
    ) -> HashMap<(i32, i32), ChunkColumn> {
        let mut out = HashMap::new();
        for cz in min_cz..=max_cz {
            for cx in min_cx..=max_cx {
                out.insert((cx, cz), self.generate_chunk_staged(cx, cz));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::block::BlockId;
    use crate::world::chunk::{CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};

    #[test]
    fn worldgen_climate_snow_and_terrain_fidelity() {
        let seeds = [0x1234_5678u64, 0x51A7_E042_9C1D_7B33u64, 987_654_321u64];
        let mut seed_sea_means = Vec::with_capacity(seeds.len());

        for &seed in &seeds {
            let gen = WorldPipeline::new(seed);
            let (sx, sy, sz) = gen.find_safe_spawn();
            let scx = (sx.floor() as i32).div_euclid(CHUNK_W as i32);
            let scz = (sz.floor() as i32).div_euclid(CHUNK_W as i32);

            let mut total_cols = 0usize;
            let mut land_cols = 0usize;
            let mut snow_on_land = 0usize;
            let mut warm_snow = 0usize;
            let mut ocean_surface_anomalies = 0usize;
            let mut sea_temp_sum = 0.0f64;

            for dcz in -2..=2 {
                for dcx in -2..=2 {
                    let cx = scx + dcx;
                    let cz = scz + dcz;
                    let col = gen.generate_chunk_staged(cx, cz);
                    for lz in 0..CHUNK_W {
                        for lx in 0..CHUNK_W {
                            total_cols += 1;
                            let wx = cx * (CHUNK_W as i32) + lx as i32;
                            let wz = cz * (CHUNK_W as i32) + lz as i32;
                            let hy = col.heightmap[lz * CHUNK_W + lx] as usize;
                            let top = col.get_block(lx, hy, lz);
                            let above = if hy + 1 < CHUNK_H {
                                col.get_block(lx, hy + 1, lz)
                            } else {
                                BlockId::Air
                            };
                            let sea_surf = col.get_block(lx, (WATER_LEVEL - 1) as usize, lz);
                            let above_sea = col.get_block(lx, WATER_LEVEL as usize, lz);

                            let (sea_t, _) = gen.sample_climate_at(wx, WATER_LEVEL, wz);
                            let (surf_t, _) = gen.sample_climate_at(wx, hy as i32, wz);
                            sea_temp_sum += sea_t as f64;

                            if sea_surf == BlockId::SaltWater || sea_surf == BlockId::Water {
                                if above_sea != BlockId::Air && above_sea != BlockId::LakeIce {
                                    ocean_surface_anomalies += 1;
                                }
                            } else if hy as i32 >= WATER_LEVEL {
                                land_cols += 1;
                                let has_snow = top == BlockId::Snow
                                    || above == BlockId::Snow
                                    || top == BlockId::GlacierIce;
                                if has_snow {
                                    snow_on_land += 1;
                                    if surf_t > 0.5 {
                                        warm_snow += 1;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            let mean_sea_t = (sea_temp_sum / (total_cols as f64)) as f32;
            seed_sea_means.push(mean_sea_t);
            eprintln!(
                "DIAG seed={seed}: spawn=({sx:.1},{sy:.1},{sz:.1}) land={land_cols} snow={snow_on_land} warm_snow={warm_snow} mean_seaT={mean_sea_t:.1}"
            );
            assert_eq!(warm_snow, 0, "snow must never spawn above +0.5 C (seed {seed})");
            assert_eq!(
                ocean_surface_anomalies, 0,
                "spawn area water surface must be clean (seed {seed})"
            );
        }

        let min_seed_t = seed_sea_means.iter().copied().fold(f32::INFINITY, f32::min);
        let max_seed_t = seed_sea_means.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        assert!(
            max_seed_t - min_seed_t >= 3.0,
            "different world seeds must sample distinct starting latitudes: {seed_sea_means:?}"
        );

        // Locate an interior ocean cell via region ocean_map and verify SaltWater surface integrity.
        let ocean_gen = WorldPipeline::new(0x1234_5678u64);
        let mut found_ocean_chunk = None;
        'search: for rx in 0..=16 {
            for rz in -4..=4 {
                let reg = ocean_gen.executor.regions.get_region(rx, rz);
                let inner = reg.ocean_map.inner_size();
                for oz in 1..(inner - 1) {
                    for ox in 1..(inner - 1) {
                        if reg.ocean_map.get_unpadded_int(ox, oz) >= 220 {
                            let ocx = rx * REGION_CHUNKS + (ox * REGION_CHUNKS) / inner;
                            let ocz = rz * REGION_CHUNKS + (oz * REGION_CHUNKS) / inner;
                            found_ocean_chunk = Some((ocx, ocz));
                            break 'search;
                        }
                    }
                }
            }
        }
        let (ocx, ocz) = found_ocean_chunk.expect("must locate oceanic region cell");
        let ocol = ocean_gen.generate_chunk_staged(ocx, ocz);
        let mut ocean_cols = 0usize;
        let mut ocean_anomalies = 0usize;
        let sea_y = (WATER_LEVEL - 1) as usize;
        for lz in 0..CHUNK_W {
            for lx in 0..CHUNK_W {
                if ocol.get_block(lx, sea_y, lz) == BlockId::SaltWater {
                    ocean_cols += 1;
                    for y in (sea_y + 1)..CHUNK_H {
                        let b = ocol.get_block(lx, y, lz);
                        if b != BlockId::Air && b != BlockId::LakeIce {
                            ocean_anomalies += 1;
                            break;
                        }
                    }
                }
            }
        }
        eprintln!("DIAG ocean chunk ({ocx},{ocz}): ocean_cols={ocean_cols} anomalies={ocean_anomalies}");
        assert!(ocean_cols > 0, "expected ocean columns in chunk ({ocx},{ocz})");
        assert_eq!(ocean_anomalies, 0, "ocean surface must be clean");

        // Verify polar latitude still generates natural snow caps when temp drops below freezing.
        let mut arctic_snow = 0usize;
        for dcx in 0..2 {
            let col = ocean_gen.generate_chunk_staged(dcx, -2000);
            for lz in 0..CHUNK_W {
                for lx in 0..CHUNK_W {
                    let hy = col.heightmap[lz * CHUNK_W + lx] as usize;
                    let top = col.get_block(lx, hy, lz);
                    let above = if hy + 1 < CHUNK_H {
                        col.get_block(lx, hy + 1, lz)
                    } else {
                        BlockId::Air
                    };
                    if top == BlockId::Snow || above == BlockId::Snow || top == BlockId::GlacierIce {
                        arctic_snow += 1;
                    }
                }
            }
        }
        eprintln!("DIAG polar (-2000) snow blocks = {arctic_snow}");
        assert!(arctic_snow > 20, "polar latitude must naturally accumulate snow/glacier");
    }
}
