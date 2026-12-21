#!/usr/bin/env bash
set -euo pipefail

usage() {
    cat >&2 <<'EOF'
Usage:
  ./scripts/assemble-theme.sh <source_dir> <theme_id> <theme_name> <dark|light> <hex_seed> [default_quote] [options]

Options:
  --pixel-art                  Preserve hard pixel edges (-filter Point / flags=neighbor)
  --secondary <#RRGGBB>        Optional hybrid secondary palette color
  --tertiary <#RRGGBB>         Optional hybrid tertiary palette color
  --harmony <mode>             analogous|complementary|triadic|split_complementary|monochrome
  --sign-key <path>            Optional Ed25519 private seed file to sign the built bundle
EOF
}

if [[ $# -lt 5 ]]; then
    usage
    exit 1
fi

SOURCE_DIR="$1"
THEME_ID="$2"
THEME_NAME="$3"
THEME_MODE="$4"
HEX_SEED="$5"
shift 5

DEFAULT_QUOTE="Sigue avanzando."
if [[ $# -gt 0 && "${1}" != --* ]]; then
    DEFAULT_QUOTE="$1"
    shift
fi

PIXEL_ART=0
SECONDARY_HEX=""
TERTIARY_HEX=""
HARMONY=""
SIGN_KEY_PATH=""

while [[ $# -gt 0 ]]; do
    case "$1" in
        --pixel-art)
            PIXEL_ART=1
            shift
            ;;
        --secondary)
            SECONDARY_HEX="${2:-}"
            shift 2
            ;;
        --tertiary)
            TERTIARY_HEX="${2:-}"
            shift 2
            ;;
        --harmony)
            HARMONY="${2:-}"
            shift 2
            ;;
        --sign-key)
            SIGN_KEY_PATH="${2:-}"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "Error: unknown option '$1'" >&2
            usage
            exit 1
            ;;
    esac
done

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
if [[ -n "${SECONDARY_HEX}" && ! "${SECONDARY_HEX}" =~ ^#[0-9a-fA-F]{6}$ ]]; then
    echo "Error: --secondary must be #RRGGBB (got '${SECONDARY_HEX}')" >&2
    exit 1
fi
if [[ -n "${TERTIARY_HEX}" && ! "${TERTIARY_HEX}" =~ ^#[0-9a-fA-F]{6}$ ]]; then
    echo "Error: --tertiary must be #RRGGBB (got '${TERTIARY_HEX}')" >&2
    exit 1
fi
if [[ -n "${HARMONY}" ]]; then
    case "${HARMONY}" in
        analogous|complementary|triadic|split_complementary|monochrome) ;;
        *)
            echo "Error: invalid --harmony '${HARMONY}'" >&2
            exit 1
            ;;
    esac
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

if [[ "${PIXEL_ART}" -eq 0 && -f "${THEME_DIR}/manifest.json" ]]; then
    if grep -qi '"pixel_art"' "${THEME_DIR}/manifest.json"; then
        PIXEL_ART=1
    fi
fi

MAGICK_FILTER_ARGS=()
FFMPEG_SCALE_FLAGS=""
if [[ "${PIXEL_ART}" -eq 1 ]]; then
    MAGICK_FILTER_ARGS=(-filter Point)
    FFMPEG_SCALE_FLAGS=":flags=neighbor"
fi

echo "[aether] Assembling theme v2 '${THEME_ID}' (${THEME_NAME}, ${THEME_MODE}, ${HEX_SEED}, pixel_art=${PIXEL_ART})..."
mkdir -p "${THEME_DIR}"/{wallpapers,animated,pets,fetch,icons,shaders}

DEFAULT_WALLPAPER=""
DEFAULT_PET=""
FETCH_ASSET=""
wp_index=1
anim_index=1

while IFS= read -r -d '' src; do
    fname="$(basename "${src}")"
    lower="$(printf '%s' "${fname}" | tr '[:upper:]' '[:lower:]')"
    ext="${lower##*.}"
    stem="${fname%.*}"

    if [[ "${lower}" == *fetch* || "${lower}" == *logo* ]]; then
        echo "  [fetch] ${fname} -> fetch/${THEME_ID}_fetch.webp (400x400)"
        magick "${src}" -coalesce -background none "${MAGICK_FILTER_ARGS[@]}" \
            -resize 400x400 -gravity center -extent 400x400 \
            -define webp:lossless=false -quality 82 -loop 0 "${THEME_DIR}/fetch/${THEME_ID}_fetch.webp"
        FETCH_ASSET="fetch/${THEME_ID}_fetch.webp"
        continue
    fi

    if [[ "${lower}" == *pet* || "${lower}" == *mascota* ]]; then
        out_pet="pets/${THEME_ID}_pet.webp"
        size_bytes="$(stat -c%s "${src}")"
        if [[ "${ext}" == "webp" && "${size_bytes}" -le 512000 ]]; then
            echo "  [pet]   ${fname} -> ${out_pet} (direct copy, $((size_bytes / 1024)) KB)"
            cp "${src}" "${THEME_DIR}/${out_pet}"
        else
            echo "  [pet]   ${fname} -> ${out_pet} (optimized transparent WebP)"
            magick "${src}" -coalesce -background none "${MAGICK_FILTER_ARGS[@]}" \
                -resize 384x512\> -define webp:lossless=false -quality 78 -loop 0 \
                "${THEME_DIR}/${out_pet}"
        fi
        DEFAULT_PET="${out_pet}"
        continue
    fi

    if [[ "${ext}" == "mp4" || "${ext}" == "mkv" || "${ext}" == "webm" ]]; then
        out_name="$(printf '%02d_%s.webm' "${anim_index}" "${stem#??_}")"
        anim_index=$((anim_index + 1))
        echo "  [vp9]   ${fname} -> animated/${out_name} (1080p30 VP9)"
        ffmpeg -y -loglevel error -i "${src}" -an \
            -vf "fps=30,scale=1920:1080:force_original_aspect_ratio=increase${FFMPEG_SCALE_FLAGS},crop=1920:1080" \
            -c:v libvpx-vp9 -crf 30 -b:v 0 -row-mt 1 -deadline good -cpu-used 2 -pix_fmt yuv420p \
            "${THEME_DIR}/animated/${out_name}"
        continue
    fi

    if [[ "${ext}" == "webp" || "${ext}" == "gif" ]]; then
        frames="$(identify -format '%n\n' "${src}" 2>/dev/null | head -n 1 || echo 1)"
        if [[ "${frames}" -gt 1 ]]; then
            tmpd="$(mktemp -d)"
            trap 'rm -rf "${tmpd}"' EXIT
            magick "${src}" -coalesce "${tmpd}/frame_%04d.png"
            if [[ "${PIXEL_ART}" -eq 1 ]]; then
                out_name="$(printf '%02d_%s.webp' "${anim_index}" "${stem#??_}")"
                anim_index=$((anim_index + 1))
                echo "  [pxl]   ${fname} (${frames}f) -> animated/${out_name} (1080p neighbor WebP)"
                ffmpeg -y -loglevel error -framerate 24 -i "${tmpd}/frame_%04d.png" \
                    -vf "scale=1920:1080:force_original_aspect_ratio=increase:flags=neighbor,crop=1920:1080" \
                    -c:v libwebp_anim -lossless 0 -compression_level 4 -q:v 80 -loop 0 \
                    "${THEME_DIR}/animated/${out_name}"
            else
                out_name="$(printf '%02d_%s.webm' "${anim_index}" "${stem#??_}")"
                anim_index=$((anim_index + 1))
                echo "  [vp9]   ${fname} (${frames}f) -> animated/${out_name} (1080p30 VP9)"
                ffmpeg -y -loglevel error -framerate 30 -i "${tmpd}/frame_%04d.png" -an \
                    -vf "scale=1920:1080:force_original_aspect_ratio=increase,crop=1920:1080" \
                    -c:v libvpx-vp9 -crf 30 -b:v 0 -row-mt 1 -deadline good -cpu-used 2 -pix_fmt yuv420p \
                    "${THEME_DIR}/animated/${out_name}"
            fi
            rm -rf "${tmpd}"
            trap - EXIT
            continue
        fi
    fi

    if [[ "${ext}" == "jpg" || "${ext}" == "jpeg" || "${ext}" == "png" || "${ext}" == "webp" ]]; then
        if [[ "${stem}" =~ ^[0-9]{2}_ ]]; then
            out_name="${stem}.webp"
        else
            out_name="$(printf '%02d_%s.webp' "${wp_index}" "${stem}")"
        fi
        wp_index=$((wp_index + 1))
        echo "  [wp]    ${fname} -> wallpapers/${out_name} (2560x1440 WebP)"
        magick "${src}" -auto-orient "${MAGICK_FILTER_ARGS[@]}" \
            -resize 2560x1440^ -gravity center -extent 2560x1440 \
            -strip -quality 88 "${THEME_DIR}/wallpapers/${out_name}"
        if [[ -z "${DEFAULT_WALLPAPER}" ]]; then
            DEFAULT_WALLPAPER="wallpapers/${out_name}"
        fi
    fi
done < <(find "${SOURCE_DIR}" -maxdepth 1 -type f -print0 | sort -z)

if [[ -z "${DEFAULT_WALLPAPER}" ]]; then
    first_wp="$(find "${THEME_DIR}/wallpapers" -maxdepth 1 -type f | sort | head -n 1 || true)"
    if [[ -z "${first_wp}" ]]; then
        first_anim="$(find "${THEME_DIR}/animated" -maxdepth 1 -type f | sort | head -n 1 || true)"
        if [[ -z "${first_anim}" ]]; then
            echo "Error: no wallpaper or animated assets were produced in ${THEME_DIR}" >&2
            exit 1
        fi
        DEFAULT_WALLPAPER="animated/$(basename "${first_anim}")"
    else
        DEFAULT_WALLPAPER="wallpapers/$(basename "${first_wp}")"
    fi
fi

if [[ ! -f "${THEME_DIR}/preview.webp" && -f "${THEME_DIR}/${DEFAULT_WALLPAPER}" ]]; then
    cover_ext="$(printf '%s' "${DEFAULT_WALLPAPER##*.}" | tr '[:upper:]' '[:lower:]')"
    echo "  [prev]  ${DEFAULT_WALLPAPER} -> preview.webp (1600x900)"
    if [[ "${cover_ext}" == "webm" || "${cover_ext}" == "mp4" || "${cover_ext}" == "mkv" ]]; then
        ffmpeg -y -loglevel error -i "${THEME_DIR}/${DEFAULT_WALLPAPER}" -frames:v 1 \
            -vf "scale=1600:900:force_original_aspect_ratio=increase${FFMPEG_SCALE_FLAGS},crop=1600:900" \
            -c:v libwebp -quality 82 "${THEME_DIR}/preview.webp"
    else
        magick "${THEME_DIR}/${DEFAULT_WALLPAPER}[0]" "${MAGICK_FILTER_ARGS[@]}" \
            -resize 1600x900^ -gravity center -extent 1600x900 \
            -strip -quality 82 "${THEME_DIR}/preview.webp"
    fi
fi

compile_dual_cursors() {
    local cursor_dir="${THEME_DIR}/cursor"
    if [[ -d "${SOURCE_DIR}/cursor" && ! -d "${cursor_dir}" ]]; then
        cp -R "${SOURCE_DIR}/cursor" "${cursor_dir}"
    fi
    if [[ ! -d "${cursor_dir}" ]]; then
        return 0
    fi

    if [[ -f "${cursor_dir}/src/manifest.hl" ]]; then
        if command -v hyprcursor-util >/dev/null 2>&1; then
            echo "  [cur]   Compiling Hyprcursor .hlc bundle..."
            local tmp_hlc
            tmp_hlc="$(mktemp -d)"
            hyprcursor-util --create "${cursor_dir}/src" --output "${tmp_hlc}"
            mkdir -p "${cursor_dir}/hyprcursors"
            find "${tmp_hlc}" -type f -name '*.hlc' -exec cp {} "${cursor_dir}/hyprcursors/" \;
            find "${tmp_hlc}" -maxdepth 2 -type f -name 'manifest.hl' -exec cp {} "${cursor_dir}/manifest.hl" \;
            rm -rf "${tmp_hlc}"
        else
            echo "  [warn]  hyprcursor-util not found; skipping Hyprcursor .hlc build" >&2
        fi
    fi

    local svg_count
    svg_count="$(find "${cursor_dir}" -maxdepth 2 -type f -name '*.svg' | wc -l)"
    if [[ "${svg_count}" -gt 0 && ! -d "${cursor_dir}/cursors" ]]; then
        if command -v xcursorgen >/dev/null 2>&1 && (command -v rsvg-convert >/dev/null 2>&1 || command -v magick >/dev/null 2>&1); then
            echo "  [cur]   Compiling XCursor fallback bundle..."
            mkdir -p "${cursor_dir}/cursors"
            local tmp_xcur
            tmp_xcur="$(mktemp -d)"
            while IFS= read -r -d '' svg; do
                local base
                base="$(basename "${svg}" .svg)"
                if command -v rsvg-convert >/dev/null 2>&1; then
                    rsvg-convert -w 24 -h 24 -o "${tmp_xcur}/${base}.png" "${svg}"
                else
                    magick -background none "${svg}" -resize 24x24 "${tmp_xcur}/${base}.png"
                fi
                printf '24 2 2 %s\n' "${tmp_xcur}/${base}.png" > "${tmp_xcur}/${base}.cfg"
                xcursorgen "${tmp_xcur}/${base}.cfg" "${cursor_dir}/cursors/${base}"
            done < <(find "${cursor_dir}" -maxdepth 2 -type f -name '*.svg' -print0 | sort -z)
            if [[ ! -f "${cursor_dir}/index.theme" ]]; then
                printf '[Icon Theme]\nName=%s\nComment=Aether Engine dual-compiled cursor\n' "${THEME_ID}" > "${cursor_dir}/index.theme"
            fi
            rm -rf "${tmp_xcur}"
        else
            echo "  [warn]  xcursorgen or SVG rasterizer unavailable; skipping static XCursor compilation" >&2
        fi
    fi
}

compile_dual_cursors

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

PALETTE_EXTRAS=""
if [[ -n "${SECONDARY_HEX}" ]]; then
    PALETTE_EXTRAS="${PALETTE_EXTRAS},\n    \"secondary\": \"${SECONDARY_HEX}\""
fi
if [[ -n "${TERTIARY_HEX}" ]]; then
    PALETTE_EXTRAS="${PALETTE_EXTRAS},\n    \"tertiary\": \"${TERTIARY_HEX}\""
fi
if [[ -n "${HARMONY}" ]]; then
    PALETTE_EXTRAS="${PALETTE_EXTRAS},\n    \"harmony\": \"${HARMONY}\""
fi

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

CURSOR_BLOCK=""
if [[ -d "${THEME_DIR}/cursor" ]]; then
    CURSOR_BLOCK=",\n  \"default_cursor\": \"${THEME_ID}\""
fi

printf '{\n  "schema_version": 2,\n  "id": "%s",\n  "name": "%s",\n  "author": "cesarsoriano-dev",\n  "version": "1.0.0",\n  "mode": "%s",\n  "color_strategy": "oklch_apca",\n  "default_wallpaper": "%s",\n  "palette_overrides": {\n    "seed": "%s",\n    "primary": "%s"%b\n  },\n  "geometry": {\n    "rounding": 16,\n    "border_size": 2,\n    "gaps_in": 6,\n    "gaps_out": 12\n  },\n  "physics": {\n    "bezier": [0.05, 0.9, 0.1, 1.05],\n    "duration_ms": 350\n  },\n  "effects": {\n    "blur_enabled": true,\n    "blur_size": 8,\n    "blur_passes": 3%b\n  }%b%b%b,\n  "widgets": {\n    "surface_style": "luminous_glass",\n    "gauge_style": "radial_arc",\n    "default_quote": "%s",\n    "accent_glow": "subtle"\n  }\n}\n' \
    "${THEME_ID}" "${THEME_NAME}" "${THEME_MODE}" "${DEFAULT_WALLPAPER}" \
    "${HEX_SEED}" "${HEX_SEED}" "${PALETTE_EXTRAS}" "${SHADER_FIELD}" \
    "${FETCH_BLOCK}" "${PET_BLOCK}" "${CURSOR_BLOCK}" "${DEFAULT_QUOTE}" \
    > "${THEME_DIR}/manifest.json"

MAX_THEME_BYTES=$((50 * 1024 * 1024))
MAX_THEME_FILES=50
MAX_THEME_LABEL="50 MiB / 50 files"
if [[ "${THEME_ID}" == "prog-prism" ]]; then
    MAX_THEME_BYTES=$((64 * 1024 * 1024))
    MAX_THEME_FILES=64
    MAX_THEME_LABEL="64 MiB / 64 files (prog-prism exception)"
fi

TOTAL_BYTES="$(du -sb "${THEME_DIR}" | cut -f1)"
TOTAL_MB="$((TOTAL_BYTES / 1024 / 1024))"
FILE_COUNT="$(find "${THEME_DIR}" -type f ! -name '*.aether.tar.zst' ! -name '*.sha256' ! -name '*.sig' ! -path '*/cursor/src/*' ! -path '*/cursor/xcursor-src/*' | wc -l)"
echo "[aether] Quota check: ${TOTAL_MB} MB (${TOTAL_BYTES} bytes) across ${FILE_COUNT} files (limit: ${MAX_THEME_LABEL})"
if [[ "${TOTAL_BYTES}" -gt "${MAX_THEME_BYTES}" || "${FILE_COUNT}" -gt "${MAX_THEME_FILES}" ]]; then
    echo "Error: theme exceeds supply-chain quota (${MAX_THEME_LABEL})" >&2
    exit 1
fi

echo "[aether] Validating manifest and auditing APCA / symlinks / quotas..."
"${AETHERCTL_BIN}" validate "${THEME_DIR}/manifest.json"
"${AETHERCTL_BIN}" theme audit "${THEME_DIR}"

echo "[aether] Building verified bundle..."
BUILD_ARGS=("${THEME_DIR}")
if [[ -n "${SIGN_KEY_PATH}" ]]; then
    BUILD_ARGS+=(--sign-key "${SIGN_KEY_PATH}")
fi
"${AETHERCTL_BIN}" theme build "${BUILD_ARGS[@]}"

echo "[aether] Done! Theme '${THEME_ID}' assembled and packaged cleanly."
