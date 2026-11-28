//! Atmospheric volumetric cloud generation.

#![allow(unused_imports)]

pub mod clouds;

pub use clouds::{
    generate_simple_clouds_mesh, CloudMeshData, CLOUD_BASE_Y, CLOUD_NX, CLOUD_NY, CLOUD_NZ,
    CLOUD_TILE_SPAN, CLOUD_VOX_XZ, CLOUD_VOX_Y,
};
