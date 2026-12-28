<div align="center">

# Aether Engine

**A Zero-Idle, multi-compositor Linux desktop engine built with Rust 2024, Qt6/QML (Quickshell), and GLSL 440.**

**English** · [Español](./README.es.md)

[![Rust](https://img.shields.io/badge/Rust-2024%20(1.85%2B)-orange?logo=rust)](./Cargo.toml)
[![Safety](https://img.shields.io/badge/unsafe__code-forbid-2B6E52)](./Cargo.toml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](./Cargo.toml)
[![Tests](https://img.shields.io/badge/nextest-754%2F754%20passed-2B6E52)](#verification--benchmarks)

</div>

---

**Aether Engine** replaces the usual fragile pile of standalone desktop scripts with a single, cohesive daemon (`aetherd`), a reactive Qt6/QML shell (`shell/`), a CLI controller (`aetherctl`), and a cryptographically signed declarative theme format.

It is engineered around one non-negotiable rule: **Zero-Idle**. No `FrameAnimation` loops, no unconditional background timers, lazy-loaded overlays that release memory on close, and perceptual **OKLCH / APCA** color transitions that keep text readable on both dark and light themes.

## Highlights

- **Multi-compositor architecture:** Unified `CompositorBackend` trait supporting **Hyprland** (Lua IPC), **Niri** (KDL), and **Sway / SwayFX** (`i3-ipc`). An **i3 (X11)** backend and EWMH dock helpers are implemented and unit-tested (`I3Backend` auto-detection wiring in `aetherd` is pending).
- **Zero-Idle Qt6/QML shell:** Top/Left/Right bar (3 styles, never bottom), floating dock, notification center, 8 launcher personalities, command palette (`Super+K`), clipboard manager with pinned items & secret auto-expiry, native file manager (**AetherFiles**) with dual pane, XDG Trash, archive safety quotas, and native `Drag.Automatic` `text/uri-list` drag-and-drop.
- **27 GPU surface effects + 6 transition shaders:** Powered by 3 parametric GLSL 440 fragment shaders (`surface_craft`, `surface_elemental`, `surface_optical`) and 6 precompiled `.frag.qsb` wallpaper transitions with automatic `glass_clean` fallback under Eco/Game mode.
- **Perceptual color & supply-chain security:** Automatic **OKLCH** palette derivation and **APCA** contrast checks (`|Lc| >= 75` base text, `>= 60` syntax, `>= 90` high contrast), **BLAKE3** LRU media cache, **Ed25519** signed theme archives (`50 MiB / 50 files` quota, zero symlinks), `SO_PEERCRED`-verified Unix socket IPC (`64 KiB` NDJSON frames), `Zeroizing` / `RedactedSecret` secret handling, and an isolated supervised lockscreen with `< 500 ms` fail-safe.
- **Pure-Rust extras:** Procedural **44.1 kHz PCM** UI sounds & Zen ambient noise, **AetherFetch v2** (Kitty / Sixel / Unicode half-block), **DDC/CI** external monitor brightness, **OpenTabletDriver / xsetwacom** profiles, **PetXP**, and **ThemeStudio v3** cubic Bézier / analytical spring curves.
- **Global i18n with RTL:** 15 languages (`ar`, `de`, `en`, `es-419`, `es-ES`, `fr`, `it`, `ja`, `ko`, `pl`, `pt`, `qu`, `ru`, `tr`, `zh-CN`) loaded on demand with exact **1,053 / 1,053** alphabetical key parity and RTL mirroring for Arabic.
- **Theme catalog:** 53 theme directories under `themes/` (including Pixel Art themes with nearest-neighbor rendering).

> **Transparency note:** `crates/aether-core/src/wasm_sandbox.rs` and `crates/aether-core/src/local_api.rs` currently provide tested domain policies and contracts only (no `wasmtime` runtime or HTTP/WS server listener is linked in `aetherd` yet).

## Architecture

| Crate / Directory | Role |
| :--- | :--- |
| `crates/aether-protocol` | Shared IPC NDJSON protocol (`MAX_IPC_FRAME_BYTES = 64 KiB`), settings schemas, widget SDK (`aether-ipc`), `RedactedSecret`. |
| `crates/aether-core` | Pure domain logic: OKLCH/APCA color math, BLAKE3 LRU cache, Ed25519 signing, archive safety, file ops, PCM audio, `AetherFetch`. |
| `crates/aether-compositor` | `CompositorBackend` implementations for Hyprland, Niri, Sway/SwayFX, and i3 (X11). |
| `crates/aetherd` | Async Tokio daemon, `SO_PEERCRED` Unix socket server, D-Bus (`zbus`), PTY password flow, `SmartPauseEngine`, lockscreen supervisor. |
| `crates/aetherctl` | CLI for theme building/signing/auditing, benchmarks, `doctor --fix`, selective TUI installer, and desktop controls. |
| `shell/` | Qt6/QML Quickshell UI with reactive sub-stores (`ThemeStore`, `WidgetsStore`, `SystemStore`, `OverlayStore`), `StateDiff.js`, GLSL 440 shaders, and 15 i18n JSON files. |
| `themes/` | 53 Schema v2 theme manifests and metadata. |
| `packaging/` & `systemd/` | User-space installer (`aether-setup.sh`), Arch/Fedora/openSUSE/NixOS recipes, systemd user units, and compositor keybind templates. |

## Quick Start

```bash
git clone https://github.com/cesarsoriano-dev/Aether-engine.git
cd Aether-engine

# 1. Inspect your environment and dependencies (read-only, no sudo)
./packaging/aether-setup.sh --check

# 2. Preview user-space installation steps
./packaging/aether-setup.sh --dry-run

# 3. Install into ~/.local (creates .aether.bak backups of existing files)
./packaging/aether-setup.sh --apply
```

To build manually from source (requires Rust `1.85+` and Quickshell / Qt6):

```bash
cargo build --release --workspace
install -Dm755 target/release/aetherd target/release/aetherctl ~/.local/bin/
```

For full installation, NixOS Flake, and packaging guides, see [`docs/book/src/installation.md`](./docs/book/src/installation.md) and [`docs/packaging.md`](./docs/packaging.md).

## Common Commands

```bash
aetherctl status                          # Inspect live daemon state (JSON)
aetherctl theme apply <theme-id>          # Switch theme live with OKLCH transitions
aetherctl theme validate themes/<id>/manifest.json
aetherctl theme audit themes/<id>         # Schema v2, quotas, 0 symlinks, APCA, shaders
aetherctl theme select                    # Interactive selective theme installer (TUI)
aetherctl doctor --fix --dry-run          # Diagnose and preview atomic repairs
aetherctl files open                      # Open native AetherFiles window
aetherctl settings toggle                 # Toggle Aether Settings Hub
aetherctl bench --offline --report json --shell-dir shell --check-budgets
```

## Verification & Benchmarks

Verified on `main` (Rust 2024, `unsafe_code = "forbid"`, zero `unwrap()`/`expect()`/`panic!` in production code):

| Check | Result | Budget |
| :--- | :--- | :--- |
| `cargo fmt --check` | **PASS** | 0 diffs |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** | 0 warnings |
| `cargo nextest run --workspace --no-fail-fast` | **754 / 754 passed** (`0.987 s`) | 100% pass |
| Zero-Idle static audit (`131` QML files) | **0 `FrameAnimation`, 0 unconditional timers, `0.0 wakeups/s`** | `0.0 wakeups/s` |
| Cold 4K decode + OKLCH palette derivation | **`11.014 ms`** | `≤ 80.0 ms` |
| Hot BLAKE3 media cache hit | **`0.00507 ms` (`5.07 µs`)** | `≤ 15.0 ms` |
| Simulated lockscreen fail-safe handover | **`0.030 ms` (`30.06 µs`)** | `≤ 500.0 ms` |

## Documentation

- **Book (`mdBook`):** [`docs/book/src/SUMMARY.md`](./docs/book/src/SUMMARY.md)
- **Theme Creator Kit (Figma / Krita / Aseprite):** [English](./docs/creator-kit/README.md) · [Español](./docs/creator-kit/README.es.md)
- **GPU Bar & Surface Effects:** [`docs/bar-effects.md`](./docs/bar-effects.md)
- **Launcher Personalities:** [`docs/launcher-personalities.md`](./docs/launcher-personalities.md)
- **Window & Multitasking Setup:** [`docs/window-multitasking.md`](./docs/window-multitasking.md)
- **Widget IPC SDK (`aether-ipc`):** [`docs/aether-ipc-sdk.md`](./docs/aether-ipc-sdk.md)
- **Benchmarks:** [`docs/benchmarks.md`](./docs/benchmarks.md)

## License

Dual-licensed under **MIT OR Apache-2.0** (see [`Cargo.toml`](./Cargo.toml)).
