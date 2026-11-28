//! O(1) separable sliding-window 4-byte ARGB box blur over 2D integer layers.

#![allow(dead_code)]

use super::pipeline::{GridLayer2D, SharedGridLayer};

pub struct SeparableBoxBlur {
    parent: SharedGridLayer,
    range: usize,
}

impl SeparableBoxBlur {
    pub fn new(parent: SharedGridLayer, range: usize) -> Self {
        assert!(range % 2 == 1, "Box blur filter range must be odd");
        Self { parent, range }
    }

    pub fn box_blur_horizontal(map: &mut [i32], range: usize, width: usize, height: usize) {
        let half = (range / 2) as isize;
        let w = width as isize;
        let mut new_row = vec![0u32; width];

        for y in 0..height {
            let row_off = y * width;
            let mut hits = 0i32;
            let (mut a, mut r, mut g, mut b) = (0i32, 0i32, 0i32, 0i32);

            for x in -half..w {
                let old_x = x - half - 1;
                if old_x >= 0 {
                    let col = map[row_off + old_x as usize] as u32;
                    if col != 0 {
                        a -= ((col >> 24) & 0xFF) as i32;
                        r -= ((col >> 16) & 0xFF) as i32;
                        g -= ((col >> 8) & 0xFF) as i32;
                        b -= (col & 0xFF) as i32;
                    }
                    hits -= 1;
                }
                let new_x = x + half;
                if new_x < w {
                    let col = map[row_off + new_x as usize] as u32;
                    if col != 0 {
                        a += ((col >> 24) & 0xFF) as i32;
                        r += ((col >> 16) & 0xFF) as i32;
                        g += ((col >> 8) & 0xFF) as i32;
                        b += (col & 0xFF) as i32;
                    }
                    hits += 1;
                }
                if x >= 0 {
                    let h = hits.max(1);
                    let color = (((a / h) as u32 & 0xFF) << 24)
                        | (((r / h) as u32 & 0xFF) << 16)
                        | (((g / h) as u32 & 0xFF) << 8)
                        | ((b / h) as u32 & 0xFF);
                    new_row[x as usize] = color;
                }
            }
            for x in 0..width {
                map[row_off + x] = new_row[x] as i32;
            }
        }
    }

    pub fn box_blur_vertical(map: &mut [i32], range: usize, width: usize, height: usize) {
        let half = (range / 2) as isize;
        let h_i = height as isize;
        let mut new_col = vec![0u32; height];

        for x in 0..width {
            let mut hits = 0i32;
            let (mut a, mut r, mut g, mut b) = (0i32, 0i32, 0i32, 0i32);

            for y in -half..h_i {
                let old_y = y - half - 1;
                if old_y >= 0 {
                    let col = map[old_y as usize * width + x] as u32;
                    if col != 0 {
                        a -= ((col >> 24) & 0xFF) as i32;
                        r -= ((col >> 16) & 0xFF) as i32;
                        g -= ((col >> 8) & 0xFF) as i32;
                        b -= (col & 0xFF) as i32;
                    }
                    hits -= 1;
                }
                let new_y = y + half;
                if new_y < h_i {
                    let col = map[new_y as usize * width + x] as u32;
                    if col != 0 {
                        a += ((col >> 24) & 0xFF) as i32;
                        r += ((col >> 16) & 0xFF) as i32;
                        g += ((col >> 8) & 0xFF) as i32;
                        b += (col & 0xFF) as i32;
                    }
                    hits += 1;
                }
                if y >= 0 {
                    let denom = hits.max(1);
                    let color = (((a / denom) as u32 & 0xFF) << 24)
                        | (((r / denom) as u32 & 0xFF) << 16)
                        | (((g / denom) as u32 & 0xFF) << 8)
                        | ((b / denom) as u32 & 0xFF);
                    new_col[y as usize] = color;
                }
            }
            for y in 0..height {
                map[y * width + x] = new_col[y] as i32;
            }
        }
    }
}

impl GridLayer2D for SeparableBoxBlur {
    fn gen_layer(&self, x_coord: i32, z_coord: i32, size_x: usize, size_z: usize) -> Vec<i32> {
        let mut map = self.parent.gen_layer(x_coord, z_coord, size_x, size_z);
        Self::box_blur_horizontal(&mut map, self.range, size_x, size_z);
        Self::box_blur_vertical(&mut map, self.range, size_x, size_z);
        map
    }
}
