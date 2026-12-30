# Reproducible Zero-Idle Benchmarks

Aether Engine enforces deterministic **Zero-Idle** and latency budgets directly in Rust (`aetherctl bench`) and pairs them with a rootless `/proc` sampling harness (`scripts/bench-idle.sh`) so anyone can reproduce exact numbers on their own hardware and compositor.

> **Methodology Notice:** This repository intentionally omits unverified or fabricated competitor comparison tables. Every figure is measured live on your machine from `aetherctl bench` and Linux `/proc` counters without requiring `sudo`.

## Enforced Budgets

| Budget | Target | Verification Source |
| :--- | :--- | :--- |
| Static QML Idle Wakeups | `0.0 wakeups/s` | `aetherctl bench --offline --shell-dir shell` |
| `FrameAnimation` Count | `0` | Static AST/source scan across `shell/**/*.qml` |
| Unconditional Running Timers | `0` | Static scan across `shell/**/*.qml` |
| Cold 4K Wallpaper Decode + OKLCH | `<= 80.0 ms` | SIMD resize + OKLCH quantization microbenchmark |
| Hot BLAKE3 Cache Hit | `<= 15.0 ms` | On-disk BLAKE3 lookup microbenchmark |
| Lockscreen Failover | `<= 500.0 ms` | Simulated hung-greeter supervisor failover |

## Reproduction Steps

### 1. Build Optimized Release Binaries

```bash
cargo build --release --workspace
```

*(Optional: verify the feature-gated `wasmi` plugin sandbox without altering the default lightweight build)*

```bash
cargo clippy --workspace --all-targets --features wasm-plugins -- -D warnings
cargo nextest run --workspace --features wasm-plugins --no-fail-fast
```

### 2. Run the Offline Budget Audit (CI / Headless Safe)

```bash
./target/release/aetherctl bench --offline --report json --shell-dir shell --check-budgets
```

Exit code `0` guarantees all budgets passed; any budget regression exits non-zero.

### 3. Run the Full 30-Second Rootless Idle Harness

Leave the desktop idle (no mouse movement or video playback) while the harness samples `/proc/<pid>/status` (`VmRSS`, `voluntary_ctxt_switches`, `nonvoluntary_ctxt_switches`) and `/proc/<pid>/smaps_rollup` (`Pss`) for `aetherd` and `quickshell`:

```bash
./scripts/bench-idle.sh --window 30 --out-dir ./bench-results
```

Generated artifacts:
- `./bench-results/benchmark-report.json` — machine-readable hardware metadata, offline budget report, and `/proc` idle deltas.
- `./bench-results/benchmark-report.md` — ready-to-share Markdown summary table.

### 4. Quick Smoke Run (2-Second Window)

```bash
./scripts/bench-idle.sh --window 2 --out-dir /tmp/aether-bench-smoke
```

## Optional Opt-In Loopback API & WASM Sandbox Overhead

- **Loopback REST/WebSocket API (`local_api`):** Disabled by default (`enabled: false`). When disabled, `aetherd` binds **zero** TCP sockets and spawns **zero** background tasks (`0.0 wakeups/s`).
- **WASM Plugin Sandbox (`wasm-plugins`):** Disabled by default in Cargo features (`wasmi` is not compiled into default binaries). Enabling `--features wasm-plugins` adds fuel-metered (`<= 10,000,000` fuel), memory-capped (`<= 32 MiB`), timeout-bounded (`<= 500 ms`) `wasmi` execution with zero host filesystem or network imports.
