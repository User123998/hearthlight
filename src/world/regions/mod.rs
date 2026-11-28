//! 512x512 regional map synthesizer, sampler helpers, and LRU-bounded region cache.

#![allow(dead_code)]

pub mod climate_map;
pub mod geology_map;
pub mod landform_map;
pub mod ocean_map;
pub mod ore_maps;
pub mod patch_density_maps;
pub mod vegetation_maps;

use crate::maths::noise::layers::{PaddedGrid2D, WeightedIndexField2D};
use crate::world::chunk::{CHUNK_W, REGION_CHUNKS};
use crate::world::config::{WorldGenSettings, LANDFORM_PADDING, REGION_SIZE};
use climate_map::ClimateMapGenerator;
use geology_map::GeologyMapGenerator;
use landform_map::LandformMapGenerator;
use ocean_map::OceanMapGenerator;
use ore_maps::OreMapsGenerator;
use patch_density_maps::PatchDensityMapsGenerator;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use vegetation_maps::VegetationMapsGenerator;

pub struct RegionMap {
    pub region_x: i32,
    pub region_z: i32,
    pub climate_map: PaddedGrid2D,
    pub forest_map: PaddedGrid2D,
    pub shrub_map: PaddedGrid2D,
    pub flower_map: PaddedGrid2D,
    pub upheaval_map: PaddedGrid2D,
    pub ocean_map: PaddedGrid2D,
    pub beach_map: PaddedGrid2D,
    pub lerped_landforms: WeightedIndexField2D,
    pub lerped_provinces: WeightedIndexField2D,
    pub rock_strata: Vec<PaddedGrid2D>,
    pub ore_distort_top: PaddedGrid2D,
    pub ore_distort_bottom: PaddedGrid2D,
    pub ore_maps: HashMap<&'static str, PaddedGrid2D>,
    pub patch_maps: HashMap<&'static str, PaddedGrid2D>,
}

impl RegionMap {
    #[inline]
    pub fn lerped_landforms_inner_size(&self) -> i32 {
        self.lerped_landforms.size_x as i32 - 2 * LANDFORM_PADDING
    }

    #[inline]
    pub fn lerped_provinces_inner_size(&self) -> i32 {
        self.lerped_provinces.size_x as i32
            - self.lerped_provinces.top_left_padding
            - self.lerped_provinces.bot_right_padding
    }

    #[inline]
    fn sample_normalized_padded(&self, grid: &PaddedGrid2D, wx: i32, wz: i32) -> f32 {
        let rx_f = wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
        let rz_f = wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
        let step = grid.inner_size() as f32 / REGION_CHUNKS as f32;
        (grid.get_unpadded_int_lerped(rx_f * step, rz_f * step) / 255.0).clamp(0.0, 1.0)
    }

    #[inline]
    pub fn sample_ore_density(&self, code: &str, wx: i32, wz: i32) -> f32 {
        self.ore_maps
            .get(code)
            .map(|grid| self.sample_normalized_padded(grid, wx, wz))
            .unwrap_or(1.0)
    }

    #[inline]
    pub fn sample_patch_density(&self, code: &str, wx: i32, wz: i32) -> f32 {
        self.patch_maps
            .get(code)
            .map(|grid| self.sample_normalized_padded(grid, wx, wz))
            .unwrap_or(1.0)
    }
}

pub struct RegionMapGenerator {
    climate: ClimateMapGenerator,
    ocean: OceanMapGenerator,
    landforms: LandformMapGenerator,
    geology: GeologyMapGenerator,
    vegetation: VegetationMapsGenerator,
    ores: OreMapsGenerator,
    patches: PatchDensityMapsGenerator,
}

impl RegionMapGenerator {
    pub fn new(seed: i64) -> Self {
        Self::with_settings(seed, &WorldGenSettings::default())
    }

    pub fn with_settings(seed: i64, settings: &WorldGenSettings) -> Self {
        Self {
            climate: ClimateMapGenerator::new(seed, settings),
            ocean: OceanMapGenerator::new(seed, settings),
            landforms: LandformMapGenerator::new(seed, settings),
            geology: GeologyMapGenerator::new(seed, settings),
            vegetation: VegetationMapsGenerator::new(seed, settings),
            ores: OreMapsGenerator::new(seed),
            patches: PatchDensityMapsGenerator::new(seed),
        }
    }

    pub fn generate_region(&self, region_x: i32, region_z: i32) -> RegionMap {
        let climate_map = self.climate.generate_region(region_x, region_z);
        let forest_map = self
            .vegetation
            .generate_forest_region(region_x, region_z, &climate_map);
        let shrub_map = self
            .vegetation
            .generate_shrub_region(region_x, region_z, &climate_map);
        let flower_map = self
            .vegetation
            .generate_flower_region(region_x, region_z, &climate_map);
        let upheaval_map = self.geology.generate_upheaval_region(region_x, region_z);
        let ocean_map = self.ocean.generate_region(region_x, region_z);
        let beach_map = self.vegetation.generate_beach_region(region_x, region_z);
        let lerped_landforms =
            self.landforms
                .generate_region(region_x, region_z, &self.climate);
        let lerped_provinces = self.geology.generate_provinces_region(region_x, region_z);
        let rock_strata = self.geology.generate_strata_regions(region_x, region_z);
        let (ore_distort_top, ore_distort_bottom) =
            self.ores.generate_vertical_distort(region_x, region_z);
        let ore_maps = self.ores.generate_region(region_x, region_z);
        let patch_maps = self.patches.generate_region(region_x, region_z);

        RegionMap {
            region_x,
            region_z,
            climate_map,
            forest_map,
            shrub_map,
            flower_map,
            upheaval_map,
            ocean_map,
            beach_map,
            lerped_landforms,
            lerped_provinces,
            rock_strata,
            ore_distort_top,
            ore_distort_bottom,
            ore_maps,
            patch_maps,
        }
    }
}

/// Thread-safe LRU-bounded cache of 512x512 regional maps shared across generator threads.
pub struct RegionCache {
    generator: RegionMapGenerator,
    max_entries: AtomicUsize,
    tick: AtomicU64,
    cache: Mutex<HashMap<(i32, i32), (u64, Arc<RegionMap>)>>,
}

impl RegionCache {
    pub fn new(seed: i64) -> Self {
        Self::with_settings(seed, &WorldGenSettings::default())
    }

    pub fn with_settings(seed: i64, settings: &WorldGenSettings) -> Self {
        Self {
            generator: RegionMapGenerator::with_settings(seed, settings),
            max_entries: AtomicUsize::new(64),
            tick: AtomicU64::new(1),
            cache: Mutex::new(HashMap::new()),
        }
    }

    pub fn set_max_entries(&self, cap: usize) {
        let clamped = cap.clamp(12, 128);
        self.max_entries.store(clamped, Ordering::Relaxed);
        let mut guard = self.cache.lock().unwrap();
        while guard.len() > clamped {
            if let Some(oldest_k) = guard
                .iter()
                .min_by_key(|(_, (stamp, _))| *stamp)
                .map(|(&k, _)| k)
            {
                guard.remove(&oldest_k);
            } else {
                break;
            }
        }
    }

    pub fn len(&self) -> usize {
        self.cache.lock().unwrap().len()
    }

    pub fn get_region(&self, region_x: i32, region_z: i32) -> Arc<RegionMap> {
        let stamp = self.tick.fetch_add(1, Ordering::Relaxed);
        {
            let mut guard = self.cache.lock().unwrap();
            if let Some((entry_stamp, existing)) = guard.get_mut(&(region_x, region_z)) {
                *entry_stamp = stamp;
                return Arc::clone(existing);
            }
        }

        let generated = Arc::new(self.generator.generate_region(region_x, region_z));
        let mut guard = self.cache.lock().unwrap();
        if let Some((entry_stamp, existing)) = guard.get_mut(&(region_x, region_z)) {
            *entry_stamp = stamp;
            return Arc::clone(existing);
        }

        let cap = self.max_entries.load(Ordering::Relaxed);
        while guard.len() >= cap {
            if let Some(oldest_k) = guard
                .iter()
                .min_by_key(|(_, (s, _))| *s)
                .map(|(&k, _)| k)
            {
                guard.remove(&oldest_k);
            } else {
                break;
            }
        }
        guard.insert((region_x, region_z), (stamp, Arc::clone(&generated)));
        generated
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::config::{NUM_LANDFORMS, NUM_PROVINCES, NUM_STRATA};

    #[test]
    fn adjacent_regions_align_without_border_seams() {
        let gen = RegionMapGenerator::new(1337);
        let r0 = gen.generate_region(0, 0);
        let r1 = gen.generate_region(1, 0);

        // Shared East-West boundary at unpadded x = inner_size in r0 == unpadded x = 0 in r1.
        let c_in = r0.climate_map.inner_size();
        for z in 0..c_in {
            assert_eq!(
                r0.climate_map.get_unpadded_int(c_in, z),
                r1.climate_map.get_unpadded_int(0, z),
                "climate border mismatch at z={z}"
            );
            assert_eq!(
                r0.upheaval_map.get_unpadded_int(r0.upheaval_map.inner_size(), z),
                r1.upheaval_map.get_unpadded_int(0, z),
                "upheaval border mismatch at z={z}"
            );
            assert_eq!(
                r0.ocean_map.get_unpadded_int(r0.ocean_map.inner_size(), z),
                r1.ocean_map.get_unpadded_int(0, z),
                "ocean border mismatch at z={z}"
            );
        }

        let f_in = r0.forest_map.inner_size();
        for z in 0..f_in {
            assert_eq!(
                r0.forest_map.get_unpadded_int(f_in, z),
                r1.forest_map.get_unpadded_int(0, z),
                "forest border mismatch at z={z}"
            );
            assert_eq!(
                r0.flower_map.get_unpadded_int(f_in, z),
                r1.flower_map.get_unpadded_int(0, z),
                "flower border mismatch at z={z}"
            );
        }

        let b_in = r0.beach_map.inner_size();
        for z in 0..b_in {
            assert_eq!(
                r0.beach_map.get_unpadded_int(b_in, z),
                r1.beach_map.get_unpadded_int(0, z),
                "beach border mismatch at z={z}"
            );
        }

        assert_eq!(r0.rock_strata.len(), NUM_STRATA);
        let rk_in = r0.rock_strata[0].inner_size();
        for (i, (s0, s1)) in r0.rock_strata.iter().zip(r1.rock_strata.iter()).enumerate() {
            for z in 0..rk_in {
                assert_eq!(
                    s0.get_unpadded_int(rk_in, z),
                    s1.get_unpadded_int(0, z),
                    "stratum {i} border mismatch at z={z}"
                );
            }
        }

        // Blended landform and province weights must match seamlessly at x = inner_size vs x = 0.
        let lf_in = r0.lerped_landforms_inner_size() as f32;
        let mut w0 = [0.0f32; NUM_LANDFORMS];
        let mut w1 = [0.0f32; NUM_LANDFORMS];
        for z in 0..r0.lerped_landforms_inner_size() {
            r0.lerped_landforms.weights_at(lf_in, z as f32, &mut w0);
            r1.lerped_landforms.weights_at(0.0, z as f32, &mut w1);
            for k in 0..NUM_LANDFORMS {
                assert!(
                    (w0[k] - w1[k]).abs() < 1e-5,
                    "landform weight {k} seam diff at z={z}: {} vs {}",
                    w0[k],
                    w1[k]
                );
            }
        }

        let gp_in = r0.lerped_provinces_inner_size() as f32;
        let mut p0 = [0.0f32; NUM_PROVINCES];
        let mut p1 = [0.0f32; NUM_PROVINCES];
        for z in 0..r0.lerped_provinces_inner_size() {
            r0.lerped_provinces.weights_at(gp_in, z as f32, &mut p0);
            r1.lerped_provinces.weights_at(0.0, z as f32, &mut p1);
            for k in 0..NUM_PROVINCES {
                assert!(
                    (p0[k] - p1[k]).abs() < 1e-5,
                    "province weight {k} seam diff at z={z}: {} vs {}",
                    p0[k],
                    p1[k]
                );
            }
        }

        // Ore and patch maps share border column values cleanly.
        for (code, m0) in &r0.ore_maps {
            let m1 = &r1.ore_maps[code];
            let oi = m0.inner_size();
            for z in 0..oi {
                assert_eq!(
                    m0.get_unpadded_int(oi, z),
                    m1.get_unpadded_int(0, z),
                    "ore map {code} seam at z={z}"
                );
            }
        }
        for (code, m0) in &r0.patch_maps {
            let m1 = &r1.patch_maps[code];
            let pi = m0.inner_size();
            for z in 0..pi {
                assert_eq!(
                    m0.get_unpadded_int(pi, z),
                    m1.get_unpadded_int(0, z),
                    "patch map {code} seam at z={z}"
                );
            }
        }
    }

    #[test]
    fn region_cache_lru_respects_capacity() {
        let cache = RegionCache::new(42);
        cache.set_max_entries(12);
        for rx in 0..16 {
            let _ = cache.get_region(rx, 0);
        }
        assert_eq!(cache.len(), 12);
    }
}
