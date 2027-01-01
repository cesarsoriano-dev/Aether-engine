# Aether-River Edition

Aether-River embraces River's true **multi-tag bitmask union** and external layout generator model (`rivertile`, `wideriver`, etc.) with crisp flat surfaces and zero-idle IPC.

## Non-Destructive Integration

Source the snippet inside your `~/.config/river/init`:

```sh
. /path/to/aether-engine/systemd/river-aether-init-snippet.sh
```

`aetherd` atomically generates `~/.local/state/aether/generated/river/aether-theme.sh` on startup and theme changes.

## Multi-Tag Bar Gestures

- Left-click tag `N`: `SetFocusedTags` (focus single tag)
- Right-click tag `N`: `ToggleFocusedTags` (add/remove tag in multi-tag union)
- Middle-click tag `N`: `SetViewTags` (move focused window to tag `N`)
- Layout pill (`rivertile` / `wideriver`): left-click cycles `main-location`; scroll adjusts `main-ratio +/-0.05`

## CLI Helper

```sh
aetherctl river focus-tags 5
aetherctl river toggle-tags 2
aetherctl river layout-cmd rivertile main-count+1
```
