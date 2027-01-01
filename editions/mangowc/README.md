# Aether-MangoWC Edition

Aether-MangoWC delivers a zero-fluff dwm-style master/stack experience for MangoWC with crisp flat surfaces and zero-idle tag indicators.

## Non-Destructive Integration

Add these two lines to your `~/.config/mango/config.conf`:

```ini
source = ~/.local/state/aether/generated/mangowc/aether-theme.conf
source = /path/to/aether-engine/systemd/mangowc-aether-binds.conf
```

## Bar Philosophy

- Razor-thin `26 px` bar (`ultra_minimal_tags`), dock unloaded by default
- `1..9` tag cells: accent fill (focused), top-left corner pip (occupied), static danger fill (urgent)
- Left-click tag: `ViewTag`; Right-click tag: `ToggleTag` (multi-tag view)
- Layout glyph pill (`[]=`, `><>`, `[M]`): left-click cycles layout; mouse wheel focuses next/prev client in stack
