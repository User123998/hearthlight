//! Canopy outline accumulator and 7-pass Manhattan distance-field propagation (`ForestFloorSystem`)
//! converting sunlit soil/grass beneath tree canopies into `ForestFloorLeafy` and `ForestFloorSparse`.

#![allow(dead_code)]

use crate::world::block::BlockId;
use crate::world::chunk::ChunkWindow;

/// 33x33 relative canopy coverage outline (`[-16..=+16]` around a tree trunk base).
pub struct CanopyOutline {
    pub grid: [i32; 33 * 33],
}

impl CanopyOutline {
    pub fn new() -> Self {
        Self { grid: [0; 33 * 33] }
    }

    pub fn clear(&mut self) {
        self.grid.fill(0);
    }

    #[inline]
    fn add_cell(&mut self, cx: i32, cz: i32, weight: i32) {
        if (0..33).contains(&cx) && (0..33).contains(&cz) {
            self.grid[cz as usize * 33 + cx as usize] += weight;
        }
    }

    /// Stamps a weighted 5-tap horizontal + vertical diamond kernel into the outline.
    #[inline]
    pub fn stamp_canopy(&mut self, dx: i32, dz: i32) {
        let cx = dx + 16;
        let cz = dz + 16;
        if !(2..31).contains(&cx) || !(2..31).contains(&cz) {
            return;
        }
        self.add_cell(cx, cz - 1, 1);
        self.add_cell(cx - 2, cz, 1);
        self.add_cell(cx - 1, cz, 2);
        self.add_cell(cx, cz, 3);
        self.add_cell(cx + 1, cz, 2);
        self.add_cell(cx + 2, cz, 1);
        self.add_cell(cx, cz + 1, 1);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn apply_forest_floor_from_canopy(
    window: &mut ChunkWindow<'_>,
    outline: &mut CanopyOutline,
    root_wx: i32,
    root_wy: i32,
    root_wz: i32,
    forest_density_rel: f32,
    fertility_rel: f32,
    temp: f32,
    rain_rel: f32,
) {
    let forestness = forest_density_rel * forest_density_rel * 4.0 * (fertility_rel + 0.25);
    if fertility_rel <= 0.25 || forestness <= 0.4 {
        return;
    }

    let grass_level_offset = if temp > 24.0 && rain_rel > (160.0 / 255.0) {
        2
    } else {
        0
    };

    for cell in &mut outline.grid {
        *cell = ((*cell as f32) * forestness + 0.3) as i32;
    }

    // 7-pass 4-quadrant Manhattan distance decay (`o - 18`, max cap 162) matching `ForestFloorSystem`.
    for _pass in 0..7 {
        let mut no_change = true;
        for x in 0..16usize {
            for z in 0..16usize {
                if x == 0 && z == 0 {
                    continue;
                }
                let zb1 = (16 + z) * 33;
                let o1 = outline.grid[zb1 + 16 + x].min(162);
                if o1 != 0 {
                    let n1 = zb1 + 33 + 16 + x;
                    let n2 = zb1 + 17 + x;
                    if outline.grid[n1] < o1 - 18 {
                        outline.grid[n1] = o1 - 18;
                        no_change = false;
                    }
                    if outline.grid[n2] < o1 - 18 {
                        outline.grid[n2] = o1 - 18;
                        no_change = false;
                    }
                }
                let zb2 = (16 - z) * 33;
                let o2 = outline.grid[zb2 + 16 + x].min(162);
                if o2 != 0 {
                    let n1 = zb2 - 33 + 16 + x;
                    let n2 = zb2 + 17 + x;
                    if outline.grid[n1] < o2 - 18 {
                        outline.grid[n1] = o2 - 18;
                        no_change = false;
                    }
                    if outline.grid[n2] < o2 - 18 {
                        outline.grid[n2] = o2 - 18;
                        no_change = false;
                    }
                }
            }
            for j in 0..16usize {
                if x == 0 && j == 0 {
                    continue;
                }
                let zb3 = (16 + j) * 33;
                let o3 = outline.grid[zb3 + 16 - x].min(162);
                if o3 != 0 {
                    let n3 = zb3 + 33 + 16 - x;
                    let n4 = zb3 + 15 - x;
                    if outline.grid[n3] < o3 - 18 {
                        outline.grid[n3] = o3 - 18;
                        no_change = false;
                    }
                    if outline.grid[n4] < o3 - 18 {
                        outline.grid[n4] = o3 - 18;
                        no_change = false;
                    }
                }
                let zb4 = (16 - j) * 33;
                let o4 = outline.grid[zb4 + 16 - x].min(162);
                if o4 != 0 {
                    let n3 = zb4 - 33 + 16 - x;
                    let n4 = zb4 + 15 - x;
                    if outline.grid[n3] < o4 - 18 {
                        outline.grid[n3] = o4 - 18;
                        no_change = false;
                    }
                    if outline.grid[n4] < o4 - 18 {
                        outline.grid[n4] = o4 - 18;
                        no_change = false;
                    }
                }
            }
        }
        if no_change {
            break;
        }
    }

    for oz in 0..33i32 {
        let wz = root_wz + (oz - 16);
        for ox in 0..33i32 {
            let wx = root_wx + (ox - 16);
            if !window.in_target(wx, wz) {
                continue;
            }
            let mut intensity = outline.grid[oz as usize * 33 + ox as usize];
            if intensity <= 0 {
                continue;
            }
            let Some(surf_y) = window.get_terrain_height(wx, wz) else {
                continue;
            };
            if (surf_y - root_wy).abs() >= 5 {
                continue;
            }
            let soil = window.get_block(wx, surf_y, wz);
            if !soil.is_grass_soil()
                && !matches!(
                    soil,
                    BlockId::ForestFloorLeafy
                        | BlockId::ForestFloorSparse
                        | BlockId::MediumFertilitySoil
                        | BlockId::HighFertilitySoil
                        | BlockId::LowFertilitySoil
                )
            {
                continue;
            }
            let above = window.get_block(wx, surf_y + 1, wz);
            if above.is_water_like() {
                continue;
            }

            if soil == BlockId::ForestFloorLeafy {
                intensity = (intensity + 36 - 9).min(126);
            } else if soil == BlockId::ForestFloorSparse {
                intensity = (intensity + 18 - 9).min(108);
            }
            let level = grass_level_offset + intensity / 18;
            if level <= 0 {
                continue;
            }

            let floor_blk = if level >= 3 {
                BlockId::ForestFloorLeafy
            } else {
                BlockId::ForestFloorSparse
            };
            window.set_block(wx, surf_y, wz, floor_blk);

            // Shade kills dense meadow tallgrass directly underneath deep dark canopies.
            if level >= 3
                && matches!(
                    above,
                    BlockId::TallGrassShort | BlockId::TallGrassMedium | BlockId::TallGrassTall
                )
            {
                window.set_block(wx, surf_y + 1, wz, BlockId::Air);
            }
        }
    }
}
