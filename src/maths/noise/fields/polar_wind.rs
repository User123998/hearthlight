//! Seeded spatial polar vector field (angle and magnitude) with bilinear/smoothstep interpolation.

#![allow(dead_code)]

use super::super::layers::SpatialHashRng;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PolarVector {
    pub angle: f32,
    pub length: f32,
}

impl PolarVector {
    #[inline]
    pub const fn new(angle: f32, length: f32) -> Self {
        Self { angle, length }
    }
}

pub struct PolarWindField {
    rng: SpatialHashRng,
    min_strength: i32,
    max_strength: i32,
}

impl PolarWindField {
    pub fn new(seed: i64) -> Self {
        Self {
            rng: SpatialHashRng::new(seed),
            min_strength: 1,
            max_strength: 20,
        }
    }

    pub fn wind_at(&mut self, xpos: f64, zpos: f64) -> PolarVector {
        let x_int = xpos as i32;
        let z_int = zpos as i32;
        let span = self.max_strength - self.min_strength;

        let mut sample_corner = |gx: i32, gz: i32| -> PolarVector {
            self.rng.init_position_seed(gx, gz);
            let deg = self.rng.next_int(360) as f32;
            let mag = (self.rng.next_int(span) + self.min_strength) as f32;
            PolarVector::new(deg / 180.0 * std::f32::consts::PI, mag)
        };

        let left_top = sample_corner(x_int, z_int);
        let right_top = sample_corner(x_int - 1, z_int);
        let left_bottom = sample_corner(x_int, z_int - 1);
        let right_bottom = sample_corner(x_int - 1, z_int - 1);

        Self::bi_lerp(
            (xpos - x_int as f64) as f32,
            (zpos - z_int as f64) as f32,
            left_top,
            right_top,
            left_bottom,
            right_bottom,
        )
    }

    #[inline]
    fn bi_lerp(
        lx: f32,
        ly: f32,
        left_top: PolarVector,
        right_top: PolarVector,
        left_bottom: PolarVector,
        right_bottom: PolarVector,
    ) -> PolarVector {
        let top = PolarVector::new(
            lx * left_top.angle + (1.0 - lx) * right_top.angle,
            lx * left_top.length + (1.0 - lx) * right_top.length,
        );
        let bot = PolarVector::new(
            lx * left_bottom.angle + (1.0 - lx) * right_bottom.angle,
            lx * left_bottom.length + (1.0 - lx) * right_bottom.length,
        );
        PolarVector::new(
            ly * top.angle + (1.0 - ly) * bot.angle,
            ly * top.length + (1.0 - ly) * bot.length,
        )
    }

    #[inline]
    pub fn smooth_lerp(
        lx: f32,
        ly: f32,
        w1: PolarVector,
        w2: PolarVector,
        w3: PolarVector,
        w4: PolarVector,
    ) -> PolarVector {
        let s = |x: f32| x * x * (3.0 - 2.0 * x);
        let sx = s(lx);
        let sy = s(ly);
        let isx = s(1.0 - lx);
        let isy = s(1.0 - ly);
        let r1 = PolarVector::new(
            sx * w1.angle + isx * w2.angle,
            sx * w1.length + isx * w2.length,
        );
        let r2 = PolarVector::new(
            sx * w3.angle + isx * w4.angle,
            sx * w3.length + isx * w4.length,
        );
        PolarVector::new(
            sy * r1.angle + isy * r2.angle,
            sy * r1.length + isy * r2.length,
        )
    }
}
