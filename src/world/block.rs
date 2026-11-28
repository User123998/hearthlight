#![allow(dead_code)]

#[repr(u8)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum BlockId {
    Air = 0,
    Mantle = 1,

    // Geological Rock Strata (decompiled EnumRockGroup: Sedimentary, Metamorphic, Igneous, Volcanic)
    Granite = 2,
    Andesite = 3,
    Basalt = 4,
    Peridotite = 5,
    Limestone = 6,
    Sandstone = 7,
    RedSandstone = 8,
    Shale = 9,
    Claystone = 10,
    Conglomerate = 11,
    Chalk = 12,
    Chert = 13,
    Slate = 14,
    Phyllite = 15,
    Bauxite = 16,
    Halite = 17,

    // Soils & Grass-Covered Topsoils (decompiled soil-{fertility}-{grasscoverage} & forestfloor-*)
    BarrenSoil = 18,
    LowFertilitySoil = 19,
    MediumFertilitySoil = 20,
    HighFertilitySoil = 21,
    TerraPreta = 22,
    BarrenGrassSoil = 23,
    LowFertilityGrassSoil = 24,
    MediumFertilityGrassSoil = 25,
    HighFertilityGrassSoil = 26,
    ForestFloorLeafy = 27,
    ForestFloorSparse = 28,

    // Clays, Peat & Rock-Matched Unconsolidated Beds
    Peat = 29,
    BlueClay = 30,
    FireClay = 31,
    RedClay = 32,
    GraniteGravel = 33,
    LimestoneGravel = 34,
    BasaltGravel = 35,
    MuddyGravel = 36,
    SludgyGravel = 37,
    GraniteSand = 38,
    SandstoneSand = 39,
    RedSandstoneSand = 40,

    // Liquids, Ice & Snow (decompiled GlobalConfig & GenTerra & GenHotSprings & GenSnowLayer)
    Water = 41,
    SaltWater = 42,
    BoilingWater = 43,
    Lava = 44,
    LakeIce = 45,
    GlacierIce = 46,
    Snow = 47,

    // Mineral Ores, Coal Seams & Cave Crystals (decompiled GenDeposits & BlockOre & BlockCrystal)
    OreNativeCopper = 48,
    OreCassiterite = 49,
    OreLimonite = 50,
    OreLignite = 51,
    OreBituminousCoal = 52,
    OreQuartz = 53,
    OreOlivine = 54,
    QuartzCrystals = 55,

    // Woods: Logs, Foliage & Planks (decompiled TreeGenProperties & WoodWorldProperty)
    OakLog = 56,
    OakLeaves = 57,
    OakPlanks = 58,
    BirchLog = 59,
    BirchLeaves = 60,
    BirchPlanks = 61,
    PineLog = 62,
    PineLeaves = 63,
    PinePlanks = 64,
    MapleLog = 65,
    MapleLeaves = 66,
    MaplePlanks = 67,
    RedwoodLog = 68,
    RedwoodLeaves = 69,
    RedwoodPlanks = 70,
    AcaciaLog = 71,
    AcaciaLeaves = 72,
    AcaciaPlanks = 73,
    BaldCypressLog = 74,
    BaldCypressLeaves = 75,
    BaldCypressPlanks = 76,

    // Native Meadow, Woodland, Shoreline & Arid Flora (decompiled BlockSoil, BlockReeds, BlockFern, BlockMushroom)
    TallGrassShort = 77,
    TallGrassMedium = 78,
    TallGrassTall = 79,
    CoopersReed = 80,
    Papyrus = 81,
    Tule = 82,
    Fern = 83,
    Heather = 84,
    GoldenPoppy = 85,
    ForgetMeNot = 86,
    LilyOfTheValley = 87,
    Horsetail = 88,
    FlyAgaric = 89,
    Bolete = 90,
    JackOLantern = 91,
    SaguaroCactus = 92,
    SpinyBush = 93,

    // Dressed Cobblestone & Illumination Fixtures (decompiled BlockTorch, BlockLantern)
    GraniteCobblestone = 94,
    SandstoneCobblestone = 95,
    BasaltCobblestone = 96,
    Torch = 97,
    Lantern = 98,
}

pub const MAX_BLOCK_ID: u8 = 98;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum BlockShape {
    Empty,
    Cube,
    Water,
    Cross,
    Lantern,
    Torch,
}

pub const DEFAULT_HOTBAR: [BlockId; 9] = [
    BlockId::Torch,
    BlockId::Lantern,
    BlockId::MediumFertilityGrassSoil,
    BlockId::Granite,
    BlockId::OakLog,
    BlockId::OakPlanks,
    BlockId::Sandstone,
    BlockId::Limestone,
    BlockId::GraniteCobblestone,
];

pub const INVENTORY_BLOCKS: [BlockId; 27] = [
    BlockId::MediumFertilitySoil,
    BlockId::HighFertilitySoil,
    BlockId::TerraPreta,
    BlockId::ForestFloorLeafy,
    BlockId::BarrenSoil,
    BlockId::Peat,
    BlockId::BlueClay,
    BlockId::FireClay,
    BlockId::RedClay,
    BlockId::Andesite,
    BlockId::Basalt,
    BlockId::Peridotite,
    BlockId::RedSandstone,
    BlockId::Shale,
    BlockId::Conglomerate,
    BlockId::Chalk,
    BlockId::Slate,
    BlockId::Bauxite,
    BlockId::Halite,
    BlockId::OreNativeCopper,
    BlockId::OreLimonite,
    BlockId::OreQuartz,
    BlockId::OreOlivine,
    BlockId::QuartzCrystals,
    BlockId::BirchLog,
    BlockId::PineLog,
    BlockId::MapleLog,
];

impl BlockId {
    #[inline]
    pub fn from_u8(v: u8) -> Self {
        if v <= MAX_BLOCK_ID {
            unsafe { std::mem::transmute(v) }
        } else {
            BlockId::Air
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            BlockId::Air => "Air",
            BlockId::Mantle => "Mantle",
            BlockId::Granite => "Granite",
            BlockId::Andesite => "Andesite",
            BlockId::Basalt => "Basalt",
            BlockId::Peridotite => "Peridotite",
            BlockId::Limestone => "Limestone",
            BlockId::Sandstone => "Sandstone",
            BlockId::RedSandstone => "Red Sandstone",
            BlockId::Shale => "Shale",
            BlockId::Claystone => "Claystone",
            BlockId::Conglomerate => "Conglomerate",
            BlockId::Chalk => "Chalk",
            BlockId::Chert => "Chert",
            BlockId::Slate => "Slate",
            BlockId::Phyllite => "Phyllite",
            BlockId::Bauxite => "Bauxite",
            BlockId::Halite => "Halite",
            BlockId::BarrenSoil => "Barren Soil",
            BlockId::LowFertilitySoil => "Low Fertility Soil",
            BlockId::MediumFertilitySoil => "Medium Fertility Soil",
            BlockId::HighFertilitySoil => "High Fertility Soil",
            BlockId::TerraPreta => "Terra Preta",
            BlockId::BarrenGrassSoil => "Barren Soil (Sparse Grass)",
            BlockId::LowFertilityGrassSoil => "Low Fertility Soil (Grass)",
            BlockId::MediumFertilityGrassSoil => "Medium Fertility Soil (Grass)",
            BlockId::HighFertilityGrassSoil => "High Fertility Soil (Grass)",
            BlockId::ForestFloorLeafy => "Forest Floor",
            BlockId::ForestFloorSparse => "Forest Floor (Sparse)",
            BlockId::Peat => "Peat",
            BlockId::BlueClay => "Blue Clay",
            BlockId::FireClay => "Fire Clay",
            BlockId::RedClay => "Red Clay",
            BlockId::GraniteGravel => "Granite Gravel",
            BlockId::LimestoneGravel => "Limestone Gravel",
            BlockId::BasaltGravel => "Basalt Gravel",
            BlockId::MuddyGravel => "Muddy Gravel",
            BlockId::SludgyGravel => "Sludgy Gravel",
            BlockId::GraniteSand => "Granite Sand",
            BlockId::SandstoneSand => "Sandstone Sand",
            BlockId::RedSandstoneSand => "Red Sandstone Sand",
            BlockId::Water => "Water",
            BlockId::SaltWater => "Salt Water",
            BlockId::BoilingWater => "Boiling Water",
            BlockId::Lava => "Lava",
            BlockId::LakeIce => "Lake Ice",
            BlockId::GlacierIce => "Glacier Ice",
            BlockId::Snow => "Snow",
            BlockId::OreNativeCopper => "Native Copper Ore",
            BlockId::OreCassiterite => "Cassiterite Ore",
            BlockId::OreLimonite => "Limonite Ore",
            BlockId::OreLignite => "Lignite Coal",
            BlockId::OreBituminousCoal => "Bituminous Coal",
            BlockId::OreQuartz => "Quartz",
            BlockId::OreOlivine => "Olivine",
            BlockId::QuartzCrystals => "Quartz Crystals",
            BlockId::OakLog => "Oak Log",
            BlockId::OakLeaves => "Oak Leaves",
            BlockId::OakPlanks => "Oak Planks",
            BlockId::BirchLog => "Birch Log",
            BlockId::BirchLeaves => "Birch Leaves",
            BlockId::BirchPlanks => "Birch Planks",
            BlockId::PineLog => "Pine Log",
            BlockId::PineLeaves => "Pine Leaves",
            BlockId::PinePlanks => "Pine Planks",
            BlockId::MapleLog => "Maple Log",
            BlockId::MapleLeaves => "Maple Leaves",
            BlockId::MaplePlanks => "Maple Planks",
            BlockId::RedwoodLog => "Redwood Log",
            BlockId::RedwoodLeaves => "Redwood Leaves",
            BlockId::RedwoodPlanks => "Redwood Planks",
            BlockId::AcaciaLog => "Acacia Log",
            BlockId::AcaciaLeaves => "Acacia Leaves",
            BlockId::AcaciaPlanks => "Acacia Planks",
            BlockId::BaldCypressLog => "Bald Cypress Log",
            BlockId::BaldCypressLeaves => "Bald Cypress Leaves",
            BlockId::BaldCypressPlanks => "Bald Cypress Planks",
            BlockId::TallGrassShort => "Short Tallgrass",
            BlockId::TallGrassMedium => "Medium Tallgrass",
            BlockId::TallGrassTall => "Long Tallgrass",
            BlockId::CoopersReed => "Coopers Reed",
            BlockId::Papyrus => "Papyrus",
            BlockId::Tule => "Tule",
            BlockId::Fern => "Fern",
            BlockId::Heather => "Heather",
            BlockId::GoldenPoppy => "California Poppy",
            BlockId::ForgetMeNot => "Forget-Me-Not",
            BlockId::LilyOfTheValley => "Lily of the Valley",
            BlockId::Horsetail => "Horsetail",
            BlockId::FlyAgaric => "Fly Agaric",
            BlockId::Bolete => "Field Mushroom",
            BlockId::JackOLantern => "Jack o' Lantern",
            BlockId::SaguaroCactus => "Saguaro Cactus",
            BlockId::SpinyBush => "Spiny Bush",
            BlockId::GraniteCobblestone => "Granite Cobblestone",
            BlockId::SandstoneCobblestone => "Sandstone Cobblestone",
            BlockId::BasaltCobblestone => "Basalt Cobblestone",
            BlockId::Torch => "Torch",
            BlockId::Lantern => "Brass Lantern",
        }
    }

    pub fn asset_item_name(self) -> &'static str {
        match self {
            BlockId::Air => "air",
            BlockId::Mantle => "mantle",
            BlockId::Granite => "rock_granite",
            BlockId::Andesite => "rock_andesite",
            BlockId::Basalt => "rock_basalt",
            BlockId::Peridotite => "rock_peridotite",
            BlockId::Limestone => "rock_limestone",
            BlockId::Sandstone => "rock_sandstone",
            BlockId::RedSandstone => "rock_redsandstone",
            BlockId::Shale => "rock_shale",
            BlockId::Claystone => "rock_claystone",
            BlockId::Conglomerate => "rock_conglomerate",
            BlockId::Chalk => "rock_chalk",
            BlockId::Chert => "rock_chert",
            BlockId::Slate => "rock_slate",
            BlockId::Phyllite => "rock_phyllite",
            BlockId::Bauxite => "rock_bauxite",
            BlockId::Halite => "rock_halite",
            BlockId::BarrenSoil => "soil_verylow",
            BlockId::LowFertilitySoil => "soil_low",
            BlockId::MediumFertilitySoil => "soil_medium",
            BlockId::HighFertilitySoil => "soil_compost",
            BlockId::TerraPreta => "soil_high",
            BlockId::BarrenGrassSoil => "soil_verylow_grass",
            BlockId::LowFertilityGrassSoil => "soil_low_grass",
            BlockId::MediumFertilityGrassSoil => "soil_medium_grass",
            BlockId::HighFertilityGrassSoil => "soil_compost_grass",
            BlockId::ForestFloorLeafy => "forest_floor_leafy",
            BlockId::ForestFloorSparse => "forest_floor_sparse",
            BlockId::Peat => "peat",
            BlockId::BlueClay => "clay_blue",
            BlockId::FireClay => "clay_fire",
            BlockId::RedClay => "clay_red",
            BlockId::GraniteGravel => "gravel_granite",
            BlockId::LimestoneGravel => "gravel_limestone",
            BlockId::BasaltGravel => "gravel_basalt",
            BlockId::MuddyGravel => "muddy_gravel",
            BlockId::SludgyGravel => "sludgy_gravel",
            BlockId::GraniteSand => "sand_granite",
            BlockId::SandstoneSand => "sand_sandstone",
            BlockId::RedSandstoneSand => "sand_redsandstone",
            BlockId::Water => "water",
            BlockId::SaltWater => "saltwater",
            BlockId::BoilingWater => "boilingwater",
            BlockId::Lava => "lava",
            BlockId::LakeIce => "lake_ice",
            BlockId::GlacierIce => "glacier_ice",
            BlockId::Snow => "snow",
            BlockId::OreNativeCopper => "ore_nativecopper",
            BlockId::OreCassiterite => "ore_cassiterite",
            BlockId::OreLimonite => "ore_limonite",
            BlockId::OreLignite => "ore_lignite",
            BlockId::OreBituminousCoal => "ore_bituminouscoal",
            BlockId::OreQuartz => "ore_quartz",
            BlockId::OreOlivine => "ore_olivine",
            BlockId::QuartzCrystals => "quartz_crystals",
            BlockId::OakLog => "log_oak",
            BlockId::OakLeaves => "leaves_oak",
            BlockId::OakPlanks => "planks_oak",
            BlockId::BirchLog => "log_birch",
            BlockId::BirchLeaves => "leaves_birch",
            BlockId::BirchPlanks => "planks_birch",
            BlockId::PineLog => "log_pine",
            BlockId::PineLeaves => "leaves_pine",
            BlockId::PinePlanks => "planks_pine",
            BlockId::MapleLog => "log_maple",
            BlockId::MapleLeaves => "leaves_maple",
            BlockId::MaplePlanks => "planks_maple",
            BlockId::RedwoodLog => "log_redwood",
            BlockId::RedwoodLeaves => "leaves_redwood",
            BlockId::RedwoodPlanks => "planks_redwood",
            BlockId::AcaciaLog => "log_acacia",
            BlockId::AcaciaLeaves => "leaves_acacia",
            BlockId::AcaciaPlanks => "planks_acacia",
            BlockId::BaldCypressLog => "log_baldcypress",
            BlockId::BaldCypressLeaves => "leaves_baldcypress",
            BlockId::BaldCypressPlanks => "planks_baldcypress",
            BlockId::TallGrassShort => "tallgrass_short",
            BlockId::TallGrassMedium => "tallgrass_medium",
            BlockId::TallGrassTall => "tallgrass_tall",
            BlockId::CoopersReed => "coopers_reed",
            BlockId::Papyrus => "papyrus",
            BlockId::Tule => "tule",
            BlockId::Fern => "fern",
            BlockId::Heather => "flower_heather",
            BlockId::GoldenPoppy => "flower_poppy",
            BlockId::ForgetMeNot => "flower_forgetmenot",
            BlockId::LilyOfTheValley => "flower_lilyofthevalley",
            BlockId::Horsetail => "flower_horsetail",
            BlockId::FlyAgaric => "mushroom_flyagaric",
            BlockId::Bolete => "mushroom_bolete",
            BlockId::JackOLantern => "mushroom_jackolantern",
            BlockId::SaguaroCactus => "saguaro_cactus",
            BlockId::SpinyBush => "spiny_bush",
            BlockId::GraniteCobblestone => "cobble_granite",
            BlockId::SandstoneCobblestone => "cobble_sandstone",
            BlockId::BasaltCobblestone => "cobble_basalt",
            BlockId::Torch => "torch",
            BlockId::Lantern => "lantern",
        }
    }

    /// Returns `(radius, linear_rgb, flickers)` if holding this block emits dynamic light.
    #[inline]
    pub fn held_light_spec(self) -> Option<(f32, [f32; 3], bool)> {
        match self {
            BlockId::Lantern => Some((15.5, [1.55, 0.96, 0.42], true)),
            BlockId::Torch => Some((13.5, [1.60, 0.90, 0.34], true)),
            BlockId::Lava => Some((14.5, [1.65, 0.72, 0.20], true)),
            BlockId::QuartzCrystals => Some((9.5, [1.20, 1.24, 1.32], false)),
            BlockId::JackOLantern => Some((9.0, [1.28, 0.72, 0.24], false)),
            _ => None,
        }
    }

    #[inline]
    pub fn shape(self) -> BlockShape {
        match self {
            BlockId::Air => BlockShape::Empty,
            BlockId::Water | BlockId::SaltWater | BlockId::BoilingWater => BlockShape::Water,
            BlockId::Lantern => BlockShape::Lantern,
            BlockId::Torch => BlockShape::Torch,
            BlockId::QuartzCrystals
            | BlockId::TallGrassShort
            | BlockId::TallGrassMedium
            | BlockId::TallGrassTall
            | BlockId::CoopersReed
            | BlockId::Papyrus
            | BlockId::Tule
            | BlockId::Fern
            | BlockId::Heather
            | BlockId::GoldenPoppy
            | BlockId::ForgetMeNot
            | BlockId::LilyOfTheValley
            | BlockId::Horsetail
            | BlockId::FlyAgaric
            | BlockId::Bolete
            | BlockId::JackOLantern
            | BlockId::SpinyBush => BlockShape::Cross,
            _ => BlockShape::Cube,
        }
    }

    #[inline]
    pub fn is_water_like(self) -> bool {
        matches!(self, BlockId::Water | BlockId::SaltWater | BlockId::BoilingWater)
    }

    #[inline]
    pub fn water_kind(self) -> u8 {
        match self {
            BlockId::SaltWater => 1,
            BlockId::BoilingWater => 2,
            _ => 0,
        }
    }

    #[inline]
    pub fn is_rock(self) -> bool {
        matches!(
            self,
            BlockId::Granite
                | BlockId::Andesite
                | BlockId::Basalt
                | BlockId::Peridotite
                | BlockId::Limestone
                | BlockId::Sandstone
                | BlockId::RedSandstone
                | BlockId::Shale
                | BlockId::Claystone
                | BlockId::Conglomerate
                | BlockId::Chalk
                | BlockId::Chert
                | BlockId::Slate
                | BlockId::Phyllite
                | BlockId::Bauxite
                | BlockId::Halite
        )
    }

    #[inline]
    pub fn is_grass_soil(self) -> bool {
        matches!(
            self,
            BlockId::BarrenGrassSoil
                | BlockId::LowFertilityGrassSoil
                | BlockId::MediumFertilityGrassSoil
                | BlockId::HighFertilityGrassSoil
                | BlockId::ForestFloorLeafy
                | BlockId::ForestFloorSparse
        )
    }

    #[inline]
    pub fn is_plant_substrate(self) -> bool {
        self.is_grass_soil()
            || matches!(
                self,
                BlockId::BarrenSoil
                    | BlockId::LowFertilitySoil
                    | BlockId::MediumFertilitySoil
                    | BlockId::HighFertilitySoil
                    | BlockId::TerraPreta
                    | BlockId::Peat
                    | BlockId::MuddyGravel
            )
    }

    #[inline]
    pub fn is_leaves(self) -> bool {
        matches!(
            self,
            BlockId::OakLeaves
                | BlockId::BirchLeaves
                | BlockId::PineLeaves
                | BlockId::MapleLeaves
                | BlockId::RedwoodLeaves
                | BlockId::AcaciaLeaves
                | BlockId::BaldCypressLeaves
        )
    }

    #[inline]
    pub fn is_log(self) -> bool {
        matches!(
            self,
            BlockId::OakLog
                | BlockId::BirchLog
                | BlockId::PineLog
                | BlockId::MapleLog
                | BlockId::RedwoodLog
                | BlockId::AcaciaLog
                | BlockId::BaldCypressLog
        )
    }

    #[inline]
    pub fn is_full_opaque(self) -> bool {
        matches!(self.shape(), BlockShape::Cube)
    }

    #[inline]
    pub fn is_solid_collision(self) -> bool {
        !matches!(
            self.shape(),
            BlockShape::Empty | BlockShape::Water | BlockShape::Torch | BlockShape::Cross
        )
    }

    #[inline]
    pub fn is_raycast_target(self) -> bool {
        !matches!(
            self,
            BlockId::Air | BlockId::Water | BlockId::SaltWater | BlockId::BoilingWater
        )
    }

    #[inline]
    pub fn light_attenuation(self) -> u8 {
        if self.is_full_opaque() {
            15
        } else if self.is_leaves() {
            2
        } else {
            1
        }
    }

    #[inline]
    pub fn emission(self) -> u8 {
        match self {
            BlockId::Lantern | BlockId::Lava => 15,
            BlockId::Torch => 14,
            BlockId::JackOLantern => 11,
            BlockId::QuartzCrystals => 8,
            BlockId::Mantle => 5,
            BlockId::BoilingWater => 4,
            _ => 0,
        }
    }

    #[inline]
    pub fn wind_weight(self) -> u8 {
        if self.is_leaves() {
            1
        } else if matches!(
            self,
            BlockId::CoopersReed
                | BlockId::Papyrus
                | BlockId::Tule
                | BlockId::Fern
                | BlockId::Heather
                | BlockId::GoldenPoppy
                | BlockId::ForgetMeNot
                | BlockId::LilyOfTheValley
                | BlockId::Horsetail
                | BlockId::SpinyBush
        ) {
            2
        } else if matches!(
            self,
            BlockId::TallGrassShort | BlockId::TallGrassMedium | BlockId::TallGrassTall
        ) {
            3
        } else {
            0
        }
    }

    /// Maps bedrock `{rocktype}` strata to weathered sand (`sand-{rock}`).
    #[inline]
    pub fn to_sand(self) -> BlockId {
        match self {
            BlockId::RedSandstone | BlockId::Bauxite | BlockId::Claystone => {
                BlockId::RedSandstoneSand
            }
            BlockId::Sandstone | BlockId::Limestone | BlockId::Chalk | BlockId::Halite => {
                BlockId::SandstoneSand
            }
            _ => BlockId::GraniteSand,
        }
    }

    /// Maps bedrock `{rocktype}` strata to crushed scree/gravel (`gravel-{rock}`).
    #[inline]
    pub fn to_gravel(self) -> BlockId {
        match self {
            BlockId::Limestone
            | BlockId::Chalk
            | BlockId::Sandstone
            | BlockId::Halite
            | BlockId::Conglomerate => BlockId::LimestoneGravel,
            BlockId::Basalt | BlockId::Shale | BlockId::Slate | BlockId::Peridotite | BlockId::Chert => {
                BlockId::BasaltGravel
            }
            _ => BlockId::GraniteGravel,
        }
    }

    /// Soil Fertility score (0..=100) for pedology horizons and crop nutrition.
    #[inline]
    pub fn soil_fertility_score(self) -> i32 {
        match self {
            BlockId::TerraPreta => 92,
            BlockId::HighFertilitySoil | BlockId::HighFertilityGrassSoil => 80,
            BlockId::MediumFertilitySoil | BlockId::MediumFertilityGrassSoil => 55,
            BlockId::ForestFloorLeafy => 48,
            BlockId::ForestFloorSparse => 36,
            BlockId::LowFertilitySoil | BlockId::LowFertilityGrassSoil => 28,
            BlockId::Peat => 22,
            BlockId::BarrenSoil | BlockId::BarrenGrassSoil => 10,
            _ => 0,
        }
    }

    /// Swatch RGB color used when holding non-light cube items in 3rd-person view.
    pub fn swatch_rgb(self) -> [f32; 3] {
        match self {
            BlockId::Mantle => [0.16, 0.11, 0.12],
            BlockId::Granite => [0.56, 0.49, 0.46],
            BlockId::Andesite => [0.45, 0.47, 0.44],
            BlockId::Basalt => [0.22, 0.23, 0.26],
            BlockId::Peridotite => [0.34, 0.42, 0.28],
            BlockId::Limestone => [0.76, 0.73, 0.64],
            BlockId::Sandstone => [0.78, 0.67, 0.46],
            BlockId::RedSandstone => [0.69, 0.37, 0.23],
            BlockId::Shale => [0.27, 0.30, 0.36],
            BlockId::Claystone => [0.53, 0.42, 0.35],
            BlockId::Conglomerate => [0.61, 0.54, 0.44],
            BlockId::Chalk => [0.88, 0.87, 0.83],
            BlockId::Chert => [0.43, 0.40, 0.36],
            BlockId::Slate => [0.32, 0.36, 0.41],
            BlockId::Phyllite => [0.46, 0.51, 0.48],
            BlockId::Bauxite => [0.67, 0.36, 0.21],
            BlockId::Halite => [0.87, 0.72, 0.69],
            BlockId::BarrenSoil => [0.55, 0.48, 0.37],
            BlockId::LowFertilitySoil => [0.49, 0.38, 0.25],
            BlockId::MediumFertilitySoil => [0.39, 0.27, 0.18],
            BlockId::HighFertilitySoil => [0.29, 0.20, 0.13],
            BlockId::TerraPreta => [0.20, 0.15, 0.11],
            BlockId::BarrenGrassSoil
            | BlockId::LowFertilityGrassSoil
            | BlockId::MediumFertilityGrassSoil
            | BlockId::HighFertilityGrassSoil => [0.36, 0.54, 0.27],
            BlockId::ForestFloorLeafy | BlockId::ForestFloorSparse => [0.38, 0.31, 0.19],
            BlockId::Peat => [0.32, 0.22, 0.14],
            BlockId::BlueClay => [0.46, 0.53, 0.59],
            BlockId::FireClay => [0.73, 0.67, 0.56],
            BlockId::RedClay => [0.64, 0.33, 0.24],
            BlockId::GraniteGravel | BlockId::MuddyGravel => [0.48, 0.45, 0.42],
            BlockId::LimestoneGravel => [0.72, 0.69, 0.62],
            BlockId::BasaltGravel | BlockId::SludgyGravel => [0.31, 0.30, 0.29],
            BlockId::GraniteSand => [0.67, 0.62, 0.53],
            BlockId::SandstoneSand => [0.83, 0.75, 0.54],
            BlockId::RedSandstoneSand => [0.76, 0.44, 0.28],
            BlockId::Snow => [0.92, 0.95, 0.98],
            BlockId::LakeIce | BlockId::GlacierIce => [0.62, 0.82, 0.95],
            BlockId::OakLog | BlockId::OakPlanks => [0.48, 0.34, 0.20],
            BlockId::BirchLog | BlockId::BirchPlanks => [0.81, 0.78, 0.71],
            BlockId::PineLog | BlockId::PinePlanks => [0.56, 0.39, 0.24],
            BlockId::MapleLog | BlockId::MaplePlanks => [0.52, 0.33, 0.21],
            BlockId::RedwoodLog | BlockId::RedwoodPlanks => [0.53, 0.25, 0.17],
            BlockId::AcaciaLog | BlockId::AcaciaPlanks => [0.47, 0.37, 0.24],
            BlockId::BaldCypressLog | BlockId::BaldCypressPlanks => [0.44, 0.38, 0.31],
            _ => [0.52, 0.48, 0.42],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_palette_roundtrips_and_avoids_biome_names() {
        for raw in 0..=MAX_BLOCK_ID {
            let b = BlockId::from_u8(raw);
            assert_eq!(b as u8, raw);
            let n = b.name();
            assert!(!n.is_empty());
            let low = n.to_ascii_lowercase();
            assert!(
                !low.contains("meadow")
                    && !low.contains("tundra")
                    && !low.contains("acacia grass")
                    && !low.contains("biome"),
                "unexpected biome-named block: {n}"
            );
            assert!(!b.asset_item_name().is_empty());
        }
        assert_eq!(BlockId::Water.water_kind(), 0);
        assert_eq!(BlockId::SaltWater.water_kind(), 1);
        assert_eq!(BlockId::BoilingWater.water_kind(), 2);
        assert_eq!(BlockId::Sandstone.to_sand(), BlockId::SandstoneSand);
        assert_eq!(BlockId::RedSandstone.to_sand(), BlockId::RedSandstoneSand);
        assert_eq!(BlockId::Granite.to_sand(), BlockId::GraniteSand);
    }
}
