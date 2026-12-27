# Reproducible & Comparative Benchmarks (`#49`, `#85`)

Aether Engine ships a deterministic, Zero-Idle benchmark runner inside `aetherctl bench` with explicit provenance separation between locally measured host metrics and static desktop reference baselines.

## Commands

### CI / Offline Budget Gate
```bash
aetherctl bench --offline --report json --shell-dir shell --check-budgets
```

### Live Host Comparative Benchmark (Markdown / JSON)
```bash
aetherctl bench --compare --report markdown --shell-dir shell
aetherctl bench --compare --report json --shell-dir shell --out /tmp/aether-compare.json
```

### Offline Comparative Preview (no running daemon required)
```bash
aetherctl bench --offline --compare --report markdown --shell-dir shell
```

## Provenance Guarantee

- **`measured_local`**: Collected directly from the current machine (`aetherd` + `quickshell` `/proc/<pid>/status` RSS, Unix socket NDJSON IPC p50/p95/p99 latency, media pipeline timings, and Zero-Idle QML wakeup audit). In `--offline` mode, unavailable live metrics report `null` (`n/a`) rather than synthetic numbers.
- **`reference_baseline`**: Static published reference figures for GNOME Shell, KDE Plasma, and Waybar (bar process only), included strictly for transparent order-of-magnitude comparison.
