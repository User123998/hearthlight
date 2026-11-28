#![allow(dead_code)]

use crate::world::block::BlockId;

pub const CHUNK_W: usize = 16;
pub const CHUNK_H: usize = 256;
pub const SECTION_H: usize = 16;
pub const NUM_SECTIONS: usize = CHUNK_H / SECTION_H; // 16
pub const WATER_LEVEL: i32 = 110;

pub struct ChunkColumn {
    pub cx: i32,
    pub cz: i32,
    pub blocks: Box<[u8; CHUNK_W * CHUNK_H * CHUNK_W]>,
    pub light: Box<[u8; CHUNK_W * CHUNK_H * CHUNK_W]>,
    pub biome_tints: Box<[(u8, u8, u8); CHUNK_W * CHUNK_W]>,
    pub heightmap: [u8; CHUNK_W * CHUNK_W],
    pub epoch: u64,
}

impl Clone for ChunkColumn {
    fn clone(&self) -> Self {
        Self {
            cx: self.cx,
            cz: self.cz,
            blocks: self.blocks.clone(),
            light: self.light.clone(),
            biome_tints: self.biome_tints.clone(),
            heightmap: self.heightmap,
            epoch: self.epoch,
        }
    }
}

impl ChunkColumn {
    pub fn new(cx: i32, cz: i32) -> Self {
        Self {
            cx,
            cz,
            blocks: vec![0u8; CHUNK_W * CHUNK_H * CHUNK_W]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            light: vec![0u8; CHUNK_W * CHUNK_H * CHUNK_W]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            biome_tints: vec![(112u8, 174u8, 86u8); CHUNK_W * CHUNK_W]
                .into_boxed_slice()
                .try_into()
                .unwrap(),
            heightmap: [0u8; CHUNK_W * CHUNK_W],
            epoch: 1,
        }
    }

    #[inline]
    pub const fn idx(lx: usize, y: usize, lz: usize) -> usize {
        (y << 8) | (lz << 4) | lx
    }

    #[inline]
    pub const fn col_idx(lx: usize, lz: usize) -> usize {
        (lz << 4) | lx
    }

    #[inline]
    pub fn get_block(&self, lx: usize, y: usize, lz: usize) -> BlockId {
        if y >= CHUNK_H {
            return BlockId::Air;
        }
        BlockId::from_u8(self.blocks[Self::idx(lx, y, lz)])
    }

    #[inline]
    pub fn set_block(&mut self, lx: usize, y: usize, lz: usize, block: BlockId) {
        if y < CHUNK_H {
            self.blocks[Self::idx(lx, y, lz)] = block as u8;
        }
    }

    #[inline]
    pub fn get_sky(&self, lx: usize, y: usize, lz: usize) -> u8 {
        if y >= CHUNK_H {
            return 15;
        }
        self.light[Self::idx(lx, y, lz)] >> 4
    }

    #[inline]
    pub fn get_block_light(&self, lx: usize, y: usize, lz: usize) -> u8 {
        if y >= CHUNK_H {
            return 0;
        }
        self.light[Self::idx(lx, y, lz)] & 0x0F
    }

    #[inline]
    pub fn set_sky(&mut self, lx: usize, y: usize, lz: usize, sky: u8) {
        if y < CHUNK_H {
            let i = Self::idx(lx, y, lz);
            self.light[i] = (self.light[i] & 0x0F) | ((sky & 0x0F) << 4);
        }
    }

    #[inline]
    pub fn set_block_light(&mut self, lx: usize, y: usize, lz: usize, blk: u8) {
        if y < CHUNK_H {
            let i = Self::idx(lx, y, lz);
            self.light[i] = (self.light[i] & 0xF0) | (blk & 0x0F);
        }
    }

    pub fn recompute_column_heightmap(&mut self, lx: usize, lz: usize) {
        let mut h = 0u8;
        for y in (0..CHUNK_H).rev() {
            let b = self.get_block(lx, y, lz);
            if b.light_attenuation() > 1 {
                h = y as u8;
                break;
            }
        }
        self.heightmap[Self::col_idx(lx, lz)] = h;
    }

    pub fn recompute_all_heightmaps(&mut self) {
        for lz in 0..CHUNK_W {
            for lx in 0..CHUNK_W {
                self.recompute_column_heightmap(lx, lz);
            }
        }
    }

    /// Computes column heightmaps while seeding initial vertical skylight (15 from zenith,
    /// attenuated through foliage/water and zeroed below opaque blocks) plus initial block
    /// emission (glowing cave mushrooms, torches, lanterns) prior to cross-chunk BFS lighting.
    pub fn seed_initial_lighting(&mut self) {
        for lz in 0..CHUNK_W {
            for lx in 0..CHUNK_W {
                let mut sky = 15u8;
                let mut hm = 0u8;
                let mut found_hm = false;
                for y in (0..CHUNK_H).rev() {
                    let b = self.get_block(lx, y, lz);
                    let att = b.light_attenuation();
                    if att > 1 && !found_hm {
                        hm = y as u8;
                        found_hm = true;
                    }
                    if att >= 15 {
                        sky = 0;
                        self.set_sky(lx, y, lz, 0);
                    } else {
                        self.set_sky(lx, y, lz, sky);
                        if att > 1 {
                            sky = sky.saturating_sub(att);
                        }
                    }
                    let emit = b.emission();
                    if emit > 0 {
                        self.set_block_light(lx, y, lz, emit);
                    }
                }
                self.heightmap[Self::col_idx(lx, lz)] = hm;
            }
        }
    }
}
