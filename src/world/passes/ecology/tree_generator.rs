//! Recursive branching tree generator across neighbor-aware `ChunkWindow`
//! guaranteeing 6-face leaf connectivity, zero cross-chunk cutoffs, and canopy projection maps.

#![allow(dead_code)]

use super::canopy_floor::CanopyOutline;
use crate::maths::{fast_cos, fast_sin, LcgRandom};
use crate::world::block::{BlockId, BlockShape};
use crate::world::chunk::{ChunkWindow, CHUNK_H};
use crate::world::config::{tree_archetype, TreeArchetype, TreeBranchRule, TreeSpecies};
use std::f32::consts::{PI, TAU};

#[allow(clippy::too_many_arguments)]
pub fn grow_tree_windowed(
    window: &mut ChunkWindow<'_>,
    mut outline: Option<&mut CanopyOutline>,
    root_wx: i32,
    root_wy: i32,
    root_wz: i32,
    species: TreeSpecies,
    size_param: f32,
    seed: i64,
) {
    let cfg = tree_archetype(species);
    let mut rand = LcgRandom::new(seed ^ 0x4F2A_8913);
    rand.init_position_seed_3d(root_wx, root_wy, root_wz);

    let mut size_var = cfg.size_var;
    let size = (size_param * cfg.size_multiplier + size_var.next_float(1.0, &mut rand)).max(0.45);

    for (i, trunk) in cfg.trunks.iter().enumerate() {
        let mut branch = trunk.branch.clone();
        if rand.next_double() <= trunk.probability as f64 {
            let trunk_height = branch.die_at.next_float(1.0, &mut rand).max(0.0);
            let trunk_width_loss = branch.sample_width_loss(&mut rand);
            let angle_v = branch.angle_vert.next_float(1.0, &mut rand);
            let angle_h = branch.angle_hori.next_float(1.0, &mut rand);
            let start_w = size * branch.width_multiplier;

            if !branch.no_logs {
                place_tree_voxel_clipped(window, root_wx, root_wy, root_wz, cfg.log, true);
            }

            grow_branch(
                window,
                outline.as_deref_mut(),
                &cfg,
                &mut rand,
                0,
                i,
                root_wx,
                root_wy,
                root_wz,
                trunk.dx,
                0.0,
                trunk.dz,
                root_wx + trunk.dx.floor() as i32,
                root_wy,
                root_wz + trunk.dz.floor() as i32,
                angle_v,
                angle_h,
                start_w,
                trunk_height,
                trunk_width_loss,
                species,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn grow_branch(
    window: &mut ChunkWindow<'_>,
    mut outline: Option<&mut CanopyOutline>,
    cfg: &TreeArchetype,
    rand: &mut LcgRandom,
    depth: usize,
    trunk_idx: usize,
    base_x: i32,
    base_y: i32,
    base_z: i32,
    mut dx: f32,
    mut dy: f32,
    mut dz: f32,
    mut prev_wx: i32,
    mut prev_wy: i32,
    mut prev_wz: i32,
    angle_ver_start: f32,
    angle_hor_start: f32,
    mut cur_width: f32,
    die_at: f32,
    trunk_width_loss: f32,
    species: TreeSpecies,
) {
    if depth > 14 {
        return;
    }

    let mut branch = if depth == 0 {
        cfg.trunks[trunk_idx.min(cfg.trunks.len() - 1)].branch.clone()
    } else {
        let bi = (depth - 1).min(cfg.branches.len().saturating_sub(1));
        cfg.branches[bi].clone()
    };

    let mut width_loss = if depth == 0 {
        trunk_width_loss
    } else {
        branch.sample_width_loss(rand)
    }
    .max(0.005);

    let width_loss_curve = branch.width_loss_curve;
    let mut branch_spacing = branch.branch_spacing.next_float(1.0, rand).max(0.04);
    let branch_start = branch.branch_start.next_float(1.0, rand);
    let branch_qty_start = branch.branch_quantity.next_float(1.0, rand);
    let branch_wmul_start = branch.branch_width_multiplier.next_float(1.0, rand);

    let mut last_rel_distance = 0.0f32;
    let total_distance = (cur_width / width_loss).max(1.0);
    let sequences_per_iter = 1.0 / total_distance;

    let mut iter = 0;
    let mut blocked_by_terrain = false;
    while cur_width > 0.0 && iter < 400 {
        iter += 1;
        cur_width -= width_loss;
        if width_loss_curve + cur_width / 20.0 < 1.0 {
            width_loss *= (width_loss_curve + cur_width / 20.0).max(0.25);
        }
        let current_seq = sequences_per_iter * (iter - 1) as f32;
        if cur_width < die_at {
            break;
        }

        let angle_ver = branch.angle_vert_evolve.next_float(angle_ver_start, current_seq);
        let angle_hor = branch.angle_hori_evolve.next_float(angle_hor_start, current_seq);
        let sin_ver = fast_sin(angle_ver);
        let cos_hor = fast_cos(angle_hor);
        let sin_hor = fast_sin(angle_hor);

        let trunk_off_x = (0.7 * sin_ver * cos_hor).clamp(-0.5, 0.5);
        let trunk_off_z = (0.7 * sin_ver * sin_hor).clamp(-0.5, 0.5);
        let ddrag = branch.gravity_drag * (dx * dx + dz * dz).sqrt();
        dx += sin_ver * cos_hor / ddrag.abs().max(1.0);
        dy += (fast_cos(angle_ver) - ddrag).clamp(-1.0, 1.0);
        dz += sin_ver * sin_hor / ddrag.abs().max(1.0);

        let is_log = !branch.no_logs && (cur_width >= 0.3 || (depth == 0 && iter <= 2));
        let wx = base_x + dx.floor() as i32;
        let wy = base_y + dy.floor() as i32;
        let wz = base_z + dz.floor() as i32;

        if wy <= 1 || wy >= CHUNK_H as i32 - 2 {
            break;
        }

        let step_block = if is_log { cfg.log } else { cfg.leaves };
        if !bridge_6_connected_step(window, prev_wx, prev_wy, prev_wz, wx, wy, wz, step_block, is_log)
        {
            blocked_by_terrain = true;
            break;
        }

        if is_log {
            place_tree_voxel_clipped(window, wx, wy, wz, cfg.log, true);
            if depth == 0 && cur_width > 0.68 {
                place_tree_voxel_clipped(window, wx + 1, wy, wz, cfg.log, true);
                place_tree_voxel_clipped(window, wx, wy, wz + 1, cfg.log, true);
                place_tree_voxel_clipped(window, wx + 1, wy, wz + 1, cfg.log, true);
            }
        } else {
            if let Some(out) = outline.as_deref_mut() {
                out.stamp_canopy(wx - base_x, wz - base_z);
            }
            place_leaf_cluster_clipped(
                window,
                wx,
                wy,
                wz,
                cfg.leaves,
                cfg.leaf_puff_radius,
                species,
                rand,
            );
        }

        prev_wx = wx;
        prev_wy = wy;
        prev_wz = wz;

        let rel_dist = (dx * dx + dy * dy + dz * dz).sqrt() / total_distance;
        if rel_dist >= branch_start && rel_dist > last_rel_distance + branch_spacing * (1.0 - rel_dist) {
            branch_spacing = branch.branch_spacing.next_float(1.0, rand).max(0.04);
            last_rel_distance = rel_dist;
            let mut bqty = if branch.branch_quantity_evolve.is_specified() {
                branch.branch_quantity_evolve.next_float(branch_qty_start, current_seq)
            } else {
                branch.branch_quantity.next_float(1.0, rand)
            }
            .max(0.0);
            if rand.next_float() < bqty.fract() {
                bqty += 1.0;
            }
            cur_width = grow_branches_here(
                window,
                outline.as_deref_mut(),
                cfg,
                rand,
                bqty as i32,
                &mut branch,
                depth + 1,
                cur_width,
                branch_wmul_start,
                current_seq,
                angle_hor,
                base_x,
                base_y,
                base_z,
                dx + trunk_off_x,
                dy,
                dz + trunk_off_z,
                wx,
                wy,
                wz,
                trunk_width_loss,
                species,
            );
        }
    }

    if iter > 0 && !blocked_by_terrain {
        let wx = base_x + dx.floor() as i32;
        let wy = base_y + dy.floor() as i32;
        let wz = base_z + dz.floor() as i32;
        if bridge_6_connected_step(window, prev_wx, prev_wy, prev_wz, wx, wy, wz, cfg.leaves, false) {
            if let Some(out) = outline.as_deref_mut() {
                out.stamp_canopy(wx - base_x, wz - base_z);
            }
            place_leaf_cluster_clipped(
                window,
                wx,
                wy,
                wz,
                cfg.leaves,
                cfg.leaf_puff_radius,
                species,
                rand,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn grow_branches_here(
    window: &mut ChunkWindow<'_>,
    mut outline: Option<&mut CanopyOutline>,
    cfg: &TreeArchetype,
    rand: &mut LcgRandom,
    mut branch_qty: i32,
    branch: &mut TreeBranchRule,
    new_depth: usize,
    mut cur_width: f32,
    branch_wmul_start: f32,
    current_seq: f32,
    angle_hor: f32,
    base_x: i32,
    base_y: i32,
    base_z: i32,
    dx: f32,
    dy: f32,
    dz: f32,
    parent_wx: i32,
    parent_wy: i32,
    parent_wz: i32,
    trunk_width_loss: f32,
    species: TreeSpecies,
) -> f32 {
    if branch_qty <= 0 {
        return cur_width;
    }
    let total_qty = branch_qty as f32;
    let base_step = if branch.branch_horizontal_angle.var >= PI * 0.8 {
        TAU / total_qty
    } else {
        0.0
    };
    let mut prev_hor = angle_hor;
    let min_hor_dist = (PI / 5.0).min(branch.branch_horizontal_angle.var / 5.0);
    let mut first = true;
    let mut idx = 0i32;

    while branch_qty > 0 {
        branch_qty -= 1;
        cur_width *= branch.branch_width_loss_mul;

        let mut hor_angle = if base_step > 0.0 {
            let jitter = (rand.next_float() - 0.5) * (base_step * 0.45);
            angle_hor + (idx as f32) * base_step + jitter
        } else {
            angle_hor + branch.branch_horizontal_angle.next_float(1.0, rand)
        };
        if base_step == 0.0 {
            let mut tries = 10;
            while !first && (hor_angle - prev_hor).abs() < min_hor_dist && tries > 0 {
                tries -= 1;
                let new_angle = angle_hor + branch.branch_horizontal_angle.next_float(1.0, rand);
                if (hor_angle - prev_hor).abs() < (new_angle - prev_hor).abs() {
                    hor_angle = new_angle;
                }
            }
        }
        idx += 1;

        let sub_width = if branch.branch_width_multiplier_evolve.is_specified() {
            cur_width
                * branch
                    .branch_width_multiplier_evolve
                    .next_float(branch_wmul_start, current_seq)
                    .max(0.05)
        } else {
            branch.branch_width_multiplier.next_float(cur_width, rand)
        };

        let child_die = if (new_depth - 1) < cfg.branches.len() {
            let mut d = cfg.branches[new_depth - 1].die_at;
            d.next_float(1.0, rand).max(0.0)
        } else {
            0.015
        };

        let child_ver = branch.branch_vertical_angle.next_float(1.0, rand);
        grow_branch(
            window,
            outline.as_deref_mut(),
            cfg,
            rand,
            new_depth,
            0,
            base_x,
            base_y,
            base_z,
            dx,
            dy,
            dz,
            parent_wx,
            parent_wy,
            parent_wz,
            child_ver,
            hor_angle,
            sub_width,
            child_die,
            trunk_width_loss,
            species,
        );

        first = false;
        prev_hor = hor_angle;
    }
    cur_width
}

#[inline]
fn is_tree_replaceable(existing: BlockId) -> bool {
    existing == BlockId::Air
        || existing.shape() == BlockShape::Cross
        || existing.is_log()
        || existing.is_leaves()
}

#[allow(clippy::too_many_arguments)]
fn bridge_6_connected_step(
    window: &mut ChunkWindow<'_>,
    mut px: i32,
    mut py: i32,
    mut pz: i32,
    tx: i32,
    ty: i32,
    tz: i32,
    block: BlockId,
    is_log: bool,
) -> bool {
    let mut safety = 0;
    while (px != tx || py != ty || pz != tz) && safety < 16 {
        safety += 1;
        if px != tx {
            px += (tx - px).signum();
        } else if pz != tz {
            pz += (tz - pz).signum();
        } else if py != ty {
            py += (ty - py).signum();
        }
        if !is_log && !is_tree_replaceable(window.get_block(px, py, pz)) {
            return false;
        }
        place_tree_voxel_clipped(window, px, py, pz, block, is_log);
    }
    is_log || is_tree_replaceable(window.get_block(tx, ty, tz))
}

#[inline]
fn place_tree_voxel_clipped(
    window: &mut ChunkWindow<'_>,
    wx: i32,
    wy: i32,
    wz: i32,
    block: BlockId,
    overwrite_leaves: bool,
) {
    if wy <= 1 || wy >= CHUNK_H as i32 - 1 || !window.in_target(wx, wz) {
        return;
    }
    let existing = window.get_block(wx, wy, wz);
    let can_replace = existing == BlockId::Air
        || existing.shape() == BlockShape::Cross
        || (overwrite_leaves && existing.is_leaves());
    if can_replace {
        window.set_block(wx, wy, wz, block);
    }
}

#[allow(clippy::too_many_arguments)]
fn place_leaf_cluster_clipped(
    window: &mut ChunkWindow<'_>,
    wx: i32,
    wy: i32,
    wz: i32,
    leaves: BlockId,
    radius: i32,
    species: TreeSpecies,
    rand: &mut LcgRandom,
) {
    let rolls = [
        rand.next_float(),
        rand.next_float(),
        rand.next_float(),
        rand.next_float(),
    ];
    let tgt_x0 = window.target_cx * 16;
    let tgt_z0 = window.target_cz * 16;
    if wx + radius < tgt_x0 || wx - radius >= tgt_x0 + 16 || wz + radius < tgt_z0 || wz - radius >= tgt_z0 + 16 {
        return;
    }
    if !is_tree_replaceable(window.get_block(wx, wy, wz)) {
        return;
    }

    place_tree_voxel_clipped(window, wx, wy, wz, leaves, false);
    for &(ox, oy, oz) in &[
        (1i32, 0i32, 0i32),
        (-1, 0, 0),
        (0, 0, 1),
        (0, 0, -1),
        (0, 1, 0),
    ] {
        place_tree_voxel_clipped(window, wx + ox, wy + oy, wz + oz, leaves, false);
    }

    let diag_connected = |w: &ChunkWindow<'_>, ox: i32, oz: i32| -> bool {
        is_tree_replaceable(w.get_block(wx + ox, wy, wz))
            || is_tree_replaceable(w.get_block(wx, wy, wz + oz))
    };

    match species {
        TreeSpecies::Acacia => {
            for &(ox, oz) in &[(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                if diag_connected(window, ox, oz) {
                    place_tree_voxel_clipped(window, wx + ox, wy, wz + oz, leaves, false);
                }
            }
            for &(ox, oz) in &[(1, 0), (-1, 0), (0, 1), (0, -1)] {
                if is_tree_replaceable(window.get_block(wx, wy + 1, wz))
                    || is_tree_replaceable(window.get_block(wx + ox, wy, wz + oz))
                {
                    place_tree_voxel_clipped(window, wx + ox, wy + 1, wz + oz, leaves, false);
                }
            }
            if radius >= 2 {
                for (i, &(ox, oz)) in [(2, 0), (-2, 0), (0, 2), (0, -2)].iter().enumerate() {
                    if rolls[i] < 0.78 && is_tree_replaceable(window.get_block(wx + ox / 2, wy, wz + oz / 2)) {
                        place_tree_voxel_clipped(window, wx + ox, wy, wz + oz, leaves, false);
                    }
                }
            }
        }
        TreeSpecies::Pine | TreeSpecies::Redwood | TreeSpecies::BaldCypress => {
            if radius >= 2 {
                for &(ox, oz) in &[(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                    if diag_connected(window, ox, oz) {
                        place_tree_voxel_clipped(window, wx + ox, wy, wz + oz, leaves, false);
                    }
                }
                if matches!(species, TreeSpecies::Redwood | TreeSpecies::BaldCypress) {
                    for (i, &(ox, oz)) in [(2, 0), (-2, 0), (0, 2), (0, -2)].iter().enumerate() {
                        if rolls[i] < 0.65 && is_tree_replaceable(window.get_block(wx + ox / 2, wy, wz + oz / 2)) {
                            place_tree_voxel_clipped(window, wx + ox, wy, wz + oz, leaves, false);
                        }
                    }
                }
            }
        }
        TreeSpecies::Oak | TreeSpecies::Birch | TreeSpecies::Maple | TreeSpecies::Shrub => {
            place_tree_voxel_clipped(window, wx, wy - 1, wz, leaves, false);
            for &(ox, oz) in &[(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                if diag_connected(window, ox, oz) {
                    place_tree_voxel_clipped(window, wx + ox, wy, wz + oz, leaves, false);
                }
            }
            if radius >= 2 {
                for (i, &(ox, oz)) in [(2, 0), (-2, 0), (0, 2), (0, -2)].iter().enumerate() {
                    if rolls[i] < 0.55 && is_tree_replaceable(window.get_block(wx + ox / 2, wy, wz + oz / 2)) {
                        place_tree_voxel_clipped(window, wx + ox, wy, wz + oz, leaves, false);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::chunk::{ColumnGenScratch, CHUNK_W};
    use std::collections::{HashSet, VecDeque};

    #[test]
    fn trees_have_zero_floating_leaves_and_match_across_chunks() {
        for species in [
            TreeSpecies::Oak,
            TreeSpecies::Birch,
            TreeSpecies::Pine,
            TreeSpecies::Maple,
            TreeSpecies::Redwood,
            TreeSpecies::Acacia,
            TreeSpecies::BaldCypress,
            TreeSpecies::Shrub,
        ] {
            let mut center = ColumnGenScratch::new(0, 0);
            let mut east = ColumnGenScratch::new(1, 0);
            let root_wx = 14;
            let root_wy = 120;
            let root_wz = 8;

            for c in [&mut center, &mut east] {
                for x in 0..CHUNK_W {
                    for z in 0..CHUNK_W {
                        c.col.set_block(x, 119, z, BlockId::MediumFertilitySoil);
                        c.terrain_hm[z * CHUNK_W + x] = 119;
                    }
                }
            }

            {
                let n0 = [None; 9];
                let mut w0 = ChunkWindow::new(&mut center, n0);
                grow_tree_windowed(&mut w0, None, root_wx, root_wy, root_wz, species, 1.0, 42);
            }
            {
                let n1 = [None; 9];
                let mut w1 = ChunkWindow::new(&mut east, n1);
                grow_tree_windowed(&mut w1, None, root_wx, root_wy, root_wz, species, 1.0, 42);
            }

            let get_b = |wx: i32, wy: i32, wz: i32| -> BlockId {
                if !(0..CHUNK_H as i32).contains(&wy) || !(0..16).contains(&wz) {
                    return BlockId::Air;
                }
                if (0..16).contains(&wx) {
                    center.col.get_block(wx as usize, wy as usize, wz as usize)
                } else if (16..32).contains(&wx) {
                    east.col.get_block((wx - 16) as usize, wy as usize, wz as usize)
                } else {
                    BlockId::Air
                }
            };

            let mut total_tree_blocks = 0usize;
            let mut visited = HashSet::new();
            let mut queue = VecDeque::new();
            queue.push_back((root_wx, root_wy, root_wz));
            visited.insert((root_wx, root_wy, root_wz));

            while let Some((x, y, z)) = queue.pop_front() {
                for (dx, dy, dz) in [(1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1)] {
                    let np = (x + dx, y + dy, z + dz);
                    if visited.contains(&np) {
                        continue;
                    }
                    let b = get_b(np.0, np.1, np.2);
                    if b != BlockId::Air && b != BlockId::MediumFertilitySoil {
                        visited.insert(np);
                        queue.push_back(np);
                    }
                }
            }

            for wx in 0..32 {
                for wy in 120..200 {
                    for wz in 0..16 {
                        let b = get_b(wx, wy, wz);
                        if b != BlockId::Air {
                            total_tree_blocks += 1;
                            assert!(
                                visited.contains(&(wx, wy, wz)),
                                "floating disconnected tree block {:?} at ({wx},{wy},{wz}) for {:?}",
                                b,
                                species
                            );
                        }
                    }
                }
            }
            assert!(total_tree_blocks > 10, "tree {:?} failed to grow", species);
        }
    }
}
