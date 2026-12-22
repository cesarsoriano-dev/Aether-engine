#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/.." && pwd)"

MODE="dry-run"
THEMES_DIR="${REPO_ROOT}/themes"
REGISTRY_PATH="${THEMES_DIR}/registry.json"
DIST_DIR="${REPO_ROOT}/dist/themes"
REMOTE=""
STAGING_DIR="${HOME}/aether-assets-master"
SIGN_KEY="${AETHER_SIGNING_KEY:-}"
PUBKEY=""
PUBKEY_FILE=""
PUBLISH_GH_RELEASE=""
PUBLISH_R2=""
RELEASE_BASE_URL=""
AETHERCTL_BIN=""
declare -a SELECTED_THEMES=()

TMP_WORK=""
cleanup() {
    if [[ -n "${TMP_WORK}" && -d "${TMP_WORK}" ]]; then
        rm -rf "${TMP_WORK}"
    fi
}
trap cleanup EXIT

usage() {
    cat <<'EOF'
Usage: scripts/sync-drive-themes.sh [OPTIONS]

Synchronize, audit, package, sign, verify, and publish Aether Engine theme bundles
(.aether.tar.zst + .sha256 + optional Ed25519 .sig) and update themes/registry.json atomically.

Modes:
  --dry-run                    Validate, audit quotas, and preview actions without mutating files (default)
  --apply                      Execute sync, build, sign, verify, atomic registry update, and optional publish

Options:
  --themes-dir <dir>           Theme catalog directory (default: <repo>/themes)
  --theme <id>                 Process only the given theme ID (repeatable)
  --dist-dir <dir>             Output directory for built .aether.tar.zst bundles (default: <repo>/dist/themes)
  --registry <path>            Registry JSON path to update atomically (default: <themes-dir>/registry.json)
  --remote <rclone:path>       Optional rclone remote (e.g. gdrive:aether-themes) to sync into --staging-dir
  --staging-dir <dir>          Local staging mirror for rclone sync (default: ~/aether-assets-master)
  --sign-key <path>            Ed25519 private seed file for aetherctl theme build/sign (or env AETHER_SIGNING_KEY)
  --pubkey <hex|b64>           Ed25519 public key for aetherctl theme verify
  --pubkey-file <path>         Ed25519 public key file for aetherctl theme verify
  --release-base-url <url>     Optional base URL prefix for bundle download_url metadata in registry.json
  --publish-gh-release <tag>   Upload built bundles/checksums/signatures + registry.json via gh release upload
  --publish-r2 <rclone:path>   Copy built bundles/checksums/signatures + registry.json to R2/S3 via rclone copy
  --aetherctl <path>           Explicit path to aetherctl binary
  -h, --help                   Show this help message
EOF
}

log() {
    printf '[sync-drive-themes] %s\n' "$*"
}

warn() {
    printf '[sync-drive-themes] WARN: %s\n' "$*" >&2
}

die() {
    printf '[sync-drive-themes] ERROR: %s\n' "$*" >&2
    exit 1
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --dry-run)
            MODE="dry-run"
            shift
            ;;
        --apply)
            MODE="apply"
            shift
            ;;
        --themes-dir)
            [[ $# -ge 2 ]] || die "--themes-dir requires an argument"
            THEMES_DIR="$2"
            shift 2
            ;;
        --theme)
            [[ $# -ge 2 ]] || die "--theme requires an argument"
            SELECTED_THEMES+=("$2")
            shift 2
            ;;
        --dist-dir)
            [[ $# -ge 2 ]] || die "--dist-dir requires an argument"
            DIST_DIR="$2"
            shift 2
            ;;
        --registry)
            [[ $# -ge 2 ]] || die "--registry requires an argument"
            REGISTRY_PATH="$2"
            shift 2
            ;;
        --remote)
            [[ $# -ge 2 ]] || die "--remote requires an argument"
            REMOTE="$2"
            shift 2
            ;;
        --staging-dir)
            [[ $# -ge 2 ]] || die "--staging-dir requires an argument"
            STAGING_DIR="$2"
            shift 2
            ;;
        --sign-key)
            [[ $# -ge 2 ]] || die "--sign-key requires an argument"
            SIGN_KEY="$2"
            shift 2
            ;;
        --pubkey)
            [[ $# -ge 2 ]] || die "--pubkey requires an argument"
            PUBKEY="$2"
            shift 2
            ;;
        --pubkey-file)
            [[ $# -ge 2 ]] || die "--pubkey-file requires an argument"
            PUBKEY_FILE="$2"
            shift 2
            ;;
        --release-base-url)
            [[ $# -ge 2 ]] || die "--release-base-url requires an argument"
            RELEASE_BASE_URL="${2%/}"
            shift 2
            ;;
        --publish-gh-release)
            [[ $# -ge 2 ]] || die "--publish-gh-release requires a release tag"
            PUBLISH_GH_RELEASE="$2"
            shift 2
            ;;
        --publish-r2)
            [[ $# -ge 2 ]] || die "--publish-r2 requires an rclone destination"
            PUBLISH_R2="$2"
            shift 2
            ;;
        --aetherctl)
            [[ $# -ge 2 ]] || die "--aetherctl requires a binary path"
            AETHERCTL_BIN="$2"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            die "Unknown option: $1 (use --help)"
            ;;
    esac
done

if [[ "${REGISTRY_PATH}" == "${REPO_ROOT}/themes/registry.json" && "${THEMES_DIR}" != "${REPO_ROOT}/themes" ]]; then
    REGISTRY_PATH="${THEMES_DIR}/registry.json"
fi

resolve_aetherctl() {
    if [[ -n "${AETHERCTL_BIN}" ]]; then
        [[ -x "${AETHERCTL_BIN}" ]] || die "Specified aetherctl is not executable: ${AETHERCTL_BIN}"
        return 0
    fi
    if [[ -x "${REPO_ROOT}/target/release/aetherctl" ]]; then
        AETHERCTL_BIN="${REPO_ROOT}/target/release/aetherctl"
        return 0
    fi
    if [[ -x "${REPO_ROOT}/target/debug/aetherctl" ]]; then
        AETHERCTL_BIN="${REPO_ROOT}/target/debug/aetherctl"
        return 0
    fi
    if command -v aetherctl >/dev/null 2>&1; then
        AETHERCTL_BIN="$(command -v aetherctl)"
        return 0
    fi
    die "aetherctl binary not found (build with 'cargo build --release --workspace' or pass --aetherctl)"
}

theme_quota_limits() {
    local theme_id="$1"
    if [[ "${theme_id}" == "prog-prism" ]]; then
        printf '%s %s %s\n' $((64 * 1024 * 1024)) 64 "64 MiB / 64 files (prog-prism exception)"
    else
        printf '%s %s %s\n' $((50 * 1024 * 1024)) 50 "50 MiB / 50 files"
    fi
}

check_theme_quota() {
    local theme_dir="$1"
    local theme_id="$2"
    local max_bytes max_files label
    read -r max_bytes max_files label <<<"$(theme_quota_limits "${theme_id}")"

    local total_bytes file_count
    total_bytes="$(find "${theme_dir}" -type f \
        ! -name '*.aether.tar.zst' ! -name '*.sha256' ! -name '*.sig' \
        ! -path '*/cursor/src/*' ! -path '*/cursor/xcursor-src/*' \
        -printf '%s\n' | awk '{sum += $1} END {print sum + 0}')"
    file_count="$(find "${theme_dir}" -type f \
        ! -name '*.aether.tar.zst' ! -name '*.sha256' ! -name '*.sig' \
        ! -path '*/cursor/src/*' ! -path '*/cursor/xcursor-src/*' | wc -l | tr -d ' ')"

    if [[ "${total_bytes}" -gt "${max_bytes}" || "${file_count}" -gt "${max_files}" ]]; then
        die "Theme '${theme_id}' exceeds quota (${total_bytes} bytes, ${file_count} files; limit: ${label})"
    fi

    log "Quota OK [${theme_id}]: ${file_count} files, ${total_bytes} bytes (limit: ${label})"
}

discover_themes() {
    local -n out_dirs="$1"
    out_dirs=()
    if [[ ${#SELECTED_THEMES[@]} -gt 0 ]]; then
        local tid
        for tid in "${SELECTED_THEMES[@]}"; do
            local candidate="${THEMES_DIR}/${tid}"
            [[ -f "${candidate}/manifest.json" ]] || die "Theme manifest not found: ${candidate}/manifest.json"
            out_dirs+=("${candidate}")
        done
    else
        local manifest
        while IFS= read -r manifest; do
            out_dirs+=("$(dirname -- "${manifest}")")
        done < <(find "${THEMES_DIR}" -mindepth 2 -maxdepth 2 -name 'manifest.json' | LC_ALL=C sort)
    fi
    [[ ${#out_dirs[@]} -gt 0 ]] || die "No themes found under ${THEMES_DIR}"
}

generate_registry_atomic() {
    local themes_dir="$1"
    local registry_path="$2"
    local dist_dir="$3"
    local release_base_url="$4"
    local dry_run_flag="$5"

    command -v python3 >/dev/null 2>&1 || die "python3 is required to render registry.json"

    local rendered_tmp="${TMP_WORK}/registry.json"
    python3 - "${themes_dir}" "${dist_dir}" "${release_base_url}" "${rendered_tmp}" <<'PY'
import json
import os
import sys
from pathlib import Path

themes_dir = Path(sys.argv[1])
dist_dir = Path(sys.argv[2])
release_base_url = sys.argv[3]
out_path = Path(sys.argv[4])

entries = []
for manifest_path in sorted(themes_dir.glob("*/manifest.json")):
    with manifest_path.open("r", encoding="utf-8") as fh:
        data = json.load(fh)
    theme_id = data["id"]
    overrides = data.get("palette_overrides") or {}
    seed_hex = overrides.get("seed") or overrides.get("primary") or "#2dd4bf"
    entry = {
        "id": theme_id,
        "name": data["name"],
        "author": data["author"],
        "version": data["version"],
        "mode": data["mode"],
        "seed_hex": seed_hex,
        "color_strategy": data["color_strategy"],
        "manifest_path": f"themes/{theme_id}/manifest.json",
        "default_wallpaper": data["default_wallpaper"],
        "shaders_auditable_only": True,
    }
    if data.get("default_pet"):
        entry["default_pet"] = data["default_pet"]
    fetch = data.get("fetch")
    if isinstance(fetch, dict) and fetch.get("asset"):
        entry["fetch_asset"] = fetch["asset"]

    archive_file = dist_dir / f"{theme_id}.aether.tar.zst"
    sha_file = dist_dir / f"{theme_id}.aether.tar.zst.sha256"
    b3_file = dist_dir / f"{theme_id}.aether.tar.zst.blake3"
    if release_base_url and archive_file.is_file() and sha_file.is_file():
        sha_hex = sha_file.read_text(encoding="utf-8").strip().split()[0]
        entry["bundle_sha256"] = sha_hex
        if b3_file.is_file():
            entry["bundle_blake3"] = b3_file.read_text(encoding="utf-8").strip().split()[0]
        entry["bundle_bytes"] = archive_file.stat().st_size
        entry["download_url"] = f"{release_base_url}/{archive_file.name}"

    entries.append(entry)

entries.sort(key=lambda item: item["id"])
payload = {
    "registry_version": 1,
    "themes": entries,
}
rendered = json.dumps(payload, indent=2, ensure_ascii=False) + "\n"
out_path.write_text(rendered, encoding="utf-8")
PY

    if [[ "${dry_run_flag}" == "dry-run" ]]; then
        local count
        count="$(python3 -c 'import json,sys; print(len(json.load(open(sys.argv[1]))["themes"]))' "${rendered_tmp}")"
        log "[dry-run] Would write atomic registry (${count} themes) to ${registry_path}"
        return 0
    fi

    mkdir -p -- "$(dirname -- "${registry_path}")"
    local stage_path="${registry_path}.tmp.$$"
    cp -- "${rendered_tmp}" "${stage_path}"
    python3 -c 'import os,sys; fd=os.open(sys.argv[1], os.O_RDONLY); os.fsync(fd); os.close(fd)' "${stage_path}"
    mv -f -- "${stage_path}" "${registry_path}"
    log "Atomically updated registry: ${registry_path}"
}

sync_remote_if_configured() {
    [[ -n "${REMOTE}" ]] || return 0
    command -v rclone >/dev/null 2>&1 || die "rclone is required when --remote is specified"

    if [[ "${MODE}" == "dry-run" ]]; then
        log "[dry-run] Running rclone sync --dry-run '${REMOTE}' '${STAGING_DIR}'"
        rclone sync --dry-run "${REMOTE}" "${STAGING_DIR}"
    else
        mkdir -p -- "${STAGING_DIR}"
        log "Syncing '${REMOTE}' -> '${STAGING_DIR}' via rclone"
        rclone sync "${REMOTE}" "${STAGING_DIR}"
    fi
}

publish_artifacts_if_configured() {
    local -a artifacts=("${REGISTRY_PATH}")
    if [[ -f "${REGISTRY_PATH}.sig" ]]; then
        artifacts+=("${REGISTRY_PATH}.sig")
    fi

    local f
    while IFS= read -r f; do
        artifacts+=("${f}")
    done < <(find "${DIST_DIR}" -maxdepth 1 -type f \( -name '*.aether.tar.zst' -o -name '*.aether.tar.zst.sha256' -o -name '*.aether.tar.zst.sig' \) | LC_ALL=C sort)

    if [[ -n "${PUBLISH_GH_RELEASE}" ]]; then
        command -v gh >/dev/null 2>&1 || die "gh CLI is required for --publish-gh-release"
        if [[ "${MODE}" == "dry-run" ]]; then
            log "[dry-run] Would upload ${#artifacts[@]} artifact(s) to GitHub Release '${PUBLISH_GH_RELEASE}'"
        else
            log "Uploading ${#artifacts[@]} artifact(s) to GitHub Release '${PUBLISH_GH_RELEASE}'"
            gh release upload "${PUBLISH_GH_RELEASE}" "${artifacts[@]}" --clobber
        fi
    fi

    if [[ -n "${PUBLISH_R2}" ]]; then
        command -v rclone >/dev/null 2>&1 || die "rclone is required for --publish-r2"
        if [[ "${MODE}" == "dry-run" ]]; then
            log "[dry-run] Would copy artifacts from '${DIST_DIR}' and '${REGISTRY_PATH}' to '${PUBLISH_R2}'"
        else
            log "Copying artifacts to R2 destination '${PUBLISH_R2}'"
            rclone copy "${DIST_DIR}" "${PUBLISH_R2}"
            rclone copyto "${REGISTRY_PATH}" "${PUBLISH_R2%/}/registry.json"
            if [[ -f "${REGISTRY_PATH}.sig" ]]; then
                rclone copyto "${REGISTRY_PATH}.sig" "${PUBLISH_R2%/}/registry.json.sig"
            fi
        fi
    fi
}

main() {
    TMP_WORK="$(mktemp -d)"
    resolve_aetherctl
    log "Mode=${MODE} | aetherctl=${AETHERCTL_BIN} | themes_dir=${THEMES_DIR}"

    if [[ -n "${SIGN_KEY}" && ! -f "${SIGN_KEY}" ]]; then
        die "Signing key file not found: ${SIGN_KEY}"
    fi
    if [[ -n "${PUBKEY_FILE}" && ! -f "${PUBKEY_FILE}" ]]; then
        die "Public key file not found: ${PUBKEY_FILE}"
    fi

    sync_remote_if_configured

    local -a theme_dirs=()
    discover_themes theme_dirs
    log "Discovered ${#theme_dirs[@]} theme(s)"

    if [[ "${MODE}" == "apply" ]]; then
        mkdir -p -- "${DIST_DIR}"
    fi

    local theme_dir theme_id archive_out sha_file sha_hex
    for theme_dir in "${theme_dirs[@]}"; do
        theme_id="$(basename -- "${theme_dir}")"
        "${AETHERCTL_BIN}" validate "${theme_dir}/manifest.json" >/dev/null
        "${AETHERCTL_BIN}" theme audit "${theme_dir}" >/dev/null
        check_theme_quota "${theme_dir}" "${theme_id}"

        archive_out="${DIST_DIR}/${theme_id}.aether.tar.zst"
        if [[ "${MODE}" == "dry-run" ]]; then
            if [[ -n "${SIGN_KEY}" ]]; then
                log "[dry-run] Would build + Ed25519 sign + verify ${archive_out}"
            else
                log "[dry-run] Would build ${archive_out} (unsigned; pass --sign-key for Ed25519)"
            fi
            continue
        fi

        local -a build_cmd=("${AETHERCTL_BIN}" theme build "${theme_dir}" --output "${archive_out}")
        if [[ -n "${SIGN_KEY}" ]]; then
            build_cmd+=(--sign-key "${SIGN_KEY}")
        fi
        "${build_cmd[@]}"

        if command -v b3sum >/dev/null 2>&1; then
            b3sum --no-names "${archive_out}" > "${archive_out}.blake3"
        fi

        sha_file="${archive_out}.sha256"
        [[ -f "${sha_file}" ]] || die "Expected checksum sidecar missing: ${sha_file}"
        sha_hex="$(awk '{print $1}' "${sha_file}")"

        if [[ -f "${archive_out}.sig" ]]; then
            local -a verify_cmd=("${AETHERCTL_BIN}" theme verify "${archive_out}" --sha256 "${sha_hex}")
            if [[ -n "${PUBKEY}" ]]; then
                verify_cmd+=(--pubkey "${PUBKEY}")
            elif [[ -n "${PUBKEY_FILE}" ]]; then
                verify_cmd+=(--pubkey-file "${PUBKEY_FILE}")
            fi
            "${verify_cmd[@]}"
        else
            warn "Archive ${archive_out} is unsigned (pass --sign-key to enforce Ed25519 verification)"
        fi
    done

    generate_registry_atomic "${THEMES_DIR}" "${REGISTRY_PATH}" "${DIST_DIR}" "${RELEASE_BASE_URL}" "${MODE}"

    if [[ "${MODE}" == "apply" && -n "${SIGN_KEY}" ]]; then
        "${AETHERCTL_BIN}" theme sign "${REGISTRY_PATH}" --key "${SIGN_KEY}"
        local -a reg_verify_cmd=("${AETHERCTL_BIN}" theme verify "${REGISTRY_PATH}")
        if [[ -n "${PUBKEY}" ]]; then
            reg_verify_cmd+=(--pubkey "${PUBKEY}")
        elif [[ -n "${PUBKEY_FILE}" ]]; then
            reg_verify_cmd+=(--pubkey-file "${PUBKEY_FILE}")
        fi
        "${reg_verify_cmd[@]}"
    elif [[ "${MODE}" == "dry-run" && -n "${SIGN_KEY}" ]]; then
        log "[dry-run] Would Ed25519 sign and verify ${REGISTRY_PATH}"
    fi

    publish_artifacts_if_configured
    log "Completed successfully (${#theme_dirs[@]} theme(s), mode=${MODE})."
}

main
