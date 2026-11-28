//! Composable 2D integer/scalar field generators and spatial filter layers.

pub mod blur;
pub mod grid_map;
pub mod perlin;
pub mod pipeline;
pub mod spatial_rng;
pub mod test_patterns;
pub mod upheaval;
pub mod weighted_index_map;
pub mod wobble;
pub mod zoom;

pub use blur::SeparableBoxBlur;
pub use grid_map::PaddedGrid2D;
pub use perlin::{CustomSimplexGridLayer, DualChannelSimplexLayer, SimplexGridLayer};
pub use pipeline::GridLayer2D;
pub use spatial_rng::SpatialHashRng;
pub use test_patterns::StripePatternLayer;
pub use upheaval::UpliftMaskLayer;
pub use weighted_index_map::{WeightedIndex, WeightedIndexField2D};
pub use wobble::{DomainWarpTransform, WarpedSimplexLayer};
pub use zoom::{ExactZoomLayer, StochasticZoomLayer};
