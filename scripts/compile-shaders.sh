#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/.." && pwd)"
SHADER_DIR="${REPO_ROOT}/shell/shaders"
TMP_DIR=""
STAGED_QSB=""

cleanup() {
    if [[ -n "${STAGED_QSB}" && -f "${STAGED_QSB}" ]]; then
        rm -f -- "${STAGED_QSB}"
    fi
    if [[ -n "${TMP_DIR}" && -d "${TMP_DIR}" ]]; then
        rm -rf -- "${TMP_DIR}"
    fi
}

usage() {
    printf 'Usage: %s [--check]\n' "$(basename -- "$0")" >&2
}

find_qsb() {
    if [[ -n "${QSB:-}" ]]; then
        if [[ -x "${QSB}" ]]; then
            printf '%s\n' "${QSB}"
            return 0
        fi
        printf 'Error: QSB=%s is not executable.\n' "${QSB}" >&2
        return 1
    fi
    if [[ -x /usr/lib/qt6/bin/qsb ]]; then
        printf '/usr/lib/qt6/bin/qsb\n'
        return 0
    fi
    if command -v qsb >/dev/null 2>&1; then
        command -v qsb
        return 0
    fi
    printf 'Error: Qt6 qsb tool not found (checked /usr/lib/qt6/bin/qsb and PATH).\n' >&2
    return 1
}

compile_one() {
    local qsb_bin="$1"
    local frag_path="$2"
    local out_path="$3"

    "${qsb_bin}" --qt6 -o "${out_path}" "${frag_path}"
    if [[ ! -s "${out_path}" ]]; then
        printf 'Error: empty qsb output for %s\n' "${frag_path}" >&2
        return 1
    fi
}

main() {
    local mode="build"
    if [[ $# -gt 1 ]]; then
        usage
        return 2
    fi
    if [[ $# -eq 1 ]]; then
        case "$1" in
            --check)
                mode="check"
                ;;
            -h|--help)
                usage
                return 0
                ;;
            *)
                usage
                return 2
                ;;
        esac
    fi

    if [[ ! -d "${SHADER_DIR}" ]]; then
        printf 'Error: shader directory not found: %s\n' "${SHADER_DIR}" >&2
        return 1
    fi

    local qsb_bin
    qsb_bin="$(find_qsb)"

    trap cleanup EXIT
    if [[ "${mode}" == "check" ]]; then
        TMP_DIR="$(mktemp -d)"
    fi

    local count=0
    local matched=0
    while IFS= read -r -d '' frag_path; do
        local rel_path="${frag_path#"${REPO_ROOT}/"}"
        local committed_qsb="${frag_path}.qsb"
        if [[ "${mode}" == "check" ]]; then
            local check_out="${TMP_DIR}/$(basename -- "${frag_path}").qsb"
            compile_one "${qsb_bin}" "${frag_path}" "${check_out}"
            if [[ ! -s "${committed_qsb}" ]]; then
                printf 'Error: missing or empty committed shader binary: %s\n' "${rel_path}.qsb" >&2
                return 1
            fi
            if cmp -s -- "${check_out}" "${committed_qsb}"; then
                matched=$((matched + 1))
            fi
        else
            STAGED_QSB="${committed_qsb}.tmp.$$"
            compile_one "${qsb_bin}" "${frag_path}" "${STAGED_QSB}"
            mv -f -- "${STAGED_QSB}" "${committed_qsb}"
            STAGED_QSB=""
        fi
        count=$((count + 1))
    done < <(find "${SHADER_DIR}" -type f -name '*.frag' -print0 | sort -z)

    if [[ "${count}" -eq 0 ]]; then
        printf 'Error: no .frag shaders found under %s\n' "${SHADER_DIR}" >&2
        return 1
    fi

    if [[ "${mode}" == "check" ]]; then
        printf 'SHADERS_CHECK_OK: verified=%d byte_identical=%d qsb=%s\n' "${count}" "${matched}" "${qsb_bin}"
    else
        printf 'SHADERS_COMPILED_OK: compiled=%d qsb=%s\n' "${count}" "${qsb_bin}"
    fi
}

main "$@"
