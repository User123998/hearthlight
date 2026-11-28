use std::sync::OnceLock;

pub const PI: f32 = std::f32::consts::PI;
pub const TAU: f32 = std::f32::consts::TAU;
pub const PI_F64: f64 = std::f64::consts::PI;
pub const TAU_F64: f64 = std::f64::consts::TAU;
pub const DEG2RAD: f32 = PI / 180.0;
pub const RAD2DEG: f32 = 180.0 / PI;

const SIN_BITS: usize = 12;
const SIN_MASK: usize = (1 << SIN_BITS) - 1;
const SIN_COUNT: usize = SIN_MASK + 1;
const RAD_TO_INDEX: f32 = (SIN_COUNT as f32) / TAU;
const DEG_TO_INDEX: f32 = (SIN_COUNT as f32) / 360.0;

struct TrigLut {
    sin: [f32; SIN_COUNT],
    cos: [f32; SIN_COUNT],
}

fn trig_lut() -> &'static TrigLut {
    static LUT: OnceLock<TrigLut> = OnceLock::new();
    LUT.get_or_init(|| {
        let mut sin = [0.0f32; SIN_COUNT];
        let mut cos = [0.0f32; SIN_COUNT];
        for i in 0..SIN_COUNT {
            let angle = ((i as f32 + 0.5) / (SIN_COUNT as f32)) * TAU;
            sin[i] = angle.sin();
            cos[i] = angle.cos();
        }
        let mut deg = 0;
        while deg < 360 {
            let idx = ((deg as f32 * DEG_TO_INDEX) as i32 as usize) & SIN_MASK;
            let rad = (deg as f64) * PI_F64 / 180.0;
            sin[idx] = rad.sin() as f32;
            cos[idx] = rad.cos() as f32;
            deg += 90;
        }
        TrigLut { sin, cos }
    })
}

#[inline]
pub fn fast_sin(rad: f32) -> f32 {
    let idx = ((rad * RAD_TO_INDEX) as i32 as usize) & SIN_MASK;
    trig_lut().sin[idx]
}

#[inline]
pub fn fast_cos(rad: f32) -> f32 {
    let idx = ((rad * RAD_TO_INDEX) as i32 as usize) & SIN_MASK;
    trig_lut().cos[idx]
}

#[inline]
pub fn fast_sin_deg(deg: f32) -> f32 {
    let idx = ((deg * DEG_TO_INDEX) as i32 as usize) & SIN_MASK;
    trig_lut().sin[idx]
}

#[inline]
pub fn fast_cos_deg(deg: f32) -> f32 {
    let idx = ((deg * DEG_TO_INDEX) as i32 as usize) & SIN_MASK;
    trig_lut().cos[idx]
}

#[inline]
pub fn clamp_f32(val: f32, min: f32, max: f32) -> f32 {
    if val < min {
        min
    } else if val > max {
        max
    } else {
        val
    }
}

#[inline]
pub fn clamp_f64(val: f64, min: f64, max: f64) -> f64 {
    if val < min {
        min
    } else if val > max {
        max
    } else {
        val
    }
}

#[inline]
pub fn clamp_i32(val: i32, min: i32, max: i32) -> i32 {
    if val < min {
        min
    } else if val > max {
        max
    } else {
        val
    }
}

#[inline]
pub fn floor_to_int(x: f64) -> i32 {
    x.floor() as i32
}

#[inline]
pub fn positive_mod(x: i32, m: i32) -> i32 {
    x.rem_euclid(m)
}

#[inline]
pub fn mix_f32(v0: f32, v1: f32, t: f32) -> f32 {
    v0 + (v1 - v0) * t
}

#[inline]
pub fn mix_f64(v0: f64, v1: f64, t: f64) -> f64 {
    v0 + (v1 - v0) * t
}

#[inline]
pub fn smoothstep_unit(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

#[inline]
pub fn smoothstep_unit_f64(x: f64) -> f64 {
    x * x * (3.0 - 2.0 * x)
}

#[inline]
pub fn smootherstep_f32(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = clamp_f32((x - edge0) / (edge1 - edge0), 0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
pub fn serp_f32(v0: f32, v1: f32, t: f32) -> f32 {
    let s = smoothstep_unit(t);
    v0 + (v1 - v0) * s
}

#[inline]
pub fn bi_lerp_f32(
    top_left: f32,
    top_right: f32,
    bot_left: f32,
    bot_right: f32,
    x: f32,
    z: f32,
) -> f32 {
    let top = top_left + (top_right - top_left) * x;
    let bot = bot_left + (bot_right - bot_left) * x;
    top + (bot - top) * z
}

#[inline]
pub fn bi_lerp_f64(
    top_left: f64,
    top_right: f64,
    bot_left: f64,
    bot_right: f64,
    x: f64,
    z: f64,
) -> f64 {
    let top = top_left + (top_right - top_left) * x;
    let bot = bot_left + (bot_right - bot_left) * x;
    top + (bot - top) * z
}

#[inline]
fn bi_lerp_and_mask(
    left_top: i32,
    right_top: i32,
    left_bottom: i32,
    right_bottom: i32,
    lx: f32,
    ly: f32,
    mask: i32,
) -> i32 {
    let top = (left_top & mask) as f32 + (((right_top & mask) - (left_top & mask)) as f32) * lx;
    let bot =
        (left_bottom & mask) as f32 + (((right_bottom & mask) - (left_bottom & mask)) as f32) * lx;
    ((top + (bot - top) * ly) as i32) & mask
}

#[inline]
pub fn bi_lerp_rgb_color(
    lx: f32,
    ly: f32,
    left_top: i32,
    right_top: i32,
    left_bottom: i32,
    right_bottom: i32,
) -> i32 {
    bi_lerp_and_mask(left_top, right_top, left_bottom, right_bottom, lx, ly, 0x0000_00FF)
        + bi_lerp_and_mask(left_top, right_top, left_bottom, right_bottom, lx, ly, 0x0000_FF00)
        + bi_lerp_and_mask(left_top, right_top, left_bottom, right_bottom, lx, ly, 0x00FF_0000)
}

#[inline]
pub fn bi_serp_rgb_color(
    lx: f32,
    ly: f32,
    left_top: i32,
    right_top: i32,
    left_bottom: i32,
    right_bottom: i32,
) -> i32 {
    bi_lerp_rgb_color(
        smoothstep_unit(lx),
        smoothstep_unit(ly),
        left_top,
        right_top,
        left_bottom,
        right_bottom,
    )
}

#[inline]
pub fn smooth_min_f32(a: f32, b: f32, smoothing_factor: f32) -> f32 {
    if smoothing_factor <= 0.0 {
        return a.min(b);
    }
    let falloff = (smoothing_factor - (a - b).abs()).max(0.0) / smoothing_factor;
    a.min(b) - falloff * falloff * smoothing_factor * 0.25
}

#[inline]
pub fn smooth_max_f32(a: f32, b: f32, smoothing_factor: f32) -> f32 {
    if smoothing_factor <= 0.0 {
        return a.max(b);
    }
    let falloff = (smoothing_factor - (a - b).abs()).max(0.0) / smoothing_factor;
    a.max(b) + falloff * falloff * smoothing_factor * 0.25
}

#[inline]
pub fn smooth_min_f64(a: f64, b: f64, smoothing_factor: f64) -> f64 {
    if smoothing_factor <= 0.0 {
        return a.min(b);
    }
    let falloff = (smoothing_factor - (a - b).abs()).max(0.0) / smoothing_factor;
    a.min(b) - falloff * falloff * smoothing_factor * 0.25
}

#[inline]
pub fn smooth_max_f64(a: f64, b: f64, smoothing_factor: f64) -> f64 {
    if smoothing_factor <= 0.0 {
        return a.max(b);
    }
    let falloff = (smoothing_factor - (a - b).abs()).max(0.0) / smoothing_factor;
    a.max(b) + falloff * falloff * smoothing_factor * 0.25
}

#[inline]
fn fmix32(mut h: u32) -> u32 {
    h = (h ^ (h >> 16)).wrapping_mul(2246822507);
    h = (h ^ (h >> 13)).wrapping_mul(3266489909);
    h ^ (h >> 16)
}

#[inline]
pub fn murmur_hash3(x: i32, y: i32, z: i32) -> i32 {
    const C1: u32 = 0xCC9E_2D51; // -862048943 as i32
    const C2: u32 = 0x1B87_3593; // 461845907
    const ADD: u32 = 0xE654_6B64; // -430675100 as i32

    let kx = ((x as u32).wrapping_mul(C1)).rotate_left(15).wrapping_mul(C2);
    let mut h = (0x90u32 ^ kx).rotate_left(13).wrapping_mul(5).wrapping_add(ADD);

    let ky = ((y as u32).wrapping_mul(C1)).rotate_left(15).wrapping_mul(C2);
    h = (h ^ ky).rotate_left(13).wrapping_mul(5).wrapping_add(ADD);

    let kz = ((z as u32).wrapping_mul(C1)).rotate_left(15).wrapping_mul(C2);
    h = (h ^ kz).rotate_left(13).wrapping_mul(5).wrapping_add(ADD);

    fmix32(h ^ 3) as i32
}

#[inline]
pub fn murmur_hash3_mod(x: i32, y: i32, z: i32, modulus: i32) -> i32 {
    positive_mod(murmur_hash3(x, y, z), modulus)
}
