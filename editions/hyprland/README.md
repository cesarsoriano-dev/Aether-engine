# Aether-HY (Hyprland Edition)

`Aether-HY` (`aether-hy`, Tier 1 Full Wayland) is Aether Engine's flagship cinematic edition for **Hyprland**.

## Philosophy

- **Bar:** `FloatingIslands` with `HyprlandNavCapsule` (`1..5`, occupied `6..99` including numpad `11..20`, and an event-driven **Special Workspace** badge pill).
- **Dock:** `IntellihideFloating` (`AetherDock`), revealing on empty desktop, edge hover, or Launcher open—and unloading completely to `0 MB / 0 FPS` if explicitly set to `disabled`.
- **Surface:** `GlassBlur` with OKLCH adaptive glass tokens (automatically bypassed in `eco_mode`).
- **Motion:** `CinematicSpring` bounded one-shot transitions (`180 ms` `OutBack` workspace pill motion, bypassed when `eco_mode` or `reduce_motion` is active).
- **Cursor:** Native `Hyprcursor` + `XCursor` boot hydration via `aetherd`.

## Recommended Packages

`hyprland`, `hyprpicker`, `grim`, `slurp`, `wl-clipboard`, `quickshell`, `hyprcursor`

## Keybinds & Config Reference

- Keybind reference: [`systemd/hyprland-aether-binds.conf`](../../systemd/hyprland-aether-binds.conf)
- Generated theme include: `source = ~/.local/state/aether/generated/hyprland-theme.conf`
- User overrides always win: edition defaults apply only when bar/dock preferences are set to `"auto"` or `"edition_default"`.
