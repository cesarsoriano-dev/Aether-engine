#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/../.." && pwd)"

TMP_ROOT="$(mktemp -d "${TMPDIR:-/tmp}/aether_installer_e2e.XXXXXX")"
cleanup() {
    rm -rf -- "${TMP_ROOT}"
}
trap cleanup EXIT INT TERM

PASS_COUNT=0
FAIL_COUNT=0
TOTAL_COUNT=0

run_test() {
    local name="${1}"
    local fn="${2}"
    TOTAL_COUNT=$((TOTAL_COUNT + 1))
    local out_file="${TMP_ROOT}/out_${TOTAL_COUNT}.log"
    if "${fn}" >"${out_file}" 2>&1; then
        PASS_COUNT=$((PASS_COUNT + 1))
        printf '[PASS] %s\n' "${name}"
    else
        FAIL_COUNT=$((FAIL_COUNT + 1))
        printf '[FAIL] %s\n' "${name}"
        sed 's/^/       /' "${out_file}" >&2 || true
    fi
}

setup_mock_repo() {
    local mock_repo="${1}"
    mkdir -p \
        "${mock_repo}/target/release" \
        "${mock_repo}/shell" \
        "${mock_repo}/themes/demo-theme" \
        "${mock_repo}/systemd"

    printf '#!/usr/bin/env bash\necho mock-aetherd\n' > "${mock_repo}/target/release/aetherd"
    printf '#!/usr/bin/env bash\necho mock-aetherctl\n' > "${mock_repo}/target/release/aetherctl"
    chmod +x "${mock_repo}/target/release/aetherd" "${mock_repo}/target/release/aetherctl"
    printf 'import QtQuick\nItem {}\n' > "${mock_repo}/shell/shell.qml"
    printf '{"id":"demo-theme","name":"Demo Theme"}\n' > "${mock_repo}/themes/demo-theme/manifest.json"
    printf '# mock binds\n' > "${mock_repo}/systemd/hyprland-aether-binds.conf"
}

load_installer_modules() {
    # shellcheck disable=SC1091
    source "${REPO_ROOT}/scripts/installer/i18n.sh"
    # shellcheck disable=SC1091
    source "${REPO_ROOT}/scripts/installer/preflight.sh"
    # shellcheck disable=SC1091
    source "${REPO_ROOT}/scripts/installer/ui.sh"
    # shellcheck disable=SC1091
    source "${REPO_ROOT}/scripts/installer/detect.sh"
    # shellcheck disable=SC1091
    source "${REPO_ROOT}/scripts/installer/compositor.sh"
    # shellcheck disable=SC1091
    source "${REPO_ROOT}/scripts/installer/deps.sh"
    # shellcheck disable=SC1091
    source "${REPO_ROOT}/scripts/installer/backup.sh"
    # shellcheck disable=SC1091
    source "${REPO_ROOT}/scripts/installer/prebuilt.sh"
    # shellcheck disable=SC1091
    source "${REPO_ROOT}/scripts/installer/actions.sh"
}

test_syntax_bash_n() {
    bash -n "${REPO_ROOT}/install.sh" "${REPO_ROOT}/scripts/installer/"*.sh
}

test_no_hardcoded_user_path() {
    local forbidden="/home/""lesorius"
    if grep -rn -- "${forbidden}" "${REPO_ROOT}/install.sh" "${REPO_ROOT}/scripts/installer/"; then
        echo "Found hardcoded personal home path"
        return 1
    fi
    return 0
}

test_i18n_parity_6_locales() {
    (
        # shellcheck disable=SC1091
        source "${REPO_ROOT}/scripts/installer/i18n.sh"
        local missing=0 lang k
        for lang in es en ru de zh ja; do
            declare -n tbl="I18N_${lang^^}"
            for k in "${!I18N_EN[@]}"; do
                if [[ -z "${tbl[$k]:-}" ]]; then
                    echo "Missing key '${k}' in locale '${lang}'"
                    missing=$((missing + 1))
                fi
            done
            for k in "${!tbl[@]}"; do
                if [[ -z "${I18N_EN[$k]:-}" ]]; then
                    echo "Extra key '${k}' in locale '${lang}' not in EN"
                    missing=$((missing + 1))
                fi
            done
        done
        local ref_missing=0
        while IFS= read -r k; do
            [[ -z "${k}" ]] && continue
            if [[ -z "${I18N_EN[$k]:-}" ]]; then
                echo "Referenced key '${k}' missing in I18N_EN"
                ref_missing=$((ref_missing + 1))
            fi
        done < <(
            grep -hoE 'i18n_tf? ["'\'']?[a-z0-9_]+["'\'']?' \
                "${REPO_ROOT}/install.sh" \
                "${REPO_ROOT}/scripts/installer/ui.sh" \
                "${REPO_ROOT}/scripts/installer/preflight.sh" \
                "${REPO_ROOT}/scripts/installer/detect.sh" \
                "${REPO_ROOT}/scripts/installer/compositor.sh" \
                "${REPO_ROOT}/scripts/installer/deps.sh" \
                "${REPO_ROOT}/scripts/installer/backup.sh" \
                "${REPO_ROOT}/scripts/installer/actions.sh" \
                | sed -E 's/i18n_tf? ["'\'']?([a-z0-9_]+)["'\'']?/\1/' \
                | sort -u
        )
        (( missing == 0 && ref_missing == 0 ))
    )
}

test_cli_help_all_6_langs() {
    local lang out
    for lang in es en ru de zh ja; do
        out="$("${REPO_ROOT}/install.sh" --lang "${lang}" --help < /dev/null)"
        [[ -n "${out}" ]] || return 1
    done
}

test_cli_invalid_lang_fails() {
    if "${REPO_ROOT}/install.sh" --lang invalid --no-color < /dev/null >/dev/null 2>&1; then
        echo "Expected non-zero exit for --lang invalid"
        return 1
    fi
    return 0
}

test_cli_version_and_dryrun_nocolor() {
    local ver out
    ver="$("${REPO_ROOT}/install.sh" --version < /dev/null)"
    [[ "${ver}" == *"Aether Engine"* ]] || return 1

    out="$("${REPO_ROOT}/install.sh" --lang en --no-color --dry-run < /dev/null)"
    [[ -n "${out}" ]] || return 1
    if printf '%s' "${out}" | grep -q $'\033'; then
        echo "Found ANSI escape sequences in --no-color output"
        return 1
    fi
}

test_tty_ascii_degradation() {
    local out
    out="$(TERM=linux LC_ALL=C "${REPO_ROOT}/install.sh" --lang en --dry-run < /dev/null)"
    [[ -n "${out}" ]] || return 1
    if printf '%s' "${out}" | grep -q '╭'; then
        echo "Expected ASCII box borders under TERM=linux LC_ALL=C"
        return 1
    fi
}

test_sim_nixos_declarative() {
    local nix_os="${TMP_ROOT}/os-release-nixos"
    printf 'ID=nixos\nPRETTY_NAME="NixOS 25.05"\n' > "${nix_os}"
    (
        export HOME="${TMP_ROOT}/nix_home"
        export XDG_CONFIG_HOME="${HOME}/.config"
        export XDG_DATA_HOME="${HOME}/.local/share"
        export XDG_STATE_HOME="${HOME}/.local/state"
        export AETHER_TEST_OS_RELEASE="${nix_os}"
        export AETHER_INSTALLER_SKIP_SYSTEMD=1
        export AETHER_INSTALLER_SKIP_DOCTOR=1
        export AETHER_INSTALLER_SKIP_CARGO_BUILD=1
        mkdir -p "${HOME}"
        load_installer_modules
        OPT_DRY_RUN=1
        OPT_YES=1
        OPT_NO_COLOR=1
        ui_detect_capabilities 1
        i18n_set_lang en
        detect_environment_all
        [[ "${IS_NIXOS}" -eq 1 ]] || return 1
        [[ "${AETHER_PKG_HELPER}" == "nix" ]] || return 1

        local mock_repo="${TMP_ROOT}/nix_repo"
        setup_mock_repo "${mock_repo}"
        local out
        out="$(action_install "${mock_repo}" 1 < /dev/null)"
        [[ "${out}" == *"flake.nix"* || "${out}" == *"nix profile install"* ]] || return 1
    )
}

test_sim_aur_helper_missing() {
    local arch_os="${TMP_ROOT}/os-release-arch"
    printf 'ID=arch\nPRETTY_NAME="Arch Linux"\n' > "${arch_os}"
    (
        export AETHER_TEST_OS_RELEASE="${arch_os}"
        export AETHER_TEST_NO_AUR_HELPER=1
        load_installer_modules
        i18n_set_lang en
        detect_environment_all
        [[ "${AETHER_DISTRO_ID}" == "arch" ]] || return 1
        [[ "${AUR_HELPER_MISSING}" -eq 1 ]] || return 1
        [[ "${AETHER_PKG_HELPER}" == "pacman" || "${AETHER_PKG_HELPER}" == "none" ]] || return 1
    )
}

test_sim_tty_session() {
    (
        export WAYLAND_DISPLAY=""
        export DISPLAY=""
        load_installer_modules
        detect_session_tty
        [[ "${IS_TTY}" -eq 1 ]] || return 1
    )
}

test_compositor_passive_detection() {
    (
        load_installer_modules
        i18n_set_lang en

        HYPRLAND_INSTANCE_SIGNATURE="test-sig" NIRI_SOCKET="" SWAYSOCK="" I3SOCK="" compositor_detect_active
        [[ "${AETHER_DETECTED_COMPOSITOR_ID}" == "hyprland" ]] || return 1

        HYPRLAND_INSTANCE_SIGNATURE="" NIRI_SOCKET="/tmp/niri.sock" SWAYSOCK="" I3SOCK="" compositor_detect_active
        [[ "${AETHER_DETECTED_COMPOSITOR_ID}" == "niri" ]] || return 1

        HYPRLAND_INSTANCE_SIGNATURE="" NIRI_SOCKET="" SWAYSOCK="/tmp/sway.sock" I3SOCK="" compositor_detect_active
        [[ "${AETHER_DETECTED_COMPOSITOR_ID}" == "sway" ]] || return 1

        HYPRLAND_INSTANCE_SIGNATURE="" NIRI_SOCKET="" SWAYSOCK="" I3SOCK="" XDG_CURRENT_DESKTOP="river" compositor_detect_active
        [[ "${AETHER_DETECTED_COMPOSITOR_ID}" == "river" ]] || return 1

        HYPRLAND_INSTANCE_SIGNATURE="" NIRI_SOCKET="" SWAYSOCK="" I3SOCK="" XDG_CURRENT_DESKTOP="labwc" compositor_detect_active
        [[ "${AETHER_DETECTED_COMPOSITOR_ID}" == "labwc" ]] || return 1

        HYPRLAND_INSTANCE_SIGNATURE="" NIRI_SOCKET="" SWAYSOCK="" I3SOCK="" XDG_CURRENT_DESKTOP="MangoWC" compositor_detect_active
        [[ "${AETHER_DETECTED_COMPOSITOR_ID}" == "mangowc" ]] || return 1

        HYPRLAND_INSTANCE_SIGNATURE="" NIRI_SOCKET="" SWAYSOCK="" I3SOCK="/tmp/i3.sock" XDG_CURRENT_DESKTOP="" DESKTOP_SESSION="" compositor_detect_active
        [[ "${AETHER_DETECTED_COMPOSITOR_ID}" == "i3" ]] || return 1

        HYPRLAND_INSTANCE_SIGNATURE="" NIRI_SOCKET="" SWAYSOCK="" I3SOCK="" XDG_CURRENT_DESKTOP="" DESKTOP_SESSION="" WAYLAND_DISPLAY="" DISPLAY="" IS_TTY=1 compositor_detect_active
        [[ "${AETHER_DETECTED_COMPOSITOR_ID}" == "base" ]] || return 1
    )
}

test_themes_release_helper() {
    (
        load_installer_modules
        local meta archive url sha_url
        meta="$(themes_release_urls "themes-v1")"
        IFS='|' read -r archive url sha_url <<< "${meta}"
        [[ "${archive}" == "aether-themes-v1.tar.zst" ]] || return 1
        [[ "${url}" == *"/releases/download/themes-v1/aether-themes-v1.tar.zst" ]] || return 1
        [[ "${sha_url}" == *".tar.zst.sha256" ]] || return 1
        local dry_out
        dry_out="$(download_and_verify_themes_release "themes-v1" "${TMP_ROOT}/themes_dry" 1)"
        [[ "${dry_out}" == *"[dry-run] download"* ]] || return 1
        [[ ! -e "${TMP_ROOT}/themes_dry" ]] || return 1
    )
}

test_dryrun_zero_writes() {
    local dry_home="${TMP_ROOT}/dry_home"
    local mock_repo="${TMP_ROOT}/dry_repo"
    mkdir -p "${dry_home}"
    setup_mock_repo "${mock_repo}"
    (
        export HOME="${dry_home}"
        export XDG_CONFIG_HOME="${dry_home}/.config"
        export XDG_DATA_HOME="${dry_home}/.local/share"
        export XDG_STATE_HOME="${dry_home}/.local/state"
        export AETHER_INSTALLER_SKIP_SYSTEMD=1
        export AETHER_INSTALLER_SKIP_DOCTOR=1
        export AETHER_INSTALLER_SKIP_CARGO_BUILD=1
        load_installer_modules
        OPT_DRY_RUN=1
        OPT_YES=1
        OPT_NO_COLOR=1
        ui_detect_capabilities 1
        i18n_set_lang es
        AETHER_DETECTED_THEMES_COUNT=1
        AETHER_SELECTED_COMPOSITOR="hyprland"
        AETHER_SELECTED_PROFILE="recommended"
        action_install "${mock_repo}" 1 < /dev/null >/dev/null
    )
    local created_count
    created_count="$(find "${dry_home}" -mindepth 1 | wc -l)"
    [[ "${created_count}" -eq 0 ]] || {
        echo "Dry-run created ${created_count} paths under ${dry_home}"
        return 1
    }
}

SHARED_HOME="${TMP_ROOT}/e2e_home"
SHARED_REPO="${TMP_ROOT}/e2e_repo"
SHARED_ORIG_HYPR="${SHARED_HOME}/.config/hypr/hyprland.conf"
SHARED_ORIG_CONTENT=$'# original hyprland config\nmonitor=,preferred,auto,1\n'
SHARED_SNAP_FILE="${TMP_ROOT}/shared_snap_id"

test_real_install_and_manifest_json() {
    mkdir -p "${SHARED_HOME}/.config/hypr"
    setup_mock_repo "${SHARED_REPO}"
    printf '%s' "${SHARED_ORIG_CONTENT}" > "${SHARED_ORIG_HYPR}"

    (
        export HOME="${SHARED_HOME}"
        export XDG_CONFIG_HOME="${SHARED_HOME}/.config"
        export XDG_DATA_HOME="${SHARED_HOME}/.local/share"
        export XDG_STATE_HOME="${SHARED_HOME}/.local/state"
        export AETHER_INSTALLER_SKIP_SYSTEMD=1
        export AETHER_INSTALLER_SKIP_DOCTOR=1
        export AETHER_INSTALLER_SKIP_CARGO_BUILD=1
        load_installer_modules
        OPT_DRY_RUN=0
        OPT_YES=1
        OPT_NO_COLOR=1
        ui_detect_capabilities 1
        i18n_set_lang es
        AETHER_DETECTED_THEMES_COUNT=1
        AETHER_SELECTED_COMPOSITOR="hyprland"
        AETHER_SELECTED_PROFILE="recommended"

        action_install "${SHARED_REPO}" 0 < /dev/null >/dev/null
        local snap_id="${AETHER_LAST_SNAPSHOT_ID}"
        [[ -n "${snap_id}" && "${snap_id}" != "dry-run" ]] || return 1
        printf '%s' "${snap_id}" > "${SHARED_SNAP_FILE}"

        local manifest="${XDG_STATE_HOME}/aether/backups/${snap_id}/manifest.json"
        [[ -f "${manifest}" ]] || return 1
        python3 -m json.tool "${manifest}" >/dev/null
        python3 - "${manifest}" <<'PYEOF'
import json, sys
with open(sys.argv[1], encoding="utf-8") as fh:
    data = json.load(fh)
for key in ("schema_version", "timestamp", "backed_up_paths", "created_files"):
    assert key in data, f"Missing key {key}"
assert isinstance(data["backed_up_paths"], list) and len(data["backed_up_paths"]) >= 1
assert isinstance(data["created_files"], list) and len(data["created_files"]) >= 1
PYEOF

        [[ -x "${HOME}/.local/bin/aetherd" ]] || return 1
        [[ -x "${HOME}/.local/bin/aetherctl" ]] || return 1
        [[ -f "${XDG_CONFIG_HOME}/systemd/user/aetherd.service" ]] || return 1
        [[ -f "${XDG_CONFIG_HOME}/systemd/user/aether-shell.service" ]] || return 1
        [[ -f "${XDG_DATA_HOME}/aether/shell/shell.qml" ]] || return 1
        [[ -f "${XDG_DATA_HOME}/aether/themes/demo-theme/manifest.json" ]] || return 1
        local lines
        lines="$(grep -c 'hyprland-aether-binds.conf' "${SHARED_ORIG_HYPR}")"
        [[ "${lines}" -eq 1 ]] || return 1
    )
}

test_idempotency_second_install() {
    (
        export HOME="${SHARED_HOME}"
        export XDG_CONFIG_HOME="${SHARED_HOME}/.config"
        export XDG_DATA_HOME="${SHARED_HOME}/.local/share"
        export XDG_STATE_HOME="${SHARED_HOME}/.local/state"
        export AETHER_INSTALLER_SKIP_SYSTEMD=1
        export AETHER_INSTALLER_SKIP_DOCTOR=1
        export AETHER_INSTALLER_SKIP_CARGO_BUILD=1
        load_installer_modules
        OPT_DRY_RUN=0
        OPT_YES=1
        OPT_NO_COLOR=1
        ui_detect_capabilities 1
        i18n_set_lang es
        AETHER_DETECTED_THEMES_COUNT=1
        AETHER_SELECTED_COMPOSITOR="hyprland"
        AETHER_SELECTED_PROFILE="recommended"

        action_install "${SHARED_REPO}" 0 < /dev/null >/dev/null
        local lines
        lines="$(grep -c 'hyprland-aether-binds.conf' "${SHARED_ORIG_HYPR}")"
        [[ "${lines}" -eq 1 ]] || return 1

        create_backup_snapshot ""
        local snap_a="${AETHER_LAST_SNAPSHOT_ID}"
        create_backup_snapshot ""
        local snap_b="${AETHER_LAST_SNAPSHOT_ID}"
        [[ -n "${snap_a}" && "${snap_a}" == "${snap_b}" ]] || return 1
    )
}

test_action_update_preserves_custom_theme() {
    local custom_dir="${SHARED_HOME}/.local/share/aether/themes/mi-tema-custom"
    mkdir -p "${custom_dir}"
    printf '{"id":"mi-tema-custom","name":"Mi Tema Custom"}\n' > "${custom_dir}/manifest.json"
    printf 'custom-palette-token=oklch(0.7 0.15 240)\n' > "${custom_dir}/custom.txt"

    (
        export HOME="${SHARED_HOME}"
        export XDG_CONFIG_HOME="${SHARED_HOME}/.config"
        export XDG_DATA_HOME="${SHARED_HOME}/.local/share"
        export XDG_STATE_HOME="${SHARED_HOME}/.local/state"
        export AETHER_INSTALLER_SKIP_SYSTEMD=1
        export AETHER_INSTALLER_SKIP_DOCTOR=1
        export AETHER_INSTALLER_SKIP_CARGO_BUILD=1
        load_installer_modules
        OPT_DRY_RUN=0
        OPT_YES=1
        OPT_NO_COLOR=1
        ui_detect_capabilities 1
        i18n_set_lang es
        AETHER_DETECTED_THEMES_COUNT=1
        AETHER_SELECTED_COMPOSITOR="hyprland"
        AETHER_SELECTED_PROFILE="recommended"

        action_update "${SHARED_REPO}" < /dev/null >/dev/null
    )

    [[ -f "${custom_dir}/manifest.json" ]] || return 1
    grep -Fq 'custom-palette-token=oklch(0.7 0.15 240)' "${custom_dir}/custom.txt"
}

test_restore_backup_snapshot_rollback() {
    local snap_id
    snap_id="$(cat "${SHARED_SNAP_FILE}")"
    [[ -n "${snap_id}" ]] || return 1

    (
        export HOME="${SHARED_HOME}"
        export XDG_CONFIG_HOME="${SHARED_HOME}/.config"
        export XDG_DATA_HOME="${SHARED_HOME}/.local/share"
        export XDG_STATE_HOME="${SHARED_HOME}/.local/state"
        load_installer_modules
        OPT_DRY_RUN=0
        restore_backup_snapshot "${snap_id}"
    )

    local actual_hypr
    actual_hypr="$(cat "${SHARED_ORIG_HYPR}")"
    [[ "${actual_hypr}" == "${SHARED_ORIG_CONTENT%$'\n'}" ]] || {
        echo "Restored hyprland.conf mismatch"
        return 1
    }
    [[ ! -e "${SHARED_HOME}/.local/bin/aetherd" ]] || return 1
    [[ ! -e "${SHARED_HOME}/.local/bin/aetherctl" ]] || return 1
    [[ ! -e "${SHARED_HOME}/.config/systemd/user/aetherd.service" ]] || return 1
    [[ ! -e "${SHARED_HOME}/.config/systemd/user/aether-shell.service" ]] || return 1
    [[ ! -e "${SHARED_HOME}/.local/share/aether/shell" ]] || return 1
    [[ ! -e "${SHARED_HOME}/.local/share/aether/themes" ]] || return 1
}

run_test "01. Syntax check (bash -n)" test_syntax_bash_n
run_test "02. Zero hardcoded personal home paths" test_no_hardcoded_user_path
run_test "03. i18n parity across 6 locales + referenced keys" test_i18n_parity_6_locales
run_test "04. CLI --help succeeds for all 6 languages" test_cli_help_all_6_langs
run_test "05. CLI --lang invalid fails cleanly" test_cli_invalid_lang_fails
run_test "06. CLI --version and --no-color --dry-run" test_cli_version_and_dryrun_nocolor
run_test "07. TERM=linux LC_ALL=C ASCII degradation" test_tty_ascii_degradation
run_test "08. Simulation IS_NIXOS=1 declarative flake.nix flow" test_sim_nixos_declarative
run_test "09. Simulation AUR_HELPER_MISSING=1 on Arch" test_sim_aur_helper_missing
run_test "10. Simulation IS_TTY=1 session detection" test_sim_tty_session
run_test "11. Passive compositor detection (hyprland/niri/sway/river/labwc/mangowc/i3/base)" test_compositor_passive_detection
run_test "11b. Themes Release themes-v1 helper & dry-run" test_themes_release_helper
run_test "12. --dry-run writes 0 files and 0 backups" test_dryrun_zero_writes
run_test "13. Isolated install + valid manifest.json schema" test_real_install_and_manifest_json
run_test "14. Idempotency (2nd install + snapshot dedup)" test_idempotency_second_install
run_test "15. action_update preserves custom user themes" test_action_update_preserves_custom_theme
run_test "16. restore_backup_snapshot full rollback" test_restore_backup_snapshot_rollback

printf '\nSummary: %d/%d passed\n' "${PASS_COUNT}" "${TOTAL_COUNT}"
(( FAIL_COUNT == 0 ))
