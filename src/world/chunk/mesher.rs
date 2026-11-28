//! Per-section voxel mesher with smooth corner AO, water plane extrusion, wind sway tags,
//! packed skylight/blocklight sampling, and deterministic per-block shade jitter.

use crate::vulkan::PendingUpload;
use crate::world::block::{BlockId, BlockShape};
use crate::world::chunk::{ChunkNeighborhood, CHUNK_W, SECTION_H, WATER_LEVEL};

struct FaceSpec {
    normal: [i32; 3],
    t1: [i32; 3],
    t2: [i32; 3],
    corners: [([f32; 3], i32, i32); 4],
}

const FACES: [FaceSpec; 6] = [
    FaceSpec {
        normal: [1, 0, 0],
        t1: [0, 0, -1],
        t2: [0, 1, 0],
        corners: [
            ([1.0, 0.0, 1.0], -1, -1),
            ([1.0, 0.0, 0.0], 1, -1),
            ([1.0, 1.0, 0.0], 1, 1),
            ([1.0, 1.0, 1.0], -1, 1),
        ],
    },
    FaceSpec {
        normal: [-1, 0, 0],
        t1: [0, 0, 1],
        t2: [0, 1, 0],
        corners: [
            ([0.0, 0.0, 0.0], -1, -1),
            ([0.0, 0.0, 1.0], 1, -1),
            ([0.0, 1.0, 1.0], 1, 1),
            ([0.0, 1.0, 0.0], -1, 1),
        ],
    },
    FaceSpec {
        normal: [0, 1, 0],
        t1: [1, 0, 0],
        t2: [0, 0, -1],
        corners: [
            ([0.0, 1.0, 1.0], -1, -1),
            ([1.0, 1.0, 1.0], 1, -1),
            ([1.0, 1.0, 0.0], 1, 1),
            ([0.0, 1.0, 0.0], -1, 1),
        ],
    },
    FaceSpec {
        normal: [0, -1, 0],
        t1: [1, 0, 0],
        t2: [0, 0, 1],
        corners: [
            ([0.0, 0.0, 0.0], -1, -1),
            ([1.0, 0.0, 0.0], 1, -1),
            ([1.0, 0.0, 1.0], 1, 1),
            ([0.0, 0.0, 1.0], -1, 1),
        ],
    },
    FaceSpec {
        normal: [0, 0, 1],
        t1: [1, 0, 0],
        t2: [0, 1, 0],
        corners: [
            ([0.0, 0.0, 1.0], -1, -1),
            ([1.0, 0.0, 1.0], 1, -1),
            ([1.0, 1.0, 1.0], 1, 1),
            ([0.0, 1.0, 1.0], -1, 1),
        ],
    },
    FaceSpec {
        normal: [0, 0, -1],
        t1: [-1, 0, 0],
        t2: [0, 1, 0],
        corners: [
            ([1.0, 0.0, 0.0], -1, -1),
            ([0.0, 0.0, 0.0], 1, -1),
            ([0.0, 1.0, 0.0], 1, 1),
            ([1.0, 1.0, 0.0], -1, 1),
        ],
    },
];

pub fn mesh_section(hood: &ChunkNeighborhood, sy: u8, epoch: u64) -> PendingUpload {
    let mut opaque_verts: Vec<[u32; 3]> = Vec::new();
    let mut opaque_indices: Vec<u32> = Vec::new();
    let mut water_verts: Vec<[u32; 2]> = Vec::new();
    let mut water_indices: Vec<u32> = Vec::new();

    let Some(center) = &hood.cols[4] else {
        return PendingUpload {
            key: (hood.cx, sy, hood.cz),
            epoch,
            opaque_verts,
            opaque_indices,
            water_verts,
            water_indices,
        };
    };

    let y_base = sy as i32 * SECTION_H as i32;
    let base_wx = hood.cx * CHUNK_W as i32;
    let base_wz = hood.cz * CHUNK_W as i32;

    for ly_sec in 0..SECTION_H {
        let wy = y_base + ly_sec as i32;
        for lz in 0..CHUNK_W {
            for lx in 0..CHUNK_W {
                let block = center.get_block(lx, wy as usize, lz);
                if block == BlockId::Air {
                    continue;
                }
                let lxi = lx as i32;
                let lzi = lz as i32;
                let wx = base_wx + lxi;
                let wz = base_wz + lzi;
                let whash = block_hash(wx, wy, wz);
                let tint = hood.sample_tint(lxi, lzi);

                match block.shape() {
                    BlockShape::Empty => {}
                    BlockShape::Water => {
                        emit_water(
                            hood,
                            block,
                            lxi,
                            wy,
                            lzi,
                            ly_sec as f32,
                            &mut water_verts,
                            &mut water_indices,
                        );
                    }
                    BlockShape::Cross => {
                        let (here_b, sky, blk) = hood.sample(lxi, wy, lzi);
                        let submerged = here_b.is_water_like()
                            || hood.sample(lxi, wy + 1, lzi).0.is_water_like();
                        emit_cross(
                            lxi as f32,
                            ly_sec as f32,
                            lzi as f32,
                            block,
                            submerged,
                            sky * 4,
                            blk * 4,
                            tint,
                            whash,
                            &mut opaque_verts,
                            &mut opaque_indices,
                        );
                    }
                    BlockShape::Torch => {
                        let (_, sky, blk) = hood.sample(lxi, wy, lzi);
                        let submerged = hood.sample(lxi, wy + 1, lzi).0.is_water_like();
                        emit_box(
                            lxi as f32,
                            ly_sec as f32,
                            lzi as f32,
                            [0.40625, 0.0, 0.40625],
                            [0.59375, 0.6875, 0.59375],
                            block,
                            submerged,
                            sky * 4,
                            (blk * 4).max(56),
                            tint,
                            whash,
                            &mut opaque_verts,
                            &mut opaque_indices,
                        );
                    }
                    BlockShape::Lantern => {
                        let (_, sky, blk) = hood.sample(lxi, wy, lzi);
                        let submerged = hood.sample(lxi, wy + 1, lzi).0.is_water_like();
                        emit_box(
                            lxi as f32,
                            ly_sec as f32,
                            lzi as f32,
                            [0.25, 0.0, 0.25],
                            [0.75, 0.75, 0.75],
                            block,
                            submerged,
                            sky * 4,
                            (blk * 4).max(60),
                            tint,
                            whash,
                            &mut opaque_verts,
                            &mut opaque_indices,
                        );
                    }
                    BlockShape::Cube => {
                        let is_leaf = block.is_leaves();
                        for (face_dir, spec) in FACES.iter().enumerate() {
                            let nx = lxi + spec.normal[0];
                            let ny = wy + spec.normal[1];
                            let nz = lzi + spec.normal[2];
                            let (nblock, _, _) = hood.sample(nx, ny, nz);

                            if nblock.is_full_opaque() {
                                continue;
                            }
                            if is_leaf && nblock.is_leaves() {
                                continue;
                            }

                            let mut aos = [3u8; 4];
                            let mut skies = [0u8; 4];
                            let mut blks = [0u8; 4];

                            for (ci, &(_, du, dv)) in spec.corners.iter().enumerate() {
                                let (ao, s, b) = compute_corner_light_ao(
                                    hood, nx, ny, nz, spec.t1, spec.t2, du, dv,
                                );
                                aos[ci] = ao;
                                skies[ci] = s;
                                blks[ci] = b;
                            }

                            let submerged = nblock.is_water_like()
                                || (wy < WATER_LEVEL
                                    && nblock.shape() == BlockShape::Cross
                                    && hood.sample(lxi, wy + 1, lzi).0.is_water_like());

                            let base_vert = opaque_verts.len() as u32;
                            let wind = block.wind_weight();
                            let shade_var = (whash >> 3) & 31;

                            for (ci, &(cpos, _, _)) in spec.corners.iter().enumerate() {
                                let px = lxi as f32 + cpos[0];
                                let py = ly_sec as f32 + cpos[1];
                                let pz = lzi as f32 + cpos[2];
                                opaque_verts.push(pack_voxel_vertex(
                                    px,
                                    py,
                                    pz,
                                    aos[ci],
                                    block as u8,
                                    submerged,
                                    face_dir as u8,
                                    wind,
                                    skies[ci],
                                    blks[ci],
                                    ci as u8,
                                    shade_var,
                                    tint,
                                    whash,
                                ));
                            }

                            let diag_02 = (aos[0] as u16 + aos[2] as u16) * 128
                                + skies[0] as u16
                                + skies[2] as u16
                                + blks[0] as u16
                                + blks[2] as u16;
                            let diag_13 = (aos[1] as u16 + aos[3] as u16) * 128
                                + skies[1] as u16
                                + skies[3] as u16
                                + blks[1] as u16
                                + blks[3] as u16;

                            if diag_02 >= diag_13 {
                                opaque_indices.extend_from_slice(&[
                                    base_vert,
                                    base_vert + 1,
                                    base_vert + 2,
                                    base_vert,
                                    base_vert + 2,
                                    base_vert + 3,
                                ]);
                            } else {
                                opaque_indices.extend_from_slice(&[
                                    base_vert + 1,
                                    base_vert + 2,
                                    base_vert + 3,
                                    base_vert + 1,
                                    base_vert + 3,
                                    base_vert,
                                ]);
                            }
                        }
                    }
                }
            }
        }
    }

    PendingUpload {
        key: (hood.cx, sy, hood.cz),
        epoch,
        opaque_verts,
        opaque_indices,
        water_verts,
        water_indices,
    }
}

fn compute_corner_light_ao(
    hood: &ChunkNeighborhood,
    nx: i32,
    ny: i32,
    nz: i32,
    t1: [i32; 3],
    t2: [i32; 3],
    du: i32,
    dv: i32,
) -> (u8, u8, u8) {
    let (b0, s0, l0) = hood.sample(nx, ny, nz);
    let (b1, s1, l1) = hood.sample(nx + t1[0] * du, ny + t1[1] * du, nz + t1[2] * du);
    let (b2, s2, l2) = hood.sample(nx + t2[0] * dv, ny + t2[1] * dv, nz + t2[2] * dv);

    let o1 = b1.is_full_opaque();
    let o2 = b2.is_full_opaque();

    let (oc, sc, lc) = if o1 && o2 {
        (true, 0u8, 0u8)
    } else {
        let (bc, sc, lc) = hood.sample(
            nx + t1[0] * du + t2[0] * dv,
            ny + t1[1] * du + t2[1] * dv,
            nz + t1[2] * du + t2[2] * dv,
        );
        (bc.is_full_opaque(), sc, lc)
    };

    let ao = if o1 && o2 {
        0
    } else {
        3 - (o1 as u8 + o2 as u8 + oc as u8)
    };

    let mut total_s = s0 as u16;
    let mut total_l = l0 as u16;
    let mut count = 1u16;
    let _ = b0;

    if !o1 {
        total_s += s1 as u16;
        total_l += l1 as u16;
        count += 1;
    }
    if !o2 {
        total_s += s2 as u16;
        total_l += l2 as u16;
        count += 1;
    }
    if (!o1 || !o2) && !oc {
        total_s += sc as u16;
        total_l += lc as u16;
        count += 1;
    }

    let sky_sum = ((total_s * 4) / count).min(60) as u8;
    let blk_sum = ((total_l * 4) / count).min(60) as u8;
    (ao, sky_sum, blk_sum)
}

#[allow(clippy::too_many_arguments)]
fn emit_water(
    hood: &ChunkNeighborhood,
    block: BlockId,
    lx: i32,
    wy: i32,
    lz: i32,
    ly_sec: f32,
    verts: &mut Vec<[u32; 2]>,
    indices: &mut Vec<u32>,
) {
    let (above, _, _) = hood.sample(lx, wy + 1, lz);
    let top_y = if above.is_water_like() { 1.0 } else { 0.875 };
    let water_kind = block.water_kind();

    for (face_dir, spec) in FACES.iter().enumerate() {
        let nx = lx + spec.normal[0];
        let ny = wy + spec.normal[1];
        let nz = lz + spec.normal[2];
        let (nblock, _, _) = hood.sample(nx, ny, nz);

        if nblock.is_water_like() || nblock.is_full_opaque() {
            continue;
        }

        let base = verts.len() as u32;
        let top_flag = if face_dir == 2 { 1 } else { 0 };
        for &(cpos, du, dv) in &spec.corners {
            let py_local = if cpos[1] > 0.5 { top_y } else { 0.0 };
            let (_, sky_sum, blk_sum) = compute_corner_light_ao(
                hood,
                if face_dir == 2 && top_y < 1.0 { lx } else { nx },
                if face_dir == 2 && top_y < 1.0 { wy } else { ny },
                if face_dir == 2 && top_y < 1.0 { lz } else { nz },
                spec.t1,
                spec.t2,
                du,
                dv,
            );

            let mut shore = 0u8;
            for (sx, sz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (sb, _, _) = hood.sample(lx + sx, wy, lz + sz);
                if sb.is_full_opaque() {
                    shore += 15;
                }
            }
            let shore_factor = shore.min(63);

            verts.push(pack_water_vertex(
                lx as f32 + cpos[0],
                ly_sec + py_local,
                lz as f32 + cpos[2],
                top_flag,
                sky_sum,
                blk_sum,
                shore_factor,
                face_dir as u8,
                water_kind,
            ));
        }

        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_cross(
    bx: f32,
    by: f32,
    bz: f32,
    block: BlockId,
    submerged: bool,
    sky_sum: u8,
    blk_sum: u8,
    tint: (u8, u8, u8),
    whash: u8,
    verts: &mut Vec<[u32; 3]>,
    indices: &mut Vec<u32>,
) {
    let wind = block.wind_weight();
    let shade_var = (whash >> 3) & 31;
    let h = match block {
        BlockId::TallGrassShort => 0.42,
        BlockId::TallGrassMedium => 0.72,
        BlockId::TallGrassTall | BlockId::CoopersReed | BlockId::Papyrus | BlockId::Tule => 0.94,
        _ => 0.78,
    };
    let pad = 0.125f32;
    let quads = [
        ([pad, 0.0, pad], [1.0 - pad, 0.0, 1.0 - pad], [1.0 - pad, h, 1.0 - pad], [pad, h, pad]),
        ([pad, 0.0, 1.0 - pad], [1.0 - pad, 0.0, pad], [1.0 - pad, h, pad], [pad, h, 1.0 - pad]),
    ];

    for (p0, p1, p2, p3) in quads {
        let base = verts.len() as u32;
        let pts = [p0, p1, p2, p3];
        for (ci, p) in pts.iter().enumerate() {
            let v_wind = if p[1] > 0.1 { wind } else { 0 };
            let v_ao = if p[1] > 0.1 { 3 } else { 2 };
            verts.push(pack_voxel_vertex(
                bx + p[0],
                by + p[1],
                bz + p[2],
                v_ao,
                block as u8,
                submerged,
                6,
                v_wind,
                sky_sum,
                blk_sum,
                ci as u8,
                shade_var,
                tint,
                whash,
            ));
        }
        indices.extend_from_slice(&[
            base,
            base + 1,
            base + 2,
            base,
            base + 2,
            base + 3,
            base,
            base + 2,
            base + 1,
            base,
            base + 3,
            base + 2,
        ]);
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_box(
    bx: f32,
    by: f32,
    bz: f32,
    min: [f32; 3],
    max: [f32; 3],
    block: BlockId,
    submerged: bool,
    sky_sum: u8,
    blk_sum: u8,
    tint: (u8, u8, u8),
    whash: u8,
    verts: &mut Vec<[u32; 3]>,
    indices: &mut Vec<u32>,
) {
    let shade_var = (whash >> 3) & 31;
    for (face_dir, spec) in FACES.iter().enumerate() {
        let base = verts.len() as u32;
        for (ci, &(cpos, _, _)) in spec.corners.iter().enumerate() {
            let px = bx + if cpos[0] > 0.5 { max[0] } else { min[0] };
            let py = by + if cpos[1] > 0.5 { max[1] } else { min[1] };
            let pz = bz + if cpos[2] > 0.5 { max[2] } else { min[2] };
            verts.push(pack_voxel_vertex(
                px,
                py,
                pz,
                3,
                block as u8,
                submerged,
                face_dir as u8,
                0,
                sky_sum,
                blk_sum,
                ci as u8,
                shade_var,
                tint,
                whash,
            ));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn pack_voxel_vertex(
    x: f32,
    y: f32,
    z: f32,
    ao: u8,
    block_id: u8,
    submerged: bool,
    face_dir: u8,
    wind: u8,
    sky_sum: u8,
    block_sum: u8,
    corner_uv: u8,
    shade_var: u8,
    tint: (u8, u8, u8),
    world_hash: u8,
) -> [u32; 3] {
    let qx = (x * 32.0).round().clamp(0.0, 512.0) as u32;
    let qy = (y * 32.0).round().clamp(0.0, 512.0) as u32;
    let qz = (z * 32.0).round().clamp(0.0, 512.0) as u32;
    let w0 = (qx & 0x3FF) | ((qy & 0x3FF) << 10) | ((qz & 0x3FF) << 20) | (((ao as u32) & 0x3) << 30);

    let w1 = (block_id as u32 & 0x7F)
        | (((submerged as u32) & 0x1) << 7)
        | (((face_dir as u32) & 0x7) << 8)
        | (((wind as u32) & 0x3) << 11)
        | (((sky_sum as u32).min(60) & 0x3F) << 13)
        | (((block_sum as u32).min(60) & 0x3F) << 19)
        | (((corner_uv as u32) & 0x3) << 25)
        | (((shade_var as u32) & 0x1F) << 27);

    let w2 = (tint.0 as u32)
        | ((tint.1 as u32) << 8)
        | ((tint.2 as u32) << 16)
        | ((world_hash as u32) << 24);

    [w0, w1, w2]
}

#[allow(clippy::too_many_arguments)]
#[inline]
fn pack_water_vertex(
    x: f32,
    y: f32,
    z: f32,
    top_flag: u8,
    sky_sum: u8,
    block_sum: u8,
    shore_factor: u8,
    face_dir: u8,
    water_kind: u8,
) -> [u32; 2] {
    let qx = (x * 32.0).round().clamp(0.0, 512.0) as u32;
    let qy = (y * 32.0).round().clamp(0.0, 512.0) as u32;
    let qz = (z * 32.0).round().clamp(0.0, 512.0) as u32;
    let w0 = (qx & 0x3FF) | ((qy & 0x3FF) << 10) | ((qz & 0x3FF) << 20) | (((top_flag as u32) & 0x3) << 30);
    let w1 = ((sky_sum as u32).min(60) & 0x3F)
        | (((block_sum as u32).min(60) & 0x3F) << 6)
        | (((shore_factor as u32) & 0x3F) << 12)
        | (((face_dir as u32) & 0x7) << 18)
        | (((water_kind as u32) & 0x3) << 21);
    [w0, w1]
}

#[inline]
fn block_hash(x: i32, y: i32, z: i32) -> u8 {
    let mut h = (x as u32).wrapping_mul(374_761_393)
        ^ (y as u32).wrapping_mul(668_265_263)
        ^ (z as u32).wrapping_mul(2_147_483_647);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xFF) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::chunk::{ChunkColumn, CHUNK_H};
    use crate::world::passes::lighting::LightEngine;
    use crate::world::pipeline::WorldPipeline;
    use std::collections::HashMap;
    use std::sync::Arc;

    #[test]
    fn worldgen_lighting_and_mesher_produce_valid_geometry() {
        let gen = WorldPipeline::new(0x1234_5678);
        let (sx, _sy, sz) = gen.find_safe_spawn();
        let ccx = (sx.floor() as i32).div_euclid(16);
        let ccz = (sz.floor() as i32).div_euclid(16);

        let mut map = HashMap::new();
        let mut light = LightEngine::new();
        for dz in -1..=1 {
            for dx in -1..=1 {
                let col = gen.generate_chunk_staged(ccx + dx, ccz + dz);
                map.insert((ccx + dx, ccz + dz), col);
                light.light_new_chunk(&mut map, ccx + dx, ccz + dz);
            }
        }

        let center = map.get(&(ccx, ccz)).unwrap();
        let lx = (sx.floor() as i32).rem_euclid(16) as usize;
        let lz = (sz.floor() as i32).rem_euclid(16) as usize;
        let hm_y = center.heightmap[lz * 16 + lx] as usize;
        assert!(hm_y > 10 && hm_y < CHUNK_H - 10, "unexpected heightmap y={hm_y}");
        assert_eq!(
            center.get_sky(lx, hm_y + 1, lz),
            15,
            "open air right above surface must have full skylight (15)"
        );

        let mut cols: [Option<Arc<ChunkColumn>>; 9] = Default::default();
        for dz in -1..=1 {
            for dx in -1..=1 {
                let idx = ((dz + 1) * 3 + (dx + 1)) as usize;
                cols[idx] = map.get(&(ccx + dx, ccz + dz)).map(|c| Arc::new(c.clone()));
            }
        }
        let hood = ChunkNeighborhood { cx: ccx, cz: ccz, cols };
        let mut total_verts = 0usize;
        let mut total_indices = 0usize;
        let mut sunlit_verts = 0usize;
        for sy in 0..16u8 {
            let up = mesh_section(&hood, sy, 1);
            for &idx in &up.opaque_indices {
                assert!((idx as usize) < up.opaque_verts.len());
            }
            for &idx in &up.water_indices {
                assert!((idx as usize) < up.water_verts.len());
            }
            for v in &up.opaque_verts {
                let sky_sum = (v[2] >> 12) & 0x3F;
                if sky_sum > 0 {
                    sunlit_verts += 1;
                }
            }
            total_verts += up.opaque_verts.len();
            total_indices += up.opaque_indices.len();
        }
        assert!(total_verts > 100, "expected terrain vertices, got {total_verts}");
        assert!(total_indices > 100);
        assert!(sunlit_verts > 50, "expected sunlit surface vertices, got {sunlit_verts}");
    }

    #[test]
    fn adjacent_water_chunks_emit_no_internal_wall_faces() {
        let mut c0 = ChunkColumn::new(0, 0);
        let mut c1 = ChunkColumn::new(1, 0);
        for z in 0..16 {
            for x in 0..16 {
                c0.set_block(x, 61, z, BlockId::GraniteSand);
                c0.set_block(x, 62, z, BlockId::Water);
                c0.set_sky(x, 62, z, 15);
                c0.set_sky(x, 63, z, 15);

                c1.set_block(x, 61, z, BlockId::GraniteSand);
                c1.set_block(x, 62, z, BlockId::Water);
                c1.set_sky(x, 62, z, 15);
                c1.set_sky(x, 63, z, 15);
            }
        }
        let mut cols: [Option<Arc<ChunkColumn>>; 9] = Default::default();
        cols[4] = Some(Arc::new(c0));
        cols[5] = Some(Arc::new(c1));
        let hood = ChunkNeighborhood { cx: 0, cz: 0, cols };
        let up = mesh_section(&hood, 3, 1);
        for v in &up.water_verts {
            let x_q = v[0] & 0x3FF;
            let face_dir = (v[1] >> 18) & 0x7;
            assert!(!(x_q == 16 * 32 && face_dir == 0), "phantom water wall emitted at x=16!");
        }
    }

    #[test]
    fn generator_covers_climates_and_terrain_smoothly() {
        let gen = WorldPipeline::new(0x51A7_E042_9C1D_7B33);
        let mut min_t = f32::INFINITY;
        let mut max_t = f32::NEG_INFINITY;
        let mut min_r = f32::INFINITY;
        let mut max_r = f32::NEG_INFINITY;
        for z in (-2500..=2500).step_by(250) {
            for x in (-2500..=2500).step_by(250) {
                let (t, r) = gen.sample_climate_at(x, WATER_LEVEL, z);
                min_t = min_t.min(t);
                max_t = max_t.max(t);
                min_r = min_r.min(r);
                max_r = max_r.max(r);
            }
        }
        assert!(max_t - min_t >= 10.0, "expected broad temperature range: {min_t}..{max_t}");
        assert!(max_r - min_r >= 0.35, "expected broad rainfall range: {min_r}..{max_r}");

        let c0 = gen.generate_chunk_staged(0, 0);
        let c1 = gen.generate_chunk_staged(1, 0);
        let mut max_border_diff = 0i32;
        for lz in 0..16 {
            let h0 = c0.heightmap[lz * 16 + 15] as i32;
            let h1 = c1.heightmap[lz * 16] as i32;
            max_border_diff = max_border_diff.max((h0 - h1).abs());
        }
        assert!(
            max_border_diff <= 14,
            "unexpected extreme cliff discontinuity across chunk seam: {max_border_diff}"
        );
    }

    #[test]
    fn worldgen_trees_connected_and_vegetation_balanced() {
        use std::collections::{HashSet, VecDeque};

        let gen = WorldPipeline::new(0x51A7_E042_9C1D_7B33);
        let (sx, _sy, sz) = gen.find_safe_spawn();
        let scx = (sx.floor() as i32).div_euclid(16);
        let scz = (sz.floor() as i32).div_euclid(16);

        let mut grid = Vec::with_capacity(25);
        for dcz in -2..=2 {
            for dcx in -2..=2 {
                grid.push(gen.generate_chunk_staged(scx + dcx, scz + dcz));
            }
        }

        let is_tree_log = |b: BlockId| b.is_log();
        let is_tree_block = |b: BlockId| b.is_log() || b.is_leaves();

        let get_blk = |gx: i32, gy: i32, gz: i32| -> BlockId {
            if gx < 0 || gx >= 80 || gz < 0 || gz >= 80 || gy < 0 || gy >= CHUNK_H as i32 {
                return BlockId::Air;
            }
            let cx_i = (gx / 16) as usize;
            let cz_i = (gz / 16) as usize;
            let lx = (gx % 16) as usize;
            let lz = (gz % 16) as usize;
            grid[cz_i * 5 + cx_i].get_block(lx, gy as usize, lz)
        };

        let mut visited: HashSet<(i32, i32, i32)> = HashSet::new();
        let mut queue: VecDeque<(i32, i32, i32)> = VecDeque::new();
        for gz in 0..80 {
            for gx in 0..80 {
                for gy in 2..CHUNK_H as i32 {
                    let b = get_blk(gx, gy, gz);
                    if !is_tree_block(b) {
                        continue;
                    }
                    let on_outer_border = gx == 0 || gx == 79 || gz == 0 || gz == 79;
                    let below = get_blk(gx, gy - 1, gz);
                    let grounded_trunk =
                        is_tree_log(b) && below.is_solid_collision() && !is_tree_block(below);
                    if grounded_trunk || on_outer_border {
                        if visited.insert((gx, gy, gz)) {
                            queue.push_back((gx, gy, gz));
                        }
                    }
                }
            }
        }

        while let Some((x, y, z)) = queue.pop_front() {
            for (dx, dy, dz) in [(-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)] {
                let nx = x + dx;
                let ny = y + dy;
                let nz = z + dz;
                if nx >= 0
                    && nx < 80
                    && nz >= 0
                    && nz < 80
                    && ny >= 1
                    && ny < CHUNK_H as i32
                    && is_tree_block(get_blk(nx, ny, nz))
                    && visited.insert((nx, ny, nz))
                {
                    queue.push_back((nx, ny, nz));
                }
            }
        }

        for gz in 16..64 {
            for gx in 16..64 {
                for gy in 2..CHUNK_H as i32 {
                    let b = get_blk(gx, gy, gz);
                    if is_tree_block(b) && !visited.contains(&(gx, gy, gz)) {
                        let mut comp = vec![(gx, gy, gz)];
                        let mut cset: HashSet<(i32, i32, i32)> = [(gx, gy, gz)].into_iter().collect();
                        let mut q = VecDeque::from([(gx, gy, gz)]);
                        while let Some((cx, cy, cz)) = q.pop_front() {
                            for (dx, dy, dz) in [(-1, 0, 0), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)] {
                                let np = (cx + dx, cy + dy, cz + dz);
                                if (0..80).contains(&np.0)
                                    && (0..80).contains(&np.2)
                                    && (1..CHUNK_H as i32).contains(&np.1)
                                    && is_tree_block(get_blk(np.0, np.1, np.2))
                                    && cset.insert(np)
                                {
                                    comp.push(np);
                                    q.push_back(np);
                                }
                            }
                        }
                        comp.sort_by_key(|p| p.1);
                        let lowest = comp[0];
                        panic!(
                            "disconnected tree component len={} at {:?} (sample=({gx},{gy},{gz},{:?})), below={:?}",
                            comp.len(),
                            lowest,
                            b,
                            get_blk(lowest.0, lowest.1 - 1, lowest.2),
                        );
                    }
                }
            }
        }

        let mut total_grass = 0usize;
        let mut total_soil = 0usize;
        for cz in (scz - 1)..=(scz + 1) {
            for cx in (scx - 1)..=(scx + 1) {
                let col = &grid[((cz - scz + 2) * 5 + (cx - scx + 2)) as usize];
                let mut grass_count = 0usize;
                let mut soil_count = 0usize;
                for lz in 0..16 {
                    for lx in 0..16 {
                        let y = col.heightmap[lz * 16 + lx] as usize;
                        if y + 1 < CHUNK_H {
                            let surf = col.get_block(lx, y, lz);
                            if surf.is_grass_soil() {
                                soil_count += 1;
                                if matches!(
                                    col.get_block(lx, y + 1, lz),
                                    BlockId::TallGrassShort
                                        | BlockId::TallGrassMedium
                                        | BlockId::TallGrassTall
                                ) {
                                    grass_count += 1;
                                }
                            }
                        }
                    }
                }
                total_grass += grass_count;
                total_soil += soil_count;
                if soil_count >= 32 {
                    assert!(
                        grass_count * 100 <= soil_count * 72,
                        "excessive tall grass density {grass_count}/{soil_count} in chunk ({cx}, {cz})"
                    );
                }
            }
        }
        assert!(
            total_soil > 100 && total_grass * 100 >= total_soil * 12,
            "expected lush meadow tall grass across scenic spawn: {total_grass}/{total_soil}"
        );
    }

    #[test]
    fn dry_blocks_below_sea_level_never_mark_submerged_caustics() {
        let mut dry = ChunkColumn::new(0, 0);
        dry.set_block(4, 108, 4, BlockId::GraniteSand);
        dry.set_block(8, 108, 8, BlockId::GraniteSand);
        dry.set_block(8, 109, 8, BlockId::Water);

        let mut cols = [const { None }; 9];
        cols[4] = Some(Arc::new(dry));
        let hood = ChunkNeighborhood { cx: 0, cz: 0, cols };
        let up = mesh_section(&hood, 6, 1);

        let mut found_dry = false;
        let mut found_wet = false;
        for v in &up.opaque_verts {
            let x = (v[0] & 0x3FF) as f32 / 32.0;
            let z = ((v[0] >> 20) & 0x3FF) as f32 / 32.0;
            let face = (v[1] >> 8) & 0x7;
            let submerged = (v[1] >> 7) & 0x1;
            if face == 2 && (4.0..=5.0).contains(&x) && (4.0..=5.0).contains(&z) {
                found_dry = true;
                assert_eq!(submerged, 0, "dry sand block under air must NOT mark submerged caustics");
            }
            if face == 2 && (8.0..=9.0).contains(&x) && (8.0..=9.0).contains(&z) {
                found_wet = true;
                assert_eq!(submerged, 1, "submerged sand block under water MUST mark submerged caustics");
            }
        }
        assert!(found_dry && found_wet);
    }
}
