# ROADMAP — SyRust

**SyRust** is a high-performance server engine and distributed network ecosystem for Minecraft Java 1.8.8 / 1.8.9 (Protocol 47) written from scratch in Rust.

* **Architecture & References:** See [ARCHITECTURE.md](ARCHITECTURE.md) and [TECHNICAL_NOTES.md](TECHNICAL_NOTES.md).
* **Verification History & Benchmarks:** See [CHANGELOG_AND_BENCHMARKS.md](CHANGELOG_AND_BENCHMARKS.md).
* **Synchronization:** Whenever a task is closed or modified, update [checklist.md](checklist.md) in the same commit.

---

## Next Active Block

The post-T3.3 structural follow-up defines the root Cargo workspace, isolates shared dimension generation and separates room input, streaming and population persistence. Verification evidence is recorded in [the changelog](CHANGELOG_AND_BENCHMARKS.md).

> **T4.1 — Anvil and Enchantment Table Windows and Transaction Validation**
> Implement Anvil and Enchantment Table windows and transaction validation (`src/sim/windows.rs` / `src/sim/crafting.rs`).
>
> *Phase 2 Technical Debt Note:* T2.4b-1b passed the 1.2 ms/column cold gate in ten isolated release processes. T2.4f passed the eight-client dense arena test.

---

## Status Summary by Area

| Area | Status | Key Notes |
| :--- | :---: | :--- |
| **1. Runtime & Transport** | Partial | `io_uring`, 50 ms batching, compression, per-CPU dispatch (`T3.1–T3.2`), and the 4-stage `Ingress -> Core -> Game -> Egress` 7-tier elastic room pipeline (`T3.3`) complete. Residual tick allocations must be eliminated. |
| **2. Protocol 47** | Partial | Inbound/outbound packets and sanitization covered. Full Vanilla parity validation in advanced gameplay remains. |
| **3. World & Generation** | Partial | Overworld, Nether, End, and structures (`T2.4a–e`) integrated. The radius-64 horizon passed dense TCP and room allocation tests. T2.4b-1b cold generation passed at a median of `0.996 ms/col` on the reference i3. |
| **4. Gameplay** | Partial | Core combat, partial inventory, basic redstone, and item drops ready. Mobs (`T4.3`), full redstone (`T4.2`), exact physics (`T4.7`), and weather (`T4.8`) remain. |
| **5. Scripting** | Partial | Luau sandbox and 500 ms hot-reload complete. World R/W Host API (`T5.4`) and AOT plugin loader (`T5.5`) remain. |
| **6. Distributed & Edge** | Partial | Persistence, SQLx, NATS/Redis, and HMAC forwarding ready. BVH Edge Proxy (`T6.4`), gRPC orchestration (`T6.1`), and eBPF/XDP tooling (`T6.3`) remain. |

---

## Phases and Tasks by Dependency

### Phase 0 — Hygiene & Foundation
- [x] **T0.1** Active Git repository with exclusions (`target/`, `data/`, `*.log`).
- [x] **T0.2** Local SQLite startup via encoded URL path in `Profiles::open`.

### Phase 1 — Memory Core & ECS
- [x] **T1.1** Generational non-player entity arena (`src/sim/entities.rs`) with zero allocations after warm-up.
- [x] **T1.2** Zero-copy entity broadcast (`Packet(Arc<Shared>)`) respecting the visibility grid.
- [x] **T1.3** Block-break item drops and AABB proximity pickup.
- [x] **T1.4** Experience orbs (spawn, magnetic pull, and pickup) backed by the entity arena.

### Phase 2 — Protocol 47: Chunks & Vanilla 1.8.9 Generation
- [x] **T2.1** Fast expansion of internal `Section` palettes to Protocol 47 (`u16` LE).
- [x] **T2.2** Contiguous column grouping via `MapChunkBulk` (`0x26`).
- [x] **T2.3** Entity culling (frustum + voxel ray-marching) and distance-adaptive throttling.
- [x] **T2.4a** Overworld DEFAULT biomes (`GenLayer`) and terrain relief with 1.8.9 parity.
- [x] **T2.4b** Overworld carving (caves/ravines), population, and structures (strongholds, mineshafts, temples, monuments, villages).
  - [x] **T2.4b-1b** Regional parallel primers and ordered population passed the original 144-column SHA-256 and the strict `< 1.2 ms/col` gate in 10/10 isolated release processes (median `0.996`, maximum `1.129 ms/col`). Overlapping writes retain reference order. The four-color regression witnesses a block difference at `(-24, 1, -5)`.
- [x] **T2.4c** Asynchronous delivery, seed/algorithm persistence, and dynamic terrain cache.
- [x] **T2.4d** Nether dimension (`ChunkProviderHell`, fortresses, caves, and population).
- [x] **T2.4e** End dimension (`ChunkProviderEnd`, central island, obsidian spikes, crystals, and arrival platform).
- [x] **T2.4f** Read-only horizon up to 64 chunks. With simulation radius 8, eight TCP clients sustained 1,201 ticks in 60.05 seconds without a 50 ms overrun. Peak sampled server RSS was 55.99 MB. The warmed room allocation test passed.

### Phase 3 — Thread-per-Core Runtime & Elastic Room
- [x] **T3.1** Per-core I/O affinity and bounded SPSC channels per connection (`src/net/lanes.rs`).
- [x] **T3.2** Connection dispatch across CPU-pinned threads and `BytesMut` buffer pooling.
- [x] **T3.3** Deterministic 4-stage pipeline (`Ingress -> Core -> Game -> Egress`) and Progressive 7-Tier Elastic Room execution (1 to 10,000+ players) with 10% hysteresis.

### Phase 4 — Gameplay & Vanilla 1.8.9 Simulation
- [ ] **T4.1** Anvil and Enchantment Table windows and validation (`src/sim/windows.rs` / `src/sim/crafting.rs`).
- [ ] **T4.2** Component-driven Redstone (quasi-connectivity, comparators, repeaters, pistons, hoppers, dispensers, TNT, and torch burnout).
- [ ] **T4.3** Mobs on `T1.1`: state machines, grid $A^*$ pathfinding, light/biome spawning, and distance despawning.
- [ ] **T4.4** Remaining inventory interactions (number-key hotbar swaps in containers and double-click stack collection).
- [ ] **T4.5** Dimension cycle and villages (trading, iron golems, 8:1 Nether portals, and Ender Dragon boss fight / exit portal).
- [ ] **T4.6** Strict world tick ordering (`MinecraftServer` / `WorldServer.tick`) and scheduled tick queue.
- [ ] **T4.7** Exact AABB physics and collisions (falling, liquids, cobwebs, ice slipperiness, item merging, and 1.8 PvP knockback).
- [ ] **T4.8** Weather cycle, lightning, snow/ice accumulation, and `randomTicks` (`randomTickSpeed`).

### Phase 5 — Commands, Permissions & Extensibility
- [ ] **T5.1** Integrate `0-4` permission levels and granular permission nodes into `src/infra/profiles.rs`.
- [ ] **T5.2** Implement all 58 canonical 1.8.9 dedicated server commands, `PlayerSelector` (`@a/@p/@r/@e`), and `JsonToNBT` parser.
- [ ] **T5.3** Complete `/world import` and distinguish `load` vs. `clone` semantics.
- [ ] **T5.4** Extend Luau Host API with world read/write operations (`setblock`, `getblock`, `tp`) under server authority.
- [ ] **T5.5** *(Optional / Ecosystem)* JVM-free AOT loader for Bukkit/Spigot 1.8.8 plugins (`OW2 ASM -> TeaVM -> Wasmtime .cwasm`).

### Phase 6 — Distributed Infrastructure, Edge Proxy & Scale
- [ ] **T6.1** gRPC/HTTP control plane for Agones / Nomad orchestration (`< 50 ms` spin-up/down).
- [ ] **T6.2** Write-behind ScyllaDB driver (`sqlx`) for massive player profiles while preserving lease/claim semantics.
- [ ] **T6.3** Deployment tooling and line-rate tests for the eBPF/XDP anti-DDoS filter (`linux/coral_xdp.c`).
- [ ] **T6.4** Horizontal Rust Edge Proxy with zero-copy IPC (`rkyv`), limbo routing (`< 0.2 MB/player`), and BVH spatial multicasting with progressive entity capping.
