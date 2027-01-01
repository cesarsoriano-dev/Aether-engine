import importlib.util
import os
from pathlib import Path

_STATE_HOME = Path(os.environ.get("XDG_STATE_HOME", Path.home() / ".local" / "state"))
_PALETTE_FILE = _STATE_HOME / "aether" / "generated" / "qtile" / "aether_palette.py"

if _PALETTE_FILE.is_file():
    _spec = importlib.util.spec_from_file_location("aether_palette", _PALETTE_FILE)
    _mod = importlib.util.module_from_spec(_spec) if _spec and _spec.loader else None
    if _spec and _spec.loader and _mod is not None:
        _spec.loader.exec_module(_mod)
        PALETTE = _mod.PALETTE
        LAYOUT_THEME = _mod.LAYOUT_THEME
        WIDGET_DEFAULTS = _mod.WIDGET_DEFAULTS
    else:
        PALETTE = {"bg": "#1a1b26", "fg": "#e5e9f0", "accent": "#7aa2f7"}
        LAYOUT_THEME = {"border_width": 2, "margin": 6, "border_focus": "#7aa2f7", "border_normal": "#414868"}
        WIDGET_DEFAULTS = {"font": "sans", "foreground": "#e5e9f0", "background": "#1a1b26"}
else:
    PALETTE = {"bg": "#1a1b26", "fg": "#e5e9f0", "accent": "#7aa2f7"}
    LAYOUT_THEME = {"border_width": 2, "margin": 6, "border_focus": "#7aa2f7", "border_normal": "#414868"}
    WIDGET_DEFAULTS = {"font": "sans", "foreground": "#e5e9f0", "background": "#1a1b26"}
