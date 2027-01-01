# Aether-Qtile Edition (Python-Native Theme Bridge)

Aether-Qtile works identically on **Wayland and X11** and embraces Qtile's Python-native configuration: your built-in Qtile bar, widgets, and layouts stay untouched while `aetherd` atomically generates a typed, injection-safe `aether_palette.py` module and triggers `qtile cmd-obj -o cmd -f reload_config`.

## Non-Destructive Integration

Drop the loader from [`systemd/qtile-aether-snippet.py`](../../systemd/qtile-aether-snippet.py) near the top of `~/.config/qtile/config.py`, then unpack `LAYOUT_THEME` and `WIDGET_DEFAULTS` cleanly:

```python
layout_theme = dict(LAYOUT_THEME)
widget_defaults = dict(WIDGET_DEFAULTS)
```

If `aether_palette.py` has not been generated yet, the snippet falls back gracefully to clean dark defaults.
