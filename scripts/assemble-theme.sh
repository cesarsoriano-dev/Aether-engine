#!/usr/bin/env bash
# =============================================================================
# Aether Engine v2.1 — Reproducible Theme Assembly & Packaging Pipeline
# =============================================================================
# Usage:
#   ./scripts/assemble-theme.sh <source_dir> <theme_id> <theme_name> <dark|light> <hex_seed> [quote]
#
# Example:
#   ./scripts/assemble-theme.sh ~/Descargas/TEMAIMAGENES evergreen "Evergreen" dark "#34d399" "Sigue avanzando."
#
# Classifies source assets automatically without modifying <source_dir>:
#   - Panoramic static images (jpg/jpeg/png) -> 3840x2160 progressive JPG (q=92) in wallpapers/
#   - Videos (mp4/mkv/webm) & animated panoramic WebP/GIF -> 1920x1080 24fps animated WebP loop in wallpapers/
#   - Desktop pet sprite (*pet*/*mascota* or vertical/square transparent animation) -> pets/<theme_id>_pet.webp
#   - Terminal fetch logo (*fetch*/*logo*) -> 400x400 transparent animated WebP in fetch/logo.webp
# Generates manifest.json (schema v2), icons/folder.svg.tpl, validates via `aetherctl validate`,
# builds `.aether.tar.zst` + `.sha256` via `aetherctl theme build`, and enforces supply-chain quotas.
# =============================================================================

set -euo pipefail

if [[ $# -lt 5 ]]; then
    echo "Usage: $0 <source_dir> <theme_id> <theme_name> <dark|light> <hex_seed> [default_quote]" >&2
    exit 1
fi

SOURCE_DIR="$1"
THEME_ID="$2"
THEME_NAME="$3"
THEME_MODE="$4"
HEX_SEED="$5"
DEFAULT_QUOTE="${6:-Sigue avanzando.}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
THEME_DIR="${REPO_ROOT}/themes/${THEME_ID}"
AETHERCTL_BIN="${REPO_ROOT}/target/release/aetherctl"

if [[ ! -d "${SOURCE_DIR}" ]]; then
    echo "Error: source directory not found: ${SOURCE_DIR}" >&2
    exit 1
fi

if [[ "${THEME_MODE}" != "dark" && "${THEME_MODE}" != "light" ]]; then
    echo "Error: mode must be 'dark' or 'light' (got '${THEME_MODE}')" >&2
    exit 1
fi

if [[ ! "${HEX_SEED}" =~ ^#[0-9a-fA-F]{6}$ ]]; then
    echo "Error: hex_seed must be #RRGGBB (got '${HEX_SEED}')" >&2
    exit 1
fi

for tool in magick identify ffmpeg ffprobe; do
    if ! command -v "${tool}" >/dev/null 2>&1; then
        echo "Error: required media tool '${tool}' not found in PATH" >&2
        exit 1
    fi
done

if [[ ! -x "${AETHERCTL_BIN}" ]]; then
    echo "[aether] Building release aetherctl binary..."
    (cd "${REPO_ROOT}" && cargo build --release -p aetherctl)
fi

echo "[aether] Assembling theme '${THEME_ID}' (${THEME_NAME}, ${THEME_MODE}, ${HEX_SEED})..."
mkdir -p "${THEME_DIR}"/{wallpapers,pets,fetch,icons,shaders}

DEFAULT_WALLPAPER=""
DEFAULT_PET=""
FETCH_ASSET=""
wp_index=1

shopt -s nullglob nocaseglob

# 1. Classify and process all files in SOURCE_DIR deterministically.
while IFS= read -r -d '' src; do
    fname="$(basename "${src}")"
    lower="$(echo "${fname}" | tr '[:upper:]' '[:lower:]')"
    ext="${lower##*.}"
    stem="${fname%.*}"

    # A. Fetch logo candidate (*fetch* or *logo*)
    if [[ "${lower}" == *fetch* || "${lower}" == *logo* ]]; then
        echo "  [fetch] ${fname} -> fetch/logo.webp (400x400)"
        magick "${src}" -coalesce -background none -resize 400x400 -gravity center -extent 400x400 \
            -define webp:lossless=false -quality 82 -loop 0 "${THEME_DIR}/fetch/logo.webp"
        FETCH_ASSET="fetch/logo.webp"
        continue
    fi

    # B. Desktop pet candidate (*pet* or *mascota*)
    if [[ "${lower}" == *pet* || "${lower}" == *mascota* ]]; then
        out_pet="pets/${THEME_ID}_pet.webp"
        size_bytes="$(stat -c%s "${src}")"
        if [[ "${ext}" == "webp" && "${size_bytes}" -le 512000 ]]; then
            echo "  [pet]   ${fname} -> ${out_pet} (direct copy, $((size_bytes / 1024)) KB)"
            cp "${src}" "${THEME_DIR}/${out_pet}"
        else
            echo "  [pet]   ${fname} -> ${out_pet} (optimized transparent WebP)"
            magick "${src}" -coalesce -background none -resize 384x512\> \
                -define webp:lossless=false -quality 78 -loop 0 "${THEME_DIR}/${out_pet}"
        fi
        DEFAULT_PET="${out_pet}"
        continue
    fi

    # C. Video clips -> 1920x1080 24fps animated WebP wallpaper
    if [[ "${ext}" == "mp4" || "${ext}" == "mkv" || "${ext}" == "webm" ]]; then
        out_name="$(printf '%02d_%s.webp' "${wp_index}" "${stem#??_}")"
        wp_index=$((wp_index + 1))
        echo "  [anim]  ${fname} -> wallpapers/${out_name} (1920x1080 24fps WebP)"
        ffmpeg -y -loglevel error -i "${src}" \
            -vf "fps=24,scale=1920:1080:force_original_aspect_ratio=increase,crop=1920:1080" \
            -c:v libwebp_anim -lossless 0 -compression_level 4 -q:v 74 -loop 0 \
            "${THEME_DIR}/wallpapers/${out_name}"
        continue
    fi

    # D. Animated WebP / GIF panoramic wallpapers
    if [[ "${ext}" == "webp" || "${ext}" == "gif" ]]; then
        frames="$(identify -format '%n\n' "${src}" 2>/dev/null | head -n 1 || echo 1)"
        out_name="${stem}.webp"
        if [[ "${frames}" -gt 1 ]]; then
            echo "  [anim]  ${fname} (${frames}f) -> wallpapers/${out_name} (1920x1080 24fps WebP)"
            tmpd="$(mktemp -d)"
            magick "${src}" -coalesce "${tmpd}/frame_%04d.png"
            ffmpeg -y -loglevel error -framerate 24 -i "${tmpd}/frame_%04d.png" \
                -vf "scale=1920:1080:force_original_aspect_ratio=increase,crop=1920:1080" \
                -c:v libwebp_anim -lossless 0 -compression_level 4 -q:v 74 -loop 0 \
                "${THEME_DIR}/wallpapers/${out_name}"
            rm -rf "${tmpd}"
            continue
        fi
    fi

    # E. Static panoramic wallpapers -> 3840x2160 progressive JPG (q=92)
    if [[ "${ext}" == "jpg" || "${ext}" == "jpeg" || "${ext}" == "png" || "${ext}" == "webp" ]]; then
        if [[ "${stem}" =~ ^[0-9]{2}_ ]]; then
            out_name="${stem}.jpg"
        else
            out_name="$(printf '%02d_%s.jpg' "${wp_index}" "${stem}")"
        fi
        wp_index=$((wp_index + 1))
        echo "  [4K]    ${fname} -> wallpapers/${out_name} (3840x2160 JPG q=92)"
        magick "${src}" -auto-orient -resize 3840x2160^ -gravity center -extent 3840x2160 \
            -strip -interlace Plane -quality 92 "${THEME_DIR}/wallpapers/${out_name}"
        if [[ -z "${DEFAULT_WALLPAPER}" ]]; then
            DEFAULT_WALLPAPER="wallpapers/${out_name}"
        fi
    fi
done < <(find "${SOURCE_DIR}" -maxdepth 1 -type f -print0 | sort -z)

if [[ -z "${DEFAULT_WALLPAPER}" ]]; then
    first_wp="$(find "${THEME_DIR}/wallpapers" -maxdepth 1 -type f | sort | head -n 1 || true)"
    if [[ -z "${first_wp}" ]]; then
        echo "Error: no wallpaper assets were produced in ${THEME_DIR}/wallpapers/" >&2
        exit 1
    fi
    DEFAULT_WALLPAPER="wallpapers/$(basename "${first_wp}")"
fi

# 2. Generate parameterized folder icon template if missing.
if [[ ! -f "${THEME_DIR}/icons/folder.svg.tpl" ]]; then
    cat > "${THEME_DIR}/icons/folder.svg.tpl" <<'EOF'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="64" height="64">
  <defs>
    <linearGradient id="folderBody" x1="0%" y1="0%" x2="0%" y2="100%">
      <stop offset="0%" stop-color="{{ primary }}" stop-opacity="0.96"/>
      <stop offset="100%" stop-color="{{ primary }}" stop-opacity="0.72"/>
    </linearGradient>
    <linearGradient id="folderBack" x1="0%" y1="0%" x2="100%" y2="100%">
      <stop offset="0%" stop-color="{{ surface_container }}" stop-opacity="1"/>
      <stop offset="100%" stop-color="{{ primary }}" stop-opacity="0.48"/>
    </linearGradient>
  </defs>
  <path d="M6 16c0-3.3 2.7-6 6-6h13.5c1.9 0 3.7.9 4.8 2.4l2.7 3.6H52c3.3 0 6 2.7 6 6v28c0 3.3-2.7 6-6 6H12c-3.3 0-6-2.7-6-6V16z" fill="url(#folderBack)"/>
  <rect x="6" y="21" width="52" height="35" rx="6" fill="url(#folderBody)"/>
  <rect x="10" y="22.5" width="44" height="1.5" rx="0.75" fill="#ffffff" fill-opacity="0.32"/>
</svg>
EOF
fi

# 3. Generate strict schema v2 manifest.json.
SHADER_FIELD=""
first_frag="$(find "${THEME_DIR}/shaders" -maxdepth 1 -type f -name '*.frag' | sort | head -n 1 || true)"
if [[ -n "${first_frag}" ]]; then
    SHADER_FIELD=",\n    \"screen_shader\": \"shaders/$(basename "${first_frag}")\""
fi

FETCH_BLOCK=""
if [[ -n "${FETCH_ASSET}" ]]; then
    FETCH_BLOCK=",\n  \"fetch\": {\n    \"asset\": \"${FETCH_ASSET}\",\n    \"loop_mode\": \"once_or_loop\"\n  }"
fi

PET_BLOCK=""
if [[ -n "${DEFAULT_PET}" ]]; then
    PET_BLOCK=",\n  \"default_pet\": \"${DEFAULT_PET}\""
fi

printf '{\n  "schema_version": 2,\n  "id": "%s",\n  "name": "%s",\n  "author": "cesarsoriano-dev",\n  "version": "1.0.0",\n  "mode": "%s",\n  "color_strategy": "oklch_apca",\n  "default_wallpaper": "%s",\n  "palette_overrides": {\n    "seed": "%s",\n    "primary": "%s"\n  },\n  "geometry": {\n    "rounding": 16,\n    "border_size": 2,\n    "gaps_in": 6,\n    "gaps_out": 12\n  },\n  "physics": {\n    "bezier": [0.05, 0.9, 0.1, 1.05],\n    "duration_ms": 350\n  },\n  "effects": {\n    "blur_enabled": true,\n    "blur_size": 8,\n    "blur_passes": 3%b\n  }%b%b,\n  "widgets": {\n    "surface_style": "luminous_glass",\n    "gauge_style": "radial_arc",\n    "default_quote": "%s",\n    "accent_glow": "subtle"\n  }\n}\n' \
    "${THEME_ID}" "${THEME_NAME}" "${THEME_MODE}" "${DEFAULT_WALLPAPER}" \
    "${HEX_SEED}" "${HEX_SEED}" "${SHADER_FIELD}" "${FETCH_BLOCK}" "${PET_BLOCK}" \
    "${DEFAULT_QUOTE}" \
    > "${THEME_DIR}/manifest.json"

# 4. Enforce supply-chain quotas (< 45 MiB uncompressed, < 50 files) before build.
TOTAL_BYTES="$(du -sb "${THEME_DIR}" | cut -f1)"
TOTAL_MB="$((TOTAL_BYTES / 1024 / 1024))"
FILE_COUNT="$(find "${THEME_DIR}" -type f ! -name '*.aether.tar.zst' ! -name '*.sha256' | wc -l)"
echo "[aether] Quota check: ${TOTAL_MB} MB (${TOTAL_BYTES} bytes) across ${FILE_COUNT} files (limit: 50 MiB / 50 files)"
if [[ "${TOTAL_BYTES}" -gt $((45 * 1024 * 1024)) || "${FILE_COUNT}" -ge 50 ]]; then
    echo "Error: theme exceeds recommended assembly budget (< 45 MiB and < 50 files)" >&2
    exit 1
fi

# 5. Validate manifest and compile .aether.tar.zst package.
echo "[aether] Validating manifest..."
"${AETHERCTL_BIN}" validate "${THEME_DIR}/manifest.json"

echo "[aether] Building verified bundle..."
"${AETHERCTL_BIN}" theme build "${THEME_DIR}"

echo "[aether] Done! Theme '${THEME_ID}' assembled and packaged cleanly."
