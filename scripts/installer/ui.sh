#!/usr/bin/env bash

UI_COLOR_MODE="truecolor"
UI_UNICODE=1
UI_TERM_SAVED_STTY=""
UI_ACTIVE_TUI=0

UI_RST=""
UI_BOLD=""
UI_DIM=""
UI_MUTED=""
UI_ACCENT=""
UI_ACCENT2=""
UI_OK=""
UI_WARN=""
UI_ERR=""

declare -gra UI_PRISM_RGB=(
    "6;182;212"
    "34;156;232"
    "88;124;244"
    "139;92;246"
    "184;78;214"
    "236;72;153"
    "244;114;112"
    "245;158;11"
)

declare -gra UI_PRISM_256=(45 39 69 99 135 170 204 214)

declare -gra UI_BANNER_LINES=(
    " █████╗ ███████╗████████╗██╗  ██╗███████╗██████╗ "
    "██╔══██╗██╔════╝╚══██╔══╝██║  ██║██╔════╝██╔══██╗"
    "███████║█████╗     ██║   ███████║█████╗  ██████╔╝"
    "██╔══██║██╔══╝     ██║   ██╔══██║██╔══╝  ██╔══██╗"
    "██║  ██║███████╗   ██║   ██║  ██║███████╗██║  ██║"
    "╚═╝  ╚═╝╚══════╝   ╚═╝   ╚═╝  ╚═╝╚══════╝╚═╝  ╚═╝"
)

declare -gra UI_BANNER_ASCII=(
    "  ___   _____ _____ _   _ _____ ____  "
    " / _ \\ | ____|_   _| | | | ____|  _ \\ "
    "| |_| ||  _|   | | | |_| |  _| | |_) |"
    "|  _  || |___  | | |  _  | |___|  _ < "
    "|_| |_||_____| |_| |_| |_|_____|_| \\_\\"
)

ui_detect_capabilities() {
    local force_no_color="${1:-0}"
    local term_val="${TERM:-dumb}"
    local colorterm="${COLORTERM:-}"

    if [[ "${force_no_color}" -eq 1 || -n "${NO_COLOR:-}" || "${term_val}" == "dumb" ]]; then
        UI_COLOR_MODE="none"
    elif [[ "${term_val}" == "linux" ]]; then
        UI_COLOR_MODE="none"
    elif [[ "${colorterm}" == "truecolor" || "${colorterm}" == "24bit" || "${term_val}" == *kitty* || "${term_val}" == *ghostty* || "${term_val}" == *alacritty* || "${term_val}" == *foot* ]]; then
        UI_COLOR_MODE="truecolor"
    elif [[ "${term_val}" == *256color* ]]; then
        UI_COLOR_MODE="256"
    else
        UI_COLOR_MODE="none"
    fi

    local locale_val="${LC_ALL:-${LC_CTYPE:-${LANG:-}}}"
    if [[ "${term_val}" == "linux" ]] && [[ "${locale_val}" != *UTF-8* && "${locale_val}" != *utf8* ]]; then
        UI_UNICODE=0
    elif [[ "${locale_val}" == *UTF-8* || "${locale_val}" == *utf8* || "${locale_val}" == *UTF8* ]]; then
        UI_UNICODE=1
    else
        UI_UNICODE=0
    fi

    if [[ "${UI_COLOR_MODE}" == "truecolor" ]]; then
        UI_RST=$'\033[0m'
        UI_BOLD=$'\033[1m'
        UI_DIM=$'\033[2m'
        UI_MUTED=$'\033[38;2;148;163;184m'
        UI_ACCENT=$'\033[38;2;56;189;248m'
        UI_ACCENT2=$'\033[38;2;192;132;252m'
        UI_OK=$'\033[38;2;52;211;153m'
        UI_WARN=$'\033[38;2;251;191;36m'
        UI_ERR=$'\033[38;2;248;113;113m'
    elif [[ "${UI_COLOR_MODE}" == "256" ]]; then
        UI_RST=$'\033[0m'
        UI_BOLD=$'\033[1m'
        UI_DIM=$'\033[2m'
        UI_MUTED=$'\033[38;5;245m'
        UI_ACCENT=$'\033[38;5;45m'
        UI_ACCENT2=$'\033[38;5;135m'
        UI_OK=$'\033[38;5;78m'
        UI_WARN=$'\033[38;5;220m'
        UI_ERR=$'\033[38;5;203m'
    else
        UI_RST=""
        UI_BOLD=""
        UI_DIM=""
        UI_MUTED=""
        UI_ACCENT=""
        UI_ACCENT2=""
        UI_OK=""
        UI_WARN=""
        UI_ERR=""
    fi
}

ui_term_cols() {
    local cols="${COLUMNS:-}"
    if [[ ! "${cols}" =~ ^[0-9]+$ ]] && command -v tput >/dev/null 2>&1; then
        cols="$(tput cols 2>/dev/null || echo 80)"
    fi
    if [[ ! "${cols}" =~ ^[0-9]+$ ]] || (( cols < 40 )); then
        cols=80
    fi
    printf '%s\n' "${cols}"
}

ui_term_rows() {
    local rows="${LINES:-}"
    if [[ ! "${rows}" =~ ^[0-9]+$ ]] && command -v tput >/dev/null 2>&1; then
        rows="$(tput lines 2>/dev/null || echo 24)"
    fi
    if [[ ! "${rows}" =~ ^[0-9]+$ ]] || (( rows < 18 )); then
        rows=24
    fi
    printf '%s\n' "${rows}"
}

ui_enter_tui() {
    UI_ACTIVE_TUI=1
    if [[ -t 0 ]]; then
        UI_TERM_SAVED_STTY="$(stty -g 2>/dev/null || true)"
        stty -echo -icanon min 1 time 0 2>/dev/null || true
    fi
    if [[ -t 1 ]]; then
        printf '\033[?25l'
    fi
}

ui_restore_terminal() {
    if [[ "${UI_ACTIVE_TUI}" -eq 1 ]]; then
        if [[ -t 0 && -n "${UI_TERM_SAVED_STTY}" ]]; then
            stty "${UI_TERM_SAVED_STTY}" 2>/dev/null || stty sane 2>/dev/null || true
        elif [[ -t 0 ]]; then
            stty sane 2>/dev/null || true
        fi
        if [[ -t 1 ]]; then
            printf '\033[?25h%s' "${UI_RST}"
        fi
        UI_ACTIVE_TUI=0
    fi
}

ui_clear() {
    if [[ -t 1 ]]; then
        printf '\033[2J\033[H'
    fi
}

ui_gradient_text() {
    local text="${1:-}"
    local len="${#text}"
    if [[ "${UI_COLOR_MODE}" == "none" || "${len}" -eq 0 ]]; then
        printf '%s' "${text}"
        return 0
    fi
    local stops=("${UI_PRISM_RGB[@]}")
    local nstops="${#stops[@]}"
    local i ch idx rgb r g b
    for (( i = 0; i < len; i++ )); do
        ch="${text:i:1}"
        if [[ "${ch}" == " " ]]; then
            printf ' '
            continue
        fi
        idx=$(( (i * nstops) / len ))
        (( idx >= nstops )) && idx=$(( nstops - 1 ))
        if [[ "${UI_COLOR_MODE}" == "truecolor" ]]; then
            rgb="${stops[idx]}"
            IFS=';' read -r r g b <<< "${rgb}"
            printf '\033[38;2;%s;%s;%sm%s' "${r}" "${g}" "${b}" "${ch}"
        else
            printf '\033[38;5;%sm%s' "${UI_PRISM_256[idx]}" "${ch}"
        fi
    done
    printf '%s' "${UI_RST}"
}

ui_repeat_char() {
    local ch="${1}"
    local count="${2}"
    local out=""
    local i
    for (( i = 0; i < count; i++ )); do
        out+="${ch}"
    done
    printf '%s' "${out}"
}

ui_center_pad() {
    local visual_len="${1}"
    local cols
    cols="$(ui_term_cols)"
    local pad=$(( (cols - visual_len) / 2 ))
    (( pad < 0 )) && pad=0
    ui_repeat_char " " "${pad}"
}

ui_render_banner() {
    local themes_count="${1:-0}"
    local dry_run="${2:-0}"
    local line pad sub status

    printf '\n'
    if [[ "${UI_UNICODE}" -eq 1 ]]; then
        pad="$(ui_center_pad 49)"
        for line in "${UI_BANNER_LINES[@]}"; do
            printf '%s%s%s\n' "${pad}" "${UI_BOLD}" "$(ui_gradient_text "${line}")"
        done
        sub="══════════  E N G I N E  •  v1.0  ══════════"
    else
        pad="$(ui_center_pad 38)"
        for line in "${UI_BANNER_ASCII[@]}"; do
            printf '%s%s%s\n' "${pad}" "${UI_BOLD}" "$(ui_gradient_text "${line}")"
        done
        sub="==========  E N G I N E  *  v1.0  =========="
    fi

    pad="$(ui_center_pad "${#sub}")"
    printf '%s%s\n' "${pad}" "$(ui_gradient_text "${sub}")"

    status="$(i18n_tf status_line "${themes_count}")"
    if [[ "${dry_run}" -eq 1 ]]; then
        status="${status} [$(i18n_t dry_run_tag)]"
    fi
    pad="$(ui_center_pad "${#status}")"
    printf '%s%s%s%s\n\n' "${pad}" "${UI_MUTED}" "${status}" "${UI_RST}"
}

ui_box_chars() {
    if [[ "${UI_UNICODE}" -eq 1 ]]; then
        UI_TL="╭"; UI_TR="╮"; UI_BL="╰"; UI_BR="╯"; UI_H="─"; UI_V="│"
        UI_PTR="▶"; UI_RADIO_ON="●"; UI_RADIO_OFF=" "
    else
        UI_TL="+"; UI_TR="+"; UI_BL="+"; UI_BR="+"; UI_H="-"; UI_V="|"
        UI_PTR=">"; UI_RADIO_ON="*"; UI_RADIO_OFF=" "
    fi
}

ui_render_box_top() {
    local title="${1:-}"
    local width="${2:-72}"
    local inner=$(( width - 2 ))
    local pad
    pad="$(ui_center_pad "${width}")"
    ui_box_chars

    if [[ -n "${title}" ]]; then
        local title_seg=" ${title} "
        local rest=$(( inner - 2 - ${#title_seg} ))
        (( rest < 1 )) && rest=1
        printf '%s%s%s%s%s%s%s%s%s%s\n' \
            "${pad}" "${UI_ACCENT}" "${UI_TL}$(ui_repeat_char "${UI_H}" 2)" "${UI_RST}" \
            "${UI_BOLD}${title_seg}${UI_RST}" \
            "${UI_ACCENT}$(ui_repeat_char "${UI_H}" "${rest}")${UI_TR}${UI_RST}"
    else
        printf '%s%s%s%s\n' \
            "${pad}" "${UI_ACCENT}" "${UI_TL}$(ui_repeat_char "${UI_H}" "${inner}")${UI_TR}" "${UI_RST}"
    fi
}

ui_render_box_bottom() {
    local width="${1:-72}"
    local inner=$(( width - 2 ))
    local pad
    pad="$(ui_center_pad "${width}")"
    ui_box_chars
    printf '%s%s%s%s\n' \
        "${pad}" "${UI_ACCENT}" "${UI_BL}$(ui_repeat_char "${UI_H}" "${inner}")${UI_BR}" "${UI_RST}"
}

ui_render_box_line() {
    local content="${1:-}"
    local width="${2:-72}"
    local pad
    pad="$(ui_center_pad "${width}")"
    ui_box_chars
    printf '%s%s%s%s  %s\n' "${pad}" "${UI_ACCENT}" "${UI_V}" "${UI_RST}" "${content}"
}

ui_render_footer() {
    local controls_key="${1:-footer_controls_main}"
    local cols rows env_line ctrl_line pad_env pad_ctrl
    cols="$(ui_term_cols)"
    rows="$(ui_term_rows)"

    local sep="•"
    [[ "${UI_UNICODE}" -eq 0 ]] && sep="|"

    env_line="${AETHER_DETECTED_DISTRO} ${sep} ${AETHER_DETECTED_HELPER} ${sep} ${AETHER_DETECTED_COMPOSITOR}"
    ctrl_line="$(i18n_t "${controls_key}")"

    if [[ -t 1 ]]; then
        printf '\033[%d;1H' "$((rows - 2))"
    else
        printf '\n'
    fi
    printf '%s%s%s\n' "${UI_MUTED}" "$(ui_repeat_char "${UI_H:-'-'}" "${cols}")" "${UI_RST}"

    pad_env="$(ui_center_pad "${#env_line}")"
    pad_ctrl="$(ui_center_pad "${#ctrl_line}")"
    printf '%s%s%s%s\n' "${pad_env}" "${UI_ACCENT2}" "${env_line}" "${UI_RST}"
    printf '%s%s%s%s' "${pad_ctrl}" "${UI_MUTED}" "${ctrl_line}" "${UI_RST}"
}

ui_read_key() {
    local key=""
    local rest=""
    IFS= read -rsn1 key || { printf 'EOF'; return 0; }
    if [[ "${key}" == $'\033' ]]; then
        IFS= read -rsn2 -t 0.05 rest || true
        case "${rest}" in
            "[A"|"OA") printf 'UP' ;;
            "[B"|"OB") printf 'DOWN' ;;
            "") printf 'ESC' ;;
            *) printf 'OTHER' ;;
        esac
    elif [[ "${key}" == "" || "${key}" == $'\n' || "${key}" == $'\r' ]]; then
        printf 'ENTER'
    elif [[ "${key}" == "k" || "${key}" == "K" ]]; then
        printf 'UP'
    elif [[ "${key}" == "j" || "${key}" == "J" ]]; then
        printf 'DOWN'
    elif [[ "${key}" == "q" || "${key}" == "Q" ]]; then
        printf 'QUIT'
    elif [[ "${key}" =~ ^[1-6]$ ]]; then
        printf 'NUM:%s' "${key}"
    else
        printf 'OTHER'
    fi
}

ui_error_banner() {
    local title="${1:-Error}"
    local msg="${2:-}"
    ui_box_chars
    printf '\n%s%s[%s] %s%s\n' "${UI_ERR}" "${UI_BOLD}" "${UI_PTR}" "${title}" "${UI_RST}" >&2
    printf '%s%s%s\n\n' "${UI_MUTED}" "${msg}" "${UI_RST}" >&2
}
