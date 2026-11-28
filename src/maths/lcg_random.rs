/// Position-seeded 64-bit MMIX linear congruential PRNG
/// for deterministic worldgen, geological strata, caverns, and branching trees.
#[derive(Clone, Debug)]
pub struct LcgRandom {
    pub world_seed: i64,
    pub map_gen_seed: i64,
    pub current_seed: i64,
}

#[inline]
fn lcg_mix(x: i64) -> i64 {
    x.wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407)
}

impl LcgRandom {
    pub fn new(world_seed: i64) -> Self {
        let mut rng = Self {
            world_seed: 0,
            map_gen_seed: 0,
            current_seed: 0,
        };
        rng.set_world_seed(world_seed);
        rng
    }

    pub fn set_world_seed(&mut self, world_seed: i64) {
        self.world_seed = world_seed;
        self.current_seed = lcg_mix(self.map_gen_seed);
        let step = lcg_mix(world_seed);
        let mut seed = world_seed;
        seed = seed.wrapping_mul(step).wrapping_add(1);
        seed = seed.wrapping_mul(step).wrapping_add(2);
        seed = seed.wrapping_mul(step).wrapping_add(3);
        self.map_gen_seed = seed;
    }

    pub fn init_position_seed_2d(&mut self, x_pos: i32, z_pos: i32) {
        let mut seed = self.map_gen_seed;
        seed = seed.wrapping_mul(lcg_mix(seed)).wrapping_add(x_pos as i64);
        seed = seed.wrapping_mul(lcg_mix(seed)).wrapping_add(z_pos as i64);
        seed = seed.wrapping_mul(lcg_mix(seed)).wrapping_add(x_pos as i64);
        seed = seed.wrapping_mul(lcg_mix(seed)).wrapping_add(z_pos as i64);
        self.current_seed = seed;
    }

    pub fn init_position_seed_3d(&mut self, x_pos: i32, y_pos: i32, z_pos: i32) {
        let mut seed = self.map_gen_seed;
        seed = seed.wrapping_mul(lcg_mix(seed)).wrapping_add(x_pos as i64);
        seed = seed.wrapping_mul(lcg_mix(seed)).wrapping_add(y_pos as i64);
        seed = seed.wrapping_mul(lcg_mix(seed)).wrapping_add(z_pos as i64);
        seed = seed.wrapping_mul(lcg_mix(seed)).wrapping_add(x_pos as i64);
        seed = seed.wrapping_mul(lcg_mix(seed)).wrapping_add(y_pos as i64);
        seed = seed.wrapping_mul(lcg_mix(seed)).wrapping_add(z_pos as i64);
        self.current_seed = seed;
    }

    #[inline]
    fn advance(&mut self) -> i64 {
        let seed = self.current_seed;
        self.current_seed = seed
            .wrapping_mul(lcg_mix(seed))
            .wrapping_add(self.map_gen_seed);
        seed
    }

    /// Returns a pseudo-random integer in `0..max`.
    #[inline]
    pub fn next_int_bounded(&mut self, max: i32) -> i32 {
        if max <= 0 {
            self.advance();
            return 0;
        }
        let seed = self.advance();
        let mut r = ((seed >> 24) % (max as i64)) as i32;
        if r < 0 {
            r += max;
        }
        r
    }

    /// Returns a pseudo-random integer in `0..=i32::MAX`.
    #[inline]
    pub fn next_int(&mut self) -> i32 {
        let seed = self.advance();
        ((seed >> 24) as i32) & 0x7FFF_FFFF
    }

    /// Returns a pseudo-random float in `0.0..=1.0`.
    #[inline]
    pub fn next_float(&mut self) -> f32 {
        let num = self.next_int();
        (num as f32) / 2_147_483_647.0f32
    }

    /// Returns a pseudo-random float in `-1.0..=1.0` with triangular distribution around 0.
    #[inline]
    pub fn next_float_minus_to_plus_one(&mut self) -> f32 {
        let r = self.next_int();
        ((r % 46341) - (r / 46341)) as f32 / 46340.0
    }

    /// Returns a pseudo-random double in `0.0..=1.0`.
    #[inline]
    pub fn next_double(&mut self) -> f64 {
        let seed = self.advance();
        let num = (seed >> 24) as u32;
        (num as f64) / 4_294_967_295.0
    }
}
