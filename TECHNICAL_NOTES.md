# Technical Notes, Parity Rules, and References — SyRust

This document consolidates the reverse-engineering specifications for Minecraft Java 1.8.8 / 1.8.9, strict implementation rules, and reference architectural patterns.

---

## 1. Implementation and Parity Rules (`AGENTS.md`)

1. **Code and License Isolation:** Copying source code from external repositories (such as Coral or GPL/LGPL projects) is strictly prohibited. All implementations must be written from scratch in original Rust using exclusively the technologies approved in `ARCHITECTURE.md`.
2. **Exact 1.8.9 Parity:** Before implementing any subsystem, study the corresponding classes from the official 1.8.9 server (`SHA-1: b58b2ceb36e01bcd8dbf49c8fb66c55a9f0676cd`) and 1.8.8 server (`SHA-1: 5fafba3f58c40dc51b5c3ca72a98f62dfdae1db7`). Do not invent approximate formulas or constants.
3. **Development Discipline:**
   * One atomic task per iteration using Test-Driven Development (TDD).
   * Forbidden to use `.unwrap()` or `.expect()` in critical network or tick-loop paths.
   * **Zero heap allocations** inside the 20 TPS (50 ms) simulation loop after warm-up.
   * Keep all auxiliary comparison binaries, JARs, and non-Rust scripts confined to `FONTS EXTRAS/`.

---

## 2. Source Map for Vanilla 1.8.9 World Generation

### Reference Repositories
* **`Cubitect/cubiomes` (`MC_1_8`):** Pure C reference for the 2D `GenLayer` pipeline (`layers.c`), noise generators (`noise.c`), and structure placement (`finders.c`).
* **`KaptainWutax` (`mc_math_java`, `mc_biome_java`, `mc_terrain_java`, `mc_seed_java`):** Clean reference for 48-bit LCG `java.util.Random`, permutation tables, and 3D Overworld terrain density.
* **`MCPHackers/RetroMCP-Java` (1.8.9):** Ground-truth source for exact constants and RNG call ordering during chunk decoration (`populate`).

### Exact RetroMCP 1.8.9 Classes (Overworld)
* **Math & Noise (`net.minecraft.util` / `net.minecraft.world.gen`):** `MathHelper` (`SIN_TABLE` of 65,536 floats), `NoiseGeneratorPerlin`, `NoiseGeneratorOctaves`, `NoiseGeneratorSimplex`.
* **`GenLayer` Pipeline (`net.minecraft.world.gen.layer`):** `Island(1L)` -> `FuzzyZoom(2000L)` -> `AddIsland(1L)` -> `Zoom(2001L)` -> `AddIsland(2L, 50L, 70L)` -> `RemoveTooMuchOcean(2L)` -> `AddSnow(2L)` -> `AddIsland(3L)` -> `Edge` -> `Zoom(2002L, 2003L)` -> `AddIsland(4L)` -> `AddMushroomIsland(5L)` -> `DeepOcean(4L)` -> Biome branch (`Biome`, `Zoom`, `BiomeEdge`) and River branch (`RiverInit`, `Zoom x6`, `River`, `Smooth`) -> `Hills` -> `RareBiome` -> `Zoom` -> `AddIsland` -> `Zoom` -> `Shore` -> `Zoom x2` -> `Smooth` -> `RiverMix` -> `VoronoiZoom(10L)`.
* **3D Terrain & Population:**
  * `ChunkProviderGenerate`: `setBlocksInChunk` ($5 \times 33 \times 5$ density grid, sea level $Y=63$), `replaceBlocksForBiome` (biome surface blocks and bedrock $Y=0..4$), and `populate` (water lakes, lava lakes, dungeons, biome decorator, and passive animal spawning).
  * `MapGenCaves` and `MapGenRavine`.

---

## 3. Source Map for Vanilla 1.8.9 Mechanics

### Tick Execution Order (`MinecraftServer.tick` -> `WorldServer.tick`)
1. `updateWeather` (day/night cycle and rain/thunder transitions in `0.01F` increments per tick).
2. `tickUpdates` (scheduled redstone and fluid updates with priorities `-3` through `0`).
3. `updateBlocks` (`randomTickSpeed = 3` random samples per $16^3$ sub-chunk, water freezing, snow accumulation, and $1/100,000$ lightning strikes).
4. `sendQueuedBlockEvents` (piston extensions/retractions and note blocks).
5. `updateEntities` (entities and tile entities).
6. `tickPlayers` (player networking and chunk tracking).

### Key Classes by Subsystem
* **Physics & Collisions (`net.minecraft.entity`):**
  * `Entity` / `AxisAlignedBB`: swept AABB collision resolution in **Y -> X -> Z** order, liquid buoyancy, cobweb drag, ice slipperiness, and fall damage.
  * `EntityItem`: item gravity `motionY -= 0.04` (`0.03999999910593033D`), vertical drag `* 0.98F`, stack merging every 2 ticks while moving or 40 ticks while stationary (`0.5` block X/Z radius), and push-out-of-blocks logic.
  * `EntityLivingBase` / `EntityPlayer`: living gravity `motionY -= 0.08D`, drag `* 0.98F`, 1.8 PvP knockback (sprint-reset / W-tap), and 10-tick damage immunity (`hurt_resistant_time = 20` half-ticks).
* **Redstone (`net.minecraft.block`):**
  * `BlockRedstoneWire`: deterministic neighbor update order (North, South, East, West, Up, Down).
  * `BlockPistonBase` / `BlockPistonStructureHelper`: 12-block push limit, slime block chaining, immovable blocks, and Quasi-Connectivity (`pos.up()` power check).
  * `BlockRedstoneTorch`: torch burnout after >8 toggles off within 60 ticks (recovers after 160 ticks).
* **Structures (`net.minecraft.world.gen.structure`):**
  * `MapGenVillage`, `MapGenStronghold` (exactly 3 strongholds in a 640–1,152 block ring), `MapGenMineshaft`, `MapGenScatteredFeature` (desert temple, jungle temple, witch hut; no igloos), `StructureOceanMonument`, and `MapGenNetherBridge`. NBT persistence in `data/*.dat`.
* **Commands (`net.minecraft.command`):**
  * `ServerCommandManager` (43 shared + 15 dedicated = 58 canonical commands), `PlayerSelector` (`@p`, `@a`, `@r`, `@e`), and `JsonToNBT`.

---

## 4. High-Performance Architectural References (Hyperion & Horizon)

* **`hyperion-mc/hyperion` Design Patterns:**
  * Data-Oriented Design using contiguous flat arenas aligned to L1/L2 cache lines.
  * Spatial cell partitioning for parallel collision/combat processing via `rayon` and zero-copy packet broadcasting via `Arc<Bytes>`.
  * Adaptive per-client visible entity capping under high player density.
* **`horizon-rust/horizon` Design Patterns:**
  * Lock-free 2-wave generation pipeline (Wave 1: parallel batched `primer()` with $4 \times 4$ neighbor halo; Wave 2: parallel `populate` via 4-color disjoint checkerboard partitioning `(cx & 1, cz & 1)`).
  * Decoupling active `simulation_distance` (8–12 chunks) from read-only cached `horizon_view_distance` (up to 64 chunks).