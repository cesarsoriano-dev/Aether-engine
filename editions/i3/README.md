# Aether-i3 Edition (Daemon & Native Theme Bridge)

Aether-i3 respects i3's native X11 ecosystem: your existing `i3bar` or `polybar` remains completely untouched, while `aetherd` keeps borders, gaps, `picom`, app palettes, cursor, and `i3lock` synchronized atomically.

## Non-Destructive Integration

Add these lines to your `~/.config/i3/config`:

```conf
set $mod Mod4
include ~/.local/state/aether/generated/i3/aether-theme.conf
include /path/to/aether-engine/systemd/i3-aether-binds.conf
```

Optional `picom` startup using Aether's isolated generated config (`eco_mode` automatically disables both blur and shadows):

```conf
exec_always --no-startup-id picom --config ~/.local/state/aether/generated/i3/picom.conf -b
```

## Runtime Notes

- `$I3SOCK` is selected strictly when Wayland sockets (`HYPRLAND_INSTANCE_SIGNATURE`, `NIRI_SOCKET`, `SWAYSOCK`, `WAYLAND_DISPLAY`) are absent.
- `aetherd` signals `SIGUSR1` **only** to user-owned `picom` processes already running; it never launches or overwrites your personal `~/.config/picom.conf`.
- Quickshell (`aether-shell.service`) is skipped on X11 editions (`requires_wayland_shell: false`).
