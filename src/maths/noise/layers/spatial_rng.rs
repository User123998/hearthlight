//! Position-seeded 64-bit spatial linear congruential PRNG for 2D grid layers.

#![allow(dead_code)]

const LCG_MULT: i64 = 6364136223846793005;
const LCG_ADD: i64 = 1442695040888963407;

#[derive(Clone, Copy, Debug)]
pub struct SpatialHashRng {
    pub world_seed: i64,
    pub map_gen_seed: i64,
    pub current_seed: i64,
}

impl SpatialHashRng {
    pub fn new(world_seed: i64) -> Self {
        let current_seed = 0i64.wrapping_mul(LCG_MULT).wrapping_add(LCG_ADD);
        let step = world_seed.wrapping_mul(LCG_MULT).wrapping_add(LCG_ADD);
        let mut map_gen_seed = world_seed;
        map_gen_seed = map_gen_seed.wrapping_mul(step).wrapping_add(1);
        map_gen_seed = map_gen_seed.wrapping_mul(step).wrapping_add(2);
        map_gen_seed = map_gen_seed.wrapping_mul(step).wrapping_add(3);
        Self {
            world_seed,
            map_gen_seed,
            current_seed,
        }
    }

    #[inline]
    pub fn init_position_seed(&mut self, x_pos: i32, z_pos: i32) {
        let mut s = self.map_gen_seed;
        let advance = |v: i64| v.wrapping_mul(v.wrapping_mul(LCG_MULT).wrapping_add(LCG_ADD));
        s = advance(s).wrapping_add(x_pos as i64);
        s = advance(s).wrapping_add(z_pos as i64);
        s = advance(s).wrapping_add(x_pos as i64);
        s = advance(s).wrapping_add(z_pos as i64);
        self.current_seed = s;
    }

    #[inline]
    pub fn next_int(&mut self, max: i32) -> i32 {
        let m = max.max(1) as i64;
        let mut r = ((self.current_seed >> 24) % m) as i32;
        if r < 0 {
            r += max.max(1);
        }
        self.current_seed = self
            .current_seed
            .wrapping_mul(self.current_seed.wrapping_mul(LCG_MULT).wrapping_add(LCG_ADD))
            .wrapping_add(self.map_gen_seed);
        r
    }

    #[inline]
    pub fn next_int_fast(&mut self, mask: i32) -> i32 {
        let res = (self.current_seed as i32) & mask;
        self.current_seed = self.current_seed.wrapping_mul(LCG_MULT).wrapping_add(LCG_ADD);
        res
    }

    /// Crops `margin` cells from all four borders of a `size_x x size_z` buffer.
    pub fn cut_margins(in_ints: &[i32], size_x: usize, size_z: usize, margin: usize) -> Vec<i32> {
        let out_w = size_x.saturating_sub(2 * margin);
        let out_h = size_z.saturating_sub(2 * margin);
        let mut out = Vec::with_capacity(out_w * out_h);
        for z in margin..size_z.saturating_sub(margin) {
            let row = z * size_x;
            out.extend_from_slice(&in_ints[row + margin..row + size_x - margin]);
        }
        out
    }

    /// Crops `margin` cells from the right and bottom borders.
    pub fn cut_right_and_bottom(
        in_ints: &[i32],
        size_x: usize,
        size_z: usize,
        margin: usize,
    ) -> Vec<i32> {
        let out_w = size_x.saturating_sub(margin);
        let out_h = size_z.saturating_sub(margin);
        let mut out = Vec::with_capacity(out_w * out_h);
        for z in 0..out_h {
            let row = z * size_x;
            out.extend_from_slice(&in_ints[row..row + out_w]);
        }
        out
    }
}
