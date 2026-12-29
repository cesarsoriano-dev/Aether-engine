#!/usr/bin/env bash

AETHER_DISTRO_ID="other"
AETHER_DISTRO_NAME=""
AETHER_DISTRO_FAMILY="other"
AETHER_PKG_HELPER=""
AUR_HELPER_MISSING=0
IS_NIXOS=0
IS_TTY=0

detect_distro_full() {
    local os_release="${AETHER_TEST_OS_RELEASE:-/etc/os-release}"
    local raw_id=""
    local raw_id_like=""
    local raw_pretty=""

    if [[ -r "${os_release}" ]]; then
        while IFS='=' read -r k v; do
            v="${v#\"}"
            v="${v%\"}"
            case "${k}" in
                ID) raw_id="${v,,}" ;;
                ID_LIKE) raw_id_like="${v,,}" ;;
                PRETTY_NAME) raw_pretty="${v}" ;;
            esac
        done < "${os_release}"
    fi

    IS_NIXOS=0
    case "${raw_id}" in
        cachyos)
            AETHER_DISTRO_ID="cachyos"
            AETHER_DISTRO_NAME="CachyOS"
            AETHER_DISTRO_FAMILY="arch"
            ;;
        arch)
            AETHER_DISTRO_ID="arch"
            AETHER_DISTRO_NAME="Arch Linux"
            AETHER_DISTRO_FAMILY="arch"
            ;;
        endeavouros)
            AETHER_DISTRO_ID="endeavouros"
            AETHER_DISTRO_NAME="EndeavourOS"
            AETHER_DISTRO_FAMILY="arch"
            ;;
        fedora)
            AETHER_DISTRO_ID="fedora"
            AETHER_DISTRO_NAME="Fedora"
            AETHER_DISTRO_FAMILY="fedora"
            ;;
        opensuse*|suse|tumbleweed|leap)
            AETHER_DISTRO_ID="opensuse"
            AETHER_DISTRO_NAME="openSUSE"
            AETHER_DISTRO_FAMILY="opensuse"
            ;;
        nixos)
            AETHER_DISTRO_ID="nixos"
            AETHER_DISTRO_NAME="NixOS"
            AETHER_DISTRO_FAMILY="nixos"
            IS_NIXOS=1
            ;;
        *)
            if [[ "${raw_id_like}" == *arch* ]]; then
                AETHER_DISTRO_ID="arch"
                AETHER_DISTRO_NAME="${raw_pretty:-Arch-based}"
                AETHER_DISTRO_FAMILY="arch"
            elif [[ "${raw_id_like}" == *fedora* ]]; then
                AETHER_DISTRO_ID="fedora"
                AETHER_DISTRO_NAME="${raw_pretty:-Fedora-based}"
                AETHER_DISTRO_FAMILY="fedora"
            elif [[ "${raw_id_like}" == *suse* ]]; then
                AETHER_DISTRO_ID="opensuse"
                AETHER_DISTRO_NAME="${raw_pretty:-openSUSE-based}"
                AETHER_DISTRO_FAMILY="opensuse"
            else
                AETHER_DISTRO_ID="other"
                AETHER_DISTRO_NAME="${raw_pretty:-$(i18n_t distro_other)}"
                AETHER_DISTRO_FAMILY="other"
            fi
            ;;
    esac

    AETHER_DETECTED_DISTRO="${AETHER_DISTRO_NAME}"
}

detect_pkg_helper_full() {
    AUR_HELPER_MISSING=0
    AETHER_PKG_HELPER=""

    if [[ "${IS_NIXOS}" -eq 1 ]]; then
        if command -v nix >/dev/null 2>&1; then
            AETHER_PKG_HELPER="nix"
        else
            AETHER_PKG_HELPER="nix"
        fi
        AETHER_DETECTED_HELPER="${AETHER_PKG_HELPER}"
        return 0
    fi

    if [[ "${AETHER_DISTRO_FAMILY}" == "arch" ]]; then
        if [[ "${AETHER_TEST_NO_AUR_HELPER:-0}" != "1" ]]; then
            if command -v paru >/dev/null 2>&1; then
                AETHER_PKG_HELPER="paru"
            elif command -v yay >/dev/null 2>&1; then
                AETHER_PKG_HELPER="yay"
            fi
        fi
        if [[ -z "${AETHER_PKG_HELPER}" ]]; then
            AUR_HELPER_MISSING=1
            if command -v pacman >/dev/null 2>&1; then
                AETHER_PKG_HELPER="pacman"
            else
                AETHER_PKG_HELPER="$(i18n_t helper_none)"
            fi
        fi
        AETHER_DETECTED_HELPER="${AETHER_PKG_HELPER}"
        return 0
    fi

    local candidate
    for candidate in dnf zypper nix paru yay pacman; do
        if command -v "${candidate}" >/dev/null 2>&1; then
            AETHER_PKG_HELPER="${candidate}"
            AETHER_DETECTED_HELPER="${candidate}"
            return 0
        fi
    done

    AETHER_PKG_HELPER="$(i18n_t helper_none)"
    AETHER_DETECTED_HELPER="${AETHER_PKG_HELPER}"
}

detect_session_tty() {
    if [[ "${AETHER_TEST_FORCE_TTY:-0}" == "1" ]]; then
        IS_TTY=1
    elif [[ -z "${WAYLAND_DISPLAY:-}" && -z "${DISPLAY:-}" ]]; then
        IS_TTY=1
    else
        IS_TTY=0
    fi
}

detect_environment_all() {
    detect_distro_full
    detect_pkg_helper_full
    detect_session_tty
}

render_distro_screen() {
    local box_w=76
    local cols
    cols="$(ui_term_cols)"
    (( cols < 80 )) && box_w=$(( cols - 4 ))
    (( box_w < 40 )) && box_w=40

    local session_label
    if [[ "${IS_TTY}" -eq 1 ]]; then
        session_label="${UI_WARN}$(i18n_t session_tty_label)${UI_RST}"
    elif [[ -n "${WAYLAND_DISPLAY:-}" ]]; then
        session_label="${UI_OK}Wayland (${WAYLAND_DISPLAY})${UI_RST}"
    else
        session_label="${UI_ACCENT}X11 (${DISPLAY:-:0})${UI_RST}"
    fi

    ui_clear
    ui_render_banner "${AETHER_DETECTED_THEMES_COUNT}" "${OPT_DRY_RUN}"
    ui_render_box_top "$(i18n_t screen_distro_title)" "${box_w}"
    ui_render_box_line "${UI_MUTED}$(i18n_t screen_distro_subtitle)${UI_RST}" "${box_w}"
    ui_render_box_line "" "${box_w}"
    ui_render_box_line "$(i18n_t stub_preflight_distro): ${UI_ACCENT}${UI_BOLD}${AETHER_DISTRO_NAME}${UI_RST} ${UI_MUTED}(${AETHER_DISTRO_ID})${UI_RST}" "${box_w}"
    ui_render_box_line "$(i18n_t stub_preflight_helper): ${UI_ACCENT}${UI_BOLD}${AETHER_PKG_HELPER}${UI_RST}" "${box_w}"
    ui_render_box_line "$(i18n_t label_session_type): ${session_label}" "${box_w}"

    if [[ "${IS_NIXOS}" -eq 1 ]]; then
        ui_render_box_line "" "${box_w}"
        ui_render_box_line "${UI_ACCENT2}${UI_BOLD}[ NixOS ]${UI_RST} $(i18n_t notice_nixos)" "${box_w}"
    fi
    if [[ "${AUR_HELPER_MISSING}" -eq 1 ]]; then
        ui_render_box_line "" "${box_w}"
        ui_render_box_line "${UI_WARN}${UI_BOLD}[ AUR ]${UI_RST} $(i18n_t notice_aur_missing)" "${box_w}"
    fi
    if [[ "${IS_TTY}" -eq 1 ]]; then
        ui_render_box_line "" "${box_w}"
        ui_render_box_line "${UI_WARN}${UI_BOLD}[ TTY ]${UI_RST} $(i18n_t notice_tty)" "${box_w}"
    fi

    ui_render_box_line "" "${box_w}"
    ui_render_box_bottom "${box_w}"
    ui_render_footer footer_controls_wizard
}

run_distro_screen() {
    local key
    while true; do
        render_distro_screen
        key="$(ui_read_key)"
        case "${key}" in
            ENTER) return 0 ;;
            ESC) return 2 ;;
            QUIT|EOF) return 1 ;;
        esac
    done
}
