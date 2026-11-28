//! CPU worker budgeting, rolling frame timing telemetry, and RAM/VRAM usage tracking.

use crate::render::quality::GraphicsQuality;

pub const FRAME_HISTORY_LEN: usize = 64;

/// Tracks rolling frame-time metrics and coordinates CPU/RAM/VRAM operating budgets.
#[derive(Clone, Debug)]
pub struct ResourceGovernor {
    pub frame_ms: [f32; FRAME_HISTORY_LEN],
    cursor: usize,
    filled: usize,
    pub loaded_chunks: usize,
    pub cached_regions: usize,
    pub vram_used_bytes: u64,
    pub vram_capacity_bytes: u64,
    pub vram_slabs: usize,
    pub pending_uploads: usize,
    pub active_sections: usize,
    pub visible_sections: usize,
    pub gen_workers: usize,
    pub mesh_workers: usize,
}

impl ResourceGovernor {
    pub fn new() -> Self {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        let gen_workers = (cores / 2).clamp(2, 4);
        let mesh_workers = (cores.saturating_sub(gen_workers).saturating_sub(1)).clamp(1, 3);
        Self {
            frame_ms: [16.6; FRAME_HISTORY_LEN],
            cursor: 0,
            filled: 0,
            loaded_chunks: 0,
            cached_regions: 0,
            vram_used_bytes: 0,
            vram_capacity_bytes: 0,
            vram_slabs: 0,
            pending_uploads: 0,
            active_sections: 0,
            visible_sections: 0,
            gen_workers,
            mesh_workers,
        }
    }

    pub fn record_frame(&mut self, dt_sec: f32) {
        let ms = (dt_sec * 1000.0).clamp(0.1, 250.0);
        self.frame_ms[self.cursor] = ms;
        self.cursor = (self.cursor + 1) % FRAME_HISTORY_LEN;
        if self.filled < FRAME_HISTORY_LEN {
            self.filled += 1;
        }
    }

    pub fn avg_ms(&self) -> f32 {
        let n = self.filled.max(1);
        let sum: f32 = self.frame_ms[..n].iter().sum();
        sum / n as f32
    }

    pub fn avg_fps(&self) -> f32 {
        (1000.0 / self.avg_ms().max(0.01)).clamp(0.0, 9999.0)
    }

    /// Adaptive upload budget per frame derived from the selected graphics preset and recent frametime headroom.
    pub fn adaptive_upload_budget(&self, quality: GraphicsQuality) -> usize {
        let base = quality.profile().upload_budget_per_frame;
        let avg = self.avg_ms();
        if avg > 22.0 {
            (base / 2).max(3)
        } else if avg > 17.5 {
            (base * 3 / 4).max(4)
        } else {
            base
        }
    }

    /// Approximate CPU RAM held by resident voxel chunk columns + snapshots (~144 KiB per column).
    pub fn estimated_chunk_ram_mib(&self) -> f32 {
        const BYTES_PER_COLUMN: f32 = 148_000.0;
        (self.loaded_chunks as f32 * BYTES_PER_COLUMN + self.cached_regions as f32 * 512.0 * 1024.0)
            / (1024.0 * 1024.0)
    }

    pub fn vram_used_mib(&self) -> f32 {
        self.vram_used_bytes as f32 / (1024.0 * 1024.0)
    }

    pub fn vram_capacity_mib(&self) -> f32 {
        self.vram_capacity_bytes as f32 / (1024.0 * 1024.0)
    }
}

impl Default for ResourceGovernor {
    fn default() -> Self {
        Self::new()
    }
}
