//! Graphics quality preset tiers (`Low`, `Medium`, `High`, `Max`).

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum GraphicsQuality {
    Low = 0,
    Medium = 1,
    High = 2,
    Max = 3,
}

#[derive(Copy, Clone, Debug)]
pub struct QualityProfile {
    pub preset: GraphicsQuality,
    pub default_render_distance: i32,
    pub max_render_distance: i32,
    pub cloud_steps: u32,
    pub cloud_distance: f32,
    /// `0` = basic tint/fresnel, `1` = depth absorption, `2` = reflections+caustics, `3` = ultra glints.
    pub water_quality: u32,
    pub ao_strength: f32,
    pub upload_budget_per_frame: usize,
    pub max_cached_regions: usize,
    pub max_loaded_chunks: usize,
}

impl GraphicsQuality {
    pub const ALL: [Self; 4] = [Self::Low, Self::Medium, Self::High, Self::Max];

    #[inline]
    pub fn as_index(self) -> usize {
        self as usize
    }

    #[inline]
    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::Low,
            1 => Self::Medium,
            2 => Self::High,
            _ => Self::Max,
        }
    }

    #[inline]
    pub fn from_str_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "low" => Some(Self::Low),
            "medium" | "med" => Some(Self::Medium),
            "high" => Some(Self::High),
            "max" | "ultra" => Some(Self::Max),
            _ => None,
        }
    }

    #[inline]
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Max => "Max",
        }
    }

    pub fn profile(self) -> QualityProfile {
        match self {
            Self::Low => QualityProfile {
                preset: self,
                default_render_distance: 6,
                max_render_distance: 64,
                cloud_steps: 4,
                cloud_distance: 820.0,
                water_quality: 0,
                ao_strength: 0.72,
                upload_budget_per_frame: 4,
                max_cached_regions: 24,
                max_loaded_chunks: 14000,
            },
            Self::Medium => QualityProfile {
                preset: self,
                default_render_distance: 10,
                max_render_distance: 64,
                cloud_steps: 9,
                cloud_distance: 1040.0,
                water_quality: 1,
                ao_strength: 0.88,
                upload_budget_per_frame: 6,
                max_cached_regions: 48,
                max_loaded_chunks: 14000,
            },
            Self::High => QualityProfile {
                preset: self,
                default_render_distance: 14,
                max_render_distance: 64,
                cloud_steps: 14,
                cloud_distance: 1320.0,
                water_quality: 2,
                ao_strength: 1.0,
                upload_budget_per_frame: 8,
                max_cached_regions: 64,
                max_loaded_chunks: 14000,
            },
            Self::Max => QualityProfile {
                preset: self,
                default_render_distance: 18,
                max_render_distance: 64,
                cloud_steps: 22,
                cloud_distance: 1620.0,
                water_quality: 3,
                ao_strength: 1.0,
                upload_budget_per_frame: 10,
                max_cached_regions: 96,
                max_loaded_chunks: 14000,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_profiles_scale_monotonically() {
        let low = GraphicsQuality::Low.profile();
        let med = GraphicsQuality::Medium.profile();
        let high = GraphicsQuality::High.profile();
        let max = GraphicsQuality::Max.profile();
        assert!(low.cloud_steps < med.cloud_steps && med.cloud_steps < high.cloud_steps && high.cloud_steps < max.cloud_steps);
        assert!(low.default_render_distance < med.default_render_distance);
        assert!(high.default_render_distance < max.default_render_distance);
        assert_eq!(GraphicsQuality::from_str_name("Ultra"), Some(GraphicsQuality::Max));
    }
}
