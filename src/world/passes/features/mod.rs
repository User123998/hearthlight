//! Pass 2 (Terrain Post-Process & Features): floating block cleanup, mineral/clay deposits,
//! structures with suppression boxes, enclosed basin ponds, and geothermal hot springs.

#![allow(dead_code)]

pub mod deposits;
pub mod floating_cleanup;
pub mod hot_springs;
pub mod ponds;
pub mod structures;

use crate::world::chunk::{ChunkWindow, ColumnGenScratch};
use crate::world::config::WorldGenSettings;
use crate::world::passes::terrain::landform_shaper::TerrainKernel;
use crate::world::regions::RegionCache;

pub fn run_features_pass(
    center: ColumnGenScratch,
    neighbors: [Option<&ColumnGenScratch>; 9],
    kernel: &TerrainKernel,
    regions: &RegionCache,
    settings: &WorldGenSettings,
) -> ColumnGenScratch {
    let mut target = center;
    {
        let mut window = ChunkWindow::new(&mut target, neighbors);
        floating_cleanup::remove_floating_rock_and_soil(&mut window);
        deposits::run_deposits_pass(&mut window, kernel, regions, settings);
        structures::run_structures_pass(&mut window, kernel.seed, regions, settings);
        ponds::run_ponds_pass(&mut window, kernel.seed, regions);
        hot_springs::run_hot_springs_pass(&mut window, kernel.seed, regions);
    }
    target
}
