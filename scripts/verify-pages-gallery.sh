#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
DOCS_DIR="${1:-${REPO_ROOT}/docs}"
REGISTRY_PATH="${2:-${REPO_ROOT}/themes/registry.json}"
EDITIONS_DIR="${3:-${REPO_ROOT}/editions}"
MAX_HTML_BYTES=307200

run_python_audit() {
    python3 - "${DOCS_DIR}" "${REGISTRY_PATH}" "${EDITIONS_DIR}" "${MAX_HTML_BYTES}" <<'PY'
import json
import os
import re
import sys

docs_dir, registry_path, editions_dir, max_bytes_raw = sys.argv[1:5]
max_bytes = int(max_bytes_raw)

index_path = os.path.join(docs_dir, "index.html")
catalog_path = os.path.join(docs_dir, "themes.json")
nojekyll_path = os.path.join(docs_dir, ".nojekyll")

for required in (index_path, catalog_path, nojekyll_path, registry_path):
    if not os.path.isfile(required):
        raise SystemExit(f"error: missing required file: {required}")

html_size = os.path.getsize(index_path)
if html_size >= max_bytes:
    raise SystemExit(f"error: docs/index.html is {html_size} bytes (budget < {max_bytes})")

registry = json.load(open(registry_path, "r", encoding="utf-8"))
catalog = json.load(open(catalog_path, "r", encoding="utf-8"))

reg_ids = sorted(entry["id"] for entry in registry["themes"])
cat_ids = sorted(entry["id"] for entry in catalog["themes"])

if catalog["total_count"] != len(reg_ids):
    raise SystemExit(
        f"error: total_count mismatch ({catalog['total_count']} vs registry {len(reg_ids)})"
    )
if catalog["dark_count"] + catalog["light_count"] != catalog["total_count"]:
    raise SystemExit("error: dark_count + light_count != total_count")
if cat_ids != reg_ids:
    raise SystemExit("error: docs/themes.json theme IDs are out of sync with themes/registry.json")

docs_real = os.path.realpath(docs_dir)
mascot_checked = 0
for entry in catalog["themes"]:
    asset = entry.get("mascot_asset")
    if not asset:
        continue
    if asset.startswith("/") or ".." in asset.split("/") or "\\" in asset:
        raise SystemExit(f"error: unsafe mascot_asset path: {asset}")
    full_path = os.path.join(docs_dir, asset)
    if os.path.islink(full_path):
        raise SystemExit(f"error: mascot_asset must not be a symlink: {full_path}")
    real_path = os.path.realpath(full_path)
    if not real_path.startswith(docs_real + os.sep):
        raise SystemExit(f"error: mascot_asset escapes docs dir: {asset}")
    if not os.path.isfile(real_path) or os.path.getsize(real_path) == 0:
        raise SystemExit(f"error: missing or empty mascot_asset: {asset}")
    mascot_checked += 1

html = open(index_path, "r", encoding="utf-8").read()
catalog_raw = open(catalog_path, "r", encoding="utf-8").read()

for pattern, label in [
    (r'<script[^>]+src=["\']https?:', "external script URL"),
    (r'<link[^>]+href=["\']https?:', "external stylesheet/font URL"),
    (r'cdn\.jsdelivr\.net|unpkg\.com|fonts\.googleapis\.com|cdnjs\.cloudflare\.com', "external CDN URL"),
    (r'innerHTML', "innerHTML usage"),
    (r'\bdwm\b', "dwm reference"),
]:
    if re.search(pattern, html, re.IGNORECASE):
        raise SystemExit(f"error: forbidden {label} found in docs/index.html")
if re.search(r'\bdwm\b', catalog_raw, re.IGNORECASE):
    raise SystemExit("error: forbidden dwm reference found in docs/themes.json")

edition_slugs = sorted(
    name
    for name in os.listdir(editions_dir)
    if os.path.isfile(os.path.join(editions_dir, name, "edition.json"))
)
if not edition_slugs:
    raise SystemExit("error: no edition.json manifests discovered")
for slug in edition_slugs:
    if slug.lower() == "dwm":
        raise SystemExit("error: forbidden dwm edition manifest present")
    marker = f'data-ed-id="{slug}"'
    if marker not in html:
        raise SystemExit(f"error: missing edition selector button for {slug}")

print(
    f"PAGES_GALLERY_AUDIT_OK themes={len(cat_ids)} mascots={mascot_checked} "
    f"editions={len(edition_slugs)} html_bytes={html_size}"
)
PY
}

check_inline_js() {
    command -v node >/dev/null 2>&1 || return 0
    local tmp_js
    tmp_js="$(mktemp --suffix=.js)"
    trap 'rm -f -- "${tmp_js}"' RETURN
    python3 - "${DOCS_DIR}/index.html" "${tmp_js}" <<'PY'
import re, sys
html = open(sys.argv[1], "r", encoding="utf-8").read()
match = re.search(r"<script>(.*?)</script>", html, re.S)
if not match:
    raise SystemExit("error: missing inline script in docs/index.html")
open(sys.argv[2], "w", encoding="utf-8").write(match.group(1))
PY
    node --check "${tmp_js}"
}

run_python_audit
check_inline_js
