# Aether-Sway & Aether-SwayFX (Sway Edition)

`Aether-Sway` (`aether-sway`, Tier 1 Full Wayland) is Aether Engine's keyboard-first manual-tiling edition for **Sway**. When **SwayFX** is detected at runtime via `get_version`, `aetherd` automatically promotes the session to **`Aether-SwayFX`** (`aether-swayfx`).

## Philosophy

| Trait | `Aether-Sway` (Vanilla) | `Aether-SwayFX` (Auto-Promoted) |
| :--- | :--- | :--- |
| **Bar** | `CompactKeyboardFirst` (`30 px` / `42 px`, `1 px` hairline) | `CompactKeyboardFirst` (`30 px` / `42 px`, `1 px` hairline) |
| **Navigation** | `SwayKeyboardNav` (workspaces + urgent, mode badge, `H/V/TAB/STK` layout pill, scratchpad count + `[mark]` chip) | `SwayKeyboardNav` (same keyboard-first module) |
| **Dock** | `DisabledByDefault` (`0 MB / 0 FPS` unless enabled in Hub) | `DisabledByDefault` (`0 MB / 0 FPS` unless enabled in Hub) |
| **Surface** | `CrispFlat` (high-legibility matte, `1 px` borders, zero fake blur) | `GlassBlur` (`corner_radius`, `blur`, `blur_passes`, `shadows`, `layer_effects`) |
| **Motion** | `CrispInstant` (`0 ms` snappy response) | `SubtleFade` (bounded `160 ms` fade, bypassed in `eco_mode`) |

> On Sway vanilla, Aether **never** emits `corner_radius`, `blur*`, `shadows`, or `layer_effects` — zero IPC errors or deprecation warnings.

## Recommended Packages

`sway` (or `swayfx`), `quickshell`, `wl-clipboard`, `grim`, `slurp`

## Exact 2-Line Setup (`~/.config/sway/config`)

Aether Engine never destructively overwrites your personal `~/.config/sway/config`. Add these two lines:

```conf
include ~/.local/state/aether/generated/sway/aether-theme.conf
include /path/to/aether-engine/systemd/sway-aether-binds.conf
```

> `./install.sh --edition sway` and `aetherd` (on boot before any reload or theme change) automatically pre-seed `~/.local/state/aether/generated/sway/aether-theme.conf` with valid Sway syntax so first-login startup never fails.

## Collision-Free Keybinds Summary

All bindings live in [`systemd/sway-aether-binds.conf`](../../systemd/sway-aether-binds.conf):

| Binding | Action |
| :--- | :--- |
| `$mod+Return` / `$mod+Space` | Aether Settings Hub / Launcher |
| `$mod+V` / `$mod+Shift+V` | Clipboard / `splitv` |
| `$mod+W` / `$mod+Alt+W` / `$mod+Shift+W` | Next Wallpaper / `tabbed` (`aetherctl sway layout tabbed`) / Fast Picker |
| `$mod+S` / `$mod+Alt+S` | Session Overlay / `stacking` (`aetherctl sway layout stacking`) |
| `$mod+B` / `$mod+Shift+B` | `splith` (`aetherctl sway layout h`) / Browser |
| `$mod+R` | Resize mode (default Sway binding preserved) |
| `$mod+Shift+P` / `$mod+Ctrl+M` | `focus parent` / Exit binding mode (`mode "default"`) |
| `$mod+Shift+minus` / `$mod+minus` / `$mod+grave` | Scratchpad stash / show / Aether `magic` scratchpad |
| `$mod+KP_1..0` / `$mod+Shift+KP_1..0` | Workspaces `11..20` / Move container to `11..20` |
| `$mod+Alt+R` / `$mod+Alt+L` | `aetherctl restore` / `aetherctl lock` |
