#!/usr/bin/env bash
set -euo pipefail

export LC_ALL=C
export TZ=UTC

usage() {
  echo "Usage:" >&2
  echo "  $0 --src-dir <dir> --out-dir <dir> --name <base-name> [--epoch <unix>]" >&2
  echo "  $0 --verify <out-dir>" >&2
  exit 2
}

SRC_DIR=""
OUT_DIR=""
ARCHIVE_NAME=""
EPOCH="${SOURCE_DATE_EPOCH:-}"
VERIFY_DIR=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --src-dir)
      SRC_DIR="${2:-}"
      shift 2
      ;;
    --out-dir)
      OUT_DIR="${2:-}"
      shift 2
      ;;
    --name)
      ARCHIVE_NAME="${2:-}"
      shift 2
      ;;
    --epoch)
      EPOCH="${2:-}"
      shift 2
      ;;
    --verify)
      VERIFY_DIR="${2:-}"
      shift 2
      ;;
    *)
      usage
      ;;
  esac
done

if [[ -n "${VERIFY_DIR}" ]]; then
  if [[ ! -f "${VERIFY_DIR}/SHA256SUMS" ]]; then
    echo "Missing SHA256SUMS in ${VERIFY_DIR}" >&2
    exit 1
  fi
  (cd "${VERIFY_DIR}" && sha256sum -c SHA256SUMS)
  exit 0
fi

if [[ -z "${SRC_DIR}" || -z "${OUT_DIR}" || -z "${ARCHIVE_NAME}" ]]; then
  usage
fi

if [[ ! -d "${SRC_DIR}" ]]; then
  echo "Source directory not found: ${SRC_DIR}" >&2
  exit 1
fi

if [[ -z "${EPOCH}" ]]; then
  if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    EPOCH="$(git log -1 --format=%ct)"
  else
    EPOCH="0"
  fi
fi

mkdir -p "${OUT_DIR}"
ARCHIVE_FILE="${ARCHIVE_NAME}.tar.gz"
ARCHIVE_PATH="${OUT_DIR}/${ARCHIVE_FILE}"
TMP_ARCHIVE="${ARCHIVE_PATH}.tmp.$$"
trap 'rm -f "${TMP_ARCHIVE}"' EXIT

tar \
  --sort=name \
  --mtime="@${EPOCH}" \
  --owner=0 \
  --group=0 \
  --numeric-owner \
  --format=gnu \
  -cf - \
  -C "${SRC_DIR}" . | gzip -n -9 > "${TMP_ARCHIVE}"

mv -f "${TMP_ARCHIVE}" "${ARCHIVE_PATH}"
(cd "${OUT_DIR}" && sha256sum "${ARCHIVE_FILE}" > SHA256SUMS)
cat "${OUT_DIR}/SHA256SUMS"
