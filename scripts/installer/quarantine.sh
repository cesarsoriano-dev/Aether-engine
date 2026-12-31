#!/usr/bin/env bash

Q_SUITES=()
Q_DAEMONS=()
Q_PATHS=()
Q_SERVICES=()
Q_SCAN_SOURCE="bash-fallback"
Q_LAST_DIR=""

quarantine_root_dir() {
    local state_home="${XDG_STATE_HOME:-${HOME}/.local/state}"
    printf '%s/aether/quarantine\n' "${state_home%/}"
}

quarantine_timestamp() {
    date -u +%Y%m%d-%H%M%S
}

quarantine_find_aetherctl() {
    local repo_root="${1:-}"
    if command -v aetherctl >/dev/null 2>&1; then
        command -v aetherctl
        return 0
    fi
    if [[ -x "${HOME}/.local/bin/aetherctl" ]]; then
        printf '%s\n' "${HOME}/.local/bin/aetherctl"
        return 0
    fi
    if [[ -n "${repo_root}" && -x "${repo_root}/target/release/aetherctl" ]]; then
        printf '%s\n' "${repo_root}/target/release/aetherctl"
        return 0
    fi
    return 1
}

quarantine_add_unique() {
    local arr_name="$1"
    local val="$2"
    [[ -z "${val}" ]] && return 0
    local -n arr_ref="${arr_name}"
    local existing
    for existing in "${arr_ref[@]}"; do
        [[ "${existing}" == "${val}" ]] && return 0
    done
    arr_ref+=("${val}")
}

quarantine_scan_via_aetherctl() {
    local ctl_bin="$1"
    local json_out=""
    json_out="$("${ctl_bin}" doctor --scan-conflicts --json 2>/dev/null)" || return 1
    [[ -n "${json_out}" ]] || return 1
    command -v python3 >/dev/null 2>&1 || return 1

    local parsed=""
    parsed="$(python3 -c '
import json, sys
data = json.load(sys.stdin)
for item in data.get("conflicts", []):
    sev = item.get("severity", "")
    name = item.get("name", "")
    if sev == "theme_suite":
        print(f"SUITE\t{name}")
    else:
        print(f"DAEMON\t{sev}\t{name}")
    for p in item.get("paths", []):
        print(f"PATH\t{p}")
    for s in item.get("services", []):
        print(f"SVC\t{s}")
' <<< "${json_out}" 2>/dev/null)" || return 1

    local kind a b
    while IFS=$'\t' read -r kind a b; do
        case "${kind}" in
            SUITE) quarantine_add_unique Q_SUITES "${a}" ;;
            DAEMON) quarantine_add_unique Q_DAEMONS "${b} (${a})" ;;
            PATH) quarantine_add_unique Q_PATHS "${a}" ;;
            SVC) quarantine_add_unique Q_SERVICES "${a}" ;;
        esac
    done <<< "${parsed}"
    Q_SCAN_SOURCE="aetherctl"
    return 0
}

quarantine_check_suite_paths() {
    local suite_name="$1"
    local svc_name="$2"
    shift 2
    local found=0
    local p
    for p in "$@"; do
        if [[ -e "${p}" || -L "${p}" ]]; then
            quarantine_add_unique Q_PATHS "${p}"
            found=1
        fi
    done
    if [[ -n "${svc_name}" ]]; then
        local cfg_home="${XDG_CONFIG_HOME:-${HOME}/.config}"
        if [[ -e "${cfg_home}/systemd/user/${svc_name}" || -L "${cfg_home}/systemd/user/${svc_name}" ]]; then
            quarantine_add_unique Q_SERVICES "${svc_name}"
            found=1
        fi
    fi
    if [[ "${found}" -eq 1 ]]; then
        quarantine_add_unique Q_SUITES "${suite_name}"
    fi
}

quarantine_check_tool() {
    local name="$1"
    local sev="$2"
    local cfg_rel="$3"
    local svc="$4"
    local cfg_home="${XDG_CONFIG_HOME:-${HOME}/.config}"
    local found=0
    if [[ -n "${cfg_rel}" && ( -e "${cfg_home}/${cfg_rel}" || -L "${cfg_home}/${cfg_rel}" ) ]]; then
        quarantine_add_unique Q_PATHS "${cfg_home}/${cfg_rel}"
        found=1
    fi
    if command -v "${name}" >/dev/null 2>&1; then
        found=1
    fi
    if [[ -n "${svc}" ]]; then
        local udir="${cfg_home}/systemd/user"
        if [[ -e "${udir}/${svc}" || -L "${udir}/${svc}" \
            || -L "${udir}/default.target.wants/${svc}" \
            || -L "${udir}/graphical-session.target.wants/${svc}" ]]; then
            quarantine_add_unique Q_SERVICES "${svc}"
            found=1
        fi
    fi
    if command -v pgrep >/dev/null 2>&1 && pgrep -x "${name}" >/dev/null 2>&1; then
        found=1
    fi
    if [[ "${found}" -eq 1 ]]; then
        quarantine_add_unique Q_DAEMONS "${name} (${sev})"
    fi
}

quarantine_scan_fallback_bash() {
    local cfg_home="${XDG_CONFIG_HOME:-${HOME}/.config}"
    quarantine_check_suite_paths "HyDE / Hyprdots" "" \
        "${HOME}/.local/share/hyde" "${HOME}/HyDE" "${HOME}/Hyprdots" \
        "${cfg_home}/hyde" "${cfg_home}/hypr/hyde.conf"
    quarantine_check_suite_paths "End-4 (illogical-impulse)" "" \
        "${HOME}/.local/share/illogical-impulse" \
        "${cfg_home}/illogical-impulse" "${cfg_home}/ags/config.js"
    quarantine_check_suite_paths "ML4W" "" \
        "${HOME}/.mydotfiles" "${HOME}/dotfiles-versions" \
        "${cfg_home}/ml4w" "${cfg_home}/ml4w-hyprland-settings"
    quarantine_check_suite_paths "JaKooLit" "" \
        "${cfg_home}/hypr/UserScripts" "${cfg_home}/hypr/configs"
    quarantine_check_suite_paths "Caelestia" "caelestia.service" \
        "${HOME}/.local/share/caelestia" "${cfg_home}/caelestia" "${cfg_home}/quickshell/caelestia"
    quarantine_check_suite_paths "Noctalia" "noctalia.service" \
        "${HOME}/.local/share/noctalia" "${cfg_home}/noctalia" "${cfg_home}/quickshell/noctalia"

    quarantine_check_tool "waybar" "blocking_overlay" "waybar" "waybar.service"
    quarantine_check_tool "ags" "blocking_overlay" "ags" "ags.service"
    quarantine_check_tool "hyprpanel" "blocking_overlay" "hyprpanel" "hyprpanel.service"
    quarantine_check_tool "eww" "blocking_overlay" "eww" "eww.service"
    quarantine_check_tool "polybar" "blocking_overlay" "polybar" "polybar.service"
    quarantine_check_tool "tint2" "blocking_overlay" "tint2" "tint2.service"
    quarantine_check_tool "wlogout" "blocking_overlay" "wlogout" ""
    quarantine_check_tool "swaync" "duplicate_daemon" "swaync" "swaync.service"
    quarantine_check_tool "dunst" "duplicate_daemon" "dunst" "dunst.service"
    quarantine_check_tool "mako" "duplicate_daemon" "mako" "mako.service"
    quarantine_check_tool "hyprpaper" "duplicate_daemon" "hypr/hyprpaper.conf" "hyprpaper.service"
    quarantine_check_tool "swww" "duplicate_daemon" "swww" "swww.service"
    quarantine_check_tool "awww" "duplicate_daemon" "awww" "awww.service"
    quarantine_check_tool "mpvpaper" "duplicate_daemon" "mpvpaper" "mpvpaper.service"
    quarantine_check_tool "hypridle" "duplicate_daemon" "hypr/hypridle.conf" "hypridle.service"
    Q_SCAN_SOURCE="bash-fallback"
}

quarantine_scan() {
    local repo_root="${1:-}"
    Q_SUITES=()
    Q_DAEMONS=()
    Q_PATHS=()
    Q_SERVICES=()
    local ctl_bin=""
    if ctl_bin="$(quarantine_find_aetherctl "${repo_root}")"; then
        if quarantine_scan_via_aetherctl "${ctl_bin}"; then
            return 0
        fi
    fi
    quarantine_scan_fallback_bash
}

quarantine_has_conflicts() {
    (( ${#Q_SUITES[@]} > 0 || ${#Q_DAEMONS[@]} > 0 || ${#Q_PATHS[@]} > 0 || ${#Q_SERVICES[@]} > 0 ))
}

quarantine_print_summary() {
    printf '\n=== Desktop Conflict Scan (%s) ===\n' "${Q_SCAN_SOURCE}"
    if ! quarantine_has_conflicts; then
        printf 'No conflicting desktop suites or daemons detected.\n'
        return 0
    fi
    printf '%-20s %s\n' "Category" "Detected"
    printf '%-20s %s\n' "--------------------" "----------------------------------------"
    local item
    for item in "${Q_SUITES[@]}"; do
        printf '%-20s %s\n' "Theme Suite" "${item}"
    done
    for item in "${Q_DAEMONS[@]}"; do
        printf '%-20s %s\n' "Overlay / Daemon" "${item}"
    done
    for item in "${Q_PATHS[@]}"; do
        printf '%-20s %s\n' "Config Path" "${item}"
    done
    for item in "${Q_SERVICES[@]}"; do
        printf '%-20s %s\n' "User Service" "${item}"
    done
}

quarantine_print_coexist_hints() {
    printf '\nCoexistence Mode (Engine Only): existing bars/configs were left untouched.\n'
    printf 'Manual opt-in snippets:\n'
    printf '  Hyprland: source = ~/.local/state/aether/generated/hyprland-theme.conf\n'
    printf '  Sway:     include ~/.local/state/aether/generated/sway-theme.conf\n'
    printf '  i3:       include ~/.local/state/aether/generated/i3/aether-theme.conf\n'
    printf '  Run bar:  aetherd &\n'
}

quarantine_validate_mode() {
    case "${1:-}" in
        ""|clean|coexist|abort) return 0 ;;
        *) return 1 ;;
    esac
}

quarantine_prompt_mode() {
    local preset_mode="${1:-}"
    if [[ -n "${preset_mode}" ]]; then
        printf '%s\n' "${preset_mode}"
        return 0
    fi
    if [[ ! -t 0 || ! -t 1 ]]; then
        printf 'clean\n'
        return 0
    fi
    printf '\nSelect how to handle detected conflicts:\n' >&2
    printf '  [1] Clean Quarantine (Recommended): move configs, mask services, generate restore-previous.sh\n' >&2
    printf '  [2] Coexistence Mode (Engine Only): install binaries/themes without touching existing bars/configs\n' >&2
    printf '  [3] Cancel: exit cleanly with 0 changes\n' >&2
    local choice=""
    read -r -p "Choice [1/2/3] (default 1): " choice || true
    case "${choice}" in
        ""|1) printf 'clean\n' ;;
        2) printf 'coexist\n' ;;
        3|q|Q) printf 'abort\n' ;;
        *) printf 'abort\n' ;;
    esac
}

quarantine_safe_leaf() {
    local raw="${1#/}"
    printf '%s' "${raw//[^A-Za-z0-9._-]/_}"
}

quarantine_write_restore_script() {
    local qdir="$1"
    shift
    local script_path="${qdir}/restore-previous.sh"
    local tmp_path="${script_path}.tmp"
    umask 077
    {
        printf '#!/usr/bin/env bash\n'
        printf 'set -euo pipefail\n'
        printf 'umask 077\n\n'
        local svc qsvc
        for svc in "${Q_SERVICES[@]}"; do
            qsvc="$(printf '%q' "${svc}")"
            printf 'systemctl --user unmask -- %s >/dev/null 2>&1 || true\n' "${qsvc}"
            printf 'systemctl --user enable --now -- %s >/dev/null 2>&1 || true\n' "${qsvc}"
        done
        local pair src dst parent qsrc qdst qparent
        for pair in "$@"; do
            src="${pair%%|*}"
            dst="${pair#*|}"
            parent="$(dirname -- "${dst}")"
            qsrc="$(printf '%q' "${src}")"
            qdst="$(printf '%q' "${dst}")"
            qparent="$(printf '%q' "${parent}")"
            printf 'if [ -e %s ] || [ -L %s ]; then\n' "${qsrc}" "${qsrc}"
            printf '  mkdir -p -- %s\n' "${qparent}"
            printf '  mv -n -- %s %s\n' "${qsrc}" "${qdst}"
            printf 'fi\n'
        done
    } > "${tmp_path}"
    chmod 0700 "${tmp_path}"
    mv -f -- "${tmp_path}" "${script_path}"
}

quarantine_apply_clean() {
    local dry_run="${1:-0}"
    local ts qdir
    ts="$(quarantine_timestamp)"
    qdir="$(quarantine_root_dir)/${ts}"
    Q_LAST_DIR="${qdir}"

    if [[ "${dry_run}" -eq 1 ]]; then
        printf '\n[dry-run] Planned reversible quarantine -> %s\n' "${qdir}"
        local p leaf svc
        for p in "${Q_PATHS[@]}"; do
            leaf="$(quarantine_safe_leaf "${p}")"
            printf '[dry-run] Would move: %s -> %s/%s\n' "${p}" "${qdir}" "${leaf}"
        done
        for svc in "${Q_SERVICES[@]}"; do
            printf '[dry-run] Would stop & mask user service: %s\n' "${svc}"
        done
        printf '[dry-run] Would write executable restore script: %s/restore-previous.sh\n' "${qdir}"
        return 0
    fi

    mkdir -p -- "${qdir}"
    chmod 0700 "${qdir}"
    local -a moved_pairs=()
    local p leaf dst
    for p in "${Q_PATHS[@]}"; do
        [[ -e "${p}" || -L "${p}" ]] || continue
        leaf="$(quarantine_safe_leaf "${p}")"
        dst="${qdir}/${leaf}"
        mv -- "${p}" "${dst}"
        moved_pairs+=("${dst}|${p}")
    done
    local svc
    for svc in "${Q_SERVICES[@]}"; do
        if command -v systemctl >/dev/null 2>&1; then
            systemctl --user stop -- "${svc}" >/dev/null 2>&1 || true
            systemctl --user mask --now -- "${svc}" >/dev/null 2>&1 || true
        fi
    done
    quarantine_write_restore_script "${qdir}" "${moved_pairs[@]}"
    printf '\nQuarantine complete. To restore your previous desktop setup, run:\n'
    printf '  %s/restore-previous.sh\n' "${qdir}"
}

quarantine_list_dirs() {
    local root
    root="$(quarantine_root_dir)"
    [[ -d "${root}" ]] || return 0
    local entry
    for entry in "${root}"/*; do
        [[ -d "${entry}" && -f "${entry}/restore-previous.sh" ]] || continue
        basename -- "${entry}"
    done | sort -r
}

quarantine_restore_entry() {
    local qid="$1"
    local dry_run="${2:-0}"
    local script_path
    script_path="$(quarantine_root_dir)/${qid}/restore-previous.sh"
    [[ -f "${script_path}" ]] || return 1
    if [[ "${dry_run}" -eq 1 ]]; then
        printf '[dry-run] Would execute: %s\n' "${script_path}"
        return 0
    fi
    bash "${script_path}"
}
