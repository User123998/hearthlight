//! Production 1st/3rd-person camera controller with spring-arm voxel collision,
//! smoothed step-up tracking, head-bob, landing dip, FOV modulation, and crosshair aiming.

use crate::maths::{raycast_voxel, Frustum, IVec3, Mat4, RaycastHit, Vec3};

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CameraMode {
    FirstPerson = 0,
    ThirdPersonBack = 1,
    ThirdPersonFront = 2,
}

impl CameraMode {
    #[inline]
    pub fn toggle(self) -> Self {
        match self {
            Self::FirstPerson => Self::ThirdPersonBack,
            Self::ThirdPersonBack => Self::ThirdPersonFront,
            Self::ThirdPersonFront => Self::FirstPerson,
        }
    }

    #[inline]
    pub fn is_third_person(self) -> bool {
        !matches!(self, Self::FirstPerson)
    }

    #[inline]
    pub fn as_index(self) -> usize {
        self as usize
    }

    #[inline]
    pub fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::ThirdPersonBack,
            2 => Self::ThirdPersonFront,
            _ => Self::FirstPerson,
        }
    }

    #[inline]
    pub fn label(self) -> &'static str {
        match self {
            Self::FirstPerson => "First Person",
            Self::ThirdPersonBack => "Third Person (Back)",
            Self::ThirdPersonFront => "Third Person (Front)",
        }
    }
}

/// Complete gameplay + rendering camera supporting seamless 1st/3rd-person perspectives.
#[derive(Copy, Clone, Debug)]
pub struct GameCamera {
    pub mode: CameraMode,
    pub yaw: f32,
    pub pitch: f32,
    pub base_fov_deg: f32,
    pub current_fov_deg: f32,
    pub near: f32,
    pub far: f32,
    /// Third-person desired boom length in blocks.
    pub target_arm_dist: f32,
    /// Current collision-resolved boom length.
    pub current_arm_dist: f32,
    /// Smoothed character eye/shoulder pivot in world space.
    pub pivot_pos: Vec3,
    /// Final rendered camera eye position in world space.
    pub view_pos: Vec3,
    walk_bob_phase: f32,
    walk_bob_amp: f32,
    landing_dip: f32,
    sprint_fov_blend: f32,
    underwater_fov_blend: f32,
    prev_vy: f32,
    was_grounded: bool,
}

impl GameCamera {
    pub const EYE_HEIGHT: f32 = 1.62;
    pub const THIRD_PERSON_HEIGHT: f32 = 1.68;
    pub const SHOULDER_OFFSET: f32 = 0.42;

    pub fn new(feet_pos: Vec3, yaw: f32, pitch: f32) -> Self {
        let eye = feet_pos + Vec3::new(0.0, Self::EYE_HEIGHT, 0.0);
        Self {
            mode: CameraMode::FirstPerson,
            yaw,
            pitch: pitch.clamp(-1.54, 1.54),
            base_fov_deg: 72.0,
            current_fov_deg: 72.0,
            near: 0.1,
            far: 3600.0,
            target_arm_dist: 4.1,
            current_arm_dist: 4.1,
            pivot_pos: eye,
            view_pos: eye,
            walk_bob_phase: 0.0,
            walk_bob_amp: 0.0,
            landing_dip: 0.0,
            sprint_fov_blend: 0.0,
            underwater_fov_blend: 0.0,
            prev_vy: 0.0,
            was_grounded: false,
        }
    }

    pub fn sync_teleport(&mut self, feet_pos: Vec3) {
        let eye = feet_pos + Vec3::new(0.0, Self::EYE_HEIGHT, 0.0);
        self.pivot_pos = eye;
        self.view_pos = eye;
        self.landing_dip = 0.0;
        self.walk_bob_amp = 0.0;
        self.current_arm_dist = self.target_arm_dist;
    }

    #[inline]
    pub fn apply_look_delta(&mut self, dx: f32, dy: f32, sensitivity: f32) {
        let sens = 0.0021 * sensitivity;
        self.yaw = (self.yaw + dx * sens).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch - dy * sens).clamp(-1.54, 1.54);
    }

    #[inline]
    pub fn adjust_third_person_zoom(&mut self, wheel_steps: f32) {
        self.target_arm_dist = (self.target_arm_dist - wheel_steps * 0.45).clamp(2.2, 7.5);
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
    pub fn up(&self) -> Vec3 {
        self.right().cross(self.forward()).normalize()
    }

    #[inline]
    pub fn is_third_person(&self) -> bool {
        self.mode.is_third_person()
    }

    /// World-space viewing direction (reverses toward explorer face in `ThirdPersonFront`).
    #[inline]
    pub fn view_dir(&self) -> Vec3 {
        if self.mode == CameraMode::ThirdPersonFront {
            let d = self.pivot_pos + Vec3::new(0.0, 0.04, 0.0) - self.view_pos;
            if d.length_sq() > 1e-6 {
                d.normalize()
            } else {
                -self.forward()
            }
        } else {
            self.forward()
        }
    }

    /// Updates smoothed pivot height, landing dip, walk bob, FOV modulation, and spring-arm collision.
    pub fn update<F>(
        &mut self,
        feet_pos: Vec3,
        vel: Vec3,
        on_ground: bool,
        in_water: bool,
        sprinting: bool,
        flying: bool,
        dt: f32,
        mut is_solid: F,
    ) where
        F: FnMut(IVec3) -> bool,
    {
        let clamped_dt = dt.clamp(0.0, 0.05);
        let anchor_h = if self.mode.is_third_person() {
            Self::THIRD_PERSON_HEIGHT
        } else {
            Self::EYE_HEIGHT
        };
        let desired_pivot = feet_pos + Vec3::new(0.0, anchor_h, 0.0);

        // Lock XZ 1:1 with player position to avoid floaty horizontal lag; only smooth sudden ground step-ups.
        self.pivot_pos.x = desired_pivot.x;
        self.pivot_pos.z = desired_pivot.z;
        let dy = desired_pivot.y - self.pivot_pos.y;
        if on_ground && !flying && dy > 0.28 && dy < 1.15 {
            let alpha_y = 1.0 - (-32.0 * clamped_dt).exp();
            self.pivot_pos.y += dy * alpha_y;
        } else {
            self.pivot_pos.y = desired_pivot.y;
        }

        // Landing compression impulse on downward impact
        if !self.was_grounded && on_ground && self.prev_vy < -3.5 {
            let impact = (-self.prev_vy - 3.5) * 0.022;
            self.landing_dip = (self.landing_dip + impact).min(0.22);
        }
        self.landing_dip *= (-11.0 * clamped_dt).exp();
        self.prev_vy = vel.y;
        self.was_grounded = on_ground;

        // Head-bob in 1st-person while grounded & walking
        let horiz_speed = (vel.x * vel.x + vel.z * vel.z).sqrt();
        let target_bob = if on_ground && !flying && self.mode == CameraMode::FirstPerson {
            (horiz_speed / 5.5).clamp(0.0, 1.2)
        } else {
            0.0
        };
        let bob_rate = 1.0 - (-10.0 * clamped_dt).exp();
        self.walk_bob_amp += (target_bob - self.walk_bob_amp) * bob_rate;
        if horiz_speed > 0.25 && on_ground && !flying {
            self.walk_bob_phase = (self.walk_bob_phase + horiz_speed * clamped_dt * 1.95)
                % (std::f32::consts::TAU * 2.0);
        }

        // Dynamic FOV kick for sprinting & underwater clarity
        let sprint_t = if sprinting && horiz_speed > 2.5 { 1.0 } else { 0.0 };
        let water_t = if in_water { 1.0 } else { 0.0 };
        let fov_alpha = 1.0 - (-9.0 * clamped_dt).exp();
        self.sprint_fov_blend += (sprint_t - self.sprint_fov_blend) * fov_alpha;
        self.underwater_fov_blend += (water_t - self.underwater_fov_blend) * fov_alpha;
        self.current_fov_deg = (self.base_fov_deg
            + self.sprint_fov_blend * 4.5
            - self.underwater_fov_blend * 6.0)
            .clamp(45.0, 115.0);

        let pivot = self.pivot_pos - Vec3::new(0.0, self.landing_dip, 0.0);
        if self.mode == CameraMode::FirstPerson {
            let bob_y = (self.walk_bob_phase * 2.0).sin() * 0.032 * self.walk_bob_amp;
            let bob_x = self.walk_bob_phase.cos() * 0.024 * self.walk_bob_amp;
            self.view_pos = pivot + self.right() * bob_x + Vec3::new(0.0, bob_y, 0.0);
            self.current_arm_dist = 0.0;
        } else {
            let fwd = self.forward();
            let right = self.right();
            let up = self.up();

            let (shoulder_target, dir_sign) = if self.mode == CameraMode::ThirdPersonBack {
                (pivot + right * Self::SHOULDER_OFFSET + Vec3::new(0.0, 0.08, 0.0), -1.0f32)
            } else {
                // Front showcase camera sits forward of explorer looking back at their face/hat/torch
                (pivot - right * (Self::SHOULDER_OFFSET * 0.65) + Vec3::new(0.0, 0.04, 0.0), 1.0f32)
            };
            let boom_vec_origin = pivot + Vec3::new(0.0, 0.06, 0.0);
            let full_boom = shoulder_target - boom_vec_origin + fwd * (self.target_arm_dist * dir_sign);
            let desired_len = full_boom.length().max(0.5);
            let ray_dir = full_boom * (1.0 / desired_len);

            // Multi-ray near-plane clearance feeler (center + 4 chamfered guard rays)
            let mut safe_dist = desired_len;
            let probe_radius = 0.22;
            let offsets = [
                Vec3::ZERO,
                right * probe_radius + up * probe_radius,
                right * -probe_radius + up * probe_radius,
                right * probe_radius + up * -probe_radius,
                right * -probe_radius + up * -probe_radius,
            ];
            for off in offsets {
                if let Some(hit) = raycast_voxel(
                    boom_vec_origin + off * 0.35,
                    ray_dir,
                    desired_len + 0.35,
                    |v| is_solid(v),
                ) {
                    let allowed = (hit.dist - 0.28).max(0.55);
                    if allowed < safe_dist {
                        safe_dist = allowed;
                    }
                }
            }

            // Instant inward pull-in on occlusion, gentle smooth recovery outward
            let arm_rate = if safe_dist < self.current_arm_dist { 38.0 } else { 8.5 };
            let arm_alpha = 1.0 - (-arm_rate * clamped_dt).exp();
            if self.current_arm_dist < 0.2 {
                self.current_arm_dist = safe_dist;
            } else {
                self.current_arm_dist += (safe_dist - self.current_arm_dist) * arm_alpha;
            }
            self.view_pos = boom_vec_origin + ray_dir * self.current_arm_dist;
        }
    }

    /// Casts an interaction ray appropriate for `FirstPerson` or `ThirdPersonBack` perspective.
    pub fn raycast_target<F>(&self, max_reach: f32, mut is_target: F) -> Option<RaycastHit>
    where
        F: FnMut(IVec3) -> bool,
    {
        if self.mode == CameraMode::ThirdPersonFront {
            return None;
        }
        if self.mode == CameraMode::FirstPerson {
            return raycast_voxel(self.view_pos, self.forward(), max_reach, is_target);
        }
        let fwd = self.forward();
        // Skip hits closer to the camera than the player's body plane
        let min_camera_dist = (self.pivot_pos - self.view_pos).dot(fwd).max(0.0) + 0.25;
        let max_camera_dist = self.current_arm_dist + max_reach + 1.0;
        let hit = raycast_voxel(self.view_pos, fwd, max_camera_dist, |v| {
            let center = v.as_vec3() + Vec3::splat(0.5);
            let along = (center - self.view_pos).dot(fwd);
            along >= min_camera_dist && is_target(v)
        })?;
        let center = hit.block.as_vec3() + Vec3::splat(0.5);
        if (center - self.pivot_pos).length() <= max_reach + 0.8 {
            Some(hit)
        } else {
            None
        }
    }

    #[inline]
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::look_at_rh(self.view_pos, self.view_pos + self.view_dir(), Vec3::Y)
    }

    #[inline]
    pub fn proj_matrix(&self, aspect: f32) -> Mat4 {
        Mat4::perspective_vk_rev_z(self.current_fov_deg.to_radians(), aspect, self.near, self.far)
    }

    #[inline]
    pub fn frustum(&self, aspect: f32) -> Frustum {
        Frustum::from_view_proj(self.proj_matrix(aspect).mul(self.view_matrix()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn third_person_spring_arm_avoids_solid_wall_behind_player() {
        let feet = Vec3::new(0.0, 64.0, 0.0);
        let mut cam = GameCamera::new(feet, 0.0, 0.0);
        cam.mode = CameraMode::ThirdPersonBack;
        // Forward is -Z, so camera trails behind at +Z. Place wall at z >= 2.
        for _ in 0..30 {
            cam.update(
                feet,
                Vec3::ZERO,
                true,
                false,
                false,
                false,
                0.016,
                |v| v.z >= 2,
            );
        }
        assert!(cam.view_pos.z < 2.0, "camera should compress in front of z=2 wall, got {}", cam.view_pos.z);
        assert!(cam.current_arm_dist < cam.target_arm_dist);
    }

    #[test]
    fn third_person_front_looks_back_at_player() {
        let feet = Vec3::new(0.0, 64.0, 0.0);
        let mut cam = GameCamera::new(feet, 0.0, 0.0);
        cam.mode = CameraMode::ThirdPersonFront;
        for _ in 0..20 {
            cam.update(feet, Vec3::ZERO, true, false, false, false, 0.016, |_| false);
        }
        // Forward is -Z, so Front camera sits in -Z looking back (+Z) toward player face!
        assert!(cam.view_pos.z < -2.0);
        assert!(cam.view_dir().z > 0.9);
    }

    #[test]
    fn first_person_look_clamps_pitch() {
        let mut cam = GameCamera::new(Vec3::ZERO, 0.0, 0.0);
        cam.apply_look_delta(0.0, -99999.0, 1.0);
        assert!(cam.pitch <= 1.5401 && cam.pitch >= 1.539);
        cam.apply_look_delta(0.0, 99999.0, 1.0);
        assert!(cam.pitch >= -1.5401 && cam.pitch <= -1.539);
    }
}
