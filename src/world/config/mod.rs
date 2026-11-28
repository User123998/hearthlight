//! Seed-independent world generation configuration suites and lookup tables.

#![allow(unused_imports)]

pub mod climate_rules;
pub mod deposits;
pub mod geology;
pub mod landforms;
pub mod patches;
pub mod structures;
pub mod surface_layers;
pub mod trees;
pub mod world_gen;

pub use climate_rules::ClimateConstraints;
pub use deposits::{DepositGeneratorKind, DepositSpec, GradeDistribution, DEFAULT_DEPOSITS};
pub use geology::{
    GeologicProvince, RockGroup, RockStratumSpec, StratumDirection, GEOLOGIC_PROVINCES,
    NUM_PROVINCES, NUM_STRATA, ROCK_STRATA_SPECS,
};
pub use landforms::{
    sample_blended_octaves, sample_blended_threshold, LandformVariant, LANDFORMS, NUM_LANDFORMS,
};
pub use patches::{BlockPatchSpec, PatchPlacement, DEFAULT_PATCHES};
pub use structures::{
    SchematicBlockKind, SchematicVoxel, StructureArchetype, StructurePlacementMode,
    DEFAULT_STRUCTURES,
};
pub use surface_layers::{
    pick_soil_block, BeachLayerRule, HorizonBlockKind, LakeBedRule, SnowLayerConfig,
    SurfaceHorizon, TallGrassRule, SNOW_LAYER_DEFAULT, SURFACE_HORIZONS,
};
pub use trees::{
    tree_archetype, TreeArchetype, TreeBranchRule, TreeHabitat, TreeSpecies, TreeTrunkRule,
    TreeVariantRule, TREE_VARIANTS,
};
pub use world_gen::*;
