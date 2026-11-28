//! Original Cloaked Explorer / Hearth-Pioneer 3D voxel character mesh builder.
//!
//! Designed with an original silhouette distinct from blocky arcade avatars:
//! wide-brimmed felt explorer hat with copper band & plume, linen traveler scarf,
//! flared moss-wool coat tunic, riveted belt with brass clasp, leather backpack
//! with wool bedroll, articulated shoulder cloak/cape, cuffed boots, and live
//! held torch/lantern/block rendering.

use crate::engine::character::CharacterPose;
use crate::maths::Vec3;
use crate::world::block::BlockId;

/// Compact vertex format pushed to `pipe_character` in the Vulkan opaque pass.
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct CharVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 3],
    /// `[sky_0_to_15, block_0_to_15, emissive_boost]`
    pub light_emissive: [f32; 3],
}

#[derive(Copy, Clone)]
struct Mat3x3 {
    x: Vec3,
    y: Vec3,
    z: Vec3,
}

impl Mat3x3 {
    fn from_euler_yxz(yaw: f32, pitch: f32, roll: f32) -> Self {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sr, cr) = roll.sin_cos();

        let ry = [
            Vec3::new(cy, 0.0, -sy),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(sy, 0.0, cy),
        ];
        let rx = [
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(0.0, cp, sp),
            Vec3::new(0.0, -sp, cp),
        ];
        let rz = [
            Vec3::new(cr, sr, 0.0),
            Vec3::new(-sr, cr, 0.0),
            Vec3::new(0.0, 0.0, 1.0),
        ];
        let rot_v = |v: Vec3| -> Vec3 {
            // Apply R_z then R_x then R_y
            let v1 = Vec3::new(
                rz[0].x * v.x + rz[1].x * v.y + rz[2].x * v.z,
                rz[0].y * v.x + rz[1].y * v.y + rz[2].y * v.z,
                rz[0].z * v.x + rz[1].z * v.y + rz[2].z * v.z,
            );
            let v2 = Vec3::new(
                rx[0].x * v1.x + rx[1].x * v1.y + rx[2].x * v1.z,
                rx[0].y * v1.x + rx[1].y * v1.y + rx[2].y * v1.z,
                rx[0].z * v1.x + rx[1].z * v1.y + rx[2].z * v1.z,
            );
            Vec3::new(
                ry[0].x * v2.x + ry[1].x * v2.y + ry[2].x * v2.z,
                ry[0].y * v2.x + ry[1].y * v2.y + ry[2].y * v2.z,
                ry[0].z * v2.x + ry[1].z * v2.y + ry[2].z * v2.z,
            )
        };
        Self {
            x: rot_v(Vec3::X),
            y: rot_v(Vec3::Y),
            z: rot_v(Vec3::Z),
        }
    }

    #[inline]
    fn mul_vec(&self, v: Vec3) -> Vec3 {
        self.x * v.x + self.y * v.y + self.z * v.z
    }
}

struct PartXform {
    origin: Vec3,
    basis: Mat3x3,
}

impl PartXform {
    #[inline]
    fn point(&self, local: Vec3) -> Vec3 {
        self.origin + self.basis.mul_vec(local)
    }

    #[inline]
    fn normal(&self, local: Vec3) -> Vec3 {
        self.basis.mul_vec(local).normalize()
    }
}

fn push_box(
    verts: &mut Vec<CharVertex>,
    indices: &mut Vec<u32>,
    xf: &PartXform,
    min: [f32; 3],
    max: [f32; 3],
    color: [f32; 3],
    sky: f32,
    blk: f32,
    emissive: f32,
) {
    let [x0, y0, z0] = min;
    let [x1, y1, z1] = max;
    let faces: [([f32; 3], [[f32; 3]; 4], f32); 6] = [
        // +Z front (viewer looks -Z forward, so model front faces -Z; +Z is back)
        ([0.0, 0.0, 1.0], [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], 0.94),
        // -Z forward
        ([0.0, 0.0, -1.0], [[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]], 1.00),
        // +X right
        ([1.0, 0.0, 0.0], [[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]], 0.92),
        // -X left
        ([-1.0, 0.0, 0.0], [[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]], 0.92),
        // +Y top
        ([0.0, 1.0, 0.0], [[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]], 1.04),
        // -Y bottom
        ([0.0, -1.0, 0.0], [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]], 0.78),
    ];

    for (n_arr, corners, shade) in faces {
        let base = verts.len() as u32;
        let wn = xf.normal(Vec3::new(n_arr[0], n_arr[1], n_arr[2]));
        let c = [
            (color[0] * shade).clamp(0.0, 1.0),
            (color[1] * shade).clamp(0.0, 1.0),
            (color[2] * shade).clamp(0.0, 1.0),
        ];
        for p_arr in corners {
            let wp = xf.point(Vec3::new(p_arr[0], p_arr[1], p_arr[2]));
            verts.push(CharVertex {
                pos: [wp.x, wp.y, wp.z],
                normal: [wn.x, wn.y, wn.z],
                color: c,
                light_emissive: [sky, blk, emissive],
            });
        }
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

/// Computes exact world-space origin of the character's held light source (flame/lantern/crystal).
pub fn character_held_light_pos(pose: &CharacterPose) -> Vec3 {
    let model_yaw = -pose.body_yaw;
    let root_origin = pose.feet_pos + Vec3::new(0.0, pose.stride_bob, 0.0);
    let root_basis = Mat3x3::from_euler_yxz(model_yaw, 0.0, 0.0);
    let torso_xf = PartXform {
        origin: root_origin + root_basis.mul_vec(Vec3::new(0.0, 0.72, 0.0)),
        basis: Mat3x3::from_euler_yxz(model_yaw, pose.torso_lean, 0.0),
    };
    let right_sh = torso_xf.point(Vec3::new(0.29, 0.56, 0.0));
    let r_arm_xf = PartXform {
        origin: right_sh,
        basis: Mat3x3::from_euler_yxz(model_yaw, pose.torso_lean + pose.right_arm_pitch, pose.right_arm_roll),
    };
    let local_light = match pose.held_block {
        BlockId::Torch => Vec3::new(0.0, -0.21, -0.14),
        BlockId::Lantern => Vec3::new(0.0, -0.57, -0.14),
        BlockId::QuartzCrystals | BlockId::JackOLantern | BlockId::Lava => Vec3::new(0.0, -0.54, -0.16),
        _ => Vec3::new(0.0, -0.55, -0.14),
    };
    r_arm_xf.point(local_light)
}

/// Builds world-space triangles for our Cloaked Explorer character model from the animated pose.
pub fn build_character_mesh(pose: &CharacterPose) -> (Vec<CharVertex>, Vec<u32>) {
    let mut verts = Vec::with_capacity(640);
    let mut indices = Vec::with_capacity(960);

    let sky = pose.sky_light as f32;
    let blk = pose.block_light as f32;

    // Warm storybook earthy palette
    let coat_moss = [0.27, 0.40, 0.25];
    let coat_trim = [0.20, 0.30, 0.19];
    let linen_scarf = [0.85, 0.78, 0.65];
    let trouser_slate = [0.23, 0.27, 0.31];
    let boot_leather = [0.39, 0.24, 0.14];
    let leather_dark = [0.29, 0.18, 0.11];
    let brass_gold = [0.85, 0.63, 0.27];
    let cape_ochre = [0.58, 0.35, 0.21];
    let hat_felt = [0.34, 0.22, 0.15];
    let hat_plume = [0.84, 0.56, 0.24];
    let skin_warm = [0.86, 0.68, 0.55];
    let hair_brown = [0.28, 0.19, 0.13];
    let eye_dark = [0.10, 0.09, 0.08];

    // Note: in engine yaw, angle=0 faces -Z, so rotate around +Y by -body_yaw aligns local -Z with player forward.
    let model_yaw = -pose.body_yaw;
    let root_origin = pose.feet_pos + Vec3::new(0.0, pose.stride_bob, 0.0);
    let root_basis = Mat3x3::from_euler_yxz(model_yaw, 0.0, 0.0);

    // 1. Legs & Cuffed Explorer Boots (hip height y = 0.68)
    let hip_y = 0.68;
    for (side_x, leg_pitch) in [(-0.115f32, pose.left_leg_pitch), (0.115f32, pose.right_leg_pitch)] {
        let hip_local = Vec3::new(side_x, hip_y, 0.0);
        let leg_xf = PartXform {
            origin: root_origin + root_basis.mul_vec(hip_local),
            basis: Mat3x3::from_euler_yxz(model_yaw, leg_pitch, 0.0),
        };
        // Upper trouser leg
        push_box(&mut verts, &mut indices, &leg_xf, [-0.09, -0.34, -0.095], [0.09, 0.02, 0.095], trouser_slate, sky, blk, 0.0);
        // Boot cuff fold
        push_box(&mut verts, &mut indices, &leg_xf, [-0.10, -0.44, -0.105], [0.10, -0.32, 0.105], leather_dark, sky, blk, 0.0);
        // Boot shaft & extended toe cap facing -Z forward
        push_box(&mut verts, &mut indices, &leg_xf, [-0.095, -0.62, -0.105], [0.095, -0.44, 0.10], boot_leather, sky, blk, 0.0);
        push_box(&mut verts, &mut indices, &leg_xf, [-0.10, -0.68, -0.145], [0.10, -0.60, 0.105], leather_dark, sky, blk, 0.0);
    }

    // 2. Torso Coat Tunic, Flared Hem, Scarf Collar, & Traveler Rucksack
    let torso_pivot = Vec3::new(0.0, 0.72, 0.0);
    let torso_xf = PartXform {
        origin: root_origin + root_basis.mul_vec(torso_pivot),
        basis: Mat3x3::from_euler_yxz(model_yaw, pose.torso_lean, 0.0),
    };
    // Flared lower coat hem over hips
    push_box(&mut verts, &mut indices, &torso_xf, [-0.24, -0.18, -0.155], [0.24, 0.12, 0.155], coat_trim, sky, blk, 0.0);
    // Main wool coat chest
    push_box(&mut verts, &mut indices, &torso_xf, [-0.22, 0.10, -0.14], [0.22, 0.62, 0.14], coat_moss, sky, blk, 0.0);
    // Leather belt + antique brass buckle
    push_box(&mut verts, &mut indices, &torso_xf, [-0.235, 0.04, -0.15], [0.235, 0.13, 0.15], boot_leather, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &torso_xf, [-0.055, 0.035, -0.165], [0.055, 0.135, -0.135], brass_gold, sky, blk, 0.0);
    // Warm draped linen scarf collar
    push_box(&mut verts, &mut indices, &torso_xf, [-0.245, 0.54, -0.16], [0.245, 0.66, 0.16], linen_scarf, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &torso_xf, [-0.09, 0.36, -0.17], [0.07, 0.56, -0.12], linen_scarf, sky, blk, 0.0);
    // Traveler rucksack + bedroll on back (+Z)
    push_box(&mut verts, &mut indices, &torso_xf, [-0.17, 0.12, 0.13], [0.17, 0.52, 0.27], boot_leather, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &torso_xf, [-0.18, 0.50, 0.14], [0.18, 0.61, 0.26], linen_scarf, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &torso_xf, [-0.04, 0.34, 0.255], [0.04, 0.42, 0.285], brass_gold, sky, blk, 0.0);

    // 3. Hinged Shoulder Travel Cloak / Cape
    let cape_anchor = torso_xf.point(Vec3::new(0.0, 0.58, 0.15));
    let cape_xf = PartXform {
        origin: cape_anchor,
        basis: Mat3x3::from_euler_yxz(model_yaw, pose.torso_lean - pose.cape_pitch, 0.0),
    };
    push_box(&mut verts, &mut indices, &cape_xf, [-0.245, -0.68, 0.0], [0.245, 0.02, 0.045], cape_ochre, sky, blk, 0.0);

    // 4. Head + Wide-Brimmed Mountain Explorer Hat
    let neck_pos = torso_xf.point(Vec3::new(0.0, 0.66, 0.0));
    let head_basis = Mat3x3::from_euler_yxz(model_yaw - pose.head_rel_yaw, pose.head_pitch, 0.0);
    let head_xf = PartXform {
        origin: neck_pos,
        basis: head_basis,
    };
    // Head base + hair back/sides + subtle brow & eyes
    push_box(&mut verts, &mut indices, &head_xf, [-0.165, 0.0, -0.165], [0.165, 0.33, 0.165], skin_warm, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &head_xf, [-0.175, 0.10, -0.13], [0.175, 0.34, 0.18], hair_brown, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &head_xf, [-0.11, 0.14, -0.173], [-0.045, 0.20, -0.155], eye_dark, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &head_xf, [0.045, 0.14, -0.173], [0.11, 0.20, -0.155], eye_dark, sky, blk, 0.0);
    // Wide-brimmed felt explorer hat + copper band + feather accent
    push_box(&mut verts, &mut indices, &head_xf, [-0.30, 0.28, -0.30], [0.30, 0.33, 0.30], hat_felt, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &head_xf, [-0.20, 0.33, -0.20], [0.20, 0.38, 0.20], hat_plume, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &head_xf, [-0.185, 0.37, -0.185], [0.185, 0.50, 0.185], hat_felt, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &head_xf, [-0.22, 0.36, -0.02], [-0.18, 0.53, 0.09], hat_plume, sky, blk, 0.0);

    // 5. Left Arm (coat sleeve + linen cuff + mitten)
    let left_sh = torso_xf.point(Vec3::new(-0.29, 0.56, 0.0));
    let l_arm_xf = PartXform {
        origin: left_sh,
        basis: Mat3x3::from_euler_yxz(model_yaw, pose.torso_lean + pose.left_arm_pitch, pose.left_arm_roll),
    };
    push_box(&mut verts, &mut indices, &l_arm_xf, [-0.085, -0.14, -0.085], [0.075, 0.06, 0.085], coat_trim, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &l_arm_xf, [-0.075, -0.44, -0.075], [0.065, -0.12, 0.075], coat_moss, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &l_arm_xf, [-0.08, -0.50, -0.08], [0.07, -0.42, 0.08], linen_scarf, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &l_arm_xf, [-0.065, -0.59, -0.065], [0.055, -0.49, 0.065], skin_warm, sky, blk, 0.0);

    // 6. Right Arm + Held Item / Torch / Lantern
    let right_sh = torso_xf.point(Vec3::new(0.29, 0.56, 0.0));
    let r_arm_xf = PartXform {
        origin: right_sh,
        basis: Mat3x3::from_euler_yxz(model_yaw, pose.torso_lean + pose.right_arm_pitch, pose.right_arm_roll),
    };
    push_box(&mut verts, &mut indices, &r_arm_xf, [-0.075, -0.14, -0.085], [0.085, 0.06, 0.085], coat_trim, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &r_arm_xf, [-0.065, -0.44, -0.075], [0.075, -0.12, 0.075], coat_moss, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &r_arm_xf, [-0.07, -0.50, -0.08], [0.08, -0.42, 0.08], linen_scarf, sky, blk, 0.0);
    push_box(&mut verts, &mut indices, &r_arm_xf, [-0.055, -0.59, -0.065], [0.065, -0.49, 0.065], skin_warm, sky, blk, 0.0);

    emit_held_prop(&mut verts, &mut indices, &r_arm_xf, pose.held_block, pose.held_light_on, sky, blk);

    (verts, indices)
}

fn emit_held_prop(
    verts: &mut Vec<CharVertex>,
    indices: &mut Vec<u32>,
    arm_xf: &PartXform,
    block: BlockId,
    lit: bool,
    sky: f32,
    blk: f32,
) {
    match block {
        BlockId::Air => {}
        BlockId::Torch => {
            push_box(verts, indices, arm_xf, [-0.03, -0.58, -0.14], [0.03, -0.26, -0.08], [0.42, 0.27, 0.14], sky, blk, 0.0);
            let boost = if lit { 1.4 } else { 0.35 };
            push_box(verts, indices, arm_xf, [-0.045, -0.27, -0.155], [0.045, -0.16, -0.065], [1.0, 0.72, 0.30], sky, 15.0, boost);
        }
        BlockId::Lantern => {
            push_box(verts, indices, arm_xf, [-0.06, -0.66, -0.17], [0.06, -0.48, -0.05], [0.24, 0.20, 0.17], sky, blk, 0.0);
            let boost = if lit { 1.25 } else { 0.4 };
            push_box(verts, indices, arm_xf, [-0.045, -0.63, -0.155], [0.045, -0.51, -0.065], [1.0, 0.80, 0.42], sky, 15.0, boost);
        }
        BlockId::QuartzCrystals | BlockId::JackOLantern => {
            let glow_col = if block == BlockId::QuartzCrystals {
                [0.78, 0.88, 0.96]
            } else {
                [0.95, 0.56, 0.16]
            };
            push_box(verts, indices, arm_xf, [-0.055, -0.62, -0.19], [0.055, -0.46, -0.08], glow_col, sky, 14.0, 1.05);
        }
        other => {
            let tint = block_swatch_color(other);
            let em = if other.emission() > 0 { 0.9 } else { 0.0 };
            let blk_v = blk.max(other.emission() as f32);
            push_box(verts, indices, arm_xf, [-0.07, -0.65, -0.21], [0.09, -0.49, -0.05], tint, sky, blk_v, em);
        }
    }
}

fn block_swatch_color(id: BlockId) -> [f32; 3] {
    id.swatch_rgb()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_clean_indexed_explorer_mesh() {
        let pose = CharacterPose {
            feet_pos: Vec3::new(10.0, 112.0, -5.0),
            body_yaw: 0.4,
            head_rel_yaw: 0.1,
            head_pitch: -0.2,
            torso_lean: 0.05,
            stride_bob: 0.02,
            left_arm_pitch: 0.2,
            right_arm_pitch: 0.4,
            left_arm_roll: -0.08,
            right_arm_roll: 0.08,
            left_leg_pitch: -0.25,
            right_leg_pitch: 0.25,
            cape_pitch: 0.3,
            held_block: BlockId::Torch,
            held_light_on: true,
            sky_light: 15,
            block_light: 8,
        };
        let (verts, idx) = build_character_mesh(&pose);
        assert!(verts.len() > 300);
        assert_eq!(idx.len() % 3, 0);
        assert!(idx.iter().all(|&i| (i as usize) < verts.len()));
    }
}
