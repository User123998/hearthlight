//! Global world generation parameters, region map scales, paddings, and physical constants.

#![allow(dead_code)]

pub const REGION_SIZE: i32 = 512;
pub const MACRO_CHUNK_SIZE: i32 = 32;
pub const REGION_MACRO_CHUNKS: i32 = REGION_SIZE / MACRO_CHUNK_SIZE; // 16
pub const REGION_CHUNKS: i32 = REGION_SIZE / 16; // 32 (engine 16x16 chunks per 512 region)

pub const SEA_LEVEL: i32 = 110;
pub const TERRAIN_GEN_OCTAVES: usize = 9;
pub const LERP_HORIZONTAL: i32 = 4;
pub const LERP_VERTICAL: i32 = 8;
pub const TERRAIN_NOISE_VERTICAL_SCALE: f64 = 2.0;
pub const CAVES_PER_MACRO_COLUMN: f64 = 0.37;

pub const WATER_FREEZING_TEMP_ON_GEN: f32 = -15.0;
pub const TEMPERATURE_SCALE_CONVERSION: f32 = 4.25;

pub const CLIMATE_MAP_SCALE: i32 = 32;
pub const CLIMATE_SUB_SCALE: i32 = 16;
pub const CLIMATE_WOBBLE_SCALE: i32 = 192;
pub const CLIMATE_PADDING: i32 = 2;

pub const OCEAN_MAP_SCALE: i32 = 32;
pub const OCEAN_PADDING: i32 = 5;

pub const GEO_UPHEAVAL_MAP_SCALE: i32 = 64;
pub const UPHEAVAL_PADDING: i32 = 3;

pub const LANDFORM_MAP_SCALE: i32 = 16;
pub const LANDFORM_SMOOTHING_RADIUS: i32 = 3;
pub const LANDFORM_PADDING: i32 = 4;

pub const GEO_PROV_MAP_SCALE: i32 = 64;
pub const GEO_PROV_SMOOTHING_RADIUS: i32 = 2;
pub const GEO_PROV_PADDING: i32 = 3;

pub const ROCK_STRATA_SCALE: i32 = 16;
pub const ROCK_STRATA_OCTAVE_SCALE: f64 = 32.0;
pub const ROCK_STRATA_PADDING: i32 = 2;

pub const ORE_MAP_SCALE: i32 = 16;
pub const ORE_MAP_SUB_SCALE: i32 = 16;
pub const ORE_MAP_WOBBLE_SCALE: i32 = 110;
pub const DEPOSIT_VERTICAL_DISTORT_SCALE: i32 = 2;

pub const FOREST_MAP_SCALE: i32 = 32;
pub const SHRUB_MAP_SCALE: i32 = 16;
pub const BEACH_MAP_SCALE: i32 = 16;
pub const BLOCK_PATCHES_MAP_SCALE: i32 = 32;
pub const ANIMAL_MAP_SCALE: i32 = 32;

/// World-level climate & terrain tuning matching regional generation knobs.
#[derive(Clone, Debug)]
pub struct WorldGenSettings {
    pub polar_equator_distance: i32,
    pub global_temperature: f32,
    pub global_precipitation: f32,
    pub global_forestation: f32,
    pub upheaval_commonness: f32,
    pub landcover: f32,
    pub ocean_scale: f32,
    pub landform_scale: f32,
    pub geologic_activity: f32,
    pub realistic_climate: bool,
    pub generate_vegetation: bool,
    pub generate_structures: bool,
    pub deposit_chance_multiplier: f32,
}

impl Default for WorldGenSettings {
    fn default() -> Self {
        Self {
            polar_equator_distance: 50_000,
            global_temperature: 1.0,
            global_precipitation: 1.0,
            global_forestation: 0.0,
            upheaval_commonness: 0.30,
            landcover: 1.0,
            ocean_scale: 1.0,
            landform_scale: 1.0,
            geologic_activity: 0.05,
            realistic_climate: true,
            generate_vegetation: true,
            generate_structures: true,
            deposit_chance_multiplier: 1.0,
        }
    }
}

#[inline]
pub fn get_terrain_octave_count(world_height: usize) -> usize {
    TERRAIN_GEN_OCTAVES + (world_height.saturating_sub(256)) / 128
}

#[inline]
pub fn soil_thickness(dist_to_sealevel: i32, thickness_var: f32) -> f32 {
    let f = 8.0 * thickness_var;
    let weight = 1.0 - ((4.0 - f) / 4.0).max(0.0);
    f - (dist_to_sealevel as f32 / 35.0) * weight
}
