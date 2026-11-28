//! Scenic spawn point search selecting temperate coastal/vista plateaus with gentle slope.

#![allow(dead_code)]

use crate::world::chunk::WATER_LEVEL;
use crate::world::climate::Climate;
use crate::world::passes::terrain::landform_shaper::{sample_column_profile, TerrainKernel};
use crate::world::regions::RegionCache;

pub fn find_scenic_spawn(kernel: &TerrainKernel, regions: &RegionCache) -> (f32, f32, f32) {
    let mut best_score = f32::NEG_INFINITY;
    let mut best = (8.5f32, (WATER_LEVEL + 8) as f32, 8.5f32);

    for r in (0..=288).step_by(16) {
        for a_i in 0..16 {
            let ang = (a_i as f32) * (std::f32::consts::TAU / 16.0);
            let wx = (ang.cos() * r as f32).round() as i32;
            let wz = (ang.sin() * r as f32).round() as i32;
            let (y, temp_u, rain_rel, _forest_rel, ocean) =
                sample_column_profile(kernel, regions, wx, wz);
            if y < WATER_LEVEL + 2 || y > WATER_LEVEL + 30 || ocean > 40 {
                continue;
            }
            let temp = Climate::get_scaled_adjusted_temperature_float(temp_u, y - WATER_LEVEL);

            let mut water_nearby = false;
            let mut high_vista = false;
            let mut max_drop = 0;
            for d in [(-24, 0), (24, 0), (0, -24), (0, 24), (48, 48), (-48, -48)] {
                let (ny, _, _, _, _) = sample_column_profile(kernel, regions, wx + d.0, wz + d.1);
                if ny < WATER_LEVEL - 1 {
                    water_nearby = true;
                }
                if ny >= WATER_LEVEL + 22 {
                    high_vista = true;
                }
                if d.0.abs() <= 24 && d.1.abs() <= 24 {
                    max_drop = max_drop.max((ny - y).abs());
                }
            }

            let mut score = 0.0f32;
            if (7.0..=21.0).contains(&temp) {
                score += 16.0;
            } else if temp < 2.0 {
                score -= 12.0;
            }
            if y <= WATER_LEVEL + 18 {
                score += 4.0;
            }
            if (0.36..=0.78).contains(&rain_rel) {
                score += 10.0;
            }
            if water_nearby {
                score += 10.0;
            }
            if high_vista {
                score += 6.0;
            }
            if max_drop <= 3 {
                score += 10.0;
            } else if max_drop > 8 {
                score -= 8.0;
            }
            score -= (r as f32) * 0.03;

            if score > best_score {
                best_score = score;
                best = (wx as f32 + 0.5, (y + 1) as f32 + 0.05, wz as f32 + 0.5);
            }
        }
    }
    best
}
