# Aether-LabWC Edition

Aether-LabWC brings a classic-modern stacking window experience to LabWC with zero destructive edits to your personal `~/.config/labwc/` files.

## Theme Integration (Non-Destructive)

`aetherd` atomically writes OKLCH-verified colors to:

```text
~/.local/state/aether/generated/labwc/themerc-override
```

To opt in, symlink or copy it into `~/.config/labwc/themerc-override`, then reload with `labwc --reconfigure`.

## Keybind Snippet

Merge the entries from [`systemd/labwc-aether-rc-snippet.xml`](../../systemd/labwc-aether-rc-snippet.xml) into the `<keyboard>` section of your `~/.config/labwc/rc.xml`:

- `Super + Space`: Toggle Aether Launcher
- `Super + Return`: Toggle Aether Settings Hub
- `Super + V`: Toggle Clipboard History
- `Super + Shift + W`: Open Wallpaper Fast Picker
- `Super + W`: Cycle Next Wallpaper
- `Super + S`: Toggle Session Overlay

## Taskbar Behavior

- Left-click unfocused window: Focus
- Left-click focused window: Toggle Minimize
- Middle-click window: Close
- Right-click window: Context menu (Focus / Minimize or Restore / Maximize / Close)
- Click or scroll the desktop pill (`1 / N`) to cycle virtual desktops
