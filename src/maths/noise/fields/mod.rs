//! Continuous scalar and vector noise fields composed from multiple octaves.

pub mod clamped;
pub mod fractal;
pub mod normalized;
pub mod polar_wind;
pub mod simplex;
pub mod weighted_octaved;

pub use clamped::ClampedSimplex;
pub use fractal::{FractalColumnSampler, FractalSimplexNoise};
pub use normalized::{NormalizedColumnSampler, NormalizedSimplex};
pub use polar_wind::{PolarVector, PolarWindField};
pub use simplex::SimplexNoise;
pub use weighted_octaved::WeightedOctavedSimplex;
