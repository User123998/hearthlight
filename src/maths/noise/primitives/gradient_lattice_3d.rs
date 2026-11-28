//! Hash-based 3D OpenSimplex gradient lattice without permutation tables.
//! Supports both XZ-isotropic (vertical terrain sampling) and fallback orientations.

#![allow(dead_code)]

use std::sync::OnceLock;

pub const OLD_TO_NEW_FREQUENCY: f64 = 0.6123724356957945;
pub const MAX_Y_SLOPE_IMPROVED_XZ: f64 = 5.0;

const PRIME_X: i64 = 5910200641878280303;
const PRIME_Y: i64 = 6452764530575939509;
const PRIME_Z: i64 = 6614699811220273867;
const HASH_MULTIPLIER: i64 = 6026932503003350773;
const SEED_FLIP_3D: i64 = -5968755714895566377;

const ROOT3_OVER_3: f64 = 0.577350269189626;
const FALLBACK_ROTATE3: f64 = 2.0 / 3.0;
const ROTATE3_ORTHOGONALIZER: f64 = -0.211324865405187;
const NORMALIZER_3D: f64 = 0.2781926117527186;

const MASK_X_BIT: i64 = 0x5205_402B_9270_C86F;
const MASK_Y_BIT: i64 = 0x598C_D327_0038_17B5;
const MASK_Z_BIT: i64 = 0x5BCC_226E_9FA0_BACB;
const ALT_X_STEP: i64 = -6626342789952991010;
const ALT_Y_STEP: i64 = -5541215012557672598;
const ALT_Z_STEP: i64 = -5217344451269003882;

static GRADIENTS_3D: OnceLock<[f32; 1024]> = OnceLock::new();

fn gradients_3d() -> &'static [f32; 1024] {
    GRADIENTS_3D.get_or_init(|| {
        const RAW: [f32; 192] = [
            2.2247448, 2.2247448, -1.0, 0.0, 2.2247448, 2.2247448, 1.0, 0.0, 3.0862665, 1.1721513,
            0.0, 0.0, 1.1721513, 3.0862665, 0.0, 0.0, -2.2247448, 2.2247448, -1.0, 0.0,
            -2.2247448, 2.2247448, 1.0, 0.0, -1.1721513, 3.0862665, 0.0, 0.0, -3.0862665, 1.1721513,
            0.0, 0.0, -1.0, -2.2247448, -2.2247448, 0.0, 1.0, -2.2247448, -2.2247448, 0.0,
            0.0, -3.0862665, -1.1721513, 0.0, 0.0, -1.1721513, -3.0862665, 0.0, -1.0, -2.2247448,
            2.2247448, 0.0, 1.0, -2.2247448, 2.2247448, 0.0, 0.0, -1.1721513, 3.0862665, 0.0,
            0.0, -3.0862665, 1.1721513, 0.0, -2.2247448, -2.2247448, -1.0, 0.0, -2.2247448, -2.2247448,
            1.0, 0.0, -3.0862665, -1.1721513, 0.0, 0.0, -1.1721513, -3.0862665, 0.0, 0.0,
            -2.2247448, -1.0, -2.2247448, 0.0, -2.2247448, 1.0, -2.2247448, 0.0, -1.1721513, 0.0,
            -3.0862665, 0.0, -3.0862665, 0.0, -1.1721513, 0.0, -2.2247448, -1.0, 2.2247448, 0.0,
            -2.2247448, 1.0, 2.2247448, 0.0, -3.0862665, 0.0, 1.1721513, 0.0, -1.1721513, 0.0,
            3.0862665, 0.0, -1.0, 2.2247448, -2.2247448, 0.0, 1.0, 2.2247448, -2.2247448, 0.0,
            0.0, 1.1721513, -3.0862665, 0.0, 0.0, 3.0862665, -1.1721513, 0.0, -1.0, 2.2247448,
            2.2247448, 0.0, 1.0, 2.2247448, 2.2247448, 0.0, 0.0, 3.0862665, 1.1721513, 0.0,
            0.0, 1.1721513, 3.0862665, 0.0, 2.2247448, -2.2247448, -1.0, 0.0, 2.2247448, -2.2247448,
            1.0, 0.0, 1.1721513, -3.0862665, 0.0, 0.0, 3.0862665, -1.1721513, 0.0, 0.0,
            2.2247448, -1.0, -2.2247448, 0.0, 2.2247448, 1.0, -2.2247448, 0.0, 3.0862665, 0.0,
            -1.1721513, 0.0, 1.1721513, 0.0, -3.0862665, 0.0, 2.2247448, -1.0, 2.2247448, 0.0,
            2.2247448, 1.0, 2.2247448, 0.0, 1.1721513, 0.0, 3.0862665, 0.0, 3.0862665, 0.0,
            1.1721513, 0.0,
        ];
        let mut table = [0.0f32; 1024];
        for (i, dst) in table.iter_mut().enumerate() {
            *dst = (RAW[i % RAW.len()] as f64 / NORMALIZER_3D) as f32;
        }
        table
    })
}

/// Stateless 3D gradient noise evaluator using prime coordinate hashing.
pub struct GradientLattice3d;

impl GradientLattice3d {
    /// Evaluates 3D lattice noise with rotational orientation tuned for isotropic XZ terrain slicing.
    #[inline]
    pub fn evaluate_improved_xz(seed: i64, x: f64, y: f64, z: f64) -> f32 {
        let sum_xz = x + z;
        let s2 = sum_xz * ROTATE3_ORTHOGONALIZER;
        let yy = y * ROOT3_OVER_3;
        let xr = x + s2 + yy;
        let zr = z + s2 + yy;
        let yr = sum_xz * -ROOT3_OVER_3 + yy;
        Self::noise3_unrotated_base(seed, xr, yr, zr)
    }

    /// Evaluates 3D lattice noise with standard symmetric cubic-diagonal orientation.
    #[inline]
    pub fn evaluate_fallback(seed: i64, x: f64, y: f64, z: f64) -> f32 {
        let r = FALLBACK_ROTATE3 * (x + y + z);
        Self::noise3_unrotated_base(seed, x - r, y - r, z - r)
    }

    #[inline]
    fn hash_primes(seed: i64, xsvp: i64, ysvp: i64, zsvp: i64) -> i64 {
        seed ^ xsvp ^ ysvp ^ zsvp
    }

    #[inline]
    fn grad(grads: &[f32; 1024], mut hash: i64, dx: f32, dy: f32, dz: f32) -> f32 {
        hash = hash.wrapping_mul(HASH_MULTIPLIER);
        hash ^= hash >> 58;
        let gi = (hash as i32 & 0x3FC) as usize;
        grads[gi] * dx + grads[gi | 1] * dy + grads[gi | 2] * dz
    }

    #[inline]
    fn noise3_unrotated_base(seed: i64, xr: f64, yr: f64, zr: f64) -> f32 {
        let grads = gradients_3d();

        let xrb = xr.floor() as i64;
        let yrb = yr.floor() as i64;
        let zrb = zr.floor() as i64;

        let xi = (xr - xrb as f64) as f32;
        let yi = (yr - yrb as f64) as f32;
        let zi = (zr - zrb as f64) as f32;

        let xrbp = xrb.wrapping_mul(PRIME_X);
        let yrbp = yrb.wrapping_mul(PRIME_Y);
        let zrbp = zrb.wrapping_mul(PRIME_Z);

        let seed2 = seed ^ SEED_FLIP_3D;

        let x_n_mask = (-0.5f32 - xi) as i32;
        let y_n_mask = (-0.5f32 - yi) as i32;
        let z_n_mask = (-0.5f32 - zi) as i32;

        let x_mask64 = x_n_mask as i64;
        let y_mask64 = y_n_mask as i64;
        let z_mask64 = z_n_mask as i64;

        let x0 = xi + x_n_mask as f32;
        let y0 = yi + y_n_mask as f32;
        let z0 = zi + z_n_mask as f32;
        let a0 = 0.75f32 - x0 * x0 - y0 * y0 - z0 * z0;
        let hash0 = Self::hash_primes(
            seed,
            xrbp.wrapping_add(x_mask64 & MASK_X_BIT),
            yrbp.wrapping_add(y_mask64 & MASK_Y_BIT),
            zrbp.wrapping_add(z_mask64 & MASK_Z_BIT),
        );
        let mut value = (a0 * a0) * (a0 * a0) * Self::grad(grads, hash0, x0, y0, z0);

        let x1 = xi - 0.5f32;
        let y1 = yi - 0.5f32;
        let z1 = zi - 0.5f32;
        let a1 = 0.75f32 - x1 * x1 - y1 * y1 - z1 * z1;
        let hash1 = Self::hash_primes(
            seed2,
            xrbp.wrapping_add(PRIME_X),
            yrbp.wrapping_add(PRIME_Y),
            zrbp.wrapping_add(PRIME_Z),
        );
        value += (a1 * a1) * (a1 * a1) * Self::grad(grads, hash1, x1, y1, z1);

        let x_a_flip0 = ((x_n_mask | 1) << 1) as f32 * x1;
        let y_a_flip0 = ((y_n_mask | 1) << 1) as f32 * y1;
        let z_a_flip0 = ((z_n_mask | 1) << 1) as f32 * z1;
        let x_a_flip1 = (-2 - (x_n_mask << 2)) as f32 * x1 - 1.0f32;
        let y_a_flip1 = (-2 - (y_n_mask << 2)) as f32 * y1 - 1.0f32;
        let z_a_flip1 = (-2 - (z_n_mask << 2)) as f32 * z1 - 1.0f32;

        let mut skip5 = false;
        let a2 = x_a_flip0 + a0;
        if a2 > 0.0 {
            let h = Self::hash_primes(
                seed,
                xrbp.wrapping_add((!x_mask64) & MASK_X_BIT),
                yrbp.wrapping_add(y_mask64 & MASK_Y_BIT),
                zrbp.wrapping_add(z_mask64 & MASK_Z_BIT),
            );
            value += (a2 * a2) * (a2 * a2) * Self::grad(grads, h, x0 - (x_n_mask | 1) as f32, y0, z0);
        } else {
            let a3 = y_a_flip0 + z_a_flip0 + a0;
            if a3 > 0.0 {
                let h = Self::hash_primes(
                    seed,
                    xrbp.wrapping_add(x_mask64 & MASK_X_BIT),
                    yrbp.wrapping_add((!y_mask64) & MASK_Y_BIT),
                    zrbp.wrapping_add((!z_mask64) & MASK_Z_BIT),
                );
                value += (a3 * a3)
                    * (a3 * a3)
                    * Self::grad(grads, h, x0, y0 - (y_n_mask | 1) as f32, z0 - (z_n_mask | 1) as f32);
            }
            let a4 = x_a_flip1 + a1;
            if a4 > 0.0 {
                let h = Self::hash_primes(
                    seed2,
                    xrbp.wrapping_add(x_mask64 & ALT_X_STEP),
                    yrbp.wrapping_add(PRIME_Y),
                    zrbp.wrapping_add(PRIME_Z),
                );
                value += (a4 * a4) * (a4 * a4) * Self::grad(grads, h, (x_n_mask | 1) as f32 + x1, y1, z1);
                skip5 = true;
            }
        }

        let mut skip9 = false;
        let a6 = y_a_flip0 + a0;
        if a6 > 0.0 {
            let h = Self::hash_primes(
                seed,
                xrbp.wrapping_add(x_mask64 & MASK_X_BIT),
                yrbp.wrapping_add((!y_mask64) & MASK_Y_BIT),
                zrbp.wrapping_add(z_mask64 & MASK_Z_BIT),
            );
            value += (a6 * a6) * (a6 * a6) * Self::grad(grads, h, x0, y0 - (y_n_mask | 1) as f32, z0);
        } else {
            let a7 = x_a_flip0 + z_a_flip0 + a0;
            if a7 > 0.0 {
                let h = Self::hash_primes(
                    seed,
                    xrbp.wrapping_add((!x_mask64) & MASK_X_BIT),
                    yrbp.wrapping_add(y_mask64 & MASK_Y_BIT),
                    zrbp.wrapping_add((!z_mask64) & MASK_Z_BIT),
                );
                value += (a7 * a7)
                    * (a7 * a7)
                    * Self::grad(grads, h, x0 - (x_n_mask | 1) as f32, y0, z0 - (z_n_mask | 1) as f32);
            }
            let a8 = y_a_flip1 + a1;
            if a8 > 0.0 {
                let h = Self::hash_primes(
                    seed2,
                    xrbp.wrapping_add(PRIME_X),
                    yrbp.wrapping_add(y_mask64 & ALT_Y_STEP),
                    zrbp.wrapping_add(PRIME_Z),
                );
                value += (a8 * a8) * (a8 * a8) * Self::grad(grads, h, x1, (y_n_mask | 1) as f32 + y1, z1);
                skip9 = true;
            }
        }

        let mut skip_d = false;
        let a_a = z_a_flip0 + a0;
        if a_a > 0.0 {
            let h = Self::hash_primes(
                seed,
                xrbp.wrapping_add(x_mask64 & MASK_X_BIT),
                yrbp.wrapping_add(y_mask64 & MASK_Y_BIT),
                zrbp.wrapping_add((!z_mask64) & MASK_Z_BIT),
            );
            value += (a_a * a_a) * (a_a * a_a) * Self::grad(grads, h, x0, y0, z0 - (z_n_mask | 1) as f32);
        } else {
            let a_b = x_a_flip0 + y_a_flip0 + a0;
            if a_b > 0.0 {
                let h = Self::hash_primes(
                    seed,
                    xrbp.wrapping_add((!x_mask64) & MASK_X_BIT),
                    yrbp.wrapping_add((!y_mask64) & MASK_Y_BIT),
                    zrbp.wrapping_add(z_mask64 & MASK_Z_BIT),
                );
                value += (a_b * a_b)
                    * (a_b * a_b)
                    * Self::grad(grads, h, x0 - (x_n_mask | 1) as f32, y0 - (y_n_mask | 1) as f32, z0);
            }
            let a_c = z_a_flip1 + a1;
            if a_c > 0.0 {
                let h = Self::hash_primes(
                    seed2,
                    xrbp.wrapping_add(PRIME_X),
                    yrbp.wrapping_add(PRIME_Y),
                    zrbp.wrapping_add(z_mask64 & ALT_Z_STEP),
                );
                value += (a_c * a_c) * (a_c * a_c) * Self::grad(grads, h, x1, y1, (z_n_mask | 1) as f32 + z1);
                skip_d = true;
            }
        }

        if !skip5 {
            let a9 = y_a_flip1 + z_a_flip1 + a1;
            if a9 > 0.0 {
                let h = Self::hash_primes(
                    seed2,
                    xrbp.wrapping_add(PRIME_X),
                    yrbp.wrapping_add(y_mask64 & ALT_Y_STEP),
                    zrbp.wrapping_add(z_mask64 & ALT_Z_STEP),
                );
                value += (a9 * a9)
                    * (a9 * a9)
                    * Self::grad(grads, h, x1, (y_n_mask | 1) as f32 + y1, (z_n_mask | 1) as f32 + z1);
            }
        }
        if !skip9 {
            let a10 = x_a_flip1 + z_a_flip1 + a1;
            if a10 > 0.0 {
                let h = Self::hash_primes(
                    seed2,
                    xrbp.wrapping_add(x_mask64 & ALT_X_STEP),
                    yrbp.wrapping_add(PRIME_Y),
                    zrbp.wrapping_add(z_mask64 & ALT_Z_STEP),
                );
                value += (a10 * a10)
                    * (a10 * a10)
                    * Self::grad(grads, h, (x_n_mask | 1) as f32 + x1, y1, (z_n_mask | 1) as f32 + z1);
            }
        }
        if !skip_d {
            let a_d = x_a_flip1 + y_a_flip1 + a1;
            if a_d > 0.0 {
                let h = Self::hash_primes(
                    seed2,
                    xrbp.wrapping_add(x_mask64 & ALT_X_STEP),
                    yrbp.wrapping_add(y_mask64 & ALT_Y_STEP),
                    zrbp.wrapping_add(PRIME_Z),
                );
                value += (a_d * a_d)
                    * (a_d * a_d)
                    * Self::grad(grads, h, (x_n_mask | 1) as f32 + x1, (y_n_mask | 1) as f32 + y1, z1);
            }
        }

        value
    }
}
