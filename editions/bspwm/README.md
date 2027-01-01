# Aether-bspwm Edition (Daemon & Theme Bridge)

Aether-bspwm honors `bspwm`'s Unix-pipe philosophy: your existing `polybar`/`lemonbar` and `sxhkd` keybinds remain completely untouched while `aetherd` delivers synchronized OKLCH borders, preselection feedback, gaps, `.Xresources`, `rofi`, cursor, and lock palettes.

## Non-Destructive Integration

Source the generated theme script at the end of `~/.config/bspwm/bspwmrc`:

```sh
if [ -f "${XDG_STATE_HOME:-$HOME/.local/state}/aether/generated/bspwm/aether-theme.sh" ]; then
    . "${XDG_STATE_HOME:-$HOME/.local/state}/aether/generated/bspwm/aether-theme.sh"
fi
```

Include the optional collision-free `sxhkd` binds from [`systemd/bspwm-sxhkd-aether-binds`](../../systemd/bspwm-sxhkd-aether-binds) (leaves `super + {h,j,k,l}` untouched).
