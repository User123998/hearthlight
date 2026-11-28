#![allow(dead_code)]

use std::ops::{Add, AddAssign, Div, Mul, Neg, Sub, SubAssign};

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    #[inline]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    #[inline]
    pub fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y
    }

    #[inline]
    pub fn length_sq(self) -> f32 {
        self.dot(self)
    }

    #[inline]
    pub fn length(self) -> f32 {
        self.length_sq().sqrt()
    }

    #[inline]
    pub fn normalize(self) -> Self {
        let len = self.length();
        if len > 1e-8 {
            Self::new(self.x / len, self.y / len)
        } else {
            Self::ZERO
        }
    }
}

impl Add for Vec2 {
    type Output = Self;
    #[inline]
    fn add(self, r: Self) -> Self {
        Self::new(self.x + r.x, self.y + r.y)
    }
}

impl Sub for Vec2 {
    type Output = Self;
    #[inline]
    fn sub(self, r: Self) -> Self {
        Self::new(self.x - r.x, self.y - r.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Self;
    #[inline]
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s)
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };
    pub const ONE: Self = Self { x: 1.0, y: 1.0, z: 1.0 };
    pub const X: Self = Self { x: 1.0, y: 0.0, z: 0.0 };
    pub const Y: Self = Self { x: 0.0, y: 1.0, z: 0.0 };
    pub const Z: Self = Self { x: 0.0, y: 0.0, z: 1.0 };

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub const fn splat(v: f32) -> Self {
        Self { x: v, y: v, z: v }
    }

    #[inline]
    pub fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    #[inline]
    pub fn cross(self, rhs: Self) -> Self {
        Self {
            x: self.y * rhs.z - self.z * rhs.y,
            y: self.z * rhs.x - self.x * rhs.z,
            z: self.x * rhs.y - self.y * rhs.x,
        }
    }

    #[inline]
    pub fn length_sq(self) -> f32 {
        self.dot(self)
    }

    #[inline]
    pub fn length(self) -> f32 {
        self.length_sq().sqrt()
    }

    #[inline]
    pub fn normalize(self) -> Self {
        let len = self.length();
        if len > 1e-8 {
            Self::new(self.x / len, self.y / len, self.z / len)
        } else {
            Self::ZERO
        }
    }

    #[inline]
    pub fn lerp(self, rhs: Self, t: f32) -> Self {
        Self::new(
            self.x + (rhs.x - self.x) * t,
            self.y + (rhs.y - self.y) * t,
            self.z + (rhs.z - self.z) * t,
        )
    }

    #[inline]
    pub fn min(self, rhs: Self) -> Self {
        Self::new(self.x.min(rhs.x), self.y.min(rhs.y), self.z.min(rhs.z))
    }

    #[inline]
    pub fn max(self, rhs: Self) -> Self {
        Self::new(self.x.max(rhs.x), self.y.max(rhs.y), self.z.max(rhs.z))
    }

    #[inline]
    pub fn clamp(self, lo: Self, hi: Self) -> Self {
        self.max(lo).min(hi)
    }

    #[inline]
    pub fn hadamard(self, rhs: Self) -> Self {
        Self::new(self.x * rhs.x, self.y * rhs.y, self.z * rhs.z)
    }
}

impl Add for Vec3 {
    type Output = Self;
    #[inline]
    fn add(self, r: Self) -> Self {
        Self::new(self.x + r.x, self.y + r.y, self.z + r.z)
    }
}

impl AddAssign for Vec3 {
    #[inline]
    fn add_assign(&mut self, r: Self) {
        self.x += r.x;
        self.y += r.y;
        self.z += r.z;
    }
}

impl Sub for Vec3 {
    type Output = Self;
    #[inline]
    fn sub(self, r: Self) -> Self {
        Self::new(self.x - r.x, self.y - r.y, self.z - r.z)
    }
}

impl SubAssign for Vec3 {
    #[inline]
    fn sub_assign(&mut self, r: Self) {
        self.x -= r.x;
        self.y -= r.y;
        self.z -= r.z;
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    #[inline]
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s, self.z * s)
    }
}

impl Div<f32> for Vec3 {
    type Output = Self;
    #[inline]
    fn div(self, s: f32) -> Self {
        Self::new(self.x / s, self.y / s, self.z / s)
    }
}

impl Neg for Vec3 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Vec4 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Vec4 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0, w: 0.0 };

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32, w: f32) -> Self {
        Self { x, y, z, w }
    }

    #[inline]
    pub const fn from_vec3(v: Vec3, w: f32) -> Self {
        Self { x: v.x, y: v.y, z: v.z, w }
    }

    #[inline]
    pub fn xyz(self) -> Vec3 {
        Vec3::new(self.x, self.y, self.z)
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct IVec3 {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

impl IVec3 {
    pub const ZERO: Self = Self { x: 0, y: 0, z: 0 };

    #[inline]
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub fn as_vec3(self) -> Vec3 {
        Vec3::new(self.x as f32, self.y as f32, self.z as f32)
    }
}

impl Add for IVec3 {
    type Output = Self;
    #[inline]
    fn add(self, r: Self) -> Self {
        Self::new(self.x + r.x, self.y + r.y, self.z + r.z)
    }
}

impl Sub for IVec3 {
    type Output = Self;
    #[inline]
    fn sub(self, r: Self) -> Self {
        Self::new(self.x - r.x, self.y - r.y, self.z - r.z)
    }
}

/// Unit quaternion for smooth orientation math.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

impl Quat {
    pub const IDENTITY: Self = Self { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    #[inline]
    pub fn from_axis_angle(axis: Vec3, angle: f32) -> Self {
        let a = axis.normalize();
        let half = angle * 0.5;
        let (s, c) = half.sin_cos();
        Self { x: a.x * s, y: a.y * s, z: a.z * s, w: c }
    }

    #[inline]
    pub fn from_yaw_pitch(yaw: f32, pitch: f32) -> Self {
        let qy = Self::from_axis_angle(Vec3::Y, yaw);
        let qx = Self::from_axis_angle(Vec3::X, pitch);
        qy.mul(qx).normalize()
    }

    #[inline]
    pub fn normalize(self) -> Self {
        let len = (self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w).sqrt();
        if len > 1e-8 {
            Self { x: self.x / len, y: self.y / len, z: self.z / len, w: self.w / len }
        } else {
            Self::IDENTITY
        }
    }

    #[inline]
    pub fn mul(self, rhs: Self) -> Self {
        Self {
            x: self.w * rhs.x + self.x * rhs.w + self.y * rhs.z - self.z * rhs.y,
            y: self.w * rhs.y - self.x * rhs.z + self.y * rhs.w + self.z * rhs.x,
            z: self.w * rhs.z + self.x * rhs.y - self.y * rhs.x + self.z * rhs.w,
            w: self.w * rhs.w - self.x * rhs.x - self.y * rhs.y - self.z * rhs.z,
        }
    }

    #[inline]
    pub fn rotate_vec3(self, v: Vec3) -> Vec3 {
        let qv = Vec3::new(self.x, self.y, self.z);
        let t = qv.cross(v) * 2.0;
        v + t * self.w + qv.cross(t)
    }
}

/// Column-major 4x4 matrix matching GLSL `mat4` (`m[col][row]`).
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Mat4(pub [[f32; 4]; 4]);

impl Mat4 {
    pub const IDENTITY: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);

    #[inline]
    pub fn mul(self, rhs: Self) -> Self {
        let mut out = [[0.0f32; 4]; 4];
        for col in 0..4 {
            for row in 0..4 {
                out[col][row] = self.0[0][row] * rhs.0[col][0]
                    + self.0[1][row] * rhs.0[col][1]
                    + self.0[2][row] * rhs.0[col][2]
                    + self.0[3][row] * rhs.0[col][3];
            }
        }
        Self(out)
    }

    #[inline]
    pub fn mul_vec4(self, v: Vec4) -> Vec4 {
        Vec4::new(
            self.0[0][0] * v.x + self.0[1][0] * v.y + self.0[2][0] * v.z + self.0[3][0] * v.w,
            self.0[0][1] * v.x + self.0[1][1] * v.y + self.0[2][1] * v.z + self.0[3][1] * v.w,
            self.0[0][2] * v.x + self.0[1][2] * v.y + self.0[2][2] * v.z + self.0[3][2] * v.w,
            self.0[0][3] * v.x + self.0[1][3] * v.y + self.0[2][3] * v.z + self.0[3][3] * v.w,
        )
    }

    #[inline]
    pub fn look_at_rh(eye: Vec3, center: Vec3, up: Vec3) -> Self {
        let f = (center - eye).normalize();
        let s = f.cross(up).normalize();
        let u = s.cross(f);
        Self([
            [s.x, u.x, -f.x, 0.0],
            [s.y, u.y, -f.y, 0.0],
            [s.z, u.z, -f.z, 0.0],
            [-s.dot(eye), -u.dot(eye), f.dot(eye), 1.0],
        ])
    }

    /// Reversed-Z Vulkan perspective matrix: near -> 1.0, far -> 0.0, Y flipped for Vulkan NDC.
    #[inline]
    pub fn perspective_vk_rev_z(fov_y_rad: f32, aspect: f32, near: f32, far: f32) -> Self {
        let f = 1.0 / (fov_y_rad * 0.5).tan();
        let inv_range = 1.0 / (far - near);
        Self([
            [f / aspect.max(0.01), 0.0, 0.0, 0.0],
            [0.0, -f, 0.0, 0.0],
            [0.0, 0.0, near * inv_range, -1.0],
            [0.0, 0.0, (near * far) * inv_range, 0.0],
        ])
    }

    pub fn inverse(self) -> Self {
        let m = &self.0;
        let a2323 = m[2][2] * m[3][3] - m[3][2] * m[2][3];
        let a1323 = m[1][2] * m[3][3] - m[3][2] * m[1][3];
        let a1223 = m[1][2] * m[2][3] - m[2][2] * m[1][3];
        let a0323 = m[0][2] * m[3][3] - m[3][2] * m[0][3];
        let a0223 = m[0][2] * m[2][3] - m[2][2] * m[0][3];
        let a0123 = m[0][2] * m[1][3] - m[1][2] * m[0][3];
        let a2313 = m[2][1] * m[3][3] - m[3][1] * m[2][3];
        let a1313 = m[1][1] * m[3][3] - m[3][1] * m[1][3];
        let a1213 = m[1][1] * m[2][3] - m[2][1] * m[1][3];
        let a2312 = m[2][1] * m[3][2] - m[3][1] * m[2][2];
        let a1312 = m[1][1] * m[3][2] - m[3][1] * m[1][2];
        let a1212 = m[1][1] * m[2][2] - m[2][1] * m[1][2];
        let a0313 = m[0][1] * m[3][3] - m[3][1] * m[0][3];
        let a0213 = m[0][1] * m[2][3] - m[2][1] * m[0][3];
        let a0312 = m[0][1] * m[3][2] - m[3][1] * m[0][2];
        let a0212 = m[0][1] * m[2][2] - m[2][1] * m[0][2];
        let a0113 = m[0][1] * m[1][3] - m[1][1] * m[0][3];
        let a0112 = m[0][1] * m[1][2] - m[1][1] * m[0][2];

        let det = m[0][0] * (m[1][1] * a2323 - m[2][1] * a1323 + m[3][1] * a1223)
            - m[1][0] * (m[0][1] * a2323 - m[2][1] * a0323 + m[3][1] * a0223)
            + m[2][0] * (m[0][1] * a1323 - m[1][1] * a0323 + m[3][1] * a0123)
            - m[3][0] * (m[0][1] * a1223 - m[1][1] * a0223 + m[2][1] * a0123);

        if det.abs() < 1e-12 {
            return Self::IDENTITY;
        }
        let inv_det = 1.0 / det;

        Self([
            [
                inv_det * (m[1][1] * a2323 - m[2][1] * a1323 + m[3][1] * a1223),
                inv_det * -(m[0][1] * a2323 - m[2][1] * a0323 + m[3][1] * a0223),
                inv_det * (m[0][1] * a1323 - m[1][1] * a0323 + m[3][1] * a0123),
                inv_det * -(m[0][1] * a1223 - m[1][1] * a0223 + m[2][1] * a0123),
            ],
            [
                inv_det * -(m[1][0] * a2323 - m[2][0] * a1323 + m[3][0] * a1223),
                inv_det * (m[0][0] * a2323 - m[2][0] * a0323 + m[3][0] * a0223),
                inv_det * -(m[0][0] * a1323 - m[1][0] * a0323 + m[3][0] * a0123),
                inv_det * (m[0][0] * a1223 - m[1][0] * a0223 + m[2][0] * a0123),
            ],
            [
                inv_det * (m[1][0] * a2313 - m[2][0] * a1313 + m[3][0] * a1213),
                inv_det * -(m[0][0] * a2313 - m[2][0] * a0313 + m[3][0] * a0213),
                inv_det * (m[0][0] * a1313 - m[1][0] * a0313 + m[3][0] * a0113),
                inv_det * -(m[0][0] * a1213 - m[1][0] * a0213 + m[2][0] * a0113),
            ],
            [
                inv_det * -(m[1][0] * a2312 - m[2][0] * a1312 + m[3][0] * a1212),
                inv_det * (m[0][0] * a2312 - m[2][0] * a0312 + m[3][0] * a0212),
                inv_det * -(m[0][0] * a1312 - m[1][0] * a0312 + m[3][0] * a0112),
                inv_det * (m[0][0] * a1212 - m[1][0] * a0212 + m[2][0] * a0112),
            ],
        ])
    }
}

/// First-person camera controller supporting Euler + Quaternion basis vectors.
#[derive(Copy, Clone, Debug)]
pub struct Camera {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_deg: f32,
    pub near: f32,
    pub far: f32,
}

impl Camera {
    pub fn new(pos: Vec3, yaw: f32, pitch: f32) -> Self {
        Self {
            pos,
            yaw,
            pitch,
            fov_deg: 72.0,
            near: 0.1,
            far: 2600.0,
        }
    }

    #[inline]
    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(sy * cp, sp, -cy * cp).normalize()
    }

    #[inline]
    pub fn forward_flat(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        Vec3::new(sy, 0.0, -cy).normalize()
    }

    #[inline]
    pub fn right(&self) -> Vec3 {
        self.forward().cross(Vec3::Y).normalize()
    }

    #[inline]
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.pos, self.pos + self.forward(), Vec3::Y)
    }

    #[inline]
    pub fn proj_matrix(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_vk_rev_z(self.fov_deg.to_radians(), aspect, self.near, self.far)
    }

    #[inline]
    pub fn orientation_quat(&self) -> Quat {
        Quat::from_yaw_pitch(-self.yaw, self.pitch)
    }
}

/// 6-plane Gribb-Hartmann frustum extracted from a Vulkan `[0, 1]` View-Projection matrix.
#[derive(Copy, Clone, Debug)]
pub struct Frustum {
    pub planes: [Vec4; 6],
}

impl Frustum {
    pub fn from_view_proj(vp: Mat4) -> Self {
        let row = |r: usize| Vec4::new(vp.0[0][r], vp.0[1][r], vp.0[2][r], vp.0[3][r]);
        let r0 = row(0);
        let r1 = row(1);
        let r2 = row(2);
        let r3 = row(3);

        let add = |a: Vec4, b: Vec4| Vec4::new(a.x + b.x, a.y + b.y, a.z + b.z, a.w + b.w);
        let sub = |a: Vec4, b: Vec4| Vec4::new(a.x - b.x, a.y - b.y, a.z - b.z, a.w - b.w);
        let norm = |p: Vec4| {
            let len = (p.x * p.x + p.y * p.y + p.z * p.z).sqrt();
            if len > 1e-8 {
                Vec4::new(p.x / len, p.y / len, p.z / len, p.w / len)
            } else {
                p
            }
        };

        Self {
            planes: [
                norm(add(r3, r0)), // Left
                norm(sub(r3, r0)), // Right
                norm(add(r3, r1)), // Top/Bottom in Vulkan NDC
                norm(sub(r3, r1)), // Bottom/Top in Vulkan NDC
                norm(r2),          // Far (z_ndc >= 0)
                norm(sub(r3, r2)), // Near (z_ndc <= 1)
            ],
        }
    }

    #[inline]
    pub fn intersects_aabb(&self, min: Vec3, max: Vec3) -> bool {
        for p in &self.planes {
            let px = if p.x >= 0.0 { max.x } else { min.x };
            let py = if p.y >= 0.0 { max.y } else { min.y };
            let pz = if p.z >= 0.0 { max.z } else { min.z };
            if p.x * px + p.y * py + p.z * pz + p.w < 0.0 {
                return false;
            }
        }
        true
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct RaycastHit {
    pub block: IVec3,
    pub prev: IVec3,
    pub normal: IVec3,
    pub dist: f32,
}

/// Amanatides & Woo 3D DDA voxel ray traversal.
pub fn raycast_voxel<F>(
    origin: Vec3,
    dir: Vec3,
    max_dist: f32,
    mut is_target: F,
) -> Option<RaycastHit>
where
    F: FnMut(IVec3) -> bool,
{
    let d = dir.normalize();
    if d.length_sq() < 1e-10 {
        return None;
    }

    let mut voxel = IVec3::new(
        origin.x.floor() as i32,
        origin.y.floor() as i32,
        origin.z.floor() as i32,
    );
    let mut prev = voxel;

    let step_x = if d.x > 0.0 { 1 } else if d.x < 0.0 { -1 } else { 0 };
    let step_y = if d.y > 0.0 { 1 } else if d.y < 0.0 { -1 } else { 0 };
    let step_z = if d.z > 0.0 { 1 } else if d.z < 0.0 { -1 } else { 0 };

    let t_delta_x = if step_x != 0 { (1.0 / d.x).abs() } else { f32::INFINITY };
    let t_delta_y = if step_y != 0 { (1.0 / d.y).abs() } else { f32::INFINITY };
    let t_delta_z = if step_z != 0 { (1.0 / d.z).abs() } else { f32::INFINITY };

    let next_bound = |o: f32, v: i32, step: i32| -> f32 {
        if step > 0 { (v + 1) as f32 - o } else { o - v as f32 }
    };

    let mut t_max_x = if step_x != 0 { next_bound(origin.x, voxel.x, step_x) * t_delta_x } else { f32::INFINITY };
    let mut t_max_y = if step_y != 0 { next_bound(origin.y, voxel.y, step_y) * t_delta_y } else { f32::INFINITY };
    let mut t_max_z = if step_z != 0 { next_bound(origin.z, voxel.z, step_z) * t_delta_z } else { f32::INFINITY };

    let mut t = 0.0f32;
    let mut last_normal = IVec3::ZERO;

    for _ in 0..256 {
        if is_target(voxel) && t > 0.0 {
            return Some(RaycastHit {
                block: voxel,
                prev,
                normal: last_normal,
                dist: t,
            });
        }

        prev = voxel;
        if t_max_x <= t_max_y && t_max_x <= t_max_z {
            t = t_max_x;
            t_max_x += t_delta_x;
            voxel.x += step_x;
            last_normal = IVec3::new(-step_x, 0, 0);
        } else if t_max_y <= t_max_z {
            t = t_max_y;
            t_max_y += t_delta_y;
            voxel.y += step_y;
            last_normal = IVec3::new(0, -step_y, 0);
        } else {
            t = t_max_z;
            t_max_z += t_delta_z;
            voxel.z += step_z;
            last_normal = IVec3::new(0, 0, -step_z);
        }

        if t > max_dist {
            break;
        }
    }

    None
}

#[derive(Copy, Clone, Debug)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    #[inline]
    pub fn from_feet(feet: Vec3, half_width: f32, height: f32) -> Self {
        Self {
            min: Vec3::new(feet.x - half_width, feet.y, feet.z - half_width),
            max: Vec3::new(feet.x + half_width, feet.y + height, feet.z + half_width),
        }
    }

    #[inline]
    pub fn overlaps_voxel(&self, v: IVec3) -> bool {
        let vmin = v.as_vec3();
        let vmax = vmin + Vec3::ONE;
        self.min.x < vmax.x
            && self.max.x > vmin.x
            && self.min.y < vmax.y
            && self.max.y > vmin.y
            && self.min.z < vmax.z
            && self.max.z > vmin.z
    }
}

/// Swept axis-separated AABB collision resolution against a voxel predicate with smooth 1-block auto-step.
/// Returns `(new_feet, new_velocity, on_ground)`.
pub fn resolve_player_motion<F>(
    mut feet: Vec3,
    mut vel: Vec3,
    half_width: f32,
    height: f32,
    dt: f32,
    was_on_ground: bool,
    mut is_solid: F,
) -> (Vec3, Vec3, bool)
where
    F: FnMut(IVec3) -> bool,
{
    const EPS: f32 = 1e-4;
    let mut on_ground = false;

    // 1. Vertical Y axis
    let dy = vel.y * dt;
    if dy.abs() > 1e-7 {
        let aabb = Aabb::from_feet(feet, half_width, height);
        let x0 = (aabb.min.x + EPS).floor() as i32;
        let x1 = (aabb.max.x - EPS).floor() as i32;
        let z0 = (aabb.min.z + EPS).floor() as i32;
        let z1 = (aabb.max.z - EPS).floor() as i32;
        let mut resolved_dy = dy;

        if dy > 0.0 {
            let y0 = (aabb.max.y - EPS).floor() as i32;
            let y1 = (aabb.max.y + dy + EPS).floor() as i32;
            for vy in y0..=y1 {
                for vz in z0..=z1 {
                    for vx in x0..=x1 {
                        if is_solid(IVec3::new(vx, vy, vz)) {
                            let limit = vy as f32 - aabb.max.y - EPS;
                            if limit >= -0.05 && limit < resolved_dy {
                                resolved_dy = limit;
                            }
                        }
                    }
                }
            }
            if resolved_dy < dy {
                vel.y = 0.0;
            }
        } else {
            let y0 = (aabb.min.y + dy - EPS).floor() as i32;
            let y1 = (aabb.min.y + EPS).floor() as i32;
            for vy in (y0..=y1).rev() {
                for vz in z0..=z1 {
                    for vx in x0..=x1 {
                        if is_solid(IVec3::new(vx, vy, vz)) {
                            let limit = (vy + 1) as f32 - aabb.min.y + EPS;
                            if limit <= 0.05 && limit > resolved_dy {
                                resolved_dy = limit;
                            }
                        }
                    }
                }
            }
            if resolved_dy > dy {
                vel.y = 0.0;
                on_ground = true;
            }
        }
        feet.y += resolved_dy;
    }

    let box_free = |f: Vec3, solid: &mut F| -> bool {
        let b = Aabb::from_feet(f, half_width, height);
        let x0 = (b.min.x + EPS).floor() as i32;
        let x1 = (b.max.x - EPS).floor() as i32;
        let y0 = (b.min.y + EPS).floor() as i32;
        let y1 = (b.max.y - EPS).floor() as i32;
        let z0 = (b.min.z + EPS).floor() as i32;
        let z1 = (b.max.z - EPS).floor() as i32;
        for vy in y0..=y1 {
            for vz in z0..=z1 {
                for vx in x0..=x1 {
                    if solid(IVec3::new(vx, vy, vz)) {
                        return false;
                    }
                }
            }
        }
        true
    };

    // 2. Horizontal X axis (with smooth 1-block step-up if grounded)
    let dx = vel.x * dt;
    if dx.abs() > 1e-7 {
        let aabb = Aabb::from_feet(feet, half_width, height);
        let y0 = (aabb.min.y + EPS).floor() as i32;
        let y1 = (aabb.max.y - EPS).floor() as i32;
        let z0 = (aabb.min.z + EPS).floor() as i32;
        let z1 = (aabb.max.z - EPS).floor() as i32;
        let mut resolved_dx = dx;

        if dx > 0.0 {
            let x0 = (aabb.max.x - EPS).floor() as i32;
            let x1 = (aabb.max.x + dx + EPS).floor() as i32;
            for vx in x0..=x1 {
                for vy in y0..=y1 {
                    for vz in z0..=z1 {
                        if is_solid(IVec3::new(vx, vy, vz)) {
                            let limit = vx as f32 - aabb.max.x - EPS;
                            if limit >= -0.05 && limit < resolved_dx {
                                resolved_dx = limit;
                            }
                        }
                    }
                }
            }
        } else {
            let x0 = (aabb.min.x + dx - EPS).floor() as i32;
            let x1 = (aabb.min.x + EPS).floor() as i32;
            for vx in (x0..=x1).rev() {
                for vy in y0..=y1 {
                    for vz in z0..=z1 {
                        if is_solid(IVec3::new(vx, vy, vz)) {
                            let limit = (vx + 1) as f32 - aabb.min.x + EPS;
                            if limit <= 0.05 && limit > resolved_dx {
                                resolved_dx = limit;
                            }
                        }
                    }
                }
            }
        }

        if (resolved_dx - dx).abs() > 1e-5 && (on_ground || was_on_ground) {
            let step_feet = Vec3::new(feet.x + dx, feet.y.floor() + 1.0 + EPS, feet.z);
            if (step_feet.y - feet.y) <= 1.05 && box_free(step_feet, &mut is_solid) {
                feet = step_feet;
                on_ground = true;
            } else {
                feet.x += resolved_dx;
                vel.x = 0.0;
            }
        } else {
            feet.x += resolved_dx;
            if (resolved_dx - dx).abs() > 1e-5 {
                vel.x = 0.0;
            }
        }
    }

    // 3. Horizontal Z axis (with smooth 1-block step-up if grounded)
    let dz = vel.z * dt;
    if dz.abs() > 1e-7 {
        let aabb = Aabb::from_feet(feet, half_width, height);
        let x0 = (aabb.min.x + EPS).floor() as i32;
        let x1 = (aabb.max.x - EPS).floor() as i32;
        let y0 = (aabb.min.y + EPS).floor() as i32;
        let y1 = (aabb.max.y - EPS).floor() as i32;
        let mut resolved_dz = dz;

        if dz > 0.0 {
            let z0 = (aabb.max.z - EPS).floor() as i32;
            let z1 = (aabb.max.z + dz + EPS).floor() as i32;
            for vz in z0..=z1 {
                for vy in y0..=y1 {
                    for vx in x0..=x1 {
                        if is_solid(IVec3::new(vx, vy, vz)) {
                            let limit = vz as f32 - aabb.max.z - EPS;
                            if limit >= -0.05 && limit < resolved_dz {
                                resolved_dz = limit;
                            }
                        }
                    }
                }
            }
        } else {
            let z0 = (aabb.min.z + dz - EPS).floor() as i32;
            let z1 = (aabb.min.z + EPS).floor() as i32;
            for vz in (z0..=z1).rev() {
                for vy in y0..=y1 {
                    for vx in x0..=x1 {
                        if is_solid(IVec3::new(vx, vy, vz)) {
                            let limit = (vz + 1) as f32 - aabb.min.z + EPS;
                            if limit <= 0.05 && limit > resolved_dz {
                                resolved_dz = limit;
                            }
                        }
                    }
                }
            }
        }

        if (resolved_dz - dz).abs() > 1e-5 && (on_ground || was_on_ground) {
            let step_feet = Vec3::new(feet.x, feet.y.floor() + 1.0 + EPS, feet.z + dz);
            if (step_feet.y - feet.y) <= 1.05 && box_free(step_feet, &mut is_solid) {
                feet = step_feet;
                on_ground = true;
            } else {
                feet.z += resolved_dz;
                vel.z = 0.0;
            }
        } else {
            feet.z += resolved_dz;
            if (resolved_dz - dz).abs() > 1e-5 {
                vel.z = 0.0;
            }
        }
    }

    (feet, vel, on_ground)
}

#[inline]
pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Low-discrepancy Halton sequence in `[0, 1)` for 1-based index and prime base.
#[inline]
pub fn halton_sample(mut index_1based: u32, base: u32) -> f32 {
    let mut f = 1.0f32;
    let mut r = 0.0f32;
    let b = base.max(2) as f32;
    while index_1based > 0 {
        f /= b;
        r += f * (index_1based % base) as f32;
        index_1based /= base;
    }
    r
}

/// Returns 16-phase Halton `(2, 3)` sub-pixel jitter converted to Vulkan NDC offsets.
#[inline]
pub fn taa_jitter_ndc(frame_num: u64, width: f32, height: f32) -> (f32, f32) {
    let idx = (frame_num % 16) as u32 + 1;
    let jx_px = (halton_sample(idx, 2) - 0.5) * 0.88;
    let jy_px = (halton_sample(idx, 3) - 0.5) * 0.88;
    let w = width.max(1.0);
    let h = height.max(1.0);
    (jx_px * 2.0 / w, jy_px * 2.0 / h)
}

/// Shifts post-projection NDC `(x, y)` coordinates by `(jitter_ndc_x, jitter_ndc_y)`.
#[inline]
pub fn apply_taa_jitter(vp: Mat4, jitter_ndc_x: f32, jitter_ndc_y: f32) -> Mat4 {
    let mut out = vp;
    for c in 0..4 {
        out.0[c][0] += jitter_ndc_x * vp.0[c][3];
        out.0[c][1] += jitter_ndc_y * vp.0[c][3];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rev_z_projection_and_frustum() {
        let cam = Camera::new(Vec3::new(0.0, 70.0, 0.0), 0.0, 0.0);
        let vp = cam.proj_matrix(16.0 / 9.0).mul(cam.view_matrix());
        let inv = vp.inverse();

        let p_in = Vec4::new(0.0, 70.0, -10.0, 1.0);
        let clip = vp.mul_vec4(p_in);
        let ndc_z = clip.z / clip.w;
        assert!(ndc_z > 0.0 && ndc_z < 1.0, "ndc_z={ndc_z}");

        let round = inv.mul_vec4(clip);
        assert!((round.x / round.w - p_in.x).abs() < 1e-3);
        assert!((round.y / round.w - p_in.y).abs() < 1e-3);
        assert!((round.z / round.w - p_in.z).abs() < 1e-3);

        let frustum = Frustum::from_view_proj(vp);
        assert!(frustum.intersects_aabb(Vec3::new(-1.0, 69.0, -12.0), Vec3::new(1.0, 71.0, -8.0)));
        assert!(!frustum.intersects_aabb(Vec3::new(-1.0, 69.0, 8.0), Vec3::new(1.0, 71.0, 12.0)));
    }

    #[test]
    fn dda_raycast_hits_expected_face() {
        let hit = raycast_voxel(Vec3::new(0.5, 5.5, 0.5), Vec3::new(0.0, 0.0, -1.0), 8.0, |v| {
            v == IVec3::new(0, 5, -3)
        })
        .expect("should hit block");
        assert_eq!(hit.block, IVec3::new(0, 5, -3));
        assert_eq!(hit.prev, IVec3::new(0, 5, -2));
        assert_eq!(hit.normal, IVec3::new(0, 0, 1));
    }

    #[test]
    fn swept_aabb_lands_on_floor() {
        let (feet, vel, on_ground) = resolve_player_motion(
            Vec3::new(0.5, 10.1, 0.5),
            Vec3::new(0.0, -10.0, 0.0),
            0.3,
            1.8,
            0.05,
            false,
            |v| v.y <= 9,
        );
        assert!(on_ground);
        assert!((feet.y - 10.0).abs() < 1e-3);
        assert_eq!(vel.y, 0.0);
    }

    #[test]
    fn halton_and_taa_jitter_behave_accurately() {
        let mut mean_x = 0.0f32;
        let mut mean_y = 0.0f32;
        for i in 1..=16u32 {
            let hx = halton_sample(i, 2);
            let hy = halton_sample(i, 3);
            assert!((0.0..1.0).contains(&hx));
            assert!((0.0..1.0).contains(&hy));
            mean_x += hx;
            mean_y += hy;
        }
        mean_x /= 16.0;
        mean_y /= 16.0;
        assert!((mean_x - 0.5).abs() < 0.08, "mean_x={mean_x}");
        assert!((mean_y - 0.5).abs() < 0.08, "mean_y={mean_y}");

        let cam = Camera::new(Vec3::new(0.0, 70.0, 0.0), 0.3, -0.2);
        let vp = cam.proj_matrix(16.0 / 9.0).mul(cam.view_matrix());
        let (jx, jy) = taa_jitter_ndc(5, 1280.0, 720.0);
        let vp_jit = apply_taa_jitter(vp, jx, jy);

        let p = Vec4::new(3.0, 68.0, -14.0, 1.0);
        let c0 = vp.mul_vec4(p);
        let c1 = vp_jit.mul_vec4(p);
        assert!((c1.w - c0.w).abs() < 1e-6);
        assert!((c1.z - c0.z).abs() < 1e-6);
        assert!(((c1.x / c1.w) - (c0.x / c0.w) - jx).abs() < 1e-5);
        assert!(((c1.y / c1.w) - (c0.y / c0.w) - jy).abs() < 1e-5);
    }
}
