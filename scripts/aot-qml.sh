#!/usr/bin/env bash
set -euo pipefail

SHELL_DIR="shell"
OUT_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/aether/qml-aot"
MODE="compile"
STRICT=0
JSON_OUT=0

while (($# > 0)); do
    case "$1" in
        --shell-dir)
            SHELL_DIR="$2"
            shift 2
            ;;
        --out-dir)
            OUT_DIR="$2"
            shift 2
            ;;
        --check)
            MODE="check"
            shift
            ;;
        --dry-run)
            MODE="dry-run"
            shift
            ;;
        --strict)
            STRICT=1
            shift
            ;;
        --json)
            JSON_OUT=1
            shift
            ;;
        -h|--help)
            cat <<'EOF'
Usage: scripts/aot-qml.sh [options]
  --shell-dir <dir>   Source QML directory (default: shell)
  --out-dir <dir>     Output cache directory (default: $XDG_CACHE_HOME/aether/qml-aot)
  --check             Check Qt6 qmlcachegen availability and QML source count
  --dry-run           List files that would be compiled without writing outputs
  --strict            Exit non-zero if Qt6 qmlcachegen is unavailable or any unit fails
  --json              Emit machine-readable JSON summary
EOF
            exit 0
            ;;
        *)
            printf 'error: unknown argument: %s\n' "$1" >&2
            exit 2
            ;;
    esac
done

detect_qt6_qmlcachegen() {
    local candidates=()
    if [[ -n "${QMLCACHEGEN:-}" ]]; then
        candidates+=("$QMLCACHEGEN")
    fi
    candidates+=(
        "/usr/lib/qt6/qmlcachegen"
        "/usr/lib/qt6/libexec/qmlcachegen"
        "/usr/lib/qt6/bin/qmlcachegen"
        "qmlcachegen-qt6"
        "qmlcachegen"
    )
    local bin version
    for bin in "${candidates[@]}"; do
        if command -v "$bin" >/dev/null 2>&1 || [[ -x "$bin" ]]; then
            version="$("$bin" --version 2>/dev/null || true)"
            if [[ "$version" == *" 6."* ]]; then
                printf '%s\t%s\n' "$bin" "$version"
                return 0
            fi
        fi
    done
    return 1
}

if [[ ! -d "$SHELL_DIR" ]]; then
    printf 'error: shell directory not found: %s\n' "$SHELL_DIR" >&2
    exit 1
fi

mapfile -t QML_FILES < <(find "$SHELL_DIR" -type f \( -name '*.qml' -o -name '*.js' \) | LC_ALL=C sort)
TOTAL="${#QML_FILES[@]}"

COMPILER_INFO=""
if COMPILER_INFO="$(detect_qt6_qmlcachegen)"; then
    COMPILER_BIN="${COMPILER_INFO%%$'\t'*}"
    COMPILER_VER="${COMPILER_INFO#*$'\t'}"
else
    COMPILER_BIN=""
    COMPILER_VER=""
fi

emit_summary() {
    local status="$1"
    local compiled="$2"
    local failed="$3"
    local skipped="$4"
    if ((JSON_OUT == 1)); then
        printf '{"status":"%s","compiler":"%s","version":"%s","shell_dir":"%s","out_dir":"%s","total":%d,"compiled":%d,"failed":%d,"skipped":%d}\n' \
            "$status" "$COMPILER_BIN" "$COMPILER_VER" "$SHELL_DIR" "$OUT_DIR" "$TOTAL" "$compiled" "$failed" "$skipped"
    else
        printf 'qml-aot status=%s compiler=%s total=%d compiled=%d failed=%d skipped=%d\n' \
            "$status" "${COMPILER_BIN:-unavailable}" "$TOTAL" "$compiled" "$failed" "$skipped"
    fi
}

if [[ -z "$COMPILER_BIN" ]]; then
    emit_summary "unavailable" 0 0 "$TOTAL"
    if ((STRICT == 1)); then
        exit 1
    fi
    exit 0
fi

if [[ "$MODE" == "check" ]]; then
    emit_summary "available" 0 0 "$TOTAL"
    exit 0
fi

if [[ "$MODE" == "dry-run" ]]; then
    emit_summary "dry-run" 0 0 "$TOTAL"
    exit 0
fi

mkdir -p "$OUT_DIR"
COMPILED=0
FAILED=0

for src in "${QML_FILES[@]}"; do
    rel="${src#"$SHELL_DIR"/}"
    safe_rel="${rel//\//__}"
    dest="$OUT_DIR/${safe_rel}.cpp"
    tmp="${dest}.tmp.$$"
    if "$COMPILER_BIN" --only-bytecode -I "$SHELL_DIR" --resource-path="/aether/${rel}" -o "$tmp" "$src" >/dev/null 2>&1; then
        mv -f "$tmp" "$dest"
        COMPILED=$((COMPILED + 1))
    else
        rm -f "$tmp"
        FAILED=$((FAILED + 1))
    fi
done

MANIFEST_TMP="$OUT_DIR/aot-manifest.json.tmp.$$"
printf '{"compiler":"%s","version":"%s","shell_dir":"%s","total":%d,"compiled":%d,"failed":%d}\n' \
    "$COMPILER_BIN" "$COMPILER_VER" "$SHELL_DIR" "$TOTAL" "$COMPILED" "$FAILED" > "$MANIFEST_TMP"
mv -f "$MANIFEST_TMP" "$OUT_DIR/aot-manifest.json"

if ((FAILED > 0)); then
    emit_summary "partial" "$COMPILED" "$FAILED" 0
    if ((STRICT == 1)); then
        exit 1
    fi
else
    emit_summary "ok" "$COMPILED" 0 0
fi
