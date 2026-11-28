//! Neighbor-gated partial chunk staging cache supporting concurrent Pass 1 -> 2 -> 3 -> 4
//! promotion and automatic retirement of superseded intermediate scratches to bound RAM.

#![allow(dead_code)]

use crate::world::chunk::ColumnGenScratch;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub type NeighborScratches = [Option<Arc<ColumnGenScratch>>; 9];

#[inline]
pub fn to_borrowed<'a>(arcs: &'a NeighborScratches) -> [Option<&'a ColumnGenScratch>; 9] {
    [
        arcs[0].as_deref(),
        arcs[1].as_deref(),
        arcs[2].as_deref(),
        arcs[3].as_deref(),
        arcs[4].as_deref(),
        arcs[5].as_deref(),
        arcs[6].as_deref(),
        arcs[7].as_deref(),
        arcs[8].as_deref(),
    ]
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PendingStageKey {
    pub stage: u8,
    pub cx: i32,
    pub cz: i32,
}

pub enum StageTask {
    Pass1 {
        cx: i32,
        cz: i32,
    },
    Pass2 {
        cx: i32,
        cz: i32,
        center: Arc<ColumnGenScratch>,
        neighbors: NeighborScratches,
    },
    Pass3 {
        cx: i32,
        cz: i32,
        center: Arc<ColumnGenScratch>,
        neighbors: NeighborScratches,
    },
    Pass4 {
        cx: i32,
        cz: i32,
        center: Arc<ColumnGenScratch>,
        neighbors: NeighborScratches,
    },
}

#[derive(Default)]
pub struct StagingCache {
    pub pass1: HashMap<(i32, i32), Arc<ColumnGenScratch>>,
    pub pass2: HashMap<(i32, i32), Arc<ColumnGenScratch>>,
    pub pass3: HashMap<(i32, i32), Arc<ColumnGenScratch>>,
    pub finalized: HashSet<(i32, i32)>,
    pub in_flight: HashSet<PendingStageKey>,
}

impl StagingCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn gather_3x3(
        map: &HashMap<(i32, i32), Arc<ColumnGenScratch>>,
        cx: i32,
        cz: i32,
    ) -> Option<NeighborScratches> {
        let mut out: NeighborScratches = Default::default();
        for dz in -1..=1 {
            for dx in -1..=1 {
                let arc = map.get(&(cx + dx, cz + dz))?;
                let idx = ((dz + 1) * 3 + (dx + 1)) as usize;
                out[idx] = Some(Arc::clone(arc));
            }
        }
        Some(out)
    }

    /// Recursively picks the next ready prerequisite `StageTask` for target finalized chunk `(cx, cz)`.
    pub fn pop_next_task_for_target(&mut self, cx: i32, cz: i32) -> Option<StageTask> {
        self.try_schedule_pass4(cx, cz)
    }

    fn try_schedule_pass4(&mut self, cx: i32, cz: i32) -> Option<StageTask> {
        if self.finalized.contains(&(cx, cz))
            || self.in_flight.contains(&PendingStageKey { stage: 4, cx, cz })
        {
            return None;
        }
        if let Some(center) = self.pass3.get(&(cx, cz)).cloned() {
            if let Some(neighbors) = Self::gather_3x3(&self.pass3, cx, cz) {
                self.in_flight.insert(PendingStageKey { stage: 4, cx, cz });
                return Some(StageTask::Pass4 {
                    cx,
                    cz,
                    center,
                    neighbors,
                });
            }
        }
        for dz in -1..=1 {
            for dx in -1..=1 {
                let (nx, nz) = (cx + dx, cz + dz);
                if !self.pass3.contains_key(&(nx, nz)) {
                    if let Some(task) = self.try_schedule_pass3(nx, nz) {
                        return Some(task);
                    }
                }
            }
        }
        None
    }

    fn try_schedule_pass3(&mut self, cx: i32, cz: i32) -> Option<StageTask> {
        if self.pass3.contains_key(&(cx, cz))
            || self.in_flight.contains(&PendingStageKey { stage: 3, cx, cz })
        {
            return None;
        }
        if let Some(center) = self.pass2.get(&(cx, cz)).cloned() {
            if let Some(neighbors) = Self::gather_3x3(&self.pass2, cx, cz) {
                self.in_flight.insert(PendingStageKey { stage: 3, cx, cz });
                return Some(StageTask::Pass3 {
                    cx,
                    cz,
                    center,
                    neighbors,
                });
            }
        }
        for dz in -1..=1 {
            for dx in -1..=1 {
                let (nx, nz) = (cx + dx, cz + dz);
                if !self.pass2.contains_key(&(nx, nz)) {
                    if let Some(task) = self.try_schedule_pass2(nx, nz) {
                        return Some(task);
                    }
                }
            }
        }
        None
    }

    fn try_schedule_pass2(&mut self, cx: i32, cz: i32) -> Option<StageTask> {
        if self.pass2.contains_key(&(cx, cz))
            || self.in_flight.contains(&PendingStageKey { stage: 2, cx, cz })
        {
            return None;
        }
        if let Some(center) = self.pass1.get(&(cx, cz)).cloned() {
            if let Some(neighbors) = Self::gather_3x3(&self.pass1, cx, cz) {
                self.in_flight.insert(PendingStageKey { stage: 2, cx, cz });
                return Some(StageTask::Pass2 {
                    cx,
                    cz,
                    center,
                    neighbors,
                });
            }
        }
        for dz in -1..=1 {
            for dx in -1..=1 {
                let (nx, nz) = (cx + dx, cz + dz);
                if !self.pass1.contains_key(&(nx, nz))
                    && !self.in_flight.contains(&PendingStageKey {
                        stage: 1,
                        cx: nx,
                        cz: nz,
                    })
                {
                    self.in_flight.insert(PendingStageKey {
                        stage: 1,
                        cx: nx,
                        cz: nz,
                    });
                    return Some(StageTask::Pass1 { cx: nx, cz: nz });
                }
            }
        }
        None
    }

    /// Drops intermediate Pass 1/2/3 buffers once all surrounding consumer chunks have promoted
    /// or exited the active loading horizon, keeping memory bounded even at `render_radius = 64`.
    pub fn prune(&mut self, center_cx: i32, center_cz: i32, max_radius: i32) {
        let r_lim = max_radius + 5;
        let is_in_horizon = |x: i32, z: i32| {
            (x - center_cx).abs() <= r_lim && (z - center_cz).abs() <= r_lim
        };

        self.pass1.retain(|&(x, z), _| {
            if !is_in_horizon(x, z) {
                return false;
            }
            let all_consumed = (-1..=1).all(|dz| {
                (-1..=1).all(|dx| {
                    let k = (x + dx, z + dz);
                    self.pass2.contains_key(&k) || self.pass3.contains_key(&k) || self.finalized.contains(&k)
                })
            });
            !all_consumed
        });

        self.pass2.retain(|&(x, z), _| {
            if !is_in_horizon(x, z) {
                return false;
            }
            let all_consumed = (-1..=1).all(|dz| {
                (-1..=1).all(|dx| {
                    let k = (x + dx, z + dz);
                    self.pass3.contains_key(&k) || self.finalized.contains(&k)
                })
            });
            !all_consumed
        });

        self.pass3.retain(|&(x, z), _| {
            if !is_in_horizon(x, z) {
                return false;
            }
            let all_consumed = (-1..=1).all(|dz| {
                (-1..=1).all(|dx| self.finalized.contains(&(x + dx, z + dz)))
            });
            !all_consumed
        });

        self.finalized.retain(|&(x, z)| {
            (x - center_cx).abs() <= max_radius + 4 && (z - center_cz).abs() <= max_radius + 4
        });
    }
}
