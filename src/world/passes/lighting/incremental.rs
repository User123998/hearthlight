use crate::world::block::BlockId;
use crate::world::chunk::{ChunkColumn, CHUNK_H, CHUNK_W, SECTION_H};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Copy, Clone)]
struct LightNode {
    wx: i32,
    y: i32,
    wz: i32,
}

#[derive(Copy, Clone)]
struct RemoveNode {
    wx: i32,
    y: i32,
    wz: i32,
    val: u8,
}

pub struct LightEngine {
    sky_add: VecDeque<LightNode>,
    sky_rem: VecDeque<RemoveNode>,
    blk_add: VecDeque<LightNode>,
    blk_rem: VecDeque<RemoveNode>,
    dirty_sections: HashSet<(i32, u8, i32)>,
}

impl LightEngine {
    pub fn new() -> Self {
        Self {
            sky_add: VecDeque::with_capacity(4096),
            sky_rem: VecDeque::with_capacity(1024),
            blk_add: VecDeque::with_capacity(2048),
            blk_rem: VecDeque::with_capacity(1024),
            dirty_sections: HashSet::with_capacity(128),
        }
    }

    pub fn take_dirty_sections(&mut self) -> Vec<(i32, u8, i32)> {
        self.dirty_sections.drain().collect()
    }

    /// Runs cross-chunk BFS lighting when a newly generated chunk joins the world.
    pub fn light_new_chunk(&mut self, chunks: &mut HashMap<(i32, i32), ChunkColumn>, cx: i32, cz: i32) {
        let base_x = cx * CHUNK_W as i32;
        let base_z = cz * CHUNK_W as i32;

        // Seed emitters inside this chunk & high skylight voxels adjacent to darker voxels
        if let Some(col) = chunks.get(&(cx, cz)) {
            for y in 0..CHUNK_H {
                for lz in 0..CHUNK_W {
                    for lx in 0..CHUNK_W {
                        let b = col.get_block(lx, y, lz);
                        if b.emission() > 0 {
                            self.blk_add.push_back(LightNode {
                                wx: base_x + lx as i32,
                                y: y as i32,
                                wz: base_z + lz as i32,
                            });
                        }
                        let sky = col.get_sky(lx, y, lz);
                        if sky > 1 {
                            let edge = lx == 0 || lx == 15 || lz == 0 || lz == 15;
                            let low_neighbor = (lx > 0 && col.get_sky(lx - 1, y, lz) + 1 < sky)
                                || (lx < 15 && col.get_sky(lx + 1, y, lz) + 1 < sky)
                                || (lz > 0 && col.get_sky(lx, y, lz - 1) + 1 < sky)
                                || (lz < 15 && col.get_sky(lx, y, lz + 1) + 1 < sky);
                            if edge || low_neighbor {
                                self.sky_add.push_back(LightNode {
                                    wx: base_x + lx as i32,
                                    y: y as i32,
                                    wz: base_z + lz as i32,
                                });
                            }
                        }
                    }
                }
            }
        }

        // Seed incoming light from already-loaded cardinal neighbors
        let neighbor_offsets = [(-1, 0), (1, 0), (0, -1), (0, 1)];
        for (dcx, dcz) in neighbor_offsets {
            let nx = cx + dcx;
            let nz = cz + dcz;
            if let Some(ncol) = chunks.get(&(nx, nz)) {
                let n_base_x = nx * CHUNK_W as i32;
                let n_base_z = nz * CHUNK_W as i32;
                for y in 0..CHUNK_H {
                    for k in 0..CHUNK_W {
                        let (lx, lz) = match (dcx, dcz) {
                            (-1, 0) => (15, k),
                            (1, 0) => (0, k),
                            (0, -1) => (k, 15),
                            _ => (k, 0),
                        };
                        if ncol.get_sky(lx, y, lz) > 1 {
                            self.sky_add.push_back(LightNode {
                                wx: n_base_x + lx as i32,
                                y: y as i32,
                                wz: n_base_z + lz as i32,
                            });
                        }
                        if ncol.get_block_light(lx, y, lz) > 1 {
                            self.blk_add.push_back(LightNode {
                                wx: n_base_x + lx as i32,
                                y: y as i32,
                                wz: n_base_z + lz as i32,
                            });
                        }
                    }
                }
            }
        }

        // Mark non-empty sections of this new chunk dirty; cross-chunk neighbors update automatically
        // via propagate_sky_add/propagate_block_add if light actually crosses a border, while
        // deferred_mesh already holds neighbor chunks until all 3x3 surrounding chunks arrive.
        if let Some(col) = chunks.get(&(cx, cz)) {
            for sy in 0..(CHUNK_H / SECTION_H) {
                let y0 = sy * SECTION_H;
                let has_content = (y0..y0 + SECTION_H).any(|y| {
                    (0..CHUNK_W).any(|lz| {
                        (0..CHUNK_W).any(|lx| col.get_block(lx, y, lz) != BlockId::Air)
                    })
                });
                if has_content {
                    self.dirty_sections.insert((cx, sy as u8, cz));
                }
            }
        }

        self.propagate_sky_add(chunks);
        self.propagate_block_add(chunks);
    }

    /// Real-time incremental block & light edit with full 2-phase BFS de-light + re-light.
    pub fn apply_block_edit(
        &mut self,
        chunks: &mut HashMap<(i32, i32), ChunkColumn>,
        wx: i32,
        wy: i32,
        wz: i32,
        new_block: BlockId,
    ) -> bool {
        if wy < 1 || wy >= CHUNK_H as i32 {
            return false;
        }
        let cx = wx.div_euclid(CHUNK_W as i32);
        let cz = wz.div_euclid(CHUNK_W as i32);
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        let y = wy as usize;

        let Some(col) = chunks.get_mut(&(cx, cz)) else {
            return false;
        };
        let old_block = col.get_block(lx, y, lz);
        if old_block == new_block {
            return false;
        }

        let old_sky = col.get_sky(lx, y, lz);
        let old_blk = col.get_block_light(lx, y, lz);

        col.set_block(lx, y, lz, new_block);
        col.recompute_column_heightmap(lx, lz);
        col.epoch += 1;
        self.mark_voxel_neighbors_dirty(wx, wy, wz);

        // 1. Blocklight update
        let new_emit = new_block.emission();
        if old_blk > 0 && new_emit < old_blk {
            col.set_block_light(lx, y, lz, 0);
            self.blk_rem.push_back(RemoveNode { wx, y: wy, wz, val: old_blk });
        }
        if new_emit > 0 {
            if let Some(c) = chunks.get_mut(&(cx, cz)) {
                c.set_block_light(lx, y, lz, new_emit);
            }
            self.blk_add.push_back(LightNode { wx, y: wy, wz });
        } else if new_block.light_attenuation() < old_block.light_attenuation() {
            // Opening a block: pull adjacent blocklights into the opened cell
            self.pull_neighbor_light(chunks, wx, wy, wz);
        }

        // 2. Skylight update
        let new_att = new_block.light_attenuation();
        let old_att = old_block.light_attenuation();
        if new_att > old_att {
            if old_sky > 0 {
                if let Some(c) = chunks.get_mut(&(cx, cz)) {
                    c.set_sky(lx, y, lz, 0);
                }
                self.sky_rem.push_back(RemoveNode { wx, y: wy, wz, val: old_sky });
                // If direct sunlight (15) was blocked, clear the vertical column underneath down to first blocker
                if old_sky == 15 {
                    let mut yy = wy - 1;
                    while yy >= 0 {
                        if let Some(c) = chunks.get_mut(&(cx, cz)) {
                            let s = c.get_sky(lx, yy as usize, lz);
                            let b = c.get_block(lx, yy as usize, lz);
                            if s == 0 || b.light_attenuation() >= 15 {
                                break;
                            }
                            c.set_sky(lx, yy as usize, lz, 0);
                            self.sky_rem.push_back(RemoveNode { wx, y: yy, wz, val: s });
                        }
                        yy -= 1;
                    }
                }
            }
        } else if new_att < old_att {
            // Opened a block: check if direct vertical skylight beams down from above
            let above_sky = if wy + 1 < CHUNK_H as i32 {
                chunks
                    .get(&(cx, cz))
                    .map_or(15, |c| c.get_sky(lx, (wy + 1) as usize, lz))
            } else {
                15
            };
            if above_sky == 15 && new_att == 1 {
                let mut yy = wy;
                let mut cur_sky = 15u8;
                while yy >= 0 && cur_sky > 0 {
                    if let Some(c) = chunks.get_mut(&(cx, cz)) {
                        let b = c.get_block(lx, yy as usize, lz);
                        if b.light_attenuation() >= 15 {
                            break;
                        }
                        if cur_sky > c.get_sky(lx, yy as usize, lz) {
                            c.set_sky(lx, yy as usize, lz, cur_sky);
                            self.sky_add.push_back(LightNode { wx, y: yy, wz });
                            self.mark_voxel_neighbors_dirty(wx, yy, wz);
                        }
                        if b.light_attenuation() > 1 {
                            cur_sky = cur_sky.saturating_sub(b.light_attenuation());
                        }
                    }
                    yy -= 1;
                }
            } else {
                self.pull_neighbor_light(chunks, wx, wy, wz);
            }
        }

        self.propagate_block_remove(chunks);
        self.propagate_block_add(chunks);
        self.propagate_sky_remove(chunks);
        self.propagate_sky_add(chunks);
        true
    }

    fn pull_neighbor_light(&mut self, chunks: &HashMap<(i32, i32), ChunkColumn>, wx: i32, wy: i32, wz: i32) {
        for (dx, dy, dz) in DIRS {
            let nx = wx + dx;
            let ny = wy + dy;
            let nz = wz + dz;
            if ny < 0 || ny >= CHUNK_H as i32 {
                continue;
            }
            if let Some((col, lx, lz)) = get_col(chunks, nx, nz) {
                if col.get_sky(lx, ny as usize, lz) > 1 {
                    self.sky_add.push_back(LightNode { wx: nx, y: ny, wz: nz });
                }
                if col.get_block_light(lx, ny as usize, lz) > 1 {
                    self.blk_add.push_back(LightNode { wx: nx, y: ny, wz: nz });
                }
            }
        }
    }

    fn propagate_sky_remove(&mut self, chunks: &mut HashMap<(i32, i32), ChunkColumn>) {
        while let Some(node) = self.sky_rem.pop_front() {
            for (dx, dy, dz) in DIRS {
                let nx = node.wx + dx;
                let ny = node.y + dy;
                let nz = node.wz + dz;
                if ny < 0 || ny >= CHUNK_H as i32 {
                    continue;
                }
                let ncx = nx.div_euclid(CHUNK_W as i32);
                let ncz = nz.div_euclid(CHUNK_W as i32);
                let nlx = nx.rem_euclid(CHUNK_W as i32) as usize;
                let nlz = nz.rem_euclid(CHUNK_W as i32) as usize;

                let Some(ncol) = chunks.get_mut(&(ncx, ncz)) else { continue };
                let n_sky = ncol.get_sky(nlx, ny as usize, nlz);
                if n_sky == 0 {
                    continue;
                }
                let is_down_beam = dy == -1 && node.val == 15 && n_sky == 15;
                if is_down_beam || n_sky < node.val {
                    ncol.set_sky(nlx, ny as usize, nlz, 0);
                    ncol.epoch += 1;
                    self.mark_voxel_neighbors_dirty(nx, ny, nz);
                    self.sky_rem.push_back(RemoveNode { wx: nx, y: ny, wz: nz, val: n_sky });
                } else if n_sky >= node.val {
                    self.sky_add.push_back(LightNode { wx: nx, y: ny, wz: nz });
                }
            }
        }
    }

    fn propagate_sky_add(&mut self, chunks: &mut HashMap<(i32, i32), ChunkColumn>) {
        while let Some(node) = self.sky_add.pop_front() {
            let Some(val) = get_sky_at(chunks, node.wx, node.y, node.wz) else { continue };
            if val <= 1 {
                continue;
            }
            for (dx, dy, dz) in DIRS {
                let nx = node.wx + dx;
                let ny = node.y + dy;
                let nz = node.wz + dz;
                if ny < 0 || ny >= CHUNK_H as i32 {
                    continue;
                }
                let ncx = nx.div_euclid(CHUNK_W as i32);
                let ncz = nz.div_euclid(CHUNK_W as i32);
                let nlx = nx.rem_euclid(CHUNK_W as i32) as usize;
                let nlz = nz.rem_euclid(CHUNK_W as i32) as usize;

                let Some(ncol) = chunks.get_mut(&(ncx, ncz)) else { continue };
                let b = ncol.get_block(nlx, ny as usize, nlz);
                let att = b.light_attenuation();
                if att >= 15 {
                    continue;
                }
                // Sunlight propagating straight down through air keeps 15 without loss
                let next_val = if dy == -1 && val == 15 && att == 1 {
                    15
                } else {
                    val.saturating_sub(att)
                };
                let cur = ncol.get_sky(nlx, ny as usize, nlz);
                if next_val > cur {
                    ncol.set_sky(nlx, ny as usize, nlz, next_val);
                    ncol.epoch += 1;
                    self.mark_voxel_neighbors_dirty(nx, ny, nz);
                    if next_val > 1 {
                        self.sky_add.push_back(LightNode { wx: nx, y: ny, wz: nz });
                    }
                }
            }
        }
    }

    fn propagate_block_remove(&mut self, chunks: &mut HashMap<(i32, i32), ChunkColumn>) {
        while let Some(node) = self.blk_rem.pop_front() {
            for (dx, dy, dz) in DIRS {
                let nx = node.wx + dx;
                let ny = node.y + dy;
                let nz = node.wz + dz;
                if ny < 0 || ny >= CHUNK_H as i32 {
                    continue;
                }
                let ncx = nx.div_euclid(CHUNK_W as i32);
                let ncz = nz.div_euclid(CHUNK_W as i32);
                let nlx = nx.rem_euclid(CHUNK_W as i32) as usize;
                let nlz = nz.rem_euclid(CHUNK_W as i32) as usize;

                let Some(ncol) = chunks.get_mut(&(ncx, ncz)) else { continue };
                let n_blk = ncol.get_block_light(nlx, ny as usize, nlz);
                if n_blk == 0 {
                    continue;
                }
                let emit = ncol.get_block(nlx, ny as usize, nlz).emission();
                if n_blk < node.val && emit == 0 {
                    ncol.set_block_light(nlx, ny as usize, nlz, 0);
                    ncol.epoch += 1;
                    self.mark_voxel_neighbors_dirty(nx, ny, nz);
                    self.blk_rem.push_back(RemoveNode { wx: nx, y: ny, wz: nz, val: n_blk });
                } else if n_blk >= node.val || emit > 0 {
                    if emit > 0 {
                        ncol.set_block_light(nlx, ny as usize, nlz, emit);
                    }
                    self.blk_add.push_back(LightNode { wx: nx, y: ny, wz: nz });
                }
            }
        }
    }

    fn propagate_block_add(&mut self, chunks: &mut HashMap<(i32, i32), ChunkColumn>) {
        while let Some(node) = self.blk_add.pop_front() {
            let Some(val) = get_blk_at(chunks, node.wx, node.y, node.wz) else { continue };
            if val <= 1 {
                continue;
            }
            for (dx, dy, dz) in DIRS {
                let nx = node.wx + dx;
                let ny = node.y + dy;
                let nz = node.wz + dz;
                if ny < 0 || ny >= CHUNK_H as i32 {
                    continue;
                }
                let ncx = nx.div_euclid(CHUNK_W as i32);
                let ncz = nz.div_euclid(CHUNK_W as i32);
                let nlx = nx.rem_euclid(CHUNK_W as i32) as usize;
                let nlz = nz.rem_euclid(CHUNK_W as i32) as usize;

                let Some(ncol) = chunks.get_mut(&(ncx, ncz)) else { continue };
                let att = ncol.get_block(nlx, ny as usize, nlz).light_attenuation();
                if att >= 15 {
                    continue;
                }
                let next_val = val.saturating_sub(att);
                if next_val > ncol.get_block_light(nlx, ny as usize, nlz) {
                    ncol.set_block_light(nlx, ny as usize, nlz, next_val);
                    ncol.epoch += 1;
                    self.mark_voxel_neighbors_dirty(nx, ny, nz);
                    if next_val > 1 {
                        self.blk_add.push_back(LightNode { wx: nx, y: ny, wz: nz });
                    }
                }
            }
        }
    }

    fn mark_voxel_neighbors_dirty(&mut self, wx: i32, wy: i32, wz: i32) {
        for (dx, dy, dz) in [
            (0, 0, 0),
            (-1, 0, 0),
            (1, 0, 0),
            (0, -1, 0),
            (0, 1, 0),
            (0, 0, -1),
            (0, 0, 1),
        ] {
            let ny = wy + dy;
            if ny < 0 || ny >= CHUNK_H as i32 {
                continue;
            }
            let ncx = (wx + dx).div_euclid(CHUNK_W as i32);
            let ncz = (wz + dz).div_euclid(CHUNK_W as i32);
            let sy = (ny as usize / SECTION_H) as u8;
            self.dirty_sections.insert((ncx, sy, ncz));
        }
    }
}

const DIRS: [(i32, i32, i32); 6] = [
    (1, 0, 0),
    (-1, 0, 0),
    (0, 1, 0),
    (0, -1, 0),
    (0, 0, 1),
    (0, 0, -1),
];

#[inline]
fn get_col(chunks: &HashMap<(i32, i32), ChunkColumn>, wx: i32, wz: i32) -> Option<(&ChunkColumn, usize, usize)> {
    let cx = wx.div_euclid(CHUNK_W as i32);
    let cz = wz.div_euclid(CHUNK_W as i32);
    let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
    let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
    chunks.get(&(cx, cz)).map(|c| (c, lx, lz))
}

#[inline]
fn get_sky_at(chunks: &HashMap<(i32, i32), ChunkColumn>, wx: i32, y: i32, wz: i32) -> Option<u8> {
    if y < 0 || y >= CHUNK_H as i32 {
        return Some(15);
    }
    get_col(chunks, wx, wz).map(|(c, lx, lz)| c.get_sky(lx, y as usize, lz))
}

#[inline]
fn get_blk_at(chunks: &HashMap<(i32, i32), ChunkColumn>, wx: i32, y: i32, wz: i32) -> Option<u8> {
    if y < 0 || y >= CHUNK_H as i32 {
        return Some(0);
    }
    get_col(chunks, wx, wz).map(|(c, lx, lz)| c.get_block_light(lx, y as usize, lz))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cross_chunk_lantern_bfs_adds_and_removes_cleanly() {
        let mut chunks = HashMap::new();
        chunks.insert((0, 0), ChunkColumn::new(0, 0));
        chunks.insert((1, 0), ChunkColumn::new(1, 0));
        let mut engine = LightEngine::new();

        // Place a lantern on the chunk border (x = 15, y = 64, z = 8)
        assert!(engine.apply_block_edit(&mut chunks, 15, 64, 8, BlockId::Lantern));
        // Should spill across boundary into chunk (1, 0) at x = 16 (lx = 0)
        let neighbor_val = chunks.get(&(1, 0)).unwrap().get_block_light(0, 64, 8);
        assert_eq!(neighbor_val, 14);

        // Break the lantern: light across both chunks must clear back to 0
        assert!(engine.apply_block_edit(&mut chunks, 15, 64, 8, BlockId::Air));
        assert_eq!(chunks.get(&(0, 0)).unwrap().get_block_light(15, 64, 8), 0);
        assert_eq!(chunks.get(&(1, 0)).unwrap().get_block_light(0, 64, 8), 0);
    }
}
