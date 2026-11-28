# Lighting Engine — Architecture Blueprint (v3)

## 1. Overview
`lighting_engine` is a zero-dependency, pure-Rust 3D voxel engine targeting Windows (`x86_64-pc-windows-gnu` and `x86_64-pc-windows-msvc`) using raw Win32 FFI (`kernel32.dll`, `user32.dll`, `gdi32.dll`) and dynamically loaded Vulkan (`vulkan-1.dll`) with compile-time SPIR-V shaders embedded directly into the standalone `.exe`.

---

## 2. v3 Architecture Upgrades
1. **True 3D Voxelized Cumulus Clouds (`src/world/clouds.rs`, `shaders/clouds.vert` / `.frag`) — *Simple Clouds* Style:**
   - Replaces the laggy, blurry fullscreen volumetric raymarch pass with **actual 3D face-culled voxelized cumulus cloud geometry** built from a seamless periodic `128 × 14 × 128` 3D cloud grid (`12m × 8m × 12m` cloud voxels = `1536m × 112m × 1536m` tile, drawn wrapped in `2×2` around the camera at `Y = 164..276`).
   - Renders inside `OpaquePass` with hardware depth testing (`GREATER_OR_EQUAL`, `depthWrite = true`) at **< 0.05 ms** GPU cost and **zero rotation/horizon dispersion artifacts**.
   - Precomputes per-vertex 4-neighbor cloud voxel AO, thickness depth (`up_depth`), and height fraction so cumulus domes have luminous sunlit tops, crisp directional face shading, and cool slate-gray/indigo storm undersides.
2. **Natural Sloped Terrain & Broad Valleys (`src/world/generator.rs`):**
   - Replaces steep plateau steps, sharp V-ridges, and cliff-cut river canyons with smooth low-frequency macro landforms (`continentalness`, `erosion`, broad `80`-block U-shaped river valleys, softly rounded mountain massifs, gentle talus mesa skirts, sweeping desert dunes, and smooth 1-block walkable hills).
   - Removes 3D cliff overhang noise from rolling hills and plains; limits bare rock cliffs to true steep mountain slopes (`max_dh >= 3`).
3. **Crisp, Fog-Free Natural Color & Filmic Pipeline (`shaders/post.frag`, `shaders/common.glsl`, `src/time_of_day.rs`):**
   - Replaces the overly bright/washed AgX curve with a calibrated ACES-inspired filmic curve preserving deep clear cobalt sky blues, earthy olive/forest foliage, warm stone strata, and rich grounded shadow contrast.
   - Reduces daytime aerial fog dramatically (`fog_start = 95m`, subtle `0.00012–0.00016` density, `0.35` max cap) to eliminate whitewash while retaining gentle distant horizon perspective.
4. **Polished Built-In Zero-Dependency GUI (`src/ui/`):**
   - Snaps all UI geometry to integer pixel coordinates and uses strict **integer font scaling (`2.0x` body, `3.0x` headers)** on a crisp `5×7` bitmap font inside a `256×256` RGBA8 atlas alongside **procedural 3D isometric cube thumbnails** (`20×20` per block).
   - Responsive screen-aware layouts with outer drop shadows, double-beveled warm dark frames, clickable hotbar/inventory slots, interactive Settings sliders/toggles, and the `F3` live technical debugger.

---

## 3. Directory Tree

```text
lighting_engine/
├── .cargo/config.toml        # MinGW-w64 linker config for x86_64-pc-windows-gnu
├── Cargo.toml                # Zero external crates ([dependencies] & [build-dependencies] empty)
├── build.rs                  # Compiles shaders/*.vert|.frag -> $OUT_DIR/*.spv via glslc
├── plan.md                   # This architectural blueprint
├── shaders/
│   ├── common.glsl           # Shared FrameUBO, clear Rayleigh/Mie sky, cloud shadows & held light
│   ├── sky.vert / sky.frag   # Atmospheric sky dome, sun/lunar discs, twinkling starfield
│   ├── clouds.vert / .frag   # 8-byte CloudVertex 3D voxel cumulus renderer (OpaquePass)
│   ├── terrain.vert / .frag  # Packed 12B voxel mesh, wind sway, strata grain, held torch light
│   ├── selection.vert / .frag# Targeted block wireframe highlight
│   ├── water.vert / .frag    # Packed 8B water mesh, Beer-Lambert absorption, Fresnel, glints
│   ├── post.vert / .frag     # Underwater absorption/caustics, filmic tonemap, IGN dither
│   └── ui.vert / ui.frag     # Crisp pixel-aligned HUD, isometric block icons, menus & debugger
└── src/
    ├── main.rs               # Engine loop, walk/fly physics, hotbar/GUI, handheld torch, telemetry
    ├── math.rs               # Vec2/3/4, IVec3, Mat4 (Reversed-Z), Quat, Frustum, DDA, AABB+step
    ├── noise.rs              # Seeded Perlin 2D/3D, Simplex 2D/3D, fBM, Ridged, Worley, Warp
    ├── time_of_day.rs        # 7-phase continuous day/night curves & cozy natural grading
    ├── win32.rs              # Raw Win32 windowing, DPI, WM_INPUT mouse, QPC clock, DLL loader
    ├── ui/
    │   ├── mod.rs            # Responsive HUD, Inventory, Settings & F3 Debugger logic
    │   ├── font.rs           # Crisp 5x7 font + 256x256 atlas with 3D isometric block icons
    │   └── render.rs         # Pixel-snapped UiVertex batch builder (double-bevel panels, shadows)
    ├── world/
    │   ├── mod.rs            # Multi-threaded streaming coordinator (3x3 gated meshing), physics API
    │   ├── block.rs          # BlockId palette (0..=36), opacity, emission, geometry & UI colors
    │   ├── chunk.rs          # 16x256x16 ChunkColumn + 16x16x16 render sections
    │   ├── clouds.rs         # Periodic 128x14x128 3D voxel cumulus generator & face-culled mesher
    │   ├── generator.rs      # Smooth sloped Vintage-Story landforms, 13 biomes, caves & 5 trees
    │   ├── lighting.rs       # Cross-chunk dual-channel 4-bit Sky + Block BFS light/de-light engine
    │   └── mesher.rs         # 4-neighbor smooth light, 4-level AO + diagonal flip, compact packing
    └── vulkan/
        ├── mod.rs            # Public Renderer exports
        ├── ffi.rs            # Exact #[repr(C)] Vulkan 1.0/1.1 + Win32 surface + Swapchain bindings
        ├── loader.rs         # Runtime vulkan-1.dll loader & proc address table
        ├── allocator.rs      # Coalescing device-local ArenaSlab sub-allocator + StagingRing
        └── renderer.rs       # Swapchain, OpaquePass(Sky+Terrain+Clouds+Sel)->WaterPass->PostPass(UI)
```

---

## 4. Render Graph (v3)
1. **OpaquePass** (`hdr_color` clear black, `scene_depth` clear `0.0` Reversed-Z):
   - Sky & Celestial Dome (`depthCompare = ALWAYS`, `depthWrite = false`)
   - Opaque Terrain & Foliage (`depthCompare = GREATER_OR_EQUAL`, `depthWrite = true`)
   - **3D Voxelized Cumulus Clouds** (`pipe_clouds`, `2×2` wrapped `1536m` tile drifting by wind push-constant, `depthCompare = GREATER_OR_EQUAL`, `depthWrite = true`, `cullMode = BACK_BIT`)
   - Block Selection Wireframe
2. **Copy Barrier**: `hdr_color -> scene_color_copy`, `scene_depth -> depth_copy`
3. **WaterPass**: Beer-Lambert depth absorption, refraction, wave normals, Fresnel sky+cloud reflections, sun/moon glints
4. **Pre-Post Barrier**: `hdr_color -> SHADER_READ_ONLY_OPTIMAL` (`depth_copy` already holds terrain+cloud depth!)
5. **PostPass** (targeting Swapchain image):
   - Underwater fog/caustics, cave adaptation, calibrated filmic tonemapping, sRGB encoding, IGN dithering
   - Built-in Pixel-Snapped GUI (`pipe_ui`)
