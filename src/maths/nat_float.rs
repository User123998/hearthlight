use super::lcg_random::LcgRandom;

/// Parametric natural probability distributions (Gaussian, Triangular, InvExp, Dirac)
/// for geological, botanical, and deposit generators.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnumDistribution {
    Uniform = 0,
    Triangle = 1,
    Gaussian = 2,
    NarrowGaussian = 3,
    InverseGaussian = 4,
    NarrowInverseGaussian = 5,
    InvExp = 6,
    StrongInvExp = 7,
    StrongerInvExp = 8,
    Dirac = 9,
    VeryNarrowGaussian = 10,
}

/// Natural random number generator supporting Gaussian, triangular,
/// inverse-exponential, and Dirac distributions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NatFloat {
    pub offset: f32,
    pub avg: f32,
    pub var: f32,
    pub dist: EnumDistribution,
}

impl NatFloat {
    pub const ZERO: Self = Self::new(0.0, 0.0, EnumDistribution::Uniform);
    pub const ONE: Self = Self::new(1.0, 0.0, EnumDistribution::Uniform);

    #[inline]
    pub const fn new(avg: f32, var: f32, dist: EnumDistribution) -> Self {
        Self {
            offset: 0.0,
            avg,
            var,
            dist,
        }
    }

    #[inline]
    pub const fn uniform(avg: f32, var: f32) -> Self {
        Self::new(avg, var, EnumDistribution::Uniform)
    }

    #[inline]
    pub const fn triangle(avg: f32, var: f32) -> Self {
        Self::new(avg, var, EnumDistribution::Triangle)
    }

    #[inline]
    pub const fn gauss(avg: f32, var: f32) -> Self {
        Self::new(avg, var, EnumDistribution::Gaussian)
    }

    #[inline]
    pub const fn narrow_gauss(avg: f32, var: f32) -> Self {
        Self::new(avg, var, EnumDistribution::NarrowGaussian)
    }

    #[inline]
    pub const fn very_narrow_gauss(avg: f32, var: f32) -> Self {
        Self::new(avg, var, EnumDistribution::VeryNarrowGaussian)
    }

    #[inline]
    pub const fn inv_gauss(avg: f32, var: f32) -> Self {
        Self::new(avg, var, EnumDistribution::InverseGaussian)
    }

    #[inline]
    pub const fn inv_exp(avg: f32, var: f32) -> Self {
        Self::new(avg, var, EnumDistribution::InvExp)
    }

    #[inline]
    pub const fn strong_inv_exp(avg: f32, var: f32) -> Self {
        Self::new(avg, var, EnumDistribution::StrongInvExp)
    }

    #[inline]
    pub const fn stronger_inv_exp(avg: f32, var: f32) -> Self {
        Self::new(avg, var, EnumDistribution::StrongerInvExp)
    }

    #[inline]
    pub const fn dirac(avg: f32, var: f32) -> Self {
        Self::new(avg, var, EnumDistribution::Dirac)
    }

    #[inline]
    pub const fn with_offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }

    pub fn next_float(&mut self, multiplier: f32, rand: &mut LcgRandom) -> f32 {
        match self.dist {
            EnumDistribution::Uniform => {
                let rnd = rand.next_float() - 0.5;
                self.offset + multiplier * (self.avg + rnd * 2.0 * self.var)
            }
            EnumDistribution::Triangle => {
                let rnd = (rand.next_float() + rand.next_float()) * 0.5 - 0.5;
                self.offset + multiplier * (self.avg + rnd * 2.0 * self.var)
            }
            EnumDistribution::Gaussian => {
                let rnd = (rand.next_float() + rand.next_float() + rand.next_float()) / 3.0 - 0.5;
                self.offset + multiplier * (self.avg + rnd * 2.0 * self.var)
            }
            EnumDistribution::NarrowGaussian => {
                let mut sum = 0.0;
                for _ in 0..6 {
                    sum += rand.next_float();
                }
                let rnd = sum / 6.0 - 0.5;
                self.offset + multiplier * (self.avg + rnd * 2.0 * self.var)
            }
            EnumDistribution::VeryNarrowGaussian => {
                let mut sum = 0.0;
                for _ in 0..12 {
                    sum += rand.next_float();
                }
                let rnd = sum / 12.0 - 0.5;
                self.offset + multiplier * (self.avg + rnd * 2.0 * self.var)
            }
            EnumDistribution::InvExp => {
                let rnd = rand.next_float() * rand.next_float();
                self.offset + multiplier * (self.avg + rnd * self.var)
            }
            EnumDistribution::StrongInvExp => {
                let a = rand.next_float();
                let rnd = a * rand.next_float() * rand.next_float();
                self.offset + multiplier * (self.avg + rnd * self.var)
            }
            EnumDistribution::StrongerInvExp => {
                let rnd = rand.next_float()
                    * rand.next_float()
                    * rand.next_float()
                    * rand.next_float();
                self.offset + multiplier * (self.avg + rnd * self.var)
            }
            EnumDistribution::InverseGaussian => {
                let mut rnd = (rand.next_float() + rand.next_float() + rand.next_float()) / 3.0;
                rnd = if rnd > 0.5 { rnd - 0.5 } else { rnd + 0.5 };
                rnd -= 0.5;
                self.offset + multiplier * (self.avg + 2.0 * rnd * self.var)
            }
            EnumDistribution::NarrowInverseGaussian => {
                let mut sum = 0.0;
                for _ in 0..6 {
                    sum += rand.next_float();
                }
                let mut rnd = sum / 6.0;
                rnd = if rnd > 0.5 { rnd - 0.5 } else { rnd + 0.5 };
                rnd -= 0.5;
                self.offset + multiplier * (self.avg + 2.0 * rnd * self.var)
            }
            EnumDistribution::Dirac => {
                let rnd = rand.next_float() - 0.5;
                let res = self.offset + multiplier * (self.avg + rnd * 2.0 * self.var);
                self.avg = 0.0;
                self.var = 0.0;
                res
            }
        }
    }

    pub fn clamp_to_range(&self, value: f32) -> f32 {
        let mut min = self.avg - self.var;
        let max = self.avg + self.var;
        if matches!(
            self.dist,
            EnumDistribution::InvExp
                | EnumDistribution::StrongInvExp
                | EnumDistribution::StrongerInvExp
        ) {
            min = self.avg;
        }
        value.clamp(self.offset + min, self.offset + max)
    }
}
