//! Ecological flora, shoreline reed, desert cactus, mushroom, and boulder patch descriptors.

#![allow(dead_code)]

use super::super::block::BlockId;
use super::climate_rules::ClimateConstraints;
use crate::maths::NatFloat;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchPlacement {
    OnSurface,
    UnderWater,
    NearWater,
    UnderSeaWater,
    NearSeaWater,
    UnderTrees,
    OnTrees,
    OnSurfacePlusUnderTrees,
}

#[derive(Clone, Copy, Debug)]
pub struct BlockPatchSpec {
    pub map_code: Option<&'static str>,
    pub blocks: &'static [BlockId],
    pub chance: f32,
    pub placement: PatchPlacement,
    pub pre_tree_pass: bool,
    pub offset_x: NatFloat,
    pub offset_z: NatFloat,
    pub quantity: NatFloat,
    pub climate: ClimateConstraints,
    pub min_water_depth: i32,
    pub max_water_depth: i32,
}

const DEFAULT_CLIMATE: ClimateConstraints = ClimateConstraints {
    min_temp: -30.0,
    max_temp: 40.0,
    min_rain: 0.0,
    max_rain: 1.0,
    min_forest: 0.0,
    max_forest: 1.0,
    min_shrub: 0.0,
    max_shrub: 1.0,
    min_fert: 0.0,
    max_fert: 1.0,
    min_y: -0.3,
    max_y: 1.0,
};

pub static DEFAULT_PATCHES: &[BlockPatchSpec] = &[
    // Meadow wildflowers (Poppy, Forget-Me-Not, Heather, Lily of the Valley, Horsetail)
    BlockPatchSpec {
        map_code: Some("wildflowers"),
        blocks: &[
            BlockId::GoldenPoppy,
            BlockId::ForgetMeNot,
            BlockId::Heather,
            BlockId::LilyOfTheValley,
            BlockId::Horsetail,
        ],
        chance: 0.42,
        placement: PatchPlacement::OnSurface,
        pre_tree_pass: false,
        offset_x: NatFloat::triangle(0.0, 3.8),
        offset_z: NatFloat::triangle(0.0, 3.8),
        quantity: NatFloat::uniform(8.0, 4.0),
        climate: ClimateConstraints {
            min_temp: 2.0,
            max_temp: 30.0,
            min_rain: 0.24,
            max_rain: 1.0,
            min_forest: 0.0,
            max_forest: 0.72,
            ..DEFAULT_CLIMATE
        },
        min_water_depth: 0,
        max_water_depth: 0,
    },
    // Woodland understory ferns & lilies
    BlockPatchSpec {
        map_code: Some("woodland-ferns"),
        blocks: &[BlockId::Fern, BlockId::LilyOfTheValley],
        chance: 0.36,
        placement: PatchPlacement::UnderTrees,
        pre_tree_pass: false,
        offset_x: NatFloat::triangle(0.0, 3.5),
        offset_z: NatFloat::triangle(0.0, 3.5),
        quantity: NatFloat::uniform(5.0, 2.5),
        climate: ClimateConstraints {
            min_temp: 2.0,
            max_temp: 26.0,
            min_rain: 0.32,
            max_rain: 1.0,
            min_forest: 0.15,
            max_forest: 1.0,
            ..DEFAULT_CLIMATE
        },
        min_water_depth: 0,
        max_water_depth: 0,
    },
    // Woodland mushrooms (Fly Agaric, Bolete, Jack-o'-Lantern)
    BlockPatchSpec {
        map_code: Some("mushrooms"),
        blocks: &[BlockId::FlyAgaric, BlockId::Bolete, BlockId::JackOLantern],
        chance: 0.22,
        placement: PatchPlacement::UnderTrees,
        pre_tree_pass: false,
        offset_x: NatFloat::triangle(0.0, 3.5),
        offset_z: NatFloat::triangle(0.0, 3.5),
        quantity: NatFloat::uniform(4.0, 2.0),
        climate: ClimateConstraints {
            min_temp: 3.0,
            max_temp: 24.0,
            min_rain: 0.38,
            max_rain: 1.0,
            min_forest: 0.20,
            max_forest: 1.0,
            ..DEFAULT_CLIMATE
        },
        min_water_depth: 0,
        max_water_depth: 0,
    },
    // Dry steppe / plains spiny bush
    BlockPatchSpec {
        map_code: Some("shrubs"),
        blocks: &[BlockId::SpinyBush],
        chance: 0.20,
        placement: PatchPlacement::OnSurface,
        pre_tree_pass: false,
        offset_x: NatFloat::triangle(0.0, 3.8),
        offset_z: NatFloat::triangle(0.0, 3.8),
        quantity: NatFloat::uniform(4.5, 2.5),
        climate: ClimateConstraints {
            min_temp: 4.0,
            max_temp: 34.0,
            min_rain: 0.16,
            max_rain: 0.65,
            min_forest: 0.0,
            max_forest: 0.55,
            ..DEFAULT_CLIMATE
        },
        min_water_depth: 0,
        max_water_depth: 0,
    },
    // Arid sand saguaro cactus clusters
    BlockPatchSpec {
        map_code: None,
        blocks: &[BlockId::SaguaroCactus],
        chance: 0.24,
        placement: PatchPlacement::OnSurface,
        pre_tree_pass: false,
        offset_x: NatFloat::triangle(0.0, 4.2),
        offset_z: NatFloat::triangle(0.0, 4.2),
        quantity: NatFloat::uniform(2.5, 1.5),
        climate: ClimateConstraints {
            min_temp: 16.0,
            max_temp: 40.0,
            min_rain: 0.0,
            max_rain: 0.25,
            min_forest: 0.0,
            max_forest: 0.25,
            ..DEFAULT_CLIMATE
        },
        min_water_depth: 0,
        max_water_depth: 0,
    },
    // Shallow freshwater reeds & cattails
    BlockPatchSpec {
        map_code: None,
        blocks: &[BlockId::CoopersReed, BlockId::Papyrus, BlockId::Tule],
        chance: 0.55,
        placement: PatchPlacement::NearWater,
        pre_tree_pass: false,
        offset_x: NatFloat::triangle(0.0, 3.2),
        offset_z: NatFloat::triangle(0.0, 3.2),
        quantity: NatFloat::uniform(9.0, 4.0),
        climate: ClimateConstraints {
            min_temp: 2.0,
            max_temp: 38.0,
            min_rain: 0.28,
            max_rain: 1.0,
            ..DEFAULT_CLIMATE
        },
        min_water_depth: 1,
        max_water_depth: 2,
    },
];
