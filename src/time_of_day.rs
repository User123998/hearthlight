#![allow(dead_code)]

use crate::maths::{lerp, smoothstep, Vec3};
use std::f32::consts::TAU;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DayPhase {
    Sunrise,
    Morning,
    Midday,
    Sunset,
    EveningDusk,
    MoonlitNight,
    Midnight,
}

impl DayPhase {
    pub fn name(self) -> &'static str {
        match self {
            DayPhase::Sunrise => "Sunrise",
            DayPhase::Morning => "Morning",
            DayPhase::Midday => "Midday",
            DayPhase::Sunset => "Sunset",
            DayPhase::EveningDusk => "Evening/Dusk",
            DayPhase::MoonlitNight => "Moonlit Night",
            DayPhase::Midnight => "Midnight",
        }
    }

    pub fn preset_time(index_1_to_7: u8) -> Option<f32> {
        match index_1_to_7 {
            1 => Some(5.75 / 24.0),  // 05:45 Sunrise
            2 => Some(8.50 / 24.0),  // 08:30 Morning
            3 => Some(12.50 / 24.0), // 12:30 Midday
            4 => Some(18.25 / 24.0), // 18:15 Sunset
            5 => Some(19.75 / 24.0), // 19:45 Evening/Dusk
            6 => Some(21.50 / 24.0), // 21:30 Moonlit Night
            7 => Some(0.00 / 24.0),  // 00:00 Midnight
            _ => None,
        }
    }
}

#[derive(Copy, Clone, Debug)]
pub struct AtmosphereState {
    pub time_norm: f32,
    pub phase: DayPhase,
    pub sun_dir: Vec3,
    pub sun_color: Vec3,
    pub sun_intensity: f32,
    pub moon_dir: Vec3,
    pub moon_color: Vec3,
    pub moon_intensity: f32,
    pub sky_zenith: Vec3,
    pub sky_horizon: Vec3,
    pub sun_glow_color: Vec3,
    pub ambient_sky: Vec3,
    pub ambient_ground: Vec3,
    pub ambient_intensity: f32,
    pub fog_density: f32,
    pub star_visibility: f32,
    pub purkinje_factor: f32,
    pub mie_g: f32,
    pub mie_strength: f32,
    pub cloud_lit: Vec3,
    pub cloud_shadow: Vec3,
    pub cloud_silver: Vec3,
    pub grade_tint: Vec3,
    pub exposure: f32,
}

#[derive(Copy, Clone)]
struct Keyframe {
    t: f32,
    sky_zenith: Vec3,
    sky_horizon: Vec3,
    sun_color: Vec3,
    sun_glow: Vec3,
    sun_int: f32,
    moon_color: Vec3,
    moon_int: f32,
    amb_sky: Vec3,
    amb_ground: Vec3,
    amb_int: f32,
    fog_density: f32,
    star_vis: f32,
    purkinje: f32,
    mie_g: f32,
    mie_strength: f32,
    cloud_lit: Vec3,
    cloud_shadow: Vec3,
    cloud_silver: Vec3,
    grade_tint: Vec3,
    exposure: f32,
}

const KEYFRAMES: [Keyframe; 8] = [
    // 00:00 Midnight
    Keyframe {
        t: 0.000,
        sky_zenith: Vec3::new(0.005, 0.011, 0.036),
        sky_horizon: Vec3::new(0.018, 0.036, 0.082),
        sun_color: Vec3::new(0.0, 0.0, 0.0),
        sun_glow: Vec3::new(0.02, 0.04, 0.09),
        sun_int: 0.0,
        moon_color: Vec3::new(0.55, 0.72, 1.00),
        moon_int: 0.45,
        amb_sky: Vec3::new(0.06, 0.11, 0.24),
        amb_ground: Vec3::new(0.025, 0.045, 0.085),
        amb_int: 0.22,
        fog_density: 0.00042,
        star_vis: 1.0,
        purkinje: 0.85,
        mie_g: 0.76,
        mie_strength: 0.18,
        cloud_lit: Vec3::new(0.14, 0.22, 0.40),
        cloud_shadow: Vec3::new(0.02, 0.035, 0.075),
        cloud_silver: Vec3::new(0.45, 0.62, 0.92),
        grade_tint: Vec3::new(0.92, 0.96, 1.06),
        exposure: 1.12,
    },
    // 04:45 Pre-dawn twilight
    Keyframe {
        t: 0.198,
        sky_zenith: Vec3::new(0.014, 0.026, 0.095),
        sky_horizon: Vec3::new(0.16, 0.09, 0.18),
        sun_color: Vec3::new(0.95, 0.42, 0.18),
        sun_glow: Vec3::new(0.58, 0.22, 0.20),
        sun_int: 0.12,
        moon_color: Vec3::new(0.55, 0.72, 1.00),
        moon_int: 0.20,
        amb_sky: Vec3::new(0.12, 0.15, 0.30),
        amb_ground: Vec3::new(0.05, 0.04, 0.07),
        amb_int: 0.28,
        fog_density: 0.00050,
        star_vis: 0.55,
        purkinje: 0.45,
        mie_g: 0.80,
        mie_strength: 0.38,
        cloud_lit: Vec3::new(0.52, 0.28, 0.36),
        cloud_shadow: Vec3::new(0.07, 0.07, 0.15),
        cloud_silver: Vec3::new(0.88, 0.46, 0.34),
        grade_tint: Vec3::new(1.01, 0.97, 1.02),
        exposure: 1.06,
    },
    // 05:45 Sunrise (rose-gold & peach)
    Keyframe {
        t: 0.240,
        sky_zenith: Vec3::new(0.045, 0.13, 0.46),
        sky_horizon: Vec3::new(0.88, 0.42, 0.22),
        sun_color: Vec3::new(1.00, 0.54, 0.24),
        sun_glow: Vec3::new(1.05, 0.46, 0.18),
        sun_int: 1.85,
        moon_color: Vec3::new(0.55, 0.68, 0.92),
        moon_int: 0.0,
        amb_sky: Vec3::new(0.32, 0.38, 0.64),
        amb_ground: Vec3::new(0.24, 0.14, 0.09),
        amb_int: 0.48,
        fog_density: 0.00048,
        star_vis: 0.04,
        purkinje: 0.0,
        mie_g: 0.84,
        mie_strength: 0.48,
        cloud_lit: Vec3::new(1.05, 0.62, 0.40),
        cloud_shadow: Vec3::new(0.20, 0.18, 0.30),
        cloud_silver: Vec3::new(1.35, 0.78, 0.40),
        grade_tint: Vec3::new(1.04, 0.99, 0.95),
        exposure: 0.98,
    },
    // 08:30 Morning (cozy warm sun, crisp cobalt sky, clear air)
    Keyframe {
        t: 0.354,
        sky_zenith: Vec3::new(0.028, 0.14, 0.60),
        sky_horizon: Vec3::new(0.16, 0.40, 0.82),
        sun_color: Vec3::new(1.00, 0.91, 0.74),
        sun_glow: Vec3::new(0.95, 0.78, 0.50),
        sun_int: 2.00,
        moon_color: Vec3::ZERO,
        moon_int: 0.0,
        amb_sky: Vec3::new(0.30, 0.50, 0.86),
        amb_ground: Vec3::new(0.19, 0.17, 0.11),
        amb_int: 0.44,
        fog_density: 0.00022,
        star_vis: 0.0,
        purkinje: 0.0,
        mie_g: 0.78,
        mie_strength: 0.16,
        cloud_lit: Vec3::new(1.06, 1.02, 0.95),
        cloud_shadow: Vec3::new(0.28, 0.35, 0.48),
        cloud_silver: Vec3::new(1.22, 1.10, 0.90),
        grade_tint: Vec3::new(1.02, 1.00, 0.97),
        exposure: 0.92,
    },
    // 12:30 Midday (deep clear azure zenith, rich sunlit contrast)
    Keyframe {
        t: 0.521,
        sky_zenith: Vec3::new(0.024, 0.125, 0.64),
        sky_horizon: Vec3::new(0.14, 0.38, 0.84),
        sun_color: Vec3::new(1.00, 0.95, 0.86),
        sun_glow: Vec3::new(0.92, 0.86, 0.72),
        sun_int: 2.20,
        moon_color: Vec3::ZERO,
        moon_int: 0.0,
        amb_sky: Vec3::new(0.32, 0.54, 0.92),
        amb_ground: Vec3::new(0.20, 0.19, 0.14),
        amb_int: 0.46,
        fog_density: 0.00018,
        star_vis: 0.0,
        purkinje: 0.0,
        mie_g: 0.76,
        mie_strength: 0.12,
        cloud_lit: Vec3::new(1.08, 1.06, 1.02),
        cloud_shadow: Vec3::new(0.30, 0.36, 0.50),
        cloud_silver: Vec3::new(1.24, 1.20, 1.12),
        grade_tint: Vec3::new(1.00, 0.99, 0.98),
        exposure: 0.90,
    },
    // 18:15 Golden-Hour Sunset (rich amber, tangerine, rose-gold)
    Keyframe {
        t: 0.760,
        sky_zenith: Vec3::new(0.048, 0.11, 0.42),
        sky_horizon: Vec3::new(0.95, 0.36, 0.14),
        sun_color: Vec3::new(1.00, 0.48, 0.16),
        sun_glow: Vec3::new(1.12, 0.44, 0.14),
        sun_int: 1.95,
        moon_color: Vec3::new(0.58, 0.72, 0.96),
        moon_int: 0.0,
        amb_sky: Vec3::new(0.34, 0.32, 0.58),
        amb_ground: Vec3::new(0.26, 0.13, 0.08),
        amb_int: 0.46,
        fog_density: 0.00046,
        star_vis: 0.05,
        purkinje: 0.0,
        mie_g: 0.85,
        mie_strength: 0.52,
        cloud_lit: Vec3::new(1.10, 0.56, 0.32),
        cloud_shadow: Vec3::new(0.18, 0.15, 0.26),
        cloud_silver: Vec3::new(1.40, 0.72, 0.30),
        grade_tint: Vec3::new(1.05, 0.98, 0.92),
        exposure: 0.98,
    },
    // 19:45 Evening / Dusk (twilight indigo-violet + amber band)
    Keyframe {
        t: 0.823,
        sky_zenith: Vec3::new(0.016, 0.026, 0.105),
        sky_horizon: Vec3::new(0.30, 0.12, 0.24),
        sun_color: Vec3::new(0.85, 0.30, 0.14),
        sun_glow: Vec3::new(0.68, 0.24, 0.22),
        sun_int: 0.12,
        moon_color: Vec3::new(0.55, 0.72, 1.00),
        moon_int: 0.34,
        amb_sky: Vec3::new(0.14, 0.16, 0.34),
        amb_ground: Vec3::new(0.06, 0.05, 0.09),
        amb_int: 0.30,
        fog_density: 0.00044,
        star_vis: 0.62,
        purkinje: 0.50,
        mie_g: 0.80,
        mie_strength: 0.34,
        cloud_lit: Vec3::new(0.46, 0.24, 0.36),
        cloud_shadow: Vec3::new(0.06, 0.06, 0.14),
        cloud_silver: Vec3::new(0.80, 0.42, 0.38),
        grade_tint: Vec3::new(0.98, 0.96, 1.05),
        exposure: 1.05,
    },
    // 21:30 Moonlit Night (Purkinje silver-blue)
    Keyframe {
        t: 0.896,
        sky_zenith: Vec3::new(0.005, 0.012, 0.040),
        sky_horizon: Vec3::new(0.020, 0.042, 0.095),
        sun_color: Vec3::ZERO,
        sun_glow: Vec3::new(0.03, 0.05, 0.12),
        sun_int: 0.0,
        moon_color: Vec3::new(0.58, 0.75, 1.00),
        moon_int: 0.55,
        amb_sky: Vec3::new(0.08, 0.13, 0.26),
        amb_ground: Vec3::new(0.035, 0.055, 0.095),
        amb_int: 0.25,
        fog_density: 0.00040,
        star_vis: 0.96,
        purkinje: 0.82,
        mie_g: 0.76,
        mie_strength: 0.20,
        cloud_lit: Vec3::new(0.16, 0.25, 0.44),
        cloud_shadow: Vec3::new(0.025, 0.045, 0.09),
        cloud_silver: Vec3::new(0.52, 0.70, 0.98),
        grade_tint: Vec3::new(0.93, 0.97, 1.06),
        exposure: 1.12,
    },
];

pub fn evaluate_atmosphere(mut time_norm: f32) -> AtmosphereState {
    time_norm = time_norm.rem_euclid(1.0);

    // Find cyclic keyframe bracket [k0, k1]
    let n = KEYFRAMES.len();
    let mut idx0 = n - 1;
    let mut idx1 = 0;
    for i in 0..n {
        let next = (i + 1) % n;
        let t0 = KEYFRAMES[i].t;
        let t1 = if next == 0 { 1.0 } else { KEYFRAMES[next].t };
        if time_norm >= t0 && time_norm < t1 {
            idx0 = i;
            idx1 = next;
            break;
        }
    }

    let k0 = KEYFRAMES[idx0];
    let k1 = KEYFRAMES[idx1];
    let t0 = k0.t;
    let t1 = if idx1 == 0 { 1.0 } else { k1.t };
    let span = (t1 - t0).max(1e-5);
    let raw_alpha = ((time_norm - t0) / span).clamp(0.0, 1.0);
    let a = smoothstep(0.0, 1.0, raw_alpha);

    // Orbital sun & moon trajectories:
    // sun_phase = 0 at 12:00 midday, +/- PI at midnight.
    let sun_phase = (time_norm - 0.5) * TAU;
    let raw_sun_y = sun_phase.cos() + 0.085;
    let raw_sun_x = -sun_phase.sin();
    let sun_dir = Vec3::new(raw_sun_x * 0.92, raw_sun_y, 0.39).normalize();

    let moon_phase = sun_phase + std::f32::consts::PI + 0.18;
    let raw_moon_y = moon_phase.cos() + 0.12;
    let raw_moon_x = -moon_phase.sin();
    let moon_dir = Vec3::new(raw_moon_x * 0.90, raw_moon_y, -0.42).normalize();

    let phase = classify_phase(time_norm);

    AtmosphereState {
        time_norm,
        phase,
        sun_dir,
        sun_color: k0.sun_color.lerp(k1.sun_color, a),
        sun_intensity: lerp(k0.sun_int, k1.sun_int, a),
        moon_dir,
        moon_color: k0.moon_color.lerp(k1.moon_color, a),
        moon_intensity: lerp(k0.moon_int, k1.moon_int, a),
        sky_zenith: k0.sky_zenith.lerp(k1.sky_zenith, a),
        sky_horizon: k0.sky_horizon.lerp(k1.sky_horizon, a),
        sun_glow_color: k0.sun_glow.lerp(k1.sun_glow, a),
        ambient_sky: k0.amb_sky.lerp(k1.amb_sky, a),
        ambient_ground: k0.amb_ground.lerp(k1.amb_ground, a),
        ambient_intensity: lerp(k0.amb_int, k1.amb_int, a),
        fog_density: lerp(k0.fog_density, k1.fog_density, a),
        star_visibility: lerp(k0.star_vis, k1.star_vis, a),
        purkinje_factor: lerp(k0.purkinje, k1.purkinje, a),
        mie_g: lerp(k0.mie_g, k1.mie_g, a),
        mie_strength: lerp(k0.mie_strength, k1.mie_strength, a),
        cloud_lit: k0.cloud_lit.lerp(k1.cloud_lit, a),
        cloud_shadow: k0.cloud_shadow.lerp(k1.cloud_shadow, a),
        cloud_silver: k0.cloud_silver.lerp(k1.cloud_silver, a),
        grade_tint: k0.grade_tint.lerp(k1.grade_tint, a),
        exposure: lerp(k0.exposure, k1.exposure, a),
    }
}

pub fn format_clock(time_norm: f32) -> (u32, u32) {
    let total_minutes = (time_norm.rem_euclid(1.0) * 1440.0).floor() as u32 % 1440;
    (total_minutes / 60, total_minutes % 60)
}

fn classify_phase(t: f32) -> DayPhase {
    let h = t.rem_euclid(1.0) * 24.0;
    if h >= 5.0 && h < 7.0 {
        DayPhase::Sunrise
    } else if h >= 7.0 && h < 10.5 {
        DayPhase::Morning
    } else if h >= 10.5 && h < 16.5 {
        DayPhase::Midday
    } else if h >= 16.5 && h < 19.0 {
        DayPhase::Sunset
    } else if h >= 19.0 && h < 20.5 {
        DayPhase::EveningDusk
    } else if h >= 20.5 && h < 23.0 {
        DayPhase::MoonlitNight
    } else {
        DayPhase::Midnight
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_phases_and_midnight_wrap_are_continuous() {
        let presets = [
            (1, DayPhase::Sunrise),
            (2, DayPhase::Morning),
            (3, DayPhase::Midday),
            (4, DayPhase::Sunset),
            (5, DayPhase::EveningDusk),
            (6, DayPhase::MoonlitNight),
            (7, DayPhase::Midnight),
        ];
        for (idx, expected) in presets {
            let t = DayPhase::preset_time(idx).unwrap();
            let a = evaluate_atmosphere(t);
            assert_eq!(a.phase, expected);
            assert!(a.sun_dir.length() > 0.99);
            assert!(a.moon_dir.length() > 0.99);
        }

        let before_mid = evaluate_atmosphere(0.999);
        let at_mid = evaluate_atmosphere(0.0);
        assert!((before_mid.sky_zenith.z - at_mid.sky_zenith.z).abs() < 0.01);
        assert!((before_mid.moon_intensity - at_mid.moon_intensity).abs() < 0.01);
    }
}
