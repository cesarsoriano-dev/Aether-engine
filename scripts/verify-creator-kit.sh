#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/.." && pwd)"
KIT_DIR="${REPO_ROOT}/docs/creator-kit"

TMP_DIR="$(mktemp -d -t aether-creator-kit-XXXXXX)"
cleanup() {
    rm -rf "${TMP_DIR}"
}
trap cleanup EXIT

resolve_aetherctl() {
    if [[ -n "${AETHERCTL_BIN:-}" && -x "${AETHERCTL_BIN}" ]]; then
        printf '%s\n' "${AETHERCTL_BIN}"
    elif [[ -x "${REPO_ROOT}/target/release/aetherctl" ]]; then
        printf '%s\n' "${REPO_ROOT}/target/release/aetherctl"
    elif [[ -x "${REPO_ROOT}/target/debug/aetherctl" ]]; then
        printf '%s\n' "${REPO_ROOT}/target/debug/aetherctl"
    elif command -v aetherctl >/dev/null 2>&1; then
        command -v aetherctl
    else
        printf '[verify-creator-kit] ERROR: aetherctl binary not found (build with cargo build --release -p aetherctl)\n' >&2
        exit 1
    fi
}

command -v python3 >/dev/null 2>&1 || {
    printf '[verify-creator-kit] ERROR: python3 is required\n' >&2
    exit 1
}

AETHERCTL="$(resolve_aetherctl)"

python3 - "${REPO_ROOT}" "${KIT_DIR}" "${TMP_DIR}" <<'PY'
import json
import pathlib
import re
import sys
import xml.etree.ElementTree as ET

repo_root = pathlib.Path(sys.argv[1])
kit_dir = pathlib.Path(sys.argv[2])
tmp_dir = pathlib.Path(sys.argv[3])

expected_files = [
    "README.md",
    "wallpaper-4k-safezone.svg",
    "wallpaper-1080p-safezone.svg",
    "sprite-pet-fetch-grid.svg",
    "cursor-template.svg",
    "folder-icon-template.svg.tpl",
    "kit-specs.json",
    "manifest.template.json",
]
for rel in expected_files:
    p = kit_dir / rel
    if not p.is_file():
        raise SystemExit(f"Missing required kit asset: {p}")

forbidden_svg_fragments = [
    "<script",
    "onload=",
    "onclick=",
    "onerror=",
    "onmouseover=",
    "onfocus=",
    "data:image/",
    "<image",
]

svg_files = sorted(kit_dir.rglob("*.svg"))
if not svg_files:
    raise SystemExit("No .svg templates found in docs/creator-kit")

for svg_path in svg_files:
    raw = svg_path.read_text(encoding="utf-8")
    low = raw.lower()
    for bad in forbidden_svg_fragments:
        if bad in low:
            raise SystemExit(f"Forbidden construct '{bad}' in {svg_path}")
    root = ET.fromstring(raw)
    if not root.tag.endswith("svg"):
        raise SystemExit(f"Root tag is not <svg> in {svg_path}")

tpl_files = sorted(kit_dir.rglob("*.svg.tpl"))
if not tpl_files:
    raise SystemExit("No .svg.tpl templates found in docs/creator-kit")

token_re = re.compile(r"\{\{\s*[a-zA-Z0-9_]+\s*\}\}")
for tpl_path in tpl_files:
    raw = tpl_path.read_text(encoding="utf-8")
    if len(raw.encode("utf-8")) > 65536:
        raise SystemExit(f"Template exceeds 64 KiB icon_forge limit: {tpl_path}")
    low = raw.lower()
    for bad in forbidden_svg_fragments:
        if bad in low:
            raise SystemExit(f"Forbidden construct '{bad}' in {tpl_path}")
    if "{{ primary }}" not in raw or "{{ surface_container }}" not in raw:
        raise SystemExit(f"Missing required tokens {{{{ primary }}}} / {{{{ surface_container }}}} in {tpl_path}")
    rendered = token_re.sub("#34d399", raw)
    rendered_path = tmp_dir / f"{tpl_path.stem}.rendered.svg"
    rendered_path.write_text(rendered, encoding="utf-8")
    root = ET.parse(rendered_path).getroot()
    if not root.tag.endswith("svg"):
        raise SystemExit(f"Rendered template root is not <svg>: {tpl_path}")

specs_path = kit_dir / "kit-specs.json"
specs = json.loads(specs_path.read_text(encoding="utf-8"))
required_spec_keys = [
    "kit_version",
    "schema_version",
    "package_structure",
    "quotas",
    "resolutions",
    "safe_zones",
    "pixel_art",
    "cursors",
    "icon_forge",
    "apca_contrast",
    "bar_materials",
    "bar_surface_effects",
    "manifest_enums",
    "formats",
]
for key in required_spec_keys:
    if key not in specs:
        raise SystemExit(f"Missing required key '{key}' in {specs_path}")

if specs["schema_version"] != 2:
    raise SystemExit(f"Expected schema_version == 2, got {specs['schema_version']}")

schema_path = repo_root / "themes" / "manifest.schema.json"
schema = json.loads(schema_path.read_text(encoding="utf-8"))
defs = schema.get("$defs") or schema.get("definitions") or {}
if specs["bar_materials"] != defs["BarMaterial"]["enum"]:
    raise SystemExit("kit-specs.json bar_materials drifted from themes/manifest.schema.json")
if specs["bar_surface_effects"] != defs["BarSurfaceEffect"]["enum"]:
    raise SystemExit("kit-specs.json bar_surface_effects drifted from themes/manifest.schema.json")
if len(specs["cursors"]["canonical_roles"]) != 12:
    raise SystemExit("Expected 12 canonical cursor roles in kit-specs.json")
if specs["safe_zones"]["bar_bottom_supported"] is not False:
    raise SystemExit("bar_bottom_supported must be false")

manifest_tpl_path = kit_dir / "manifest.template.json"
manifest_tpl = json.loads(manifest_tpl_path.read_text(encoding="utf-8"))
if manifest_tpl.get("schema_version") != 2:
    raise SystemExit("manifest.template.json must declare schema_version == 2")

md_link_re = re.compile(r"\[[^\]]+\]\(([^)]+)\)")
markdown_files = [
    kit_dir / "README.md",
    repo_root / "docs" / "book" / "src" / "creator-kit.md",
    repo_root / "docs" / "book" / "src" / "SUMMARY.md",
]
checked_links = 0
for md_path in markdown_files:
    if not md_path.is_file():
        raise SystemExit(f"Missing expected documentation file: {md_path}")
    text = md_path.read_text(encoding="utf-8")
    for raw_target in md_link_re.findall(text):
        target = raw_target.strip().split("#", 1)[0]
        if not target or target.startswith(("http://", "https://", "mailto:")):
            continue
        resolved = (md_path.parent / target).resolve()
        if not resolved.exists():
            raise SystemExit(f"Broken relative Markdown link '{raw_target}' in {md_path} -> {resolved}")
        checked_links += 1

print(
    f"[verify-creator-kit] OK: {len(svg_files)} SVG(s), {len(tpl_files)} SVG template(s), "
    f"kit-specs.json synced with schema v2, {checked_links} relative Markdown link(s) verified."
)
PY

THEME_ID="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["id"])' "${KIT_DIR}/manifest.template.json")"
STAGE_THEME_DIR="${TMP_DIR}/themes/${THEME_ID}"
mkdir -p "${STAGE_THEME_DIR}/icons"
cp "${KIT_DIR}/manifest.template.json" "${STAGE_THEME_DIR}/manifest.json"
cp "${KIT_DIR}/folder-icon-template.svg.tpl" "${STAGE_THEME_DIR}/icons/folder.svg.tpl"

"${AETHERCTL}" validate "${STAGE_THEME_DIR}/manifest.json"
FORGE_JSON="$("${AETHERCTL}" icons forge "${THEME_ID}" --themes-dir "${TMP_DIR}/themes" --output "${TMP_DIR}/icons-out" --dry-run --json)"
python3 - "${FORGE_JSON}" <<'PY'
import json, sys
payload = json.loads(sys.argv[1])
report = payload.get("report", {})
if not payload.get("ok") or not report.get("ok"):
    raise SystemExit(f"icons forge dry-run failed: {payload}")
if not report.get("used_theme_folder_template"):
    raise SystemExit("icons forge did not use folder-icon-template.svg.tpl")
if report.get("icon_count", 0) < 60:
    raise SystemExit(f"Expected >= 60 forged icons, got {report.get('icon_count')}")
print(f"[verify-creator-kit] OK: manifest.template.json validated and folder-icon-template.svg.tpl forged cleanly ({report['icon_count']} icons).")
PY
