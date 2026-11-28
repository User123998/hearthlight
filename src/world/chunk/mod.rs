//! Chunk column storage, multi-chunk neighborhood accessors, and section meshing.

#![allow(unused_imports)]

pub mod column;
pub mod mesher;
pub mod neighborhood;

pub use crate::world::config::REGION_CHUNKS;
pub use column::{ChunkColumn, CHUNK_H, CHUNK_W, NUM_SECTIONS, SECTION_H, WATER_LEVEL};
pub use mesher::mesh_section;
pub use neighborhood::{
    ChunkNeighborhood, ChunkWindow, ColumnGenScratch, MutableChunkWindow, SuppressionBox,
};
