//! Box-blurred sparse index-weight field with bilinear spatial weight accumulation.

#![allow(dead_code)]

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeightedIndex {
    pub index: i32,
    pub weight: f32,
}

#[derive(Clone, Debug)]
pub struct WeightedIndexField2D {
    pub size_x: usize,
    pub top_left_padding: i32,
    pub bot_right_padding: i32,
    groups: Vec<Vec<WeightedIndex>>,
}

impl WeightedIndexField2D {
    pub fn from_discrete(values: &[i32], size_x: usize) -> Self {
        let groups = values
            .iter()
            .map(|&v| {
                vec![WeightedIndex {
                    index: v,
                    weight: 1.0,
                }]
            })
            .collect();
        Self {
            size_x,
            top_left_padding: 0,
            bot_right_padding: 0,
            groups,
        }
    }

    pub fn new(
        raw_scalar_values: &[i32],
        size_x: usize,
        box_blur_radius: i32,
        top_left_padding: i32,
        bot_right_padding: i32,
    ) -> Self {
        let mut groups = vec![Vec::new(); raw_scalar_values.len()];
        let mut accum: HashMap<i32, f32> = HashMap::with_capacity(16);
        let sx_i = size_x as i32;

        for x in 0..sx_i {
            for z in 0..sx_i {
                let min_x = (x - box_blur_radius).max(0);
                let min_z = (z - box_blur_radius).max(0);
                let max_x = (x + box_blur_radius).min(sx_i - 1);
                let max_z = (z + box_blur_radius).min(sx_i - 1);
                accum.clear();
                let area = ((max_x - min_x + 1) * (max_z - min_z + 1)) as f32;
                let weight_frac = 1.0 / area;

                for bx in min_x..=max_x {
                    for bz in min_z..=max_z {
                        let idx_val = raw_scalar_values[bz as usize * size_x + bx as usize];
                        *accum.entry(idx_val).or_insert(0.0) += weight_frac;
                    }
                }

                let mut vec: Vec<WeightedIndex> = accum
                    .iter()
                    .map(|(&index, &weight)| WeightedIndex { index, weight })
                    .collect();
                vec.sort_unstable_by_key(|w| w.index);
                groups[z as usize * size_x + x as usize] = vec;
            }
        }

        Self {
            size_x,
            top_left_padding,
            bot_right_padding,
            groups,
        }
    }

    pub fn weights_at(&self, x: f32, z: f32, output: &mut [f32]) {
        output.fill(0.0);
        if self.size_x == 0 {
            return;
        }
        let max_idx = (self.size_x - 1) as i32;
        let xl_raw = (x - 0.5).floor() as i32;
        let zl_raw = (z - 0.5).floor() as i32;
        let xl = (xl_raw + self.top_left_padding).clamp(0, max_idx) as usize;
        let xr = (xl_raw + 1 + self.top_left_padding).clamp(0, max_idx) as usize;
        let zl = (zl_raw + self.top_left_padding).clamp(0, max_idx) as usize;
        let zr = (zl_raw + 1 + self.top_left_padding).clamp(0, max_idx) as usize;

        let fx = (x - (xl_raw as f32 + 0.5)).clamp(0.0, 1.0);
        let fz = (z - (zl_raw as f32 + 0.5)).clamp(0.0, 1.0);

        Self::half_bilerp(
            &self.groups[zl * self.size_x + xl],
            &self.groups[zl * self.size_x + xr],
            fx,
            output,
            1.0 - fz,
        );
        Self::half_bilerp(
            &self.groups[zr * self.size_x + xl],
            &self.groups[zr * self.size_x + xr],
            fx,
            output,
            fz,
        );
    }

    #[inline]
    fn half_bilerp(
        left: &[WeightedIndex],
        right: &[WeightedIndex],
        lerp: f32,
        output: &mut [f32],
        overall_weight: f32,
    ) {
        let wl = (1.0 - lerp) * overall_weight;
        let wr = lerp * overall_weight;
        for w in left {
            if let Some(slot) = output.get_mut(w.index as usize) {
                *slot += w.weight * wl;
            }
        }
        for w in right {
            if let Some(slot) = output.get_mut(w.index as usize) {
                *slot += w.weight * wr;
            }
        }
    }
}
