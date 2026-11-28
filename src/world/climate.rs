//! Continuous climate curve equations (temperature lapse rate, altitude rainfall,
//! edaphic fertility, and foliage/grass chromatic tinting).

#![allow(dead_code)]

use super::config::world_gen::{SEA_LEVEL, TEMPERATURE_SCALE_CONVERSION};
use crate::maths::{clamp_f32, clamp_i32, lerp};

pub struct Climate;

impl Climate {
    pub const SEA_LEVEL: i32 = SEA_LEVEL;

    #[inline]
    pub fn descale_temperature(temperature: f32) -> i32 {
        clamp_i32(((temperature + 20.0) * TEMPERATURE_SCALE_CONVERSION) as i32, 0, 255)
    }

    #[inline]
    pub fn get_rainfall(rainfall: i32, y: i32) -> i32 {
        clamp_i32(
            rainfall + (y - Self::SEA_LEVEL) / 2 + 5 * clamp_i32(8 + Self::SEA_LEVEL - y, 0, 8),
            0,
            255,
        )
    }

    #[inline]
    pub fn get_scaled_adjusted_temperature(unscaled_temp: i32, dist_to_sealevel: i32) -> i32 {
        let v = (((unscaled_temp as f32) - (dist_to_sealevel as f32) / 1.5)
            / TEMPERATURE_SCALE_CONVERSION) as i32
            - 20;
        clamp_i32(v, -20, 40)
    }

    #[inline]
    pub fn get_scaled_adjusted_temperature_float(unscaled_temp: i32, dist_to_sealevel: i32) -> f32 {
        clamp_f32(
            ((unscaled_temp as f32) - (dist_to_sealevel as f32) / 1.5)
                / TEMPERATURE_SCALE_CONVERSION
                - 20.0,
            -20.0,
            40.0,
        )
    }

    #[inline]
    pub fn get_adjusted_temperature(unscaled_temp: i32, dist_to_sealevel: i32) -> i32 {
        clamp_i32(
            ((unscaled_temp as f32) - (dist_to_sealevel as f32) / 1.5) as i32,
            0,
            255,
        )
    }

    #[inline]
    pub fn get_fertility(rain: i32, scaled_temp: f32, pos_y_rel: f32) -> i32 {
        let f = (255.0f32).min(
            (rain as f32) * 0.5
                + ((rain * Self::descale_temperature(scaled_temp)) as f32 / 512.0).max(0.0),
        );
        let weight = 1.0 - ((80.0 - f) / 80.0).max(0.0);
        (f - (50.0 * (pos_y_rel - 0.5)).max(0.0) * weight).max(0.0) as i32
    }

    #[inline]
    pub fn get_fertility_from_unscaled_temp(rain: i32, temp: i32, pos_y_rel: f32) -> i32 {
        let f = (255.0f32).min((rain as f32) * 0.5 + ((rain * temp) as f32 / 512.0).max(0.0));
        let weight = 1.0 - ((80.0 - f) / 80.0).max(0.0);
        (f - (50.0 * (pos_y_rel - 0.5)).max(0.0) * weight).max(0.0) as i32
    }
}

/// Smooth continuous grass and canopy tint derived from temperature, rainfall, and maritime proximity.
#[inline]
pub fn climate_foliage_tint(temp_c: f32, rain_rel: f32, is_ocean: bool) -> (u8, u8, u8) {
    let warm = clamp_f32((temp_c + 8.0) / 36.0, 0.0, 1.0);
    let moist = clamp_f32(rain_rel, 0.0, 1.0);

    let dry_r = lerp(124.0, 162.0, warm);
    let dry_g = lerp(132.0, 144.0, warm);
    let dry_b = lerp(108.0, 68.0, warm);

    let wet_r = lerp(70.0, 82.0, warm);
    let wet_g = lerp(122.0, 148.0, warm);
    let wet_b = lerp(76.0, 52.0, warm);

    let mut r = lerp(dry_r, wet_r, moist);
    let mut g = lerp(dry_g, wet_g, moist);
    let mut b = lerp(dry_b, wet_b, moist);

    if is_ocean {
        r = lerp(r, 88.0, 0.30);
        g = lerp(g, 128.0, 0.30);
        b = lerp(b, 74.0, 0.30);
    }

    (
        clamp_f32(r, 40.0, 200.0) as u8,
        clamp_f32(g, 70.0, 190.0) as u8,
        clamp_f32(b, 35.0, 160.0) as u8,
    )
}
