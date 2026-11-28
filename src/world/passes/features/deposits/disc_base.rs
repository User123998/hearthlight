//! Shared elliptical disc deposit rasterizer handling host-rock filters,
//! noise edge distortion, vertical region warping, surface ore indicators, and fire clay beds.

#![allow(dead_code)]

use super::child_veins;
use crate::maths::LcgRandom;
use crate::world::block::BlockId;
use crate::world::chunk::{ChunkWindow, CHUNK_H, CHUNK_W, REGION_CHUNKS, WATER_LEVEL};
use crate::world::config::{DepositSpec, MACRO_CHUNK_SIZE, REGION_SIZE};
use crate::world::passes::terrain::landform_shaper::TerrainKernel;
use crate::world::regions::{RegionCache, RegionMap};

#[inline]
pub fn sample_deposit_y_distort(region: &RegionMap, wx: i32, wy: i32, wz: i32) -> f32 {
    let rx_f = wx.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
    let rz_f = wz.rem_euclid(REGION_SIZE) as f32 / CHUNK_W as f32;
    let step = region.ore_distort_top.inner_size() as f32 / REGION_CHUNKS as f32;
    let y_top = region
        .ore_distort_top
        .get_int_lerped_correctly(rx_f * step, rz_f * step)
        - 20.0;
    let y_bot = region
        .ore_distort_bottom
        .get_int_lerped_correctly(rx_f * step, rz_f * step)
        - 20.0;
    let y_rel = (wy as f32 / CHUNK_H as f32).clamp(0.0, 1.0);
    y_bot * (1.0 - y_rel) + y_top * y_rel
}

pub trait DiscDepthStrategy {
    fn pick_center_y(&self, center_wx: i32, center_wz: i32, surface_y: i32, rand: &mut LcgRandom) -> i32;
    fn column_y_and_thickness(
        &self,
        spec: &DepositSpec,
        base_center_y: i32,
        base_thickness: i32,
        col_surface_y: i32,
        distance_to_edge: f64,
        y_distort: f32,
    ) -> (i32, i32);
}

#[allow(clippy::too_many_arguments)]
pub fn generate_disc_deposit<S: DiscDepthStrategy>(
    window: &mut ChunkWindow<'_>,
    kernel: &TerrainKernel,
    regions: &RegionCache,
    spec: &DepositSpec,
    strategy: &S,
    mcx: i32,
    mcz: i32,
    try_idx: i32,
    rand: &mut LcgRandom,
) {
    let base_wx = mcx * MACRO_CHUNK_SIZE;
    let base_wz = mcz * MACRO_CHUNK_SIZE;
    let center_wx = base_wx + rand.next_int_bounded(MACRO_CHUNK_SIZE);
    let center_wz = base_wz + rand.next_int_bounded(MACRO_CHUNK_SIZE);

    let mut radius_dist = spec.radius;
    let radius = (radius_dist.next_float(1.0, rand)).clamp(1.5, 16.0);
    let radius_x = radius.ceil() as i32;
    let radius_z = radius.ceil() as i32;

    let tgt_wx0 = window.target_cx * CHUNK_W as i32;
    let tgt_wz0 = window.target_cz * CHUNK_W as i32;
    if center_wx + radius_x < tgt_wx0 - 1
        || center_wz + radius_z < tgt_wz0 - 1
        || center_wx - radius_x >= tgt_wx0 + CHUNK_W as i32 + 1
        || center_wz - radius_z >= tgt_wz0 + CHUNK_W as i32 + 1
    {
        return;
    }

    if spec.with_ore_map {
        let rx = center_wx.div_euclid(REGION_SIZE);
        let rz = center_wz.div_euclid(REGION_SIZE);
        let region = regions.get_region(rx, rz);
        let ore_factor = region.sample_ore_density(spec.code, center_wx, center_wz);
        if rand.next_float() > ore_factor {
            return;
        }
    }

    let center_surface_y = window.get_terrain_height(center_wx, center_wz).unwrap_or(WATER_LEVEL);
    let center_y = strategy.pick_center_y(center_wx, center_wz, center_surface_y, rand);
    if !(2..CHUNK_H as i32 - 3).contains(&center_y) {
        return;
    }

    let mut th_dist = spec.thickness;
    let mut th_f = th_dist.next_float(1.0, rand).max(1.0);
    let th_floor = th_f.floor() as i32;
    if rand.next_float() < (th_f - th_floor as f32) {
        th_f += 1.0;
    }
    let deposit_thickness = (th_f as i32).max(1);
    let should_gen_surface = spec.surface_block.is_some() && rand.next_float() <= spec.surface_block_chance;

    let x_rad_sq_inv = 1.0 / (radius * radius);
    let z_rad_sq_inv = 1.0 / (radius * radius);

    let min_x = (center_wx - radius_x).max(tgt_wx0);
    let max_x = (center_wx + radius_x).min(tgt_wx0 + CHUNK_W as i32 - 1);
    let min_z = (center_wz - radius_z).max(tgt_wz0);
    let max_z = (center_wz + radius_z).min(tgt_wz0 + CHUNK_W as i32 - 1);

    let deposit_seed = kernel.seed.wrapping_add((try_idx as i64) * 7919 + 31337);

    for wx in min_x..=max_x {
        let dx = (wx - center_wx) as f32;
        let x_sq = dx * dx * x_rad_sq_inv;
        for wz in min_z..=max_z {
            let dz = (wz - center_wz) as f32;
            let noise_edge = if radius > 3.0 {
                kernel.deposit_noise.noise_2d(wx as f64 / 3.0, wz as f64 / 3.0) * 0.22
            } else {
                0.0
            };
            let dist_to_edge = 1.0 - noise_edge - (x_sq + dz * dz * z_rad_sq_inv) as f64;
            if dist_to_edge < 0.0 {
                continue;
            }

            let Some(col_surface_y) = window.get_terrain_height(wx, wz) else {
                continue;
            };
            let rx = wx.div_euclid(REGION_SIZE);
            let rz = wz.div_euclid(REGION_SIZE);
            let region = regions.get_region(rx, rz);
            let y_distort = sample_deposit_y_distort(&region, wx, center_y, wz) * 0.15;

            let (mut pos_y, col_thickness) = strategy.column_y_and_thickness(
                spec,
                center_y,
                deposit_thickness,
                col_surface_y,
                dist_to_edge,
                y_distort,
            );
            if pos_y >= CHUNK_H as i32 - 2 || (center_y - pos_y).abs() > spec.max_y_roughness {
                continue;
            }

            let mut placed_any = false;
            for layer_i in 0..col_thickness {
                if pos_y <= 1 {
                    break;
                }
                let existing = window.get_block(wx, pos_y, wz);
                if spec.host_filter.matches(existing) {
                    window.set_block(wx, pos_y, wz, spec.place_block);
                    placed_any = true;
                    if let Some(under_clay) = spec.under_clay_block {
                        if layer_i == col_thickness - 1 && pos_y > 2 && window.get_block(wx, pos_y - 1, wz).is_rock() {
                            window.set_block(wx, pos_y - 1, wz, under_clay);
                        }
                    }
                }
                pos_y -= 1;
            }

            if placed_any {
                if let Some(child_rule) = spec.child {
                    let mut col_rnd = LcgRandom::new(deposit_seed);
                    col_rnd.init_position_seed_3d(wx, pos_y + 1, wz);
                    if col_rnd.next_float() < 0.12 {
                        child_veins::place_child_cloud(
                            window,
                            &child_rule,
                            wx,
                            pos_y + 1,
                            wz,
                            &mut col_rnd,
                        );
                    }
                }

                if should_gen_surface {
                    if let Some(surf_blk) = spec.surface_block {
                        let surf_y = col_surface_y;
                        let depth = surf_y - (pos_y + 1);
                        let sea_scale = 9.0 * (WATER_LEVEL as f32 / 110.0);
                        let chance = spec.surface_block_chance * (1.11 - depth as f32 / sea_scale).max(0.0);
                        let mut surf_rnd = LcgRandom::new(deposit_seed.wrapping_add(17));
                        surf_rnd.init_position_seed_2d(wx, wz);
                        let ground = window.get_block(wx, surf_y, wz);
                        let valid_ground = ground.is_rock()
                            || ground.is_plant_substrate()
                            || matches!(
                                ground,
                                BlockId::GraniteGravel
                                    | BlockId::LimestoneGravel
                                    | BlockId::BasaltGravel
                                    | BlockId::GraniteSand
                                    | BlockId::SandstoneSand
                                    | BlockId::RedSandstoneSand
                            );
                        if surf_y < CHUNK_H as i32 - 2
                            && surf_rnd.next_float() < chance
                            && valid_ground
                            && window.get_block(wx, surf_y + 1, wz) == BlockId::Air
                        {
                            window.set_block(wx, surf_y + 1, wz, surf_blk);
                        }
                    }
                }
            }
        }
    }
}
