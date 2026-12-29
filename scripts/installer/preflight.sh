#!/usr/bin/env bash

AETHER_DETECTED_DISTRO=""
AETHER_DETECTED_HELPER=""
AETHER_DETECTED_COMPOSITOR=""
AETHER_DETECTED_THEMES_COUNT=0
AETHER_MIN_DISK_MIB=500

preflight_guard_not_root() {
    if [[ "${EUID:-$(id -u)}" -eq 0 && "${AETHER_INSTALLER_ALLOW_ROOT_FOR_TEST:-0}" != "1" ]]; then
        return 1
    fi
    return 0
}

preflight_detect_distro() {
    local os_release="${1:-/etc/os-release}"
    local id=""
    local name=""
    if [[ -r "${os_release}" ]]; then
        while IFS='=' read -r k v; do
            v="${v#\"}"
            v="${v%\"}"
            case "${k}" in
                ID) id="${v,,}" ;;
                PRETTY_NAME) name="${v}" ;;
            esac
        done < "${os_release}"
    fi

    case "${id}" in
        cachyos) AETHER_DETECTED_DISTRO="CachyOS" ;;
        arch) AETHER_DETECTED_DISTRO="Arch Linux" ;;
        endeavouros) AETHER_DETECTED_DISTRO="EndeavourOS" ;;
        fedora) AETHER_DETECTED_DISTRO="Fedora" ;;
        opensuse*|suse|tumbleweed|leap) AETHER_DETECTED_DISTRO="openSUSE" ;;
        nixos) AETHER_DETECTED_DISTRO="NixOS" ;;
        *)
            if [[ -n "${name}" ]]; then
                AETHER_DETECTED_DISTRO="${name%% *}"
            else
                AETHER_DETECTED_DISTRO="$(i18n_t distro_other)"
            fi
            ;;
    esac
    printf '%s\n' "${AETHER_DETECTED_DISTRO}"
}

preflight_detect_helper() {
    local candidate
    for candidate in paru yay pacman dnf zypper nix; do
        if command -v "${candidate}" >/dev/null 2>&1; then
            AETHER_DETECTED_HELPER="${candidate}"
            printf '%s\n' "${candidate}"
            return 0
        fi
    done
    AETHER_DETECTED_HELPER="$(i18n_t helper_none)"
    printf '%s\n' "${AETHER_DETECTED_HELPER}"
    return 0
}

preflight_detect_compositor() {
    if [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]]; then
        AETHER_DETECTED_COMPOSITOR="Hyprland"
    elif [[ -n "${NIRI_SOCKET:-}" ]]; then
        AETHER_DETECTED_COMPOSITOR="Niri"
    elif [[ -n "${SWAYSOCK:-}" ]]; then
        AETHER_DETECTED_COMPOSITOR="Sway"
    elif [[ -n "${I3SOCK:-}" ]]; then
        AETHER_DETECTED_COMPOSITOR="i3 (X11)"
    elif [[ -z "${WAYLAND_DISPLAY:-}" && -z "${DISPLAY:-}" ]]; then
        AETHER_DETECTED_COMPOSITOR="$(i18n_t comp_tty)"
    elif [[ -n "${XDG_CURRENT_DESKTOP:-}" ]]; then
        AETHER_DETECTED_COMPOSITOR="${XDG_CURRENT_DESKTOP}"
    else
        AETHER_DETECTED_COMPOSITOR="$(i18n_t comp_tty)"
    fi
    printf '%s\n' "${AETHER_DETECTED_COMPOSITOR}"
}

preflight_count_themes() {
    local repo_root="${1:-.}"
    local themes_dir="${repo_root}/themes"
    local count=0
    local manifest
    if [[ -d "${themes_dir}" ]]; then
        shopt -s nullglob
        for manifest in "${themes_dir}"/*/manifest.json; do
            [[ -f "${manifest}" ]] && count=$((count + 1))
        done
        shopt -u nullglob
    fi
    AETHER_DETECTED_THEMES_COUNT="${count}"
    printf '%s\n' "${count}"
}

preflight_collect_summary() {
    local repo_root="${1:-.}"
    preflight_detect_distro >/dev/null
    preflight_detect_helper >/dev/null
    preflight_detect_compositor >/dev/null
    preflight_count_themes "${repo_root}" >/dev/null
}

check_disk_space() {
    local target_dir="${1:-${HOME}}"
    local min_mib="${2:-${AETHER_MIN_DISK_MIB}}"
    local avail_kib=0
    if command -v df >/dev/null 2>&1; then
        avail_kib="$(df -Pk "${target_dir}" 2>/dev/null | awk 'NR==2 {print $4}')"
    fi
    if [[ ! "${avail_kib}" =~ ^[0-9]+$ ]]; then
        return 1
    fi
    local avail_mib=$((avail_kib / 1024))
    printf '%s\n' "${avail_mib}"
    (( avail_mib >= min_mib ))
}

check_network() {
    local host="${1:-github.com}"
    local timeout_s="${2:-3}"
    if command -v curl >/dev/null 2>&1; then
        curl -fsSI --max-time "${timeout_s}" "https://${host}" >/dev/null 2>&1
        return $?
    fi
    if command -v getent >/dev/null 2>&1; then
        timeout "${timeout_s}" getent hosts "${host}" >/dev/null 2>&1
        return $?
    fi
    return 1
}
