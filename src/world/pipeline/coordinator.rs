//! Asynchronous spiral chunk streaming coordinator driving worker pools for
//! disk load / multi-pass worldgen, cross-chunk lighting, section meshing, and dirty saves.

#![allow(dead_code)]

use super::stages::StageExecutor;
use super::staging_cache::{to_borrowed, PendingStageKey, StageTask, StagingCache};
use crate::maths::Vec3;
use crate::vulkan::PendingUpload;
use crate::world::block::BlockId;
use crate::world::chunk::{
    mesh_section, ChunkColumn, ChunkNeighborhood, ColumnGenScratch, CHUNK_W, NUM_SECTIONS,
};
use crate::world::passes::lighting::LightEngine;
use crate::world::storage::{
    chunk_to_stored, load_chunk_from_disk, save_chunks_with_progress, stored_to_chunk,
    SharedSaveProgress, StoredChunk,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

pub enum WorldEvent {
    PublishColumn(Arc<ChunkColumn>),
    UnloadColumn(i32, i32),
    UploadMesh(PendingUpload),
}

pub enum CoordCmd {
    SetPlayerChunk {
        cx: i32,
        cz: i32,
        forward_xz: [f32; 2],
        radius: i32,
    },
    PlaceOrBreak {
        wx: i32,
        wy: i32,
        wz: i32,
        block: BlockId,
    },
    SaveAll(SharedSaveProgress),
    Shutdown,
}

enum GenWorkItem {
    DiskCheckOrPass1 { cx: i32, cz: i32 },
    Stage(StageTask),
}

enum GenResult {
    FromDisk {
        col: ChunkColumn,
    },
    Pass1Done {
        cx: i32,
        cz: i32,
        scratch: ColumnGenScratch,
    },
    Pass2Done {
        cx: i32,
        cz: i32,
        scratch: ColumnGenScratch,
    },
    Pass3Done {
        cx: i32,
        cz: i32,
        scratch: ColumnGenScratch,
    },
    Pass4Done {
        col: ChunkColumn,
    },
}

struct MeshJob {
    hood: ChunkNeighborhood,
    sy: u8,
    epoch: u64,
}

#[allow(clippy::too_many_arguments)]
pub fn coordinator_loop(
    executor: Arc<StageExecutor>,
    world_dir: Option<PathBuf>,
    init_cx: i32,
    init_cz: i32,
    default_render_radius: i32,
    cmd_rx: Receiver<CoordCmd>,
    event_tx: Sender<WorldEvent>,
) {
    let cpus = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    let gen_workers = (cpus.saturating_sub(2)).clamp(2, 6);
    let mesh_workers = (cpus / 2).clamp(2, 4);

    let (gen_job_tx, gen_job_rx) = mpsc::sync_channel::<GenWorkItem>(512);
    let (gen_done_tx, gen_done_rx) = mpsc::sync_channel::<GenResult>(512);
    let gen_job_rx = Arc::new(Mutex::new(gen_job_rx));

    let mut handles = Vec::with_capacity(gen_workers + mesh_workers);
    for wi in 0..gen_workers {
        let rx = Arc::clone(&gen_job_rx);
        let tx = gen_done_tx.clone();
        let exec = Arc::clone(&executor);
        let dir_opt = world_dir.clone();
        handles.push(
            thread::Builder::new()
                .name(format!("worldgen-worker-{wi}"))
                .spawn(move || loop {
                    let job = {
                        let guard = rx.lock().unwrap();
                        guard.recv()
                    };
                    let Ok(item) = job else {
                        break;
                    };
                    let out = match item {
                        GenWorkItem::DiskCheckOrPass1 { cx, cz } => {
                            if let Some(ref dir) = dir_opt {
                                if let Some(stored) = load_chunk_from_disk(dir, cx, cz) {
                                    GenResult::FromDisk {
                                        col: stored_to_chunk(&stored),
                                    }
                                } else {
                                    GenResult::Pass1Done {
                                        cx,
                                        cz,
                                        scratch: exec.run_pass_1(cx, cz),
                                    }
                                }
                            } else {
                                GenResult::Pass1Done {
                                    cx,
                                    cz,
                                    scratch: exec.run_pass_1(cx, cz),
                                }
                            }
                        }
                        GenWorkItem::Stage(task) => match task {
                            StageTask::Pass1 { cx, cz } => GenResult::Pass1Done {
                                cx,
                                cz,
                                scratch: exec.run_pass_1(cx, cz),
                            },
                            StageTask::Pass2 {
                                cx,
                                cz,
                                center,
                                neighbors,
                            } => {
                                let owned = Arc::try_unwrap(center)
                                    .unwrap_or_else(|arc| (*arc).clone());
                                GenResult::Pass2Done {
                                    cx,
                                    cz,
                                    scratch: exec.run_pass_2(owned, to_borrowed(&neighbors)),
                                }
                            }
                            StageTask::Pass3 {
                                cx,
                                cz,
                                center,
                                neighbors,
                            } => {
                                let owned = Arc::try_unwrap(center)
                                    .unwrap_or_else(|arc| (*arc).clone());
                                GenResult::Pass3Done {
                                    cx,
                                    cz,
                                    scratch: exec.run_pass_3(owned, to_borrowed(&neighbors)),
                                }
                            }
                            StageTask::Pass4 {
                                cx: _,
                                cz: _,
                                center,
                                neighbors,
                            } => {
                                let owned = Arc::try_unwrap(center)
                                    .unwrap_or_else(|arc| (*arc).clone());
                                GenResult::Pass4Done {
                                    col: exec.run_pass_4(owned, to_borrowed(&neighbors)),
                                }
                            }
                        },
                    };
                    if tx.send(out).is_err() {
                        break;
                    }
                })
                .unwrap(),
        );
    }
    drop(gen_done_tx);

    let (mesh_job_tx, mesh_job_rx) = mpsc::sync_channel::<MeshJob>(1024);
    let (mesh_done_tx, mesh_done_rx) = mpsc::sync_channel::<PendingUpload>(1024);
    let mesh_job_rx = Arc::new(Mutex::new(mesh_job_rx));

    for wi in 0..mesh_workers {
        let rx = Arc::clone(&mesh_job_rx);
        let tx = mesh_done_tx.clone();
        handles.push(
            thread::Builder::new()
                .name(format!("mesh-worker-{wi}"))
                .spawn(move || loop {
                    let job = {
                        let guard = rx.lock().unwrap();
                        guard.recv()
                    };
                    match job {
                        Ok(job) => {
                            let upload = mesh_section(&job.hood, job.sy, job.epoch);
                            if tx.send(upload).is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                })
                .unwrap(),
        );
    }
    drop(mesh_done_tx);

    let mut chunks: HashMap<(i32, i32), ChunkColumn> = HashMap::new();
    let mut snapshots: HashMap<(i32, i32), Arc<ChunkColumn>> = HashMap::new();
    let mut staging = StagingCache::new();
    let mut disk_checked: HashSet<(i32, i32)> = HashSet::new();
    let mut dirty_chunks: HashSet<(i32, i32)> = HashSet::new();
    let mut deferred_mesh: HashSet<(i32, u8, i32)> = HashSet::new();
    let mut light_engine = LightEngine::new();
    let mut player_cx = init_cx;
    let mut player_cz = init_cz;
    let mut render_radius = default_render_radius;
    let mut forward_xz = [0.0f32, -1.0f32];
    let mut gen_queue: Vec<(i32, i32)> = Vec::new();
    let mut last_scan_state: Option<(i32, i32, i32)> = None;
    let mut last_rebuild_inst = std::time::Instant::now();
    let mut running = true;

    while running {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                CoordCmd::SetPlayerChunk {
                    cx,
                    cz,
                    forward_xz: f,
                    radius,
                } => {
                    player_cx = cx;
                    player_cz = cz;
                    forward_xz = f;
                    render_radius = radius.clamp(4, 64);
                }
                CoordCmd::PlaceOrBreak { wx, wy, wz, block } => {
                    if light_engine.apply_block_edit(&mut chunks, wx, wy, wz, block) {
                        let ecx = wx.div_euclid(CHUNK_W as i32);
                        let ecz = wz.div_euclid(CHUNK_W as i32);
                        for dcz in -1..=1 {
                            for dcx in -1..=1 {
                                let k = (ecx + dcx, ecz + dcz);
                                if let Some(c) = chunks.get(&k) {
                                    dirty_chunks.insert(k);
                                    let arc = Arc::new(c.clone());
                                    snapshots.insert(k, Arc::clone(&arc));
                                    let _ = event_tx.send(WorldEvent::PublishColumn(arc));
                                }
                            }
                        }
                    }
                }
                CoordCmd::SaveAll(progress) => {
                    if let Some(ref dir) = world_dir {
                        let mut keys_to_save: HashSet<(i32, i32)> =
                            dirty_chunks.iter().copied().collect();
                        if keys_to_save.len() < 48 {
                            let mut ring: Vec<_> = chunks
                                .keys()
                                .copied()
                                .map(|k| {
                                    let dx = k.0 - player_cx;
                                    let dz = k.1 - player_cz;
                                    (dx * dx + dz * dz, k)
                                })
                                .collect();
                            ring.sort_unstable_by_key(|a| a.0);
                            for (_, k) in ring.into_iter().take(48) {
                                keys_to_save.insert(k);
                            }
                        }
                        let mut stored: Vec<StoredChunk> = Vec::with_capacity(keys_to_save.len());
                        for k in &keys_to_save {
                            if let Some(c) = chunks.get(k) {
                                stored.push(chunk_to_stored(c));
                            }
                        }
                        dirty_chunks.clear();
                        let dir_c = dir.clone();
                        thread::spawn(move || {
                            if let Err(e) = save_chunks_with_progress(&dir_c, &stored, Some(&progress))
                            {
                                let mut g = progress.lock().unwrap();
                                g.error = Some(e);
                                g.finished = true;
                                g.active = false;
                            }
                        });
                    } else {
                        let mut g = progress.lock().unwrap();
                        g.finished = true;
                        g.active = false;
                    }
                }
                CoordCmd::Shutdown => {
                    running = false;
                }
            }
        }
        if !running {
            break;
        }

        // 2. Drain multi-pass worker completions
        let mut received_any = false;
        while let Ok(res) = gen_done_rx.try_recv() {
            received_any = true;
            match res {
                GenResult::Pass1Done { cx, cz, scratch } => {
                    staging
                        .in_flight
                        .remove(&PendingStageKey { stage: 1, cx, cz });
                    if (cx - player_cx).abs() <= render_radius + 6
                        && (cz - player_cz).abs() <= render_radius + 6
                    {
                        staging.pass1.insert((cx, cz), Arc::new(scratch));
                    }
                }
                GenResult::Pass2Done { cx, cz, scratch } => {
                    staging
                        .in_flight
                        .remove(&PendingStageKey { stage: 2, cx, cz });
                    if (cx - player_cx).abs() <= render_radius + 5
                        && (cz - player_cz).abs() <= render_radius + 5
                    {
                        staging.pass2.insert((cx, cz), Arc::new(scratch));
                    }
                }
                GenResult::Pass3Done { cx, cz, scratch } => {
                    staging
                        .in_flight
                        .remove(&PendingStageKey { stage: 3, cx, cz });
                    if (cx - player_cx).abs() <= render_radius + 4
                        && (cz - player_cz).abs() <= render_radius + 4
                    {
                        staging.pass3.insert((cx, cz), Arc::new(scratch));
                    }
                }
                GenResult::Pass4Done { col } => {
                    let k = (col.cx, col.cz);
                    staging.in_flight.remove(&PendingStageKey {
                        stage: 4,
                        cx: k.0,
                        cz: k.1,
                    });
                    if (k.0 - player_cx).abs() > render_radius + 3
                        || (k.1 - player_cz).abs() > render_radius + 3
                    {
                        continue;
                    }
                    staging.finalized.insert(k);
                    if chunks.contains_key(&k) {
                        continue;
                    }
                    chunks.insert(k, col);
                    light_engine.light_new_chunk(&mut chunks, k.0, k.1);
                    for dcz in -1..=1 {
                        for dcx in -1..=1 {
                            let nk = (k.0 + dcx, k.1 + dcz);
                            if let Some(c) = chunks.get(&nk) {
                                let arc = Arc::new(c.clone());
                                snapshots.insert(nk, Arc::clone(&arc));
                                let _ = event_tx.send(WorldEvent::PublishColumn(arc));
                            }
                        }
                    }
                }
                GenResult::FromDisk { col } => {
                    let k = (col.cx, col.cz);
                    staging.in_flight.remove(&PendingStageKey {
                        stage: 1,
                        cx: k.0,
                        cz: k.1,
                    });
                    staging.in_flight.remove(&PendingStageKey {
                        stage: 4,
                        cx: k.0,
                        cz: k.1,
                    });
                    if (k.0 - player_cx).abs() > render_radius + 3
                        || (k.1 - player_cz).abs() > render_radius + 3
                    {
                        continue;
                    }
                    staging.finalized.insert(k);
                    if chunks.contains_key(&k) {
                        continue;
                    }
                    chunks.insert(k, col);
                    for sy in 0..NUM_SECTIONS as u8 {
                        deferred_mesh.insert((k.0, sy, k.1));
                    }
                    for (dcx, dcz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        if chunks.contains_key(&(k.0 + dcx, k.1 + dcz)) {
                            for sy in 0..NUM_SECTIONS as u8 {
                                deferred_mesh.insert((k.0 + dcx, sy, k.1 + dcz));
                            }
                        }
                    }
                    for dcz in -1..=1 {
                        for dcx in -1..=1 {
                            let nk = (k.0 + dcx, k.1 + dcz);
                            if let Some(c) = chunks.get(&nk) {
                                let arc = Arc::new(c.clone());
                                snapshots.insert(nk, Arc::clone(&arc));
                                let _ = event_tx.send(WorldEvent::PublishColumn(arc));
                            }
                        }
                    }
                }
            }
        }

        // 3. Forward finished meshes
        while let Ok(mesh) = mesh_done_rx.try_recv() {
            received_any = true;
            if chunks.contains_key(&(mesh.key.0, mesh.key.2))
                && (mesh.key.0 - player_cx).abs() <= render_radius + 2
                && (mesh.key.2 - player_cz).abs() <= render_radius + 2
            {
                let _ = event_tx.send(WorldEvent::UploadMesh(mesh));
            }
        }

        // 4. Dispatch ready section mesh jobs once full 3x3 snapshots exist
        for sec in light_engine.take_dirty_sections() {
            deferred_mesh.insert(sec);
        }
        let mut ready_to_mesh: Vec<(i32, u8, i32)> = Vec::new();
        deferred_mesh.retain(|&(scx, sy, scz)| {
            if !chunks.contains_key(&(scx, scz)) {
                return false;
            }
            let all_neighbors = (-1..=1)
                .all(|dcz| (-1..=1).all(|dcx| snapshots.contains_key(&(scx + dcx, scz + dcz))));
            if all_neighbors {
                ready_to_mesh.push((scx, sy, scz));
                false
            } else {
                true
            }
        });
        ready_to_mesh.sort_unstable_by_key(|&(scx, sy, scz)| {
            let dx = scx - player_cx;
            let dz = scz - player_cz;
            (dx * dx + dz * dz, (sy as i32 - 7).abs())
        });
        for (scx, sy, scz) in ready_to_mesh {
            let epoch = chunks.get(&(scx, scz)).map_or(1, |c| c.epoch);
            let mut cols: [Option<Arc<ChunkColumn>>; 9] = Default::default();
            for dcz in -1..=1 {
                for dcx in -1..=1 {
                    let idx = ((dcz + 1) * 3 + (dcx + 1)) as usize;
                    cols[idx] = snapshots.get(&(scx + dcx, scz + dcz)).cloned();
                }
            }
            if mesh_job_tx
                .try_send(MeshJob {
                    hood: ChunkNeighborhood { cx: scx, cz: scz, cols },
                    sy,
                    epoch,
                })
                .is_err()
            {
                deferred_mesh.insert((scx, sy, scz));
            }
        }

        // 5. Spiral queue scan & multi-pass prerequisite scheduling
        let gen_radius = render_radius + 1;
        let max_in_flight = (render_radius * 3).clamp(32, 96) as usize;
        let scan_key = (player_cx, player_cz, render_radius);
        let need_rebuild = last_scan_state != Some(scan_key)
            || (gen_queue.is_empty()
                && staging.in_flight.is_empty()
                && last_rebuild_inst.elapsed().as_millis() >= 250);
        if need_rebuild {
            last_scan_state = Some(scan_key);
            last_rebuild_inst = std::time::Instant::now();
            let mut candidates: Vec<(f32, i32, i32)> = Vec::new();
            let f_len = (forward_xz[0] * forward_xz[0] + forward_xz[1] * forward_xz[1])
                .sqrt()
                .max(1e-4);
            let fx = forward_xz[0] / f_len;
            let fz = forward_xz[1] / f_len;

            for dz in -gen_radius..=gen_radius {
                for dx in -gen_radius..=gen_radius {
                    let d2 = dx * dx + dz * dz;
                    if d2 > gen_radius * gen_radius {
                        continue;
                    }
                    let k = (player_cx + dx, player_cz + dz);
                    if chunks.contains_key(&k) {
                        continue;
                    }
                    let dist = (d2 as f32).sqrt().max(0.1);
                    let dot = ((dx as f32 * fx) + (dz as f32 * fz)) / dist;
                    let prio = dist - dot * 2.2;
                    candidates.push((prio, k.0, k.1));
                }
            }
            candidates.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
            gen_queue.clear();
            gen_queue.extend(candidates.into_iter().map(|(_, x, z)| (x, z)));
        }

        // Dispatch ready stages for nearest unfinished targets in `gen_queue`.
        let mut cursor = gen_queue.len();
        while staging.in_flight.len() < max_in_flight && cursor > 0 {
            cursor -= 1;
            let (tx, tz) = gen_queue[cursor];
            if chunks.contains_key(&(tx, tz)) {
                gen_queue.swap_remove(cursor);
                continue;
            }
            if world_dir.is_some()
                && disk_checked.insert((tx, tz))
                && !staging.pass1.contains_key(&(tx, tz))
            {
                let key = PendingStageKey {
                    stage: 1,
                    cx: tx,
                    cz: tz,
                };
                if !staging.in_flight.contains(&key) {
                    if gen_job_tx
                        .try_send(GenWorkItem::DiskCheckOrPass1 { cx: tx, cz: tz })
                        .is_ok()
                    {
                        staging.in_flight.insert(key);
                        continue;
                    } else {
                        disk_checked.remove(&(tx, tz));
                        break;
                    }
                }
            }
            while staging.in_flight.len() < max_in_flight {
                let Some(task) = staging.pop_next_task_for_target(tx, tz) else {
                    break;
                };
                let (st, kx, kz) = match &task {
                    StageTask::Pass1 { cx, cz } => (1u8, *cx, *cz),
                    StageTask::Pass2 { cx, cz, .. } => (2u8, *cx, *cz),
                    StageTask::Pass3 { cx, cz, .. } => (3u8, *cx, *cz),
                    StageTask::Pass4 { cx, cz, .. } => (4u8, *cx, *cz),
                };
                if gen_job_tx.try_send(GenWorkItem::Stage(task)).is_err() {
                    staging.in_flight.remove(&PendingStageKey {
                        stage: st,
                        cx: kx,
                        cz: kz,
                    });
                    break;
                }
            }
        }

        // 6. Evict distant columns, save dirty ones, and prune retired staging entries
        let unload_r2 = (render_radius + 3) * (render_radius + 3);
        let to_unload: Vec<(i32, i32)> = chunks
            .keys()
            .copied()
            .filter(|&(cx, cz)| {
                let dx = cx - player_cx;
                let dz = cz - player_cz;
                dx * dx + dz * dz > unload_r2
            })
            .collect();
        if let Some(ref dir) = world_dir {
            let mut unload_dirty: Vec<StoredChunk> = Vec::new();
            for &k in &to_unload {
                if dirty_chunks.remove(&k) {
                    if let Some(c) = chunks.get(&k) {
                        unload_dirty.push(chunk_to_stored(c));
                    }
                }
            }
            if !unload_dirty.is_empty() {
                let _ = save_chunks_with_progress(dir, &unload_dirty, None);
            }
        }
        for k in to_unload {
            dirty_chunks.remove(&k);
            disk_checked.remove(&k);
            chunks.remove(&k);
            snapshots.remove(&k);
            let _ = event_tx.send(WorldEvent::UnloadColumn(k.0, k.1));
        }

        staging.prune(player_cx, player_cz, render_radius);

        if !received_any {
            thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    drop(gen_job_tx);
    drop(mesh_job_tx);
    for h in handles {
        let _ = h.join();
    }
    let _ = Vec3::ZERO;
}
