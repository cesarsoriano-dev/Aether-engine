# Changelog

All notable changes to **Aether Engine** are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2027-01-01

Initial public release of Aether Engine: a cohesive, Zero-Idle Linux desktop engine built with Rust 2024 (`#![forbid(unsafe_code)]`), Qt6/QML (Quickshell), and GLSL 440.

### Added

#### Core Zero-Idle Engine & Session Boot Cursor Hydration
- Hardened async daemon (`aetherd`) over Unix domain socket (`0700` runtime dir / `0600` socket) with `SO_PEERCRED` same-UID verification and panic-free Rust lint enforcement (`unwrap_used`, `expect_used`, `panic` denied workspace-wide).
- Pure session boot cursor hydration (`boot_hydration.rs`) sanitizing cursor theme tokens and generating clean environment/index plans across Wayland and X11.
- Reversible conflict quarantine planner and atomic POSIX writes across all state, theme, and compositor configuration bridges.
- **15-language i18n parity** (including RTL support) across `shell/bridge/i18n/lang/*.json`.

#### 11 Modular Editions Across 3 Tiers
- Isolated `editions/*/edition.json` manifests (zero `dwm` leftovers) honoring each compositor's native philosophy:
  - **Tier 1 (Flagship Wayland):** `Aether-HY` (Hyprland), `Aether-Niri` (Niri scrollable columns + live Overview integration), `Aether-Sway` / `Aether-SwayFX` (crisp flat vanilla mode + auto-promoted SwayFX glass sync + scratchpad popover).
  - **Tier 2 (`wlroots` Wayland):** `Aether-LabWC` (stacking taskbar + `themerc-override`), `Aether-Mango` (dwm-style master/stack tag strip), `Aether-River` (`u32` multi-tag bitmask + external layout generator).
  - **Tier 3 (X11 / Hybrid Daemon & Native Theme Mode):** `Aether-i3`, `Aether-Bspwm`, `Aether-Openbox`, `Aether-Qtile` (Python palette bridge), `Aether-Awesome` (Lua `beautiful` theme bridge), plus `.Xresources` / `rofi` OKLCH export.
- Selective `install.sh --edition <slug>` installer and `aetherctl doctor --json` diagnostics.
- Strategy router (`AetherBarNavRouter.qml`) rendering compositor-authentic navigation modules without bloating `Bar.qml`.

#### Packaging, Prebuilt Releases & Supply Chain
- Automated GitHub Actions release pipeline (`.github/workflows/release.yml`) emitting Linux x86_64 bundles with `SHA256SUMS`.
- `install.sh --prebuilt` with strict `SHA256SUMS` verification and honest non-destructive `apt-get` assisted flow for Ubuntu 24.10+ / Debian Testing.
- Arch split-package `packaging/arch/PKGBUILD-bin`, synchronized Fedora/openSUSE RPM specs, Nix Flake (`flake.nix`), and Home Manager module.
- Academic/research citation metadata (`CITATION.cff`) and release checklist (`docs/release-checklist.md`).

#### 53-Theme Interactive Web Gallery (GitHub Pages)
- Static generator producing `docs/index.html` and `docs/themes.json` for all **53 official themes** with search, mode/family filters, lazy-loaded animated WebP mascots, 11-edition quick-install selector, and XSS-safe rendering.
- Automated offline audit (`scripts/verify-pages-gallery.sh`) verifying registry sync, relative asset paths, and size budgets.

#### Daily Zero-Polling Productivity
- On-demand `/proc` Top-3 process culprit inspector (`aetherctl inspect top-procs` & lazy `ProcessCulpritsPopover.qml`) with strict protected-PID/foreign-UID guardrails and 2-step `SIGKILL` confirmation.
- On-demand local dev TCP port inspector (`/proc/net/tcp{,6}`), NetworkManager/Tailscale VPN toggle planner, and D-Bus power-profile controls inside `ControlCenterPopover.qml`.
- Non-destructive Markdown checklist engine (`- [ ]` <-> `- [x]`) with event-driven `inotify` external `.md` sync, self-write suppression, atomic POSIX saves, and `aetherctl notes` CLI.

#### Zero-Idle Aesthetics (Lot 8)
- Backward-compatible `AtmosphereBundle` presets (`PanelTransitionPreset`, `SurfaceGrainPreset`, `ClockSilhouetteStyle`) resolving deterministically across all 53 themes without modifying `themes/`.
- 4 compiled GLSL 440 one-shot panel transition shaders (`panel_pixel_dissolve`, `panel_ink_wipe`, `panel_origami_fold`, `panel_holo_scan`) via `scripts/compile-shaders.sh` with automatic FBO teardown at rest (`enabled: false`).
- 3 lossless seamless `64x64` tileable surface grain PNGs (`bayer_dither`, `paper_fiber`, `film_subtle`) totaling `< 9 KiB`.
- Static prismatic specular inner rims, one-shot `450 ms` focus sweep, 4 `QtQuick.Shapes` clock silhouettes, opt-out local pet micro-reactions, and strictly MPRIS-gated audio reactivity (`<= 25 FPS`, `kill_on_drop(true)`, collapsing to `0 FPS` in silence).

#### Dynamic Theme Creation & Theme Studio v3 (Lot 9)
- Pure OKLCH 3-variant palette extraction (`Balanced`, `Vibrant`, `Soft`) guaranteeing **APCA `|Lc| >= 75`** via hue-preserving lightness correction (`aetherctl theme from-wallpaper`).
- Reusable Anti-Zip-Bomb quota auditor (`<= 50 MiB`, `<= 50` files, `0` symlinks, Schema v2 valid) and `aetherctl theme pack --audit-only` emitting `.aether.tar.zst` + `.sha256`.
- Isolated, reversible OKLCH exports across **10 desktop targets** (`kitty`, `ghostty`, `alacritty`, `neovim`, `btop`, `starship`, `gtk3`, `gtk4` libadwaita-safe tokens, `qt6ct`, `kvantum`).
- Complete 3-column `ThemeStudio.qml` (`minimumWidth: 1120`) with Dropzones, APCA Traffic Light + Auto-Fix, cancelable **15 s Live Preview auto-revert safety net**, real-time quota meter, surface grain preview, and 1-click SHA-256 copy chip. See [docs/theme-studio-guide.md](docs/theme-studio-guide.md).

#### Extensibility, Security & Reproducible Benchmarks (Lot 10)
- Opt-in **Loopback REST & WebSocket API** (`enabled: false` default, strictly `127.0.0.1` / `::1`, constant-time `Zeroizing` Bearer auth, `60 req/min` rate limit, `16/64 KiB` body cap, `<= 8` WS clients, sanitized `theme_changed`/`edition_changed`/`workspace_changed` stream, `aetherctl api status|generate-token`). See [docs/aether-ipc-sdk.md](docs/aether-ipc-sdk.md).
- Feature-gated **`wasmi` WebAssembly plugin sandbox** (`--features wasm-plugins`, default OFF, zero `wasmtime`) with permission-gated host imports, `4 MiB` binary / `32 MiB` RAM / `10M` fuel / `500 ms` timeout caps, and `aetherctl plugin list|validate|inspect|smoke`. See [docs/wasm-plugins.md](docs/wasm-plugins.md).
- Root-free reproducible benchmark harness (`scripts/bench-idle.sh`) and repository-wide hygiene script (`scripts/verify-all-editions.sh`). See [docs/benchmarks.md](docs/benchmarks.md) and [docs/security-audit-v0.1.0.md](docs/security-audit-v0.1.0.md).

### Verified Metrics (`v0.1.0`)
- **Tests:** `1,034 / 1,034` workspace tests passing (`0 skipped`; plus `713 / 713` under `-p aether-core -p aetherd --features wasm-plugins`)
- **Static Zero-Idle Audit:** `0.0` idle wakeups/s, `0` `FrameAnimation`, `0` unconditional running timers/infinite animations
- **Offline Microbenchmarks (`aetherctl bench --offline --check-budgets`):** Cold 4K decode + OKLCH `<= 80.0 ms`, Hot BLAKE3 cache hit `< 15.0 ms`, Lockscreen failover `< 500.0 ms` (all budgets passed)
- **Catalog:** `53` official themes · `11` modular editions · `15` UI locales (exact key parity)
