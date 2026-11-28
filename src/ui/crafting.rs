//! Satchel inventory (36 slots: 9 hotbar + 27 backpack), 3x3 crafting grid & recipe book.

use crate::world::block::BlockId;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct ItemStack {
    pub block: u8,
    pub count: u16,
}

impl ItemStack {
    pub const EMPTY: Self = Self { block: 0, count: 0 };

    #[inline]
    pub fn is_empty(self) -> bool {
        self.block == 0 || self.count == 0
    }

    #[inline]
    pub fn block_id(self) -> BlockId {
        BlockId::from_u8(self.block)
    }
}

#[derive(Clone, Debug)]
pub struct RecipeDef {
    pub name: &'static str,
    /// Row-major `3x3` ingredients (`0` = empty cell; compact top-left alignment also accepted if shapeless=false).
    pub grid: [u8; 9],
    pub shapeless: bool,
    pub output: ItemStack,
}

pub const RECIPES: &[RecipeDef] = &[
    RecipeDef {
        name: "Oak Planks x4",
        grid: [BlockId::OakLog as u8, 0, 0, 0, 0, 0, 0, 0, 0],
        shapeless: true,
        output: ItemStack { block: BlockId::OakPlanks as u8, count: 4 },
    },
    RecipeDef {
        name: "Birch Planks x4",
        grid: [BlockId::BirchLog as u8, 0, 0, 0, 0, 0, 0, 0, 0],
        shapeless: true,
        output: ItemStack { block: BlockId::BirchPlanks as u8, count: 4 },
    },
    RecipeDef {
        name: "Pine Planks x4",
        grid: [BlockId::PineLog as u8, 0, 0, 0, 0, 0, 0, 0, 0],
        shapeless: true,
        output: ItemStack { block: BlockId::PinePlanks as u8, count: 4 },
    },
    RecipeDef {
        name: "Maple Planks x4",
        grid: [BlockId::MapleLog as u8, 0, 0, 0, 0, 0, 0, 0, 0],
        shapeless: true,
        output: ItemStack { block: BlockId::MaplePlanks as u8, count: 4 },
    },
    RecipeDef {
        name: "Redwood Planks x4",
        grid: [BlockId::RedwoodLog as u8, 0, 0, 0, 0, 0, 0, 0, 0],
        shapeless: true,
        output: ItemStack { block: BlockId::RedwoodPlanks as u8, count: 4 },
    },
    RecipeDef {
        name: "Acacia Planks x4",
        grid: [BlockId::AcaciaLog as u8, 0, 0, 0, 0, 0, 0, 0, 0],
        shapeless: true,
        output: ItemStack { block: BlockId::AcaciaPlanks as u8, count: 4 },
    },
    RecipeDef {
        name: "Cypress Planks x4",
        grid: [BlockId::BaldCypressLog as u8, 0, 0, 0, 0, 0, 0, 0, 0],
        shapeless: true,
        output: ItemStack { block: BlockId::BaldCypressPlanks as u8, count: 4 },
    },
    RecipeDef {
        name: "Torch x4 (Peat)",
        grid: [
            BlockId::Peat as u8, 0, 0,
            BlockId::OakPlanks as u8, 0, 0,
            0, 0, 0,
        ],
        shapeless: true,
        output: ItemStack { block: BlockId::Torch as u8, count: 4 },
    },
    RecipeDef {
        name: "Torch x6 (Quartz)",
        grid: [
            BlockId::QuartzCrystals as u8, 0, 0,
            BlockId::OakPlanks as u8, 0, 0,
            0, 0, 0,
        ],
        shapeless: true,
        output: ItemStack { block: BlockId::Torch as u8, count: 6 },
    },
    RecipeDef {
        name: "Brass Lantern",
        grid: [
            BlockId::OreNativeCopper as u8, BlockId::OreNativeCopper as u8, BlockId::OreNativeCopper as u8,
            BlockId::OreNativeCopper as u8, BlockId::Torch as u8, BlockId::OreNativeCopper as u8,
            BlockId::OreNativeCopper as u8, BlockId::OreNativeCopper as u8, BlockId::OreNativeCopper as u8,
        ],
        shapeless: false,
        output: ItemStack { block: BlockId::Lantern as u8, count: 1 },
    },
    RecipeDef {
        name: "Granite Cobble x4",
        grid: [
            BlockId::Granite as u8, BlockId::Granite as u8, 0,
            BlockId::Granite as u8, BlockId::Granite as u8, 0,
            0, 0, 0,
        ],
        shapeless: false,
        output: ItemStack { block: BlockId::GraniteCobblestone as u8, count: 4 },
    },
    RecipeDef {
        name: "Sandstone Cobble x4",
        grid: [
            BlockId::Sandstone as u8, BlockId::Sandstone as u8, 0,
            BlockId::Sandstone as u8, BlockId::Sandstone as u8, 0,
            0, 0, 0,
        ],
        shapeless: false,
        output: ItemStack { block: BlockId::SandstoneCobblestone as u8, count: 4 },
    },
    RecipeDef {
        name: "Basalt Cobble x4",
        grid: [
            BlockId::Basalt as u8, BlockId::Basalt as u8, 0,
            BlockId::Basalt as u8, BlockId::Basalt as u8, 0,
            0, 0, 0,
        ],
        shapeless: false,
        output: ItemStack { block: BlockId::BasaltCobblestone as u8, count: 4 },
    },
    RecipeDef {
        name: "Packed Glacier Ice",
        grid: [
            BlockId::Snow as u8, BlockId::Snow as u8, 0,
            BlockId::Snow as u8, BlockId::Snow as u8, 0,
            0, 0, 0,
        ],
        shapeless: false,
        output: ItemStack { block: BlockId::GlacierIce as u8, count: 2 },
    },
];

/// Full player satchel + crafting table state.
#[derive(Clone, Debug)]
pub struct InventoryState {
    /// `0..9` = hotbar, `9..36` = backpack.
    pub slots: [ItemStack; 36],
    pub craft_input: [ItemStack; 9],
    pub cursor: ItemStack,
    pub selected_hotbar: usize,
}

impl InventoryState {
    pub fn starter_kit() -> Self {
        let mut slots = [ItemStack::EMPTY; 36];
        // Traveler hotbar belt: Torch, Brass Lantern, Grass Soil, Granite, Oak Log, Oak Planks, Sandstone, Limestone, Granite Cobble
        let hotbar_init = [
            (BlockId::Torch, 32),
            (BlockId::Lantern, 8),
            (BlockId::MediumFertilityGrassSoil, 32),
            (BlockId::Granite, 64),
            (BlockId::OakLog, 24),
            (BlockId::OakPlanks, 48),
            (BlockId::Sandstone, 24),
            (BlockId::Limestone, 24),
            (BlockId::GraniteCobblestone, 32),
        ];
        for (i, (b, cnt)) in hotbar_init.into_iter().enumerate() {
            slots[i] = ItemStack { block: b as u8, count: cnt };
        }
        // Explorer satchel stocked with bedrock geological stones, fertile soils, clays, ores, timber & flora
        let pack_init = [
            (BlockId::MediumFertilitySoil, 48),
            (BlockId::TerraPreta, 24),
            (BlockId::ForestFloorLeafy, 32),
            (BlockId::Peat, 24),
            (BlockId::BlueClay, 24),
            (BlockId::FireClay, 24),
            (BlockId::RedClay, 24),
            (BlockId::Andesite, 32),
            (BlockId::Basalt, 32),
            (BlockId::Peridotite, 24),
            (BlockId::RedSandstone, 24),
            (BlockId::Shale, 24),
            (BlockId::Conglomerate, 24),
            (BlockId::Chalk, 24),
            (BlockId::Slate, 24),
            (BlockId::Halite, 16),
            (BlockId::OreNativeCopper, 16),
            (BlockId::OreOlivine, 12),
            (BlockId::QuartzCrystals, 12),
            (BlockId::BirchLog, 16),
            (BlockId::PineLog, 16),
            (BlockId::MapleLog, 16),
            (BlockId::RedwoodLog, 16),
            (BlockId::OakLeaves, 32),
            (BlockId::Snow, 32),
            (BlockId::CoopersReed, 12),
            (BlockId::Fern, 12),
        ];
        for (i, (b, cnt)) in pack_init.into_iter().enumerate() {
            slots[9 + i] = ItemStack { block: b as u8, count: cnt };
        }
        Self {
            slots,
            craft_input: [ItemStack::EMPTY; 9],
            cursor: ItemStack::EMPTY,
            selected_hotbar: 0,
        }
    }

    pub fn from_raw(raw: &[(u8, u16); 36], sel: usize) -> Self {
        let mut s = Self::starter_kit();
        for i in 0..36 {
            s.slots[i] = ItemStack {
                block: raw[i].0,
                count: raw[i].1,
            };
        }
        s.selected_hotbar = sel.min(8);
        s
    }

    pub fn to_raw(&self) -> [(u8, u16); 36] {
        let mut out = [(0u8, 0u16); 36];
        for i in 0..36 {
            out[i] = (self.slots[i].block, self.slots[i].count);
        }
        out
    }

    #[inline]
    pub fn held_block(&self) -> BlockId {
        self.slots[self.selected_hotbar.min(8)].block_id()
    }

    pub fn add_block(&mut self, block: BlockId, mut amount: u16) -> u16 {
        if block == BlockId::Air || amount == 0 {
            return 0;
        }
        let bid = block as u8;
        for slot in &mut self.slots {
            if slot.block == bid && slot.count < 999 {
                let take = (999 - slot.count).min(amount);
                slot.count += take;
                amount -= take;
                if amount == 0 {
                    return 0;
                }
            }
        }
        for slot in &mut self.slots {
            if slot.is_empty() {
                let take = amount.min(999);
                *slot = ItemStack { block: bid, count: take };
                amount -= take;
                if amount == 0 {
                    return 0;
                }
            }
        }
        amount
    }

    pub fn matched_recipe(&self) -> Option<&'static RecipeDef> {
        RECIPES.iter().find(|r| recipe_matches(&self.craft_input, r))
    }

    pub fn take_crafted_output(&mut self) -> bool {
        let Some(recipe) = self.matched_recipe() else {
            return false;
        };
        let out = recipe.output;
        if !self.cursor.is_empty() && (self.cursor.block != out.block || self.cursor.count + out.count > 999) {
            return false;
        }
        for cell in &mut self.craft_input {
            if !cell.is_empty() {
                cell.count -= 1;
                if cell.count == 0 {
                    *cell = ItemStack::EMPTY;
                }
            }
        }
        if self.cursor.is_empty() {
            self.cursor = out;
        } else {
            self.cursor.count += out.count;
        }
        true
    }

    /// Auto-fills the 3x3 crafting bench using available pack/hotbar items for a clicked recipe.
    pub fn try_populate_recipe(&mut self, recipe_idx: usize) -> bool {
        let Some(recipe) = RECIPES.get(recipe_idx) else {
            return false;
        };
        self.return_craft_grid_to_pack();
        for (i, &req_id) in recipe.grid.iter().enumerate() {
            if req_id == 0 {
                continue;
            }
            if let Some(pos) = self.slots.iter().position(|s| s.block == req_id && s.count > 0) {
                self.slots[pos].count -= 1;
                if self.slots[pos].count == 0 {
                    self.slots[pos] = ItemStack::EMPTY;
                }
                self.craft_input[i] = ItemStack { block: req_id, count: 1 };
            } else {
                self.return_craft_grid_to_pack();
                return false;
            }
        }
        true
    }

    pub fn return_craft_grid_to_pack(&mut self) {
        let items = self.craft_input;
        self.craft_input = [ItemStack::EMPTY; 9];
        for it in items {
            if !it.is_empty() {
                self.add_block(it.block_id(), it.count);
            }
        }
        if !self.cursor.is_empty() {
            let cur = self.cursor;
            self.cursor = ItemStack::EMPTY;
            self.add_block(cur.block_id(), cur.count);
        }
    }

    pub fn click_slot_in_slice(cursor: &mut ItemStack, slot: &mut ItemStack, right_click: bool) {
        if right_click {
            if cursor.is_empty() && !slot.is_empty() {
                let half = (slot.count + 1) / 2;
                *cursor = ItemStack { block: slot.block, count: half };
                slot.count -= half;
                if slot.count == 0 {
                    *slot = ItemStack::EMPTY;
                }
            } else if !cursor.is_empty() && (slot.is_empty() || (slot.block == cursor.block && slot.count < 999)) {
                if slot.is_empty() {
                    *slot = ItemStack { block: cursor.block, count: 1 };
                } else {
                    slot.count += 1;
                }
                cursor.count -= 1;
                if cursor.count == 0 {
                    *cursor = ItemStack::EMPTY;
                }
            }
            return;
        }

        if cursor.is_empty() {
            if !slot.is_empty() {
                *cursor = *slot;
                *slot = ItemStack::EMPTY;
            }
        } else if slot.is_empty() {
            *slot = *cursor;
            *cursor = ItemStack::EMPTY;
        } else if slot.block == cursor.block {
            let space = 999u16.saturating_sub(slot.count);
            let move_n = space.min(cursor.count);
            slot.count += move_n;
            cursor.count -= move_n;
            if cursor.count == 0 {
                *cursor = ItemStack::EMPTY;
            }
        } else {
            std::mem::swap(cursor, slot);
        }
    }
}

fn recipe_matches(grid: &[ItemStack; 9], recipe: &RecipeDef) -> bool {
    if recipe.shapeless {
        let mut need = [0u8; 128];
        let mut have = [0u8; 128];
        for &r in &recipe.grid {
            if r > 0 && (r as usize) < 128 {
                need[r as usize] += 1;
            }
        }
        for cell in grid {
            if !cell.is_empty() {
                let idx = cell.block as usize;
                if idx >= 128 {
                    return false;
                }
                have[idx] += 1;
            }
        }
        return need == have;
    }

    // Shaped match normalized to top-left bounding box
    let bounds = |cells: &[u8; 9]| -> (usize, usize, usize, usize, bool) {
        let (mut min_x, mut min_y, mut max_x, mut max_y) = (3, 3, 0, 0);
        let mut any = false;
        for y in 0..3 {
            for x in 0..3 {
                if cells[y * 3 + x] != 0 {
                    any = true;
                    min_x = min_x.min(x);
                    min_y = min_y.min(y);
                    max_x = max_x.max(x);
                    max_y = max_y.max(y);
                }
            }
        }
        (min_x, min_y, max_x, max_y, any)
    };

    let mut cur_ids = [0u8; 9];
    for (i, c) in grid.iter().enumerate() {
        cur_ids[i] = if c.is_empty() { 0 } else { c.block };
    }
    let (cx0, cy0, cx1, cy1, cany) = bounds(&cur_ids);
    let (rx0, ry0, rx1, ry1, rany) = bounds(&recipe.grid);
    if cany != rany {
        return false;
    }
    if !cany {
        return false;
    }
    let cw = cx1 - cx0 + 1;
    let ch = cy1 - cy0 + 1;
    let rw = rx1 - rx0 + 1;
    let rh = ry1 - ry0 + 1;
    if cw != rw || ch != rh {
        return false;
    }
    for dy in 0..ch {
        for dx in 0..cw {
            if cur_ids[(cy0 + dy) * 3 + (cx0 + dx)] != recipe.grid[(ry0 + dy) * 3 + (rx0 + dx)] {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crafting_matches_shaped_and_shapeless_recipes() {
        let mut inv = InventoryState::starter_kit();
        inv.craft_input[4] = ItemStack { block: BlockId::MapleLog as u8, count: 2 };
        let r = inv.matched_recipe().expect("maple log anywhere yields maple planks");
        assert_eq!(r.output.block, BlockId::MaplePlanks as u8);
        assert_eq!(r.output.count, 4);
        assert!(inv.take_crafted_output());
        assert_eq!(inv.cursor.count, 4);
        assert_eq!(inv.craft_input[4].count, 1);

        inv.craft_input = [ItemStack::EMPTY; 9];
        inv.cursor = ItemStack::EMPTY;
        inv.craft_input[0] = ItemStack { block: BlockId::Granite as u8, count: 1 };
        inv.craft_input[1] = ItemStack { block: BlockId::Granite as u8, count: 1 };
        inv.craft_input[3] = ItemStack { block: BlockId::Granite as u8, count: 1 };
        inv.craft_input[4] = ItemStack { block: BlockId::Granite as u8, count: 1 };
        let cob = inv.matched_recipe().expect("2x2 granite yields granite cobblestone");
        assert_eq!(cob.output.block, BlockId::GraniteCobblestone as u8);
        assert_eq!(cob.output.count, 4);
    }
}
