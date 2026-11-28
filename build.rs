use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_glslc() -> PathBuf {
    if let Ok(path_var) = env::var("PATH") {
        let exe_name = if cfg!(windows) { "glslc.exe" } else { "glslc" };
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(exe_name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    if let Ok(sdk) = env::var("VULKAN_SDK") {
        let bin_dir = if cfg!(windows) { "Bin" } else { "bin" };
        let exe_name = if cfg!(windows) { "glslc.exe" } else { "glslc" };
        let candidate = Path::new(&sdk).join(bin_dir).join(exe_name);
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from("glslc")
}

// ---------- Minimal Zero-Dependency Pure-Std PNG Decoder (RGBA8 output) ----------

struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_buf: u32,
    bit_cnt: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_buf: 0,
            bit_cnt: 0,
        }
    }

    #[inline]
    fn ensure(&mut self, n: u8) {
        while self.bit_cnt < n && self.byte_pos < self.data.len() {
            self.bit_buf |= (self.data[self.byte_pos] as u32) << self.bit_cnt;
            self.byte_pos += 1;
            self.bit_cnt += 8;
        }
    }

    #[inline]
    fn read_bits(&mut self, n: u8) -> u32 {
        if n == 0 {
            return 0;
        }
        self.ensure(n);
        let val = self.bit_buf & ((1u32 << n) - 1);
        self.bit_buf >>= n;
        self.bit_cnt = self.bit_cnt.saturating_sub(n);
        val
    }

    #[inline]
    fn align_byte(&mut self) {
        let drop = self.bit_cnt & 7;
        self.bit_buf >>= drop;
        self.bit_cnt -= drop;
    }

    fn read_bytes_aligned(&mut self, n: usize) -> Vec<u8> {
        self.align_byte();
        let mut out = Vec::with_capacity(n);
        while out.len() < n && self.bit_cnt >= 8 {
            out.push((self.bit_buf & 0xFF) as u8);
            self.bit_buf >>= 8;
            self.bit_cnt -= 8;
        }
        let rem = n - out.len();
        if rem > 0 {
            out.extend_from_slice(&self.data[self.byte_pos..self.byte_pos + rem]);
            self.byte_pos += rem;
        }
        out
    }
}

struct HuffTable {
    max_bits: usize,
    counts: [u16; 16],
    first_code: [i32; 16],
    first_sym: [u16; 16],
    syms: Vec<u16>,
}

impl HuffTable {
    fn from_lengths(lengths: &[u8]) -> Self {
        let mut counts = [0u16; 16];
        let mut max_bits = 0usize;
        for &l in lengths {
            if l > 0 {
                let lu = l as usize;
                counts[lu] += 1;
                if lu > max_bits {
                    max_bits = lu;
                }
            }
        }
        let mut offsets = [0u16; 16];
        let mut first_code = [0i32; 16];
        let mut first_sym = [0u16; 16];
        let mut code = 0i32;
        let mut sym_off = 0u16;
        for bits in 1..=15usize {
            first_sym[bits] = sym_off;
            offsets[bits] = sym_off;
            first_code[bits] = code;
            sym_off += counts[bits];
            code = (code + counts[bits] as i32) << 1;
        }
        let mut syms = vec![0u16; sym_off as usize];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let lu = len as usize;
                let idx = offsets[lu] as usize;
                offsets[lu] += 1;
                syms[idx] = sym as u16;
            }
        }
        Self {
            max_bits,
            counts,
            first_code,
            first_sym,
            syms,
        }
    }

    #[inline]
    fn decode(&self, br: &mut BitReader<'_>) -> u16 {
        let mut code = 0i32;
        for len in 1..=self.max_bits {
            code = (code << 1) | (br.read_bits(1) as i32);
            let cnt = self.counts[len] as i32;
            let idx = code - self.first_code[len];
            if idx >= 0 && idx < cnt {
                return self.syms[self.first_sym[len] as usize + idx as usize];
            }
        }
        panic!("invalid Huffman symbol in PNG zlib stream");
    }
}

fn fixed_huff_tables() -> (HuffTable, HuffTable) {
    let mut lit_len = vec![0u8; 288];
    for i in 0..=143 {
        lit_len[i] = 8;
    }
    for i in 144..=255 {
        lit_len[i] = 9;
    }
    for i in 256..=279 {
        lit_len[i] = 7;
    }
    for i in 280..=287 {
        lit_len[i] = 8;
    }
    let dist_len = vec![5u8; 32];
    (HuffTable::from_lengths(&lit_len), HuffTable::from_lengths(&dist_len))
}

fn dynamic_huff_tables(br: &mut BitReader<'_>) -> (HuffTable, HuffTable) {
    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let hlit = br.read_bits(5) as usize + 257;
    let hdist = br.read_bits(5) as usize + 1;
    let hclen = br.read_bits(4) as usize + 4;
    let mut cl_lens = [0u8; 19];
    for i in 0..hclen {
        cl_lens[ORDER[i]] = br.read_bits(3) as u8;
    }
    let cl_table = HuffTable::from_lengths(&cl_lens);
    let total = hlit + hdist;
    let mut lens = Vec::with_capacity(total);
    while lens.len() < total {
        let sym = cl_table.decode(br);
        match sym {
            0..=15 => lens.push(sym as u8),
            16 => {
                let rep = 3 + br.read_bits(2) as usize;
                let prev = *lens.last().expect("code len repeat");
                lens.resize(lens.len() + rep, prev);
            }
            17 => {
                let rep = 3 + br.read_bits(3) as usize;
                lens.resize(lens.len() + rep, 0);
            }
            18 => {
                let rep = 11 + br.read_bits(7) as usize;
                lens.resize(lens.len() + rep, 0);
            }
            _ => unreachable!(),
        }
    }
    (
        HuffTable::from_lengths(&lens[..hlit]),
        HuffTable::from_lengths(&lens[hlit..hlit + hdist]),
    )
}

fn inflate_zlib(zlib_data: &[u8]) -> Vec<u8> {
    assert!(zlib_data.len() >= 6, "zlib stream too short");
    let cmf = zlib_data[0];
    let flg = zlib_data[1];
    assert_eq!(cmf & 0x0F, 8, "unsupported zlib compression method");
    assert_eq!(flg & 0x20, 0, "preset dictionary unsupported");

    const LEN_BASE: [u16; 29] = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    const LEN_EXTRA: [u8; 29] = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    const DIST_BASE: [u16; 30] = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    const DIST_EXTRA: [u8; 30] = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];

    let mut br = BitReader::new(&zlib_data[2..zlib_data.len() - 4]);
    let mut out = Vec::new();
    loop {
        let bfinal = br.read_bits(1);
        let btype = br.read_bits(2);
        match btype {
            0 => {
                let hdr = br.read_bytes_aligned(4);
                let len = u16::from_le_bytes([hdr[0], hdr[1]]) as usize;
                out.extend_from_slice(&br.read_bytes_aligned(len));
            }
            1 | 2 => {
                let (lit_tbl, dist_tbl) = if btype == 1 {
                    fixed_huff_tables()
                } else {
                    dynamic_huff_tables(&mut br)
                };
                loop {
                    let sym = lit_tbl.decode(&mut br);
                    if sym < 256 {
                        out.push(sym as u8);
                    } else if sym == 256 {
                        break;
                    } else {
                        let li = (sym - 257) as usize;
                        let length = LEN_BASE[li] as usize + br.read_bits(LEN_EXTRA[li]) as usize;
                        let di = dist_tbl.decode(&mut br) as usize;
                        let dist = DIST_BASE[di] as usize + br.read_bits(DIST_EXTRA[di]) as usize;
                        for _ in 0..length {
                            let b = out[out.len() - dist];
                            out.push(b);
                        }
                    }
                }
            }
            _ => panic!("invalid deflate block type {btype}"),
        }
        if bfinal == 1 {
            break;
        }
    }
    out
}

#[inline]
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let a = a as i32;
    let b = b as i32;
    let c = c as i32;
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}

fn decode_png_rgba(path: &Path) -> (u32, u32, Vec<u8>) {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    assert!(bytes.len() > 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n", "invalid PNG signature: {}", path.display());

    let mut pos = 8usize;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut color_type = 0u8;
    let mut plte: Vec<[u8; 3]> = Vec::new();
    let mut trns: Vec<u8> = Vec::new();
    let mut idat = Vec::new();

    while pos + 12 <= bytes.len() {
        let len = u32::from_be_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]) as usize;
        let tag = &bytes[pos + 4..pos + 8];
        let data = &bytes[pos + 8..pos + 8 + len];
        pos += 12 + len;
        match tag {
            b"IHDR" => {
                width = u32::from_be_bytes([data[0], data[1], data[2], data[3]]);
                height = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
                let bit_depth = data[8];
                color_type = data[9];
                assert_eq!(bit_depth, 8, "expected 8-bit PNG in {}", path.display());
                assert_eq!(data[12], 0, "interlaced PNG not supported in {}", path.display());
            }
            b"PLTE" => {
                for c in data.chunks_exact(3) {
                    plte.push([c[0], c[1], c[2]]);
                }
            }
            b"tRNS" => {
                trns = data.to_vec();
            }
            b"IDAT" => idat.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
    }

    let bpp: usize = match color_type {
        0 | 3 => 1,
        2 => 3,
        4 => 2,
        6 => 4,
        _ => panic!("unsupported PNG color type {color_type} in {}", path.display()),
    };
    let raw = inflate_zlib(&idat);
    let stride = width as usize * bpp;
    let mut recon = vec![0u8; height as usize * stride];

    for y in 0..height as usize {
        let filt = raw[y * (stride + 1)];
        let src = &raw[y * (stride + 1) + 1..(y + 1) * (stride + 1)];
        for x in 0..stride {
            let a = if x >= bpp { recon[y * stride + x - bpp] } else { 0 };
            let b = if y > 0 { recon[(y - 1) * stride + x] } else { 0 };
            let c = if x >= bpp && y > 0 { recon[(y - 1) * stride + x - bpp] } else { 0 };
            let v = match filt {
                0 => src[x],
                1 => src[x].wrapping_add(a),
                2 => src[x].wrapping_add(b),
                3 => src[x].wrapping_add(((a as u16 + b as u16) >> 1) as u8),
                4 => src[x].wrapping_add(paeth(a, b, c)),
                _ => panic!("invalid PNG filter {filt} in {}", path.display()),
            };
            recon[y * stride + x] = v;
        }
    }

    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for px in recon.chunks_exact(bpp) {
        match color_type {
            0 => rgba.extend_from_slice(&[px[0], px[0], px[0], 255]),
            2 => rgba.extend_from_slice(&[px[0], px[1], px[2], 255]),
            3 => {
                let idx = px[0] as usize;
                let rgb = plte[idx];
                let a = trns.get(idx).copied().unwrap_or(255);
                rgba.extend_from_slice(&[rgb[0], rgb[1], rgb[2], a]);
            }
            4 => rgba.extend_from_slice(&[px[0], px[0], px[0], px[1]]),
            6 => rgba.extend_from_slice(px),
            _ => unreachable!(),
        }
    }
    (width, height, rgba)
}

fn pack_block_and_item_atlases(manifest_dir: &Path, out_dir: &Path) {
    let assets_dir = manifest_dir.join("assets");
    let blocks_dir = assets_dir.join("blocks");
    let items_dir = assets_dir.join("items");
    println!("cargo:rerun-if-changed={}", assets_dir.display());
    println!("cargo:rerun-if-changed={}", blocks_dir.display());
    println!("cargo:rerun-if-changed={}", items_dir.display());

    // Block atlas: 512x1024 RGBA8 (top 512x512 = 16x16 grid of 32x32 albedo tiles,
    // bottom 512x512 = 16x16 grid of 32x32 emissive masks).
    const BLOCK_TILES: [&str; 110] = [
        "mantle",                 // 0
        "rock_granite",           // 1
        "rock_andesite",          // 2
        "rock_basalt",            // 3
        "rock_peridotite",        // 4
        "rock_limestone",         // 5
        "rock_sandstone_top",     // 6
        "rock_sandstone_side",    // 7
        "rock_redsandstone_top",  // 8
        "rock_redsandstone_side", // 9
        "rock_shale",             // 10
        "rock_claystone",         // 11
        "rock_conglomerate",      // 12
        "rock_chalk",             // 13
        "rock_chert",             // 14
        "rock_slate",             // 15
        "rock_phyllite",          // 16
        "rock_bauxite",           // 17
        "rock_halite",            // 18
        "soil_verylow",           // 19
        "soil_low",               // 20
        "soil_medium",            // 21
        "soil_compost",           // 22
        "soil_high",              // 23
        "grass_top_normal",       // 24
        "grass_side_normal",      // 25
        "grass_top_sparse",       // 26
        "grass_side_sparse",      // 27
        "forest_floor_leafy",     // 28
        "forest_floor_sparse",    // 29
        "peat",                   // 30
        "clay_blue",              // 31
        "clay_fire",              // 32
        "clay_red",               // 33
        "gravel_granite",         // 34
        "gravel_limestone",       // 35
        "gravel_basalt",          // 36
        "muddy_gravel",           // 37
        "sludgy_gravel",          // 38
        "sand_granite",           // 39
        "sand_sandstone",         // 40
        "sand_redsandstone",      // 41
        "water",                  // 42
        "saltwater",              // 43
        "boilingwater",           // 44
        "lava",                   // 45
        "lake_ice",               // 46
        "glacier_ice",            // 47
        "snow",                   // 48
        "ore_nativecopper",       // 49
        "ore_cassiterite",        // 50
        "ore_limonite",           // 51
        "ore_lignite",            // 52
        "ore_bituminouscoal",     // 53
        "ore_quartz",             // 54
        "ore_olivine",            // 55
        "quartz_crystals",        // 56
        "log_oak_side",           // 57
        "log_oak_top",            // 58
        "leaves_oak",             // 59
        "planks_oak",             // 60
        "log_birch_side",         // 61
        "log_birch_top",          // 62
        "leaves_birch",           // 63
        "planks_birch",           // 64
        "log_pine_side",          // 65
        "log_pine_top",           // 66
        "leaves_pine",            // 67
        "planks_pine",            // 68
        "log_maple_side",         // 69
        "log_maple_top",          // 70
        "leaves_maple",           // 71
        "planks_maple",           // 72
        "log_redwood_side",       // 73
        "log_redwood_top",        // 74
        "leaves_redwood",         // 75
        "planks_redwood",         // 76
        "log_acacia_side",        // 77
        "log_acacia_top",         // 78
        "leaves_acacia",          // 79
        "planks_acacia",          // 80
        "log_baldcypress_side",   // 81
        "log_baldcypress_top",    // 82
        "leaves_baldcypress",     // 83
        "planks_baldcypress",     // 84
        "tallgrass_short",        // 85
        "tallgrass_medium",       // 86
        "tallgrass_tall",         // 87
        "coopers_reed",           // 88
        "papyrus",                // 89
        "tule",                   // 90
        "fern",                   // 91
        "flower_heather",         // 92
        "flower_poppy",           // 93
        "flower_forgetmenot",     // 94
        "flower_lilyofthevalley", // 95
        "flower_horsetail",       // 96
        "mushroom_flyagaric",     // 97
        "mushroom_bolete",        // 98
        "mushroom_jackolantern",  // 99
        "saguaro_side",           // 100
        "saguaro_top",            // 101
        "spiny_bush",             // 102
        "cobble_granite",         // 103
        "cobble_sandstone",       // 104
        "cobble_basalt",          // 105
        "torch_side",             // 106
        "torch_top",              // 107
        "lantern_side",           // 108
        "lantern_top",            // 109
    ];

    let mut block_atlas = vec![0u8; 512 * 1024 * 4];
    for y in 512..1024 {
        for x in 0..512 {
            let i = (y * 512 + x) * 4;
            block_atlas[i + 3] = 255;
        }
    }

    for (id, name) in BLOCK_TILES.iter().enumerate() {
        let p = blocks_dir.join(format!("{name}.png"));
        println!("cargo:rerun-if-changed={}", p.display());
        let (w, h, rgba) = decode_png_rgba(&p);
        assert_eq!((w, h), (32, 32), "block texture {} must be 32x32", p.display());
        let ox = (id % 16) * 32;
        let oy = (id / 16) * 32;
        for row in 0..32 {
            let dst = ((oy + row) * 512 + ox) * 4;
            let src = row * 32 * 4;
            block_atlas[dst..dst + 128].copy_from_slice(&rgba[src..src + 128]);
        }

        let ep = blocks_dir.join(format!("{name}_e.png"));
        if ep.is_file() {
            println!("cargo:rerun-if-changed={}", ep.display());
            let (ew, eh, ergba) = decode_png_rgba(&ep);
            assert_eq!((ew, eh), (32, 32), "emissive texture {} must be 32x32", ep.display());
            for row in 0..32 {
                let dst = ((512 + oy + row) * 512 + ox) * 4;
                let src = row * 32 * 4;
                block_atlas[dst..dst + 128].copy_from_slice(&ergba[src..src + 128]);
            }
        }
    }
    fs::write(out_dir.join("block_atlas.bin"), &block_atlas).expect("write block_atlas.bin");

    // Item icon atlas: 256x192 RGBA8 packed as 12x9 grid of 20x20 icons for BlockId 1..=98
    const ITEM_NAMES: [&str; 98] = [
        "mantle",                 // 1
        "rock_granite",           // 2
        "rock_andesite",          // 3
        "rock_basalt",            // 4
        "rock_peridotite",        // 5
        "rock_limestone",         // 6
        "rock_sandstone",         // 7
        "rock_redsandstone",      // 8
        "rock_shale",             // 9
        "rock_claystone",         // 10
        "rock_conglomerate",      // 11
        "rock_chalk",             // 12
        "rock_chert",             // 13
        "rock_slate",             // 14
        "rock_phyllite",          // 15
        "rock_bauxite",           // 16
        "rock_halite",            // 17
        "soil_verylow",           // 18
        "soil_low",               // 19
        "soil_medium",            // 20
        "soil_compost",           // 21
        "soil_high",              // 22
        "soil_verylow_grass",     // 23
        "soil_low_grass",         // 24
        "soil_medium_grass",      // 25
        "soil_compost_grass",     // 26
        "forest_floor_leafy",     // 27
        "forest_floor_sparse",    // 28
        "peat",                   // 29
        "clay_blue",              // 30
        "clay_fire",              // 31
        "clay_red",               // 32
        "gravel_granite",         // 33
        "gravel_limestone",       // 34
        "gravel_basalt",          // 35
        "muddy_gravel",           // 36
        "sludgy_gravel",          // 37
        "sand_granite",           // 38
        "sand_sandstone",         // 39
        "sand_redsandstone",      // 40
        "water",                  // 41
        "saltwater",              // 42
        "boilingwater",           // 43
        "lava",                   // 44
        "lake_ice",               // 45
        "glacier_ice",            // 46
        "snow",                   // 47
        "ore_nativecopper",       // 48
        "ore_cassiterite",        // 49
        "ore_limonite",           // 50
        "ore_lignite",            // 51
        "ore_bituminouscoal",     // 52
        "ore_quartz",             // 53
        "ore_olivine",            // 54
        "quartz_crystals",        // 55
        "log_oak",                // 56
        "leaves_oak",             // 57
        "planks_oak",             // 58
        "log_birch",              // 59
        "leaves_birch",           // 60
        "planks_birch",           // 61
        "log_pine",               // 62
        "leaves_pine",            // 63
        "planks_pine",            // 64
        "log_maple",              // 65
        "leaves_maple",           // 66
        "planks_maple",           // 67
        "log_redwood",            // 68
        "leaves_redwood",         // 69
        "planks_redwood",         // 70
        "log_acacia",             // 71
        "leaves_acacia",          // 72
        "planks_acacia",          // 73
        "log_baldcypress",        // 74
        "leaves_baldcypress",     // 75
        "planks_baldcypress",     // 76
        "tallgrass_short",        // 77
        "tallgrass_medium",       // 78
        "tallgrass_tall",         // 79
        "coopers_reed",           // 80
        "papyrus",                // 81
        "tule",                   // 82
        "fern",                   // 83
        "flower_heather",         // 84
        "flower_poppy",           // 85
        "flower_forgetmenot",     // 86
        "flower_lilyofthevalley", // 87
        "flower_horsetail",       // 88
        "mushroom_flyagaric",     // 89
        "mushroom_bolete",        // 90
        "mushroom_jackolantern",  // 91
        "saguaro_cactus",         // 92
        "spiny_bush",             // 93
        "cobble_granite",         // 94
        "cobble_sandstone",       // 95
        "cobble_basalt",          // 96
        "torch",                  // 97
        "lantern",                // 98
    ];

    let mut item_atlas = vec![0u8; 256 * 192 * 4];
    for (idx, name) in ITEM_NAMES.iter().enumerate() {
        let id = idx + 1;
        let p = items_dir.join(format!("{name}.png"));
        println!("cargo:rerun-if-changed={}", p.display());
        let (w, h, rgba) = decode_png_rgba(&p);
        assert!(w <= 20 && h <= 20, "item texture {} exceeds 20x20", p.display());
        let cell_x = (id % 12) * 20;
        let cell_y = (id / 12) * 20;
        let pad_x = (20 - w as usize) / 2;
        let pad_y = (20 - h as usize) / 2;
        for row in 0..h as usize {
            let dst = ((cell_y + pad_y + row) * 256 + cell_x + pad_x) * 4;
            let src = row * w as usize * 4;
            let bytes_row = w as usize * 4;
            item_atlas[dst..dst + bytes_row].copy_from_slice(&rgba[src..src + bytes_row]);
        }
    }
    fs::write(out_dir.join("item_atlas.bin"), &item_atlas).expect("write item_atlas.bin");

    // Pack MSDF font bitmap (1024x1024 RGBA8) from assets/fonts/himalayan_msdf.png
    let font_png = manifest_dir.join("assets").join("fonts").join("himalayan_msdf.png");
    println!("cargo:rerun-if-changed={}", font_png.display());
    let (fw, fh, f_rgba) = decode_png_rgba(&font_png);
    assert!(fw == 1024 && fh == 1024, "expected 1024x1024 MSDF font atlas, got {fw}x{fh}");
    fs::write(out_dir.join("msdf_font.bin"), &f_rgba).expect("write msdf_font.bin");

    // Watch UI styles and YAML layout assets for hot inclusion via include_str!
    let ui_dir = manifest_dir.join("assets").join("ui");
    println!("cargo:rerun-if-changed={}", ui_dir.display());
    let font_json = manifest_dir.join("assets").join("fonts").join("himalayan_msdf.json");
    println!("cargo:rerun-if-changed={}", font_json.display());
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let shader_dir = manifest_dir.join("shaders");
    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));

    println!("cargo:rerun-if-changed={}", shader_dir.display());
    pack_block_and_item_atlases(&manifest_dir, &out_dir);

    let glslc = find_glslc();
    let entries = fs::read_dir(&shader_dir).expect("failed to read shaders directory");
    let mut shader_files = Vec::new();
    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.is_file() {
            println!("cargo:rerun-if-changed={}", path.display());
            if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if ext == "vert" || ext == "frag" || ext == "comp" {
                    shader_files.push(path);
                }
            }
        }
    }

    shader_files.sort();
    for src in shader_files {
        let file_name = src
            .file_name()
            .and_then(|n| n.to_str())
            .expect("valid utf8 shader filename");
        let dst = out_dir.join(format!("{file_name}.spv"));

        let output = Command::new(&glslc)
            .arg("-O")
            .arg("--target-env=vulkan1.0")
            .arg("-I")
            .arg(&shader_dir)
            .arg(&src)
            .arg("-o")
            .arg(&dst)
            .output()
            .unwrap_or_else(|e| {
                panic!(
                    "failed to invoke glslc ({}) on {}: {e}",
                    glslc.display(),
                    src.display()
                )
            });

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            panic!(
                "glslc failed compiling {}:\n{}\n{}",
                src.display(),
                stdout,
                stderr
            );
        }
    }
}