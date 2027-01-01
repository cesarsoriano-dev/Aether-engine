#!/usr/bin/env bash

AETHER_INTEGRATION_PROFILE="${AETHER_INTEGRATION_PROFILE:-recommended}"
declare -ga AETHER_DEPS_INSTALLED=()
declare -ga AETHER_DEPS_MISSING_REQ=()
declare -ga AETHER_DEPS_MISSING_OPT=()

deps_pkg_is_installed() {
    local family="${1}"
    local pkg="${2}"
    case "${family}" in
        arch)
            if command -v pacman >/dev/null 2>&1 && pacman -Q "${pkg}" >/dev/null 2>&1; then
                return 0
            fi
            ;;
        fedora|opensuse)
            if command -v rpm >/dev/null 2>&1 && rpm -q "${pkg}" >/dev/null 2>&1; then
                return 0
            fi
            ;;
    esac

    case "${pkg}" in
        rust) command -v rustc >/dev/null 2>&1 && return 0 ;;
        cargo) command -v cargo >/dev/null 2>&1 && return 0 ;;
        quickshell) command -v quickshell >/dev/null 2>&1 && return 0 ;;
        qt6-shadertools|qt6-qtshadertools-devel|qt6-shadertools-devel)
            [[ -x /usr/lib/qt6/bin/qsb ]] || command -v qsb >/dev/null 2>&1 && return 0
            ;;
        ffmpeg|ffmpeg-free) command -v ffmpeg >/dev/null 2>&1 && return 0 ;;
        imagemagick|ImageMagick) command -v magick >/dev/null 2>&1 && return 0 ;;
        librsvg|librsvg2-tools|rsvg-convert) command -v rsvg-convert >/dev/null 2>&1 && return 0 ;;
        hyprcursor) command -v hyprcursor-util >/dev/null 2>&1 && return 0 ;;
        wl-clipboard) command -v wl-copy >/dev/null 2>&1 && return 0 ;;
        wireplumber) command -v wpctl >/dev/null 2>&1 && return 0 ;;
        wf-recorder)
            (command -v wf-recorder >/dev/null 2>&1 || command -v gpu-screen-recorder >/dev/null 2>&1) && return 0
            ;;
        grim|slurp|brightnessctl|ddcutil) command -v "${pkg}" >/dev/null 2>&1 && return 0 ;;
    esac
    return 1
}

deps_scan_system() {
    AETHER_DEPS_INSTALLED=()
    AETHER_DEPS_MISSING_REQ=()
    AETHER_DEPS_MISSING_OPT=()

    local -a req_pkgs=()
    local -a opt_pkgs=()

    case "${AETHER_DISTRO_FAMILY}" in
        arch)
            req_pkgs=(quickshell qt6-declarative qt6-shadertools rust cargo)
            opt_pkgs=(qt6-multimedia qt6-multimedia-ffmpeg ffmpeg imagemagick librsvg hyprcursor grim slurp wl-clipboard wireplumber brightnessctl ddcutil wf-recorder)
            ;;
        fedora)
            req_pkgs=(quickshell qt6-qtdeclarative qt6-qtshadertools-devel rust cargo)
            opt_pkgs=(qt6-qtmultimedia ffmpeg-free ImageMagick librsvg2-tools grim slurp wl-clipboard wireplumber brightnessctl ddcutil wf-recorder)
            ;;
        opensuse)
            req_pkgs=(quickshell qt6-declarative-imports qt6-shadertools-devel rust cargo)
            opt_pkgs=(qt6-multimedia-imports ffmpeg ImageMagick rsvg-convert grim slurp wl-clipboard wireplumber brightnessctl ddcutil wf-recorder)
            ;;
        *)
            req_pkgs=(quickshell qt6-shadertools rust cargo)
            opt_pkgs=(ffmpeg imagemagick librsvg grim slurp wl-clipboard wireplumber brightnessctl ddcutil wf-recorder)
            ;;
    esac

    local pkg
    for pkg in "${req_pkgs[@]}"; do
        if deps_pkg_is_installed "${AETHER_DISTRO_FAMILY}" "${pkg}"; then
            AETHER_DEPS_INSTALLED+=("${pkg}")
        else
            AETHER_DEPS_MISSING_REQ+=("${pkg}")
        fi
    done

    for pkg in "${opt_pkgs[@]}"; do
        if deps_pkg_is_installed "${AETHER_DISTRO_FAMILY}" "${pkg}"; then
            AETHER_DEPS_INSTALLED+=("${pkg}")
        else
            AETHER_DEPS_MISSING_OPT+=("${pkg}")
        fi
    done
}

deps_profile_label() {
    case "${1:-recommended}" in
        minimal) i18n_t profile_opt_minimal ;;
        *) i18n_t profile_opt_recommended ;;
    esac
}

render_profile_screen() {
    local selected_idx="${1:-0}"
    local box_w=76
    local cols
    cols="$(ui_term_cols)"
    (( cols < 80 )) && box_w=$(( cols - 4 ))
    (( box_w < 40 )) && box_w=40

    local -a labels=(
        "$(i18n_t profile_opt_recommended)"
        "$(i18n_t profile_opt_minimal)"
    )
    local -a descs=(
        "$(i18n_tf profile_desc_recommended "${AETHER_DETECTED_THEMES_COUNT}")"
        "$(i18n_t profile_desc_minimal)"
    )

    ui_clear
    ui_render_banner "${AETHER_DETECTED_THEMES_COUNT}" "${OPT_DRY_RUN}"
    ui_render_box_top "$(i18n_t screen_profile_title)" "${box_w}"
    ui_render_box_line "${UI_MUTED}$(i18n_t screen_profile_subtitle)${UI_RST}" "${box_w}"
    ui_render_box_line "" "${box_w}"

    local i ptr
    for i in 0 1; do
        if [[ "${i}" -eq "${selected_idx}" ]]; then
            ptr="${UI_ACCENT}${UI_PTR}${UI_RST}"
            ui_render_box_line "${ptr} ${UI_ACCENT}${UI_BOLD}$((i + 1)). ${labels[i]}${UI_RST}" "${box_w}"
            ui_render_box_line "     ${UI_MUTED}${descs[i]}${UI_RST}" "${box_w}"
        else
            ui_render_box_line "  $((i + 1)). ${labels[i]}" "${box_w}"
        fi
    done

    ui_render_box_line "" "${box_w}"
    ui_render_box_line "${UI_BOLD}$(i18n_t label_deps_scan):${UI_RST} ${UI_OK}${#AETHER_DEPS_INSTALLED[@]} $(i18n_t label_installed)${UI_RST}  •  ${UI_ERR}${#AETHER_DEPS_MISSING_REQ[@]} $(i18n_t label_missing_req)${UI_RST}  •  ${UI_WARN}${#AETHER_DEPS_MISSING_OPT[@]} $(i18n_t label_missing_opt)${UI_RST}" "${box_w}"

    if (( ${#AETHER_DEPS_MISSING_REQ[@]} > 0 )); then
        local req_str
        req_str="$(IFS=', '; printf '%s' "${AETHER_DEPS_MISSING_REQ[*]}")"
        ui_render_box_line "  ${UI_ERR}$(i18n_t label_missing_req): ${req_str}${UI_RST}" "${box_w}"
    fi
    if (( ${#AETHER_DEPS_MISSING_OPT[@]} > 0 )); then
        local opt_str
        opt_str="$(IFS=', '; printf '%s' "${AETHER_DEPS_MISSING_OPT[*]}")"
        ui_render_box_line "  ${UI_WARN}$(i18n_t label_missing_opt): ${opt_str}${UI_RST}" "${box_w}"
    fi

    ui_render_box_line "" "${box_w}"
    ui_render_box_bottom "${box_w}"
    ui_render_footer footer_controls_wizard
}

run_profile_and_deps_screen() {
    local idx=0
    [[ "${AETHER_INTEGRATION_PROFILE}" == "minimal" ]] && idx=1

    local key num
    while true; do
        render_profile_screen "${idx}"
        key="$(ui_read_key)"
        case "${key}" in
            UP|DOWN) idx=$(( 1 - idx )) ;;
            NUM:1)
                idx=0
                AETHER_INTEGRATION_PROFILE="recommended"
                return 0
                ;;
            NUM:2)
                idx=1
                AETHER_INTEGRATION_PROFILE="minimal"
                return 0
                ;;
            ENTER)
                if [[ "${idx}" -eq 0 ]]; then
                    AETHER_INTEGRATION_PROFILE="recommended"
                else
                    AETHER_INTEGRATION_PROFILE="minimal"
                fi
                return 0
                ;;
            ESC)
                if [[ "${idx}" -eq 0 ]]; then
                    AETHER_INTEGRATION_PROFILE="recommended"
                else
                    AETHER_INTEGRATION_PROFILE="minimal"
                fi
                return 2
                ;;
            QUIT|EOF)
                return 1
                ;;
        esac
    done
}

render_change_plan_summary() {
    local box_w=76
    local cols
    cols="$(ui_term_cols)"
    (( cols < 80 )) && box_w=$(( cols - 4 ))
    (( box_w < 40 )) && box_w=40

    local cfg_home="${XDG_CONFIG_HOME:-${HOME}/.config}"
    local data_home="${XDG_DATA_HOME:-${HOME}/.local/share}"
    local missing_summary conflicts_summary flags_summary

    if (( ${#AETHER_DEPS_MISSING_REQ[@]} == 0 && ${#AETHER_DEPS_MISSING_OPT[@]} == 0 )); then
        missing_summary="${UI_OK}$(i18n_t plan_no_missing_deps)${UI_RST}"
    else
        missing_summary="${UI_ERR}${#AETHER_DEPS_MISSING_REQ[@]} req${UI_RST}, ${UI_WARN}${#AETHER_DEPS_MISSING_OPT[@]} opt${UI_RST}"
    fi

    if (( ${#AETHER_CONFLICT_DAEMONS[@]} == 0 )); then
        conflicts_summary="${UI_OK}$(i18n_t label_conflicts_none)${UI_RST}"
    else
        local cstr
        cstr="$(IFS=', '; printf '%s' "${AETHER_CONFLICT_DAEMONS[*]}")"
        conflicts_summary="${UI_WARN}${cstr}${UI_RST}"
    fi

    local -a flag_list=()
    [[ "${IS_NIXOS}" -eq 1 ]] && flag_list+=("NixOS flake")
    [[ "${IS_TTY}" -eq 1 ]] && flag_list+=("TTY")
    [[ "${AUR_HELPER_MISSING}" -eq 1 ]] && flag_list+=("AUR helper missing")
    [[ "${OPT_DRY_RUN:-0}" -eq 1 ]] && flag_list+=("DRY-RUN")
    if (( ${#flag_list[@]} == 0 )); then
        flags_summary="${UI_OK}$(i18n_t plan_flags_normal)${UI_RST}"
    else
        local fstr
        fstr="$(IFS=' · '; printf '%s' "${flag_list[*]}")"
        flags_summary="${UI_WARN}${fstr}${UI_RST}"
    fi

    ui_clear
    ui_render_banner "${AETHER_DETECTED_THEMES_COUNT}" "${OPT_DRY_RUN:-0}"
    ui_render_box_top "$(i18n_t screen_plan_title)" "${box_w}"
    ui_render_box_line "${UI_MUTED}$(i18n_t screen_plan_subtitle)${UI_RST}" "${box_w}"
    ui_render_box_line "" "${box_w}"
    ui_render_box_line "$(i18n_t stub_preflight_distro): ${UI_ACCENT}${AETHER_DISTRO_NAME}${UI_RST}  •  $(i18n_t stub_preflight_helper): ${UI_ACCENT}${AETHER_PKG_HELPER}${UI_RST}" "${box_w}"
    ui_render_box_line "$(i18n_t stub_preflight_comp): ${UI_ACCENT}$(compositor_label_for_id "${AETHER_SELECTED_COMPOSITOR}")${UI_RST}" "${box_w}"
    ui_render_box_line "$(i18n_t label_profile): ${UI_ACCENT}$(deps_profile_label "${AETHER_INTEGRATION_PROFILE}")${UI_RST}" "${box_w}"
    ui_render_box_line "$(i18n_t label_deps_scan): ${missing_summary}" "${box_w}"
    ui_render_box_line "$(i18n_t label_conflicts): ${conflicts_summary}" "${box_w}"
    ui_render_box_line "$(i18n_t label_env_flags): ${flags_summary}" "${box_w}"
    ui_render_box_line "" "${box_w}"
    ui_render_box_line "${UI_BOLD}$(i18n_t plan_paths_heading)${UI_RST}" "${box_w}"
    local state_home="${XDG_STATE_HOME:-${HOME}/.local/state}"
    ui_render_box_line "  ${UI_MUTED}• ${HOME}/.local/bin/{aetherd,aetherctl}${UI_RST}" "${box_w}"
    ui_render_box_line "  ${UI_MUTED}• ${data_home}/aether/shell  &  ${cfg_home}/systemd/user/aether*.service${UI_RST}" "${box_w}"
    case "${AETHER_SELECTED_COMPOSITOR}" in
        hyprland) ui_render_box_line "  ${UI_MUTED}• ${cfg_home}/hypr/ (snippet + .aether.bak)${UI_RST}" "${box_w}" ;;
        niri) ui_render_box_line "  ${UI_MUTED}• ${cfg_home}/niri/ (niri_aether.kdl include + .aether.bak)${UI_RST}" "${box_w}" ;;
        sway) ui_render_box_line "  ${UI_MUTED}• ${cfg_home}/sway/ (sway-aether-binds include + .aether.bak)${UI_RST}" "${box_w}" ;;
        river) ui_render_box_line "  ${UI_MUTED}• River: ${state_home}/aether/generated/river/aether-theme.sh (init untouched)${UI_RST}" "${box_w}" ;;
        labwc) ui_render_box_line "  ${UI_MUTED}• LabWC: ${state_home}/aether/generated/labwc/themerc-override (rc.xml untouched)${UI_RST}" "${box_w}" ;;
        mangowc) ui_render_box_line "  ${UI_MUTED}• MangoWC: ${state_home}/aether/generated/mangowc/aether-theme.conf (config.conf untouched)${UI_RST}" "${box_w}" ;;
        i3) ui_render_box_line "  ${UI_MUTED}• ${cfg_home}/i3/ (i3-aether-binds + isolated aether-theme.conf & picom.conf)${UI_RST}" "${box_w}" ;;
        *) ui_render_box_line "  ${UI_MUTED}• $(i18n_t plan_comp_manual)${UI_RST}" "${box_w}" ;;
    esac
    if [[ "${AETHER_INTEGRATION_PROFILE}" == "recommended" ]]; then
        ui_render_box_line "  ${UI_MUTED}• $(i18n_t plan_adapters_yes)${UI_RST}" "${box_w}"
    else
        ui_render_box_line "  ${UI_MUTED}• $(i18n_t plan_adapters_no)${UI_RST}" "${box_w}"
    fi
    ui_render_box_line "" "${box_w}"
    ui_render_box_line "${UI_OK}${UI_BOLD}[ $(i18n_t plan_phase2_readonly) ]${UI_RST}" "${box_w}"
    ui_render_box_bottom "${box_w}"
    ui_render_footer footer_controls_plan
}

run_change_plan_screen() {
    local key
    while true; do
        render_change_plan_summary
        key="$(ui_read_key)"
        case "${key}" in
            ENTER) return 0 ;;
            ESC) return 2 ;;
            QUIT|EOF) return 1 ;;
        esac
    done
}
