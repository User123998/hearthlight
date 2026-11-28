# Deep Research & Worldgen Analysis of `decompiled/` (Vintage Story v1.22.3)

> **Scope & Provenance**: All file counts, paths, class names, constants, algorithms, and pass orders documented here are directly extracted from `/home/wang/backup/lighting_engine/decompiled`.
>
> **Important Note on External Assets**: The `decompiled/` tree contains **zero** runtime JSON or PNG assets (`.cs` = 4,015, `.csproj` = 10, `.ico` = 3, `.sln` = 1, `.slnx` = 1, extensionless = 2; **4,032 files total**). All parametric worldgen tables (`worldgen/*.json`, schematics, tree definitions, rock strata, block layers, deposits, dungeons, colormaps) are loaded dynamically at runtime via `ICoreAPI.Assets`. Exact C# asset paths and deserialized field schemas are mapped below.

---

## 1. Solution Architecture & Complete File Inventory

The decompiled codebase represents **Vintage Story `1.22.3`** (worldgen pipeline **`worldgenVersion = 3`**, verified in `ServerMapRegion.cs` and `ServerSystemSupplyChunks.cs`). It is organized into **10 Visual Studio projects** plus **2 root solution files**.

### 1.1 Complete Project & Subdirectory Breakdown (All 4,032 Files)

| Project / Root | Subdirectory Breakdown | File Count |
| :--- | :--- | ---: |
| **Root (`.`)** | `Vintagestory.sln`, `Vintagestory.slnx` | **2** |
| **`ModMaker`** | `.` (1), `ModMaker` (2), `Properties` (1) | **4** |
| **`VSCrashReporter`** | `.` (3), `Properties` (1) | **4** |
| **`VSCrashReporterLib`** | `.` (3), `Properties` (1), `VSCrashReporter` (1) | **5** |
| **`Vintagestory`** | `.` (2), `Properties` (1), `Vintagestory` (1) | **4** |
| **`VintagestoryServer`** | `.` (2), `Properties` (1), `Vintagestory` (1) | **4** |
| **`VSCreativeMod`** | `.` (4), `Properties` (1), `VSCreativeMod` (3), `Vintagestory/GameContent` (3), `Vintagestory/ServerMods` (3), `.../ServerMods/NoObf` (1), `.../ServerMods/WorldEdit` (37) | **52** |
| **`VSEssentials`** | `.` (9), `FluffyClouds` (6), `Properties` (1), `VSEssentialsMod/Entity/AI/Task` (1), `Vintagestory/API/Common` (10), `Vintagestory/Essentials` (9), `Vintagestory/GameContent` (314), **`Vintagestory/ServerMods` (134)**, **`Vintagestory/ServerMods/NoObf` (40)**, `Vintagestory/Systems` (1) | **525** |
| **`VSSurvivalMod`** | `.` (7), `Properties` (1), `VSSurvivalMod/Systems/ChiselModes` (8), `Vintagestory/API/Client` (2), `Vintagestory/API/Common` (3), `Vintagestory/Client/NoObf` (4), `Vintagestory/GameContent` (1,175), `Vintagestory/GameContent/Mechanics` (67), **`Vintagestory/ServerMods` (30)**, `Vintagestory/Systems` (2) | **1,299** |
| **`VintagestoryAPI`** | `.` (8), `CompactExifLib` (17), `ProperVersion` (1), `Properties` (1), `Vintagestory/API` (2), `Vintagestory/API/Client` (291), `.../Client/Tesselation` (2), `.../API/Common` (478), `.../Common/CommandAbbr` (2), `.../Common/Entities` (38), `.../API/Config` (12), `.../API/Datastructures` (76), `.../API/MathTools` (102), `.../API/Net` (2), `.../API/Server` (41), `.../API/Util` (35), `Client/NoObf` (1), `Common` (2), `Common/Collectible/Block` (2), `Datastructures` (2), `GameContent` (7), `Util` (1) | **1,123** |
| **`VintagestoryLib`** | `.` (283, mostly ProtoBuf `Packet_*`), `Properties` (1), `System/Text/RegularExpressions/Generated` (2), `Vintagestory` (5), `API/Common` (1), `Client` (60), `Client/Gui` (5), `Client/MaxObf` (1), `Client/Network` (1), `Client/NoObf` (334), `Client/Util` (1), `ClientNative` (2), `Common` (137), `Common/Convert` (1), `Common/Database` (7), `Common/Datastructures` (2), `Common/Network/Packets` (5), `ModDb` (7), **`Server` (140)**, `Server/Database` (3), `Server/Network` (6), `Server/Systems` (5), `VintagestoryLib/Server/Systems` (1) | **1,010** |
| **Total** | | **4,032** |

---

### 1.2 Verbatim Inventory of Worldgen & World-Shaping Files

#### A. `VSEssentials/Vintagestory/ServerMods` (174 Files — Primary Worldgen Engine)
All **134** files in `VSEssentials/Vintagestory/ServerMods/` and **40** files in `NoObf/` constitute the core survival & standard worldgen module:

- **Base Configuration & Orchestration (8)**:
  - `VSEssentials/Vintagestory/ServerMods/Core.cs`
  - `VSEssentials/Vintagestory/ServerMods/ModStdWorldGen.cs`
  - `VSEssentials/Vintagestory/ServerMods/TerraGenConfig.cs`
  - `VSEssentials/Vintagestory/ServerMods/NoObf/GlobalConfig.cs`
  - `VSEssentials/Vintagestory/ServerMods/DebugDrawMode.cs`
  - `VSEssentials/Vintagestory/ServerMods/WgenCommands.cs`
  - `VSEssentials/Vintagestory/ServerMods/JsonExport.cs`
  - `VSEssentials/Vintagestory/ServerMods/ModCompatiblityUtil.cs`
- **Pass 0 / Region Macro Maps, Climate & Noise Layers (43)**:
  - `GenMaps.cs`, `ClimateConditions.cs`, `ForceClimate.cs`, `ForceLandform.cs`, `LatitudeData.cs`
  - `MapLayerBase.cs`, `MapLayerTransformBase.cs`, `MapLayerBlur.cs`, `MapLayerClimate.cs`, `MapLayerCustomPerlin.cs`, `MapLayerDebugWind.cs`, `MapLayerDoublePerlin.cs`, `MapLayerExactZoom.cs`, `MapLayerFuzzyZoom.cs`, `MapLayerGeoProvince.cs`, `MapLayerLandforms.cs`, `MapLayerLines.cs`, `MapLayerOceans.cs`, `MapLayerOre.cs`, `MapLayerPerlin.cs`, `MapLayerPerlinUpheavel.cs`, `MapLayerPerlinWobble.cs`, `MapLayerWobbled.cs`, `MapLayerWobbledForest.cs`
  - `NoiseBase.cs`, `NoiseClimate.cs`, `NoiseClimatePatchy.cs`, `NoiseClimateRealistic.cs`, `NoiseGeoProvince.cs`, `NoiseLandforms.cs`, `NoiseOcean.cs`, `NoiseOre.cs`, `NoiseWind.cs`
  - `LerpedWeightedIndex2DMap.cs`, `WeightedIndex.cs`, `WeightedOctavedNoise.cs`, `PolarVector.cs`, `XZ.cs`
  - `NoObf/GeologicProvinceRockStrata.cs`, `NoObf/GeologicProvinceVariant.cs`, `NoObf/GeologicProvinces.cs`, `NoObf/LandformVariant.cs`, `NoObf/LandformsWorldProperty.cs`
- **Terrain, Rock Strata & Caves — Pass 1 (20 `ServerMods` + 2 `API/Common`)**:
  - `GenTerra.cs`, `GenRockStrataNew.cs`, `RockStrataVariant.cs`, `EnumRockGroup.cs` (`VSEssentials/Vintagestory/API/Common/RockStrataConfig.cs`, `VSEssentials/Vintagestory/API/Common/EnumStratumGenDir.cs`)
  - `NoObf/RockstrataWorldProperty.cs`
  - `GenCaves.cs`, `GenPartial.cs`, `HotSpringGenData.cs`
  - `GenBlockLayers.cs`, `BlockLayer.cs`, `BlockLayerConfig.cs`, `BlockLayerCodeByBiome.cs`, `BlockLayerCodeByMin.cs`
  - `LakeBedLayerProperties.cs`, `LakeBedBlockCodeByMin.cs`, `BeachLayerProperties.cs`, `SnowLayerProperties.cs`
  - `TallGrassProperties.cs`, `TallGrassBlockCodeByBiome.cs`, `TallGrassBlockCodeByMin.cs`
- **Terrain Features, Hot Springs, Ponds & Deposits — Pass 2 (18)**:
  - `GenTerraPostProcess.cs`, `GenHotSprings.cs`, `GenPonds.cs`
  - `GenDeposits.cs`, `Deposits.cs`, `DepositVariant.cs`, `DepositBlock.cs`, `ResolvedDepositBlock.cs`, `EnumGradeDistribution.cs`
  - `DepositGeneratorBase.cs`, `DepositGeneratorRegistry.cs`, `DiscDepositGenerator.cs`, `AnywhereDiscGenerator.cs`, `FollowSealevelDiscGenerator.cs`, `FollowSurfaceDiscGenerator.cs`, `FollowSurfaceBelowDiscGenerator.cs`, `ChildDepositGenerator.cs`, `AlluvialDepositGenerator.cs`
- **Structures, Villages & Area Registry (25)**:
  - `GenStructures.cs`, `GenStructuresPosPass.cs`, `ModSystemWorldGenStructures.cs`
  - `WorldGenAreaProvider.cs`, `IWorldGenArea.cs`, `IStructureProvider.cs`, `IStoryStructureSystem.cs`, `StoryStructureLocation.cs`
  - `WorldGenStructureBase.cs`, `WorldGenStructure.cs`, `WorldGenStructuresConfig.cs`, `WorldGenStructuresConfigBase.cs`
  - `WorldGenVillage.cs`, `WorldGenVillageConfig.cs`, `VillageSchematic.cs`, `WorldGenStoryStructure.cs`, `WorldGenStoryStructuresConfig.cs`
  - `BlockSchematicStructure.cs`, `BlockSchematicPartial.cs`, `EnumStructurePlacement.cs`, `GeneratableStructure.cs`, `DidGenerate.cs`, `PeventSchematicAtDelegate.cs`
  - `HookGeneratedStructure.cs`, `PathAndOffset.cs`
- **Vegetation, Patches, Trees, Forest Floor, Rivulets, Lighting, Snow & Creatures — Passes 3–5 (34)**:
  - `GenVegetationAndPatches.cs`, `IBlockPatchModifier.cs`, `NoObf/BlockPatch.cs`, `NoObf/BlockPatchConfig.cs`, `NoObf/EnumBlockPatchPlacement.cs`
  - `ForestFloorSystem.cs`, `ForestFloorHelper.cs`, `IBlockForestFloor.cs`, `IBlockLog.cs`, `IBlockSoil.cs`
  - `TreeGen.cs`, `TreeGenInstance.cs`, `TreeGeneratorsUtil.cs`, `WgenTreeSupplier.cs`, `EnumTreeGenMode.cs`, `EnumTreeType.cs`, `PlaceResumeState.cs`, `TryGenerateHandler.cs`
  - `NoObf/TreeGenBlocks.cs`, `NoObf/TreeGenBranch.cs`, `NoObf/TreeGenConfig.cs`, `NoObf/TreeGenProperties.cs`, `NoObf/TreeGenRoot.cs`, `NoObf/TreeGenTree.cs`, `NoObf/TreeGenTrunk.cs`, `NoObf/TreeVariant.cs`, `NoObf/EnumTreeHabitat.cs`
  - `WoodWorldProperty.cs`, `WorldWoodPropertyVariant.cs`
  - `GenRivulets.cs`, `GenLightSurvival.cs`, `GenSnowLayer.cs`, `GenCreatures.cs`, `SpawnOppurtunity.cs`
- **Registries, JSON Loaders, Color Maps & Helpers in `VSEssentials` (26 `ServerMods` + 4 `GameContent`)**:
  - `LoadColorMaps.cs`, `DictionaryExtensions.cs`, `RandomExtensions.cs`, `RegistryObjectVariantGroup.cs`, `ModBasicBlocksLoader.cs`
  - `NoObf/` JSON/Asset Loaders (21): `BlockCropPropertiesType.cs`, `BlockType.cs`, `ClientEntityConfig.cs`, `CollectibleBehaviorType.cs`, `CollectibleType.cs`, `CropBehaviorType.cs`, `EntityType.cs`, `EnumJsonPatchOp.cs`, `InerhitableRotatableCube.cs`, `Inheritance.cs`, `ItemType.cs`, `JsonPatch.cs`, `ModJsonPatchLoader.cs`, `ModRegistryObjectTypeLoader.cs`, `PatchCondition.cs`, `PatchModDependence.cs`, `RegistryObjectType.cs`, `ResolvedVariant.cs`, `ServerEntityConfig.cs`, `StringBuilderCache.cs`, `VariantEntry.cs`
  - `VSEssentials/Vintagestory/GameContent/`: `UpdateSnowLayerChunk.cs`, `WorldMapManager.cs`, `ChunkMapLayer.cs`, `NoiseConfig.cs`

#### B. `VSSurvivalMod` Worldgen, Dungeons, Devastation & Story Locations
- **`VSSurvivalMod/Vintagestory/ServerMods/` (30 files — Tiled Dungeons, Devastation & Ext Tools)**:
  - **Worldgen Passes & Dungeons (15)**: `GenDevastationLayer.cs`, `GenDungeons.cs`, `ModSystemTiledDungeons.cs`, `DungeonGenerator.cs`, `DungeonGenWorkspace.cs`, `DungeonLocation.cs`, `DungeonPlaceTask.cs`, `DungeonTile.cs`, `DungeonTileSide.cs`, `TilePlaceTask.cs`, `TiledDungeon.cs`, `TiledDungeonConfig.cs`, `LandformConstraint.cs`, `WgenCommandsExt.cs`, `GuiDialogTiledDungeon.cs`
  - **Other Survival ServerMods / Tools (15)**: `BlockBehaviorOmniRotatable.cs`, `ChiselBlockBulkSetMaterial.cs`, `ChiselBlockInEdit.cs`, `ChiselToolRegisterUtil.cs`, `EnumSlabPlaceMode.cs`, `MicroblockCommands.cs`, `MicroblockTool.cs`, `ModSystemDetailModeSync.cs`, `NpcControl.cs`, `RecipeLoader.cs`, `SetDetailModePacket.cs`, `TreeGenTool.cs`, `TreeToolRegisterUtil.cs`, `UpgradeHerePacket.cs`, `UpgradeTasks.cs`
- **`VSSurvivalMod/Vintagestory/GameContent/` & `Systems/` Story / Worldgen Integration**:
  - `GenStoryStructures.cs`, `StoryStructures.cs`, `StoryStructuresSpawnConditions.cs`, `StoryGenFailed.cs`
  - `Timeswitch.cs`, `CmdTimeswitch.cs`, `DevaLocation.cs`, `BlockDevastationGrowth.cs`, `ModSystemDevastationEffects.cs`, `MobExtraSpawnsDeva.cs`
  - `VSSurvivalMod/Vintagestory/Systems/StoryLockableDoor.cs`, `StoryLockableDoors.cs`
  - `VSSurvivalMod/Vintagestory/GameContent/FruitTreeWorldGenConds.cs`

#### C. `VSCreativeMod/Vintagestory/ServerMods` (41 Files — Superflat & WorldEdit)
- **Superflat Worldgen (`4` files)**:
  - `Core.cs`
  - `GenBlockLayersFlat.cs`
  - `GenLightCreative.cs`
  - `NoObf/FlatWorldGenConfig.cs`
- **WorldEdit Tools & Networking (`37` files in `WorldEdit/`)**:
  - `WorldEdit.cs`, `WorldEditClientHandler.cs`, `WorldEditWorkspace.cs`, `ToolBase.cs`, `ToolRegistry.cs`, `SelectTool.cs`, `AirBrushTool.cs`, `EraserTool.cs`, `ErodeTool.cs`, `FloodFillTool.cs`, `GrowShrinkTool.cs`, `ImportTool.cs`, `LineTool.cs`, `MoveTool.cs`, `PaintBrushTool.cs`, `RaiseLowerTool.cs`, `RepeatTool.cs`, `ShapeToPositionList.cs`, `GuiDialogConfirmAcceptFile.cs`, `EnumAirBrushApply.cs`, `EnumAirBrushMode.cs`, `EnumBrushMode.cs`, `EnumBrushShape.cs`, `EnumDepthLimit.cs`, `EnumGrowShrinkMode.cs`, `EnumHeightToolMode.cs`, `EnumLineStartPoint.cs`, `EnumRepeatSelectionMode.cs`, `EnumRepeatToolMode.cs`, `EnumToolOffsetMode.cs`, `EnumWorldEditConstraint.cs`, `ChangePlayerModePacket.cs`, `CopyToClipboardPacket.cs`, `PreviewBlocksPacket.cs`, `RequestWorkSpacePacket.cs`, `SchematicJsonPacket.cs`, `WorldInteractPacket.cs`

#### D. `VintagestoryAPI` Core Worldgen Contracts & Math
- **`Vintagestory/API/Server/`**: `EnumWorldGenPass.cs`, `EnumWorldgenPreset.cs`, `IChunkColumnGenerateRequest.cs`, `IWorldGenBlockAccessor.cs`, `IWorldGenHandler.cs`, `IChunkProviderThread.cs`, `IChunkProvider.cs`, `IServerChunk.cs`, `ChunkLoadOptions.cs`, `ChunkPeekOptions.cs`, `OnChunkPeekedDelegate.cs`
- **`Vintagestory/API/Common/`**: `ModSystem.cs`, `Climate.cs`, `ClimateCondition.cs`, `EnumGetClimateMode.cs`, `OnGetClimateDelegate.cs`, `BlockSchematic.cs`, `GeneratedStructure.cs`, `IStructureLocation.cs`, `MultiblockStructure.cs`, `IMapRegion.cs`, `IMapChunk.cs`, `IServerMapChunk.cs`, `IWorldChunk.cs`, `IChunkBlocks.cs`, `IChunkLight.cs`, `PlayerSpawnPos.cs`, `MapRegionGeneratorDelegate.cs`, `MapChunkGeneratorDelegate.cs`, `ChunkColumnGenerationDelegate.cs`, `WorldGenHookDelegate.cs`, `WorldGenThreadDelegate.cs`, `PreventTerrainHeightSmoothingDelegate.cs`, `TrySpawnEntityDelegate.cs`, `TrySpawnGroupDelegate.cs`, `Entities/BaseSpawnConditions.cs`, `Entities/ClimateSpawnCondition.cs`, `Entities/WorldGenSpawnConditions.cs`, `Entities/RuntimeSpawnConditions.cs`, `Entities/SpawnConditions.cs`
- **`Vintagestory/API/MathTools/`**: `LCGRandom.cs`, `NatFloat.cs`, `EvolvingNatFloat.cs`, `SimplexNoise.cs`, `SimplexNoiseOctave.cs`, `NormalizedSimplexNoise.cs`, `NewNormalizedSimplexFractalNoise.cs`, `NewSimplexNoiseLayer.cs`, `ClampedSimplexNoise.cs`

#### E. `VintagestoryLib` Engine Execution, Caching, Illumination & Storage
- **`Vintagestory/Server/`**: `ServerSystemSupplyChunks.cs`, `ChunkServerThread.cs`, `WorldGenHandler.cs`, `ServerEventAPI.cs`, `BlockAccessorWorldGen.cs`, `BlockAccessorWorldGenUpdateHeightmap.cs`, `WorldgenWorldAccessor.cs`, `ServerMapRegion.cs`, `ServerMapChunk.cs`, `ServerChunk.cs`, `ChunkColumnLoadRequest.cs`, `WorldAPI.cs`, `ServerSystemRelight.cs`, `ServerSystemSupplyChunkCommands.cs`, `MagicNum.cs`, `MapRegionAndPos.cs`, `ServerMapChunkStoreRequest.cs`
- **`Vintagestory/Common/`**: `ChunkIlluminator.cs`, `BlockAccessorMapChunkLoading.cs`
- **`Vintagestory/Client/NoObf/`**: `TerrainIlluminator.cs`, `ClientSystemRelight.cs`
- **Root `Packet_*.cs`**: `Packet_MapRegion*.cs`, `Packet_ServerChunk*.cs`, `Packet_ServerMapChunk*.cs`

---

### 1.3 Referenced External Runtime Asset Paths
These asset keys are requested at runtime by the decompiled C# classes (absent from `decompiled/`):

| Asset Path Pattern | Loader / Consumer Class | Purpose |
| :--- | :--- | :--- |
| `worldgen/global.json` | `GlobalConfig` | Water, saltwater, rapids, lake ice, lava, basalt, mantle, default rock, hot spring bacteria, sludgy gravel, boiling water, devastated soils, meta blocks, spotty moss, creature multiplier |
| `worldgen/layers.json` | `GenBlockLayersFlat` | Ordered bottom-to-top block stack for `"superflat"` worldtype |
| `worldgen/rockstrata.json` | `GenRockStrataNew`, `BlockLayerConfig`, `GenVegetationAndPatches` | Geological rock strata definitions, noise octaves/thresholds, `BottomUp`/`TopDown`, rock groups |
| `worldgen/geologicprovinces.json` | `NoiseGeoProvince` | Province weights, hex colors, per-rock-group `MaxThickness` caps |
| `worldgen/landforms.json` | `NoiseLandforms`, `GenTerra` | Landform variants, climate gates, mutations, 3D octave amplitudes/thresholds, vertical `TerrainYKeyPositions`/`TerrainYKeyThresholds` |
| `worldgen/blocklayers.json` | `BlockLayerConfig`, `GenBlockLayers`, `GenSnowLayer` | Topsoil/subsoil rules, `{rocktype}` templates, `BeachLayer`, `LakeBedLayer`, `OceanBedLayer`, `SnowLayer`, `Tallgrass` |
| `worldgen/deposits.json` | `GenDeposits` (`Deposits`) | Global deposit `ChanceMultiplier` |
| `worldgen/deposits/*` | `GenDeposits` | Array of `DepositVariant` definitions (ore/peat/clay/alluvial/child deposits) |
| `worldgen/structures.json` | `GenStructures` (`WorldGenStructuresConfig`) | Structure groups, climate/forest gates, placement modes, Y offsets, rock-type remap groups |
| `worldgen/villages.json` | `GenStructures` (`WorldGenVillageConfig`) | Village templates & schematic pools |
| `worldgen/schematics/*` | `WorldGenStructureBase`, `WorldGenVillage` | Packed `.json` block schematics |
| `worldgen/blockpatches.json` | `GenVegetationAndPatches` (`BlockPatchConfig`) | Global `ChanceMultiplier` for surface/understory plant & stone patches |
| `worldgen/blockpatches/*` | `GenVegetationAndPatches` | Flora, boulders, mushrooms, corals, ruins scatter definitions |
| `worldgen/treengenproperties.json` | `WgenTreeSupplier` (`TreeGenProperties`) | Tree & shrub climate/fertility/forest/height envelopes, vine thresholds, `treesPerChunk` / `shrubsPerChunk` |
| `worldgen/treegen/*` | `TreeGeneratorsUtil` (`TreeGenConfig`) | Recursive trunk/branch/block geometry for each tree species |
| `worldgen/tileddungeons.json` | `ModSystemTiledDungeons` (`TiledDungeonConfig`) | Procedural jigsaw dungeon definitions, connector rules, min/max tiles, landform constraints |
| `worldgen/dungeontiles/*` | `TiledDungeon`, `DungeonTile` | Modular dungeon room/hall/staircase/surface schematics |
| `worldgen/storystructures.json` | `GenStoryStructures` | Major story landmark definitions, dependency chains, radii, `SkipGenerationFlags` |
| `worldgen/story/<code>/structures.json` & `blockpatches/*` | `GenStructures`, `GenStoryStructures` | Story-specific structure overrides and themed patch sets |
| `worldgen/hookgeneratedstructures/*.json` | `GenStoryStructures.GenerateHookStructure` | Multi-segment procedural towers (`mainElements` + cardinal `endElements`) |
| `worldgen/devastationcracks.png` | `GenDevastationLayer` | Grayscale crack depth map sampled centered on `devastationarea` |
| `worldproperties/block/wood.json` | `TreeGeneratorsUtil` | Maps `wood` variant key to `EnumTreeType` for forest-floor & patch matching |
| `config/colormaps.json` | `LoadColorMaps` | Client seasonal/climate tint colormaps (referenced by shader `colormap.vsh`) |

---

## 2. Engine Orchestration, Scheduling & Pass Lockstep

### 2.1 Spatial Coordinate Hierarchy
- **Chunk (`IServerChunk`)**: `32 × 32 × 32` blocks (`MagicNum.ServerChunkSize = 32`, mask `31 = 0x1F`). Separate solid and fluid layers inside `IChunkBlocks`, plus `LightPositions` and nibble/packed sunlight & HSV blocklight in `IChunkLight`.
- **Chunk Column (`ServerMapChunk`)**: Vertically covers `0 .. MapSizeY - 1` (`ChunkMapSizeY = MapSizeY / 32` chunks, default `256 / 32 = 8`). Tracks:
  - `ushort[1024] WorldGenTerrainHeightMap`: topmost solid rock/ground Y.
  - `ushort[1024] RainHeightMap`: topmost rain-impermeable block Y (updated by water/ice/leaves/snow/structures).
  - `int[1024] TopRockIdMap`: bedrock/top-rock block ID used for `{rocktype}` soil/sand/gravel/cobble inheritance and schematic rock-type remapping.
  - `ushort[1024] SedimentaryThicknessMap`, `byte[1024] CaveHeightDistort`, `ushort YMax`, `int WorldGenVersion`, `EnumWorldGenPass CurrentIncompletePass`, `ScheduledBlockUpdates`, `ScheduledBlockLightUpdates`.
- **Map Region (`ServerMapRegion`)**: `16 × 16` chunk columns = **`512 × 512` blocks** (`MagicNum.ChunkRegionSizeInChunks = 16`, `MagicNum.MapRegionSize = 512`). Stores pre-computed low-res 2D feature maps with padding:
  - `ClimateMap`, `LandformMap`, `GeologicProvinceMap`, `UpheavelMap`, `OceanMap`, `ForestMap`, `BushMap` (`IMapRegion.ShrubMap`), `BiomeMap` (populated by `flowerGen`), `BeachMap`
  - `IntDataMap2D[] RockStrata`, `OreMaps` (`Dictionary<string, IntDataMap2D>`), `OreMapVerticalDistortTop`, `OreMapVerticalDistortBottom`
  - `BlockPatchMaps`, `AnimalSpawnMaps` (`ByteDataMap2D`), `GeneratedStructures` (`List<GeneratedStructure>`), `ModData` (`hotspringlocations`, `dungeonPlaceTasks`, etc.), `worldgenVersion = 3`, `createdGameVersion = "1.22.3"`.

### 2.2 `EnumWorldGenPass` & Full Generator Schedule
Passes (`VintagestoryAPI/Vintagestory/API/Server/EnumWorldGenPass.cs`) execute strictly in numeric order `1 -> 2 -> 3 -> 4 -> 5 -> Done (6)`, and within each pass handlers are sorted by `ModSystem.ExecuteOrder()` (`double`, default `0.1` in `ModSystem.cs`):

| Phase / Hook | `ExecuteOrder()` | `"standard"` Generator Class | Role |
| :--- | :---: | :--- | :--- |
| **InitWorldGenerator** | `0.0`–`0.5` | `GenMaps`, `GenTerra`, `GenRockStrataNew`, `GenBlockLayers`, `GenCaves`, `GenHotSprings`, `GenDeposits`, `GenStructures`, `GenPonds`, `GenStoryStructures`, `GenVegetationAndPatches`, `GenRivulets`, `GenSnowLayer`, `GenCreatures`, `GenDungeons`, `GenDevastationLayer` | Initializes seeds, noises, configs, story positions |
| **MapRegionGen** | default (`0.1`) | `GenMaps` | Generates 9 padded 2D maps + spawn land/landform/climate overrides |
| **MapRegionGen** | `0.1` | `GenRockStrataNew` | Per-stratum 2D noise maps (`rockStrataScale = 16`, pad `2`) |
| **MapRegionGen** | `0.12` | `GenDungeons` | Plans up to 1 dungeon per region (`12` placement tries, `DungeonPlaceTask`) |
| **MapRegionGen** | `0.2` | `GenDeposits` | `OreMapVerticalDistortTop/Bottom` + per-ore `OreMaps` |
| **MapRegionGen** | `0.5` | `GenVegetationAndPatches` | `BlockPatchMaps` (`blockPatchesMapScale = 32`, pad `1`) |
| **MapRegionGen** | `0.1` | `GenCreatures` | `AnimalSpawnMaps` (`ByteDataMap2D`) |
| **MapChunkGen** | `0.3` | `GenCaves` *(also `"superflat"`)* | `CaveHeightDistort[1024]` ceiling/floor roughness |
| **Pass 1: `Terrain`** | `0.0` | `GenTerra` | 3D density terrain, mantle, bedrock, oceans/lakes/ice |
| **Pass 1: `Terrain`** | `0.1` | `GenRockStrataNew` | Replaces bedrock with strata per province group caps |
| **Pass 1: `Terrain`** | `0.3` | `GenCaves` | Random-walk tunnels/shafts + basalts/lava + hot spring tags |
| **Pass 1: `Terrain`** | `0.399` | `GenDevastationLayer` | Crack displacement, devastated soils, Dim 2 ("Past") terrain |
| **Pass 1: `Terrain`** | `0.4` | `GenBlockLayers` | Soil layers, sub-sea basin fill, lakebed/oceanbed, beach, tallgrass |
| **Pass 2: `TerrainFeatures`** | `0.01` | `GenTerraPostProcess` | Deletes isolated floating solid components (`<= 40` blocks) above `seaLevel - 1` |
| **Pass 2: `TerrainFeatures`** | `0.1` *(inherited)* | `GenHotSprings` | Places boiling water, sludgy gravel, and 4 bacterial rim decors |
| **Pass 2: `TerrainFeatures`** | `0.12` | `GenDungeons` | Instantiates dungeon tiles, staircase shafts & surface entrance |
| **Pass 2: `TerrainFeatures`** | `0.2` | `GenDeposits` | Places disc/alluvial/child deposits + surface ore bits |
| **Pass 2: `TerrainFeatures`** | `0.3` | `GenStructures` | Surface ruins, intact structures, underground/cave structures, villages |
| **Pass 2: `TerrainFeatures`** | `0.4` | `GenPonds` | Above-sea-level watertight basins + cave-floor ponds |
| **Pass 2: `TerrainFeatures`** | `0.5` | `GenStructuresPosPass` -> `GenStructures` | Post-pass structures & villages after ponds/initial structures |
| **Pass 3: `Vegetation`** | `0.2` | `GenStoryStructures` | Major story schematics, grass, heightmap sync, hook-generated structures |
| **Pass 3: `Vegetation`** | `0.5` | `GenVegetationAndPatches` | Block patches (pre & post), shrubs, procedural trees + `ForestFloorSystem` |
| **Pass 3: `Vegetation`** | `0.9` | `GenRivulets` | Single-block water/lava springs and mountain-side streams |
| **Pass 3: `Vegetation`** | `0.95` | `GenLightSurvival` | `SunFloodChunkColumnForWorldGen` + `RunScheduledBlockLightUpdates` |
| **Pass 4: `NeighbourSunLightFlood`** | `0.0` | `GenSnowLayer` | Top-surface snow layer based on adjusted climate temperature |
| **Pass 4: `NeighbourSunLightFlood`** | `0.95` | `GenLightSurvival` | `SunFloodChunkColumnNeighboursForWorldGen` across 4 horizontal borders |
| **Pass 5: `PreDone`** | `0.1` | `GenCreatures` | Spawns worldgen herds and companions with lighting/collision checks |

**`"superflat"` Worldtype**: Uses `GenMaps`, `GenCaves` (`MapChunkGen` only), `GenVegetationAndPatches` (`MapRegionGen` + tree loading), `GenCreatures` (`MapRegionGen`), `GenStructures` (`InitSpecialBlocks`), `GenBlockLayersFlat` (Pass 1 @ `0.4`), and `GenLightCreative` (Passes 3 & 4 @ `0.95`).

### 2.3 Neighbourhood Lockstep, Multi-Threading & Block Accessors
1. **Strict Pass-1-Ahead Neighborhood Guarantee (`ServerSystemSupplyChunks.ensurePrettyNeighbourhood`)**:
   - Pass 1 (`Terrain`) can run independently (`CurrentIncompletePass <= EnumWorldGenPass.Terrain -> true`).
   - For **Pass `P >= 2`**, all 8 surrounding chunk columns (`[chunkX - 1 .. chunkX + 1] × [chunkZ - 1 .. chunkZ + 1]`) MUST already have reached at least pass `P` (`EnsureMinimumWorldgenPassAt(..., minPass = P)`), otherwise those neighbors are auto-enqueued at pass `P` and the column waits. This guarantees cross-chunk writes during Pass 2–4 always hit valid unpacked chunks.
   - Because each pass reads/writes into neighbors (`GenStructures`, `TreeGen`, `GenPonds`), the chunk column pipeline prevents race conditions across `MagicNum.MaxWorldgenThreads` (default `1`; when `additionalWorldGenThreadsCount > 0`, separate threads run Pass `1..N` via `GenerateChunkColumns_OnSeparateThread` prioritizing newest `creationTime`, while Pass `0` or higher passes run on the chunk thread).
2. **`BlockAccessorWorldGen`**:
   - Thread-local cached lookup (`chunkCached`, `mapchunkCached`) cleared per column via `BeginColumn()`.
   - Reads/writes both generating chunks in `ChunkServerThread` and already-loaded world chunks, automatically clearing fluids when solid blocks displace liquids, tracking `ScheduledBlockUpdates` (e.g., rivulets triggering water flow on load) and `ScheduledBlockLightUpdates` (deferred lava/emitter lighting applied in Pass 3 `GenLightSurvival`).
3. **3×3 Region Preloading (`GetOrCreateMapRegionEnsureNeighbours`)**:
   - Loading or generating any `MapChunk` guarantees the owning `ServerMapRegion` AND all 8 neighboring `MapRegion`s exist (`dx, dz ∈ [-1, 1]`), triggering `OnMapRegionNeighborsLoaded` so structure/distance queries across region seams (`512×512`) never fail.
4. **Chunk Border Smoothing (Upgraded Old Saves)**:
   - If `savegame.CreatedWorldGenVersion != 3`, newly generated chunks bordering `WorldGenVersion != 3` completed chunks compute a `WeightedTaper[1024]` using cardinal inverse-squared distance weights (`(1 - distToEdge)^2`), unless suppressed by `PreventTerrainHeightSmoothing` (used by `GenDevastationLayer`).
5. **SHA-256 Exclusion Flags (`ModStdWorldGen` & `GenStoryStructures`)**:
   - Ten deterministic category hashes are computed once in `ModStdWorldGen`'s static constructor from UTF-8 strings: `"structures"`, `"patches"`, `"caves"`, `"trees"`, `"shrubs"`, `"hotsprings"`, `"rivulets"`, `"stalag"`, `"pond"`, `"creatures"` (plus `"storyPatches"` in `GenStoryStructures`). Generators call `GetIntersectingStructure(x, z, categoryHash)` or `IBlockPatchModifier` hooks to skip generation inside story locations or protected structures.

---

## 3. Mathematical, PRNG & Noise Foundations

### 3.1 `LCGRandom` & `NoiseBase`
Both `LCGRandom` (`VintagestoryAPI/Vintagestory/API/MathTools/LCGRandom.cs`) and `NoiseBase` (`VSEssentials/Vintagestory/ServerMods/NoiseBase.cs`) use deterministic 64-bit Knuth MMIX LCG constants:
- Multiplier `a = 6364136223846793005L`, increment `c = 1442695040888963407L`.
- `SetWorldSeed(worldSeed)` hashes iteratively 3 times (`seed *= seed * a + c; seed += 1/2/3`).
- `InitPositionSeed(x, z)` mixes `(x, z)` twice through `seed *= seed * a + c; seed += coord` so nearby integer grid points are uncorrelated and platform-independent.
- Note: `LCGRandom` uses `(int)(seed >> 24)` (avoiding low-bit LCG periodicity), while `NoiseBase.NextIntFast(mask)` masks low bits for fast power-of-2 draws in `NoiseClimatePatchy`.

### 3.2 `NatFloat` Parametric Distributions (`VintagestoryAPI/Vintagestory/API/MathTools/NatFloat.cs`)
Most JSON configs (`Radius`, `Thickness`, `Depth`, `Quantity`, `treesPerChunk`, `OffsetX`) deserialize into `NatFloat { offset, avg, var, dist }`:
- `UNIFORM`: `offset + mul * (avg + (u - 0.5) * 2 * var)`
- `GAUSSIAN` / `NARROWGAUSSIAN` / `VERYNARROWGAUSSIAN`: average of **3**, **6**, or **12** uniform draws (CLT approximation)
- `TRIANGLE`: average of **2** uniform draws
- `INVEXP` / `STRONGINVEXP` / `STRONGERINVEXP`: product of **2**, **3**, or **4** `[0,1)` draws (`u^k` heavy tail toward `avg`)
- `INVERSEGAUSSIAN` / `NARROWINVERSEGAUSSIAN`: folded 3- or 6-sum shifting bell tails outward toward +/-`var`
- `DIRAC`: one-shot draw that zeros `avg` and `var` after firing.

### 3.3 Simplex, Normalized Noise & `ColumnNoise` Optimization
1. **`SimplexNoise` (`SimplexNoise.cs`, `SimplexNoiseOctave.cs`)**:
   - Multi-octave OpenSimplex sum with per-octave seed `seed * 65599 + i`.
   - `NoiseFairWarpVector(warpX, warpY, x, y, out dx, out dy)` evaluates coupled X/Y warp vectors without directional bias, used heavily in `GenTerra`.
2. **`NormalizedSimplexNoise` (`NormalizedSimplexNoise.cs`)**:
   - Normalizes raw octave weights via empirically tuned geometric factors:
     - 2D: $\text{norm}_{2D} = \sum_i A_i \cdot 0.73^{i+1}$
     - 3D: $\text{norm}_{3D} = \sum_i A_i \cdot 0.64^{i+1}$
   - Applies threshold deadbanding (`max(0, v - th)` / `min(0, v + th)`), multiplies by `VALUE_MULTIPLIER = 1.2`, and squashes smoothly into `[0, 1]` via:
     $$\text{NoiseValueCurve}(v) = 0.5 \tanh(v) + 0.5, \qquad \text{NoiseValueCurve}^{-1}(p) = 0.5 \ln\!\left(\frac{p}{1 - p}\right)$$
3. **`NewNormalizedSimplexFractalNoise` + `NewSimplexNoiseLayer` (`GenTerra` uses this)**:
   - Replaces `tanh`/`log` and classic OpenSimplex3D with faster rational squashing and rotated-XZ 3D Simplex (`Evaluate_ImprovedXZ`):
     $$\text{NoiseValueCurve}(v) = \frac{v}{2\sqrt{1 + v^2}} + 0.5, \qquad \text{NoiseValueCurve}^{-1}(p) = \frac{2p - 1}{\sqrt{1 - (2p - 1)^2}}$$
   - `ValueMultiplier = 1.1845758506756423`, smoothed thresholding using `GameMath.SmoothMax` / `SmoothMin` with `SmoothingFactor = amp * freq * 3.5`.
   - **`ColumnNoise` Dual-Bound Early-Out**:
     - Computes overall uncurved bound `[BoundMin, BoundMax]` per `(x, z)` column; `y` values with landform threshold `<= BoundMin` are guaranteed solid and `>= BoundMax` are guaranteed air with **zero 3D noise evaluations**.
     - Sorts octaves by decreasing max contribution `(|A_i| - th_i) * 1.184575...` and precomputes remaining suffix uncertainty `StopBound`.
     - `NoiseSign(y, inverseCurvedThreshold)` uses both Lipschitz continuity from the previous `y` evaluation (`MaxYSlope_ImprovedXZ = 5.0 * deltaY`) in a fast pass AND early-exit whenever `|runningValue| >= StopBound` to decide rock solidity without evaluating fine high-frequency octaves.

### 3.4 `MapLayer*` Pipeline & `LerpedWeightedIndex2DMap`
`MapLayerBase` (`VSEssentials/Vintagestory/ServerMods/`) composes grid generators:
- **`MapLayerPerlin` / `MapLayerCustomPerlin`**: evaluates 2D noise mapped/clamped to `[0, 255]` (`CustomPerlin` supports per-octave threshold arrays).
- **`MapLayerPerlinWobble`**: pads parent query by `margin = ceil(intensity)` and warps grid coordinates using 2 coupled `NormalizedSimplexNoise` displacement fields.
- **`MapLayerBlur`**: two-pass separable $O(1)$-sliding-window 4-channel ARGB box blur (`BoxBlurHorizontal` then `BoxBlurVertical`, odd `range` enforced). Notice every channel (`a, r, g, b`) blurs independently!
- **`MapLayerWobbled` / `MapLayerWobbledForest`**: 2–3 octave noise using $3^i$ frequency scaling (`base * 3^i`) + domain wobble (`scale / 3`). `MapLayerWobbledForest` subtracts arid/cold penalty `Clamp(128 - (rain * temp) / 65025, 0, 128)`.
- **`LerpedWeightedIndex2DMap`**: Converts discrete integer index grids (geologic provinces & landforms) into smooth float weight vectors:
  1. Applies a discrete box blur of radius `boxBlurRadius` (`geoProvSmoothingRadius = 2`, `landFormSmoothingRadius = 3`), creating a histogram `WeightedIndex[]` at each coarse texel.
  2. Queries `(x, z)` with a `-0.5` texel center offset and bilinearly interpolates the 4 corner histograms (`WeightsAt(x, z, float[] output)` or sorted indexer `this[x, z]`).

---

## 4. Macro World Maps & Continuous Climate Architecture (`GenMaps` & `Climate`)

### 4.1 Why Vintage Story Has No Biome-Named Blocks
Vintage Story **does not partition the world into discrete biomes** (no "Taiga" or "Acacia Savanna" enum gating grass/wood blocks). Instead:
1. Terrain geometry comes from blended continuous **Landform weight distributions** (`LandformMap`).
2. Underground rock lithology comes from blended continuous **Geologic Province thickness caps** (`GeologicProvinceMap`).
3. Surface soils, vegetation, trees, snow, lakes, and animals query three continuous 8-bit channels packed into **`ClimateMap`**:
   $$\text{ClimateInt} = (\text{Temperature}_{[0..255]} \ll 16) \;|\; (\text{Rainfall}_{[0..255]} \ll 8) \;|\; \text{GeologicActivity}_{[0..255]}$$
4. Note: `ServerMapRegion.BiomeMap` still exists as a serialized `IntDataMap2D`, populated in `GenMaps.cs` by `flowerGen = GetForestMapGen(seed + 223, forestMapScale)`. `BlockLayer` (`Biome = -1`) and `BlockPatch` (`Biome = -1`) keep an optional integer filter for mod compatibility, which vanilla assets leave unused (`-1`), falling back to continuous temperature/rain/fertility/Y rules.

### 4.2 Continuous Climate Equations (`VintagestoryAPI/Vintagestory/API/Common/Climate.cs`)
With `TerraGenConfig.seaLevel` (default `110` for `MapSizeY = 256`) and `TemperatureScaleConversion = 4.25f`:
- **Temperature encoding**: `DescaleTemperature(T) = Clamp((int)((T + 20f) * 4.25f), 0, 255)` (mapping `[-20°C, 40°C]` into `[0, 255]`, `0` -> `-20°C`, `255` -> `+40°C`).
- **Elevation lapse rate**:
  $$\text{temp}_{\text{adj}}(T_{\text{unscaled}}, \Delta y) = \text{Clamp}\!\left(T_{\text{unscaled}} - \frac{\Delta y}{1.5},\; 0,\; 255\right), \quad \Delta y = y - \text{seaLevel}$$
  (`GetScaledAdjustedTemperatureFloat`: `(unscaledTemp - distToSealevel / 1.5f) / 4.25f - 20f`, clamped to `[-20, 40]` server-side or `[-50, 40]` client-side; note the `/1.5f` matches client colormap shaders).
- **Altitude-adjusted rainfall**:
  $$\text{rain}(R, y) = \text{Clamp}\!\left(R + \frac{y - \text{seaLevel}}{2} + 5 \cdot \text{Clamp}(8 + \text{seaLevel} - y,\; 0,\; 8),\; 0,\; 255\right)$$
  (orographic rain increases slightly with altitude and within 8 blocks below sea level along coastlines).
- **Soil Fertility**:
  $$f = \min\!\left(255,\; \frac{R}{2} + \max\!\left(0,\; \frac{R \cdot \text{TempDescaled}}{512}\right)\right), \quad w = 1 - \max\!\left(0,\; \frac{80 - f}{80}\right)$$
  $$\text{Fertility} = \max\!\left(0,\; f - \max\!\left(0,\; 50 \cdot (\text{posYRel} - 0.5)\right) \cdot w\right)$$

### 4.3 Realistic vs. Patchy Climate, Oceans, Spawn Forcing & Landforms
- **`GenMaps.initWorldGen()` & `OnMapRegionGen()`** construct the 9 macro maps per `512×512` region (scaled by `TerraGenConfig` constants: `climateMapScale=32` [16×16 inner], `oceanMapScale=32`, `geoUpheavelMapScale=64`, `forestMapScale=32`, `shrubMapScale=16`, `beachMapScale=16`, `geoProvMapScale=64`, `landformMapScale=16` [32×32 inner]):
  - **Realistic Climate (`NoiseClimateRealistic`)**: Computes polar-to-equator half-period `P = polarEquatorDistance / climateMapScale / climateMapSubScale` (`50000 / 32 / 16 ≈ 97.656`, default `50000` blocks pole-to-equator). Picks a random `ZOffset` inside `startingClimate` (`default [6,14]°C`, `hot [28,32]`, `warm [19,23]`, `cool [-5,1]`, `icy [-15,-10]`) so `MapSizeZ/2` spawns at that band. Temperature follows a triangle wave over `|z|` plus `NextInt(51) - 35` local noise multiplied by `globalTemperature`; rain is uniform `NextInt(256) * globalPrecipitation`; geologic activity is `((NextInt(256)/255f)^(1 / strength)) * 255` (default `geologicActivity = 0.05f`, making high tectonic zones rare). Interpolated bilinearly via `GameMath.BiSerpRgbColor` at `climateMapSubScale = 16`, then warped by `MapLayerPerlinWobble` (`scale=192`, `intensity=28.8`). Client receives `LatitudeData` over network channel `"latitudedata"`.
  - **Patchy Climate (`NoiseClimatePatchy`)**: Random probabilistic biome cells (`20/128` cold, `20/128` hot desert, `10/128` jungle/wet, `5/128` cool wet, remainder temperate) bilinearly blended + wobbled.
  - **Oceans (`MapLayerOceans` -> `MapLayerBlur(5)`)**: Binary `0` (land) vs `255` (ocean) noise cells at `32 * oceanscale` scaled by `landcover` probability, warped with 3-octave wobble, then `BoxBlur(5)`. Areas in `requireLandAt` (world center spawn radius `4 * 32 = 128` blocks shaped organically with `NaturalShape`, plus forced landforms) force `oceanicity = 0`.
  - **Upheaval (`MapLayerPerlinUpheavel` -> `MapLayerBlur(3)`)**: 4-octave `NormalizedSimplexNoise` shifted by `1 - upheavelCommonness` (default `0.3`), scaled `* 15` clamped `[0, 1]`, mapped via `* 600 - 300`, clamped `[0, 255]`, then `BoxBlur(3)`. `ForceLandform` also zeros surrounding upheaval cleanly via cubic falloff `(1 - rsq/radiussq)^3 * 512`.
  - **Geologic Provinces (`MapLayerGeoProvince`)**: 4-octave Perlin wobble (`wscale = 96`, `wobbleIntensity = 96`) indexing weighted province cells (`64` scale).
  - **Landforms (`MapLayerLandforms` & `NoiseLandforms`)**: Uses `NoiseLandforms` with 2-octave wobble (`wobbleIntensity = 24`) sampling `NoiseClimate` locally (`GetLerpedClimateAt`) so each landform cell respects `UseClimateMap`, `MinTemp/MaxTemp`, `MinRain/MaxRain`, plus 2× finer-scale `Mutations` (`Chance` roll at `unscaledPos / 2`).
  - **Map Overrides (`ForceLandform`, `ForceClimate`)**: Story systems pre-register circular forced landforms (wobbled edges) and circular transition-faded climates (`300`-block blend ring).

---

## 5. Pass-by-Pass Deep Dive

### 5.1 Pass 1: `Terrain` (`Requires NO Neighbour Chunks`)

#### Stage 1.0 — `GenTerra` (`ExecuteOrder = 0.0`)
1. **Sea Level & Octaves**: `SeaLevel = (int)(0.4313725490196078 * MapSizeY)` (`110` when `MapSizeY = 256`). `terrainGenOctaves = 9 + (MapSizeY - 256) / 128`, `noiseScale = max(1, MapSizeY / 256)`.
2. **Noise Setup**:
   - `terrainNoise`: `NewNormalizedSimplexFractalNoise.FromDefaultOctaves(terrainGenOctaves, 0.00030618621784789723 / noiseScale, 0.9, seed)` (equates base wavelength ~`3266 * noiseScale` blocks before octave doubling).
   - `distort2dx / distort2dz`: 4-octave `SimplexNoise` (`amps = [55, 40, 30, 10]`, `freqs = [0.2, 0.4, 0.8, 1.5384615...] / noiseScale`).
   - `geoUpheavalNoise`: 6-octave `NormalizedSimplexNoise` (`amps = [55, 40, 30, 15, 7, 4]`, `freqs = [186/1023, 0.4, 48/55, 1.67832..., 2.66666..., 4.8] / noiseScale`).
3. **Parallel Per-Column Solidity (`Parallel.For(0..1024)` across 32×32 column pixels)**:
   - Evaluates bilinear weights from cached `LerpedWeightedIndex2DMap` (box blur radius `3`) to mix `TerrainOctaves`, `TerrainOctaveThresholds`, and vertical `TerrainYThresholds[0..MapSizeY-1]`.
   - Computes coupled fair warp vector `NewDistortionNoise(x/400, z/400)` and shapes it via `ApplyIsotropicDistortionThreshold`:
     - Terrain XZ warp: `vec * 4.0`, deadzone threshold `40.0`, ceiling `763.6753236814714` -> quartic ramp on `(normMag)`.
     - Upheaval warp: `vec * 10.0`, deadzone threshold `10.0`, ceiling `1909.1883092036783`.
   - Computes vertical displacement `distY = oceanicity * (MapSizeY/256 * 0.33333f) + upheavalStrength * min(0, 0.5 - geoUpheavalNoise(...) * 0.9)`. Notice positive `oceanicity` pushes `distortedY = y + distY` *upward* into air thresholds (carving oceans) while negative upheaval pulls mountain profiles up!
   - Water type per column: `saltWaterBlockId` if `oceanicityDisplaced > 1f`, else `waterBlockId`.
   - For `y = 1 .. MapSizeY - 2`, looks up linearly interpolated `threshold` at `y + distY`, adds `ComputeGeoUpheavalTaper` above `0.9 * MapSizeY` (prevents flat plateau clipping at build ceiling), applies legacy border taper if upgrading old chunks, then tests `threshold <= BoundMin` (solid), `>= BoundMax` (air + break column), or `ColumnNoise.NoiseSign(y, -NoiseValueCurveInverse(threshold)) > 0`.
4. **Block Fill**:
   - `y = 0`: bulk fills `mantleBlockId`.
   - `1 .. yBase - 1`: bulk fills `defaultRockId` where all 1,024 columns are guaranteed solid (`layerFullySolid[y]`).
   - `yBase .. yTop`: writes `defaultRockId` for solid bits, or water below `seaLevel`; at `y == seaLevel - 1` freezes freshwater (`waterID != saltWaterBlockId`) into `lakeIceBlockId` if `AdjustedTemp(seaLevel) + distort2dx/20 < WaterFreezingTempOnGen (-15°C)`.
   - Updates `WorldGenTerrainHeightMap`, `RainHeightMap`, and `YMax`.

#### Stage 1.1 — `GenRockStrataNew` (`ExecuteOrder = 0.1`)
- Walks each `(lx, lz)` column from `ylower = 1` up to `yupper = heightMap[lz*32 + lx]` replacing `defaultRockId` according to strata layers (`rockstrata.json`):
  - Computes blended province `rockGroupMaxThickness[0..3]` (`Sedimentary`, `Metamorphic`, `Igneous`, `Volcanic`) scaled by `MapSizeY / 256f`, jittered ±10% via `Clamp((distx + distz)/30, 0.9, 1.1)`.
  - Each stratum queries its pre-generated warped 2D `RockStrata[rockStrataId]` noise map (`distx/z` offset) capped by remaining group budget.
  - **Sedimentary thinning at altitude**: `strataThickness -= max(0, yupper - seaLevel) * 0.5f`. Stratum thickness `< 2f` is skipped.
  - Supports `EnumStratumGenDir.BottomUp` (advancing `ylower++`) or `TopDown` (descending `yupper--`), creating exposed igneous/metamorphic mountain cores under sedimentary lowlands.

#### Stage 1.2 — `GenCaves` (`ExecuteOrder = 0.3`)
- Registers `OnMapChunkGen` (`CaveHeightDistort[1024]`: 3-octave simplex freq `0.05` pers `0.9` with `±0.07` deadzone mapped around `127`) and Pass 1 (`chunkRange = 5`, deterministic across ±5 chunks overlap!).
- Skips chunk if excluded by `CavesHashCode`.
- With probability `TerraGenConfig.CavesPerChunkColumn = 0.37`, starts a random-walk tunnel (`y >= 8`), occasional flat wide caverns (`4%`), vertical crevices (`1%`), extra-branchy deep systems (`y < 55`, `1/50`), or straighter tubes (`1/1000`).
- **`CarveTunnel`**: advances step-by-step updating horizontal/vertical yaw/pitch and swells/pinches `horRadius`, `vertRadius`, spawning up to `branchLevel < 3` child tunnels and (`branchLevel == 0 && horRadius > 3 && y > 60`, `1/60`) near-vertical **`CarveShaft`** plunging downward and exploding into 3–6 bottom tunnels.
- **`SetBlocks`**:
  1. First scans the padded ellipsoid (`horRadius + 1`, `vertRadius + 2` .. `+10` above) for ANY liquid (`LiquidCode != null`). **If any fluid is touched, carving aborts immediately** so caves never punch holes into ocean/lake bottoms.
  2. Computes `geoActivity` at tunnel center: if `y ∈ (-5, 16) && horRadius > 4 && vertRadius > 2 && geoActivity > 128`, stores `HotSpringGenData` into `mapChunk.Moddata["hotspringlocations"]`.
  3. Below `y < 12` (`yLavaStart = geoActivity * 16 / 128`): places `basaltBlockId` (`y == 11` where `basaltNoise > 0.65` or `y > yLavaStart`) and `lavaBlockId` fluid (`y <= yLavaStart`, scheduling deferred light update).

#### Stage 1.3 — `GenDevastationLayer` (`ExecuteOrder = 0.399`, `VSSurvivalMod`)
- Active when `loreContent` is enabled and `"devastationarea"` exists in `GenStoryStructures`:
  - Within `GenerationRadius + 200`, calls `PreventTerrainHeightSmoothing`, sends `DevaLocation` packet on join, displaces surface height using distance-to-center + `devastationdensity` + `worldgen/devastationcracks.png`, places `devastatedsoil-0..10` + `devastationgrowth-normal`, carves cracks (`height < 0`), updates heightmaps.
  - Spawns matching **Dimension 2** (`cy = 2048`) pre-cataclysm green terrain (`+9` offset, oak/soil/tallgrass) around the story tower and hooks `Timeswitch.AttemptGeneration`, plus blocks normal structure spawning via `OnPreventSchematicPlaceAt` unless all footprint corners have devastated soil.

#### Stage 1.4 — `GenBlockLayers` (`ExecuteOrder = 0.4`)
Per column `(x, z)` at surface `posY = RainHeightMap[z*32 + x]`:
1. **Material gate**: Only modifies rock/stone columns (`BlockMaterial == 6 || 8`).
2. **Arid basin fill**: If bedrock `rocky < seaLevel` in dry climates (`rainRel < 0.5`), raises rock up by `min((0.5 - rainRel) * 40, seaLevel - rocky)` and clears water above (preventing unnatural puddles inside deserts).
3. **Soil stack (`LoadBlockLayers`)**:
   - Computes random climate position warp (`RandomlyAdjustPosition`: `distort2dx/z`) and transition jitter `((MurmurHash3 / int.MaxValue) + 1) * blockLayerTransitionSize`.
   - Total target thickness `depth = TerraGenConfig.SoilThickness(...) = 8 - (distToSealevel / 35)` (stochastic rounding; `+10` when `temp < -16°C` for deep ice/permafrost).
   - Evaluates ordered `BlockLayer[]` by `CalcYDistance` + `CalcTrfDistance` (clamped distance sum `<= posRand`), cooling `temperature` downward per block placed, resolving `{rocktype}` templates (`rock-granite` -> `gravel-granite`, `soil-medium-normal`, etc.), and selecting `LakeBedLayer` or `OceanBedLayer` under water.
   - Stops once `foundAir >= 8` below `posY` down to `seaLevel - 1`.
4. **Beaches (`GenBeach`)**: Where `prevY == seaLevel - 1` and `beachRel > 0.5` (and not freshwater/ice), replaces top block with rock-matched sand (`BeachLayer.BlockIdMapping`).
5. **Tall Grass (`PlaceTallGrass`)**: Combines `RndWeight` random + `PerlinWeight * grassDensity`, gated by `forestRel - max(0, rainRel*tempRel - 0.25)` and surface block `Fertility > rnd.NextInt(100)`, picking grass height variant by `grassHeight` noise.

---

### 5.2 Pass 2: `TerrainFeatures` (`3×3` Neighbors Already >= Pass 2)

- **`GenTerraPostProcess` (`0.01`)**: Scans each column above `seaLevel - 1` for solid blocks directly over air (`blockIdBelow == 0`); runs a bounded 41×41×41 local BFS (`currentVisited[68921]`, max `40` nodes). Any connected rock island/overhang fragment `<= 40` blocks not reaching outside the cap is erased (`SetBlock(0)`).
- **`GenHotSprings` (`0.1`)**: Reads `"hotspringlocations"` left by `GenCaves`. Checks disk footprint (`2 * horRadius`) for flatness (`maxSurfaceY - minSurfaceY < 4`), elevation (`>= seaLevel + 1` and `<= 0.88 * MapSizeY`), and absence of existing lakes. Replaces surface columns with concentric `sludgygravel`, central `boilingwater` pool, and 4 temperature-graded bacteria decors (`87Deg` -> `74Deg` -> `65Deg` -> `55Deg`).
- **`GenDungeons` (`0.12`, `VSSurvivalMod`)**: Region pass pre-generates up to 1 dungeon (`12` attempts) away from spawn (`MinSpawnDistance`), existing dungeons (`MinDistanceSq`), story structures (`StoryStructMinDistanceSq`), oceans, and matching `RequiredLandform` weights. `DungeonGenerator` performs breadth-first jigsaw graph assembly (`OpenSet` of `ConnectorMetaData`, collision tests via `Cuboidi`, `RequireUnblocked` clearance lookahead, `EndSchematics` sealing). Pass 2 places tiles matching the active chunk, dynamically solves vertical `StairCase` spiral/shaft tiles up to `WorldGenTerrainHeightMap`, places surface ruin, updates heightmap & grass, registers `GeneratedStructure` (suppressing trees/rivulets) and `LandClaim`.
- **`GenDeposits` (`0.2`, `chunkRange = 3`)**:
  - `OnMapRegionGen` builds top/bottom vertical distortion maps (`depositVerticalDistortScale = 2` override!) and per-deposit `OreMaps` (`NoiseOre`: `1/1024` hypercommon `0x100|0xFF`, `29/1024` rich `0xFF`, `75/1024` medium, `85/1024` trace, plus packed `quality` bits `10..11`).
  - `GeneratePartial` samples `TriesPerChunk * OreMapFactor * ChanceMultiplier * (MapSizeY/256)` attempts per surrounding chunk, optionally filtering by surface climate (`MinTemp/MaxTemp`, `MinRain/MaxRain`, sea-level-normalized `Y`).
  - **Six `DepositGeneratorRegistry` strategies**:
    1. `disc-followsurface`: `YPosRel * terrainHeight - yDistort` (deep stratified veins conforming to terrain).
    2. `disc-anywhere`: `YPosRel * MapSizeY + yDistort`.
    3. `disc-followsealevel`: `YPosRel * SeaLevel + yDistort` (flat elevation-bound beds).
    4. `disc-followsurfacebelow`: `terrainHeight - Depth` (clay, peat, surface bog iron).
    5. `disc-alluvialdeposit`: surface `gravel-{rock}` / `sand-{rock}` sheets (`TerrainHeightMap` top, `TopRockIdMap` parent match).
    6. `childdeposit-pointcloud`: spawned inside parent ore placements (`subDepositsToPlace`) using 3D uniform scatter `RandomTries` within `±radius` (e.g., halite/gem/gold inclusions).
  - Supports `EnumGradeDistribution.RandomPlusDepthBonus`, `SurfaceBlock` surface ore nuggets attenuated over depth (`9 * seaLevel / 110`), and Prospecting Pick calculations (`GetPropickReading` computing theoretical `ppt = (oreMapFactor * rockFactor * absAvgQuantity / qchunkblocks) * 1000`).
- **`GenStructures` (`0.3`) & `GenStructuresPosPass` (`0.5`)**:
  - Pre-pass (`PostPass=false`) and Post-pass (`PostPass=true`) run randomized `shuffledStructures` + `WorldGenVillage[]` attempts per chunk (`MinSpawnDistance`, `MinGroupDistance` cross-region scan, `SatisfiesMinDistance`, `WouldOverlapAt`). If inside a `StoryStructureLocation`, substitutes `worldgen/story/<code>/structures.json` with `StoryLocationMaxAmount` caps.
  - **Placement modes (`WorldGenStructure.Generators`)**:
    - `0: SurfaceRuin` (`MaxYDiff` perimeter sampling at center, 4 corners, and edge midpoints for `Size >= 15` / `>= 30`, liquid-free corners, `TestAboveGroundCheckPositions`, `PlaceRespectingBlockLayers`, climate-scaled `attachingplant-spottymoss` decor pass).
    - `1: Surface` (strict zero-slope corner+center height, liquid-free `Y-1..Y+1`, water-displacing `PlaceRespectingBlockLayers`).
    - `2: Underwater` (stub returning `false`).
    - `3: Underground` (rotates randomly; if `PathwayStarts.Length > 0`, probes cave floor rocks within `dy=0..4` and aligns a 1..3-block open `Pathway` corridor into a cavern before `PlaceReplacingBlocks` rock remap + carving pathway air).
    - `4: InShallowWater` (`maxy - miny == 1` height variance, `1..2` block water depth above corners).
  - Resolves directional `FindClearEntranceRotation`, rock-type remaps (matching center `TopRockIdMap`), `ReplaceWithBlocklayers` adaptation (converting foundation earth/cobble blocks into local soil/lakebed via `GetBlockLayerBlock`), and adds `LandClaim` if `BuildProtected`.
- **`GenPonds` (`0.4`)**:
  - Compute climate-driven `maxTries = ((4*(rain-10)/255f) - max(0, 5 - sealevelTemp)) * 10` surface tries plus `600` underground cave-floor tries (`y > 20`).
  - Runs 2D horizontal BFS (`96×96` window, `[-31, 63]` relative bounds) checking that `belowBlock.GetLiquidBarrierHeightOnSide(UP) >= 1` or water exists underneath and neighbors have `< 0.9` liquid barrier height; aborts entire pond if BFS leaks out of bounds.
  - Fills contained basin with `waterBlockId` (or `lakeIceBlockId` if `temp < -5°C`), updates `RainHeightMap`, replaces underlying solid blocks (`extraPondDepth` 50% or `> 16` blocks) with `LakeBedLayer`, and recursively attempts stacking +1 block higher.

---

### 5.3 Pass 3: `Vegetation` (`3×3` Neighbors Already >= Pass 3)

- **`GenStoryStructures` (`0.2`, `VSSurvivalMod`)**:
  - At `InitWorldGen`, places all `storystructures.json` instances deterministically (`seed + 1095 + i`) relative to `"spawn"` or prior `DependsOnStructure` landmarks (scaled by `storyStructuresDistScaling`), verifies no player-edited chunks exist in radius (else logs warning + triggers `StoryGenFailed`), deletes old unedited regions/chunks if retro-adding, and registers `ForceClimate` / `ForceLandform` with `GenMaps`.
  - During Pass 3, places chunk-intersecting `BlockSchematicPartial` sections, syncs `UpdateHeightmap`, re-runs `GenerateGrass`, registers `GeneratedStructure`, creates multiple `LandClaim` zones (schematic, `ExtraLandClaimX/Z`, `CustomLandClaims`), and exposes `IBlockPatchModifier` hooks to replace/suppress surrounding vegetation inside story bounds.
  - Also implements `GenerateHookStructure` (`WorldgenHook` `"genHookStructure"`): procedurally stacks variable-count `mainElements` sections up to sampled local terrain elevation, then caps with directionally oriented `endElements` (`n/s/e/w` facing lowest terrain side).
- **`GenVegetationAndPatches` (`0.5`)**:
  1. **`genPatches(..., postPass: false)`**: Scatters `BlockPatch` clusters (using `GetPatchProviderAt` for story overrides, checking liquid match, climate/forest/shrub/fertility/Y, exclusion hashes, rock-type substitution up to 5 blocks deep, `BlockPatchMaps` density `MapLayerWobbled`, and `UnderWater` / `UnderSeaWater` depth constraints).
  2. **`genShrubs`**: Rolls `shrubsPerChunk * (shrubChance/255)^2` on fertile blocks, calling `TreeGen` with `skipForestFloor = true`.
  3. **`genTrees`**: Adjusts `treesPerChunk` by `drypenalty` (heat + low rain reduction, up to `-80%`) and `wetboost` (`up to 4×` when `wetrel > 0.75`); draws suitability-weighted tree specs from **`WgenTreeSupplier`**:
     - Distance-squared rejection test across `(fertility, rain, temperature, forest, height)` normalized envelopes, weighted selection (`Weight`), size + `SuitabilitySizeBonus`, climate-scaled vine & moss chances.
     - Calls **`TreeGen.GrowTree`**, recursively extruding trunks (`trunks[]`) and multi-depth branches (`depth <= 30`, gravity droop `gravityDrag * horizDist`, `EvolvingNatFloat` angles/counts, `PlaceResumeState` foliage/world-border handling, hemisphere-oriented trunk moss decors, hanging vines + `vinesEndBlock`).
     - **`ForestFloorSystem`**: `TreeGen` records canopy leaf density into a `[33×33]` thread-static array centered on the tree; after growth, 7-pass diamond/orthogonal distance propagation attenuates values by `18` per step, scales by `forestness`, and converts fertile surface soils within `|dy| < 4` into stepped `forestBlocks` litter + spawns `UnderTrees` understory patches (`chance = 0.003 * forestNess * ...`).
  4. **`genPatches(..., postPass: true)`**: Runs post-tree patches (e.g., mushrooms/forest undergrowth).
- **`GenRivulets` (`0.9`)**:
  - Scans chunk interior (`dx, dz ∈ [1..30]`) for single exposed stone wall cavities (`5` rock neighbors + `1` air neighbor, never above air unless capped above, respecting `SuppressRivulets` and `RivuletsHashCode`). Places `waterBlockId` (`temp >= -15`) or `lavaBlockId` (`y < geoActivityYThreshold`) and schedules runtime block physics update so water cascades naturally after chunk load.
  - Also spawns `quantityWaterRivuletMountainSide` surface-notched springs (`>= seaLevel * 1.1 + 10`) digging `1..4` horizontal blocks out to open air with `rivuletWaterBlockId` or `rivuletRapidWaterBlockId`.
- **`GenLightSurvival` (`0.95`)**:
  - Calls `worldManager.SunFloodChunkColumnForWorldGen`: fills chunks above `YMax / 32` with `server.sunBrightness`, traces vertical sunlight shafts downward (`ChunkIlluminator.Sunlight`, subtracting `LightAbsorption`), floods horizontally inside the column (`SunlightFlood` via `SpreadSunLightInColumn`), then executes `RunScheduledBlockLightUpdates` for lava / glowing structure blocks queued during Passes 1–3 (`ChunkIlluminator.PlaceBlockLight`).

---

### 5.4 Pass 4: `NeighbourSunLightFlood` & Pass 5: `PreDone`

- **`GenSnowLayer` (Pass 4, `0.0`)**:
  - Samples interpolated `ClimateMap` temperature at `RainHeightMap` + local elevation. Below `SnowLayer.MaxTemp`, probabilistically (`(temp - minTemp) <= rand * transSize`) climbs upward past non-empty blocks to find the topmost block with `SideSolid[UP]`, places `SnowLayer.BlockId`, and increments `RainHeightMap[z*32 + x]`.
- **`GenLightSurvival` (Pass 4, `0.95`)**:
  - Calls `SunFloodChunkColumnNeighboursForWorldGen`: synchronizes horizontal sunlight across the 4 chunk column faces (`ChunkIlluminator.SunLightFloodNeighbourChunks`), pushing border spills into both current and neighbor chunks using `chunkY = max(ownYMax, 4 neighbor YMaxs) / 32`.
- **`GenCreatures` (Pass 5, `0.1`)**:
  - Iterates all `EntityProperties` having `Server.SpawnConditions.Worldgen`, scales non-hostile `TriesPerChunk` by `neutralCreatureSpawnMultiplier`, rolls `HerdSize` & `Companions`, gates by `AnimalSpawnMaps` density (`>= 128`), `MinLightLevel..MaxLightLevel`, temperature/rain/forest/shrub/Y bounds, `CanCreatureSpawnOn`, and 3D `Cuboidd` collision checks (`IsColliding`), tagging spawned entities with `"origin": "worldgen"` and a shared `herdId`.

---

## 6. Key Architectural Takeaways

1. **Continuous Climate Channels Eliminate "Biome-Named" Blocks**:
   Rather than tagging world blocks or ground cover as `"meadow_grass"` or `"acacia_grass"`, `decompiled/` computes continuous `[0..255]` **Temperature**, **Rainfall**, and **Geologic Activity** maps (`GenMaps`), adjusts them cleanly by elevation (`Climate.cs`), derives soil **Fertility** analytically, and lets rock strata, soil layers (`GenBlockLayers`), flora patches, and trees query numeric suitability envelopes and `{rocktype}` template substitution.
2. **Smooth Terrain Variety via Weighted Profile Interpolation**:
   `GenTerra` achieves smooth transitions between oceans, plains, mesas, cliffs, and peaks without hard biome seams by box-blurring coarse `LandformMap` cells and bilinearly interpolating **octave amplitudes**, **octave thresholds**, and **vertical density curves** (`TerrainYThresholds`) across neighboring landforms via `LerpedWeightedIndex2DMap`.
3. **Regional Lithology Budgeting (`GeologicProvince` + `RockStrata`)**:
   Geological realism comes from capping total cumulative thickness per `EnumRockGroup` (`Sedimentary`, `Metamorphic`, `Igneous`, `Volcanic`) per blended province, warping per-stratum thicknesses with 2D Perlin layers, thinning sedimentary cover at high elevation, and propagating `TopRockIdMap` into surface gravel, sand, soil, boulders, and ruins.
4. **Strict Multi-Pass Neighbor Lockstep Prevents Torn Features & Lighting Glitches**:
   Cross-chunk trees, structures, ponds, rivers, and horizontal sunlight flooding require `ChunkColumnLoadRequest` pass barriers (`ensurePrettyNeighbourhood`) ensuring all 8 neighboring columns have completed `Pass P` before a column begins `Pass P` (`P >= 2`), paired with Pass 3 internal lighting + Pass 4 border sunlight flood.
