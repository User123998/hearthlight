//! Chunk-generation lighting passes: initial worldgen sky/emissive flood
//! and incremental multi-channel cross-chunk propagation engine.

#![allow(dead_code)]

pub mod incremental;
pub mod worldgen_flood;

pub use incremental::LightEngine;
