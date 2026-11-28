//! Seeded 32x32 macro-column branching tunnel & vertical shaft cave carver
//! with deep volcanic basalt+lava basins, crystal pockets, and water-table protection.

#![allow(dead_code)]

use super::landform_shaper::TerrainKernel;
use crate::maths::{fast_cos, fast_sin, murmur_hash3, LcgRandom};
use crate::world::block::BlockId;
use crate::world::chunk::{ColumnGenScratch, CHUNK_H, CHUNK_W, WATER_LEVEL};
use crate::world::config::{CAVES_PER_MACRO_COLUMN, MACRO_CHUNK_SIZE};
use std::f32::consts::TAU;

pub fn carve_caves_column(scratch: &mut ColumnGenScratch, kernel: &TerrainKernel) {
    let cx = scratch.col.cx;
    let cz = scratch.col.cz;
    let wx0 = cx * CHUNK_W as i32;
    let wz0 = cz * CHUNK_W as i32;

    let mut cave_height_distort = [0.0f64; 256];
    for lz in 0..CHUNK_W {
        for lx in 0..CHUNK_W {
            let mut val = kernel
                .cave_heightvar_noise
                .noise_2d((wx0 + lx as i32) as f64, (wz0 + lz as i32) as f64)
                - 0.5;
            val = if val > 0.0 {
                (val - 0.07).max(0.0)
            } else {
                (val + 0.07).min(0.0)
            };
            cave_height_distort[lz * CHUNK_W + lx] = 128.0 * val;
        }
    }

    let cx32 = cx.div_euclid(2);
    let cz32 = cz.div_euclid(2);
    let mut chunk_rand = LcgRandom::new(kernel.seed.wrapping_add(7129));
    let mut cave_rand = LcgRandom::new(kernel.seed.wrapping_add(123_128));
    let max_range = 3i32;
    let rnd_size = (MACRO_CHUNK_SIZE * MACRO_CHUNK_SIZE) * (CHUNK_H as i32 - 20);
    let cave_pct = (CAVES_PER_MACRO_COLUMN * 100.0).round() as i32;

    for gdz in -max_range..=max_range {
        for gdx in -max_range..=max_range {
            let scx32 = cx32 + gdx;
            let scz32 = cz32 + gdz;
            chunk_rand.init_position_seed_2d(scx32, scz32);
            if chunk_rand.next_int_bounded(100) >= cave_pct {
                continue;
            }
            let r = chunk_rand.next_int_bounded(rnd_size);
            let pos_x = (scx32 * MACRO_CHUNK_SIZE + (r % MACRO_CHUNK_SIZE) - wx0) as f64;
            let r2 = r / MACRO_CHUNK_SIZE;
            let pos_z = (scz32 * MACRO_CHUNK_SIZE + (r2 % MACRO_CHUNK_SIZE) - wz0) as f64;
            let pos_y = (r2 / MACRO_CHUNK_SIZE + 8) as f64;

            let hor_angle = chunk_rand.next_float() * TAU;
            let vert_angle = (chunk_rand.next_float() - 0.5) * 0.25;
            let mut hor_size = chunk_rand.next_float() * 2.0 + chunk_rand.next_float();
            let mut ver_size = 0.75 + chunk_rand.next_float() * 0.4;

            let rv = chunk_rand.next_int_bounded(500_000_000);
            if rv % 100 < 4 {
                hor_size += chunk_rand.next_float();
                ver_size = 0.25 + chunk_rand.next_float() * 0.2;
            } else if rv % 100 == 4 {
                hor_size = 0.75 + chunk_rand.next_float();
                ver_size = chunk_rand.next_float() * 2.0 + chunk_rand.next_float();
            }

            let extra_branchy = pos_y < (WATER_LEVEL as f64 * 0.5) && (rv / 100) % 50 == 0;
            let rnd1000 = (rv / 5000) % 1000;
            let curviness = if rv / 5_000_000 != 0 {
                if rnd1000 < 30 {
                    0.5
                } else {
                    0.1
                }
            } else {
                0.035
            };
            let max_base = 2 * MACRO_CHUNK_SIZE - 16;
            let max_iters = max_base - chunk_rand.next_int_bounded(max_base / 4);

            let cseed = chunk_rand.next_int_bounded(10_000_000) as i64;
            cave_rand.set_world_seed(cseed);
            cave_rand.init_position_seed_2d(scx32, scz32);

            carve_tunnel(
                scratch,
                kernel,
                &cave_height_distort,
                &mut cave_rand,
                pos_x,
                pos_y,
                pos_z,
                hor_angle,
                vert_angle,
                hor_size,
                ver_size,
                0,
                max_iters,
                0,
                extra_branchy,
                curviness,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn carve_tunnel(
    scratch: &mut ColumnGenScratch,
    kernel: &TerrainKernel,
    cave_height_distort: &[f64; 256],
    cave_rand: &mut LcgRandom,
    mut pos_x: f64,
    mut pos_y: f64,
    mut pos_z: f64,
    mut hor_angle: f32,
    mut vert_angle: f32,
    hor_size: f32,
    ver_size: f32,
    mut cur_iter: i32,
    max_iters: i32,
    mut branch_level: i32,
    extra_branchy: bool,
    curviness: f32,
) {
    let mut hor_ang_change = 0.0f32;
    let mut ver_ang_change = 0.0f32;
    let mut hor_gain = 0.0f32;
    let mut hor_loss = 0.0f32;
    let mut hor_gain_acc = 0.0f32;
    let mut hor_loss_acc = 0.0f32;
    let mut ver_gain = 0.0f32;
    let mut ver_loss = 0.0f32;
    let mut ver_gain_acc = 0.0f32;
    let mut ver_loss_acc = 0.0f32;
    let mut size_speed_acc = 0.15f32;
    let mut size_speed_gain = 0.0f32;

    let branch_rand = (branch_level + 1) * if extra_branchy { 12 } else { 25 };

    while cur_iter < max_iters {
        cur_iter += 1;
        let rel_pos = cur_iter as f32 / max_iters as f32;
        let mut hor_radius =
            1.5 + fast_sin(rel_pos * std::f32::consts::PI) * hor_size + hor_gain_acc;
        hor_radius = hor_radius.min((hor_radius - hor_loss_acc).max(1.0));
        let mut ver_radius = 1.5
            + fast_sin(rel_pos * std::f32::consts::PI) * (ver_size + hor_loss_acc * 0.25)
            + ver_gain_acc;
        ver_radius = ver_radius.min((ver_radius - ver_loss_acc).max(0.6));

        let adv_hor = fast_cos(vert_angle);
        let adv_ver = fast_sin(vert_angle);
        if ver_radius < 1.0 {
            vert_angle *= 0.1;
        }
        pos_x += (fast_cos(hor_angle) * adv_hor) as f64;
        pos_y += adv_ver.clamp(-ver_radius, ver_radius) as f64;
        pos_z += (fast_sin(hor_angle) * adv_hor) as f64;
        vert_angle *= 0.8;

        let rrnd = cave_rand.next_int_bounded(800_000);
        if rrnd / 10_000 == 0 {
            size_speed_gain = cave_rand.next_float() * cave_rand.next_float() * 0.5;
        }
        let mut rnd = rrnd % 10_000;
        if {
            rnd -= 30;
            rnd <= 0
        } {
            hor_angle = cave_rand.next_float() * TAU;
        } else if {
            rnd -= 76;
            rnd <= 0
        } {
            hor_angle += cave_rand.next_float() * std::f32::consts::PI - std::f32::consts::FRAC_PI_2;
        } else if {
            rnd -= 60;
            rnd <= 0
        } {
            hor_gain = cave_rand.next_float() * cave_rand.next_float() * 3.5;
        } else if {
            rnd -= 60;
            rnd <= 0
        } {
            hor_loss = cave_rand.next_float() * cave_rand.next_float() * 10.0;
        } else if {
            rnd -= 50;
            rnd <= 0
        } {
            if pos_y < (WATER_LEVEL - 10) as f64 {
                ver_loss = cave_rand.next_float() * cave_rand.next_float() * 12.0;
                hor_gain = hor_gain.max(cave_rand.next_float() * cave_rand.next_float() * 3.0);
            }
        } else if {
            rnd -= 9;
            rnd <= 0
        } {
            if pos_y < (WATER_LEVEL - 20) as f64 {
                hor_gain = 1.0 + cave_rand.next_float() * cave_rand.next_float() * 5.0;
            }
        } else if {
            rnd -= 9;
            rnd <= 0
        } {
            ver_gain = 2.0 + cave_rand.next_float() * cave_rand.next_float() * 7.0;
        } else if {
            rnd -= 100;
            rnd <= 0
        } && pos_y < 19.0
        {
            ver_gain = 2.0 + cave_rand.next_float() * cave_rand.next_float() * 5.0;
            hor_gain = 4.0 + cave_rand.next_float() * cave_rand.next_float() * 9.0;
        }

        size_speed_acc = (size_speed_acc + size_speed_gain * 0.05).max(0.1);
        size_speed_gain -= 0.02;
        hor_gain_acc = (hor_gain_acc + hor_gain * size_speed_acc).max(0.0);
        hor_gain -= 0.45;
        hor_loss_acc = (hor_loss_acc + hor_loss * size_speed_acc).max(0.0);
        hor_loss -= 0.4;
        ver_gain_acc = (ver_gain_acc + ver_gain * size_speed_acc).max(0.0);
        ver_gain -= 0.45;
        ver_loss_acc = (ver_loss_acc + ver_loss * size_speed_acc).max(0.0);
        ver_loss -= 0.4;

        hor_angle += curviness * hor_ang_change;
        vert_angle += curviness * ver_ang_change;
        ver_ang_change =
            0.9 * ver_ang_change + cave_rand.next_float_minus_to_plus_one() * cave_rand.next_float() * 3.0;
        hor_ang_change =
            0.9 * hor_ang_change + cave_rand.next_float_minus_to_plus_one() * cave_rand.next_float();
        if rrnd % 140 == 0 {
            hor_ang_change *= cave_rand.next_float() * 6.0;
        }

        let brand = branch_rand + 2 * ((pos_y as i32) - (WATER_LEVEL - 20)).max(0);
        if branch_level < 3
            && (ver_radius > 1.0 || hor_radius > 1.0)
            && cave_rand.next_int_bounded(brand.max(1)) == 0
        {
            let sub_max = max_iters - (cave_rand.next_float() * 0.5 * max_iters as f32) as i32;
            let sub_hor =
                hor_angle + (cave_rand.next_float() + cave_rand.next_float() - 1.0) + std::f32::consts::PI;
            let sub_ver = vert_angle + (cave_rand.next_float() - 0.5) * (cave_rand.next_float() - 0.5);
            carve_tunnel(
                scratch,
                kernel,
                cave_height_distort,
                cave_rand,
                pos_x,
                pos_y + ver_gain_acc as f64 * 0.5,
                pos_z,
                sub_hor,
                sub_ver,
                hor_size,
                ver_size + ver_gain_acc,
                cur_iter,
                sub_max,
                branch_level + 1,
                extra_branchy,
                curviness,
            );
        }

        if branch_level < 1
            && hor_radius > 3.0
            && pos_y > 60.0
            && cave_rand.next_int_bounded(60) == 0
        {
            let shaft_iters = max_iters
                - (cave_rand.next_float() * 0.5 * max_iters as f32) as i32
                + (pos_y / 5.0 * (0.5 + 0.5 * cave_rand.next_float() as f64)) as i32;
            let sub_hor =
                hor_angle + (cave_rand.next_float() + cave_rand.next_float() - 1.0) + std::f32::consts::PI;
            let sub_ver = -1.6707964 + 0.2 * cave_rand.next_float();
            carve_shaft(
                scratch,
                kernel,
                cave_height_distort,
                cave_rand,
                pos_x,
                pos_y + ver_gain_acc as f64 * 0.5,
                pos_z,
                sub_hor,
                sub_ver,
                (hor_radius - 1.0).min(3.5),
                ver_size + ver_gain_acc,
                cur_iter,
                shaft_iters,
            );
            branch_level += 1;
        }

        let vr_total = ver_radius + ver_gain_acc;
        if !(hor_radius >= 2.0 && rrnd % 5 == 0)
            && pos_x + (hor_radius as f64) * 2.0 > 0.0
            && pos_x - (hor_radius as f64) * 2.0 < 16.0
            && pos_z + (hor_radius as f64) * 2.0 > 0.0
            && pos_z - (hor_radius as f64) * 2.0 < 16.0
        {
            carve_ellipsoid(
                scratch,
                kernel,
                cave_height_distort,
                hor_radius,
                vr_total,
                pos_x,
                pos_y + ver_gain_acc as f64 * 0.5,
                pos_z,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn carve_shaft(
    scratch: &mut ColumnGenScratch,
    kernel: &TerrainKernel,
    cave_height_distort: &[f64; 256],
    cave_rand: &mut LcgRandom,
    mut pos_x: f64,
    mut pos_y: f64,
    mut pos_z: f64,
    hor_angle: f32,
    mut vert_angle: f32,
    hor_size: f32,
    ver_size: f32,
    cave_cur_iter: i32,
    max_iters: i32,
) {
    let mut ver_ang_change = 0.0f32;
    let mut cur_iter = 0i32;
    while cur_iter < max_iters {
        cur_iter += 1;
        let rel_pos = cur_iter as f32 / max_iters as f32;
        let hor_radius = hor_size * (1.0 - rel_pos * 0.33);
        let ver_radius = hor_radius * ver_size;
        let adv_hor = fast_cos(vert_angle);
        let adv_ver = fast_sin(vert_angle);
        if ver_radius < 1.0 {
            vert_angle *= 0.1;
        }
        pos_x += (fast_cos(hor_angle) * adv_hor) as f64;
        pos_y += adv_ver.clamp(-ver_radius, ver_radius) as f64;
        pos_z += (fast_sin(hor_angle) * adv_hor) as f64;
        vert_angle += 0.1 * ver_ang_change;
        ver_ang_change =
            0.9 * ver_ang_change + (cave_rand.next_float() - cave_rand.next_float()) * cave_rand.next_float() / 3.0;

        if max_iters - cur_iter < 10 {
            let n = 3 + cave_rand.next_int_bounded(4);
            for _ in 0..n {
                let h_ang = cave_rand.next_float() * TAU;
                let v_ang = (cave_rand.next_float() - 0.5) * 0.25;
                carve_tunnel(
                    scratch,
                    kernel,
                    cave_height_distort,
                    cave_rand,
                    pos_x,
                    pos_y,
                    pos_z,
                    h_ang,
                    v_ang,
                    hor_size + 1.0,
                    ver_size,
                    cave_cur_iter,
                    max_iters,
                    1,
                    false,
                    0.1,
                );
            }
            break;
        }

        if (cave_rand.next_int_bounded(5) != 0 || hor_radius < 2.0)
            && pos_x + (hor_radius as f64) * 2.0 > 0.0
            && pos_x - (hor_radius as f64) * 2.0 < 16.0
            && pos_z + (hor_radius as f64) * 2.0 > 0.0
            && pos_z - (hor_radius as f64) * 2.0 < 16.0
        {
            carve_ellipsoid(
                scratch,
                kernel,
                cave_height_distort,
                hor_radius,
                ver_radius,
                pos_x,
                pos_y,
                pos_z,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn carve_ellipsoid(
    scratch: &mut ColumnGenScratch,
    kernel: &TerrainKernel,
    cave_height_distort: &[f64; 256],
    hor_radius: f32,
    ver_radius: f32,
    center_x: f64,
    center_y: f64,
    center_z: f64,
) {
    let near_lava_scale = if center_y < 22.0 {
        1.0 + (1.0 - (center_y - 12.0).abs() / 10.0).max(0.0)
    } else {
        1.0
    };
    let hor_radius = (hor_radius as f64 * near_lava_scale) as f32;
    let ver_radius = (ver_radius as f64 * near_lava_scale) as f32;

    let min_dx = ((center_x - hor_radius as f64 - 1.0).floor() as i32).clamp(0, 15);
    let max_dx = ((center_x + hor_radius as f64 + 2.0).ceil() as i32).clamp(0, 15);
    let min_dz = ((center_z - hor_radius as f64 - 1.0).floor() as i32).clamp(0, 15);
    let max_dz = ((center_z + hor_radius as f64 + 2.0).ceil() as i32).clamp(0, 15);
    let min_dy = ((center_y - (ver_radius * 0.7) as f64 - 2.0).floor() as i32).clamp(2, 253);
    let max_dy = ((center_y + ver_radius as f64 + 2.0).ceil() as i32).clamp(2, 245);

    let hr_g = (hor_radius + 1.0) as f64;
    let vr_g = (ver_radius + 2.0) as f64;
    let hr_g_sq = hr_g * hr_g;
    let vr_g_sq = vr_g * vr_g;
    let distort_str = ((ver_radius as f64) / 4.0).clamp(0.0, 0.1);

    for lx in min_dx..=max_dx {
        let xdist = (lx as f64 - center_x).powi(2) / hr_g_sq;
        for lz in min_dz..=max_dz {
            let zdist = (lz as f64 - center_z).powi(2) / hr_g_sq;
            let hrnd = cave_height_distort[lz as usize * CHUNK_W + lx as usize] * distort_str;
            for y in min_dy..=(max_dy + 8).min(254) {
                let dy = y as f64 - center_y;
                let hfac = if dy > 0.0 { hrnd * hrnd } else { 0.0 };
                let ydist = (dy * dy) / (vr_g_sq + hfac);
                if xdist + ydist + zdist <= 1.0 {
                    let blk = scratch.col.get_block(lx as usize, y as usize, lz as usize);
                    if blk.is_water_like() || matches!(blk, BlockId::LakeIce | BlockId::GlacierIce) {
                        return;
                    }
                }
            }
        }
    }

    let hr = hor_radius as f64;
    let vr = ver_radius as f64;
    if hr <= 0.3 || vr <= 0.3 {
        return;
    }
    let hr_sq = hr * hr;
    let vr_sq = vr * vr;
    let wx0 = scratch.col.cx * CHUNK_W as i32;
    let wz0 = scratch.col.cz * CHUNK_W as i32;
    let y_lava_start = 4;

    for lx in min_dx..=max_dx {
        let xdist = (lx as f64 - center_x).powi(2) / hr_sq;
        for lz in min_dz..=max_dz {
            let zdist = (lz as f64 - center_z).powi(2) / hr_sq;
            let col_idx = lz as usize * CHUNK_W + lx as usize;
            let hrnd = cave_height_distort[col_idx] * distort_str;
            let surface_y = scratch.terrain_hm[col_idx];
            for y in (min_dy..=(max_dy + 6).min(254)).rev() {
                let dy = y as f64 - center_y;
                let hfac = if dy > 0.0 {
                    hrnd * hrnd * ((y - surface_y).abs() as f64 / 10.0).min(1.0)
                } else {
                    0.0
                };
                let ydist = (dy * dy) / (vr_sq + hfac);
                if xdist + ydist + zdist > 1.0 {
                    continue;
                }
                if scratch.terrain_hm[col_idx] == y {
                    scratch.terrain_hm[col_idx] = (y - 1).max(1);
                    scratch.rain_hm[col_idx] = (scratch.rain_hm[col_idx] - 1).max(1);
                }
                if y <= 11 {
                    let val = kernel
                        .cave_basalt_noise
                        .noise_2d((wx0 + lx) as f64, (wz0 + lz) as f64);
                    if y <= y_lava_start && val > 0.42 {
                        scratch.col.set_block(lx as usize, y as usize, lz as usize, BlockId::Lava);
                    } else if (y == 11 && val > 0.65) || y < 11 {
                        scratch.col.set_block(lx as usize, y as usize, lz as usize, BlockId::Basalt);
                    } else {
                        scratch.col.set_block(lx as usize, y as usize, lz as usize, BlockId::Air);
                    }
                } else {
                    scratch.col.set_block(lx as usize, y as usize, lz as usize, BlockId::Air);
                }
            }
        }
    }

    let cx_i = center_x.round() as i32;
    let cz_i = center_z.round() as i32;
    if (1..=14).contains(&cx_i) && (1..=14).contains(&cz_i) && center_y < 60.0 {
        let h = murmur_hash3(wx0 + cx_i, center_y as i32, wz0 + cz_i);
        if h.rem_euclid(23) == 0 {
            let min_scan = (center_y as i32 - ver_radius as i32 - 2).clamp(12, 58);
            let max_scan = (center_y as i32 + 1).clamp(12, 62);
            for y in min_scan..=max_scan {
                let b = scratch.col.get_block(cx_i as usize, y as usize, cz_i as usize);
                let below = scratch.col.get_block(cx_i as usize, (y - 1) as usize, cz_i as usize);
                if b == BlockId::Air && below.is_rock() {
                    scratch
                        .col
                        .set_block(cx_i as usize, y as usize, cz_i as usize, BlockId::QuartzCrystals);
                    break;
                }
            }
        }
    }
}
