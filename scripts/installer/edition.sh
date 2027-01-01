#!/usr/bin/env bash

declare -gra AETHER_EDITION_ORDER=(
    hyprland niri sway river labwc mangowc i3 bspwm openbox qtile awesome
)

AETHER_SELECTED_EDITION="auto"
AETHER_EDITION_ID=""
AETHER_EDITION_DISPLAY=""
AETHER_EDITION_TIER=""
AETHER_EDITION_WAYLAND_SHELL="true"
AETHER_EDITION_BRIDGE=""
AETHER_EDITION_SUMMARY=""
declare -ga AETHER_EDITION_SNIPPETS=()

edition_validate_arg() {
    local candidate="${1:-}"
    if [[ -z "${candidate}" || "${candidate}" == "auto" ]]; then
        return 0
    fi
    local item
    for item in "${AETHER_EDITION_ORDER[@]}"; do
        [[ "${item}" == "${candidate}" ]] && return 0
    done
    return 1
}

edition_detect_auto() {
    local desktop_lc
    desktop_lc="$(printf '%s %s %s' "${XDG_CURRENT_DESKTOP:-}" "${XDG_SESSION_DESKTOP:-}" "${DESKTOP_SESSION:-}" | tr '[:upper:]' '[:lower:]')"
    if [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" || "${desktop_lc}" == *hyprland* ]]; then
        printf 'hyprland\n'
    elif [[ -n "${NIRI_SOCKET:-}" || "${desktop_lc}" == *niri* ]]; then
        printf 'niri\n'
    elif [[ -n "${SWAYSOCK:-}" || "${desktop_lc}" == *sway* ]]; then
        printf 'sway\n'
    elif [[ -n "${RIVER_SOCKET:-}" || -n "${RIVER_ENV:-}" || "${desktop_lc}" == *river* ]]; then
        printf 'river\n'
    elif [[ -n "${LABWC_PID:-}" || "${desktop_lc}" == *labwc* ]]; then
        printf 'labwc\n'
    elif [[ -n "${MANGOWC_SOCKET:-}" || -n "${MANGOWC:-}" || "${desktop_lc}" == *mango* ]]; then
        printf 'mangowc\n'
    elif [[ -n "${I3SOCK:-}" || "${desktop_lc}" == *i3* ]]; then
        printf 'i3\n'
    elif [[ -n "${BSPWM_SOCKET:-}" || "${desktop_lc}" == *bspwm* ]]; then
        printf 'bspwm\n'
    elif [[ "${desktop_lc}" == *openbox* ]]; then
        printf 'openbox\n'
    elif [[ -n "${QTILE_SOCKET:-}" || -n "${QTILE_XEPHYR:-}" || "${desktop_lc}" == *qtile* ]]; then
        printf 'qtile\n'
    elif [[ "${desktop_lc}" == *awesome* ]]; then
        printf 'awesome\n'
    else
        printf 'hyprland\n'
    fi
}

edition_load_manifest() {
    local repo_root="$1"
    local ed_name="$2"
    local manifest="${repo_root}/editions/${ed_name}/edition.json"
    AETHER_EDITION_SNIPPETS=()
    [[ -f "${manifest}" ]] || return 1
    command -v python3 >/dev/null 2>&1 || return 1

    local parsed
    parsed="$(python3 -c '
import json, sys
with open(sys.argv[1], "r", encoding="utf-8") as fh:
    doc = json.load(fh)
print("ID\t" + doc["id"])
print("DISPLAY\t" + doc["display_name"])
print("TIER\t" + doc["tier"])
print("WAYLAND\t" + str(doc["requires_wayland_shell"]).lower())
print("BRIDGE\t" + doc["bridge_include"])
print("SUMMARY\t" + doc["philosophy_summary"])
for sn in doc.get("config_snippets", []):
    print("SNIPPET\t" + sn)
' "${manifest}")" || return 1

    local k v
    while IFS=$'\t' read -r k v; do
        case "${k}" in
            ID) AETHER_EDITION_ID="${v}" ;;
            DISPLAY) AETHER_EDITION_DISPLAY="${v}" ;;
            TIER) AETHER_EDITION_TIER="${v}" ;;
            WAYLAND) AETHER_EDITION_WAYLAND_SHELL="${v}" ;;
            BRIDGE) AETHER_EDITION_BRIDGE="${v}" ;;
            SUMMARY) AETHER_EDITION_SUMMARY="${v}" ;;
            SNIPPET) AETHER_EDITION_SNIPPETS+=("${v}") ;;
        esac
    done <<< "${parsed}"
    return 0
}

edition_detect_swayfx_binary() {
    if command -v swayfx >/dev/null 2>&1; then
        return 0
    fi
    if command -v sway >/dev/null 2>&1; then
        local ver
        ver="$(sway --version 2>/dev/null || true)"
        if [[ "${ver,,}" == *swayfx* || "${ver,,}" == *sway-fx* ]]; then
            return 0
        fi
    fi
    return 1
}

edition_resolve_selected() {
    local repo_root="$1"
    local requested="${2:-auto}"
    if [[ -z "${requested}" || "${requested}" == "auto" ]]; then
        AETHER_SELECTED_EDITION="$(edition_detect_auto)"
    else
        AETHER_SELECTED_EDITION="${requested}"
    fi
    AETHER_SELECTED_COMPOSITOR="${AETHER_SELECTED_EDITION}"
    edition_load_manifest "${repo_root}" "${AETHER_SELECTED_EDITION}" || true
    if [[ "${AETHER_SELECTED_EDITION}" == "sway" ]] && edition_detect_swayfx_binary; then
        AETHER_EDITION_ID="aether-swayfx"
        AETHER_EDITION_DISPLAY="Aether-SwayFX"
        AETHER_EDITION_SUMMARY="Compact keyboard-first bar, binding modes & layouts, dock off, adaptive SwayFX glass blur & corners."
    fi
}

edition_print_helpers() {
    local ed="${AETHER_SELECTED_EDITION:-}"
    local -a helpers=()
    case "${ed}" in
        labwc) helpers=(labwc quickshell grim slurp wl-copy) ;;
        mangowc) helpers=(mangowc mmsg quickshell grim slurp wl-copy) ;;
        river) helpers=(river riverctl rivertile quickshell grim slurp wl-copy) ;;
        i3) helpers=(i3-msg picom xrdb feh xwallpaper maim xclip i3lock-color i3lock) ;;
        bspwm) helpers=(bspc sxhkd picom xrdb feh xwallpaper maim xclip i3lock-color i3lock) ;;
        openbox) helpers=(openbox picom xrdb feh xwallpaper maim xclip i3lock-color i3lock) ;;
        qtile) helpers=(qtile picom xrdb feh xwallpaper maim xclip i3lock-color i3lock) ;;
        awesome) helpers=(awesome-client picom xrdb feh xwallpaper maim xclip i3lock-color i3lock) ;;
        *) return 0 ;;
    esac
    local line="" bin status
    for bin in "${helpers[@]}"; do
        if command -v "${bin}" >/dev/null 2>&1; then
            status="ok"
        else
            status="missing"
        fi
        line+="${bin}:${status} "
    done
    printf '  Helper binaries:        %s\n' "${line% }"
}

edition_print_install_plan() {
    printf '\n=== Selected Edition Plan: %s (%s) ===\n' \
        "${AETHER_EDITION_DISPLAY:-${AETHER_SELECTED_EDITION}}" \
        "${AETHER_EDITION_ID:-aether-${AETHER_SELECTED_EDITION}}"
    printf '  Tier:                   %s\n' "${AETHER_EDITION_TIER:-unknown}"
    printf '  Philosophy:             %s\n' "${AETHER_EDITION_SUMMARY:-}"
    if [[ "${AETHER_EDITION_WAYLAND_SHELL}" == "true" ]]; then
        printf '  Services:               aetherd.service + aether-shell.service (Wayland)\n'
    else
        printf '  Services:               aetherd.service ONLY (skips Wayland aether-shell.service)\n'
        printf '  Note:                   Tier 3 Daemon & Native Theme Bridge Mode (no Quickshell required)\n'
    fi
    if (( ${#AETHER_EDITION_SNIPPETS[@]} > 0 )); then
        local sn
        for sn in "${AETHER_EDITION_SNIPPETS[@]}"; do
            printf '  Config snippet:         %s\n' "${sn}"
        done
    else
        printf '  Config snippet:         (none; isolated runtime overrides only)\n'
    fi
    printf '  1-line bridge include:  %s\n' "${AETHER_EDITION_BRIDGE:-}"
    edition_print_helpers
}
