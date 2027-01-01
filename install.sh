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
# shellcheck source=scripts/installer/backup.sh
source "${MODULES_DIR}/backup.sh"
# shellcheck source=scripts/installer/quarantine.sh
source "${MODULES_DIR}/quarantine.sh"
# shellcheck source=scripts/installer/edition.sh
source "${MODULES_DIR}/edition.sh"
# shellcheck source=scripts/installer/prebuilt.sh
source "${MODULES_DIR}/prebuilt.sh"
# shellcheck source=scripts/installer/actions.sh
source "${MODULES_DIR}/actions.sh"

OPT_LANG=""
OPT_DRY_RUN=0
OPT_YES=0
OPT_NO_COLOR=0
OPT_PREBUILT=0
OPT_RELEASE_TAG="${AETHER_RELEASE_DEFAULT_TAG:-v0.1.0}"
OPT_FROM_SOURCE=0
OPT_FETCH_THEMES=0
OPT_QUARANTINE_MODE=""
OPT_EDITION="auto"
OPT_SHOW_HELP=0
OPT_SHOW_VERSION=0

cleanup_and_exit() {
    local code=$?
    if declare -F prebuilt_cleanup_tmp_dirs >/dev/null 2>&1; then
        prebuilt_cleanup_tmp_dirs
    fi
    ui_restore_terminal
    exit "${code}"
}

on_interrupt() {
    actions_rollback_on_failure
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
    printf '%s\n' "$(i18n_t help_prebuilt)"
    printf '  --release-tag <tag|latest>  Release tag for --prebuilt downloads (default: %s)\n' "${AETHER_RELEASE_DEFAULT_TAG:-v0.1.0}"
    printf '  --from-source               Build Rust binaries locally instead of --prebuilt\n'
    printf '%s\n' "$(i18n_t help_fetch_themes)"
    printf '%s\n' "$(i18n_t help_quarantine_mode)"
    printf '%s\n' "$(i18n_t help_edition)"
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
            --prebuilt)
                OPT_PREBUILT=1
                shift
                ;;
            --release-tag)
                if [[ $# -lt 2 ]]; then
                    ui_detect_capabilities "${OPT_NO_COLOR}"
                    ui_error_banner "Error" "$(i18n_tf err_missing_arg "$1")"
                    exit 2
                fi
                OPT_RELEASE_TAG="$2"
                shift 2
                ;;
            --release-tag=*)
                OPT_RELEASE_TAG="${1#--release-tag=}"
                shift
                ;;
            --from-source)
                OPT_FROM_SOURCE=1
                OPT_PREBUILT=0
                shift
                ;;
            --fetch-themes)
                OPT_FETCH_THEMES=1
                shift
                ;;
            --quarantine-mode)
                if [[ $# -lt 2 ]]; then
                    ui_detect_capabilities "${OPT_NO_COLOR}"
                    ui_error_banner "Error" "$(i18n_tf err_missing_arg "$1")"
                    exit 2
                fi
                OPT_QUARANTINE_MODE="$2"
                shift 2
                ;;
            --quarantine-mode=*)
                OPT_QUARANTINE_MODE="${1#--quarantine-mode=}"
                shift
                ;;
            --edition)
                if [[ $# -lt 2 ]]; then
                    ui_detect_capabilities "${OPT_NO_COLOR}"
                    ui_error_banner "Error" "$(i18n_tf err_missing_arg "$1")"
                    exit 2
                fi
                OPT_EDITION="$2"
                shift 2
                ;;
            --edition=*)
                OPT_EDITION="${1#--edition=}"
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

handle_menu_choice() {
    local choice="${1}"
    case "${choice}" in
        1) action_install "${SCRIPT_DIR}" 0; return 1 ;;
        2) action_repair "${SCRIPT_DIR}"; return 1 ;;
        3) action_update "${SCRIPT_DIR}"; return 1 ;;
        4) action_restore_or_uninstall; return 1 ;;
        5) action_install "${SCRIPT_DIR}" 1; return 1 ;;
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

    if ! quarantine_validate_mode "${OPT_QUARANTINE_MODE}"; then
        ui_error_banner "Error" "Invalid --quarantine-mode '${OPT_QUARANTINE_MODE}' (expected clean|coexist|abort)"
        exit 2
    fi

    if ! edition_validate_arg "${OPT_EDITION}"; then
        ui_error_banner "Error" "Invalid --edition '${OPT_EDITION}' (expected auto|hyprland|niri|sway|river|labwc|mangowc|i3|bspwm|openbox|qtile|awesome)"
        exit 2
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
    edition_resolve_selected "${SCRIPT_DIR}" "${OPT_EDITION}"
    compositor_detect_conflicts
    deps_scan_system

    if [[ ! -t 0 || ! -t 1 ]]; then
        if [[ "${OPT_DRY_RUN}" -eq 1 ]]; then
            render_change_plan_summary
            edition_print_install_plan
            apt_print_compatibility_plan
            if [[ "${OPT_FROM_SOURCE}" -eq 0 ]] && [[ "${OPT_PREBUILT}" -eq 1 || "${IS_APT_DISTRO:-0}" -eq 1 ]]; then
                if ! [[ "${APT_COMPAT_CLASS:-none}" == "unsupported_old_apt_wayland" ]] || apt_edition_is_supported; then
                    install_prebuilt_release_binaries "${OPT_RELEASE_TAG}" "${HOME}/.local/bin" 1
                fi
            fi
            quarantine_scan "${SCRIPT_DIR}"
            quarantine_print_summary
            if quarantine_has_conflicts; then
                local q_mode
                q_mode="$(quarantine_prompt_mode "${OPT_QUARANTINE_MODE}")"
                case "${q_mode}" in
                    clean) quarantine_apply_clean 1 ;;
                    coexist) quarantine_print_coexist_hints ;;
                    abort) printf 'Conflict handling cancelled (0 changes).
' ;;
                esac
            fi
            if [[ "${IS_APT_DISTRO:-0}" -eq 1 ]] && ! apt_edition_is_supported; then
                exit 1
            fi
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
