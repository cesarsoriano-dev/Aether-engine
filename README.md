<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.jpg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/banner-light.png">
    <img alt="Aether Engine" src="docs/assets/banner-dark.jpg" width="880">
  </picture>

  <p>
    <strong>A cohesive, Zero-Idle Linux desktop engine built with Rust 2024, Qt6/QML (Quickshell), and GLSL 440.</strong>
  </p>

  <p>
    <a href="README.md"><strong>English</strong></a> ·
    <a href="README.es.md">Español</a>
  </p>

  <p>
    <img src="https://img.shields.io/badge/Rust-2024%20Edition-orange?style=flat-square&logo=rust" alt="Rust 2024">
    <img src="https://img.shields.io/badge/UI-Qt6%2FQML%20(Quickshell)-41CD52?style=flat-square&logo=qt" alt="Qt6/QML">
    <img src="https://img.shields.io/badge/Idle-0.0%20wakeups%2Fs-00C853?style=flat-square" alt="Zero-Idle">
    <img src="https://img.shields.io/badge/unsafe__code-forbid-0284C7?style=flat-square" alt="No Unsafe">
    <img src="https://img.shields.io/badge/tests-754%2F754%20passing-10B981?style=flat-square" alt="Tests Passing">
    <img src="https://img.shields.io/badge/themes-53%20curated-8B5CF6?style=flat-square" alt="53 Themes">
    <img src="https://img.shields.io/badge/i18n-15%20languages%20%2B%20RTL-EC4899?style=flat-square" alt="15 Languages + RTL">
    <img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-3B82F6?style=flat-square" alt="License">
  </p>
</div>

<!-- HERO SHOWCASE: When you have your 10-15s .mp4 clip or 16:9 dark/light split screenshot, uncomment and replace the URL below.
<br>
<div align="center">
  <img src="https://github.com/user-attachments/assets/REPLACE_WITH_HERO_SHOWCASE" alt="Aether Engine Desktop Showcase" width="900">
  <br>
  <sub><em>Live theme switching with perceptual OKLCH transitions, GLSL 440 bar shaders, and instant cursor/app sync.</em></sub>
</div>
-->

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Why Aether Engine Exists

If you have ever built a modern Wayland desktop on Linux, you know the routine: glue together a bar here, a launcher there, a notification daemon, a wallpaper tool, a fragile script to tint your terminal, and a lockscreen you quietly hope never freezes. It looks awesome in screenshots—right up until your laptop fan spins up while reading a PDF, or a routine update breaks three scripts at once.

**Aether Engine** takes a different path. Instead of another loose pile of dotfiles, it is a **single, event-driven desktop platform**:

- One lightweight Rust daemon (**`aetherd`**) owns the state, validates themes, derives readable colors, and speaks natively to your compositor.
- One reactive Qt6/QML shell (**`Quickshell`**) redraws only what actually changes—and goes dead silent the moment you stop interacting with it.
- One CLI (**`aetherctl`**) gives you, your keybinds, and your scripts full control over the exact same hardened Unix socket.

<br>

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/benchmarks-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/benchmarks-light.svg">
    <img src="docs/assets/benchmarks-dark.svg" alt="Aether Engine Verified Benchmarks Chart" width="900">
  </picture>
</div>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## What Makes It Different

- **True Zero-Idle Discipline (`0.0 wakeups/s`)** — Statically audited across all `131` QML files: **0 `FrameAnimation` loops** and **0 unconditional timers**. Heavy overlays (*Settings Hub, Launcher, Palette, Files*) mount lazily via asynchronous `Loader` and release memory when closed. Solar light/dark automation sleeps until the exact astronomical sunrise or sunset with `tokio::time::sleep_until`.
- **Perceptual Color Engine (`OKLCH` + `APCA`)** — No muddy sRGB grays mid-transition. Palettes are derived in OKLCH and verified with APCA contrast thresholds (`|Lc| ≥ 75` base text, `≥ 60` syntax tokens, `≥ 90` high contrast), including color-vision accessibility profiles (*Deuteranopia, Protanopia, Tritanopia*).
- **3 Parametric GLSL 440 Shaders = 27 Bar & Dock Materials** — Precompiled to `.frag.qsb` for Qt6 RHI: frosted glass, prism, kintsugi, aurora, ocean caustics, rain glass, CRT, pixel dither, and more—automatically degrading to clean glass when Eco or GameMode kicks in.
- **8 Launcher Personalities (`Super + A`) & Universal Palette (`Super + K`)** — Switch instantly between *Classic, Spotlight, Categories, Dock, SmartList, Carousel, Compact,* and *Modular* layouts. The command palette bundles a safe recursive math parser (zero `eval()`), live HEX/RGB/HSL/OKLCH converter, local `tr:` technical dictionary, and `@` window/workspace/theme jumping.
- **A Built-In Daily Suite** — Native dual-pane file manager (**AetherFiles**) with 50-step Undo/Redo, XDG Trash, archive safety quotas, and native `Drag.Automatic` `text/uri-list` drag-and-drop; pure-Rust **44.1 kHz PCM** UI sound profiles & Zen Focus (brown noise/rain + Pomodoro, zero bundled WAV bloat); GPU screen recorder (`NVENC`/`VAAPI`); **AetherFetch v2** (Kitty / Sixel / Unicode half-block); hardware **DDC/CI** brightness; tablet profiles; and **15 languages** (`1,053` keys each) with full Arabic **RTL** mirroring.
- **Defense-in-Depth Security** — `unsafe_code = "forbid"` across `111,381` lines of Rust, `0` `unwrap()`/`expect()`/`panic!` in production, `SO_PEERCRED` UID-verified Unix socket (`64 KiB` NDJSON cap), `Zeroizing` / `RedactedSecret` memory hygiene, 2-step PAM + PTY password changes (`120 s` single-use token), **Ed25519** signed theme bundles, and an isolated supervised lockscreen with `< 500 ms` fail-safe fallback (`0.030 ms` simulated).

<!-- GALLERY: Uncomment and replace these 4 URLs with your real screenshots when ready!
<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Gallery

| Bar Shaders & Desktop Widgets | Launcher (8 Personalities) |
| :---: | :---: |
| <img src="https://github.com/user-attachments/assets/REPLACE_BAR_WIDGETS" width="430" alt="Bar Shaders and Widgets"> | <img src="https://github.com/user-attachments/assets/REPLACE_LAUNCHER" width="430" alt="Launcher Personalities"> |
| **AetherFiles (Dual Pane & Native DnD)** | **AetherFetch v2 & Desktop Pets** |
| <img src="https://github.com/user-attachments/assets/REPLACE_FILES" width="430" alt="AetherFiles"> | <img src="https://github.com/user-attachments/assets/REPLACE_FETCH_PETS" width="430" alt="AetherFetch v2 and Pets"> |
-->

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Architecture & Compositor Support

```mermaid
flowchart LR
  classDef client fill:#0284c7,stroke:#38bdf8,stroke-width:2px,color:#ffffff
  classDef socket fill:#10b981,stroke:#6ee7b7,stroke-width:2px,color:#ffffff
  classDef daemon fill:#7c3aed,stroke:#c4b5fd,stroke-width:2px,color:#ffffff
  classDef core fill:#db2777,stroke:#f9a8d4,stroke-width:2px,color:#ffffff
  classDef comp fill:#d97706,stroke:#fcd34d,stroke-width:2px,color:#ffffff
  classDef target fill:#0f172a,stroke:#38bdf8,stroke-width:1.5px,color:#f8fafc
  classDef pending fill:#1e293b,stroke:#f59e0b,stroke-width:1.5px,stroke-dasharray: 5 5,color:#fde68a

  CLI["aetherctl (CLI)"]:::client
  SDK["aether-ipc SDK"]:::client
  UI["Quickshell (Qt6/QML)\n4 sub-stores + StateDiff.js"]:::client

  SOCK(("Unix Socket\n0600 · SO_PEERCRED\nNDJSON ≤ 64 KiB")):::socket

  DAEMON["aetherd (Tokio)\nstate · zbus · PTY\nSmartPauseEngine"]:::daemon
  CORE["aether-core (pure)\nOKLCH/APCA · BLAKE3\nEd25519 · PCM audio"]:::core
  COMP["aether-compositor\nCompositorBackend"]:::comp

  HYPR["Hyprland (Lua / IPC)"]:::target
  NIRI["Niri (KDL / socket)"]:::target
  SWAY["Sway / SwayFX (i3-ipc)"]:::target
  I3["i3 X11 (backend ready)"]:::pending

  CLI <--> SOCK
  SDK <--> SOCK
  UI <--> SOCK
  SOCK <--> DAEMON
  DAEMON --> CORE
  DAEMON --> COMP
  COMP --> HYPR
  COMP --> NIRI
  COMP --> SWAY
  COMP -.-> I3
```

| Compositor | Display | Status | Integration |
| :--- | :--- | :--- | :--- |
| **Hyprland** | Wayland | **Supported (Primary)** | Native Lua/IPC sockets, batch dispatch, Quickshell layer-shell |
| **Niri** | Wayland | **Supported** | `$NIRI_SOCKET` IPC + isolated `niri_aether.kdl` include |
| **Sway / SwayFX** | Wayland | **Supported** | Shared `i3-ipc` binary protocol |
| **i3** | X11 | **Backend Ready** | `I3Backend` implemented & tested in `aether-compositor`; auto-detection wiring in `aetherd` is pending |

<details>
<summary><strong>Explore the 5 Rust crates &amp; verified audit metrics</strong></summary>

<br>

| Crate / Area | Files | Lines | Responsibility |
| :--- | :---: | :---: | :--- |
| `crates/aether-protocol` | 37 | 10,704 | NDJSON IPC contracts, `manifest.json` v2 schema, settings, `aether-ipc` widget SDK |
| `crates/aether-core` | 91 | 46,776 | Pure domain: OKLCH/APCA color, BLAKE3 LRU cache, Ed25519, PCM audio, file ops |
| `crates/aether-compositor` | 11 | 6,559 | `CompositorBackend` trait for Hyprland, Niri, Sway/SwayFX, and i3 |
| `crates/aetherd` | 89 | 33,652 | Async Tokio daemon, state manager, D-Bus (`zbus`), PTY, lockscreen supervisor |
| `crates/aetherctl` | 40 | 13,690 | CLI, theme validator/builder, offline benchmark suite, `doctor --fix`, TUI |
| `shell/` (QML + JS + GLSL) | 151 | 64,612 | Quickshell UI, 4 reactive sub-stores + `StateDiff.js`, 9 GLSL 440 shaders |

> [!NOTE]
> **Honest status note:** `crates/aether-core/src/wasm_sandbox.rs` (plugin sandboxing) and `crates/aether-core/src/local_api.rs` (loopback REST/WS API) are implemented and unit-tested as pure-domain contracts today; no `wasmtime` runtime or HTTP/WS server listener is linked in `aetherd` yet.

</details>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Installation

Aether Engine is designed to be **non-destructive and reversible**. It never invokes `sudo`, backs up any existing config it touches with `.aether.bak`, and lets you restore generated state at any time with `aetherctl restore`.

### 1. Prerequisites

- **Rust** `1.85+` (Edition 2024)
- **Qt 6** + **Quickshell** (`quickshell`, `qsb`)
- **Wayland compositor:** Hyprland, Niri, or Sway/SwayFX
- **Optional runtime tools:** `wpctl`, `brightnessctl`, `cava`, `grim`, `slurp`, `wl-copy`, `ddcutil`, `hyprcursor-util`

### 2. Clone & User-Space Setup (Recommended)

```bash
git clone https://github.com/cesarsoriano-dev/Aether-engine.git
cd Aether-engine

# 1. Inspect distro, dependencies, and Wayland readiness (read-only)
./packaging/aether-setup.sh --check

# 2. Preview every user-space build, copy, backup, and systemd step
./packaging/aether-setup.sh --dry-run

# 3. Build and install into ~/.local (creates .aether.bak backups automatically)
./packaging/aether-setup.sh --apply
```

Or build and install the binaries manually:

```bash
cargo build --release --workspace
install -Dm755 target/release/aetherd target/release/aetherctl ~/.local/bin/
```

### 3. Verify & Launch

```bash
# Check daemon, Qt6/Quickshell, and compositor health (add --fix --dry-run to preview repairs)
aetherctl doctor

# Apply a theme and test AetherFetch v2 in your terminal
aetherctl theme apply evergreen && aetherctl fetch

# Run the offline Zero-Idle & performance benchmark suite
aetherctl bench --offline --report json --shell-dir shell --check-budgets
```

<details>
<summary><strong>NixOS Flake, Arch/Fedora/openSUSE packaging &amp; Safe Rollback</strong></summary>

<br>

- **NixOS / Home Manager:** Root `flake.nix` and `packaging/nixos/home-manager-module.nix` are included.
- **Arch / Fedora / openSUSE:** Packaging templates live under `packaging/arch/PKGBUILD`, `packaging/fedora/aether-engine.spec`, and `packaging/opensuse/aether-engine.spec`.
- **Safe Rollback:**
  ```bash
  # Restore generated state atomically from a rollback snapshot
  aetherctl restore

  # Roll back a specific app integration (keeps original .aether.bak untouched)
  aetherctl apps rollback <target>
  ```

</details>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Create Your Own Theme

Aether Engine only cares about the final assets inside your theme directory—use whatever creative workflow you prefer, with **no Rust required**.

```text
themes/my-theme/
├── manifest.json          # Required: kebab-case ID, palette seeds, bar shader & metadata (Schema v2)
├── preview.webp           # Required: 1600×900 cover thumbnail
├── wallpapers/            # Required: Static 2560×1440 / 4K wallpapers (.webp / .jpg)
├── animated/              # Optional: Live loops (1080p30 VP9 .webm)
├── cursor/                # Optional: Compiled Hyprcursor (.hlc) + XCursor fallback
├── fetch/                 # Optional: Terminal mascot (400×400 transparent .webp)
├── pets/                  # Optional: Animated desktop pet (≤ 384×512 transparent .webp)
└── icons/                 # Optional: Custom folder.svg.tpl (forges 64 SVG icons)
```

### The Only 4 Rules to Keep in Mind

1. **Quotas (Anti Zip-Bomb):** Keep your theme under **50 MiB uncompressed** and **50 files** with **zero symlinks**.
2. **Readable Colors:** Base text must pass **APCA `|Lc| ≥ 75`** (`≥ 60` for syntax tokens)—`aetherctl` validates this automatically.
3. **Clean Exports:** Export static wallpapers at `2560×1440` or `3840×2160`, and use nearest-neighbor scaling (`-filter Point` / `:flags=neighbor`) for pixel art.
4. **Optional Starter Templates:** Grab safe-zone SVGs, cursor grids, and `manifest.template.json` inside [`docs/creator-kit/`](./docs/creator-kit/README.md).

```bash
# 1. Validate manifest schema, quotas, and APCA contrast
aetherctl validate themes/my-theme/manifest.json
aetherctl theme audit themes/my-theme

# 2. Package into a .aether.tar.zst bundle (+ SHA-256)
aetherctl theme build themes/my-theme

# 3. Test it live on your desktop
aetherctl theme apply my-theme
```

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Documentation & Contributing

- **Documentation (`mdBook`):** [`docs/book/src/SUMMARY.md`](./docs/book/src/SUMMARY.md)
- **Theme Creator Kit:** [English](./docs/creator-kit/README.md) · [Español](./docs/creator-kit/README.es.md)
- **Deep Dives:** [Bar Effects](./docs/bar-effects.md) · [Launcher Personalities](./docs/launcher-personalities.md) · [Window & Multitasking](./docs/window-multitasking.md) · [Widget IPC SDK](./docs/aether-ipc-sdk.md) · [Benchmarks](./docs/benchmarks.md) · [Packaging](./docs/packaging.md)
- **Before opening a PR, please run:**
  ```bash
  cargo fmt --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo nextest run --workspace --no-fail-fast
  ```

<br>

<div align="center">
  <img src="docs/assets/icon.png" width="56" alt="Aether Engine Icon">
  <p><strong>Built with obsession for craft, silence, and speed.</strong></p>
  <p><sub>Dual-licensed under MIT OR Apache-2.0 · If Aether Engine inspired your desktop, consider leaving a ⭐ on GitHub.</sub></p>
</div>
