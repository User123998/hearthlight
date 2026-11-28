//! Pass 1 (Terrain): base landform shaping, geological rock strata,
//! branching caves, and surface pedology/beaches for a single chunk column.

#![allow(dead_code)]

pub mod caves_carver;
pub mod landform_shaper;
pub mod soil_and_beaches;
pub mod strata_builder;

use crate::world::chunk::{ColumnGenScratch, REGION_CHUNKS};
use crate::world::config::WorldGenSettings;
use crate::world::regions::RegionCache;
use landform_shaper::TerrainKernel;

pub fn run_terrain_pass(
    cx: i32,
    cz: i32,
    kernel: &TerrainKernel,
    regions: &RegionCache,
    settings: &WorldGenSettings,
) -> ColumnGenScratch {
    let mut scratch = ColumnGenScratch::new(cx, cz);
    let rx = cx.div_euclid(REGION_CHUNKS);
    let rz = cz.div_euclid(REGION_CHUNKS);
    let rlx = cx.rem_euclid(REGION_CHUNKS);
    let rlz = cz.rem_euclid(REGION_CHUNKS);
    let region = regions.get_region(rx, rz);

    landform_shaper::shape_landform_column(&mut scratch, kernel, regions, &region, settings);
    strata_builder::build_rock_strata_column(&mut scratch, kernel, &region, rlx, rlz);
    caves_carver::carve_caves_column(&mut scratch, kernel);
    soil_and_beaches::apply_soil_and_beaches_column(&mut scratch, kernel, &region, rlx, rlz);

    scratch
}
