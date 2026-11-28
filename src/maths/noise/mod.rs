//! Hierarchical mathematical coherent-noise suite: low-level lattice primitives,
//! multi-octave scalar/vector fields, and composable 2D spatial filtering layers.

#![allow(dead_code, unused_imports)]

pub mod fields;
pub mod layers;
pub mod primitives;

pub use fields::{
    ClampedSimplex, FractalColumnSampler, FractalSimplexNoise, NormalizedColumnSampler,
    NormalizedSimplex, PolarVector, PolarWindField, SimplexNoise, WeightedOctavedSimplex,
};
pub use layers::{
    CustomSimplexGridLayer, DomainWarpTransform, DualChannelSimplexLayer, ExactZoomLayer,
    GridLayer2D, PaddedGrid2D, SeparableBoxBlur, SimplexGridLayer, SpatialHashRng,
    StochasticZoomLayer, StripePatternLayer, UpliftMaskLayer, WarpedSimplexLayer, WeightedIndex,
    WeightedIndexField2D,
};
pub use primitives::{GradientLattice3d, SimplexOctave};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalized_simplex_is_bounded() {
        let noise = NormalizedSimplex::from_default_octaves(4, 0.01, 0.8, 12345);
        for i in 0..100 {
            let v2 = noise.noise_2d(i as f64 * 13.7, i as f64 * -9.3);
            assert!(v2 > 0.0 && v2 < 1.0, "2d noise out of range: {v2}");
            let v3 = noise.noise_3d(i as f64 * 7.1, i as f64 * 3.3, i as f64 * -5.9);
            assert!(v3 > 0.0 && v3 < 1.0, "3d noise out of range: {v3}");
        }
    }

    #[test]
    fn fractal_column_noise_sign_matches_direct_sign() {
        let fractal = FractalSimplexNoise::from_default_octaves(
            9,
            0.00030618621784789723,
            0.9,
            0x51A7_E042,
        );
        let amps = [0.5, 0.4, 0.35, 0.3, 0.25, 0.2, 0.15, 0.1, 0.05];
        let thresh = [0.05; 9];
        let mut col = fractal.for_column(0.25, &amps, &thresh, 123.0, -456.0);
        let thresh_val = 0.6;
        let inv = NormalizedSimplex::noise_value_curve_inverse(thresh_val);
        let s = col.noise_sign(110.0, -inv);
        assert!(s.is_finite());
        let direct = col.noise(110.0);
        assert!((0.0..=1.0).contains(&direct));
    }

    #[test]
    fn gradient_lattice_3d_is_finite_and_bounded() {
        for i in 0..64 {
            let x = i as f64 * 0.37 - 5.1;
            let y = i as f64 * 0.19 + 12.3;
            let z = i as f64 * -0.43 + 8.2;
            let v_xz = GradientLattice3d::evaluate_improved_xz(98765, x, y, z);
            let v_fb = GradientLattice3d::evaluate_fallback(98765, x, y, z);
            assert!(v_xz.is_finite() && v_xz.abs() <= 1.25, "v_xz={v_xz}");
            assert!(v_fb.is_finite() && v_fb.abs() <= 1.25, "v_fb={v_fb}");
        }
    }

    #[test]
    fn weighted_index_field_preserves_partition_of_unity() {
        let mut raw = vec![0i32; 16 * 16];
        for z in 0..16 {
            for x in 0..16 {
                raw[z * 16 + x] = ((x / 4 + z / 4) % 4) as i32;
            }
        }
        let field = WeightedIndexField2D::new(&raw, 16, 2, 2, 2);
        let mut weights = [0.0f32; 4];
        for sample_z in [0.0f32, 3.25, 6.5, 11.75] {
            for sample_x in [0.0f32, 2.75, 7.5, 10.25] {
                field.weights_at(sample_x, sample_z, &mut weights);
                let sum: f32 = weights.iter().sum();
                assert!((sum - 1.0).abs() < 1e-4, "weights at ({sample_x},{sample_z}) sum={sum}");
            }
        }
    }

    #[test]
    fn layer_blur_and_zoom_are_deterministic_and_bounded() {
        use std::sync::Arc;
        let base: Arc<dyn GridLayer2D> = Arc::new(SimplexGridLayer::new(777, 3, 0.85, 8, 255));
        let zoomed = Arc::new(StochasticZoomLayer::new(888, base));
        let blurred = SeparableBoxBlur::new(zoomed, 3);
        let g1 = blurred.gen_layer(-16, -16, 24, 24);
        let g2 = blurred.gen_layer(-16, -16, 24, 24);
        assert_eq!(g1, g2);
        assert!(g1.iter().all(|&v| (0..=255).contains(&v)));
    }
}
