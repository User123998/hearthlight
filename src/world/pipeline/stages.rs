//! Ordered 4-stage world generation pipeline definitions and per-stage execution entrypoints.

#![allow(dead_code)]

use crate::world::chunk::{ChunkColumn, ChunkWindow, ColumnGenScratch};
use crate::world::config::WorldGenSettings;
use crate::world::passes::ecology::{run_ecology_post_pass, run_ecology_pre_pass};
use crate::world::passes::features::run_features_pass;
use crate::world::passes::lighting::worldgen_flood::run_worldgen_lighting_pass;
use crate::world::passes::terrain::landform_shaper::TerrainKernel;
use crate::world::passes::terrain::run_terrain_pass;
use crate::world::regions::RegionCache;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PassStage {
    Terrain = 1,
    Features = 2,
    EcologyTrees = 3,
    EcologyPostAndLight = 4,
}

#[derive(Clone)]
pub struct StageExecutor {
    pub seed: i64,
    pub settings: WorldGenSettings,
    pub kernel: Arc<TerrainKernel>,
    pub regions: Arc<RegionCache>,
}

impl StageExecutor {
    pub fn new(seed: i64, settings: WorldGenSettings) -> Self {
        let kernel = Arc::new(TerrainKernel::new(seed));
        let regions = Arc::new(RegionCache::with_settings(seed, &settings));
        Self {
            seed,
            settings,
            kernel,
            regions,
        }
    }

    pub fn run_pass_1(&self, cx: i32, cz: i32) -> ColumnGenScratch {
        run_terrain_pass(cx, cz, &self.kernel, &self.regions, &self.settings)
    }

    pub fn run_pass_2(
        &self,
        center: ColumnGenScratch,
        neighbors: [Option<&ColumnGenScratch>; 9],
    ) -> ColumnGenScratch {
        run_features_pass(center, neighbors, &self.kernel, &self.regions, &self.settings)
    }

    pub fn run_pass_3(
        &self,
        center: ColumnGenScratch,
        neighbors: [Option<&ColumnGenScratch>; 9],
    ) -> ColumnGenScratch {
        run_ecology_pre_pass(center, neighbors, self.seed, &self.regions, &self.settings)
    }

    pub fn run_pass_4(
        &self,
        mut center: ColumnGenScratch,
        neighbors: [Option<&ColumnGenScratch>; 9],
    ) -> ChunkColumn {
        {
            let mut window = ChunkWindow::new(&mut center, neighbors);
            run_ecology_post_pass(&mut window, &self.kernel, &self.regions, &self.settings);
            run_worldgen_lighting_pass(&mut window);
        }
        center.col
    }
}
