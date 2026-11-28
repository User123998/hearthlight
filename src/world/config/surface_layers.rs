//! Pedology surface layer profiles, dry-basin lake/ocean beds, shore scree, tall grass, and snow cover rules.

#![allow(dead_code)]

use super::super::block::BlockId;
use super::super::chunk::{CHUNK_H, WATER_LEVEL};
use crate::maths::LcgRandom;

#[derive(Clone, Copy)]
pub struct SnowLayerConfig {
    pub block: BlockId,
    pub max_temp: f32,
    pub transition_size: f32,
}

pub const SNOW_LAYER_DEFAULT: SnowLayerConfig = SnowLayerConfig {
    block: BlockId::Snow,
    max_temp: 0.0,
    transition_size: 2.5,
};

#[derive(Clone, Copy)]
pub struct BeachLayerRule {
    pub strength: f32,
}

#[derive(Clone, Copy)]
pub struct LakeBedRule {
    pub min_temp: f32,
    pub max_temp: f32,
    pub min_rain: f32,
    pub max_rain: f32,
    pub min_y_rel: f32,
    pub max_y_rel: f32,
    pub chance: f32,
    pub kind: HorizonBlockKind,
}

impl LakeBedRule {
    pub fn pick_for_basin(
        temp: f32,
        rain_rel: f32,
        y_rel: f32,
        is_ocean: bool,
        rand: &mut LcgRandom,
        rock: BlockId,
    ) -> BlockId {
        if is_ocean {
            if temp > 14.0 || rand.next_float() < 0.65 {
                rock.to_sand()
            } else {
                rock.to_gravel()
            }
        } else if rain_rel < 0.4 || temp > 16.0 || y_rel < 0.36 {
            rock.to_sand()
        } else if rand.next_float() < 0.55 {
            BlockId::MuddyGravel
        } else {
            rock.to_gravel()
        }
    }
}

#[derive(Clone, Copy)]
pub struct TallGrassRule {
    pub min_temp: f32,
    pub min_rain: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HorizonBlockKind {
    GlacierIce,
    Snow,
    GrassSoil,
    DryGrassSoil,
    SubSoil,
    RockSand,
    RockGravel,
    MuddyGravel,
    MotherRock,
}

impl HorizonBlockKind {
    #[inline]
    pub fn resolve(self, rock: BlockId, fert_n: f32, rain_n: f32, temp: f32, pos_rand: f32) -> BlockId {
        match self {
            Self::GlacierIce => BlockId::GlacierIce,
            Self::Snow => BlockId::Snow,
            Self::GrassSoil => {
                if fert_n >= 0.72 {
                    BlockId::HighFertilityGrassSoil
                } else if fert_n >= 0.44 {
                    BlockId::MediumFertilityGrassSoil
                } else if fert_n >= 0.24 {
                    BlockId::LowFertilityGrassSoil
                } else {
                    BlockId::BarrenGrassSoil
                }
            }
            Self::DryGrassSoil => {
                if fert_n >= 0.34 {
                    BlockId::LowFertilityGrassSoil
                } else {
                    BlockId::BarrenGrassSoil
                }
            }
            Self::SubSoil => {
                if fert_n >= 0.80 && rain_n >= 0.64 && temp >= 9.0 && pos_rand > 0.82 {
                    BlockId::TerraPreta
                } else if fert_n >= 0.72 {
                    BlockId::HighFertilitySoil
                } else if fert_n >= 0.44 {
                    BlockId::MediumFertilitySoil
                } else if fert_n >= 0.24 {
                    BlockId::LowFertilitySoil
                } else {
                    BlockId::BarrenSoil
                }
            }
            Self::RockSand => rock.to_sand(),
            Self::RockGravel => {
                if matches!(rock, BlockId::Sandstone | BlockId::RedSandstone) {
                    rock.to_sand()
                } else {
                    rock.to_gravel()
                }
            }
            Self::MuddyGravel => BlockId::MuddyGravel,
            Self::MotherRock => rock,
        }
    }
}

pub struct SurfaceHorizon {
    pub min_temp: f32,
    pub max_temp: f32,
    pub min_rain: f32,
    pub max_rain: f32,
    pub min_fert: f32,
    pub max_fert: f32,
    pub min_y: f32,
    pub max_y: f32,
    pub transition_size: f32,
    pub layers: [HorizonBlockKind; 3],
}

pub const SURFACE_HORIZONS: [SurfaceHorizon; 7] = [
    SurfaceHorizon {
        min_temp: -1.0,
        max_temp: 0.09,
        min_rain: 0.15,
        max_rain: 1.0,
        min_fert: 0.0,
        max_fert: 1.0,
        min_y: 0.62,
        max_y: 1.0,
        transition_size: 0.075,
        layers: [
            HorizonBlockKind::GlacierIce,
            HorizonBlockKind::RockGravel,
            HorizonBlockKind::MotherRock,
        ],
    },
    SurfaceHorizon {
        min_temp: -1.0,
        max_temp: 0.22,
        min_rain: 0.20,
        max_rain: 1.0,
        min_fert: 0.0,
        max_fert: 1.0,
        min_y: 0.56,
        max_y: 1.0,
        transition_size: 0.065,
        layers: [
            HorizonBlockKind::Snow,
            HorizonBlockKind::RockGravel,
            HorizonBlockKind::SubSoil,
        ],
    },
    SurfaceHorizon {
        min_temp: -1.0,
        max_temp: 0.50,
        min_rain: 0.0,
        max_rain: 1.0,
        min_fert: 0.0,
        max_fert: 0.28,
        min_y: 0.58,
        max_y: 1.0,
        transition_size: 0.090,
        layers: [
            HorizonBlockKind::RockGravel,
            HorizonBlockKind::RockGravel,
            HorizonBlockKind::MotherRock,
        ],
    },
    SurfaceHorizon {
        min_temp: 0.54,
        max_temp: 1.0,
        min_rain: 0.0,
        max_rain: 0.30,
        min_fert: 0.0,
        max_fert: 0.42,
        min_y: 0.36,
        max_y: 0.72,
        transition_size: 0.085,
        layers: [
            HorizonBlockKind::RockSand,
            HorizonBlockKind::RockSand,
            HorizonBlockKind::MotherRock,
        ],
    },
    SurfaceHorizon {
        min_temp: 0.48,
        max_temp: 1.0,
        min_rain: 0.22,
        max_rain: 0.52,
        min_fert: 0.16,
        max_fert: 0.72,
        min_y: 0.38,
        max_y: 0.68,
        transition_size: 0.095,
        layers: [
            HorizonBlockKind::DryGrassSoil,
            HorizonBlockKind::SubSoil,
            HorizonBlockKind::RockGravel,
        ],
    },
    SurfaceHorizon {
        min_temp: 0.18,
        max_temp: 0.94,
        min_rain: 0.26,
        max_rain: 1.0,
        min_fert: 0.20,
        max_fert: 1.0,
        min_y: 0.36,
        max_y: 0.74,
        transition_size: 0.105,
        layers: [
            HorizonBlockKind::GrassSoil,
            HorizonBlockKind::SubSoil,
            HorizonBlockKind::RockGravel,
        ],
    },
    SurfaceHorizon {
        min_temp: -1.0,
        max_temp: 2.0,
        min_rain: -1.0,
        max_rain: 2.0,
        min_fert: -1.0,
        max_fert: 2.0,
        min_y: 0.0,
        max_y: 2.0,
        transition_size: 0.10,
        layers: [
            HorizonBlockKind::SubSoil,
            HorizonBlockKind::RockGravel,
            HorizonBlockKind::MotherRock,
        ],
    },
];

#[inline]
fn range_dist(val: f32, lo: f32, hi: f32) -> f32 {
    if val < lo {
        lo - val
    } else if val > hi {
        val - hi
    } else {
        0.0
    }
}

#[inline]
#[allow(clippy::too_many_arguments)]
pub fn pick_soil_block(
    depth_idx: i32,
    y: i32,
    temp: f32,
    rain_rel: f32,
    fertility_rel: f32,
    beach_rel: f32,
    layer_var: f32,
    rock: BlockId,
    rnd: &mut LcgRandom,
) -> Option<BlockId> {
    let temp_rel = ((temp + 20.0) / 60.0).clamp(0.0, 1.0);
    let rain_n = rain_rel.clamp(0.0, 1.0);
    let fert_n = fertility_rel.clamp(0.0, 1.0);
    let y_rel = (y as f32 / CHUNK_H as f32).clamp(0.0, 1.0);
    let coh_rand = layer_var.clamp(0.0, 1.0);
    let fine_rand = rnd.next_float().clamp(0.0, 1.0);
    let pos_rand = (0.88 * coh_rand + 0.12 * fine_rand).clamp(0.0, 1.0);
    let slot = depth_idx.clamp(0, 2) as usize;

    if beach_rel > 0.5 && y <= WATER_LEVEL + 2 && pos_rand < (beach_rel - 0.30).min(0.85) {
        return Some(if slot <= 1 {
            rock.to_sand()
        } else {
            rock.to_gravel()
        });
    }

    for rule in &SURFACE_HORIZONS {
        let trf_dist = range_dist(temp_rel, rule.min_temp, rule.max_temp) * 1.35
            + range_dist(rain_n, rule.min_rain, rule.max_rain) * 1.25
            + range_dist(fert_n, rule.min_fert, rule.max_fert) * 0.90;
        let y_dist = range_dist(y_rel, rule.min_y, rule.max_y) * 1.50;
        if trf_dist + y_dist <= coh_rand * rule.transition_size {
            if slot == 0
                && matches!(rock, BlockId::Sandstone | BlockId::RedSandstone)
                && rain_n < 0.45
                && pos_rand > 0.78
            {
                return Some(rock.to_sand());
            }
            return Some(rule.layers[slot].resolve(rock, fert_n, rain_n, temp, fine_rand));
        }
    }

    Some(rock.to_gravel())
}
