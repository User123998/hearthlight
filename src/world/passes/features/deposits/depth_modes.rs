//! Disc deposit vertical placement strategies: FollowSurface, FollowSealevel,
//! FollowSurfaceBelow, and Anywhere.

#![allow(dead_code)]

use super::disc_base::DiscDepthStrategy;
use crate::maths::LcgRandom;
use crate::world::chunk::{CHUNK_H, WATER_LEVEL};
use crate::world::config::DepositSpec;

pub struct FollowSurfaceDisc {
    pub spec: DepositSpec,
}

impl DiscDepthStrategy for FollowSurfaceDisc {
    fn pick_center_y(&self, _wx: i32, _wz: i32, surface_y: i32, rand: &mut LcgRandom) -> i32 {
        let mut d_dist = self.spec.depth_or_y_rel;
        let rel = d_dist.next_float(1.0, rand).clamp(0.05, 0.95);
        (rel * surface_y as f32).round() as i32
    }

    fn column_y_and_thickness(
        &self,
        _spec: &DepositSpec,
        base_center_y: i32,
        base_thickness: i32,
        col_surface_y: i32,
        distance_to_edge: f64,
        y_distort: f32,
    ) -> (i32, i32) {
        let ratio = if col_surface_y > 0 {
            (base_center_y as f32 / col_surface_y.max(1) as f32).clamp(0.1, 0.95)
        } else {
            0.5
        };
        let target_y = ((base_center_y as f32 + col_surface_y as f32 * ratio) * 0.5 + y_distort).round() as i32;
        let thick = ((base_thickness as f64) * distance_to_edge.sqrt().clamp(0.35, 1.0)).ceil() as i32;
        (target_y, thick.max(1))
    }
}

pub struct FollowSealevelDisc {
    pub spec: DepositSpec,
}

impl DiscDepthStrategy for FollowSealevelDisc {
    fn pick_center_y(&self, _wx: i32, _wz: i32, _surface_y: i32, rand: &mut LcgRandom) -> i32 {
        let mut d_dist = self.spec.depth_or_y_rel;
        let rel = d_dist.next_float(1.0, rand).clamp(0.15, 1.25);
        (rel * WATER_LEVEL as f32).round() as i32
    }

    fn column_y_and_thickness(
        &self,
        _spec: &DepositSpec,
        base_center_y: i32,
        base_thickness: i32,
        _col_surface_y: i32,
        distance_to_edge: f64,
        y_distort: f32,
    ) -> (i32, i32) {
        let target_y = (base_center_y as f32 + y_distort * 0.5).round() as i32;
        let thick = ((base_thickness as f64) * distance_to_edge.clamp(0.25, 1.0)).ceil() as i32;
        (target_y, thick.max(1))
    }
}

pub struct FollowSurfaceBelowDisc {
    pub spec: DepositSpec,
}

impl DiscDepthStrategy for FollowSurfaceBelowDisc {
    fn pick_center_y(&self, _wx: i32, _wz: i32, surface_y: i32, rand: &mut LcgRandom) -> i32 {
        let mut d_dist = self.spec.depth_or_y_rel;
        let abs_depth = d_dist.next_float(1.0, rand).max(2.0);
        (surface_y - abs_depth.round() as i32).max(3)
    }

    fn column_y_and_thickness(
        &self,
        _spec: &DepositSpec,
        base_center_y: i32,
        base_thickness: i32,
        col_surface_y: i32,
        distance_to_edge: f64,
        y_distort: f32,
    ) -> (i32, i32) {
        let depth_below = (col_surface_y - base_center_y).clamp(2, 32);
        let y = col_surface_y - depth_below + (y_distort * 0.25).round() as i32;
        let thick = ((base_thickness as f64) * distance_to_edge.sqrt().clamp(0.4, 1.0)).ceil() as i32;
        (y, thick.max(1))
    }
}

pub struct AnywhereDisc {
    pub spec: DepositSpec,
}

impl DiscDepthStrategy for AnywhereDisc {
    fn pick_center_y(&self, _wx: i32, _wz: i32, _surface_y: i32, rand: &mut LcgRandom) -> i32 {
        let mut d_dist = self.spec.depth_or_y_rel;
        let rel = d_dist.next_float(1.0, rand).clamp(0.04, 0.85);
        (rel * WATER_LEVEL as f32).round().clamp(4.0, (CHUNK_H - 16) as f32) as i32
    }

    fn column_y_and_thickness(
        &self,
        _spec: &DepositSpec,
        base_center_y: i32,
        base_thickness: i32,
        _col_surface_y: i32,
        distance_to_edge: f64,
        y_distort: f32,
    ) -> (i32, i32) {
        let target_y = (base_center_y as f32 + y_distort * 0.5).round() as i32;
        let thick = ((base_thickness as f64) * distance_to_edge.sqrt().clamp(0.3, 1.0)).ceil() as i32;
        (target_y, thick.max(1))
    }
}
