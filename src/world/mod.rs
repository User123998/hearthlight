//! World runtime facade: asynchronous multi-pass chunk streaming coordinator interface,
//! resident column queries, voxel raycasting, and AABB player walk collision.

#![allow(dead_code)]

pub mod atmosphere;
pub mod block;
pub mod chunk;
pub mod climate;
pub mod config;
pub mod passes;
pub mod pipeline;
pub mod regions;
pub mod storage;

pub use pipeline::coordinator::WorldEvent;

use crate::maths::{raycast_voxel, resolve_player_motion, RaycastHit, Vec3};
use crate::vulkan::PendingUpload;
use block::BlockId;
use chunk::{ChunkColumn, CHUNK_H, CHUNK_W, NUM_SECTIONS};
use pipeline::coordinator::{coordinator_loop, CoordCmd};
use pipeline::WorldPipeline;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use storage::SharedSaveProgress;

pub const DEFAULT_RENDER_RADIUS: i32 = 12;

pub struct World {
    pub seed: u64,
    pub world_dir: Option<PathBuf>,
    pub spawn_pos: Vec3,
    pub render_radius: AtomicI32,
    pipeline: WorldPipeline,
    columns: HashMap<(i32, i32), Arc<ChunkColumn>>,
    cmd_tx: SyncSender<CoordCmd>,
    event_rx: Receiver<WorldEvent>,
    coord_handle: Option<JoinHandle<()>>,
}

impl World {
    pub fn new(seed: u64) -> Self {
        Self::new_in_dir(seed, None)
    }

    pub fn new_in_dir(seed: u64, world_dir: Option<PathBuf>) -> Self {
        if let Some(ref dir) = world_dir {
            let _ = std::fs::create_dir_all(dir.join("chunks"));
        }

        let pipeline = WorldPipeline::new(seed);
        let (sx, sy, sz) = pipeline.find_safe_spawn();
        let spawn_pos = Vec3::new(sx, sy, sz);

        let (cmd_tx, cmd_rx) = mpsc::sync_channel::<CoordCmd>(256);
        let (event_tx, event_rx) = mpsc::channel::<WorldEvent>();

        let init_cx = (sx.floor() as i32).div_euclid(CHUNK_W as i32);
        let init_cz = (sz.floor() as i32).div_euclid(CHUNK_W as i32);

        let exec = Arc::clone(&pipeline.executor);
        let dir_shared = world_dir.clone();
        let coord_handle = thread::Builder::new()
            .name("world-coordinator".to_string())
            .spawn(move || {
                coordinator_loop(
                    exec,
                    dir_shared,
                    init_cx,
                    init_cz,
                    DEFAULT_RENDER_RADIUS,
                    cmd_rx,
                    event_tx,
                );
            })
            .expect("spawn world coordinator");

        Self {
            seed,
            world_dir,
            spawn_pos,
            render_radius: AtomicI32::new(DEFAULT_RENDER_RADIUS),
            pipeline,
            columns: HashMap::new(),
            cmd_tx,
            event_rx,
            coord_handle: Some(coord_handle),
        }
    }

    pub fn set_render_radius(&self, radius: i32) {
        self.render_radius.store(radius.clamp(4, 64), Ordering::Relaxed);
    }

    pub fn set_region_cache_limit(&self, cap: usize) {
        self.pipeline.set_region_cache_limit(cap);
    }

    pub fn cached_regions(&self) -> usize {
        self.pipeline.cached_region_count()
    }

    pub fn begin_save_all(&self, progress: SharedSaveProgress) {
        let _ = self.cmd_tx.send(CoordCmd::SaveAll(progress));
    }

    pub fn update_player_center(&self, pos: Vec3, forward: Vec3) {
        let cx = (pos.x.floor() as i32).div_euclid(CHUNK_W as i32);
        let cz = (pos.z.floor() as i32).div_euclid(CHUNK_W as i32);
        let radius = self.render_radius.load(Ordering::Relaxed);
        let _ = self.cmd_tx.try_send(CoordCmd::SetPlayerChunk {
            cx,
            cz,
            forward_xz: [forward.x, forward.z],
            radius,
        });
    }

    pub fn edit_block(&self, wx: i32, wy: i32, wz: i32, block: BlockId) {
        let _ = self.cmd_tx.send(CoordCmd::PlaceOrBreak { wx, wy, wz, block });
    }

    pub fn poll_events(
        &mut self,
        pending_uploads: &mut Vec<PendingUpload>,
        unloaded_sections: &mut Vec<(i32, u8, i32)>,
    ) {
        while let Ok(ev) = self.event_rx.try_recv() {
            apply_world_event(&mut self.columns, ev, pending_uploads, unloaded_sections);
        }
    }

    #[inline]
    pub fn get_block(&self, wx: i32, wy: i32, wz: i32) -> BlockId {
        if wy < 0 {
            return BlockId::Mantle;
        }
        if wy >= CHUNK_H as i32 {
            return BlockId::Air;
        }
        let cx = wx.div_euclid(CHUNK_W as i32);
        let cz = wz.div_euclid(CHUNK_W as i32);
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        match self.columns.get(&(cx, cz)) {
            Some(c) => c.get_block(lx, wy as usize, lz),
            None => BlockId::Air,
        }
    }

    #[inline]
    pub fn get_skylight_norm(&self, pos: Vec3) -> f32 {
        self.get_light_pair(pos).0 as f32 / 15.0
    }

    #[inline]
    pub fn get_light_pair(&self, pos: Vec3) -> (u8, u8) {
        let wx = pos.x.floor() as i32;
        let wy = (pos.y.floor() as i32).clamp(0, (CHUNK_H - 1) as i32);
        let wz = pos.z.floor() as i32;
        let cx = wx.div_euclid(CHUNK_W as i32);
        let cz = wz.div_euclid(CHUNK_W as i32);
        let lx = wx.rem_euclid(CHUNK_W as i32) as usize;
        let lz = wz.rem_euclid(CHUNK_W as i32) as usize;
        match self.columns.get(&(cx, cz)) {
            Some(c) => (c.get_sky(lx, wy as usize, lz), c.get_block_light(lx, wy as usize, lz)),
            None => (15, 0),
        }
    }

    pub fn sample_climate(&self, pos: Vec3) -> (f32, f32) {
        self.pipeline.sample_climate_at(
            pos.x.floor() as i32,
            pos.y.floor() as i32,
            pos.z.floor() as i32,
        )
    }

    pub fn raycast(&self, origin: Vec3, dir: Vec3, max_dist: f32) -> Option<RaycastHit> {
        raycast_voxel(origin, dir, max_dist, |v| {
            self.get_block(v.x, v.y, v.z).is_raycast_target()
        })
    }

    pub fn move_player_walk(&self, feet: Vec3, vel: Vec3, dt: f32, was_on_ground: bool) -> (Vec3, Vec3, bool) {
        resolve_player_motion(feet, vel, 0.30, 1.75, dt, was_on_ground, |v| {
            self.get_block(v.x, v.y, v.z).is_solid_collision()
        })
    }

    pub fn is_chunk_loaded_at(&self, pos: Vec3) -> bool {
        let cx = (pos.x.floor() as i32).div_euclid(CHUNK_W as i32);
        let cz = (pos.z.floor() as i32).div_euclid(CHUNK_W as i32);
        self.columns.contains_key(&(cx, cz))
    }

    pub fn loaded_columns(&self) -> usize {
        self.columns.len()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(CoordCmd::Shutdown);
        if let Some(h) = self.coord_handle.take() {
            let _ = h.join();
        }
    }
}

fn apply_world_event(
    columns: &mut HashMap<(i32, i32), Arc<ChunkColumn>>,
    ev: WorldEvent,
    pending_uploads: &mut Vec<PendingUpload>,
    unloaded_sections: &mut Vec<(i32, u8, i32)>,
) {
    match ev {
        WorldEvent::PublishColumn(col) => {
            columns.insert((col.cx, col.cz), col);
        }
        WorldEvent::UnloadColumn(cx, cz) => {
            columns.remove(&(cx, cz));
            pending_uploads.retain(|u| u.key.0 != cx || u.key.2 != cz);
            for sy in 0..NUM_SECTIONS {
                unloaded_sections.push((cx, sy as u8, cz));
            }
        }
        WorldEvent::UploadMesh(mesh) => {
            if columns.contains_key(&(mesh.key.0, mesh.key.2)) {
                pending_uploads.push(mesh);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_upload(cx: i32, sy: u8, cz: i32) -> PendingUpload {
        PendingUpload {
            key: (cx, sy, cz),
            epoch: 1,
            opaque_verts: Vec::new(),
            opaque_indices: Vec::new(),
            water_verts: Vec::new(),
            water_indices: Vec::new(),
        }
    }

    #[test]
    fn poll_events_drops_stale_uploads_for_unloaded_columns() {
        let mut columns = HashMap::new();
        let mut pending = Vec::new();
        let mut unloaded = Vec::new();

        apply_world_event(
            &mut columns,
            WorldEvent::UploadMesh(dummy_upload(5, 7, 5)),
            &mut pending,
            &mut unloaded,
        );
        assert!(pending.is_empty());

        apply_world_event(
            &mut columns,
            WorldEvent::PublishColumn(Arc::new(ChunkColumn::new(5, 5))),
            &mut pending,
            &mut unloaded,
        );
        apply_world_event(
            &mut columns,
            WorldEvent::UploadMesh(dummy_upload(5, 7, 5)),
            &mut pending,
            &mut unloaded,
        );
        assert_eq!(pending.len(), 1);

        apply_world_event(
            &mut columns,
            WorldEvent::UnloadColumn(5, 5),
            &mut pending,
            &mut unloaded,
        );
        assert!(pending.is_empty());
        assert_eq!(unloaded.len(), NUM_SECTIONS);
    }
}
