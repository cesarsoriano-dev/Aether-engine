#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 2 ]]; then
    printf 'Usage: %s <version> <SHA256SUMS>\n' "$0" >&2
    exit 2
fi

VERSION="${1#v}"
SUMS_FILE="$2"
SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
PKGBUILD_BIN="${SCRIPT_DIR}/PKGBUILD-bin"
SRCINFO_OUT="${SCRIPT_DIR}/.SRCINFO"
ARCHIVE_NAME="aether-engine-v${VERSION}-x86_64-linux-gnu.tar.zst"

if [[ ! -f "${SUMS_FILE}" ]]; then
    printf 'Error: SHA256SUMS file not found: %s\n' "${SUMS_FILE}" >&2
    exit 1
fi

SHA256="$(awk -v name="${ARCHIVE_NAME}" '$2 == name || $2 == "*" name { print $1; exit }' "${SUMS_FILE}")"
if [[ ! "${SHA256}" =~ ^[0-9a-fA-F]{64}$ ]]; then
    printf 'Error: valid SHA256 for %s not found in %s\n' "${ARCHIVE_NAME}" "${SUMS_FILE}" >&2
    exit 1
fi

sed -i "s/^pkgver=.*/pkgver=${VERSION}/" "${PKGBUILD_BIN}"
sed -i "s/^sha256sums=.*/sha256sums=('${SHA256,,}')/" "${PKGBUILD_BIN}"

if command -v makepkg >/dev/null 2>&1; then
    (cd -- "${SCRIPT_DIR}" && makepkg --printsrcinfo -p PKGBUILD-bin > "${SRCINFO_OUT}")
    printf 'Updated %s and %s for v%s\n' "${PKGBUILD_BIN}" "${SRCINFO_OUT}" "${VERSION}"
else
    printf 'Updated %s for v%s (makepkg not found; .SRCINFO skipped)\n' "${PKGBUILD_BIN}" "${VERSION}"
fi
