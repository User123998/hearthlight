//! Pass 4 (Initial Worldgen Skylight & Blocklight Seed Flood):
//! recomputes post-ecology column heightmaps and runs initial intra-chunk + neighbor-aware
//! sky/blocklight flooding before publishing to the live `LightEngine`.

#![allow(dead_code)]

use crate::world::chunk::{ChunkWindow, CHUNK_H, CHUNK_W};
use std::collections::VecDeque;

#[inline]
fn flood_dir_ok(b: crate::world::block::BlockId) -> u8 {
    b.light_attenuation()
}

/// Computes post-ecology `heightmap`, initializes direct skylight & emissives in `target`,
/// and performs fast initial intra-window skylight/emissive smoothing.
pub fn run_worldgen_lighting_pass(window: &mut ChunkWindow<'_>) {
    // 1. Sync authoritative heightmap and vertical skylight column attenuation.
    window.target.col.seed_initial_lighting();

    // 2. Flood emissive sources (lava, torches, lanterns, quartz crystals, jack-o'-lanterns, boiling water)
    //    and canopy-edge skylight inside the target column using neighbor pass-3 blocks as bounce bounds.
    let wx0 = window.target_cx * CHUNK_W as i32;
    let wz0 = window.target_cz * CHUNK_W as i32;

    let mut sky_q: VecDeque<(usize, usize, usize, u8)> = VecDeque::new();
    let mut blk_q: VecDeque<(usize, usize, usize, u8)> = VecDeque::new();

    for z in 0..CHUNK_W {
        for x in 0..CHUNK_W {
            let max_y = (window.target.col.heightmap[z * CHUNK_W + x] as usize + 2).min(CHUNK_H - 1);
            for y in 1..=max_y {
                let blk = window.target.col.get_block(x, y, z);
                let em = blk.emission();
                if em > 0 && em > window.target.col.get_block_light(x, y, z) {
                    window.target.col.set_block_light(x, y, z, em);
                    blk_q.push_back((x, y, z, em));
                }
                let sky = window.target.col.get_sky(x, y, z);
                if sky > 1 && y <= max_y {
                    // Seed horizontal skylight spreading near overhangs, leaves, and cave mouths.
                    for &(dx, dz) in &[(1isize, 0isize), (-1, 0), (0, 1), (0, -1)] {
                        let nx = x as isize + dx;
                        let nz = z as isize + dz;
                        let nb = if (0..CHUNK_W as isize).contains(&nx) && (0..CHUNK_W as isize).contains(&nz) {
                            window.target.col.get_block(nx as usize, y, nz as usize)
                        } else {
                            window.get_block(wx0 + nx as i32, y as i32, wz0 + nz as i32)
                        };
                        if flood_dir_ok(nb) < sky {
                            sky_q.push_back((x, y, z, sky));
                            break;
                        }
                    }
                }
            }
        }
    }

    const DIRS: [(isize, isize, isize); 6] = [
        (1, 0, 0),
        (-1, 0, 0),
        (0, 1, 0),
        (0, -1, 0),
        (0, 0, 1),
        (0, 0, -1),
    ];

    while let Some((x, y, z, level)) = blk_q.pop_front() {
        for &(dx, dy, dz) in &DIRS {
            let nx = x as isize + dx;
            let ny = y as isize + dy;
            let nz = z as isize + dz;
            if !(0..CHUNK_W as isize).contains(&nx)
                || !(0..CHUNK_W as isize).contains(&nz)
                || !(0..CHUNK_H as isize).contains(&ny)
            {
                continue;
            }
            let (ux, uy, uz) = (nx as usize, ny as usize, nz as usize);
            let atten = flood_dir_ok(window.target.col.get_block(ux, uy, uz)).max(1);
            if level > atten {
                let next = level - atten;
                if next > window.target.col.get_block_light(ux, uy, uz) {
                    window.target.col.set_block_light(ux, uy, uz, next);
                    blk_q.push_back((ux, uy, uz, next));
                }
            }
        }
    }

    while let Some((x, y, z, level)) = sky_q.pop_front() {
        for &(dx, dy, dz) in &DIRS {
            let nx = x as isize + dx;
            let ny = y as isize + dy;
            let nz = z as isize + dz;
            if !(0..CHUNK_W as isize).contains(&nx)
                || !(0..CHUNK_W as isize).contains(&nz)
                || !(0..CHUNK_H as isize).contains(&ny)
            {
                continue;
            }
            let (ux, uy, uz) = (nx as usize, ny as usize, nz as usize);
            let atten = flood_dir_ok(window.target.col.get_block(ux, uy, uz));
            let cost = if dy == -1 && level == 15 && atten <= 1 {
                0
            } else {
                atten.max(1)
            };
            if level > cost {
                let next = level - cost;
                if next > window.target.col.get_sky(ux, uy, uz) {
                    window.target.col.set_sky(ux, uy, uz, next);
                    sky_q.push_back((ux, uy, uz, next));
                }
            }
        }
    }
}
