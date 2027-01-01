#!/usr/bin/env bash

AETHER_INSTALL_IN_PROGRESS=0

actions_confirm_yn() {
    local prompt="${1:-}"
    if [[ "${OPT_YES:-0}" -eq 1 || "${OPT_DRY_RUN:-0}" -eq 1 ]]; then
        return 0
    fi
    if [[ ! -t 0 ]]; then
        return 1
    fi
    ui_restore_terminal
    local ans=""
    printf '\n%s%s%s [S/n]: ' "${UI_ACCENT}" "${prompt}" "${UI_RST}"
    IFS= read -r ans || ans="n"
    ui_enter_tui
    case "${ans,,}" in
        ""|s|si|sí|y|yes|j|ja|д|да) return 0 ;;
        *) return 1 ;;
    esac
}

actions_append_line_idempotent() {
    local target_file="${1}"
    local line="${2}"
    [[ "${OPT_DRY_RUN:-0}" -eq 1 ]] && return 0

    local existed=0
    [[ -f "${target_file}" ]] && existed=1
    mkdir -p "$(dirname -- "${target_file}")"
    if [[ "${existed}" -eq 0 ]]; then
        : > "${target_file}"
        backup_record_created_file "${target_file}"
    fi
    if ! grep -Fqx "${line}" "${target_file}" 2>/dev/null; then
        printf '%s\n' "${line}" >> "${target_file}"
    fi
}

actions_install_file_atomic() {
    local src="${1}"
    local dst="${2}"
    local mode="${3:-0644}"
    [[ "${OPT_DRY_RUN:-0}" -eq 1 ]] && return 0

    local existed=0
    [[ -e "${dst}" || -L "${dst}" ]] && existed=1
    mkdir -p "$(dirname -- "${dst}")"
    local tmp="${dst}.tmp.$$"
    cp -a "${src}" "${tmp}"
    chmod "${mode}" "${tmp}"
    mv -f "${tmp}" "${dst}"
    if [[ "${existed}" -eq 0 ]]; then
        backup_record_created_file "${dst}"
    fi
}

actions_write_systemd_units() {
    local cfg_home="${XDG_CONFIG_HOME:-${HOME}/.config}"
    local data_home="${XDG_DATA_HOME:-${HOME}/.local/share}"
    local bin_dir="${HOME}/.local/bin"
    local unit_dir="${cfg_home}/systemd/user"
    local quickshell_bin
    quickshell_bin="$(command -v quickshell 2>/dev/null || printf '/usr/bin/quickshell')"

    [[ "${OPT_DRY_RUN:-0}" -eq 1 ]] && return 0
    mkdir -p "${unit_dir}"

    local tmp_d tmp_s
    tmp_d="$(mktemp)"
    tmp_s="$(mktemp)"
    cat > "${tmp_d}" <<EOF
[Unit]
Description=Aether Engine Zero-Idle Daemon
PartOf=graphical-session.target
After=graphical-session.target

[Service]
Type=notify
ExecStart=${bin_dir}/aetherd
Restart=on-failure
RestartSec=2s
WatchdogSec=15s
Environment=RUST_LOG=info

[Install]
WantedBy=graphical-session.target
EOF

    cat > "${tmp_s}" <<EOF
[Unit]
Description=Aether Engine Quickshell Desktop Shell
PartOf=graphical-session.target
BindsTo=aetherd.service
After=aetherd.service graphical-session.target

[Service]
Type=simple
ExecStart=${quickshell_bin} -p ${data_home}/aether/shell/shell.qml
Restart=on-failure
RestartSec=2s

[Install]
WantedBy=graphical-session.target
EOF

    actions_install_file_atomic "${tmp_d}" "${unit_dir}/aetherd.service" 0644
    if [[ "${AETHER_EDITION_WAYLAND_SHELL:-true}" == "true" ]]; then
        actions_install_file_atomic "${tmp_s}" "${unit_dir}/aether-shell.service" 0644
    fi
    rm -f -- "${tmp_d}" "${tmp_s}"
}

actions_sync_shell_and_themes() {
    local repo_root="${1}"
    local data_home="${XDG_DATA_HOME:-${HOME}/.local/share}"
    local target_shell="${data_home}/aether/shell"
    local target_themes="${data_home}/aether/themes"

    [[ "${OPT_DRY_RUN:-0}" -eq 1 ]] && return 0

    if [[ -d "${repo_root}/shell" ]]; then
        local shell_existed=0
        [[ -d "${target_shell}" ]] && shell_existed=1
        mkdir -p "${target_shell}"
        cp -a "${repo_root}/shell/." "${target_shell}/"
        if [[ "${shell_existed}" -eq 0 ]]; then
            backup_record_created_file "${target_shell}"
        fi
    fi

    if [[ -d "${repo_root}/themes" ]]; then
        local themes_existed=0
        [[ -d "${target_themes}" ]] && themes_existed=1
        mkdir -p "${target_themes}"
        local src_theme tid
        for src_theme in "${repo_root}/themes"/*; do
            [[ -d "${src_theme}" && -f "${src_theme}/manifest.json" ]] || continue
            tid="$(basename -- "${src_theme}")"
            mkdir -p "${target_themes}/${tid}"
            cp -a "${src_theme}/." "${target_themes}/${tid}/"
        done
        if [[ "${themes_existed}" -eq 0 ]]; then
            backup_record_created_file "${target_themes}"
        fi
    fi

    if [[ "${AETHER_INSTALLER_SKIP_THEMES_FETCH:-0}" != "1" ]]; then
        local wp_count=0
        if [[ -d "${target_themes}" ]]; then
            wp_count="$(find "${target_themes}" -path '*/wallpapers/*' -type f 2>/dev/null | wc -l)"
        fi
        if [[ "${OPT_FETCH_THEMES:-0}" -eq 1 ]]; then
            download_and_verify_themes_release "${AETHER_THEMES_RELEASE_TAG}" "${data_home}/aether" "${OPT_DRY_RUN:-0}"
        elif [[ "${wp_count}" -eq 0 && -t 0 ]]; then
            if actions_confirm_yn "$(i18n_t prompt_fetch_themes)"; then
                download_and_verify_themes_release "${AETHER_THEMES_RELEASE_TAG}" "${data_home}/aether" "${OPT_DRY_RUN:-0}"
            fi
        fi
    fi
}

actions_wire_compositor_snippet() {
    local repo_root="${1}"
    local cfg_home="${XDG_CONFIG_HOME:-${HOME}/.config}"
    local state_home="${XDG_STATE_HOME:-${HOME}/.local/state}"

    case "${AETHER_SELECTED_COMPOSITOR:-base}" in
        hyprland)
            local hypr_cfg="${cfg_home}/hypr/hyprland.conf"
            if [[ -f "${cfg_home}/hypr/hyprland.lua" && ! -f "${hypr_cfg}" ]]; then
                return 0
            fi
            actions_append_line_idempotent "${hypr_cfg}" "source = ${repo_root}/systemd/hyprland-aether-binds.conf"
            ;;
        niri)
            local niri_cfg="${cfg_home}/niri/config.kdl"
            local niri_gen_dir="${state_home}/aether/generated"
            local niri_theme_kdl="${niri_gen_dir}/niri_aether.kdl"
            if [[ "${OPT_DRY_RUN:-0}" -eq 0 ]]; then
                mkdir -p "${niri_gen_dir}"
                if [[ ! -f "${niri_theme_kdl}" ]]; then
                    printf '%s\n' "// Seeded by Aether Engine installer; overwritten atomically by aetherd." > "${niri_theme_kdl}"
                fi
            fi
            actions_append_line_idempotent "${niri_cfg}" "include \"${repo_root}/systemd/niri-aether-binds.kdl\""
            actions_append_line_idempotent "${niri_cfg}" "include \"${niri_theme_kdl}\""
            ;;
        sway)
            local sway_cfg="${cfg_home}/sway/config"
            local sway_gen_dir="${state_home}/aether/generated/sway"
            local sway_theme_conf="${sway_gen_dir}/aether-theme.conf"
            if [[ "${OPT_DRY_RUN:-0}" -eq 0 ]]; then
                mkdir -p "${sway_gen_dir}"
                if [[ ! -f "${sway_theme_conf}" ]]; then
                    cat > "${sway_theme_conf}" <<'EOF'
# Seeded by Aether Engine installer; overwritten atomically by aetherd.
default_border pixel 2
default_floating_border pixel 2
gaps inner 6
gaps outer 10
EOF
                fi
                if [[ ! -f "${sway_cfg}" && -r /etc/sway/config ]]; then
                    mkdir -p "$(dirname -- "${sway_cfg}")"
                    cp /etc/sway/config "${sway_cfg}"
                    local detected_term=""
                    local cand
                    for cand in ghostty kitty alacritty foot konsole; do
                        if command -v "${cand}" >/dev/null 2>&1; then
                            detected_term="${cand}"
                            break
                        fi
                    done
                    if [[ -n "${detected_term}" ]]; then
                        sed -i "s/^set \\\$term foot$/set \$term ${detected_term}/" "${sway_cfg}"
                    fi
                    backup_record_created_file "${sway_cfg}"
                fi
            fi
            actions_append_line_idempotent "${sway_cfg}" "include ${sway_theme_conf}"
            actions_append_line_idempotent "${sway_cfg}" "include ${repo_root}/systemd/sway-aether-binds.conf"
            ;;
        labwc)
            local labwc_gen_dir="${state_home}/aether/generated/labwc"
            local labwc_themerc="${labwc_gen_dir}/themerc-override"
            if [[ "${OPT_DRY_RUN:-0}" -eq 0 ]]; then
                mkdir -p "${labwc_gen_dir}"
                if [[ ! -f "${labwc_themerc}" ]]; then
                    cat > "${labwc_themerc}" <<'EOF'
# Seeded by Aether Engine installer; overwritten atomically by aetherd.
border.width: 2
EOF
                fi
            fi
            printf '  [labwc] Opt-in: ln -sf %s %s/labwc/themerc-override && labwc --reconfigure\n' \
                "${labwc_themerc}" "${cfg_home}"
            ;;
        mangowc)
            local mango_gen_dir="${state_home}/aether/generated/mangowc"
            local mango_theme_conf="${mango_gen_dir}/aether-theme.conf"
            if [[ "${OPT_DRY_RUN:-0}" -eq 0 ]]; then
                mkdir -p "${mango_gen_dir}"
                if [[ ! -f "${mango_theme_conf}" ]]; then
                    cat > "${mango_theme_conf}" <<'EOF'
# Seeded by Aether Engine installer; overwritten atomically by aetherd.
borderpx=2
gappih=6
gappiv=6
EOF
                fi
            fi
            printf '  [mangowc] Opt-in: add "source = %s" to %s/mango/config.conf\n' \
                "${mango_theme_conf}" "${cfg_home}"
            ;;
        river)
            local river_gen_dir="${state_home}/aether/generated/river"
            local river_theme_sh="${river_gen_dir}/aether-theme.sh"
            if [[ "${OPT_DRY_RUN:-0}" -eq 0 ]]; then
                mkdir -p "${river_gen_dir}"
                if [[ ! -f "${river_theme_sh}" ]]; then
                    cat > "${river_theme_sh}" <<'EOF'
#!/bin/sh
# Seeded by Aether Engine installer; overwritten atomically by aetherd.
riverctl border-width 2
EOF
                fi
            fi
            printf '  [river] Opt-in: add ". %s" to %s/river/init\n' \
                "${river_theme_sh}" "${cfg_home}"
            ;;
        i3)
            local i3_gen_dir="${state_home}/aether/generated/i3"
            local i3_theme_conf="${i3_gen_dir}/aether-theme.conf"
            if [[ "${OPT_DRY_RUN:-0}" -eq 0 ]]; then
                mkdir -p "${i3_gen_dir}"
                if [[ ! -f "${i3_theme_conf}" ]]; then
                    cat > "${i3_theme_conf}" <<'EOF'
# Seeded by Aether Engine installer; overwritten atomically by aetherd.
default_border pixel 2
gaps inner 6
gaps outer 10
EOF
                fi
            fi
            printf '  [i3] Opt-in: add "include %s" and "include %s/systemd/i3-aether-binds.conf" to %s/i3/config\n' \
                "${i3_theme_conf}" "${repo_root}" "${cfg_home}"
            ;;
        bspwm)
            local bspwm_gen_dir="${state_home}/aether/generated/bspwm"
            local bspwm_theme_sh="${bspwm_gen_dir}/aether-theme.sh"
            if [[ "${OPT_DRY_RUN:-0}" -eq 0 ]]; then
                mkdir -p "${bspwm_gen_dir}"
                if [[ ! -f "${bspwm_theme_sh}" ]]; then
                    cat > "${bspwm_theme_sh}" <<'EOF'
#!/bin/sh
# Seeded by Aether Engine installer; overwritten atomically by aetherd.
bspc config border_width 2
EOF
                fi
            fi
            printf '  [bspwm] Opt-in: add ". %s" to %s/bspwm/bspwmrc\n' \
                "${bspwm_theme_sh}" "${cfg_home}"
            ;;
        openbox)
            local ob_gen_dir="${state_home}/aether/generated/openbox/Aether/openbox-3"
            local ob_themerc="${ob_gen_dir}/themerc"
            if [[ "${OPT_DRY_RUN:-0}" -eq 0 ]]; then
                mkdir -p "${ob_gen_dir}"
                if [[ ! -f "${ob_themerc}" ]]; then
                    cat > "${ob_themerc}" <<'EOF'
# Seeded by Aether Engine installer; overwritten atomically by aetherd.
border.width: 2
EOF
                fi
            fi
            printf '  [openbox] Opt-in: ln -sf %s/aether/generated/openbox/Aether %s/themes/Aether && openbox --reconfigure\n' \
                "${state_home}" "${XDG_DATA_HOME:-${HOME}/.local/share}"
            ;;
        qtile)
            local qtile_gen_dir="${state_home}/aether/generated/qtile"
            local qtile_py="${qtile_gen_dir}/aether_palette.py"
            if [[ "${OPT_DRY_RUN:-0}" -eq 0 ]]; then
                mkdir -p "${qtile_gen_dir}"
                if [[ ! -f "${qtile_py}" ]]; then
                    cat > "${qtile_py}" <<'EOF'
THEME_ID: str = "default"
THEME_MODE: str = "dark"
PALETTE: dict[str, str] = {"bg": "#1a1b26", "fg": "#e5e9f0", "accent": "#7aa2f7"}
EOF
                fi
            fi
            printf '  [qtile] Opt-in: copy loader from %s/systemd/qtile-aether-snippet.py into %s/qtile/config.py\n' \
                "${repo_root}" "${cfg_home}"
            ;;
        awesome)
            local aw_gen_dir="${state_home}/aether/generated/awesome"
            local aw_lua="${aw_gen_dir}/aether_theme.lua"
            if [[ "${OPT_DRY_RUN:-0}" -eq 0 ]]; then
                mkdir -p "${aw_gen_dir}"
                if [[ ! -f "${aw_lua}" ]]; then
                    cat > "${aw_lua}" <<'EOF'
return { bg_normal = "#1a1b26", fg_normal = "#c0caf5", bg_focus = "#7aa2f7", border_width = 2 }
EOF
                fi
            fi
            printf '  [awesome] Opt-in: copy loader from %s/systemd/awesome-aether-rc-snippet.lua into %s/awesome/rc.lua\n' \
                "${repo_root}" "${cfg_home}"
            ;;
        *)
            return 0
            ;;
    esac
}

actions_install_binaries() {
    local repo_root="${1}"
    local bin_dir="${HOME}/.local/bin"
    [[ "${OPT_DRY_RUN:-0}" -eq 1 ]] && return 0

    local aetherd_src="${repo_root}/target/release/aetherd"
    local aetherctl_src="${repo_root}/target/release/aetherctl"

    if [[ ! -x "${aetherd_src}" || ! -x "${aetherctl_src}" ]]; then
        if [[ "${AETHER_INSTALLER_SKIP_CARGO_BUILD:-0}" != "1" ]] && command -v cargo >/dev/null 2>&1; then
            (cd -- "${repo_root}" && cargo build --release --workspace)
        fi
    fi

    if [[ -x "${aetherd_src}" ]]; then
        actions_install_file_atomic "${aetherd_src}" "${bin_dir}/aetherd" 0755
    fi
    if [[ -x "${aetherctl_src}" ]]; then
        actions_install_file_atomic "${aetherctl_src}" "${bin_dir}/aetherctl" 0755
    fi
}

actions_rollback_on_failure() {
    if [[ "${AETHER_INSTALL_IN_PROGRESS}" -eq 1 && -n "${AETHER_LAST_SNAPSHOT_ID}" && "${AETHER_LAST_SNAPSHOT_ID}" != "dry-run" ]]; then
        AETHER_INSTALL_IN_PROGRESS=0
        ui_restore_terminal
        printf '\n%s%s%s\n' "${UI_WARN}" "$(i18n_tf msg_install_interrupted "${AETHER_LAST_SNAPSHOT_ID}")" "${UI_RST}" >&2
        if [[ -t 0 ]] && actions_confirm_yn "$(i18n_t prompt_rollback_now)"; then
            restore_backup_snapshot "${AETHER_LAST_SNAPSHOT_ID}"
            printf '%s%s%s\n' "${UI_OK}" "$(i18n_tf msg_restore_done "${AETHER_LAST_SNAPSHOT_ID}")" "${UI_RST}" >&2
        fi
    fi
}

actions_show_result_card() {
    local title="${1}"
    shift
    local -a lines=("$@")
    local box_w=76
    local cols
    cols="$(ui_term_cols)"
    (( cols < 80 )) && box_w=$(( cols - 4 ))
    (( box_w < 40 )) && box_w=40

    ui_clear
    ui_render_banner "${AETHER_DETECTED_THEMES_COUNT}" "${OPT_DRY_RUN:-0}"
    ui_render_box_top "${title}" "${box_w}"
    local ln
    for ln in "${lines[@]}"; do
        ui_render_box_line "${ln}" "${box_w}"
    done
    ui_render_box_line "" "${box_w}"
    ui_render_box_bottom "${box_w}"
    ui_render_footer footer_controls_stub

    if [[ -t 0 && -t 1 ]]; then
        local key
        while true; do
            key="$(ui_read_key)"
            case "${key}" in
                ENTER|ESC|QUIT|EOF) return 0 ;;
            esac
        done
    fi
}

action_install() {
    local repo_root="${1}"
    local force_dryrun="${2:-0}"
    local prev_dryrun="${OPT_DRY_RUN:-0}"
    [[ "${force_dryrun}" -eq 1 ]] && OPT_DRY_RUN=1

    detect_environment_all
    compositor_detect_active
    edition_resolve_selected "${repo_root}" "${OPT_EDITION:-auto}"
    compositor_detect_conflicts
    deps_scan_system

    if [[ -t 0 && -t 1 ]]; then
        local step=3 rc=0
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
                    break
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
    fi

    if ! actions_confirm_yn "$(i18n_t prompt_confirm_install)"; then
        OPT_DRY_RUN="${prev_dryrun}"
        return 0
    fi

    local disk_mib=0
    if ! disk_mib="$(check_disk_space "${HOME}" "${AETHER_MIN_DISK_MIB}")"; then
        actions_show_result_card "$(i18n_t opt_install)" \
            "${UI_ERR}$(i18n_tf disk_low "${AETHER_MIN_DISK_MIB}") (${disk_mib:-0} MiB)${UI_RST}"
        OPT_DRY_RUN="${prev_dryrun}"
        return 1
    fi

    if (( ${#AETHER_DEPS_MISSING_REQ[@]} > 0 )) && [[ "${IS_NIXOS}" -eq 0 ]]; then
        check_network "github.com" 3 || true
    fi

    local disabled_csv=""
    local coexist_only=0
    quarantine_scan "${repo_root}"
    if quarantine_has_conflicts; then
        ui_restore_terminal
        quarantine_print_summary
        local q_mode
        q_mode="$(quarantine_prompt_mode "${OPT_QUARANTINE_MODE:-}")"
        case "${q_mode}" in
            abort)
                OPT_DRY_RUN="${prev_dryrun}"
                return 0
                ;;
            coexist)
                coexist_only=1
                quarantine_print_coexist_hints
                ;;
            clean)
                quarantine_apply_clean "${OPT_DRY_RUN:-0}"
                local q_svc
                for q_svc in "${Q_SERVICES[@]}"; do
                    disabled_csv+="${disabled_csv:+,}${q_svc%.service}"
                done
                ;;
        esac
    fi

    local -a result_lines=()
    if [[ "${APT_SUPPORT_STATUS:-none}" == "unsupported" ]]; then
        result_lines+=("${UI_ERR}${UI_BOLD}Unsupported apt distribution detected${UI_RST}")
        result_lines+=("${UI_WARN}${APT_SUPPORT_REASON}${UI_RST}")
        actions_show_result_card "$(i18n_t opt_install)" "${result_lines[@]}"
        OPT_DRY_RUN="${prev_dryrun}"
        return 1
    fi
    if [[ "${APT_SUPPORT_STATUS:-none}" == "supported" ]]; then
        if ! apt_check_qt6_quickshell_available; then
            result_lines+=("${UI_WARN}Qt6/Quickshell binaries not found yet on ${AETHER_DISTRO_NAME}.${UI_RST}")
            result_lines+=("  ${UI_MUTED}Install dependencies via apt first, then re-run ./install.sh --prebuilt${UI_RST}")
        fi
        OPT_PREBUILT=1
    fi
    if [[ "${IS_NIXOS}" -eq 1 ]]; then
        result_lines+=("${UI_ACCENT2}$(i18n_t notice_nixos)${UI_RST}")
        result_lines+=("  ${UI_MUTED}nix profile install .#aether-engine${UI_RST}")
        if [[ "${OPT_DRY_RUN:-0}" -eq 0 ]] && ! actions_confirm_yn "$(i18n_t prompt_nixos_user_config)"; then
            actions_show_result_card "$(i18n_t opt_install)" "${result_lines[@]}"
            OPT_DRY_RUN="${prev_dryrun}"
            return 0
        fi
    elif [[ "${AUR_HELPER_MISSING}" -eq 1 ]]; then
        result_lines+=("${UI_WARN}$(i18n_t notice_aur_missing)${UI_RST}")
    fi

    create_backup_snapshot "${disabled_csv}" >/dev/null
    AETHER_INSTALL_IN_PROGRESS=1
    trap 'actions_rollback_on_failure' ERR

    if [[ "${OPT_PREBUILT:-0}" -eq 1 ]]; then
        local prebuilt_dir="${HOME}/.local/share/aether/prebuilt"
        download_and_verify_prebuilt_release "${AETHER_RELEASE_DEFAULT_TAG:-v0.1.0}" "${prebuilt_dir}" "${OPT_DRY_RUN:-0}"
        if [[ "${OPT_DRY_RUN:-0}" -eq 0 ]]; then
            if [[ -x "${prebuilt_dir}/bin/aetherd" ]]; then
                actions_install_file_atomic "${prebuilt_dir}/bin/aetherd" "${HOME}/.local/bin/aetherd" 0755
            fi
            if [[ -x "${prebuilt_dir}/bin/aetherctl" ]]; then
                actions_install_file_atomic "${prebuilt_dir}/bin/aetherctl" "${HOME}/.local/bin/aetherctl" 0755
            fi
        fi
    else
        actions_install_binaries "${repo_root}"
    fi
    actions_sync_shell_and_themes "${repo_root}"
    if [[ "${coexist_only}" -eq 0 ]]; then
        actions_write_systemd_units
        actions_wire_compositor_snippet "${repo_root}"
    fi

    if [[ "${coexist_only}" -eq 0 && "${OPT_DRY_RUN:-0}" -eq 0 && "${IS_TTY}" -eq 0 && "${AETHER_INSTALLER_SKIP_SYSTEMD:-0}" != "1" ]]; then
        if command -v systemctl >/dev/null 2>&1; then
            systemctl --user daemon-reload >/dev/null 2>&1 || true
            if [[ "${AETHER_EDITION_WAYLAND_SHELL:-true}" == "true" ]]; then
                systemctl --user enable aetherd.service aether-shell.service >/dev/null 2>&1 || true
            else
                systemctl --user enable aetherd.service >/dev/null 2>&1 || true
            fi
        fi
    fi
    if [[ "${AETHER_EDITION_WAYLAND_SHELL:-true}" != "true" && -n "${AETHER_EDITION_BRIDGE:-}" ]]; then
        result_lines+=("${UI_ACCENT}Bridge include: ${AETHER_EDITION_BRIDGE}${UI_RST}")
    fi

    AETHER_INSTALL_IN_PROGRESS=0
    trap - ERR

    if [[ "${OPT_DRY_RUN:-0}" -eq 1 ]]; then
        result_lines+=("${UI_OK}${UI_BOLD}[ $(i18n_t dry_run_tag) ] $(i18n_t msg_dryrun_complete)${UI_RST}")
    else
        result_lines+=("${UI_OK}${UI_BOLD}$(i18n_t msg_install_complete)${UI_RST}")
        result_lines+=("$(i18n_t label_snapshot_id): ${UI_ACCENT}${AETHER_LAST_SNAPSHOT_ID}${UI_RST}")
    fi

    if [[ "${IS_TTY}" -eq 1 ]]; then
        result_lines+=("${UI_WARN}$(i18n_t msg_tty_next_login)${UI_RST}")
    fi

    if [[ "${OPT_DRY_RUN:-0}" -eq 0 && "${AETHER_INSTALLER_SKIP_DOCTOR:-0}" != "1" ]]; then
        local ctl_bin="${HOME}/.local/bin/aetherctl"
        [[ ! -x "${ctl_bin}" ]] && ctl_bin="$(command -v aetherctl 2>/dev/null || true)"
        if [[ -n "${ctl_bin}" && -x "${ctl_bin}" ]]; then
            "${ctl_bin}" doctor >/dev/null 2>&1 || true
            result_lines+=("${UI_OK}$(i18n_t msg_doctor_checked)${UI_RST}")
        fi
    fi

    result_lines+=("")
    result_lines+=("${UI_ACCENT}$(i18n_t msg_shortcuts_hint)${UI_RST}")
    result_lines+=("${UI_MUTED}$(i18n_t msg_rollback_hint)${UI_RST}")

    actions_show_result_card "$(i18n_t opt_install)" "${result_lines[@]}"
    OPT_DRY_RUN="${prev_dryrun}"
    return 0
}

action_repair() {
    local repo_root="${1}"
    detect_environment_all
    deps_scan_system

    local cfg_home="${XDG_CONFIG_HOME:-${HOME}/.config}"
    local data_home="${XDG_DATA_HOME:-${HOME}/.local/share}"
    local runtime_dir="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/aether"
    local -a lines=()

    lines+=("${UI_BOLD}$(i18n_t label_deps_scan):${UI_RST} ${UI_OK}${#AETHER_DEPS_INSTALLED[@]} $(i18n_t label_installed)${UI_RST}, ${UI_ERR}${#AETHER_DEPS_MISSING_REQ[@]} req${UI_RST}")

    if [[ -d "${runtime_dir}" ]]; then
        local dir_mode
        dir_mode="$(stat -c '%a' "${runtime_dir}" 2>/dev/null || echo '?')"
        lines+=("IPC dir (${runtime_dir}): mode ${UI_ACCENT}${dir_mode}${UI_RST}")
    else
        lines+=("IPC dir: ${UI_MUTED}$(i18n_t label_not_running)${UI_RST}")
    fi

    if [[ -d "${data_home}/aether/shell" ]]; then
        lines+=("shell/: ${UI_OK}OK${UI_RST} (${data_home}/aether/shell)")
    else
        lines+=("shell/: ${UI_WARN}$(i18n_t label_missing_req)${UI_RST}")
    fi

    if [[ -f "${cfg_home}/systemd/user/aetherd.service" && -f "${cfg_home}/systemd/user/aether-shell.service" ]]; then
        lines+=("systemd --user: ${UI_OK}OK${UI_RST}")
    else
        lines+=("systemd --user: ${UI_WARN}$(i18n_t label_missing_req)${UI_RST}")
    fi

    local ctl_bin="${HOME}/.local/bin/aetherctl"
    [[ ! -x "${ctl_bin}" ]] && ctl_bin="$(command -v aetherctl 2>/dev/null || true)"
    if [[ -n "${ctl_bin}" && -x "${ctl_bin}" ]]; then
        if [[ "${OPT_DRY_RUN:-0}" -eq 1 ]]; then
            lines+=("${UI_ACCENT}[DRY-RUN] ${ctl_bin} doctor --fix --dry-run${UI_RST}")
        else
            if "${ctl_bin}" doctor --fix --yes >/dev/null 2>&1; then
                lines+=("${UI_OK}$(i18n_t msg_repair_doctor_ok)${UI_RST}")
            else
                lines+=("${UI_WARN}$(i18n_t msg_repair_doctor_warn)${UI_RST}")
            fi
        fi
    else
        lines+=("${UI_MUTED}aetherctl: $(i18n_t helper_none)${UI_RST}")
    fi

    actions_show_result_card "$(i18n_t opt_repair)" "${lines[@]}"
    return 0
}

action_update() {
    local repo_root="${1}"
    detect_environment_all
    compositor_detect_active

    if ! actions_confirm_yn "$(i18n_t prompt_confirm_update)"; then
        return 0
    fi

    create_backup_snapshot "" >/dev/null
    actions_install_binaries "${repo_root}"
    actions_sync_shell_and_themes "${repo_root}"

    local -a lines=()
    if [[ "${OPT_DRY_RUN:-0}" -eq 1 ]]; then
        lines+=("${UI_OK}${UI_BOLD}[ $(i18n_t dry_run_tag) ] $(i18n_t msg_update_dryrun)${UI_RST}")
    else
        lines+=("${UI_OK}${UI_BOLD}$(i18n_t msg_update_complete)${UI_RST}")
        lines+=("$(i18n_t label_snapshot_id): ${UI_ACCENT}${AETHER_LAST_SNAPSHOT_ID}${UI_RST}")
    fi
    lines+=("${UI_MUTED}$(i18n_tf msg_update_themes_preserved "${AETHER_DETECTED_THEMES_COUNT}")${UI_RST}")

    actions_show_result_card "$(i18n_t opt_update)" "${lines[@]}"
    return 0
}

action_restore_or_uninstall() {
    local -a snaps=()
    mapfile -t snaps < <(list_backup_snapshots)
    local -a qdirs=()
    mapfile -t qdirs < <(quarantine_list_dirs)
    local qid
    for qid in "${qdirs[@]}"; do
        snaps+=("QUARANTINE:${qid}|${qid}|Restore Quarantine|restore-previous.sh")
    done

    if (( ${#snaps[@]} == 0 )); then
        actions_show_result_card "$(i18n_t opt_restore)" \
            "${UI_WARN}$(i18n_t msg_no_snapshots)${UI_RST}" \
            "${UI_MUTED}$(i18n_t msg_rollback_hint)${UI_RST}"
        return 0
    fi

    local selected_id=""
    if [[ -t 0 && -t 1 ]]; then
        local idx=0 total="${#snaps[@]}" key num box_w=76 cols
        cols="$(ui_term_cols)"
        (( cols < 80 )) && box_w=$(( cols - 4 ))
        (( box_w < 40 )) && box_w=40

        while true; do
            ui_clear
            ui_render_banner "${AETHER_DETECTED_THEMES_COUNT}" "${OPT_DRY_RUN:-0}"
            ui_render_box_top "$(i18n_t screen_restore_title)" "${box_w}"
            ui_render_box_line "${UI_MUTED}$(i18n_t screen_restore_subtitle)${UI_RST}" "${box_w}"
            ui_render_box_line "" "${box_w}"
            local i id ts comp prof ptr
            for i in "${!snaps[@]}"; do
                IFS='|' read -r id ts comp prof <<< "${snaps[i]}"
                if [[ "${i}" -eq "${idx}" ]]; then
                    ptr="${UI_ACCENT}${UI_PTR}${UI_RST}"
                    ui_render_box_line "${ptr} ${UI_ACCENT}${UI_BOLD}$((i + 1)). ${id}${UI_RST}  ${UI_MUTED}(${comp} · ${prof})${UI_RST}" "${box_w}"
                else
                    ui_render_box_line "  $((i + 1)). ${id}  ${UI_MUTED}(${comp} · ${prof})${UI_RST}" "${box_w}"
                fi
            done
            ui_render_box_line "" "${box_w}"
            ui_render_box_bottom "${box_w}"
            ui_render_footer footer_controls_wizard

            key="$(ui_read_key)"
            case "${key}" in
                UP) idx=$(( (idx - 1 + total) % total )) ;;
                DOWN) idx=$(( (idx + 1) % total )) ;;
                NUM:*)
                    num="${key#NUM:}"
                    if (( num >= 1 && num <= total )); then
                        idx=$((num - 1))
                        IFS='|' read -r selected_id _ <<< "${snaps[idx]}"
                        break
                    fi
                    ;;
                ENTER)
                    IFS='|' read -r selected_id _ <<< "${snaps[idx]}"
                    break
                    ;;
                ESC|QUIT|EOF)
                    return 0
                    ;;
            esac
        done
    else
        IFS='|' read -r selected_id _ <<< "${snaps[0]}"
    fi

    if ! actions_confirm_yn "$(i18n_tf prompt_confirm_restore "${selected_id}")"; then
        return 0
    fi

    if [[ "${selected_id}" == QUARANTINE:* ]]; then
        quarantine_restore_entry "${selected_id#QUARANTINE:}" "${OPT_DRY_RUN:-0}"
    else
        restore_backup_snapshot "${selected_id}"
    fi
    local -a lines=()
    if [[ "${OPT_DRY_RUN:-0}" -eq 1 ]]; then
        lines+=("${UI_OK}[ $(i18n_t dry_run_tag) ] $(i18n_tf msg_restore_done "${selected_id}")${UI_RST}")
    else
        lines+=("${UI_OK}${UI_BOLD}$(i18n_tf msg_restore_done "${selected_id}")${UI_RST}")
    fi
    actions_show_result_card "$(i18n_t opt_restore)" "${lines[@]}"
    return 0
}
