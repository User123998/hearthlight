//! Procedural surface ruin, megalith, and subterranean chamber schematic descriptors.

#![allow(dead_code)]

use super::super::block::BlockId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructurePlacementMode {
    Surface,
    SurfaceRuin,
    Underground,
}

#[derive(Clone, Copy, Debug)]
pub enum SchematicBlockKind {
    Cobblestone,
    WoodPlank,
    WoodPillar,
    Lantern,
    Torch,
    Air,
}

#[derive(Clone, Copy, Debug)]
pub struct SchematicVoxel {
    pub dx: i32,
    pub dy: i32,
    pub dz: i32,
    pub kind: SchematicBlockKind,
    pub decay_keep_prob: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct StructureArchetype {
    pub code: &'static str,
    pub placement: StructurePlacementMode,
    pub chance: f32,
    pub min_group_distance: i32,
    pub size_x: i32,
    pub size_y: i32,
    pub size_z: i32,
    pub min_temp: f32,
    pub max_temp: f32,
    pub min_rain: f32,
    pub max_rain: f32,
    pub max_slope: i32,
    pub bury_depth: i32,
    pub suppress_trees: bool,
    pub suppress_rivulets: bool,
    pub voxels: &'static [SchematicVoxel],
}

impl SchematicBlockKind {
    #[inline]
    pub fn resolve(self, local_rock: BlockId) -> BlockId {
        match self {
            Self::Air => BlockId::Air,
            Self::Lantern => BlockId::Lantern,
            Self::Torch => BlockId::Torch,
            Self::WoodPlank => BlockId::OakPlanks,
            Self::WoodPillar => BlockId::OakLog,
            Self::Cobblestone => match local_rock {
                BlockId::Sandstone | BlockId::RedSandstone | BlockId::Limestone | BlockId::Chalk => {
                    BlockId::SandstoneCobblestone
                }
                BlockId::Basalt | BlockId::Shale | BlockId::Slate | BlockId::Peridotite => {
                    BlockId::BasaltCobblestone
                }
                _ => BlockId::GraniteCobblestone,
            },
        }
    }
}

const WAYSTONE_RUIN_VOXELS: &[SchematicVoxel] = &[
    // 5x5 weathered stone foundation pad with broken corners and central lantern plinth
    SchematicVoxel { dx: 0, dy: 0, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.85 },
    SchematicVoxel { dx: 1, dy: 0, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.78 },
    SchematicVoxel { dx: 2, dy: 0, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.90 },
    SchematicVoxel { dx: 3, dy: 0, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.75 },
    SchematicVoxel { dx: 4, dy: 0, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.70 },
    SchematicVoxel { dx: 0, dy: 0, dz: 4, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.72 },
    SchematicVoxel { dx: 1, dy: 0, dz: 4, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.80 },
    SchematicVoxel { dx: 2, dy: 0, dz: 4, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.88 },
    SchematicVoxel { dx: 3, dy: 0, dz: 4, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.75 },
    SchematicVoxel { dx: 4, dy: 0, dz: 4, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.65 },
    SchematicVoxel { dx: 0, dy: 0, dz: 1, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.82 },
    SchematicVoxel { dx: 0, dy: 0, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.90 },
    SchematicVoxel { dx: 0, dy: 0, dz: 3, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.80 },
    SchematicVoxel { dx: 4, dy: 0, dz: 1, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.82 },
    SchematicVoxel { dx: 4, dy: 0, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.90 },
    SchematicVoxel { dx: 4, dy: 0, dz: 3, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.78 },
    // Broken walls
    SchematicVoxel { dx: 0, dy: 1, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.80 },
    SchematicVoxel { dx: 0, dy: 2, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.55 },
    SchematicVoxel { dx: 4, dy: 1, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.75 },
    SchematicVoxel { dx: 4, dy: 2, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.45 },
    SchematicVoxel { dx: 0, dy: 1, dz: 4, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.75 },
    SchematicVoxel { dx: 4, dy: 1, dz: 4, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.65 },
    SchematicVoxel { dx: 1, dy: 1, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.50 },
    SchematicVoxel { dx: 3, dy: 1, dz: 4, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.48 },
    // Center shrine plinth & torch/lantern
    SchematicVoxel { dx: 2, dy: 0, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 2, dy: 1, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.95 },
    SchematicVoxel { dx: 2, dy: 2, dz: 2, kind: SchematicBlockKind::Torch, decay_keep_prob: 0.65 },
];

const MEGALITH_CIRCLE_VOXELS: &[SchematicVoxel] = &[
    SchematicVoxel { dx: 0, dy: 0, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.95 },
    SchematicVoxel { dx: 0, dy: 1, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.85 },
    SchematicVoxel { dx: 0, dy: 2, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.65 },
    SchematicVoxel { dx: 4, dy: 0, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.95 },
    SchematicVoxel { dx: 4, dy: 1, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.85 },
    SchematicVoxel { dx: 4, dy: 2, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.55 },
    SchematicVoxel { dx: 2, dy: 0, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.95 },
    SchematicVoxel { dx: 2, dy: 1, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.80 },
    SchematicVoxel { dx: 2, dy: 0, dz: 4, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.95 },
    SchematicVoxel { dx: 2, dy: 1, dz: 4, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 0.80 },
    SchematicVoxel { dx: 2, dy: 0, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 2, dy: 1, dz: 2, kind: SchematicBlockKind::Lantern, decay_keep_prob: 0.45 },
];

const SUBTERRANEAN_CELLAR_VOXELS: &[SchematicVoxel] = &[
    // 5x4x5 buried stone vault
    SchematicVoxel { dx: 0, dy: 0, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 4, dy: 0, dz: 0, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 0, dy: 0, dz: 4, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 4, dy: 0, dz: 4, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 1, dy: 0, dz: 1, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 2, dy: 0, dz: 1, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 3, dy: 0, dz: 1, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 1, dy: 0, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 2, dy: 0, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 3, dy: 0, dz: 2, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 1, dy: 0, dz: 3, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 2, dy: 0, dz: 3, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 3, dy: 0, dz: 3, kind: SchematicBlockKind::Cobblestone, decay_keep_prob: 1.0 },
    // Hollow interior
    SchematicVoxel { dx: 1, dy: 1, dz: 1, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 2, dy: 1, dz: 1, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 3, dy: 1, dz: 1, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 1, dy: 1, dz: 2, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 2, dy: 1, dz: 2, kind: SchematicBlockKind::Lantern, decay_keep_prob: 0.70 },
    SchematicVoxel { dx: 3, dy: 1, dz: 2, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 1, dy: 1, dz: 3, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 2, dy: 1, dz: 3, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 3, dy: 1, dz: 3, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 1, dy: 2, dz: 1, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 2, dy: 2, dz: 1, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 3, dy: 2, dz: 1, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 1, dy: 2, dz: 2, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 2, dy: 2, dz: 2, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 3, dy: 2, dz: 2, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 1, dy: 2, dz: 3, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 2, dy: 2, dz: 3, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    SchematicVoxel { dx: 3, dy: 2, dz: 3, kind: SchematicBlockKind::Air, decay_keep_prob: 1.0 },
    // Timber pillars and cobblestone vault ceiling
    SchematicVoxel { dx: 0, dy: 1, dz: 2, kind: SchematicBlockKind::WoodPillar, decay_keep_prob: 0.90 },
    SchematicVoxel { dx: 4, dy: 1, dz: 2, kind: SchematicBlockKind::WoodPillar, decay_keep_prob: 0.90 },
    SchematicVoxel { dx: 1, dy: 3, dz: 2, kind: SchematicBlockKind::WoodPlank, decay_keep_prob: 0.85 },
    SchematicVoxel { dx: 2, dy: 3, dz: 2, kind: SchematicBlockKind::WoodPlank, decay_keep_prob: 0.85 },
    SchematicVoxel { dx: 3, dy: 3, dz: 2, kind: SchematicBlockKind::WoodPlank, decay_keep_prob: 0.85 },
];

pub static DEFAULT_STRUCTURES: &[StructureArchetype] = &[
    StructureArchetype {
        code: "waystone-ruin",
        placement: StructurePlacementMode::SurfaceRuin,
        chance: 0.018,
        min_group_distance: 140,
        size_x: 5,
        size_y: 4,
        size_z: 5,
        min_temp: -18.0,
        max_temp: 38.0,
        min_rain: 0.05,
        max_rain: 1.0,
        max_slope: 2,
        bury_depth: 1,
        suppress_trees: true,
        suppress_rivulets: true,
        voxels: WAYSTONE_RUIN_VOXELS,
    },
    StructureArchetype {
        code: "megalith-ring",
        placement: StructurePlacementMode::Surface,
        chance: 0.012,
        min_group_distance: 180,
        size_x: 5,
        size_y: 4,
        size_z: 5,
        min_temp: -20.0,
        max_temp: 35.0,
        min_rain: 0.10,
        max_rain: 1.0,
        max_slope: 2,
        bury_depth: 0,
        suppress_trees: true,
        suppress_rivulets: true,
        voxels: MEGALITH_CIRCLE_VOXELS,
    },
    StructureArchetype {
        code: "buried-cellar",
        placement: StructurePlacementMode::Underground,
        chance: 0.014,
        min_group_distance: 120,
        size_x: 5,
        size_y: 4,
        size_z: 5,
        min_temp: -20.0,
        max_temp: 40.0,
        min_rain: 0.0,
        max_rain: 1.0,
        max_slope: 8,
        bury_depth: 18,
        suppress_trees: false,
        suppress_rivulets: true,
        voxels: SUBTERRANEAN_CELLAR_VOXELS,
    },
];
