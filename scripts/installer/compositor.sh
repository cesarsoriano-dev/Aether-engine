#!/usr/bin/env bash

AETHER_DETECTED_COMPOSITOR_ID="base"
AETHER_SELECTED_COMPOSITOR=""
declare -ga AETHER_CONFLICT_DAEMONS=()

declare -gra AETHER_COMPOSITOR_ORDER=(hyprland niri sway river labwc mangowc i3 base)

compositor_detect_active() {
    local desktop_lc
    desktop_lc="$(printf '%s %s' "${XDG_CURRENT_DESKTOP:-}" "${DESKTOP_SESSION:-}" | tr '[:upper:]' '[:lower:]')"

    if [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]]; then
        AETHER_DETECTED_COMPOSITOR_ID="hyprland"
        AETHER_DETECTED_COMPOSITOR="Hyprland"
    elif [[ -n "${NIRI_SOCKET:-}" ]]; then
        AETHER_DETECTED_COMPOSITOR_ID="niri"
        AETHER_DETECTED_COMPOSITOR="Niri"
    elif [[ -n "${SWAYSOCK:-}" ]]; then
        AETHER_DETECTED_COMPOSITOR_ID="sway"
        AETHER_DETECTED_COMPOSITOR="Sway"
    elif [[ "${desktop_lc}" == *river* ]]; then
        AETHER_DETECTED_COMPOSITOR_ID="river"
        AETHER_DETECTED_COMPOSITOR="River"
    elif [[ "${desktop_lc}" == *labwc* ]]; then
        AETHER_DETECTED_COMPOSITOR_ID="labwc"
        AETHER_DETECTED_COMPOSITOR="LabWC"
    elif [[ "${desktop_lc}" == *mango* ]]; then
        AETHER_DETECTED_COMPOSITOR_ID="mangowc"
        AETHER_DETECTED_COMPOSITOR="MangoWC"
    elif [[ -n "${I3SOCK:-}" ]]; then
        AETHER_DETECTED_COMPOSITOR_ID="i3"
        AETHER_DETECTED_COMPOSITOR="i3 (X11)"
    elif [[ "${IS_TTY:-0}" -eq 1 || ( -z "${WAYLAND_DISPLAY:-}" && -z "${DISPLAY:-}" ) ]]; then
        AETHER_DETECTED_COMPOSITOR_ID="base"
        AETHER_DETECTED_COMPOSITOR="$(i18n_t comp_tty)"
    else
        AETHER_DETECTED_COMPOSITOR_ID="base"
        AETHER_DETECTED_COMPOSITOR="${XDG_CURRENT_DESKTOP:-$(i18n_t comp_tty)}"
    fi

    if [[ -z "${AETHER_SELECTED_COMPOSITOR}" ]]; then
        if [[ "${AETHER_DETECTED_COMPOSITOR_ID}" == "base" ]]; then
            AETHER_SELECTED_COMPOSITOR="hyprland"
        else
            AETHER_SELECTED_COMPOSITOR="${AETHER_DETECTED_COMPOSITOR_ID}"
        fi
    fi
}

compositor_detect_conflicts() {
    AETHER_CONFLICT_DAEMONS=()
    if ! command -v pgrep >/dev/null 2>&1; then
        return 0
    fi
    local proc
    for proc in waybar swaync mako dunst hyprpanel ags; do
        if pgrep -x "${proc}" >/dev/null 2>&1; then
            AETHER_CONFLICT_DAEMONS+=("${proc}")
        fi
    done
}

compositor_label_for_id() {
    case "${1:-base}" in
        hyprland) i18n_t comp_opt_hyprland ;;
        niri) i18n_t comp_opt_niri ;;
        sway) i18n_t comp_opt_sway ;;
        river) i18n_t comp_opt_river ;;
        labwc) i18n_t comp_opt_labwc ;;
        mangowc) i18n_t comp_opt_mangowc ;;
        i3) i18n_t comp_opt_i3 ;;
        *) i18n_t comp_opt_base ;;
    esac
}

render_compositor_screen() {
    local selected_idx="${1:-0}"
    local box_w=76
    local cols
    cols="$(ui_term_cols)"
    (( cols < 80 )) && box_w=$(( cols - 4 ))
    (( box_w < 40 )) && box_w=40

    local -a labels=(
        "$(i18n_t comp_opt_hyprland)"
        "$(i18n_t comp_opt_niri)"
        "$(i18n_t comp_opt_sway)"
        "$(i18n_t comp_opt_river)"
        "$(i18n_t comp_opt_labwc)"
        "$(i18n_t comp_opt_mangowc)"
        "$(i18n_t comp_opt_i3)"
        "$(i18n_t comp_opt_base)"
    )
    local -a descs=(
        "$(i18n_t comp_desc_hyprland)"
        "$(i18n_t comp_desc_niri)"
        "$(i18n_t comp_desc_sway)"
        "$(i18n_t comp_desc_river)"
        "$(i18n_t comp_desc_labwc)"
        "$(i18n_t comp_desc_mangowc)"
        "$(i18n_t comp_desc_i3)"
        "$(i18n_t comp_desc_base)"
    )

    ui_clear
    ui_render_banner "${AETHER_DETECTED_THEMES_COUNT}" "${OPT_DRY_RUN}"
    ui_render_box_top "$(i18n_t screen_comp_title)" "${box_w}"
    ui_render_box_line "${UI_MUTED}$(i18n_tf screen_comp_subtitle "${AETHER_DETECTED_COMPOSITOR}")${UI_RST}" "${box_w}"
    ui_render_box_line "" "${box_w}"

    local i cid ptr badge
    for i in "${!AETHER_COMPOSITOR_ORDER[@]}"; do
        cid="${AETHER_COMPOSITOR_ORDER[i]}"
        badge=""
        if [[ "${cid}" == "${AETHER_DETECTED_COMPOSITOR_ID}" && "${cid}" != "base" ]]; then
            badge=" ${UI_OK}[$(i18n_t tag_detected)]${UI_RST}"
        fi
        if [[ "${i}" -eq "${selected_idx}" ]]; then
            ptr="${UI_ACCENT}${UI_PTR}${UI_RST}"
            ui_render_box_line "${ptr} ${UI_ACCENT}${UI_BOLD}$((i + 1)). ${labels[i]}${UI_RST}${badge}" "${box_w}"
            ui_render_box_line "     ${UI_MUTED}${descs[i]}${UI_RST}" "${box_w}"
        else
            ui_render_box_line "  $((i + 1)). ${labels[i]}${badge}" "${box_w}"
        fi
    done

    ui_render_box_line "" "${box_w}"
    if (( ${#AETHER_CONFLICT_DAEMONS[@]} > 0 )); then
        local conflicts_str
        conflicts_str="$(IFS=', '; printf '%s' "${AETHER_CONFLICT_DAEMONS[*]}")"
        ui_render_box_line "${UI_WARN}${UI_BOLD}$(i18n_t label_conflicts):${UI_RST} ${UI_WARN}${conflicts_str}${UI_RST}" "${box_w}"
        ui_render_box_line "${UI_MUTED}$(i18n_t notice_conflicts_passive)${UI_RST}" "${box_w}"
    else
        ui_render_box_line "${UI_OK}$(i18n_t label_conflicts_none)${UI_RST}" "${box_w}"
    fi

    ui_render_box_line "" "${box_w}"
    ui_render_box_bottom "${box_w}"
    ui_render_footer footer_controls_wizard
}

run_compositor_screen() {
    local idx=0
    local i
    for i in "${!AETHER_COMPOSITOR_ORDER[@]}"; do
        if [[ "${AETHER_COMPOSITOR_ORDER[i]}" == "${AETHER_SELECTED_COMPOSITOR}" ]]; then
            idx="${i}"
            break
        fi
    done

    local total="${#AETHER_COMPOSITOR_ORDER[@]}"
    local key num
    while true; do
        render_compositor_screen "${idx}"
        key="$(ui_read_key)"
        case "${key}" in
            UP) idx=$(( (idx - 1 + total) % total )) ;;
            DOWN) idx=$(( (idx + 1) % total )) ;;
            NUM:*)
                num="${key#NUM:}"
                if (( num >= 1 && num <= total )); then
                    idx=$((num - 1))
                    AETHER_SELECTED_COMPOSITOR="${AETHER_COMPOSITOR_ORDER[idx]}"
                    return 0
                fi
                ;;
            ENTER)
                AETHER_SELECTED_COMPOSITOR="${AETHER_COMPOSITOR_ORDER[idx]}"
                return 0
                ;;
            ESC)
                AETHER_SELECTED_COMPOSITOR="${AETHER_COMPOSITOR_ORDER[idx]}"
                return 2
                ;;
            QUIT|EOF)
                return 1
                ;;
        esac
    done
}
