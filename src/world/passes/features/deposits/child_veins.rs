//! Scattered 3D child mineral crystal/vein point clouds anchored to host deposits.

#![allow(dead_code)]

use crate::maths::LcgRandom;
use crate::world::chunk::{ChunkWindow, CHUNK_H, WATER_LEVEL};
use crate::world::config::deposits::ChildDepositRule;

pub fn place_child_cloud(
    window: &mut ChunkWindow<'_>,
    rule: &ChildDepositRule,
    center_wx: i32,
    center_wy: i32,
    center_wz: i32,
    rand: &mut LcgRandom,
) {
    let mut tries_dist = rule.random_tries;
    let mut rad_dist = rule.radius;
    let tries = tries_dist.next_float(1.0, rand).round().max(1.0) as i32;
    let rad = rad_dist.next_float(1.0, rand).max(1.5);
    for _ in 0..tries {
        let ox = ((rand.next_float() * 2.0 - 1.0) * rad).round() as i32;
        let oy = ((rand.next_float() * 2.0 - 1.0) * (rad * 0.65)).round() as i32;
        let oz = ((rand.next_float() * 2.0 - 1.0) * rad).round() as i32;
        let wx = center_wx + ox;
        let wy = center_wy + oy;
        let wz = center_wz + oz;
        if !(2..CHUNK_H as i32 - 3).contains(&wy) {
            continue;
        }
        let existing = window.get_block(wx, wy, wz);
        if existing.is_rock() {
            window.set_block(wx, wy, wz, rule.block);
        }
    }
    let _ = WATER_LEVEL;
}
