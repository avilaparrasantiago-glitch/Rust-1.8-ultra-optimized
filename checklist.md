# SyRust Checklist

## Phase 0 — Repository and Startup

- [x] T0.1 · Version-control the project and reference artifacts in `FONTS EXTRAS/`, excluding local build artifacts.
- [x] T0.2 · Start up using a local SQLite database, including paths with spaces and special characters.

## Phase 1 — Entities

- [x] T1.1 · Store non-player entities in a generational arena that reuses memory and preserves valid identifiers.
- [x] T1.2 · Share spawn, movement, and destroy packets across players who can see the entity.
- [x] T1.3 · Drop items on block break and collect them via AABB proximity pickup.
- [x] T1.4 · Spawn experience orbs on kill and credit experience points upon pickup.

## Phase 2 — Protocol 47 and Worlds

- [x] T2.1 · Serialize columns from internal palettes and verify output bytes and latency with and without cache.
- [x] T2.2 · Send contiguous columns in a single `MapChunkBulk` (`0x26`) packet.
- [x] T2.3 · Filter entities by frustum and voxel occlusion, adjusting update cadence based on distance.
- [x] T2.4a · Reproduce biomes, terrain relief, surface blocks, and spawn point for the Overworld DEFAULT generator.
- [x] T2.4b · Overworld carving, structure pieces, and per-biome population (villages, passive animals, ice, and snow verified on 2026-11-27).
- [x] T2.4b-1b · Regional primers, ordered decoration, height/light and reference digests verified. The unchanged release gate passed 10/10 isolated runs. Cold median was `0.996 ms/col` and maximum was `1.129 ms/col` on the i3-1005G1.
- [x] T2.4c · Deliver terrain during exploration, persist worlds and edits across restarts, and benchmark exploration cost.
- [x] T2.4d · Generate Nether terrain, caves, fortresses, and decorations, preserving chests and spawners on reopen.
- [x] T2.4e · Generate the End island, obsidian pillars, crystals, arrival platform, and initial Ender Dragon spawn.
- [x] T2.4f · Radius-64 TCP delivery, cancellation and dense 8/64 streaming verified. Eight clients sustained 20 TPS for one minute. The separate warmed room test measured zero allocations and a maximum tick of 2.286 ms.

## Phase 3 — Per-Core Execution and Progressive Elastic Room

- [x] T3.1 · Pin I/O thread to a CPU core with bounded bidirectional SPSC queues per connection.
- [x] T3.2 · Dispatch incoming connections across CPU-pinned threads and pool `BytesMut` buffers.
- [x] T3.3 · Structure the 50 ms tick into four deterministic phases (`Ingress -> Core -> Game -> Egress`) and implement the 7-tier progressive ladder with 10% hysteresis (`1–150 -> 500 -> 1,000 -> 3,000 -> 5,000 -> 8,000 -> 10,000+` players per room).

## Phase 4 — Gameplay Mechanics

- [x] T4.1 · Implement Anvil and Enchantment Table windows and transaction validation.
- [x] T4.2 · Verify every Redstone component, signal strength, and update ordering in Vanilla circuits. See the [T4.2 verification record](CHANGELOG_AND_BENCHMARKS.md) for the circuits and server versions exercised.
- [ ] T4.3 · Implement mob AI state machines, grid $A^*$ pathfinding, light/biome spawning, and distance despawning.
- [ ] T4.4 · Complete hotbar number-key swaps in containers and double-click stack collection in inventories and containers.
- [ ] T4.5 · Complete villagers, trading, iron golems, 8:1 Nether portal travel, and the Ender Dragon lifecycle through the exit portal.
- [ ] T4.6 · Reproduce world tick execution ordering and persist pending scheduled ticks across save and reload.
- [ ] T4.7 · Validate collisions, movement, environmental damage, item merging, and pickup against per-tick reference traces.
- [ ] T4.8 · Reproduce weather cycles, sleep, lightning strikes, snow/ice accumulation, and vegetation random ticks.

## Phase 5 — Commands, Permissions, and Scripting

- [ ] T5.1 · Integrate permission levels `0–4` and granular permission nodes with persistent player profiles.
- [ ] T5.2 · Verify all 58 canonical dedicated commands, aliases, selectors, permissions, help catalog, messages, and side effects against the official server.
- [ ] T5.3 · Implement `/world import` and differentiate world loading semantics from world cloning.
- [ ] T5.4 · Expose world block read/write operations and teleportation to Luau under the same authority rules as commands.
- [ ] T5.5 · Implement JVM-free AOT loader for Bukkit/Spigot 1.8.8 plugins (`OW2 ASM -> TeaVM -> Wasmtime .cwasm`).

## Phase 6 — Distribution, BVH Proxy, and Operations

- [ ] T6.1 · Control instance spin-up and teardown via gRPC with Agones/Nomad in under 50 ms.
- [ ] T6.2 · Persist player profiles asynchronously to ScyllaDB using write-behind caching while preserving lease/claim exclusivity.
- [ ] T6.3 · Document and test loading and attaching the eBPF/XDP anti-DDoS filter on the network interface.
- [ ] T6.4 · Complete the horizontal Rust Edge Proxy with zero-copy `rkyv` IPC, signed forwarding, limbo routing (`< 0.2 MB/player`), and BVH spatial multicasting with progressive per-client visible entity capping (`unlimited -> 150 -> 120 -> 100 -> 85 -> 70 -> 60`).

## Cross-Cutting Roadmap Criteria

- [x] Use `io_uring` on Linux and execute the simulation loop at 50 ms intervals.
- [x] Batch up to 192 packets per tick window, compress per frame, and adapt the compression threshold dynamically.
- [x] Process inbound packets `0x00–0x19`, validate payload sizes and coordinates, and emit all secondary packets listed in the architecture.
- [x] Save `CORAL47` templates with paletted containers and `zstd`, overlay sparse edits, and manage cross-world transfers and column queues.
- [x] Sandbox Luau scripts with memory and execution budgets and support hot-reloading.
- [x] Save worlds periodically under an exclusive file lock, persist the world seed, and claim profiles with asynchronous disk spooling.
- [x] Enforce signed forwarding on public listeners, reject replay nonces, and connect NATS chat and Redis heartbeats.
- [ ] Verify zero heap allocations across the full simulation tick after warm-up and measure `p99`, ticks exceeding 50 ms, and resource usage under load.
- [ ] Quantify bandwidth savings from packet batching and entity visibility culling under load.
- [ ] Complete Anvil persistence. Instantiation of an arena from an 81-column template already in RAM measured 112.75 ns in release. Cold generation/population passed the T2.4b-1b gate and the 64-chunk horizon passed T2.4f verification.
- [ ] Complete full Protocol 47 compatibility and gameplay parity with 1.8.8 and 1.8.9 clients, including Eye of Ender throws.
- [ ] Validate Nether population and loot tables against independent official server fixtures.
- [ ] Document version, artifact SHA-1, seed, coordinates, and population order for every reference world, including negative seeds and rare structures.
- [ ] Compare block IDs, lighting, biomes, heightmaps, and NBT per Anvil section before and after population across varying load orders, cache states, and worker counts.
- [ ] Complete parity for PvP combat, environmental damage pipelines, dispensers, and potion brewing.
- [ ] Resolve target selectors across both players and non-player entities without heap allocations.
- [ ] Expose the active entity counter alongside server telemetry metrics.
- [ ] Verify progressive tier transitions across all 7 tiers (with 10% hysteresis) from 150 up to 10,000 concurrent players at a constant 20.00 TPS using `rayon` spatial partitioning and proxy-side BVH multicasting.

## Infrastructure: Domain-Driven Source Layout (2026-11-29)

> Completed per AGENTS.md rules 14-16. No roadmap task number assigned (structural refactor).

- [x] Moved 79 source files into 6 domain modules: `src/net/`, `src/world/`, `src/sim/`, `src/commands/`, `src/scripting/`, `src/infra/`
- [x] Split `src/engine.rs` into `src/sim/room.rs`, `src/sim/world_manager.rs`, `src/sim/combat.rs`
- [x] Extracted ChunkProviderHell and ChunkProviderEnd from `overworld/dimensions.rs` into `world/nether/` and `world/end/`
- [x] Cleaned `FONTS EXTRAS/` of compiled artifacts; updated `.gitignore`
- [x] Define the server workspace and isolate generator primitives shared across dimensions.
- [x] Separate room actions, chunk streaming, player experience, population decoration, neighborhood access, journal persistence and Anvil entity serialization.
- [x] Cover source and fixture tracking under `FONTS EXTRAS/target/` in the repository regression test.
- [x] `cargo check --workspace --locked`: 0 errors
- [x] `cargo clippy --workspace -- -D warnings`: 0 errors, 0 warnings
- [x] `cargo test --workspace --locked`: 105 passed, 4 ignored, 0 failed
- [x] `protocol47.py`: 17 TCP integration tests passed
