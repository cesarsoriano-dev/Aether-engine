# Aether Engine `v0.1.0`

**One Rust daemon. 53 native themes. 11 modular editions. `0.0` idle wakeups/s.**

Aether Engine `v0.1.0` is the first public release of a Zero-Idle Linux desktop engine built with **Rust 2024** (`#![forbid(unsafe_code)]`), **Qt6/QML (Quickshell)**, and **GLSL 440**.

- **53-Theme Interactive Web Gallery:** https://cesarsoriano-dev.github.io/Aether-engine/
- **Full Changelog:** [CHANGELOG.md](../CHANGELOG.md)
- **Theme Studio Guide:** [theme-studio-guide.md](theme-studio-guide.md)
- **Benchmarks:** [benchmarks.md](benchmarks.md)
- **Security Audit:** [security-audit-v0.1.0.md](security-audit-v0.1.0.md)

## Quick Install

### Prebuilt Linux x86_64 Release (SHA-256 Verified)

```bash
curl -fsSLO https://github.com/cesarsoriano-dev/Aether-engine/releases/download/v0.1.0/aether-engine-v0.1.0-x86_64-unknown-linux-gnu.tar.gz
curl -fsSLO https://github.com/cesarsoriano-dev/Aether-engine/releases/download/v0.1.0/SHA256SUMS
sha256sum -c --ignore-missing SHA256SUMS
```

Or run the modular installer directly (detects your compositor or pass `--edition`):

```bash
./install.sh --prebuilt --edition hyprland
```

Supported editions: `hyprland`, `niri`, `sway`, `labwc`, `mangowc`, `river`, `i3`, `bspwm`, `openbox`, `qtile`, `awesome`.

### From Source

```bash
cargo build --release --workspace
./install.sh --edition niri
```

## Verified Snapshot (`v0.1.0`)

| Metric | Value |
| :--- | :--- |
| Workspace Tests (Default) | `1,034 / 1,034` passed (`0` skipped) |
| Workspace Tests (`wasm-plugins` on core + daemon) | `713 / 713` passed (`0` skipped) |
| Static QML Idle Wakeups | `0.0 wakeups/s` (`0` `FrameAnimation`, `0` unconditional timers) |
| Cold 4K Wallpaper Decode + OKLCH | `18.3 ms` (budget `<= 80.0 ms`) |
| Hot BLAKE3 Cache Hit | `0.008 ms` (budget `< 15.0 ms`) |
| Lockscreen Failover | `0.037 ms` (budget `< 500.0 ms`) |
| Official Themes / Editions / Locales | `53` / `11` / `15` (exact parity) |

## Highlights

- **3-Tier Native Multi-Compositor Architecture:** Hyprland, Niri, Sway/SwayFX (Tier 1), LabWC, MangoWC, River (Tier 2), and i3, bspwm, Openbox, Qtile, AwesomeWM (Tier 3).
- **Zero-Polling Daily Productivity:** On-demand Top-3 process culprits, dev TCP ports & VPN toggles, and `inotify`-synced Markdown checklist notes.
- **Zero-Idle Aesthetics:** 4 one-shot GLSL 440 panel transitions, `< 9 KiB` static surface grain PNGs, 4 vector clock silhouettes, local pet micro-reactions, and MPRIS-gated audio reactivity.
- **Theme Studio v3:** 1-command `aetherctl theme from-wallpaper` (APCA `|Lc| >= 75`), Anti-Zip-Bomb `theme pack`, 10-target reversible app exports, and 3-column studio with 15 s Live Preview auto-revert.
- **Opt-In Extensibility:** Disabled-by-default loopback REST/WS API (`127.0.0.1`/`::1`) and feature-gated `wasmi` plugin sandbox (`--features wasm-plugins`, zero `wasmtime`).

Reproduce metrics on your own machine with `./scripts/bench-idle.sh --window 30 --out ./bench-out`.
