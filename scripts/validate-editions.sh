#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/.." && pwd)"

python3 - "${REPO_ROOT}" <<'PY'
import json, pathlib, sys

expected = {
    "hyprland": "aether-hy",
    "niri": "aether-niri",
    "sway": "aether-sway",
    "river": "aether-river",
    "labwc": "aether-labwc",
    "mangowc": "aether-mangowc",
    "i3": "aether-i3",
    "bspwm": "aether-bspwm",
    "openbox": "aether-openbox",
    "qtile": "aether-qtile",
    "awesome": "aether-awesome",
}

required_keys = {
    "id",
    "edition",
    "display_name",
    "tier",
    "requires_wayland_shell",
    "recommended_packages",
    "config_snippets",
    "bridge_include",
    "philosophy_summary",
}

editions_dir = pathlib.Path(sys.argv[1]) / "editions"
found = {}
for manifest in sorted(editions_dir.glob("*/edition.json")):
    data = json.loads(manifest.read_text(encoding="utf-8"))
    missing = required_keys - set(data.keys())
    if missing:
        raise SystemExit(f"Missing keys in {manifest}: {sorted(missing)}")
    name = manifest.parent.name
    if data["edition"] != name:
        raise SystemExit(f"Edition mismatch in {manifest}: {data['edition']} != {name}")
    found[name] = data["id"]

if found != expected:
    raise SystemExit(f"Edition slug mismatch:\nfound={found}\nexpected={expected}")

print(f"EDITIONS_VALID: {len(found)}/{len(expected)} manifests matched Prompt 006 slugs")
PY
