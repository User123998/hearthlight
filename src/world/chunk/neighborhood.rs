//! Cross-chunk read-only neighborhood for section meshing and mutable staging window
//! with transient terrain/rain heightmaps and structure suppression boxes for multi-pass worldgen.

#![allow(dead_code)]

use super::column::{ChunkColumn, CHUNK_H, CHUNK_W};
use crate::world::block::BlockId;
use std::collections::HashMap;
use std::sync::Arc;

/// Read-only 3x3 chunk neighborhood used by section meshing workers.
pub struct ChunkNeighborhood {
    pub cx: i32,
    pub cz: i32,
    pub cols: [Option<Arc<ChunkColumn>>; 9],
}

impl ChunkNeighborhood {
    #[inline]
    pub fn sample(&self, lx: i32, y: i32, lz: i32) -> (BlockId, u8, u8) {
        if y < 0 {
            return (BlockId::Mantle, 0, 0);
        }
        if y >= CHUNK_H as i32 {
            return (BlockId::Air, 15, 0);
        }
        let dcx = lx.div_euclid(CHUNK_W as i32);
        let dcz = lz.div_euclid(CHUNK_W as i32);
        let ix = (dcx + 1) as usize;
        let iz = (dcz + 1) as usize;
        if ix >= 3 || iz >= 3 {
            return (BlockId::Air, 15, 0);
        }
        match &self.cols[iz * 3 + ix] {
            Some(c) => {
                let x = lx.rem_euclid(CHUNK_W as i32) as usize;
                let z = lz.rem_euclid(CHUNK_W as i32) as usize;
                let yu = y as usize;
                (
                    c.get_block(x, yu, z),
                    c.get_sky(x, yu, z),
                    c.get_block_light(x, yu, z),
                )
            }
            None => (BlockId::Air, 15, 0),
        }
    }

    #[inline]
    pub fn sample_tint(&self, lx: i32, lz: i32) -> (u8, u8, u8) {
        let dcx = lx.div_euclid(CHUNK_W as i32);
        let dcz = lz.div_euclid(CHUNK_W as i32);
        let ix = (dcx + 1).clamp(0, 2) as usize;
        let iz = (dcz + 1).clamp(0, 2) as usize;
        if let Some(c) = &self.cols[iz * 3 + ix] {
            let x = lx.rem_euclid(CHUNK_W as i32) as usize;
            let z = lz.rem_euclid(CHUNK_W as i32) as usize;
            c.biome_tints[ChunkColumn::col_idx(x, z)]
        } else {
            (112, 174, 86)
        }
    }
}

/// Axis-aligned suppression bounding box (exclusive max, in world block coordinates).
#[derive(Clone, Copy, Debug)]
pub struct SuppressionBox {
    pub min_x: i32,
    pub min_y: i32,
    pub min_z: i32,
    pub max_x: i32,
    pub max_y: i32,
    pub max_z: i32,
    pub suppress_trees: bool,
    pub suppress_rivulets: bool,
}

impl SuppressionBox {
    #[inline]
    pub fn contains(&self, wx: i32, wy: i32, wz: i32) -> bool {
        wx >= self.min_x
            && wx < self.max_x
            && wy >= self.min_y
            && wy < self.max_y
            && wz >= self.min_z
            && wz < self.max_z
    }
}

/// Per-column transient generation state held during Pass 1..4 staging and released once finalized.
#[derive(Clone)]
pub struct ColumnGenScratch {
    pub col: ChunkColumn,
    pub terrain_hm: [i32; CHUNK_W * CHUNK_W],
    pub rain_hm: [i32; CHUNK_W * CHUNK_W],
    pub ocean_flags: [bool; CHUNK_W * CHUNK_W],
    pub hot_springs: Vec<(i32, i32, i32, f32)>,
    pub suppression_boxes: Vec<SuppressionBox>,
}

impl ColumnGenScratch {
    pub fn new(cx: i32, cz: i32) -> Self {
        Self {
            col: ChunkColumn::new(cx, cz),
            terrain_hm: [1; CHUNK_W * CHUNK_W],
            rain_hm: [1; CHUNK_W * CHUNK_W],
            ocean_flags: [false; CHUNK_W * CHUNK_W],
            hot_springs: Vec::new(),
            suppression_boxes: Vec::new(),
        }
    }
}

/// Mutable world-coordinate block and heightmap accessor spanning a local window of staged chunks.
pub struct MutableChunkWindow<'a> {
    columns: &'a mut HashMap<(i32, i32), ColumnGenScratch>,
}

impl<'a> MutableChunkWindow<'a> {
    pub fn new(columns: &'a mut HashMap<(i32, i32), ColumnGenScratch>) -> Self {
        Self { columns }
    }

    #[inline]
    pub fn has_chunk(&self, cx: i32, cz: i32) -> bool {
        self.columns.contains_key(&(cx, cz))
    }

    #[inline]
    pub fn get_column(&self, cx: i32, cz: i32) -> Option<&ColumnGenScratch> {
        self.columns.get(&(cx, cz))
    }

    #[inline]
    pub fn get_column_mut(&mut self, cx: i32, cz: i32) -> Option<&mut ColumnGenScratch> {
        self.columns.get_mut(&(cx, cz))
    }

    #[inline]
    pub fn get_block(&self, wx: i32, wy: i32, wz: i32) -> BlockId {
        if wy < 0 {
            return BlockId::Mantle;
        }
        if wy >= CHUNK_H as i32 {
            return BlockId::Air;
        }
        let cx = wx.div_euclid(CHUNK_W as i32);
        let cz = wz.div_euclid(CHUNK_W as i32);
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        self.columns
            .get(&(cx, cz))
            .map(|s| s.col.get_block(lx, wy as usize, lz))
            .unwrap_or(BlockId::Air)
    }

    #[inline]
    pub fn set_block(&mut self, wx: i32, wy: i32, wz: i32, block: BlockId) -> bool {
        if !(1..CHUNK_H as i32).contains(&wy) {
            return false;
        }
        let cx = wx.div_euclid(CHUNK_W as i32);
        let cz = wz.div_euclid(CHUNK_W as i32);
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        if let Some(s) = self.columns.get_mut(&(cx, cz)) {
            s.col.set_block(lx, wy as usize, lz, block);
            true
        } else {
            false
        }
    }

    #[inline]
    pub fn get_terrain_height(&self, wx: i32, wz: i32) -> Option<i32> {
        let cx = wx.div_euclid(CHUNK_W as i32);
        let cz = wz.div_euclid(CHUNK_W as i32);
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        self.columns
            .get(&(cx, cz))
            .map(|s| s.terrain_hm[lz * CHUNK_W + lx])
    }

    #[inline]
    pub fn get_rain_height(&self, wx: i32, wz: i32) -> Option<i32> {
        let cx = wx.div_euclid(CHUNK_W as i32);
        let cz = wz.div_euclid(CHUNK_W as i32);
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        self.columns
            .get(&(cx, cz))
            .map(|s| s.rain_hm[lz * CHUNK_W + lx])
    }

    #[inline]
    pub fn set_rain_height(&mut self, wx: i32, wz: i32, y: i32) {
        let cx = wx.div_euclid(CHUNK_W as i32);
        let cz = wz.div_euclid(CHUNK_W as i32);
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        if let Some(s) = self.columns.get_mut(&(cx, cz)) {
            s.rain_hm[lz * CHUNK_W + lx] = y;
        }
    }

    #[inline]
    pub fn is_ocean(&self, wx: i32, wz: i32) -> bool {
        let cx = wx.div_euclid(CHUNK_W as i32);
        let cz = wz.div_euclid(CHUNK_W as i32);
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        self.columns
            .get(&(cx, cz))
            .map(|s| s.ocean_flags[lz * CHUNK_W + lx])
            .unwrap_or(false)
    }

    #[inline]
    pub fn is_tree_suppressed(&self, wx: i32, wy: i32, wz: i32) -> bool {
        let cx = wx.div_euclid(CHUNK_W as i32);
        let cz = wz.div_euclid(CHUNK_W as i32);
        for dz in -1..=1 {
            for dx in -1..=1 {
                if let Some(s) = self.columns.get(&(cx + dx, cz + dz)) {
                    for b in &s.suppression_boxes {
                        if b.suppress_trees && b.contains(wx, wy, wz) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    #[inline]
    pub fn is_rivulet_suppressed(&self, wx: i32, wy: i32, wz: i32) -> bool {
        let cx = wx.div_euclid(CHUNK_W as i32);
        let cz = wz.div_euclid(CHUNK_W as i32);
        for dz in -1..=1 {
            for dx in -1..=1 {
                if let Some(s) = self.columns.get(&(cx + dx, cz + dz)) {
                    for b in &s.suppression_boxes {
                        if b.suppress_rivulets && b.contains(wx, wy, wz) {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }
}

/// Zero-copy 3x3 chunk accessor: reads center live from `target` and surrounding
/// chunks from read-only prior-pass neighbor snapshots; writes are clipped to `target`.
pub struct ChunkWindow<'a> {
    pub target_cx: i32,
    pub target_cz: i32,
    pub target: &'a mut ColumnGenScratch,
    pub neighbors: [Option<&'a ColumnGenScratch>; 9],
}

impl<'a> ChunkWindow<'a> {
    pub fn new(
        target: &'a mut ColumnGenScratch,
        neighbors: [Option<&'a ColumnGenScratch>; 9],
    ) -> Self {
        Self {
            target_cx: target.col.cx,
            target_cz: target.col.cz,
            target,
            neighbors,
        }
    }

    #[inline]
    pub fn in_target(&self, wx: i32, wz: i32) -> bool {
        wx.div_euclid(CHUNK_W as i32) == self.target_cx
            && wz.div_euclid(CHUNK_W as i32) == self.target_cz
    }

    #[inline]
    fn scratch_at(&self, wx: i32, wz: i32) -> Option<&ColumnGenScratch> {
        let cx = wx.div_euclid(CHUNK_W as i32);
        let cz = wz.div_euclid(CHUNK_W as i32);
        if cx == self.target_cx && cz == self.target_cz {
            return Some(self.target);
        }
        let ix = cx - self.target_cx + 1;
        let iz = cz - self.target_cz + 1;
        if !(0..=2).contains(&ix) || !(0..=2).contains(&iz) {
            return None;
        }
        self.neighbors[iz as usize * 3 + ix as usize]
    }

    #[inline]
    pub fn get_block(&self, wx: i32, wy: i32, wz: i32) -> BlockId {
        if wy < 0 {
            return BlockId::Mantle;
        }
        if wy >= CHUNK_H as i32 {
            return BlockId::Air;
        }
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        self.scratch_at(wx, wz)
            .map(|s| s.col.get_block(lx, wy as usize, lz))
            .unwrap_or(BlockId::Air)
    }

    #[inline]
    pub fn set_block(&mut self, wx: i32, wy: i32, wz: i32, block: BlockId) -> bool {
        if !(1..CHUNK_H as i32).contains(&wy) || !self.in_target(wx, wz) {
            return false;
        }
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        self.target.col.set_block(lx, wy as usize, lz, block);
        true
    }

    #[inline]
    pub fn get_terrain_height(&self, wx: i32, wz: i32) -> Option<i32> {
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        self.scratch_at(wx, wz)
            .map(|s| s.terrain_hm[lz * CHUNK_W + lx])
    }

    #[inline]
    pub fn get_rain_height(&self, wx: i32, wz: i32) -> Option<i32> {
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        self.scratch_at(wx, wz).map(|s| s.rain_hm[lz * CHUNK_W + lx])
    }

    #[inline]
    pub fn set_rain_height(&mut self, wx: i32, wz: i32, y: i32) {
        if self.in_target(wx, wz) {
            let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
            let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
            self.target.rain_hm[lz * CHUNK_W + lx] = y;
        }
    }

    #[inline]
    pub fn is_ocean(&self, wx: i32, wz: i32) -> bool {
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        self.scratch_at(wx, wz)
            .map(|s| s.ocean_flags[lz * CHUNK_W + lx])
            .unwrap_or(false)
    }

    #[inline]
    pub fn add_suppression_box(&mut self, box_def: SuppressionBox) {
        let min_cx = box_def.min_x.div_euclid(CHUNK_W as i32);
        let max_cx = (box_def.max_x - 1).div_euclid(CHUNK_W as i32);
        let min_cz = box_def.min_z.div_euclid(CHUNK_W as i32);
        let max_cz = (box_def.max_z - 1).div_euclid(CHUNK_W as i32);
        if self.target_cx >= min_cx
            && self.target_cx <= max_cx
            && self.target_cz >= min_cz
            && self.target_cz <= max_cz
        {
            self.target.suppression_boxes.push(box_def);
        }
    }

    #[inline]
    pub fn is_tree_suppressed(&self, wx: i32, wy: i32, wz: i32) -> bool {
        for slot in &self.neighbors {
            if let Some(s) = slot {
                for b in &s.suppression_boxes {
                    if b.suppress_trees && b.contains(wx, wy, wz) {
                        return true;
                    }
                }
            }
        }
        for b in &self.target.suppression_boxes {
            if b.suppress_trees && b.contains(wx, wy, wz) {
                return true;
            }
        }
        false
    }

    #[inline]
    pub fn is_rivulet_suppressed(&self, wx: i32, wy: i32, wz: i32) -> bool {
        for slot in &self.neighbors {
            if let Some(s) = slot {
                for b in &s.suppression_boxes {
                    if b.suppress_rivulets && b.contains(wx, wy, wz) {
                        return true;
                    }
                }
            }
        }
        for b in &self.target.suppression_boxes {
            if b.suppress_rivulets && b.contains(wx, wy, wz) {
                return true;
            }
        }
        false
    }
}
