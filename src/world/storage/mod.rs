//! Zero-dependency disk persistence for worlds (`world.json`) and RLE-compressed `.vreg` region archives.

use crate::lib::json::JsonValue;
use crate::world::chunk::{ChunkColumn, CHUNK_H, CHUNK_W};
use std::collections::{BTreeMap, HashMap};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

const REGION_MAGIC: &[u8; 8] = b"VREG0002";
const PALETTE_VERSION: &str = "hl_v1";
const REGION_DIM: i32 = 32;
const REGION_SLOTS: usize = (REGION_DIM * REGION_DIM) as usize;
const HEADER_BYTES: usize = 16 + REGION_SLOTS * 8;
const VOXEL_LEN: usize = CHUNK_W * CHUNK_H * CHUNK_W;
const COL_LEN: usize = CHUNK_W * CHUNK_W;

/// Persistent player, inventory, and world metadata stored in `saves/<id>/world.json`.
#[derive(Clone, Debug)]
pub struct WorldMeta {
    pub id: String,
    pub name: String,
    pub seed: u64,
    pub time_of_day: f32,
    pub player_pos: [f32; 3],
    pub player_yaw: f32,
    pub player_pitch: f32,
    pub flying: bool,
    pub held_light_on: bool,
    pub hotbar_sel: usize,
    /// 36 slots `[block_id, count]` (0..9 hotbar + 9..36 backpack).
    pub inventory: [(u8, u16); 36],
    pub last_played_secs: u64,
    pub saved_chunks: usize,
}

impl WorldMeta {
    pub fn new(id: String, name: String, seed: u64, spawn: [f32; 3], default_inventory: [(u8, u16); 36]) -> Self {
        Self {
            id,
            name,
            seed,
            time_of_day: 0.34,
            player_pos: spawn,
            player_yaw: 0.3,
            player_pitch: -0.06,
            flying: false,
            held_light_on: true,
            hotbar_sel: 0,
            inventory: default_inventory,
            last_played_secs: unix_now_secs(),
            saved_chunks: 0,
        }
    }

    pub fn to_json(&self) -> JsonValue {
        let mut root = BTreeMap::new();
        root.insert("id".into(), JsonValue::String(self.id.clone()));
        root.insert("name".into(), JsonValue::String(self.name.clone()));
        root.insert("palette".into(), JsonValue::String(PALETTE_VERSION.into()));
        // Store seed bit-exactly via signed i64 cast
        root.insert("seed".into(), JsonValue::Int(self.seed as i64));
        root.insert("time_of_day".into(), JsonValue::Float(self.time_of_day as f64));
        root.insert(
            "player_pos".into(),
            JsonValue::Array(self.player_pos.iter().map(|&v| JsonValue::Float(v as f64)).collect()),
        );
        root.insert("player_yaw".into(), JsonValue::Float(self.player_yaw as f64));
        root.insert("player_pitch".into(), JsonValue::Float(self.player_pitch as f64));
        root.insert("flying".into(), JsonValue::Bool(self.flying));
        root.insert("held_light_on".into(), JsonValue::Bool(self.held_light_on));
        root.insert("hotbar_sel".into(), JsonValue::Int(self.hotbar_sel as i64));
        root.insert("last_played_secs".into(), JsonValue::Int(self.last_played_secs as i64));
        root.insert("saved_chunks".into(), JsonValue::Int(self.saved_chunks as i64));

        let inv_arr = self
            .inventory
            .iter()
            .map(|&(id, count)| {
                JsonValue::Array(vec![
                    JsonValue::Int(id as i64),
                    JsonValue::Int(count as i64),
                ])
            })
            .collect();
        root.insert("inventory".into(), JsonValue::Array(inv_arr));
        JsonValue::Object(root)
    }

    pub fn from_json(val: &JsonValue, fallback_inventory: [(u8, u16); 36]) -> Result<Self, String> {
        let id = val
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "missing world id".to_string())?
            .to_string();
        let name = val
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or(&id)
            .to_string();
        let seed = val
            .get("seed")
            .and_then(|v| v.as_i64())
            .map(|s| s as u64)
            .unwrap_or(0x51A7_E042_9C1D_7B33);
        let time_of_day = val
            .get("time_of_day")
            .and_then(|v| v.as_f32())
            .unwrap_or(0.34);
        let pos_arr = val.get("player_pos").and_then(|v| v.as_array());
        let player_pos = if let Some(arr) = pos_arr {
            [
                arr.first().and_then(|v| v.as_f32()).unwrap_or(0.0),
                arr.get(1).and_then(|v| v.as_f32()).unwrap_or(140.0),
                arr.get(2).and_then(|v| v.as_f32()).unwrap_or(0.0),
            ]
        } else {
            [0.0, 140.0, 0.0]
        };
        let player_yaw = val.get("player_yaw").and_then(|v| v.as_f32()).unwrap_or(0.3);
        let player_pitch = val.get("player_pitch").and_then(|v| v.as_f32()).unwrap_or(-0.06);
        let flying = val.get("flying").and_then(|v| v.as_bool()).unwrap_or(false);
        let held_light_on = val.get("held_light_on").and_then(|v| v.as_bool()).unwrap_or(true);
        let hotbar_sel = val
            .get("hotbar_sel")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            .clamp(0, 8) as usize;
        let last_played_secs = val
            .get("last_played_secs")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            .max(0) as u64;
        let saved_chunks = val
            .get("saved_chunks")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            .max(0) as usize;

        let mut inventory = fallback_inventory;
        let matching_palette = val
            .get("palette")
            .and_then(|v| v.as_str())
            .is_some_and(|p| p == PALETTE_VERSION || p.ends_with("_v1"));
        if matching_palette {
            if let Some(arr) = val.get("inventory").and_then(|v| v.as_array()) {
                for (i, slot_v) in arr.iter().enumerate().take(36) {
                    if let Some(pair) = slot_v.as_array() {
                        let bid = pair.first().and_then(|v| v.as_i64()).unwrap_or(0).clamp(0, 255) as u8;
                        let cnt = pair.get(1).and_then(|v| v.as_i64()).unwrap_or(0).clamp(0, 999) as u16;
                        inventory[i] = (bid, cnt);
                    }
                }
            }
        }

        Ok(Self {
            id,
            name,
            seed,
            time_of_day,
            player_pos,
            player_yaw,
            player_pitch,
            flying,
            held_light_on,
            hotbar_sel,
            inventory,
            last_played_secs,
            saved_chunks,
        })
    }
}

/// Compact chunk column payload serialized to/from `.vreg` region files.
#[derive(Clone)]
pub struct StoredChunk {
    pub cx: i32,
    pub cz: i32,
    pub blocks: Vec<u8>,
    pub light: Vec<u8>,
    pub heightmap: Vec<u8>,
    pub biome_tints: Vec<[u8; 3]>,
}

pub fn chunk_to_stored(col: &ChunkColumn) -> StoredChunk {
    let tints = col
        .biome_tints
        .iter()
        .map(|&(r, g, b)| [r, g, b])
        .collect();
    StoredChunk {
        cx: col.cx,
        cz: col.cz,
        blocks: col.blocks.to_vec(),
        light: col.light.to_vec(),
        heightmap: col.heightmap.to_vec(),
        biome_tints: tints,
    }
}

pub fn stored_to_chunk(stored: &StoredChunk) -> ChunkColumn {
    let mut col = ChunkColumn::new(stored.cx, stored.cz);
    if stored.blocks.len() == VOXEL_LEN {
        col.blocks.copy_from_slice(&stored.blocks);
    }
    if stored.light.len() == VOXEL_LEN {
        col.light.copy_from_slice(&stored.light);
    }
    if stored.heightmap.len() == COL_LEN {
        col.heightmap.copy_from_slice(&stored.heightmap);
    }
    if stored.biome_tints.len() == COL_LEN {
        for (i, &[r, g, b]) in stored.biome_tints.iter().enumerate() {
            col.biome_tints[i] = (r, g, b);
        }
    }
    col
}

/// Thread-safe progress tracker for world save/quit ProgressBar UI.
#[derive(Clone, Debug, Default)]
pub struct SaveProgress {
    pub active: bool,
    pub saved: usize,
    pub total: usize,
    pub finished: bool,
    pub status: String,
    pub error: Option<String>,
}

pub type SharedSaveProgress = Arc<Mutex<SaveProgress>>;

#[inline]
pub fn unix_now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn default_saves_root() -> PathBuf {
    PathBuf::from("saves")
}

pub fn sanitize_world_id(name: &str) -> String {
    let mut slug = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
        } else if (ch == ' ' || ch == '-' || ch == '_') && !slug.ends_with('_') && !slug.is_empty() {
            slug.push('_');
        }
    }
    while slug.ends_with('_') {
        slug.pop();
    }
    if slug.is_empty() {
        "hearth_world".to_string()
    } else {
        slug
    }
}

pub fn make_unique_world_id(saves_root: &Path, name: &str) -> String {
    let base = sanitize_world_id(name);
    if !saves_root.join(&base).exists() {
        return base;
    }
    for n in 2..1000 {
        let cand = format!("{base}_{n}");
        if !saves_root.join(&cand).exists() {
            return cand;
        }
    }
    format!("{base}_{}", unix_now_secs())
}

pub fn list_worlds(saves_root: &Path, fallback_inventory: [(u8, u16); 36]) -> Vec<WorldMeta> {
    let mut worlds = Vec::new();
    let Ok(entries) = fs::read_dir(saves_root) else {
        return worlds;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_dir() {
            continue;
        }
        let meta_path = p.join("world.json");
        if let Ok(src) = fs::read_to_string(&meta_path) {
            if let Ok(json) = JsonValue::parse(&src) {
                if let Ok(meta) = WorldMeta::from_json(&json, fallback_inventory) {
                    worlds.push(meta);
                }
            }
        }
    }
    worlds.sort_by(|a, b| b.last_played_secs.cmp(&a.last_played_secs));
    worlds
}

pub fn load_world_meta(
    saves_root: &Path,
    id: &str,
    fallback_inventory: [(u8, u16); 36],
) -> Result<WorldMeta, String> {
    let meta_path = saves_root.join(id).join("world.json");
    let src = fs::read_to_string(&meta_path)
        .map_err(|e| format!("failed to read {}: {e}", meta_path.display()))?;
    let json = JsonValue::parse(&src).map_err(|e| e.to_string())?;
    WorldMeta::from_json(&json, fallback_inventory)
}

pub fn save_world_meta(saves_root: &Path, meta: &WorldMeta) -> Result<(), String> {
    let dir = saves_root.join(&meta.id);
    fs::create_dir_all(dir.join("regions"))
        .map_err(|e| format!("failed to create world directory {}: {e}", dir.display()))?;
    let path = dir.join("world.json");
    let tmp = dir.join("world.json.tmp");
    let pretty = meta.to_json().to_string_pretty();
    fs::write(&tmp, pretty.as_bytes()).map_err(|e| format!("write world.json.tmp: {e}"))?;
    let _ = fs::remove_file(&path);
    fs::rename(&tmp, &path).map_err(|e| format!("rename world.json: {e}"))?;
    Ok(())
}

pub fn delete_world(saves_root: &Path, id: &str) -> Result<(), String> {
    let dir = saves_root.join(id);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("delete world {}: {e}", dir.display()))?;
    }
    Ok(())
}

/// RLE byte stream compression (`[count_u8, byte]` when run >= 3 or literal tag): fast & compact on voxel columns.
fn encode_rle(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() / 8 + 16);
    let mut i = 0usize;
    while i < input.len() {
        let val = input[i];
        let mut run = 1usize;
        while i + run < input.len() && run < 127 && input[i + run] == val {
            run += 1;
        }
        if run >= 3 {
            // Run packet: high bit set (0x80 | len) + single repeated byte
            out.push(0x80 | (run as u8));
            out.push(val);
            i += run;
        } else {
            // Literal packet: accumulate non-repeating bytes up to 127
            let lit_start = i;
            let mut lit_len = 0usize;
            while i < input.len() && lit_len < 127 {
                let v = input[i];
                let mut look_run = 1usize;
                while i + look_run < input.len() && look_run < 3 && input[i + look_run] == v {
                    look_run += 1;
                }
                if look_run >= 3 {
                    break;
                }
                i += 1;
                lit_len += 1;
            }
            out.push(lit_len as u8);
            out.extend_from_slice(&input[lit_start..lit_start + lit_len]);
        }
    }
    out
}

fn decode_rle(input: &[u8], expected_len: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(expected_len);
    let mut i = 0usize;
    while i < input.len() {
        let tag = input[i];
        i += 1;
        if (tag & 0x80) != 0 {
            let run = (tag & 0x7F) as usize;
            let val = *input.get(i).ok_or_else(|| "truncated RLE run byte".to_string())?;
            i += 1;
            out.resize(out.len() + run, val);
        } else {
            let len = tag as usize;
            let end = i + len;
            let slice = input.get(i..end).ok_or_else(|| "truncated RLE literal slice".to_string())?;
            out.extend_from_slice(slice);
            i = end;
        }
    }
    if out.len() != expected_len {
        return Err(format!("RLE decoded {} bytes, expected {}", out.len(), expected_len));
    }
    Ok(out)
}

fn serialize_chunk_payload(chunk: &StoredChunk) -> Vec<u8> {
    let mut raw = Vec::with_capacity(VOXEL_LEN * 2 + COL_LEN * 4);
    raw.extend_from_slice(&chunk.blocks);
    raw.extend_from_slice(&chunk.light);
    raw.extend_from_slice(&chunk.heightmap);
    for &t in &chunk.biome_tints {
        raw.extend_from_slice(&t);
    }
    encode_rle(&raw)
}

fn deserialize_chunk_payload(cx: i32, cz: i32, compressed: &[u8]) -> Result<StoredChunk, String> {
    let expected = VOXEL_LEN * 2 + COL_LEN * 4;
    let raw = decode_rle(compressed, expected)?;
    let blocks = raw[..VOXEL_LEN].to_vec();
    let light = raw[VOXEL_LEN..VOXEL_LEN * 2].to_vec();
    let mut off = VOXEL_LEN * 2;
    let heightmap = raw[off..off + COL_LEN].to_vec();
    off += COL_LEN;
    let mut biome_tints = Vec::with_capacity(COL_LEN);
    for _ in 0..COL_LEN {
        biome_tints.push([raw[off], raw[off + 1], raw[off + 2]]);
        off += 3;
    }
    Ok(StoredChunk {
        cx,
        cz,
        blocks,
        light,
        heightmap,
        biome_tints,
    })
}

#[inline]
fn region_coords(cx: i32, cz: i32) -> (i32, i32, usize) {
    let rx = cx.div_euclid(REGION_DIM);
    let rz = cz.div_euclid(REGION_DIM);
    let lx = cx.rem_euclid(REGION_DIM) as usize;
    let lz = cz.rem_euclid(REGION_DIM) as usize;
    (rx, rz, lz * REGION_DIM as usize + lx)
}

#[inline]
fn region_file_path(world_dir: &Path, rx: i32, rz: i32) -> PathBuf {
    world_dir.join("regions").join(format!("r.{rx}.{rz}.vreg"))
}

/// Loads one persisted chunk column from its `.vreg` region file if present on disk.
pub fn load_chunk_from_disk(world_dir: &Path, cx: i32, cz: i32) -> Option<StoredChunk> {
    let (rx, rz, slot) = region_coords(cx, cz);
    let path = region_file_path(world_dir, rx, rz);
    let mut f = File::open(path).ok()?;
    let mut header = vec![0u8; HEADER_BYTES];
    f.read_exact(&mut header).ok()?;
    if &header[0..8] != REGION_MAGIC {
        return None;
    }
    let off_pos = 16 + slot * 4;
    let len_pos = 16 + REGION_SLOTS * 4 + slot * 4;
    let offset = u32::from_le_bytes(header[off_pos..off_pos + 4].try_into().ok()?);
    let length = u32::from_le_bytes(header[len_pos..len_pos + 4].try_into().ok()?);
    if offset == 0 || length == 0 {
        return None;
    }
    f.seek(SeekFrom::Start(offset as u64)).ok()?;
    let mut payload = vec![0u8; length as usize];
    f.read_exact(&mut payload).ok()?;
    deserialize_chunk_payload(cx, cz, &payload).ok()
}

/// Saves modified chunk columns grouped by `.vreg` region, updating `progress` smoothly for the Saving UI.
pub fn save_chunks_with_progress(
    world_dir: &Path,
    chunks: &[StoredChunk],
    progress: Option<&SharedSaveProgress>,
) -> Result<usize, String> {
    let regions_dir = world_dir.join("regions");
    fs::create_dir_all(&regions_dir)
        .map_err(|e| format!("create regions dir {}: {e}", regions_dir.display()))?;

    let total = chunks.len();
    if let Some(p) = progress {
        let mut g = p.lock().unwrap();
        g.active = true;
        g.saved = 0;
        g.total = total;
        g.finished = false;
        g.error = None;
        g.status = format!("Compressing 0 / {total} chunks...");
    }

    if chunks.is_empty() {
        if let Some(p) = progress {
            let mut g = p.lock().unwrap();
            g.finished = true;
            g.active = false;
            g.status = "World up to date.".into();
        }
        return Ok(0);
    }

    let mut by_region: HashMap<(i32, i32), Vec<(usize, &StoredChunk)>> = HashMap::new();
    for chunk in chunks {
        let (rx, rz, slot) = region_coords(chunk.cx, chunk.cz);
        by_region.entry((rx, rz)).or_default().push((slot, chunk));
    }

    let mut saved_done = 0usize;
    for ((rx, rz), updates) in by_region {
        let path = region_file_path(world_dir, rx, rz);
        let mut slot_payloads: Vec<Option<Vec<u8>>> = vec![None; REGION_SLOTS];

        // Preserve any already-saved slots in this region file
        if let Ok(existing_bytes) = fs::read(&path) {
            if existing_bytes.len() >= HEADER_BYTES && &existing_bytes[0..8] == REGION_MAGIC {
                for slot in 0..REGION_SLOTS {
                    let op = 16 + slot * 4;
                    let lp = 16 + REGION_SLOTS * 4 + slot * 4;
                    let off = u32::from_le_bytes(existing_bytes[op..op + 4].try_into().unwrap()) as usize;
                    let len = u32::from_le_bytes(existing_bytes[lp..lp + 4].try_into().unwrap()) as usize;
                    if off >= HEADER_BYTES && len > 0 && off + len <= existing_bytes.len() {
                        slot_payloads[slot] = Some(existing_bytes[off..off + len].to_vec());
                    }
                }
            }
        }

        for (slot, chunk) in updates {
            let encoded = serialize_chunk_payload(chunk);
            slot_payloads[slot] = Some(encoded);
            saved_done += 1;
            if let Some(p) = progress {
                let mut g = p.lock().unwrap();
                g.saved = saved_done;
                g.status = format!("Saving region ({rx}, {rz}) — {saved_done} / {total} chunks");
            }
        }

        // Write contiguous region archive via atomic temp swap
        let mut out_bytes = vec![0u8; HEADER_BYTES];
        out_bytes[0..8].copy_from_slice(REGION_MAGIC);
        let present_count = slot_payloads.iter().filter(|s| s.is_some()).count() as u32;
        out_bytes[8..12].copy_from_slice(&present_count.to_le_bytes());

        for (slot, maybe_data) in slot_payloads.iter().enumerate() {
            if let Some(payload) = maybe_data {
                let off = out_bytes.len() as u32;
                let len = payload.len() as u32;
                let op = 16 + slot * 4;
                let lp = 16 + REGION_SLOTS * 4 + slot * 4;
                out_bytes[op..op + 4].copy_from_slice(&off.to_le_bytes());
                out_bytes[lp..lp + 4].copy_from_slice(&len.to_le_bytes());
                out_bytes.extend_from_slice(payload);
            }
        }

        let tmp = regions_dir.join(format!("r.{rx}.{rz}.vreg.tmp"));
        fs::write(&tmp, &out_bytes).map_err(|e| format!("write {}: {e}", tmp.display()))?;
        let _ = fs::remove_file(&path);
        fs::rename(&tmp, &path).map_err(|e| format!("rename {}: {e}", path.display()))?;
    }

    if let Some(p) = progress {
        let mut g = p.lock().unwrap();
        g.saved = total;
        g.finished = true;
        g.active = false;
        g.status = format!("Saved {total} chunks cleanly.");
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_storage_roundtrips_chunks_and_reports_progress() {
        let base = std::env::temp_dir().join(format!("lighting_engine_storage_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let inv = [(0u8, 0u16); 36];
        let mut meta = WorldMeta::new(
            "test_valley".into(),
            "Test Valley".into(),
            0xDEAD_BEEF_1234_5678,
            [12.5, 118.0, -4.25],
            inv,
        );
        meta.inventory[0] = (19, 64);
        save_world_meta(&base, &meta).unwrap();

        let world_dir = base.join("test_valley");
        let mut blocks = vec![3u8; VOXEL_LEN];
        for i in (VOXEL_LEN / 2)..VOXEL_LEN {
            blocks[i] = 0;
        }
        blocks[123] = 19;
        let mut light = vec![0xF0u8; VOXEL_LEN];
        light[123] = 0xFE;
        let heightmap = vec![115u8; COL_LEN];
        let biome_tints = vec![[0x66u8, 0x99, 0x44]; COL_LEN];

        let chunks = vec![
            StoredChunk {
                cx: -3,
                cz: 5,
                blocks: blocks.clone(),
                light: light.clone(),
                heightmap: heightmap.clone(),
                biome_tints: biome_tints.clone(),
            },
            StoredChunk {
                cx: 12,
                cz: -1,
                blocks,
                light,
                heightmap,
                biome_tints,
            },
        ];

        let progress = Arc::new(Mutex::new(SaveProgress::default()));
        let saved = save_chunks_with_progress(&world_dir, &chunks, Some(&progress)).unwrap();
        assert_eq!(saved, 2);
        {
            let g = progress.lock().unwrap();
            assert_eq!(g.saved, 2);
            assert_eq!(g.total, 2);
            assert!(g.finished);
        }

        let loaded = load_chunk_from_disk(&world_dir, -3, 5).expect("chunk must load from vreg");
        assert_eq!(loaded.blocks[123], 19);
        assert_eq!(loaded.light[123], 0xFE);
        assert_eq!(loaded.heightmap[0], 115);
        assert_eq!(loaded.biome_tints[0], [0x66, 0x99, 0x44]);

        let listed = list_worlds(&base, inv);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].seed, 0xDEAD_BEEF_1234_5678);
        assert_eq!(listed[0].inventory[0], (19, 64));

        delete_world(&base, "test_valley").unwrap();
        assert!(list_worlds(&base, inv).is_empty());
        let _ = fs::remove_dir_all(&base);
    }
}
