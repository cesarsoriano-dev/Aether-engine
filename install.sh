#!/usr/bin/env bash
set -euo pipefail

AETHER_INSTALLER_VERSION="1.0.0"

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
MODULES_DIR="${SCRIPT_DIR}/scripts/installer"

# shellcheck source=scripts/installer/i18n.sh
source "${MODULES_DIR}/i18n.sh"
# shellcheck source=scripts/installer/preflight.sh
source "${MODULES_DIR}/preflight.sh"
# shellcheck source=scripts/installer/ui.sh
source "${MODULES_DIR}/ui.sh"
# shellcheck source=scripts/installer/detect.sh
source "${MODULES_DIR}/detect.sh"
# shellcheck source=scripts/installer/compositor.sh
source "${MODULES_DIR}/compositor.sh"
# shellcheck source=scripts/installer/deps.sh
source "${MODULES_DIR}/deps.sh"

OPT_LANG=""
OPT_DRY_RUN=0
OPT_YES=0
OPT_NO_COLOR=0
OPT_SHOW_HELP=0
OPT_SHOW_VERSION=0

cleanup_and_exit() {
    local code=$?
    ui_restore_terminal
    exit "${code}"
}

on_interrupt() {
    ui_restore_terminal
    printf '\n%s%s%s\n' "${UI_WARN}" "$(i18n_t msg_cancelled)" "${UI_RST}"
    exit 130
}

trap cleanup_and_exit EXIT
trap on_interrupt INT TERM

print_help() {
    printf '%s\n\n' "$(i18n_t help_usage)"
    printf '%s\n\n' "$(i18n_t help_desc)"
    printf '%s\n' "$(i18n_t help_opts)"
    printf '%s\n' "$(i18n_t help_lang)"
    printf '%s\n' "$(i18n_t help_dryrun)"
    printf '%s\n' "$(i18n_t help_yes)"
    printf '%s\n' "$(i18n_t help_nocolor)"
    printf '%s\n' "$(i18n_t help_help)"
    printf '%s\n' "$(i18n_t help_version)"
}

parse_args() {
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --lang)
                if [[ $# -lt 2 ]]; then
                    ui_detect_capabilities "${OPT_NO_COLOR}"
                    ui_error_banner "Error" "$(i18n_tf err_missing_arg "$1")"
                    exit 2
                fi
                OPT_LANG="$2"
                shift 2
                ;;
            --lang=*)
                OPT_LANG="${1#--lang=}"
                shift
                ;;
            --dry-run)
                OPT_DRY_RUN=1
                shift
                ;;
            --yes)
                OPT_YES=1
                shift
                ;;
            --no-color)
                OPT_NO_COLOR=1
                shift
                ;;
            -h|--help)
                OPT_SHOW_HELP=1
                shift
                ;;
            -V|--version)
                OPT_SHOW_VERSION=1
                shift
                ;;
            *)
                ui_detect_capabilities "${OPT_NO_COLOR}"
                ui_error_banner "Error" "$(i18n_tf err_unknown_flag "$1")"
                exit 2
                ;;
        esac
    done
}

render_language_screen() {
    local selected_idx="${1:-0}"
    local box_w=74
    local cols
    cols="$(ui_term_cols)"
    (( cols < 78 )) && box_w=$(( cols - 4 ))
    (( box_w < 38 )) && box_w=38

    ui_clear
    ui_render_banner "${AETHER_DETECTED_THEMES_COUNT}" "${OPT_DRY_RUN}"
    ui_render_box_top "$(i18n_t lang_screen_title)" "${box_w}"
    ui_render_box_line "${UI_MUTED}$(i18n_t lang_screen_hint)${UI_RST}" "${box_w}"
    ui_render_box_line "" "${box_w}"

    local i code label marker ptr
    for i in "${!AETHER_LANG_ORDER[@]}"; do
        code="${AETHER_LANG_ORDER[i]}"
        label="${AETHER_LANG_LABELS[${code}]}"
        if [[ "${i}" -eq "${selected_idx}" ]]; then
            marker="[${UI_RADIO_ON}]"
            ptr="${UI_ACCENT}${UI_PTR}${UI_RST}"
            ui_render_box_line "${ptr} ${UI_ACCENT}${UI_BOLD}${marker}  $((i + 1)). ${label}${UI_RST}" "${box_w}"
        else
            marker="[${UI_RADIO_OFF}]"
            ui_render_box_line "  ${UI_MUTED}${marker}${UI_RST}  $((i + 1)). ${label}" "${box_w}"
        fi
    done

    ui_render_box_line "" "${box_w}"
    ui_render_box_bottom "${box_w}"
    ui_render_footer footer_controls_lang
}

run_language_selector() {
    local default_lang
    default_lang="$(i18n_detect_default_lang)"
    local idx=0
    local i
    for i in "${!AETHER_LANG_ORDER[@]}"; do
        if [[ "${AETHER_LANG_ORDER[i]}" == "${default_lang}" ]]; then
            idx="${i}"
            break
        fi
    done

    local total="${#AETHER_LANG_ORDER[@]}"
    local key num
    while true; do
        i18n_set_lang "${AETHER_LANG_ORDER[idx]}"
        render_language_screen "${idx}"
        key="$(ui_read_key)"
        case "${key}" in
            UP) idx=$(( (idx - 1 + total) % total )) ;;
            DOWN) idx=$(( (idx + 1) % total )) ;;
            NUM:*)
                num="${key#NUM:}"
                if (( num >= 1 && num <= total )); then
                    idx=$((num - 1))
                    i18n_set_lang "${AETHER_LANG_ORDER[idx]}"
                    return 0
                fi
                ;;
            ENTER)
                i18n_set_lang "${AETHER_LANG_ORDER[idx]}"
                return 0
                ;;
            ESC|QUIT|EOF)
                return 1
                ;;
        esac
    done
}

render_main_menu() {
    local selected_idx="${1:-0}"
    local box_w=76
    local cols
    cols="$(ui_term_cols)"
    (( cols < 80 )) && box_w=$(( cols - 4 ))
    (( box_w < 40 )) && box_w=40

    local -a titles=(
        "$(i18n_t opt_install)"
        "$(i18n_t opt_repair)"
        "$(i18n_t opt_update)"
        "$(i18n_t opt_restore)"
        "$(i18n_t opt_dryrun)"
        "$(i18n_t opt_exit)"
    )
    local -a descs=(
        "$(i18n_t opt_install_desc)"
        "$(i18n_t opt_repair_desc)"
        "$(i18n_tf opt_update_desc "${AETHER_DETECTED_THEMES_COUNT}")"
        "$(i18n_t opt_restore_desc)"
        "$(i18n_t opt_dryrun_desc)"
        "$(i18n_t opt_exit_desc)"
    )

    ui_clear
    ui_render_banner "${AETHER_DETECTED_THEMES_COUNT}" "${OPT_DRY_RUN}"
    ui_render_box_top "$(i18n_t main_menu_title)" "${box_w}"
    ui_render_box_line "${UI_MUTED}$(i18n_t main_menu_subtitle)${UI_RST}" "${box_w}"
    ui_render_box_line "" "${box_w}"

    local i ptr
    for i in "${!titles[@]}"; do
        if [[ "${i}" -eq "${selected_idx}" ]]; then
            ptr="${UI_ACCENT}${UI_PTR}${UI_RST}"
            ui_render_box_line "${ptr} ${UI_ACCENT}${UI_BOLD}$((i + 1)). ${titles[i]}${UI_RST}" "${box_w}"
            ui_render_box_line "     ${UI_MUTED}${descs[i]}${UI_RST}" "${box_w}"
        else
            ui_render_box_line "  $((i + 1)). ${titles[i]}" "${box_w}"
        fi
    done

    ui_render_box_line "" "${box_w}"
    ui_render_box_line "${UI_OK}${UI_DIM}$(i18n_t main_menu_backup_note)${UI_RST}" "${box_w}"
    ui_render_box_bottom "${box_w}"
    ui_render_footer footer_controls_main
}

show_stub_screen() {
    local title="${1:-}"
    local is_dryrun="${2:-0}"
    local box_w=76
    local cols
    cols="$(ui_term_cols)"
    (( cols < 80 )) && box_w=$(( cols - 4 ))
    (( box_w < 40 )) && box_w=40

    ui_clear
    ui_render_banner "${AETHER_DETECTED_THEMES_COUNT}" "${OPT_DRY_RUN}"
    ui_render_box_top "${title}" "${box_w}"

    if [[ "${is_dryrun}" -eq 1 ]]; then
        local disk_mib=0 disk_status net_status
        if disk_mib="$(check_disk_space "${HOME}" "${AETHER_MIN_DISK_MIB}")"; then
            disk_status="${UI_OK}${disk_mib} MiB — $(i18n_tf disk_ok "${AETHER_MIN_DISK_MIB}")${UI_RST}"
        else
            disk_status="${UI_WARN}${disk_mib:-?} MiB — $(i18n_tf disk_low "${AETHER_MIN_DISK_MIB}")${UI_RST}"
        fi
        if check_network "github.com" 2; then
            net_status="${UI_OK}$(i18n_t net_ok)${UI_RST}"
        else
            net_status="${UI_WARN}$(i18n_t net_offline)${UI_RST}"
        fi

        ui_render_box_line "${UI_BOLD}$(i18n_t stub_dryrun_title)${UI_RST}" "${box_w}"
        ui_render_box_line "${UI_MUTED}$(i18n_t stub_dryrun_body)${UI_RST}" "${box_w}"
        ui_render_box_line "" "${box_w}"
        ui_render_box_line "$(i18n_t stub_preflight_distro): ${UI_ACCENT}${AETHER_DETECTED_DISTRO}${UI_RST}" "${box_w}"
        ui_render_box_line "$(i18n_t stub_preflight_helper): ${UI_ACCENT}${AETHER_DETECTED_HELPER}${UI_RST}" "${box_w}"
        ui_render_box_line "$(i18n_t stub_preflight_comp): ${UI_ACCENT}${AETHER_DETECTED_COMPOSITOR}${UI_RST}" "${box_w}"
        ui_render_box_line "$(i18n_t stub_preflight_themes): ${UI_ACCENT}${AETHER_DETECTED_THEMES_COUNT}${UI_RST}" "${box_w}"
        ui_render_box_line "$(i18n_t stub_preflight_disk): ${disk_status}" "${box_w}"
        ui_render_box_line "$(i18n_t stub_preflight_net): ${net_status}" "${box_w}"
        ui_render_box_line "" "${box_w}"
        ui_render_box_line "${UI_DIM}$(i18n_t stub_body)${UI_RST}" "${box_w}"
    else
        ui_render_box_line "${UI_ACCENT2}${UI_BOLD}[ $(i18n_t stub_badge) ]${UI_RST}" "${box_w}"
        ui_render_box_line "" "${box_w}"
        ui_render_box_line "${UI_MUTED}$(i18n_t stub_body)${UI_RST}" "${box_w}"
    fi

    ui_render_box_line "" "${box_w}"
    ui_render_box_bottom "${box_w}"
    ui_render_footer footer_controls_stub

    local key
    while true; do
        key="$(ui_read_key)"
        case "${key}" in
            ENTER|ESC|QUIT|EOF) return 0 ;;
        esac
    done
}

run_main_menu() {
    local idx=0
    local total=6
    local key num choice
    while true; do
        render_main_menu "${idx}"
        key="$(ui_read_key)"
        case "${key}" in
            UP) idx=$(( (idx - 1 + total) % total )) ;;
            DOWN) idx=$(( (idx + 1) % total )) ;;
            NUM:*)
                num="${key#NUM:}"
                if (( num >= 1 && num <= total )); then
                    idx=$((num - 1))
                    choice="${num}"
                    handle_menu_choice "${choice}" && return 0
                fi
                ;;
            ENTER)
                choice=$((idx + 1))
                handle_menu_choice "${choice}" && return 0
                ;;
            ESC)
                return 2
                ;;
            QUIT|EOF)
                return 0
                ;;
        esac
    done
}

run_phase2_wizard() {
    local force_dryrun="${1:-0}"
    local prev_dryrun="${OPT_DRY_RUN}"
    if [[ "${force_dryrun}" -eq 1 ]]; then
        OPT_DRY_RUN=1
    fi

    detect_environment_all
    compositor_detect_active
    compositor_detect_conflicts
    deps_scan_system

    local step=3
    local rc=0
    while true; do
        set +e
        case "${step}" in
            3) run_distro_screen; rc=$? ;;
            4) run_compositor_screen; rc=$? ;;
            5) run_profile_and_deps_screen; rc=$? ;;
            6) run_change_plan_screen; rc=$? ;;
        esac
        set -e

        if [[ "${rc}" -eq 0 ]]; then
            if (( step < 6 )); then
                step=$((step + 1))
            else
                OPT_DRY_RUN="${prev_dryrun}"
                return 0
            fi
        elif [[ "${rc}" -eq 2 ]]; then
            if (( step > 3 )); then
                step=$((step - 1))
            else
                OPT_DRY_RUN="${prev_dryrun}"
                return 2
            fi
        else
            OPT_DRY_RUN="${prev_dryrun}"
            return 1
        fi
    done
}

handle_menu_choice() {
    local choice="${1}"
    case "${choice}" in
        1) run_phase2_wizard 0; return 1 ;;
        2) show_stub_screen "$(i18n_t opt_repair)" 0; return 1 ;;
        3) show_stub_screen "$(i18n_t opt_update)" 0; return 1 ;;
        4) show_stub_screen "$(i18n_t opt_restore)" 0; return 1 ;;
        5) run_phase2_wizard 1; return 1 ;;
        6) return 0 ;;
    esac
}

main() {
    i18n_set_lang "$(i18n_detect_default_lang)"
    parse_args "$@"
    ui_detect_capabilities "${OPT_NO_COLOR}"

    if [[ -n "${OPT_LANG}" ]]; then
        if ! i18n_set_lang "${OPT_LANG}"; then
            ui_error_banner "Error" "$(i18n_tf err_invalid_lang "${OPT_LANG}")"
            exit 2
        fi
    fi

    if [[ "${OPT_SHOW_HELP}" -eq 1 ]]; then
        print_help
        exit 0
    fi

    if [[ "${OPT_SHOW_VERSION}" -eq 1 ]]; then
        printf '%s\n' "$(i18n_tf version_fmt "${AETHER_INSTALLER_VERSION}")"
        exit 0
    fi

    if ! preflight_guard_not_root; then
        ui_error_banner "$(i18n_t err_root_title)" "$(i18n_t err_root_msg)"
        exit 1
    fi

    preflight_collect_summary "${SCRIPT_DIR}"
    detect_environment_all
    compositor_detect_active
    compositor_detect_conflicts
    deps_scan_system

    if [[ ! -t 0 || ! -t 1 ]]; then
        if [[ "${OPT_DRY_RUN}" -eq 1 ]]; then
            render_change_plan_summary
        else
            render_main_menu 0
        fi
        exit 0
    fi

    ui_enter_tui
    local skip_lang=0
    [[ -n "${OPT_LANG}" ]] && skip_lang=1

    while true; do
        if [[ "${skip_lang}" -eq 0 ]]; then
            if ! run_language_selector; then
                break
            fi
        fi
        skip_lang=0

        set +e
        run_main_menu
        local menu_rc=$?
        set -e

        if [[ "${menu_rc}" -eq 2 ]]; then
            continue
        fi
        break
    done

    ui_restore_terminal
    printf '\n%s%s%s\n' "${UI_OK}" "$(i18n_t msg_bye)" "${UI_RST}"
}

main "$@"
