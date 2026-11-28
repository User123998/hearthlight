//! Geological province classifications and rock stratum spectral layer parameters.

#![allow(dead_code)]

use super::super::block::BlockId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RockGroup {
    Sedimentary = 0,
    Metamorphic = 1,
    Igneous = 2,
    Volcanic = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StratumDirection {
    BottomUp,
    TopDown,
}

#[derive(Clone, Copy, Debug)]
pub struct GeologicProvince {
    pub weight: i32,
    /// Max thickness for `[Sedimentary, Metamorphic, Igneous, Volcanic]` scaled to 256 world height.
    pub max_thickness: [f32; 4],
}

pub const NUM_PROVINCES: usize = 7;

pub static GEOLOGIC_PROVINCES: [GeologicProvince; NUM_PROVINCES] = [
    // 0: Deep sedimentary lowland basin
    GeologicProvince {
        weight: 20,
        max_thickness: [104.0, 42.0, 52.0, 18.0],
    },
    // 1: Crystalline igneous shield
    GeologicProvince {
        weight: 18,
        max_thickness: [20.0, 62.0, 114.0, 14.0],
    },
    // 2: Clastic sandstone & bauxite plateau
    GeologicProvince {
        weight: 16,
        max_thickness: [112.0, 28.0, 40.0, 22.0],
    },
    // 3: Metamorphic slate & phyllite cordillera
    GeologicProvince {
        weight: 14,
        max_thickness: [28.0, 110.0, 58.0, 24.0],
    },
    // 4: Volcanic flood basalt rift zone
    GeologicProvince {
        weight: 12,
        max_thickness: [24.0, 44.0, 76.0, 88.0],
    },
    // 5: Marine carbonate chalk & limestone shelf
    GeologicProvince {
        weight: 12,
        max_thickness: [96.0, 52.0, 48.0, 16.0],
    },
    // 6: Arid evaporite halite & conglomerate basin
    GeologicProvince {
        weight: 8,
        max_thickness: [118.0, 34.0, 44.0, 20.0],
    },
];

pub struct RockStratumSpec {
    pub block: BlockId,
    pub gen_dir: StratumDirection,
    pub rock_group: RockGroup,
    pub amplitudes: &'static [f64],
    pub frequencies: &'static [f64],
    pub thresholds: &'static [f64],
}

pub const NUM_STRATA: usize = 16;

pub static ROCK_STRATA_SPECS: [RockStratumSpec; NUM_STRATA] = [
    RockStratumSpec {
        block: BlockId::Slate,
        gen_dir: StratumDirection::BottomUp,
        rock_group: RockGroup::Metamorphic,
        amplitudes: &[0.16, 0.08, 0.04],
        frequencies: &[0.24, 0.50, 1.0],
        thresholds: &[0.02, 0.01, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Phyllite,
        gen_dir: StratumDirection::BottomUp,
        rock_group: RockGroup::Metamorphic,
        amplitudes: &[0.13, 0.07, 0.035],
        frequencies: &[0.28, 0.56, 1.1],
        thresholds: &[0.035, 0.015, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Chert,
        gen_dir: StratumDirection::TopDown,
        rock_group: RockGroup::Sedimentary,
        amplitudes: &[0.10, 0.05, 0.025],
        frequencies: &[0.36, 0.72, 1.44],
        thresholds: &[0.045, 0.02, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Granite,
        gen_dir: StratumDirection::BottomUp,
        rock_group: RockGroup::Igneous,
        amplitudes: &[0.24, 0.12, 0.06],
        frequencies: &[0.20, 0.42, 0.88],
        thresholds: &[0.01, 0.0, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Andesite,
        gen_dir: StratumDirection::BottomUp,
        rock_group: RockGroup::Igneous,
        amplitudes: &[0.16, 0.08, 0.04],
        frequencies: &[0.25, 0.52, 1.04],
        thresholds: &[0.02, 0.01, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Peridotite,
        gen_dir: StratumDirection::BottomUp,
        rock_group: RockGroup::Igneous,
        amplitudes: &[0.12, 0.06, 0.03],
        frequencies: &[0.28, 0.56, 1.12],
        thresholds: &[0.04, 0.02, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Basalt,
        gen_dir: StratumDirection::TopDown,
        rock_group: RockGroup::Volcanic,
        amplitudes: &[0.18, 0.09, 0.045],
        frequencies: &[0.28, 0.56, 1.12],
        thresholds: &[0.025, 0.01, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Claystone,
        gen_dir: StratumDirection::TopDown,
        rock_group: RockGroup::Sedimentary,
        amplitudes: &[0.14, 0.07, 0.035],
        frequencies: &[0.30, 0.60, 1.2],
        thresholds: &[0.028, 0.012, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Shale,
        gen_dir: StratumDirection::TopDown,
        rock_group: RockGroup::Sedimentary,
        amplitudes: &[0.14, 0.07, 0.035],
        frequencies: &[0.32, 0.64, 1.28],
        thresholds: &[0.030, 0.015, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Limestone,
        gen_dir: StratumDirection::TopDown,
        rock_group: RockGroup::Sedimentary,
        amplitudes: &[0.16, 0.08, 0.04],
        frequencies: &[0.27, 0.54, 1.08],
        thresholds: &[0.022, 0.01, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Sandstone,
        gen_dir: StratumDirection::TopDown,
        rock_group: RockGroup::Sedimentary,
        amplitudes: &[0.15, 0.075, 0.04],
        frequencies: &[0.30, 0.60, 1.2],
        thresholds: &[0.025, 0.012, 0.0],
    },
    RockStratumSpec {
        block: BlockId::RedSandstone,
        gen_dir: StratumDirection::TopDown,
        rock_group: RockGroup::Sedimentary,
        amplitudes: &[0.13, 0.065, 0.035],
        frequencies: &[0.34, 0.68, 1.36],
        thresholds: &[0.035, 0.018, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Conglomerate,
        gen_dir: StratumDirection::TopDown,
        rock_group: RockGroup::Sedimentary,
        amplitudes: &[0.11, 0.055, 0.03],
        frequencies: &[0.36, 0.72, 1.44],
        thresholds: &[0.045, 0.022, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Chalk,
        gen_dir: StratumDirection::TopDown,
        rock_group: RockGroup::Sedimentary,
        amplitudes: &[0.12, 0.06, 0.03],
        frequencies: &[0.32, 0.64, 1.28],
        thresholds: &[0.042, 0.020, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Bauxite,
        gen_dir: StratumDirection::TopDown,
        rock_group: RockGroup::Sedimentary,
        amplitudes: &[0.10, 0.05, 0.025],
        frequencies: &[0.38, 0.76, 1.52],
        thresholds: &[0.052, 0.025, 0.0],
    },
    RockStratumSpec {
        block: BlockId::Halite,
        gen_dir: StratumDirection::TopDown,
        rock_group: RockGroup::Sedimentary,
        amplitudes: &[0.08, 0.04, 0.02],
        frequencies: &[0.42, 0.84, 1.68],
        thresholds: &[0.065, 0.032, 0.0],
    },
];
