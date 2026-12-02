# SyRust · Instructions for Codex

SyRust is an independent Rust project. Use exclusively the Minecraft sources provided by the user in the reference texts. The external Coral repository is excluded as a source of code, design, and documentation. Implement in Rust and verify behavior against the specified official servers.

Read `ARCHITECTURE.md`, `ROADMAP.md`, and `TECHNICAL_NOTES.md` at the start of every session. The first contains the original architectural mandate. The second tracks verified progress. The third contains the three reference texts covering external sources and architectural patterns. Select a single roadmap item per iteration.

1. Identify the actual subsystem entry point, the files to be modified, and the test that will prove its functionality. For transport, start with batching and then shared broadcasting.
2. Consult `Cargo.lock`, `rust-analyzer` signatures, and the source code of the resolved crate version. Specify the crate version in Context7. Corroborate answers with Cargo. Consult `bevy_ecs` and `wasmtime` only if the active block requires those dependencies.
3. Create a `feat/<subsystem>` branch from a verified base. Reproduce the failure with a test, implement the fix, and re-run the test. For Protocol 47, compare output bytes against independent reference vectors.
4. Never use `.unwrap()` or `.expect()` in critical network or tick paths. Propagate errors using `Result` or `thiserror` and handle client disconnections cleanly.
5. Maintain zero heap allocations inside the main 20 TPS loop. Pre-allocate and reuse `Vec`, `BytesMut`, and bounded queues before entering the loop. Measure allocations after warm-up.
6. Before closing any task, mandatorily run `cargo check --workspace` and `cargo clippy --workspace -- -D warnings`. Require zero errors and zero warnings. Run `cargo nextest run --workspace --locked` and TCP integration tests if networking changes.
7. For performance validation, use Criterion and `cargo flamegraph` with symbols and representative workloads. Record CPU, OS, build profile, parameters, and latency distributions. Measure cold load, cached load, and RAM instantiation separately.
8. Once all checks pass, review the diff and create a local commit scoped strictly to the block. Update `ROADMAP.md` (and `checklist.md` / `CHANGELOG_AND_BENCHMARKS.md`) with modified files, evidence, remaining work, and the next active block. Use these documents as handoff context when starting a clean session. Publishing changes or opening a user chat requires explicit user instruction.
9. Upon completing a block, move all Java files, JVM derivatives, or external tools/languages not part of the production Rust stack into `FONTS EXTRAS/`. Always preserve decompiled `.java` reference sources, `.bin`/`.txt` parity vectors, and `.py` verification scripts inside `FONTS EXTRAS/` so the AI can study 1.8.9 parity; only exclude/clean compiled build caches (`__pycache__/`, `*.pyc`, `*.class`), extracted client JARs (`*.jar`), logs (`*.log`), and duplicate temporary copies via `.gitignore`.
10. Upon completing a block, push the committed changes to GitHub.
11. The primary project language is English: when addressed in Spanish, reply in Spanish, but keep all documentation, commits, and verification logs in `ROADMAP.md`, `ARCHITECTURE.md`, `TECHNICAL_NOTES.md`, and `CHANGELOG_AND_BENCHMARKS.md` strictly in English.
12. Before implementing any block from `ROADMAP.md`, read `TECHNICAL_NOTES.md` and leverage the sources and patterns specified in Reference Texts 1, 2, and 3 whenever applicable.
13. When you finish a block, upload to `CHANGELOG_AND_BENCHMARKS.md` the changes you made, everything new you added, the test results, commits, and the entire process.
14. **Strict Domain-Driven Directory & Workspace Structure:**
    - **Server Engine (`src/`):** Place every new or refactored Rust server module inside its corresponding domain directory under `src/` rather than leaving loose files in the `src/` root:
      - `src/net/` for Protocol 47 wire framing, transport, inbound/outbound packets, and SPSC queues.
      - `src/world/` for chunks, paletted arenas, persistence/Anvil, and separate dimension modules (`src/world/overworld/`, `src/world/nether/`, `src/world/end/`). Never mix Nether or End logic inside `overworld/`.
      - `src/sim/` for the 50 ms tick loop, rooms, combat, physics, entities, drops, visibility, inventories, crafting, and redstone.
      - `src/commands/` for command parsing, execution, selectors, and permission nodes.
      - `src/scripting/` for Luau sandboxing and host APIs (including future AOT Wasm loaders).
      - `src/infra/` for configuration, HMAC identity forwarding, NATS/Redis mesh, SQLx/ScyllaDB profiles, and telemetry metrics.
    - **Standalone Binaries & Separate Crates (`crates/`):** If a roadmap block introduces a standalone executable or external service (such as the horizontal Edge Proxy in `T6.4` or a future standalone client), isolate it as an independent Cargo Workspace member under `crates/<crate-name>/` (e.g., `crates/syrust-proxy/`, `crates/syrust-core/` for shared wire types) instead of mixing standalone binaries into `src/`.
    - **Kernel / C Tooling (`linux/`):** Keep eBPF/XDP programs and attachment scripts strictly inside `linux/`.
15. **No Monolithic Files & Single Responsibility:** Keep files focused and modular (target under ~500 lines / ~15 KB per file). If a file grows beyond this threshold or mixes unrelated responsibilities (e.g., tick scheduling mixed with combat math or window handling), split it into cohesive submodules within its domain folder before closing the block.
16. **Clean Module Exports & Repository Root Hygiene:** Expose clean, minimal `pub` interfaces in each domain's `mod.rs` and avoid circular dependencies across domains. Keep integration tests strictly in `tests/`, Criterion benchmarks in `benches/`, kernel eBPF/XDP code in `linux/`, and never leave temporary scripts, binaries, or duplicate reference files in the repository root.

## Organizing changes and writing Rust

17. **Choose the owner before adding code.** Trace the call from its entry point to the module that owns the state or algorithm. Reuse its types and helpers. For example, put generation primitives shared by multiple dimensions in `src/world/generation/` and keep fortress placement in `src/world/nether/`.
18. **Keep dependencies one-way.** When transport needs a simulation service, follow the existing `SessionHost` pattern. Define the operations the caller needs at its boundary and implement them in the domain that owns the state. Keep helpers private and widen visibility only as far as their callers require.
19. **Make control flow easy to review.** Give functions and variables names that describe their role. Include units where they affect correctness, such as `timeout_ms` or `view_distance_chunks`. Use early returns for invalid input and exhaustive `match` expressions for state transitions. Extract a helper when it names a distinct operation or removes duplicated logic.
20. **Document constraints where they matter.** Explain ordering requirements, coordinate conversions and behavior needed for Vanilla parity next to the relevant code. For each unsafe operation, document the invariant that makes it sound. Use rustfmt on the Rust code you change and keep unrelated formatting out of the diff.
21. **Preserve contracts across moves and splits.** Check callers, fixture paths and existing save formats. Verify packet changes against Protocol 47 vectors and persistence changes by reopening saved data. When changing a multi-step operation, check the state left behind after an error and what happens on retry.
