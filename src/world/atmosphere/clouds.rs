//! Layered toroidal 3D cumulus generator powered by multi-octave OpenSimplex noise.
//! Builds a periodic 160x20x160 voxel cumulus cloud deck (1680m tile span) with
//! flat convective bases, multi-lobe cauliflower turrets, isolated wisps, and 3D ambient occlusion.
#![allow(dead_code)]

use crate::maths::noise::SimplexNoise;
use crate::maths::{smoothstep, LcgRandom};

pub const CLOUD_NX: usize = 160;
pub const CLOUD_NY: usize = 20;
pub const CLOUD_NZ: usize = 160;
pub const CLOUD_VOX_XZ: f32 = 10.5;
pub const CLOUD_VOX_Y: f32 = 5.2;
pub const CLOUD_TILE_SPAN: f32 = CLOUD_NX as f32 * CLOUD_VOX_XZ; // 1680.0 m
pub const CLOUD_BASE_Y: f32 = 262.0;

pub struct CloudMeshData {
    pub verts: Vec<[u32; 2]>,
    pub indices: Vec<u32>,
}

struct FaceSpec {
    normal: [i32; 3],
    t1: [i32; 3],
    t2: [i32; 3],
    corners: [([i32; 3], i32, i32); 4],
}

const FACES: [FaceSpec; 6] = [
    FaceSpec {
        normal: [1, 0, 0],
        t1: [0, 0, -1],
        t2: [0, 1, 0],
        corners: [
            ([1, 0, 1], -1, -1),
            ([1, 0, 0], 1, -1),
            ([1, 1, 0], 1, 1),
            ([1, 1, 1], -1, 1),
        ],
    },
    FaceSpec {
        normal: [-1, 0, 0],
        t1: [0, 0, 1],
        t2: [0, 1, 0],
        corners: [
            ([0, 0, 0], -1, -1),
            ([0, 0, 1], 1, -1),
            ([0, 1, 1], 1, 1),
            ([0, 1, 0], -1, 1),
        ],
    },
    FaceSpec {
        normal: [0, 1, 0],
        t1: [1, 0, 0],
        t2: [0, 0, -1],
        corners: [
            ([0, 1, 1], -1, -1),
            ([1, 1, 1], 1, -1),
            ([1, 1, 0], 1, 1),
            ([0, 1, 0], -1, 1),
        ],
    },
    FaceSpec {
        normal: [0, -1, 0],
        t1: [1, 0, 0],
        t2: [0, 0, 1],
        corners: [
            ([0, 0, 0], -1, -1),
            ([1, 0, 0], 1, -1),
            ([1, 0, 1], 1, 1),
            ([0, 0, 1], -1, 1),
        ],
    },
    FaceSpec {
        normal: [0, 0, 1],
        t1: [1, 0, 0],
        t2: [0, 1, 0],
        corners: [
            ([0, 0, 1], -1, -1),
            ([1, 0, 1], 1, -1),
            ([1, 1, 1], 1, 1),
            ([0, 1, 1], -1, 1),
        ],
    },
    FaceSpec {
        normal: [0, 0, -1],
        t1: [-1, 0, 0],
        t2: [0, 1, 0],
        corners: [
            ([1, 0, 0], -1, -1),
            ([0, 0, 0], 1, -1),
            ([0, 1, 0], 1, 1),
            ([1, 1, 0], -1, 1),
        ],
    },
];

#[derive(Clone, Copy)]
struct CloudLobe {
    cx: f32,
    cy: f32,
    cz: f32,
    rx: f32,
    ry: f32,
    rz: f32,
    strength: f32,
}

#[inline]
fn wrap_delta(d: f32, span: f32) -> f32 {
    let half = span * 0.5;
    let mut x = d % span;
    if x > half {
        x -= span;
    } else if x < -half {
        x += span;
    }
    x
}

fn periodic_simplex_2d(noise: &SimplexNoise, x: f64, z: f64, span: f64) -> f64 {
    let u = x / span;
    let v = z / span;
    let wu = (1.0 - u) * (1.0 - v);
    let w10 = u * (1.0 - v);
    let w01 = (1.0 - u) * v;
    let w11 = u * v;
    let norm = (wu * wu + w10 * w10 + w01 * w01 + w11 * w11).sqrt().max(0.25);

    let n00 = noise.noise_2d(x, z);
    let n10 = noise.noise_2d(x - span, z);
    let n01 = noise.noise_2d(x, z - span);
    let n11 = noise.noise_2d(x - span, z - span);
    (wu * n00 + w10 * n10 + w01 * n01 + w11 * n11) / norm
}

fn periodic_simplex_3d(noise: &SimplexNoise, x: f64, y: f64, z: f64, span: f64) -> f64 {
    let u = x / span;
    let v = z / span;
    let w00 = (1.0 - u) * (1.0 - v);
    let w10 = u * (1.0 - v);
    let w01 = (1.0 - u) * v;
    let w11 = u * v;
    let norm = (w00 * w00 + w10 * w10 + w01 * w01 + w11 * w11).sqrt().max(0.25);

    let n00 = noise.noise_3d(x, y, z);
    let n10 = noise.noise_3d(x - span, y, z);
    let n01 = noise.noise_3d(x, y, z - span);
    let n11 = noise.noise_3d(x - span, y, z - span);
    (w00 * n00 + w10 * n10 + w01 * n01 + w11 * n11) / norm
}

/// Generates a seamless periodic 160x20x160 3D voxelized cumulus cloud tile
/// with natural convective banks, flat bottoms, rounded towers, and soft wisps.
pub fn generate_simple_clouds_mesh(seed: u64) -> CloudMeshData {
    let mut rng = LcgRandom::new((seed ^ 0xC10D_5EED) as i64);
    let warp_x_noise = SimplexNoise::from_default_octaves(3, 0.018, 0.55, seed as i64 + 101);
    let warp_z_noise = SimplexNoise::from_default_octaves(3, 0.018, 0.55, seed as i64 + 202);
    let detail_3d = SimplexNoise::from_default_octaves(3, 0.065, 0.52, seed as i64 + 303);
    let puff_noise = SimplexNoise::from_default_octaves(2, 0.085, 0.50, seed as i64 + 404);

    let nx_f = CLOUD_NX as f32;
    let nz_f = CLOUD_NZ as f32;

    let mut lobes: Vec<CloudLobe> = Vec::with_capacity(220);

    for _ in 0..10 {
        let bank_x = rng.next_float() * nx_f;
        let bank_z = rng.next_float() * nz_f;
        let bank_scale = 0.78 + rng.next_float() * 0.55;
        let sub_count = 7 + rng.next_int_bounded(6);
        for si in 0..sub_count {
            let spread = if si == 0 { 2.0 } else { 14.0 * bank_scale };
            let ang = rng.next_float() * std::f32::consts::TAU;
            let dist = rng.next_float().sqrt() * spread;
            let lx = (bank_x + ang.cos() * dist).rem_euclid(nx_f);
            let lz = (bank_z + ang.sin() * dist).rem_euclid(nz_f);
            let is_core = si <= 2;
            let rx = (if is_core { 8.5 } else { 5.0 } + rng.next_float() * 5.8) * bank_scale;
            let rz = (if is_core { 8.5 } else { 5.0 } + rng.next_float() * 5.8) * bank_scale;
            let ry = if is_core {
                6.5 + rng.next_float() * 6.5
            } else {
                3.2 + rng.next_float() * 4.5
            };
            let cy = if is_core {
                3.0 + rng.next_float() * 2.5
            } else {
                1.8 + rng.next_float() * 3.0
            };
            lobes.push(CloudLobe {
                cx: lx,
                cy,
                cz: lz,
                rx,
                ry,
                rz,
                strength: if is_core { 1.15 } else { 0.96 },
            });
        }
    }

    for _ in 0..24 {
        let cx = rng.next_float() * nx_f;
        let cz = rng.next_float() * nz_f;
        let count = 2 + rng.next_int_bounded(4);
        for k in 0..count {
            let ox = if k == 0 { 0.0 } else { (rng.next_float() - 0.5) * 8.5 };
            let oz = if k == 0 { 0.0 } else { (rng.next_float() - 0.5) * 8.5 };
            lobes.push(CloudLobe {
                cx: (cx + ox).rem_euclid(nx_f),
                cy: 2.2 + rng.next_float() * 2.2,
                cz: (cz + oz).rem_euclid(nz_f),
                rx: 4.2 + rng.next_float() * 4.2,
                ry: 2.5 + rng.next_float() * 2.8,
                rz: 4.2 + rng.next_float() * 4.2,
                strength: 0.92,
            });
        }
    }

    for _ in 0..32 {
        lobes.push(CloudLobe {
            cx: rng.next_float() * nx_f,
            cy: 2.4 + rng.next_float() * 3.2,
            cz: rng.next_float() * nz_f,
            rx: 2.6 + rng.next_float() * 2.4,
            ry: 1.5 + rng.next_float() * 1.4,
            rz: 2.6 + rng.next_float() * 2.4,
            strength: 0.78,
        });
    }

    let mut raw = vec![false; CLOUD_NX * CLOUD_NY * CLOUD_NZ];
    let idx = |x: usize, y: usize, z: usize| -> usize { (y * CLOUD_NZ + z) * CLOUD_NX + x };
    let span_x = CLOUD_NX as f64;

    for z in 0..CLOUD_NZ {
        for x in 0..CLOUD_NX {
            let warp_x = periodic_simplex_2d(&warp_x_noise, x as f64, z as f64, span_x) as f32 * 5.2;
            let warp_z = periodic_simplex_2d(&warp_z_noise, x as f64, z as f64, span_x) as f32 * 5.2;
            let sx = (x as f32 + warp_x).rem_euclid(nx_f);
            let sz = (z as f32 + warp_z).rem_euclid(nz_f);

            let mut max_xz_influence = 0.0f32;
            for lobe in &lobes {
                let dx = wrap_delta(sx - lobe.cx, nx_f) / lobe.rx;
                let dz = wrap_delta(sz - lobe.cz, nz_f) / lobe.rz;
                let d2_xz = dx * dx + dz * dz;
                if d2_xz < 1.35 {
                    let s = (1.0 - d2_xz).max(0.0) * lobe.strength;
                    if s > max_xz_influence {
                        max_xz_influence = s;
                    }
                }
            }
            if max_xz_influence <= 0.14 {
                continue;
            }

            for y in 0..CLOUD_NY {
                let yf = y as f32;
                let shear_x = (sx - yf * 0.24).rem_euclid(nx_f);
                let shear_z = (sz - yf * 0.08).rem_euclid(nz_f);

                let mut field = 0.0f32;
                for lobe in &lobes {
                    let dx = wrap_delta(shear_x - lobe.cx, nx_f) / lobe.rx;
                    let dz = wrap_delta(shear_z - lobe.cz, nz_f) / lobe.rz;
                    let dy_raw = yf - lobe.cy;
                    let dy = if dy_raw < 0.0 {
                        dy_raw / (lobe.ry * 0.48)
                    } else {
                        dy_raw / lobe.ry
                    };
                    let d2 = dx * dx + dy * dy + dz * dz;
                    if d2 < 1.2 {
                        let contrib = (1.0 - d2 / 1.2).powi(2) * lobe.strength;
                        field = field + contrib - field * contrib * 0.45;
                    }
                }

                if field <= 0.06 {
                    continue;
                }

                let d3 = periodic_simplex_3d(&detail_3d, x as f64, y as f64 * 1.45, z as f64, span_x)
                    as f32;
                let base_flat = smoothstep(0.0, 2.5, yf);
                let turb = d3 * (0.09 + 0.19 * base_flat);
                let bottom_cut = if y == 0 { -0.14 } else { 0.0 };
                let density = field + turb + bottom_cut;
                if density > 0.26 {
                    raw[idx(x, y, z)] = true;
                }
            }
        }
    }

    let mut grid = vec![false; CLOUD_NX * CLOUD_NY * CLOUD_NZ];
    let mut top_col = vec![0u8; CLOUD_NX * CLOUD_NZ];
    for y in 0..CLOUD_NY {
        for z in 0..CLOUD_NZ {
            for x in 0..CLOUD_NX {
                if !raw[idx(x, y, z)] {
                    continue;
                }
                let mut neigh = 0;
                for &(dx, dy, dz) in &[
                    (1i32, 0, 0),
                    (-1, 0, 0),
                    (0, 1, 0),
                    (0, -1, 0),
                    (0, 0, 1),
                    (0, 0, -1),
                ] {
                    let ny = y as i32 + dy;
                    if ny >= 0 && ny < CLOUD_NY as i32 {
                        let nx = (x as i32 + dx).rem_euclid(CLOUD_NX as i32) as usize;
                        let nz = (z as i32 + dz).rem_euclid(CLOUD_NZ as i32) as usize;
                        if raw[idx(nx, ny as usize, nz)] {
                            neigh += 1;
                        }
                    }
                }
                if neigh >= 2 {
                    grid[idx(x, y, z)] = true;
                    top_col[z * CLOUD_NX + x] = top_col[z * CLOUD_NX + x].max(y as u8);
                }
            }
        }
    }

    let is_solid = |x: i32, y: i32, z: i32| -> bool {
        if y < 0 || y >= CLOUD_NY as i32 {
            return false;
        }
        let wx = x.rem_euclid(CLOUD_NX as i32) as usize;
        let wz = z.rem_euclid(CLOUD_NZ as i32) as usize;
        grid[idx(wx, y as usize, wz)]
    };

    let mut verts: Vec<[u32; 2]> = Vec::with_capacity(96_000);
    let mut indices: Vec<u32> = Vec::with_capacity(144_000);

    for y in 0..CLOUD_NY {
        let h_norm = ((y as f32 / (CLOUD_NY - 1) as f32) * 63.0).round() as u32;
        for z in 0..CLOUD_NZ {
            for x in 0..CLOUD_NX {
                if !grid[idx(x, y, z)] {
                    continue;
                }

                let top_y = top_col[z * CLOUD_NX + x] as usize;
                let depth_from_top = top_y.saturating_sub(y);
                let top_depth_q =
                    ((depth_from_top as f32 / 9.0).clamp(0.0, 1.0) * 63.0).round() as u32;

                let mut occ_hits = 0u32;
                for s in 1..=5 {
                    if is_solid(x as i32 + s, y as i32 + s, z as i32 + s / 2) {
                        occ_hits += 1;
                    }
                }
                let sun_occ_q = ((occ_hits as f32 / 5.0) * 63.0).round() as u32;
                let pv = (periodic_simplex_2d(&puff_noise, x as f64, z as f64, span_x) * 0.5 + 0.5)
                    .clamp(0.0, 1.0);
                let puff_q = (pv * 255.0) as u32;

                for (face_dir, spec) in FACES.iter().enumerate() {
                    let nx = x as i32 + spec.normal[0];
                    let ny = y as i32 + spec.normal[1];
                    let nz = z as i32 + spec.normal[2];
                    if is_solid(nx, ny, nz) {
                        continue;
                    }

                    let base_v = verts.len() as u32;
                    let mut corner_ao = [3u32; 4];

                    for (ci, &(c_off, u_s, v_s)) in spec.corners.iter().enumerate() {
                        let s1 = is_solid(
                            nx + spec.t1[0] * u_s,
                            ny + spec.t1[1] * u_s,
                            nz + spec.t1[2] * u_s,
                        ) as u32;
                        let s2 = is_solid(
                            nx + spec.t2[0] * v_s,
                            ny + spec.t2[1] * v_s,
                            nz + spec.t2[2] * v_s,
                        ) as u32;
                        let cn = is_solid(
                            nx + spec.t1[0] * u_s + spec.t2[0] * v_s,
                            ny + spec.t1[1] * u_s + spec.t2[1] * v_s,
                            nz + spec.t1[2] * u_s + spec.t2[2] * v_s,
                        ) as u32;
                        let occ = if s1 == 1 && s2 == 1 { 3 } else { s1 + s2 + cn };
                        let ao = 3 - occ;
                        corner_ao[ci] = ao;

                        let gx = (x as i32 + c_off[0]) as u32;
                        let gy = (y as i32 + c_off[1]) as u32;
                        let gz = (z as i32 + c_off[2]) as u32;

                        let w0 = (gx & 0xFF)
                            | ((gy & 0x1F) << 8)
                            | ((gz & 0xFF) << 13)
                            | ((face_dir as u32 & 0x7) << 21)
                            | ((ao & 0x3) << 24)
                            | ((h_norm & 0x3F) << 26);

                        let w1 = (top_depth_q & 0x3F)
                            | ((sun_occ_q & 0x3F) << 6)
                            | ((puff_q & 0xFF) << 12);

                        verts.push([w0, w1]);
                    }

                    if corner_ao[0] + corner_ao[2] > corner_ao[1] + corner_ao[3] {
                        indices.extend_from_slice(&[
                            base_v,
                            base_v + 1,
                            base_v + 2,
                            base_v,
                            base_v + 2,
                            base_v + 3,
                        ]);
                    } else {
                        indices.extend_from_slice(&[
                            base_v + 1,
                            base_v + 2,
                            base_v + 3,
                            base_v + 1,
                            base_v + 3,
                            base_v,
                        ]);
                    }
                }
            }
        }
    }

    CloudMeshData { verts, indices }
}
