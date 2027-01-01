# Aether-Openbox Edition (Classic Stacking Theme Bridge)

Aether-Openbox preserves Openbox's lightweight classic stacking workflow—your `tint2`/`polybar`, right-click desktop menu, and `~/.config/openbox/{rc.xml,menu.xml}` remain untouched.

## Non-Destructive Integration

Link the isolated generated theme directory once, then choose theme `"Aether"` in `obconf` or your `rc.xml`:

```sh
ln -sf "${XDG_STATE_HOME:-$HOME/.local/state}/aether/generated/openbox/Aether" \
       "${XDG_DATA_HOME:-$HOME/.local/share}/themes/Aether"
openbox --reconfigure
```

`aetherd` reuses the shared `render_openbox_themerc` formatter and eco-aware `picom.conf` generator under `~/.local/state/aether/generated/openbox/` alongside universal `.Xresources` and `rofi` bridges.

Optional keybinds: merge [`systemd/openbox-aether-rc-snippet.xml`](../../systemd/openbox-aether-rc-snippet.xml) into `~/.config/openbox/rc.xml`.
