# Verification History, Evidence, and Benchmarks — SyRust

This document archives performance measurements, SHA-256 parity hashes, and test suite results recorded upon closing each development block.

---

## Repository Hygiene & Baseline Environment
* **Repository:** Active Git repository; `.gitignore` excludes `target/`, `data/`, and `*.log`. `Cargo.lock` includes `Criterion` for `--locked` workspace checks.
* **Mandatory Closure Gates (`AGENTS.md`):** `cargo check --workspace --locked`, `cargo clippy --workspace -- -D warnings`, and `cargo nextest run --workspace --locked`.

---

## Chronological Log by Block

### Phase 1 & Phase 2 Foundation (T1.1 – T2.4c)
* **T1.1 (Entity Arena):** `tests/entities.rs` verified generational slot reuse and **0 heap allocations** across 1,024 insert/tick/remove cycles after warm-up.
* **T1.3 / T1.4 (Item Drops & XP Orbs):** Verified with TCP clients; 10-tick pickup delay and 7 XP transferred per victim level (capped at 100).
* **T2.1 (Column Serialization):** Criterion (Windows GNU, Intel i3-1005G1, Rust 1.100.0):
  * First serialization: reduced from `31.87 us` to `13.33 us`.
  * Cached read: `24.33 ns` (0 allocations across 1,024 reads).
  * Loading and decompressing an 81-column template: `530.35 us`; RAM instantiation: `153.06 ns`.
* **T2.3 (Entity Culling):** Conservative $160^\circ \times 130^\circ$ frustum with up to 5 voxel occlusion rays beyond 16 blocks; adaptive update cadence of 1 tick (<16b), 2 ticks (16–48b), and 4 ticks (>48b).
* **T2.4a (Overworld Biomes & Relief):**
  * Official vector for seed `12345` (`cz` and `cx` in `[-50, 50]`, 2,611,456 bytes): SHA-256 `79c0c7d67dbd3613d5b0996cc9a5a3a77b09b312dd878c2575b7d69c4437ed39`, matching both 1.8.8/1.8.9 JARs and `cubiomes`.
  * Criterion (9 new chunks in RAM, 2 Rayon threads): `520.96 us`.
* **T2.4c (Exploration Load):** 2 TCP clients, 14 teleports each, 252 columns generated in `30.875 s` (`19.98 TPS`, `p99 <= 10 ms`, 0 ticks >50 ms, `695.52 us/col` on the fast generator, max RSS `23.05 MB`, `2.94 MiB` increment per player).

### Dimension & Structure Parity (Nov 21 – Nov 28, 2026)
* **T2.4d — Nether (2026-11-22):**
  * Seed `12345`: `nether_decorations_and_fluid_ticks_reopen` validated 10 Anvil columns across two quadrants (mushrooms, fire, quartz, glowstone, lava ticks).
  * Fortress chests verified at `(-67, 60, -489)` and `(516, 53, 274)`; Blaze spawner verified at `(365, 58, -898)`.
  * 64 fortress columns starting at `(17, -57)` matched both official JARs block-for-block (43 Nextest tests passed).
* **T2.4e — End (Nov 2026):**
  * Central island (`-8..=7` chunks, seed `12345`, 16,777,216 blocks): SHA-256 `38c6ef0c9cc838cbd5180fc4d8adac189baa4b854b33eb07105e7ae27536001b`, matching both official JARs.
  * 17 End crystals, obsidian spikes, arrival platform, and Ender Dragon entity (type 63) verified in Anvil and over TCP.
* **T2.4b-1 — Overworld Base Population (2026-11-23):**
  * Chunk `(-2, -3)` (seed `12345`, 4 columns, 262,144 block states): bit-exact parity with 1.8.9 JAR across both load orders, including chest loot, spawners, and enchanted books.
* **T2.4b-2 — Strongholds & Mineshafts (Nov 24–26, 2026):**
  * Seed `12345`: stronghold `(-44, 59)` and mineshaft `(-31, -32)` matched 1.8.9 server NBT (`SHA-1 b58b2ceb36e01bcd8dbf49c8fb66c55a9f0676cd`) tag-for-tag.
  * 128 seeds verified for library chests and minecart loot; `data/Stronghold.dat` and `data/Mineshaft.dat` persisted without duplication on reopen (77 Nextest tests passed).
* **T2.4b-3 — Temples, Witch Huts & Ocean Monuments (2026-11-27):**
  * Desert pyramid at `(-191, -493)` (seed `12345`), witch hut, and ocean monument verified against official vectors (`Temple.dat`, `Monument.dat`, witch, and 3 Elder Guardians) (81 Nextest tests passed).
* **T2.4b-4 — Villages, Passive Mobs & Surface Weather (2026-11-27):**
  * Villages (`Village.dat`), blacksmith loot, villager professions, initial passive animal groups, and snow/ice passes verified for seeds `12345` and `-9581`.
  * Network load test (`exploration_load.py`, 2 clients, 3 worlds, 252 columns): `20.00 TPS`, `p99 <= 1 ms`, 0 tick overruns, max RSS `147 MiB`, cold generation mean `12.70 ms/col` (88 Nextest tests passed, 13 TCP).
* **T2.4b-1b & T2.4f — Population Optimization & Far Horizon (Nov 24–28, 2026):**
  * Lit column delivery (`lit_view.py`, seed `4862413858852300341`): radius 4 (81 cols) dropped from `2,004.2 ms` to `145.9 ms`; radius 6 (169 cols) dropped from `4,204.2 ms` to `290.9 ms`.
  * Cold generation of 144 columns (`cold_population_timing`, i3-1005G1 release without LTO): dropped from `35.530 ms/col` to a median of `1.812 ms/col` (without structures) and `3.058 ms/col` (with full scheduler). Remaining target: `< 1.2 ms/col`.
  * Far-horizon TCP test (`T2.4f`, `horizon_view_distance: 64`): delivered columns at 63 and 64 chunks, excluded 65, and unloaded properly on teleport (`15.38 MB` RSS, 0 ticks >50 ms).

### Phase 3 — Thread-per-Core Runtime (Nov 28 – Nov 29, 2026)
* **T3.1 — Core Affinity & SPSC Queues (2026-11-28):**
  * Criterion (10,000 batches of 48 actions): `2.48 us` per batch (`2.40–2.57 us`) and **0 heap allocations** after warm-up (96 Nextest tests, 15 TCP).
* **T3.2 — Connection Dispatch (2026-11-29):**
  * Load test with 12 clients (300 stats requests each): `17.10 s` (341 ticks), `p99 <= 5 ms`, 0 ticks >50 ms.
  * Criterion TCP connect + status + ping latency: `1.009 ms` (no regression vs. `0.997 ms` baseline).
  * Instrumented run recorded `42,858` allocations on the world thread across 384 ticks (scheduled for cleanup) (97 Nextest tests, 17 TCP).
* **T3.3 — Deterministic 4-Stage Pipeline & 7-Tier Elastic Room (2026-11-29):**
  * Structured `Room::run` (`src/sim/tick.rs`) into `Ingress -> Core -> Game -> Egress`, pinned room workers to non-I/O CPU cores (`src/sim/scheduler.rs`), and implemented the 7-tier progressive ladder (`Tier` 0–6 with 10% hysteresis, BVH spatial indexing, distance-adaptive cadence, and bounded per-cell FIFO action budgets in `src/sim/elastic.rs`).
  * Added unit and load tests (`src/sim/elastic_tests.rs`, `src/sim/room_load_tests.rs`), TCP load harness (`FONTS EXTRAS/tests/elastic_room.py`), and Java packet reference (`FONTS EXTRAS/tools/RoomPacketReference.java`).
  * Verification (`stable-x86_64-pc-windows-gnu`): `cargo check --workspace --locked` and `cargo clippy --workspace -- -D warnings` passed with 0 errors/warnings; `cargo test --workspace --locked` passed all 105 active tests (92 unit, 2 biomes, 3 entities, 1 repository, 7 terrain_parity; 4 ignored).
  * Release load test (`ten_thousand_players_through_room_pipeline` with `--release --ignored`): 10,000 local sessions across 120 ticks recorded `p50 5.9042 ms`, `p95 8.814 ms`, `p99 10.6269 ms`, and `0` tick overruns (`> 50 ms`).

### Domain-Driven Directory Reorganization (2026-11-29)

**Branch:** `refactor/domain-organization`  
**Motivation:** AGENTS.md rules 14-16 mandate domain directories under `src/`.

**Changes made:**

- 79 files moved via `git mv` into 6 domain directories: `src/net/`, `src/world/`, `src/sim/`, `src/commands/`, `src/scripting/`, `src/infra/`
- `src/engine.rs` (1,559 lines) split into `src/sim/room.rs`, `src/sim/world_manager.rs`, `src/sim/combat.rs`
- `src/overworld/dimensions.rs` refactored into `src/world/nether/mod.rs` (ChunkProviderHell) + `src/world/end/mod.rs` (ChunkProviderEnd) + `src/world/mod.rs` (DimensionTerrain enum)
- `FONTS EXTRAS/` cleaned of compiled `.class`/`.jar`/`.pyc`/`__pycache__` artifacts; `.gitignore` updated

**Verification (stable-x86_64-pc-windows-gnu, Windows, Intel i3-1005G1):**

- `cargo check --workspace --locked`: 0 errors
- `cargo clippy --workspace -- -D warnings`: 0 errors, 0 warnings
- `cargo test --workspace --locked`: 92 unit + 2 biomes + 3 entities + 1 repository + 7 terrain_parity = **105 passed, 4 ignored, 0 failed**
- `protocol47.py` TCP integration: **17 tests in 42.493 s -- OK**

### Post-T3.3 domain boundaries (2026-12-02)

The follow-up on `refactor/domain-organization` starts at `3f00876b`, after the original domain migration was merged into main. The root Cargo workspace contains the server package.

| Previous location | New responsibility and location |
| --- | --- |
| `sim/room.rs`, `commands/mod.rs` | Room input and movement in `sim/room/actions.rs`, chunk streaming in `sim/room/streaming.rs`, and player experience in `sim/experience.rs`. |
| `net/mod.rs`, `infra/mesh.rs` | The listener and mesh retain orchestration. The manager supplies admission, chat and telemetry through the transport and mesh interfaces. Connection-specific integration lives in `sim/session_host.rs`. |
| `world/overworld/mod.rs`, `carvers.rs`, `noise.rs`, `column.rs`, `temple.rs`, `world/nether/mod.rs` | Shared random, carving, noise, column packing, shape decoding and density interpolation live in `world/generation/`. The Nether fortress start predicate lives in `world/nether/fortress.rs`. Existing public entry points remain available. |
| `world/anvil/mod.rs` | End crystal NBT encoding lives in `world/anvil/entities.rs`. Simulation entity restoration lives in `sim/entities/saved.rs`. |
| `world/overworld/populated.rs` | Journal I/O, neighbor access, population decoration, structure tests and batch tests live in separate files under `world/overworld/populated/`. |
| `world/overworld/monument/rooms.rs` | Exterior placement and double-room placement have dedicated modules alongside the remaining room shapes. |
| Nether fortress, Overworld mineshaft and biome decoration modules | Existing parity tests moved into each module's adjacent `tests.rs`. |

**Tracked content size.** Summing file sizes with `git ls-tree -r -l` gives 77,876,545 bytes for the repository at T3.3 (`011f029f`) and 60,389,253 bytes at the restored main baseline (`3f00876b`). The earlier cleanup accounts for the 17,487,292-byte net reduction. Within `FONTS EXTRAS/`, tracked contents fell from 76,772,705 to 59,273,709 bytes. All 48 Java sources, 14 binary vectors and seven text vectors have matching paths and Git blob IDs across both revisions. The five historical LAN proxy copies are absent and the shared helper is `data/lan/lan.py`. The follow-up changes Git's ignore rules and regression test so new reference files under the historical `target/` tree are visible.

**Verification on Windows GNU (Rust 1.100.1, nextest 0.9.152).** Cargo check with the locked workspace and Clippy with warnings denied both passed. Nextest ran 105 tests in 72.429 seconds, all passed and four were skipped. These include the allocation checks for entity ticks after warm-up and cached column packets. The TCP suite passed all 17 tests against the freshly built debug server in 59.358 seconds. The GNU runtime required the MinGW bin directory before the Rust toolchain bin directory on PATH. The longest Rust source module contains 593 lines. Full-room allocation profiling and the dense-load validation listed in the roadmap remain open.

## 2026-12-03 · T2.4b-1b · Cold Overworld population

Population now updates a new ray maximum without rescanning the column. Speculative owners copy a neighbor on its first mutable access and publish their changes in reference order. Invalidated work retries against the authoritative columns. The population path skips enclosed spheres within a single ore vein and memoizes immutable structure-site viability by seed and coordinates. Existing structure records, journal formats and reference digests remain the compatibility boundary.

The four-color regression runs the requested bucket order and the sequential order on seed `4862413858852300341`. The resulting block states differ at `(-24, 1, -5)`. The production scheduler preserves the sequential iron ore. The 144-column SHA-256 remains `9b71c95a263204c4af5bb815a8aa847856d6460bcd37ba8a4f06b01ba7db23af`.

Windows build 26100, Intel Core i3-1005G1, Rust 1.100.1, release without LTO and with 16 codegen units. Each process generated 324 primers and populated 225 owners for 144 requested columns with structures enabled. Cold results in ms/column were 2.058, 2.090, 2.182, 2.012 and 2.053. The median was 2.058. The explicit cold acceptance test verifies the digest before checking the 1.2 ms limit and failed on latency in all five runs.

Five fresh processes using the repository's default ThinLTO release profile measured 1.732, 1.768, 1.855, 1.799 and 1.881 ms/column. The median was 1.799 ms/column on this CPU. Each process passed the digest assertion and missed the latency target.

Criterion measured 262.83 ms per cold batch (95% interval 261.41–264.36 ms) and 9.91 ms per cached batch (9.87–9.95 ms). Generator construction and destruction are outside the cold Criterion sample. Cached batches still pack the output columns. The cold CPU samples placed octave noise, ore placement and primer construction among the largest costs. T2.4b-1b stays open.

## 2026-12-03 · T2.4f · Radius-64 horizon streaming

The room advances a precomputed route by at most 256 probes per player per tick and queues up to 32 positions at a time. Movement and turns refresh the route. Distant sends charge the larger prepared Protocol 47 frame against the 256 KiB budget. Independent column generation and encoding run on Rayon, and the worker returns results in request order. Keepalive and time packets fit inside the room's preallocated outbound lanes.

Arena storage now reads and writes up to 16,641 columns (129 × 129) in the existing format. The previous 16,384-column limit rejected a dense radius-64 template before streaming could start. The persistence regression saves and reopens the full template and compares packet bodies at both corners and the center.

On the same Windows i3-1005G1 system and 16-codegen-unit release profile as the population measurements, eight Protocol 47 clients loaded the 17 × 17 simulation square before sampling. The dense arena contained all 16,641 columns. During 60.054 seconds the server recorded 1,201 ticks (19.999 TPS), zero overruns and a peak sampled working set of 55,988,224 bytes. Each client received 3,641–3,644 additional distinct distant columns. The separate sparse TCP case checks the actual view boundary and teleport behavior.

The release room fixture used simulation/view distances 8/64, eight sessions and 40 warm-up ticks. Across 160 measured room ticks it counted zero heap allocations on the room thread and 3,200 distant deliveries. Tick time was 0.083 ms at p50, 0.541 ms at p95, 1.125 ms at p99 and 2.286 ms maximum. Worker allocations are outside this measurement.

Locked workspace check and Clippy with warnings denied passed. Nextest passed all 108 active tests in 30.143 seconds, with six opt-in tests skipped in this run. The separate Protocol 47 TCP suite passed all 17 tests in 23.953 seconds. The opt-in cold latency gate is recorded under T2.4b-1b above.

The population changes are in local commit `195e7de9`. The outstanding generation criterion is the cold median below 1.2 ms/column with the reference digest intact.

## 2026-12-04 · T2.4b-1b · Cold populated Overworld columns

The acceptance workload starts with an empty population cache, requests the original 12 × 12 square and times the call that returns the 144 packed columns. The call builds 324 primers and decorates 225 owners with structures enabled. Seed, timer boundaries, 1.2 ms threshold, reference vectors and expected SHA-256 are unchanged from the previous measurement.

1. The primer region shares biome samples, density rays and cave and ravine trajectories between neighboring chunks. Each destination replays the original tunnel cutoffs, liquid checks and fork order. Noise tiles fall back to individual chunk coordinates at Java's 24-bit rebase boundaries.
2. Terrain interpolation samples all octaves at every corner that can affect a surface crossing. Bounds on the remaining octave amplitudes allow uniform stone, water and air slabs to be filled directly. Surface generation preserves rejected Java random draws, including the rare bedrock rejection case.
3. Ore geometry runs independently when its incoming random state can be checked at application time. Overlapping canopies in roofed forests use the live stream. All writes still test the current block and commit in reference order. The four-color regression continues to reproduce the different block at `(-24, 1, -5)` if all writes are reordered.
4. Generated section indices are packed eight at a time for widths up to eight bits. Wider palettes use the general encoder. A regression reconstructs every one of the 4,096 slots at each palette width from zero through twelve.

Verification used the existing Intel Core i3-1005G1 (two cores, four logical processors), Windows build 26100 and Rust 1.100.1 for x86_64-pc-windows-gnu. The repository release profile uses ThinLTO and one codegen unit. The locked workspace check and Clippy with warnings denied passed. Nextest passed all 113 active tests in 36.553 seconds. Six opt-in measurements were excluded from that run. New comparisons cover regional and single-column generation, the world border, the noise rebase boundary, clipped versus full-height density, ore placement and exact RNG continuation.

The ten isolated fresh-process runs measured 0.988, 0.999, 1.078, 0.978, 1.127, 0.977, 1.092, 0.992, 0.964 and 1.129 ms/column. All ten passed both assertions. The median fell from 1.799 to 0.996 ms/column and the maximum was 1.129. The reference digest was `9b71c95a263204c4af5bb815a8aa847856d6460bcd37ba8a4f06b01ba7db23af`.

A separate ten-process series overlapped the debug build and TCP verification on the same two-core CPU. Six runs exceeded the threshold (range 1.126–2.874 ms/column) and all ten retained the digest. The Protocol 47 suite subsequently finished with 17/17 passes in 29.439 seconds against the freshly built debug server.

Criterion measured **135.37 ms per cold batch** (95% interval 134.13–138.28 ms) and **10.034 ms per cached batch** (9.907–10.175 ms). The cold point estimate corresponds to 0.940 ms/column. A request for just one column generates its own halo. The first response took 18.339 ms, followed by 64 adjacent requests with p50 3.564 ms, p95 6.158 ms and p99 6.904 ms. These are separate workloads.

The release room measurement covered eight sessions and 160 measured ticks after warm-up. It recorded 3,328 distant deliveries, zero room-thread allocations, zero 50 ms overruns and a maximum tick of 2.407 ms. A separate sampled CPU flamegraph of the cold batch attributed the largest engine sample counts to surface/primer completion, ore placement, octave sampling and tunnel replay. Profiling added enough overhead for that run to take 1.236 ms/column. It passed the digest and missed the strict timing assertion.

The separate release Criterion benchmark instantiated a room world from an 81-column template already resident in RAM in 112.75 ns (95% interval 111.23–113.68 ns). Template creation and file loading occur outside this measurement.

## 2026-12-05 · T4.1 · Anvil and enchantment table transactions

The first regression reproduced the loss of the display name between a creative slot update and the outgoing Set Slot packet. Item stacks now retain their wire NBT across storage, cursor movement, pickups and profile serialization. Legacy profiles still load with empty tags and receive an enchantment seed on first use.

Using block 145 or 116 opens a player-owned window with a rotating protocol ID. The anvil computes a preview from damage, materials, existing enchantments, the requested name and prior work. Taking a valid preview charges levels and consumes its inputs. The enchanting table checks the bookshelf gaps, sends all three seeded costs and clues, and checks XP and lapis before applying a selection. The simulation validates client slot predictions and resynchronizes rejected transactions. Reach, block replacement and closure invalidate workstation access.

The reference tools under `FONTS EXTRAS/tools/` ran against the SHA-1-verified official 1.8.8 and 1.8.9 dedicated servers. Each version produced identical registry values, 60 anvil outcomes and 216 enchanting offers. The Rust tests read the saved fixtures under `FONTS EXTRAS/vectors/T4.1/`. The workstation TCP test checks an NBT mismatch, the rejection acknowledgement, renaming, stale window IDs, lapis and level consumption. All 17 existing TCP tests also passed. Workspace compilation and Clippy with warnings denied passed with locked dependencies. Hotbar swaps and double-click collection remain in T4.4. The next block is T4.2.
The final locked Nextest run passed all 118 active tests across seven binaries in 54.163 seconds. Six opt-in tests were skipped.

## 2026-12-06 · T4.2 · Component-driven redstone

The room now propagates directional weak and strong power and settles dust changes between scheduled component ticks. Scheduled events use their due tick, priority and insertion order. The circuit handles repeater delays and locking, comparator mode and inventory input, torch burnout, piston movements, sensors, doors, rails, hoppers, dispensers, droppers and primed TNT. Player block edits, container transactions and generated columns feed the same circuit. The world writer saves device inventories, comparator output, moving blocks and pending circuit updates in `redstone.json` alongside region data.

**Reference runs.** Java 8 ran the reference tools against the official dedicated servers with SHA-1 `5fafba3f58c40dc51b5c3ca72a98f62dfdae1db7` (1.8.8) and `b58b2ceb36e01bcd8dbf49c8fb66c55a9f0676cd` (1.8.9). Both produced identical files under `FONTS EXTRAS/vectors/T4.2/`.

| File | Rows | Coverage |
| --- | ---: | --- |
| `components.txt` | 1,119 | Block properties, blast resistance, directional outputs, repeater delays and 512 comparator input combinations |
| `devices.txt` | 852 | Piston power positions and push plans, dust topology, scheduled order, daylight levels, burnout, hopper transfers and dispenser and dropper pulses |
| `pulses.txt` | 318 | Repeater and lamp state for each tick of 15 pulses |
| `lines.txt` | 36 | Six consecutive block states on each tick of a dust, repeater and lamp circuit using Vanilla neighbor callbacks |
| `items.txt` | 337 | Names, numeric IDs and stack limits from the registered items |

To regenerate, compile `TerrainReference`, `RedstoneReference`, `RedstoneTrace`, `LineTrace` and `DeviceTrace` together with the chosen server JAR on the Java 8 classpath. Run `RedstoneReference components.txt items.txt`, `RedstoneTrace pulses.txt`, `LineTrace lines.txt` and `DeviceTrace devices.txt`, with the compiled classes and the same JAR on the runtime classpath. Repeat for the other version and compare the files.

**Rust and TCP coverage.** The regressions include the 12/13-block piston boundary, slime attachments, sticky retraction during a short pulse, the eighth torch shutdown and 160-tick retry, TNT expiry, bedrock survival, and restoring an inventory and a scheduled pulse from a snapshot. The allocation counter covers 272 warmed ticks of a changing lever, dust, repeater and lamp line. The TCP scenario uses a player to switch a lamp, fill a powered hopper, remove its power and read the transferred item from a chest.

The fixtures establish parity for the states and circuits listed above. Global world tick order, general entity collision physics and changing weather remain under T4.6, T4.7 and T4.8.

**Final verification.** The locked workspace check and Clippy with warnings denied passed on Windows GNU. Nextest passed all 132 active tests across seven binaries in 34.316 seconds, with six opt-in tests skipped. All 19 TCP tests passed against the freshly built debug server in 33.337 seconds. The warmed circuit test recorded zero allocations. The next block is T4.3.
