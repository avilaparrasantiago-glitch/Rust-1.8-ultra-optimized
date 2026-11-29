# SyRust

**SyRust** is an independent, high-performance Minecraft Java 1.8.8 / 1.8.9 (Protocol 47) server engine and distributed network architecture written from scratch in Rust.

Designed for deterministic **20.0 TPS** (50 ms tick budget) execution, **zero-allocation hot paths**, and **bit-exact 1.8.9 Vanilla parity**, SyRust unifies isolated minigame micro-rooms and high-density persistent worlds under a single adaptive, data-oriented engine.

---

## Core Architectural Pillars

- **Bit-Exact Vanilla 1.8.8 / 1.8.9 Parity:** Independent Rust implementation of the 2D `GenLayer` biome pipeline, 3D terrain density interpolation, caves/ravines, Nether and End dimensions, and deterministic structure placement (strongholds, mineshafts, temples, witch huts, ocean monuments, villages, and Nether fortresses) verified against official server fixtures.
- **Zero-Allocation 20 TPS Simulation Loop:** Built around contiguous generational arenas, pre-allocated ring buffers, `BytesMut` pooling, and lock-free bounded SPSC channels (`crossbeam`) to prevent heap allocations and lock contention on critical tick and network paths.
- **Thread-per-Core & Linux `io_uring` Transport:** Explicit CPU core pinning (`core_affinity`), tick-window packet coalescing (up to 192 packets per flush), dynamic compression thresholds, zero-copy shared packet broadcasting (`Arc<Bytes>`), and native `libdeflate` compression offloaded to `rayon` worker pools.
- **Adaptive 7-Tier Elastic Room Execution:** A single `Room` model that scales dynamically across CPU cores, spatial partition cell sizes, visible entity caps, and network update cadences depending on live player density—ranging from 100% Vanilla micro-rooms to large-scale event worlds.
- **Sandboxed Luau Scripting:** Embedded `mlua` sandbox with strict memory and execution budgets and hot-reloading support for custom minigame rules, kits, and event handlers without recompiling the server binary.
- **Distributed Infrastructure Ready:** Native support for signed `Coral47/1` HMAC forwarding, Anvil `.mca` region persistence via `memmap2`, read-only `zstd`-compressed paletted arena templates, `sqlx` profile leasing with disk spooling, NATS/Redis state mesh, and kernel-level eBPF/XDP SYN flood filtering.

---

## Implementation Status

Current development progress tracked against [ROADMAP.md](ROADMAP.md) and [checklist.md](checklist.md):

| Subsystem | Status | Current Implementation Scope |
| :--- | :---: | :--- |
| **Memory Core & ECS (`T1.1–T1.4`)** | Complete | Generational non-player entity arena, zero-copy entity packet broadcasting, block-break item drops, and experience orbs. |
| **Protocol 47 & Visibility (`T2.1–T2.3`)** | Complete | Fast paletted column serialization (`0x21`), contiguous `MapChunkBulk` (`0x26`), frustum + voxel occlusion culling, and distance-adaptive update rates. |
| **World Generation (`T2.4a–e`)** | Complete | Overworld `GenLayer` biomes, 3D relief, carvers, structures, Nether (`ChunkProviderHell`), End (`ChunkProviderEnd`), and async chunk delivery. |
| **Population & Far Horizon (`T2.4b-1b`, `T2.4f`)** | In Progress | Lock-free 2-wave `rayon` population pipeline optimization and decoupled far-horizon streaming (up to 64 chunks). |
| **Per-Core Dispatch (`T3.1–T3.2`)** | Complete | Core-pinned I/O threads, bounded SPSC queues per connection, and `BytesMut` buffer pooling. |
| **Elastic Room Pipeline (`T3.3`)** | Next Up | 4-stage deterministic tick pipeline (`Ingress -> Core -> Game -> Egress`) and 7-tier progressive room scaling with 10% hysteresis. |
| **Gameplay & Vanilla Mechanics (`T4.1–T4.8`)** | Planned | Anvil/Enchanting windows, component-driven Redstone, mob AI/pathfinding, exact AABB physics, weather, and dimension portals. |
| **Commands & Scripting (`T5.1–T5.5`)** | Planned | Granular permission levels (`0–4`), all 58 canonical 1.8.9 dedicated commands, `@a/@p/@r/@e` selectors, Luau world R/W API, and AOT plugin support. |
| **Distributed Edge & Control Plane (`T6.1–T6.4`)** | Planned | gRPC orchestrator control plane, ScyllaDB write-behind profiles, eBPF/XDP deployment tooling, and Rust Edge Proxy with BVH spatial multicasting. |

---

## Repository Structure

```text
.
├── src/                  # Core Rust server engine (net, world, sim, commands, scripting, infra)
├── tests/                # Rust integration and Vanilla 1.8.9 parity test suites
├── benches/              # Criterion microbenchmarks
├── linux/                # eBPF/XDP packet filtering programs (coral_xdp.c)
├── FONTS EXTRAS/         # Decompiled 1.8.9 reference sources, parity vectors, and TCP test scripts
├── ARCHITECTURE.md       # Full system architecture and non-negotiable engineering targets
├── ROADMAP.md            # Active development roadmap and task dependencies
├── checklist.md          # Synchronized task completion checklist
├── TECHNICAL_NOTES.md    # 1.8.9 reverse-engineering class maps and parity specifications
└── AGENTS.md             # Repository engineering rules and workflow standards
```

---

## Building and Running

### Prerequisites
- **Rust toolchain** (edition 2021+)
- **Linux** (recommended for native `io_uring` and eBPF/XDP support; builds and runs on Windows/macOS for local development)
- [`cargo-nextest`](https://nexte.st/) (for workspace test execution)

### Build & Run
```bash
# Check workspace compilation
cargo check --workspace --locked

# Run the server binary
cargo run --release --bin syrust
```

### Verification & Quality Gates
All changes must pass strict linting, unit/integration tests, and TCP protocol verification before merging:

```bash
# Zero-warning Clippy lint check
cargo clippy --workspace -- -D warnings

# Run Rust unit and parity test suites
cargo nextest run --workspace --locked

# Run Protocol 47 TCP integration tests
python "FONTS EXTRAS/tests/protocol47.py"
```

---

## Documentation & Contribution Rules

This repository follows strict engineering conventions defined in [AGENTS.md](AGENTS.md):
1. **No External Copyleft Code:** All engine code is written from scratch in original Rust. Reference materials and official 1.8.9 fixtures remain isolated in `FONTS EXTRAS/`.
2. **Domain-Driven Organization:** Keep modules modular and separated by domain (`net`, `world`, `sim`, `commands`, `scripting`, `infra`), avoiding monolithic files.
3. **Hot-Path Discipline:** Never use `.unwrap()` or `.expect()` in network or tick paths, and ensure zero heap allocations inside the 20 TPS simulation loop after warm-up.
4. **English Documentation:** All code, commits, architectural docs, and benchmark logs must be written in English.