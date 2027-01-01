#!/usr/bin/env bash

AETHER_RELEASE_REPO="cesarsoriano-dev/Aether-engine"
AETHER_RELEASE_DEFAULT_TAG="v0.1.0"
AETHER_THEMES_RELEASE_TAG="themes-v1"
AETHER_THEMES_ARCHIVE="aether-themes-v1.tar.zst"
AETHER_THEMES_SHA256="5944b6850997f9b9b8f1dd9b589c3ccd1da95e9b37701ded4cb1fbdff7062b8c"
declare -ga _AETHER_PREBUILT_TMP_DIRS=()

prebuilt_cleanup_tmp_dirs() {
    local dir
    for dir in "${_AETHER_PREBUILT_TMP_DIRS[@]}"; do
        if [[ -n "${dir}" && -d "${dir}" ]]; then
            rm -rf -- "${dir}"
        fi
    done
    _AETHER_PREBUILT_TMP_DIRS=()
}

prebuilt_release_urls() {
    local tag="${1:-${AETHER_RELEASE_DEFAULT_TAG}}"
    local ext="${2:-tar.zst}"
    local base archive
    if [[ "${tag}" == "latest" ]]; then
        base="https://github.com/${AETHER_RELEASE_REPO}/releases/latest/download"
        archive="aether-engine-latest-x86_64-linux-gnu.${ext}"
    else
        base="https://github.com/${AETHER_RELEASE_REPO}/releases/download/${tag}"
        archive="aether-engine-${tag}-x86_64-linux-gnu.${ext}"
    fi
    printf '%s|%s|%s\n' "${archive}" "${base}/${archive}" "${base}/SHA256SUMS"
}

prebuilt_select_archive_ext() {
    if command -v zstd >/dev/null 2>&1; then
        printf 'tar.zst\n'
    else
        printf 'tar.gz\n'
    fi
}

prebuilt_extract_archive() {
    local archive_path="${1}"
    local dest_dir="${2}"
    mkdir -p -- "${dest_dir}"
    if [[ "${archive_path}" == *.tar.zst ]]; then
        zstd -d -c -- "${archive_path}" | tar -xf - -C "${dest_dir}"
    else
        tar -xzf "${archive_path}" -C "${dest_dir}"
    fi
}

themes_release_urls() {
    local tag="${1:-${AETHER_THEMES_RELEASE_TAG}}"
    local archive="aether-${tag}.tar.zst"
    local base="https://github.com/${AETHER_RELEASE_REPO}/releases/download/${tag}"
    printf '%s|%s|%s\n' "${archive}" "${base}/${archive}" "${base}/${archive}.sha256"
}

prebuilt_verify_sha256sums() {
    local sums_file="${1}"
    local archive_path="${2}"
    local archive_name
    archive_name="$(basename -- "${archive_path}")"

    if [[ ! -r "${sums_file}" || ! -r "${archive_path}" ]]; then
        printf 'error: missing SHA256SUMS or archive for verification\n' >&2
        return 1
    fi

    local expected_line
    expected_line="$(grep -F "  ${archive_name}" "${sums_file}" || true)"
    if [[ -z "${expected_line}" ]]; then
        expected_line="$(grep -F " ${archive_name}" "${sums_file}" || true)"
    fi
    if [[ -z "${expected_line}" ]]; then
        printf 'error: archive %s not listed in SHA256SUMS\n' "${archive_name}" >&2
        return 1
    fi

    local sums_dir
    sums_dir="$(dirname -- "${archive_path}")"
    (
        cd -- "${sums_dir}"
        printf '%s\n' "${expected_line}" | sha256sum -c -
    )
}

download_and_verify_prebuilt_release() {
    local tag="${1:-${AETHER_RELEASE_DEFAULT_TAG}}"
    local dest_dir="${2}"
    local dry_run="${3:-0}"
    local ext
    ext="$(prebuilt_select_archive_ext)"

    local meta archive archive_url sums_url
    meta="$(prebuilt_release_urls "${tag}" "${ext}")"
    IFS='|' read -r archive archive_url sums_url <<< "${meta}"

    if [[ "${dry_run}" -eq 1 ]]; then
        printf '[dry-run] prebuilt archive: %s\n' "${archive_url}"
        printf '[dry-run] checksum file:    %s\n' "${sums_url}"
        printf '[dry-run] verify step:      sha256sum -c (strict, inside private mktemp -d before extract)\n'
        printf '[dry-run] extract target:   %s\n' "${dest_dir}"
        return 0
    fi

    if ! command -v curl >/dev/null 2>&1; then
        printf 'error: curl is required to download prebuilt release binaries\n' >&2
        return 1
    fi
    if ! command -v sha256sum >/dev/null 2>&1; then
        printf 'error: sha256sum is required to verify release integrity\n' >&2
        return 1
    fi

    local tmp_dir
    tmp_dir="$(mktemp -d)"
    _AETHER_PREBUILT_TMP_DIRS+=("${tmp_dir}")
    trap 'prebuilt_cleanup_tmp_dirs' RETURN

    curl --fail --show-error --silent --location --proto '=https' --tlsv1.2 \
        -o "${tmp_dir}/${archive}" "${archive_url}"
    curl --fail --show-error --silent --location --proto '=https' --tlsv1.2 \
        -o "${tmp_dir}/SHA256SUMS" "${sums_url}"
    prebuilt_verify_sha256sums "${tmp_dir}/SHA256SUMS" "${tmp_dir}/${archive}"

    prebuilt_extract_archive "${tmp_dir}/${archive}" "${dest_dir}"
    prebuilt_cleanup_tmp_dirs
    trap - RETURN
}

install_prebuilt_release_binaries() {
    local tag="${1:-${AETHER_RELEASE_DEFAULT_TAG}}"
    local bin_dir="${2:-${HOME}/.local/bin}"
    local dry_run="${3:-0}"
    local ext
    ext="$(prebuilt_select_archive_ext)"

    local meta archive archive_url sums_url
    meta="$(prebuilt_release_urls "${tag}" "${ext}")"
    IFS='|' read -r archive archive_url sums_url <<< "${meta}"

    if [[ "${dry_run}" -eq 1 ]]; then
        printf '\n=== Prebuilt Binary Plan (SHA-256 Verified) ===\n'
        printf '  Release tag:            %s\n' "${tag}"
        printf '  Archive URL:            %s\n' "${archive_url}"
        printf '  SHA256SUMS URL:         %s\n' "${sums_url}"
        printf '  Verify command:         sha256sum -c (inside private mktemp -d before extraction)\n'
        printf '  Target binaries:        %s/aetherd, %s/aetherctl\n' "${bin_dir}" "${bin_dir}"
        if [[ "${ext}" == "tar.gz" ]]; then
            printf '  Compression fallback:   zstd absent; using .tar.gz\n'
        fi
        return 0
    fi

    if ! command -v curl >/dev/null 2>&1 || ! command -v sha256sum >/dev/null 2>&1; then
        printf 'error: curl and sha256sum are required for --prebuilt installation\n' >&2
        return 1
    fi

    local tmp_dir
    tmp_dir="$(mktemp -d)"
    _AETHER_PREBUILT_TMP_DIRS+=("${tmp_dir}")
    trap 'prebuilt_cleanup_tmp_dirs' RETURN

    curl --fail --show-error --silent --location --proto '=https' --tlsv1.2 \
        -o "${tmp_dir}/${archive}" "${archive_url}"
    curl --fail --show-error --silent --location --proto '=https' --tlsv1.2 \
        -o "${tmp_dir}/SHA256SUMS" "${sums_url}"
    prebuilt_verify_sha256sums "${tmp_dir}/SHA256SUMS" "${tmp_dir}/${archive}"

    local extract_dir="${tmp_dir}/extract"
    prebuilt_extract_archive "${tmp_dir}/${archive}" "${extract_dir}"

    local src_d="${extract_dir}/bin/aetherd"
    local src_ctl="${extract_dir}/bin/aetherctl"
    [[ -x "${src_d}" && -x "${src_ctl}" ]] || {
        src_d="${extract_dir}/aetherd"
        src_ctl="${extract_dir}/aetherctl"
    }
    if [[ ! -f "${src_d}" || ! -f "${src_ctl}" ]]; then
        printf 'error: extracted archive is missing aetherd or aetherctl\n' >&2
        return 1
    fi

    mkdir -p -- "${bin_dir}"
    actions_install_file_atomic "${src_d}" "${bin_dir}/aetherd" 0755
    actions_install_file_atomic "${src_ctl}" "${bin_dir}/aetherctl" 0755
    prebuilt_cleanup_tmp_dirs
    trap - RETURN
}

download_and_verify_themes_release() {
    local tag="${1:-${AETHER_THEMES_RELEASE_TAG}}"
    local dest_parent_dir="${2}"
    local dry_run="${3:-0}"

    local meta archive archive_url sha_url
    meta="$(themes_release_urls "${tag}")"
    IFS='|' read -r archive archive_url sha_url <<< "${meta}"

    if [[ "${dry_run}" -eq 1 ]]; then
        printf '[dry-run] download %s\n[dry-run] verify %s\n[dry-run] extract to %s/themes\n' \
            "${archive_url}" "${sha_url}" "${dest_parent_dir}"
        return 0
    fi

    if ! command -v curl >/dev/null 2>&1; then
        printf 'error: curl is required to download theme pack %s\n' "${tag}" >&2
        return 1
    fi
    if ! command -v sha256sum >/dev/null 2>&1; then
        printf 'error: sha256sum is required to verify theme pack integrity\n' >&2
        return 1
    fi
    if ! command -v zstd >/dev/null 2>&1; then
        printf 'error: zstd is required to extract %s\n' "${archive}" >&2
        return 1
    fi

    local tmp_dir
    tmp_dir="$(mktemp -d)"
    trap 'rm -rf -- "${tmp_dir}"' RETURN

    curl -fSL --progress-bar -o "${tmp_dir}/${archive}" "${archive_url}"
    curl -fsSL -o "${tmp_dir}/${archive}.sha256" "${sha_url}"
    prebuilt_verify_sha256sums "${tmp_dir}/${archive}.sha256" "${tmp_dir}/${archive}"

    if [[ "${tag}" == "${AETHER_THEMES_RELEASE_TAG}" ]]; then
        local actual_sha
        actual_sha="$(sha256sum -- "${tmp_dir}/${archive}" | awk '{print $1}')"
        if [[ "${actual_sha}" != "${AETHER_THEMES_SHA256}" ]]; then
            printf 'error: theme pack SHA-256 mismatch (expected %s, got %s)\n' \
                "${AETHER_THEMES_SHA256}" "${actual_sha}" >&2
            return 1
        fi
    fi

    mkdir -p -- "${dest_parent_dir}"
    zstd -d -c -- "${tmp_dir}/${archive}" | tar -xf - -C "${dest_parent_dir}"
}
