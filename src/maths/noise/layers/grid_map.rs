//! Padded 2D integer grid container with scalar and packed-channel bilinear interpolation.

#![allow(dead_code)]

use crate::maths::{bi_lerp_f32, bi_lerp_rgb_color};

#[derive(Clone, Debug)]
pub struct PaddedGrid2D {
    pub data: Vec<i32>,
    pub size: i32,
    pub top_left_padding: i32,
    pub bottom_right_padding: i32,
}

impl PaddedGrid2D {
    pub fn new_empty() -> Self {
        Self {
            data: Vec::new(),
            size: 0,
            top_left_padding: 0,
            bottom_right_padding: 0,
        }
    }

    pub fn from_padded(data: Vec<i32>, inner_size: i32, pad: i32) -> Self {
        Self {
            data,
            size: inner_size + 2 * pad,
            top_left_padding: pad,
            bottom_right_padding: pad,
        }
    }

    pub fn from_bottom_right_padded(data: Vec<i32>, inner_size: i32, br_pad: i32) -> Self {
        Self {
            data,
            size: inner_size + br_pad,
            top_left_padding: 0,
            bottom_right_padding: br_pad,
        }
    }

    #[inline]
    pub fn inner_size(&self) -> i32 {
        self.size - self.top_left_padding - self.bottom_right_padding
    }

    #[inline]
    pub fn get_int(&self, x: i32, z: i32) -> i32 {
        let cx = x.clamp(0, self.size - 1) as usize;
        let cz = z.clamp(0, self.size - 1) as usize;
        self.data[cz * self.size as usize + cx]
    }

    #[inline]
    pub fn set_int(&mut self, x: i32, z: i32, val: i32) {
        if x >= 0 && x < self.size && z >= 0 && z < self.size {
            self.data[z as usize * self.size as usize + x as usize] = val;
        }
    }

    #[inline]
    pub fn get_unpadded_int(&self, x: i32, z: i32) -> i32 {
        self.get_int(x + self.top_left_padding, z + self.top_left_padding)
    }

    #[inline]
    pub fn get_unpadded_color_lerped(&self, x: f32, z: f32) -> i32 {
        let xi = x.floor() as i32;
        let zi = z.floor() as i32;
        let fx = x - xi as f32;
        let fz = z - zi as f32;
        let tl = self.get_unpadded_int(xi, zi);
        let tr = self.get_unpadded_int(xi + 1, zi);
        let bl = self.get_unpadded_int(xi, zi + 1);
        let br = self.get_unpadded_int(xi + 1, zi + 1);
        bi_lerp_rgb_color(fx, fz, tl, tr, bl, br)
    }

    #[inline]
    pub fn get_int_lerped_correctly(&self, x: f32, z: f32) -> f32 {
        let xi = (x - 0.5).floor() as i32;
        let zi = (z - 0.5).floor() as i32;
        let fx = x - (xi as f32 + 0.5);
        let fz = z - (zi as f32 + 0.5);
        let tl = self.get_int(xi + self.top_left_padding, zi + self.top_left_padding) as f32;
        let tr = self.get_int(xi + 1 + self.top_left_padding, zi + self.top_left_padding) as f32;
        let bl = self.get_int(xi + self.top_left_padding, zi + 1 + self.top_left_padding) as f32;
        let br = self.get_int(xi + 1 + self.top_left_padding, zi + 1 + self.top_left_padding) as f32;
        bi_lerp_f32(tl, tr, bl, br, fx, fz)
    }

    #[inline]
    pub fn get_unpadded_int_lerped(&self, x: f32, z: f32) -> f32 {
        let xi = x.floor() as i32;
        let zi = z.floor() as i32;
        let fx = x - xi as f32;
        let fz = z - zi as f32;
        let tl = self.get_unpadded_int(xi, zi) as f32;
        let tr = self.get_unpadded_int(xi + 1, zi) as f32;
        let bl = self.get_unpadded_int(xi, zi + 1) as f32;
        let br = self.get_unpadded_int(xi + 1, zi + 1) as f32;
        bi_lerp_f32(tl, tr, bl, br, fx, fz)
    }
}
