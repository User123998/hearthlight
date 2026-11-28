//! Articulated explorer skeletal pose & procedural locomotion animation.

use crate::maths::Vec3;
use crate::world::block::BlockId;

/// Pose snapshot consumed by `render::character` to emit the articulated voxel mesh.
#[derive(Copy, Clone, Debug)]
pub struct CharacterPose {
    pub feet_pos: Vec3,
    pub body_yaw: f32,
    pub head_rel_yaw: f32,
    pub head_pitch: f32,
    pub torso_lean: f32,
    pub stride_bob: f32,
    pub left_arm_pitch: f32,
    pub right_arm_pitch: f32,
    pub left_arm_roll: f32,
    pub right_arm_roll: f32,
    pub left_leg_pitch: f32,
    pub right_leg_pitch: f32,
    pub cape_pitch: f32,
    pub held_block: BlockId,
    pub held_light_on: bool,
    pub sky_light: u8,
    pub block_light: u8,
}

/// Stateful procedural animator for the Cloaked Explorer character.
#[derive(Clone, Debug)]
pub struct CharacterAnimator {
    body_yaw: f32,
    walk_phase: f32,
    walk_blend: f32,
    air_blend: f32,
    swim_blend: f32,
    idle_time: f32,
    swing_timer: f32,
}

impl CharacterAnimator {
    const SWING_DURATION: f32 = 0.28;

    pub fn new(initial_yaw: f32) -> Self {
        Self {
            body_yaw: initial_yaw,
            walk_phase: 0.0,
            walk_blend: 0.0,
            air_blend: 0.0,
            swim_blend: 0.0,
            idle_time: 0.0,
            swing_timer: 0.0,
        }
    }

    pub fn trigger_swing(&mut self) {
        self.swing_timer = Self::SWING_DURATION;
    }

    pub fn snap_yaw(&mut self, yaw: f32) {
        self.body_yaw = yaw.rem_euclid(std::f32::consts::TAU);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        feet_pos: Vec3,
        vel: Vec3,
        head_yaw: f32,
        head_pitch: f32,
        on_ground: bool,
        in_water: bool,
        flying: bool,
        held_block: BlockId,
        held_light_on: bool,
        sky_light: u8,
        block_light: u8,
        dt: f32,
    ) -> CharacterPose {
        let dt = dt.clamp(0.0, 0.05);
        self.idle_time += dt;
        if self.swing_timer > 0.0 {
            self.swing_timer = (self.swing_timer - dt).max(0.0);
        }

        let horiz_sq = vel.x * vel.x + vel.z * vel.z;
        let horiz_speed = horiz_sq.sqrt();

        // Turn torso smoothly toward movement direction when moving; clamp within 40 deg when idle
        if horiz_speed > 0.45 {
            let move_yaw = vel.x.atan2(-vel.z).rem_euclid(std::f32::consts::TAU);
            // If strafing backwards relative to look direction, keep body roughly aligned forward
            let diff_to_head = shortest_angle_diff(head_yaw, move_yaw);
            let target_body = if diff_to_head.abs() > 1.85 {
                head_yaw
            } else {
                move_yaw
            };
            let turn_alpha = 1.0 - (-12.0 * dt).exp();
            self.body_yaw = wrap_angle(self.body_yaw + shortest_angle_diff(self.body_yaw, target_body) * turn_alpha);
        } else {
            let diff = shortest_angle_diff(self.body_yaw, head_yaw);
            let limit = 0.68;
            if diff.abs() > limit {
                let excess = diff - diff.signum() * limit;
                self.body_yaw = wrap_angle(self.body_yaw + excess);
            }
        }

        let rate = 1.0 - (-11.0 * dt).exp();
        let target_walk = (horiz_speed / 5.5).clamp(0.0, 1.25);
        let target_air = if !on_ground && !in_water { 1.0 } else { 0.0 };
        let target_swim = if in_water { 1.0 } else { 0.0 };

        self.walk_blend += (target_walk - self.walk_blend) * rate;
        self.air_blend += (target_air - self.air_blend) * rate;
        self.swim_blend += (target_swim - self.swim_blend) * rate;

        if horiz_speed > 0.18 {
            self.walk_phase = (self.walk_phase + (horiz_speed * 1.9 + 1.2) * dt)
                % std::f32::consts::TAU;
        } else {
            self.walk_phase *= (-6.0 * dt).exp();
        }

        let stride = self.walk_phase.sin() * self.walk_blend;
        let breath = (self.idle_time * 2.1).sin();

        let swing_t = self.swing_timer / Self::SWING_DURATION;
        let swing_arc = (swing_t * std::f32::consts::PI).sin() * 1.35;

        // Forward torso lean when sprinting or flying fast
        let sprint_lean = ((horiz_speed - 5.2).max(0.0) * 0.045).min(0.22);
        let fly_lean = if flying { 0.24 } else { 0.0 };
        let torso_lean = sprint_lean + fly_lean + self.swim_blend * 0.35;

        let stride_bob = if on_ground && !in_water {
            (self.walk_phase * 2.0).sin().abs() * 0.045 * self.walk_blend.min(1.0)
        } else {
            0.0
        };

        let left_leg_pitch = stride * 0.72 + self.air_blend * 0.16;
        let right_leg_pitch = -stride * 0.72 - self.air_blend * 0.22;

        // Left arm swings opposite to left leg; right arm holds torch/block out slightly when lit!
        let left_arm_pitch = -stride * 0.62 - self.air_blend * 0.25 + breath * 0.03;
        let mut right_arm_pitch = stride * 0.52 - self.air_blend * 0.18 - breath * 0.03 + swing_arc;
        if held_light_on && held_block.held_light_spec().is_some() {
            right_arm_pitch = right_arm_pitch * 0.4 + 0.58 + swing_arc;
        }

        let arm_flare = 0.08 + breath * 0.02 + self.air_blend * 0.22;
        let cape_pitch = 0.14
            + self.walk_blend * 0.32
            + (vel.y.max(-10.0).min(0.0).abs() * 0.045)
            + (self.idle_time * 3.1).sin() * 0.04;

        CharacterPose {
            feet_pos,
            body_yaw: self.body_yaw,
            head_rel_yaw: shortest_angle_diff(self.body_yaw, head_yaw).clamp(-0.95, 0.95),
            head_pitch: head_pitch.clamp(-1.05, 1.05),
            torso_lean,
            stride_bob,
            left_arm_pitch,
            right_arm_pitch,
            left_arm_roll: -arm_flare,
            right_arm_roll: arm_flare,
            left_leg_pitch,
            right_leg_pitch,
            cape_pitch,
            held_block,
            held_light_on,
            sky_light,
            block_light,
        }
    }
}

#[inline]
fn wrap_angle(a: f32) -> f32 {
    a.rem_euclid(std::f32::consts::TAU)
}

#[inline]
fn shortest_angle_diff(from: f32, to: f32) -> f32 {
    let mut diff = (to - from).rem_euclid(std::f32::consts::TAU);
    if diff > std::f32::consts::PI {
        diff -= std::f32::consts::TAU;
    }
    diff
}
