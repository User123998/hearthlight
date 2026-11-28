use super::game_math::{fast_cos, fast_sin, smoothstep_unit};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnumTransformFunction {
    Identical = 0,
    Linear = 1,
    LinearNullify = 2,
    LinearReduce = 3,
    LinearIncrease = 4,
    Quadratic = 5,
    InverseLinear = 6,
    Root = 7,
    Sinus = 8,
    ClampedPositiveSinus = 9,
    Cosinus = 10,
    Smoothstep = 11,
    Unspecified = 12,
}

/// Number generator whose output evolves along a growth/iteration sequence (`0..=n`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EvolvingNatFloat {
    pub transform: EnumTransformFunction,
    pub factor: f32,
    pub max_value: Option<f32>,
}

impl EvolvingNatFloat {
    pub const UNSPECIFIED: Self = Self::new(EnumTransformFunction::Unspecified, 0.0);

    #[inline]
    pub const fn new(transform: EnumTransformFunction, factor: f32) -> Self {
        Self {
            transform,
            factor,
            max_value: None,
        }
    }

    #[inline]
    pub const fn identical(factor: f32) -> Self {
        Self::new(EnumTransformFunction::Identical, factor)
    }

    #[inline]
    pub const fn with_max(mut self, max: f32) -> Self {
        self.max_value = Some(max);
        self
    }

    #[inline]
    pub fn is_specified(&self) -> bool {
        self.transform != EnumTransformFunction::Unspecified
    }

    pub fn next_float(&self, first_value: f32, sequence: f32) -> f32 {
        if self.transform == EnumTransformFunction::Unspecified {
            return 0.0;
        }
        let factor = self.factor;
        let res = match self.transform {
            EnumTransformFunction::Identical => first_value,
            EnumTransformFunction::Linear => first_value + factor * sequence,
            EnumTransformFunction::LinearNullify => {
                if factor > 0.0 {
                    (first_value + factor * sequence).min(0.0)
                } else {
                    (first_value + factor * sequence).max(0.0)
                }
            }
            EnumTransformFunction::LinearReduce => {
                if first_value == 0.0 {
                    0.0
                } else {
                    first_value - (first_value / first_value.abs()) * factor * sequence
                }
            }
            EnumTransformFunction::LinearIncrease => {
                if first_value == 0.0 {
                    0.0
                } else {
                    first_value + (first_value / first_value.abs()) * factor * sequence
                }
            }
            EnumTransformFunction::Quadratic => {
                let s = factor.signum();
                let v = factor * sequence;
                first_value + s * v * v
            }
            EnumTransformFunction::InverseLinear => first_value + 1.0 / (1.0 + factor * sequence),
            EnumTransformFunction::Root => first_value + (factor * sequence).max(0.0).sqrt(),
            EnumTransformFunction::Sinus => first_value + fast_sin(factor * sequence),
            EnumTransformFunction::ClampedPositiveSinus => {
                first_value * (5.0 * fast_sin(factor * sequence).abs()).min(1.0)
            }
            EnumTransformFunction::Cosinus => first_value + fast_cos(factor * sequence),
            EnumTransformFunction::Smoothstep => first_value + smoothstep_unit(factor * sequence),
            EnumTransformFunction::Unspecified => 0.0,
        };
        match self.max_value {
            Some(max_v) => max_v.min(res),
            None => res,
        }
    }
}
