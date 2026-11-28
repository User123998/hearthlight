//! Climate, fertility, forest cover, elevation, and aquatic habitat selector for trees and shrubs.

#![allow(dead_code)]

use crate::maths::LcgRandom;
use crate::world::chunk::{CHUNK_H, WATER_LEVEL};
use crate::world::climate::Climate;
use crate::world::config::{TreeHabitat, TreeSpecies, TREE_VARIANTS};

#[inline]
#[allow(clippy::too_many_arguments)]
fn evaluate_rule_score(
    min_temp: i32,
    max_temp: i32,
    min_rain: i32,
    max_rain: i32,
    min_fert: i32,
    max_fert: i32,
    min_forest: i32,
    max_forest: i32,
    min_height: f32,
    max_height: f32,
    weight: f32,
    temp: i32,
    rain: i32,
    fertility: i32,
    forest_val: i32,
    world_height_frac: f32,
    rnd: &mut LcgRandom,
) -> f32 {
    if temp < min_temp - 4
        || temp > max_temp + 4
        || rain < min_rain - 20
        || rain > max_rain + 20
        || world_height_frac < min_height - 0.08
        || world_height_frac > max_height + 0.08
    {
        return 0.0;
    }

    let fert_mid = (min_fert + max_fert) as f32 * 0.5;
    let fert_rng = ((max_fert - min_fert) as f32 * 0.5).max(1.0);
    let rain_mid = (min_rain + max_rain) as f32 * 0.5;
    let rain_rng = ((max_rain - min_rain) as f32 * 0.5).max(1.0);
    let temp_mid = (min_temp + max_temp) as f32 * 0.5;
    let temp_rng = ((max_temp - min_temp) as f32 * 0.5).max(1.0);
    let for_mid = (min_forest + max_forest) as f32 * 0.5;
    let for_rng = ((max_forest - min_forest) as f32 * 0.5).max(1.0);
    let h_mid = (min_height + max_height) * 0.5;
    let h_rng = ((max_height - min_height) * 0.5).max(0.01);

    let fd = (fertility as f32 - fert_mid).abs() / fert_rng;
    let rd = (rain as f32 - rain_mid).abs() / rain_rng;
    let td = (temp as f32 - temp_mid).abs() / temp_rng;
    let fod = (forest_val as f32 - for_mid).abs() / for_rng;
    let hd = (world_height_frac - h_mid).abs() / h_rng;

    let dist_sq = (1.2 * fd * fd - 1.0).max(0.0)
        + (1.2 * rd * rd - 1.0).max(0.0)
        + (1.2 * td * td - 1.0).max(0.0)
        + (1.2 * fod * fod - 1.0).max(0.0)
        + (1.2 * hd * hd - 1.0).max(0.0);

    if rnd.next_float() >= dist_sq {
        let suit = (1.0 - (fd + rd + td + fod + hd) / 5.0).clamp(0.0, 1.0);
        suit * weight / 100.0
    } else {
        0.0
    }
}

pub fn pick_tree_for_climate(
    rnd: &mut LcgRandom,
    climate_packed: i32,
    forest_val: i32,
    y: i32,
    underwater: bool,
) -> Option<(TreeSpecies, f32)> {
    let temp = Climate::get_scaled_adjusted_temperature((climate_packed >> 16) & 0xFF, y - WATER_LEVEL);
    let rain = Climate::get_rainfall((climate_packed >> 8) & 0xFF, y);
    let fert_height_rel =
        ((y - WATER_LEVEL) as f32 / (CHUNK_H as i32 - WATER_LEVEL) as f32).max(0.0);
    let fertility = Climate::get_fertility(rain, temp as f32, fert_height_rel);
    let world_height_frac = (y as f32 / CHUNK_H as f32).clamp(0.0, 1.0);

    let mut scores = [0.0f32; TREE_VARIANTS.len()];
    let mut order = [0usize; TREE_VARIANTS.len()];
    let mut total = 0.0f32;

    for (idx, v) in TREE_VARIANTS.iter().enumerate() {
        order[idx] = idx;
        if v.species == TreeSpecies::Shrub {
            continue;
        }
        let habitat_ok = if underwater {
            matches!(v.habitat, TreeHabitat::LandAlsoWater | TreeHabitat::Water)
        } else {
            matches!(v.habitat, TreeHabitat::Land | TreeHabitat::LandAlsoWater)
        };
        if !habitat_ok {
            continue;
        }
        let w = evaluate_rule_score(
            v.min_temp,
            v.max_temp,
            v.min_rain,
            v.max_rain,
            v.min_fert,
            v.max_fert,
            v.min_forest,
            v.max_forest,
            v.min_height,
            v.max_height,
            v.weight,
            temp,
            rain,
            fertility,
            forest_val,
            world_height_frac,
            rnd,
        );
        scores[idx] = w;
        total += w;
    }

    if total <= 0.0001 {
        return None;
    }

    // Fisher-Yates shuffle matching `WgenTreeSupplier.cs` before weighted roulette selection.
    for i in (1..order.len()).rev() {
        let j = rnd.next_int_bounded((i + 1) as i32) as usize;
        order.swap(i, j);
    }

    let mut pick = rnd.next_float() * total;
    for &idx in &order {
        let v = &TREE_VARIANTS[idx];
        pick -= scores[idx];
        if pick <= 0.0005 && scores[idx] > 0.0 {
            let suit_bonus = (0.7 - scores[idx]).clamp(0.0, 0.7) / 0.7 * v.suitability_bonus;
            let size = v.min_size + rnd.next_float() * (v.max_size - v.min_size) + suit_bonus;
            return Some((v.species, size));
        }
    }
    None
}

pub fn pick_shrub_for_climate(
    rnd: &mut LcgRandom,
    climate_packed: i32,
    shrub_val: i32,
    y: i32,
) -> Option<(TreeSpecies, f32)> {
    let temp = Climate::get_scaled_adjusted_temperature((climate_packed >> 16) & 0xFF, y - WATER_LEVEL);
    let rain = Climate::get_rainfall((climate_packed >> 8) & 0xFF, y);
    let fert_height_rel =
        ((y - WATER_LEVEL) as f32 / (CHUNK_H as i32 - WATER_LEVEL) as f32).max(0.0);
    let fertility = Climate::get_fertility(rain, temp as f32, fert_height_rel);
    let world_height_frac = (y as f32 / CHUNK_H as f32).clamp(0.0, 1.0);

    for v in &TREE_VARIANTS {
        if v.species != TreeSpecies::Shrub {
            continue;
        }
        let w = evaluate_rule_score(
            v.min_temp,
            v.max_temp,
            v.min_rain,
            v.max_rain,
            v.min_fert,
            v.max_fert,
            v.min_forest,
            v.max_forest,
            v.min_height,
            v.max_height,
            v.weight,
            temp,
            rain,
            fertility,
            shrub_val,
            world_height_frac,
            rnd,
        );
        if w > 0.0001 {
            let size = v.min_size + rnd.next_float() * (v.max_size - v.min_size);
            return Some((TreeSpecies::Shrub, size));
        }
    }
    None
}
