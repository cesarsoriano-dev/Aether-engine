# Aether-Niri (Niri Edition)

`Aether-Niri` (`aether-niri`, Tier 1 Full Wayland) is Aether Engine's scrollable-tiling edition tailored for **Niri**.

## Philosophy

- **Bar:** `EdgeRibbon` (`full_glass` default) with `NiriRibbonNav` — a proportional horizontal column-strip indicator, tabbed stack pip, `WheelHandler` column scrolling, vertical workspace dots, and a live Overview button.
- **Dock:** `DisabledByDefault` (completely unloaded to `0 MB / 0 FPS` unless explicitly enabled in Settings Hub).
- **Surface:** `AdaptiveGlass` with OKLCH-calibrated `focus-ring`, `border`, `tab-indicator`, soft `insert-hint`, dark/light `shadow`, and eco-aware `background-effect` (`blur`, `xray`).
- **Motion:** `HorizontalGlide` bounded one-shot transitions (`150 ms` `OutCubic`, bypassed to `0 ms` in `eco_mode` or `reduce_motion`).
- **Overview Integration:** Auto-dismisses open Aether popovers and softly dims desktop widgets to `0.25` opacity while Niri's live Overview is open.

## Recommended Packages

`niri`, `quickshell`, `wl-clipboard`, `grim`, `slurp`

## Exact 2-Line Setup (`~/.config/niri/config.kdl`)

Aether Engine never overwrites your personal `~/.config/niri/config.kdl`. Add these two lines instead:

```kdl
include "/path/to/aether-engine/systemd/niri-aether-binds.kdl"
include "~/.local/state/aether/generated/niri_aether.kdl"
```

> **Note:** Niri does not support `include-optional`. Both `./install.sh --edition niri` and `aetherd` (on startup before any theme change or reload) automatically pre-seed `~/.local/state/aether/generated/niri_aether.kdl` with valid KDL so fresh logins never fail config validation.

## Ergonomic Keybinds Summary

All bindings live in [`systemd/niri-aether-binds.kdl`](../../systemd/niri-aether-binds.kdl) with zero collisions against Aether's global overlays:

| Binding | Action |
| :--- | :--- |
| `Mod+Space` / `Mod+Return` | Launcher / Aether Settings Hub |
| `Mod+V` / `Mod+E` / `Mod+S` | Clipboard / AetherFiles / Session Overlay |
| `Mod+W` / `Mod+Shift+W` | Next Wallpaper / Fast Theme & Wallpaper Picker |
| `Mod+Alt+R` | `aetherctl restore` |
| `Mod+H` / `Mod+L` (or `Left` / `Right`) | Focus column left / right along the ribbon |
| `Mod+J` / `Mod+K` (or `Down` / `Up`) | Focus window down / up inside a column |
| `Mod+O` / `Mod+Tab` | `toggle-overview` |
| `Mod+R` / `Mod+Shift+R` | Preset column width / window height |
| `Mod+F` / `Mod+Shift+F` | Maximize column (bar visible) / true fullscreen |
| `Mod+C` / `Mod+Alt+W` | Center column / toggle column tabbed display |
| `Mod+BracketLeft` / `Mod+BracketRight` (or `Mod+Comma` / `Mod+Period`) | Consume or expel window left / right |
| `Mod+Shift+Space` / `Mod+Ctrl+Space` | Toggle floating / switch focus floating ↔ tiling |
