# Reproducible Zero-Idle Benchmarks

Aether Engine enforces deterministic **Zero-Idle** and latency budgets directly in Rust (`aetherctl bench`) and pairs them with a root-free `/proc` sampling harness ([bench-idle.sh](../scripts/bench-idle.sh)) so anyone can reproduce exact numbers on their own hardware and compositor.

> **Methodology Notice:** Aether Engine rows are always tagged `measured_local` from real host counters without requiring `sudo`. Comparison rows for GNOME Shell, KDE Plasma, and Waybar are explicitly tagged `reference_baseline` for order-of-magnitude context only—never as fabricated live measurements.

## Enforced Budgets (`measured_local`)

| Budget | Target | Verification Source |
| :--- | :--- | :--- |
| Static QML Idle Wakeups | `0.0 wakeups/s` | `aetherctl bench --offline --shell-dir shell` |
| `FrameAnimation` Count | `0` | Static scan across `shell/**/*.qml` |
| Unconditional Running Timers | `0` | Static scan across `shell/**/*.qml` |
| Cold 4K Wallpaper Decode + OKLCH | `<= 80.0 ms` | SIMD resize + OKLCH quantization microbenchmark |
| Hot BLAKE3 Cache Hit | `< 15.0 ms` | On-disk BLAKE3 lookup microbenchmark |
| Lockscreen Failover | `< 500.0 ms` | Simulated hung-greeter supervisor failover |

## Reproduction Steps

### 1. Build Optimized Release Binaries

```bash
cargo build --release --workspace
```

*(Optional: verify the feature-gated `wasmi` sandbox without altering default lightweight binaries)*

```bash
cargo clippy -p aether-core -p aetherd --all-targets --features wasm-plugins -- -D warnings
cargo nextest run -p aether-core -p aetherd --features wasm-plugins --no-fail-fast
```

### 2. Run the Offline Budget & Comparison Audit (CI / Headless Safe)

```bash
./target/release/aetherctl bench --offline --compare --report markdown --shell-dir shell --check-budgets
```

Exit code `0` guarantees all hard budgets passed; any budget regression exits non-zero.

### 3. Run the Full 30-Second Root-Free Idle Harness

Leave the desktop idle (no mouse movement or video playback) while the harness captures host provenance (git SHA, kernel `uname -r`, CPU model, RAM MiB, compositor, active edition, Qt6/Quickshell versions) and samples `/proc/<pid>/status` (`VmRSS`, `voluntary_ctxt_switches`, `nonvoluntary_ctxt_switches`) and `/proc/<pid>/smaps_rollup` (`Pss`) for `aetherd` and `quickshell`:

```bash
./scripts/bench-idle.sh --window 30 --out ./bench-out
```

Generated artifacts:
- `./bench-out/bench-idle-report.json` — machine-readable provenance, offline budget report, `--compare` baselines, and `/proc` idle deltas (`schema_version: 2`).
- `./bench-out/bench-idle-report.md` — Markdown summary table with the exact reproduction command stamped at the bottom.

### 4. CI Fast Path & Dry Run

```bash
./scripts/bench-idle.sh --dry-run
./scripts/bench-idle.sh --offline-only --out /tmp/aether-bench-smoke
```

### 5. Optional Same-Hardware Comparison Slots

To measure another running bar or shell (e.g., Waybar, AGS, GNOME Shell, or KDE Plasma) alongside Aether on the **same machine**, pass either `--compare-cmd <name>` or `--compare-pid <pid>`:

```bash
./scripts/bench-idle.sh --window 30 --compare-cmd waybar --out ./bench-out
```

Both Aether and the local comparison target are measured identically via `/proc/<pid>/status` and tagged `measured_local`.

## Optional Opt-In Subsystem Overhead

- **Loopback REST/WebSocket API ([aether-ipc-sdk.md](aether-ipc-sdk.md)):** Disabled by default (`enabled: false`). When disabled, `aetherd` binds **zero** TCP sockets and spawns **zero** background tasks (`0.0 wakeups/s`).
- **WASM Plugin Sandbox ([wasm-plugins.md](wasm-plugins.md)):** Disabled by default in Cargo features (`wasmi` is not compiled into default binaries). Enabling `--features wasm-plugins` adds strictly on-demand, fuel-metered (`<= 10,000,000` fuel), memory-capped (`<= 32 MiB`), timeout-bounded (`<= 500 ms`) execution.
