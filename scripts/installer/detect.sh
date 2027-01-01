#!/usr/bin/env bash

AETHER_DISTRO_ID="other"
AETHER_DISTRO_NAME=""
AETHER_DISTRO_FAMILY="other"
AETHER_PKG_HELPER=""
AUR_HELPER_MISSING=0
IS_NIXOS=0
IS_TTY=0
IS_APT_DISTRO=0
APT_COMPAT_CLASS="none"
APT_SUPPORT_STATUS="none"
APT_SUPPORT_REASON=""
AETHER_VERSION_ID=""
AETHER_VERSION_CODENAME=""

detect_apt_compatibility() {
    local id="${1:-}"
    local version_id="${2:-}"
    local codename="${3:-}"
    local id_like="${4:-}"

    APT_COMPAT_CLASS="none"
    APT_SUPPORT_STATUS="none"
    APT_SUPPORT_REASON=""
    IS_APT_DISTRO=0

    case "${id}" in
        linuxmint|elementary|zorin|pop)
            IS_APT_DISTRO=1
            APT_COMPAT_CLASS="unsupported_old_apt_wayland"
            APT_SUPPORT_STATUS="unsupported"
            APT_SUPPORT_REASON="${id} ships older Qt6/Quickshell packages than required for Tier 1/2 Wayland editions."
            return 0
            ;;
        ubuntu)
            IS_APT_DISTRO=1
            local major="${version_id%%.*}"
            local minor="${version_id#*.}"
            minor="${minor%%.*}"
            if [[ "${major}" =~ ^[0-9]+$ && "${minor}" =~ ^[0-9]+$ ]]; then
                if (( major > 24 || (major == 24 && minor >= 10) )); then
                    APT_COMPAT_CLASS="ubuntu_24_10_plus"
                    APT_SUPPORT_STATUS="supported"
                    APT_SUPPORT_REASON="Ubuntu ${version_id} detected (assisted apt-get + --prebuilt mode)."
                    return 0
                fi
            fi
            APT_COMPAT_CLASS="unsupported_old_apt_wayland"
            APT_SUPPORT_STATUS="unsupported"
            APT_SUPPORT_REASON="Ubuntu ${version_id:-unknown} is <= 24.04; Qt6/Quickshell packages are too old for Tier 1/2 Wayland editions."
            return 0
            ;;
        debian)
            IS_APT_DISTRO=1
            case "${codename,,}" in
                trixie|forky|sid|testing|unstable)
                    APT_COMPAT_CLASS="debian_testing_sid"
                    APT_SUPPORT_STATUS="supported"
                    APT_SUPPORT_REASON="Debian Testing/Sid (${codename}) detected (assisted apt-get + --prebuilt mode)."
                    return 0
                    ;;
            esac
            if [[ -z "${version_id}" ]]; then
                APT_COMPAT_CLASS="debian_testing_sid"
                APT_SUPPORT_STATUS="supported"
                APT_SUPPORT_REASON="Debian Rolling/Testing detected (assisted apt-get + --prebuilt mode)."
                return 0
            fi
            APT_COMPAT_CLASS="unsupported_old_apt_wayland"
            APT_SUPPORT_STATUS="unsupported"
            APT_SUPPORT_REASON="Debian Stable (${version_id}${codename:+ / ${codename}}) ships older Qt6/Quickshell packages than required for Tier 1/2 Wayland editions."
            return 0
            ;;
    esac

    if [[ "${id_like}" == *debian* || "${id_like}" == *ubuntu* ]]; then
        IS_APT_DISTRO=1
        APT_COMPAT_CLASS="unsupported_old_apt_wayland"
        APT_SUPPORT_STATUS="unsupported"
        APT_SUPPORT_REASON="Debian/Ubuntu derivative (${id:-unknown}) is not verified for Qt6/Quickshell on Tier 1/2 Wayland editions."
    fi
}

detect_apt_support_level() {
    detect_apt_compatibility "$@"
}

apt_edition_is_supported() {
    if [[ "${APT_COMPAT_CLASS:-none}" != "unsupported_old_apt_wayland" ]]; then
        return 0
    fi
    if [[ "${AETHER_EDITION_WAYLAND_SHELL:-true}" == "false" ]]; then
        return 0
    fi
    return 1
}

apt_print_compatibility_plan() {
    [[ "${IS_APT_DISTRO:-0}" -eq 1 ]] || return 0
    printf '\n=== APT Compatibility (%s) ===\n' "${APT_COMPAT_CLASS}"
    printf '  Distribution:           %s (%s %s)\n' \
        "${AETHER_DISTRO_NAME}" "${AETHER_VERSION_ID:-rolling}" "${AETHER_VERSION_CODENAME:-}"
    if [[ "${APT_COMPAT_CLASS}" == "unsupported_old_apt_wayland" ]]; then
        if apt_edition_is_supported; then
            printf '  Tier 3 Status:          ALLOWED (prebuilt Rust binaries only; no Quickshell required)\n'
            printf '  Note:                   %s\n' "${APT_SUPPORT_REASON}"
            printf '  Suggested command:      ./install.sh --edition %s --prebuilt\n' "${AETHER_SELECTED_EDITION}"
        else
            printf '  Tier 1/2 Status:        REFUSED (Qt6/Quickshell unavailable on this base; apt sources untouched)\n'
            printf '  Reason:                 %s\n' "${APT_SUPPORT_REASON}"
            printf '  Alternatives:           Upgrade to Ubuntu 24.10+ / Debian Testing (Trixie/Sid), or choose a Tier 3 edition (i3, bspwm, openbox, qtile, awesome) with --prebuilt.\n'
        fi
    else
        printf '  Status:                 SUPPORTED (assisted apt-get + verified --prebuilt mode)\n'
        printf '  Reason:                 %s\n' "${APT_SUPPORT_REASON}"
        if ! apt_check_qt6_quickshell_available; then
            printf '  Assisted apt-get deps:  sudo apt-get update && sudo apt-get install -y curl zstd ca-certificates qt6-base-dev qt6-shadertools-dev qml6-module-qtquick\n'
        fi
    fi
}

apt_check_qt6_quickshell_available() {
    local has_qt6=0 has_qs=0
    if command -v quickshell >/dev/null 2>&1; then
        has_qs=1
    fi
    if command -v qsb >/dev/null 2>&1 || [[ -x /usr/lib/qt6/bin/qsb ]]; then
        has_qt6=1
    fi
    if [[ "${has_qt6}" -eq 1 && "${has_qs}" -eq 1 ]]; then
        return 0
    fi
    return 1
}

detect_distro_full() {
    local os_release="${AETHER_OS_RELEASE_PATH:-${AETHER_TEST_OS_RELEASE:-/etc/os-release}}"
    local raw_id=""
    local raw_id_like=""
    local raw_pretty=""
    local raw_version_id=""
    local raw_codename=""

    if [[ -r "${os_release}" ]]; then
        while IFS='=' read -r k v; do
            v="${v#\"}"
            v="${v%\"}"
            case "${k}" in
                ID) raw_id="${v,,}" ;;
                ID_LIKE) raw_id_like="${v,,}" ;;
                PRETTY_NAME) raw_pretty="${v}" ;;
                VERSION_ID) raw_version_id="${v}" ;;
                VERSION_CODENAME) raw_codename="${v,,}" ;;
            esac
        done < "${os_release}"
    fi

    AETHER_VERSION_ID="${raw_version_id}"
    AETHER_VERSION_CODENAME="${raw_codename}"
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
        ubuntu)
            AETHER_DISTRO_ID="ubuntu"
            AETHER_DISTRO_NAME="${raw_pretty:-Ubuntu}"
            AETHER_DISTRO_FAMILY="debian"
            ;;
        debian)
            AETHER_DISTRO_ID="debian"
            AETHER_DISTRO_NAME="${raw_pretty:-Debian}"
            AETHER_DISTRO_FAMILY="debian"
            ;;
        linuxmint)
            AETHER_DISTRO_ID="linuxmint"
            AETHER_DISTRO_NAME="${raw_pretty:-Linux Mint}"
            AETHER_DISTRO_FAMILY="debian"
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
            elif [[ "${raw_id_like}" == *debian* || "${raw_id_like}" == *ubuntu* ]]; then
                AETHER_DISTRO_ID="${raw_id:-debian}"
                AETHER_DISTRO_NAME="${raw_pretty:-Debian-based}"
                AETHER_DISTRO_FAMILY="debian"
            else
                AETHER_DISTRO_ID="other"
                AETHER_DISTRO_NAME="${raw_pretty:-$(i18n_t distro_other)}"
                AETHER_DISTRO_FAMILY="other"
            fi
            ;;
    esac

    detect_apt_support_level "${raw_id}" "${raw_version_id}" "${raw_codename}" "${raw_id_like}"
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
    for candidate in dnf zypper nix apt-get paru yay pacman; do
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
