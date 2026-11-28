//! Climate suitability constraints shared across landforms, deposits, flora patches, and trees.

#![allow(dead_code)]

#[derive(Clone, Copy, Debug)]
pub struct ClimateConstraints {
    pub min_temp: f32,
    pub max_temp: f32,
    pub min_rain: f32,
    pub max_rain: f32,
    pub min_forest: f32,
    pub max_forest: f32,
    pub min_shrub: f32,
    pub max_shrub: f32,
    pub min_fert: f32,
    pub max_fert: f32,
    pub min_y: f32,
    pub max_y: f32,
}

impl Default for ClimateConstraints {
    fn default() -> Self {
        Self {
            min_temp: -30.0,
            max_temp: 40.0,
            min_rain: 0.0,
            max_rain: 1.0,
            min_forest: 0.0,
            max_forest: 1.0,
            min_shrub: 0.0,
            max_shrub: 1.0,
            min_fert: 0.0,
            max_fert: 1.0,
            min_y: -0.3,
            max_y: 1.0,
        }
    }
}

impl ClimateConstraints {
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn matches(
        &self,
        temp_c: f32,
        rain_rel: f32,
        forest_rel: f32,
        shrub_rel: f32,
        fertility_rel: f32,
        sealevel_dist_rel: f32,
    ) -> bool {
        temp_c >= self.min_temp
            && temp_c <= self.max_temp
            && rain_rel >= self.min_rain
            && rain_rel <= self.max_rain
            && forest_rel >= self.min_forest
            && forest_rel <= self.max_forest
            && shrub_rel >= self.min_shrub
            && shrub_rel <= self.max_shrub
            && fertility_rel >= self.min_fert
            && fertility_rel <= self.max_fert
            && sealevel_dist_rel >= self.min_y
            && sealevel_dist_rel <= self.max_y
    }
}
