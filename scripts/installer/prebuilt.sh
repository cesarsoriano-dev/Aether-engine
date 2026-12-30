#!/usr/bin/env bash

AETHER_RELEASE_REPO="cesarsoriano-dev/Aether-engine"
AETHER_RELEASE_DEFAULT_TAG="v0.1.0"
AETHER_THEMES_RELEASE_TAG="themes-v1"
AETHER_THEMES_ARCHIVE="aether-themes-v1.tar.zst"
AETHER_THEMES_SHA256="5944b6850997f9b9b8f1dd9b589c3ccd1da95e9b37701ded4cb1fbdff7062b8c"

prebuilt_release_urls() {
    local tag="${1:-${AETHER_RELEASE_DEFAULT_TAG}}"
    local archive="aether-engine-${tag}-x86_64-linux-gnu.tar.zst"
    local base="https://github.com/${AETHER_RELEASE_REPO}/releases/download/${tag}"
    printf '%s|%s|%s\n' "${archive}" "${base}/${archive}" "${base}/SHA256SUMS"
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

    local meta archive archive_url sums_url
    meta="$(prebuilt_release_urls "${tag}")"
    IFS='|' read -r archive archive_url sums_url <<< "${meta}"

    if [[ "${dry_run}" -eq 1 ]]; then
        printf '[dry-run] download %s\n[dry-run] verify %s\n[dry-run] extract to %s\n' \
            "${archive_url}" "${sums_url}" "${dest_dir}"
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
    if ! command -v zstd >/dev/null 2>&1; then
        printf 'error: zstd is required to extract %s\n' "${archive}" >&2
        return 1
    fi

    local tmp_dir
    tmp_dir="$(mktemp -d)"
    trap 'rm -rf -- "${tmp_dir}"' RETURN

    curl -fsSL -o "${tmp_dir}/${archive}" "${archive_url}"
    curl -fsSL -o "${tmp_dir}/SHA256SUMS" "${sums_url}"
    prebuilt_verify_sha256sums "${tmp_dir}/SHA256SUMS" "${tmp_dir}/${archive}"

    mkdir -p -- "${dest_dir}"
    zstd -d -c -- "${tmp_dir}/${archive}" | tar -xf - -C "${dest_dir}"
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
