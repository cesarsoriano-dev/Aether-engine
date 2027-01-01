# Zero-Idle Aesthetics (Lot 8)

Aether Engine delivers expressive visual polish across all 53 official themes while preserving **`0.0 wakeups/s`**, **`0` `FrameAnimation`**, **`0` unconditional timers**, and **`0` looping idle animations**.

## Architecture

| System | Implementation | Idle Cost | Bypass Conditions |
|---|---|---|---|
| **Panel Transitions** | 4 GLSL 440 shaders (`panel_{pixel_dissolve,ink_wipe,origami_fold,holo_scan}.frag.qsb`) hosted by `AetherPanelTransition.qml` using `ShaderEffectSource` (`live: false`, `sourceItem: null` at rest) and a single `210 ms` `OutCubic` `NumberAnimation` (`loops: 1`) | `0` FBOs, `0 FPS` | `eco_mode`, `reduce_motion`, `effectiveMotionMs <= 0`, `resolvedPanelTransition === "none"`, `motionLanguage === "crisp_instant"` (Sway vanilla, River, MangoWC) |
| **Surface Grain** | 3 lossless, seamless `64×64` 8-bit grayscale+alpha PNGs (`grain_bayer_dither.png` `161 B`, `grain_film_subtle.png` `3,494 B`, `grain_paper_fiber.png` `5,504 B`; **`8.94 KiB` combined**, budget `< 12 KiB`) tiled via `Image.Tile` (`asynchronous: true`, `cache: true`, `smooth: key !== "bayer_dither"`) inside `AetherGlassCard.qml`, clamped to `0.0..=0.06` | `0` shaders, `0 FPS` | `eco_mode`, `isCrispFlat`, `resolvedSurfaceGrain === "none"`, `opacity <= 0.001` (clears `source: ""`) |
| **Prismatic Inner Rim & Focus Sweep** | Static 1 px top/left/right/bottom gradient hairlines blending `safeAccent`, `secondaryColor`, and `tertiaryColor` (`0.18..0.30` dark, `0.12..0.22` light) + bounded `450 ms` (`loops: 1`) focus sweep bound to `activeFocus` in `AetherSearchField.qml` and `QuickNotesDesktopWidget.qml` | `0 FPS` after focus settles | `eco_mode`, `reduce_motion`, `CrispFlat` / `CrispInstant` (keeps clean static 1 px border) |
| **Clock Silhouettes** | `QtQuick.Shapes` vector silhouettes (`scallop`, `seal` with inner ring, `prism` with inner facets, `pixel_bubble` with RPG tail and `antialiasing: false`) in `AetherClockSilhouette.qml`; bounded `240 ms` (`loops: 1`) scale (`1.0 → 1.035 → 1.0`) + stroke pulse triggered only on minute text change or hover | `0 FPS` at rest | `eco_mode`, `reduce_motion`, `effectiveMotionMs <= 0`, `isCrispInstantMotion` |
| **Pet Micro-Reactions** | Local-only `-10 px` hop (`130 ms` `OutQuad` + `150 ms` `InOutQuad`) and `safeAccent` halo (`0.0 → 0.45 → 0.0`, `280 ms`, `loops: 1`) inside the pet widget bounds, triggered by theme change or major overlay opens (opt-out toggle in `WidgetPetSection.qml`) | `0 FPS` between events | `!petReactionsEnabled`, `eco_mode`, `gameModeActive`, `reduce_motion`, `isCrispInstantMotion` |
| **Event-Gated Audio Reactivity** | Pure `AudioReactivityGate` (`Silent`, `ActiveMpris`, `ActiveZenFocus`, `GraceCooldown`) spawns `cava`/`pw-cat` (`kill_on_drop(true)`) only when MPRIS plays or Zen Focus audio is active, caps broadcasts at `<= 25 FPS` (`40 ms`), suppresses duplicate zero frames once settled, and feeds a `2 px` 3-edge `Bar.qml` hairline + `FocusTimerDesktopWidget.qml` running ring | `0` child processes, `0.0 wakeups/s` | `1500 ms` silence grace expiry; immediate `0 ms` teardown on `eco_mode`, `GameMode`, or suspended widgets |

## Reproducible Shader Builds

```bash
./scripts/compile-shaders.sh --check
./scripts/compile-shaders.sh
```

Uses `qsb --qt6` matching `.github/workflows/theme-audit.yml` (`shell/shaders/**/*.frag` → `*.frag.qsb`). All 13 shaders verify byte-identical with `qsb 6.12.1`.

## Deliberately Rejected Effects

To protect battery life, thermal headroom, and `0.0 wakeups/s` across laptops and integrated GPUs, Aether intentionally rejects:
- Continuous Wayland backdrop pixel sampling / live refraction passes.
- Fullscreen particle overlays and cross-screen cursor/theme trails.
- Infinite perimeter comets or constantly rotating clock ornaments.
- Unconditional background FFT/`cava` polling during silence.

## Verification

- `cargo nextest run -p aether-core --test zero_idle_aesthetics_contract`
- `./target/release/aetherctl bench --offline --report json --shell-dir shell --check-budgets`
