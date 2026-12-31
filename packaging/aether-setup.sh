#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/.." && pwd)"

MODE="check"
PREFIX="${HOME}/.local"
CONFIG_HOME="${XDG_CONFIG_HOME:-${HOME}/.config}"
DATA_HOME="${XDG_DATA_HOME:-${HOME}/.local/share}"
SHELL_INSTALL_MODE="copy"
SKIP_BUILD=0
INSTALL_SYSTEMD=1
ENABLE_SERVICES=0
FORCE_DISTRO=""
QUARANTINE_MODE=""
if [[ -f "${REPO_ROOT}/scripts/installer/quarantine.sh" ]]; then
    # shellcheck source=../scripts/installer/quarantine.sh
    source "${REPO_ROOT}/scripts/installer/quarantine.sh"
fi

TMP_WORK=""
cleanup() {
    if [[ -n "${TMP_WORK}" && -d "${TMP_WORK}" ]]; then
        rm -rf "${TMP_WORK}"
    fi
}
trap cleanup EXIT

usage() {
    cat <<'EOF'
Usage: packaging/aether-setup.sh [OPTIONS]

User-space universal installer and environment checker for Aether Engine.
Never invokes sudo or writes outside user-owned XDG directories.
Existing user files are backed up with a non-destructive .aether.bak suffix before replacement.

Modes:
  --check                      Audit distro, required/optional dependencies, and Wayland readiness (default)
  --dry-run                    Preview every user-space build, copy, backup, and systemd action without modifying disk
  --apply                      Perform user-space build/install into --prefix, --data-home, and --config-home

Options:
  --prefix <dir>               User binary prefix (default: ~/.local; installs bin/aetherd and bin/aetherctl)
  --config-home <dir>          XDG config directory (default: ${XDG_CONFIG_HOME:-~/.config})
  --data-home <dir>            XDG data directory (default: ${XDG_DATA_HOME:-~/.local/share})
  --shell-mode <copy|link>     Install shell/ by copying into data-home or pointing systemd at repo shell/ (default: copy)
  --skip-build                 Reuse existing target/release/{aetherd,aetherctl} binaries instead of running cargo build
  --no-systemd                 Skip writing user systemd units (aetherd.service / aether-shell.service)
  --enable-services            Run 'systemctl --user daemon-reload && enable' after writing units (never kills active session)
  --distro <arch|fedora|opensuse|generic>
                               Override /etc/os-release detection for testing or custom distributions
  --quarantine-mode <clean|coexist|abort>
                               Handle detected desktop conflicts non-interactively
  -h, --help                   Show this help message
EOF
}

log() {
    printf '[aether-setup] %s\n' "$*"
}

warn() {
    printf '[aether-setup] WARN: %s\n' "$*" >&2
}

die() {
    printf '[aether-setup] ERROR: %s\n' "$*" >&2
    exit 1
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --check)
            MODE="check"
            shift
            ;;
        --dry-run)
            MODE="dry-run"
            shift
            ;;
        --apply)
            MODE="apply"
            shift
            ;;
        --prefix)
            [[ $# -ge 2 ]] || die "--prefix requires a directory"
            PREFIX="$2"
            shift 2
            ;;
        --config-home)
            [[ $# -ge 2 ]] || die "--config-home requires a directory"
            CONFIG_HOME="$2"
            shift 2
            ;;
        --data-home)
            [[ $# -ge 2 ]] || die "--data-home requires a directory"
            DATA_HOME="$2"
            shift 2
            ;;
        --shell-mode)
            [[ $# -ge 2 ]] || die "--shell-mode requires 'copy' or 'link'"
            case "$2" in
                copy|link) SHELL_INSTALL_MODE="$2" ;;
                *) die "Invalid --shell-mode '$2' (expected 'copy' or 'link')" ;;
            esac
            shift 2
            ;;
        --skip-build)
            SKIP_BUILD=1
            shift
            ;;
        --no-systemd)
            INSTALL_SYSTEMD=0
            shift
            ;;
        --enable-services)
            ENABLE_SERVICES=1
            shift
            ;;
        --distro)
            [[ $# -ge 2 ]] || die "--distro requires a value"
            FORCE_DISTRO="$2"
            shift 2
            ;;
        --quarantine-mode)
            [[ $# -ge 2 ]] || die "--quarantine-mode requires clean|coexist|abort"
            QUARANTINE_MODE="$2"
            shift 2
            ;;
        --quarantine-mode=*)
            QUARANTINE_MODE="${1#--quarantine-mode=}"
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            die "Unknown option: $1 (use --help)"
            ;;
    esac
done

detect_distro() {
    if [[ -n "${FORCE_DISTRO}" ]]; then
        printf '%s\n' "${FORCE_DISTRO}"
        return 0
    fi
    if [[ ! -r /etc/os-release ]]; then
        printf 'generic\n'
        return 0
    fi
    local os_id="" os_like=""
    os_id="$(awk -F= '$1 == "ID" {gsub(/"/, "", $2); print tolower($2)}' /etc/os-release)"
    os_like="$(awk -F= '$1 == "ID_LIKE" {gsub(/"/, "", $2); print tolower($2)}' /etc/os-release)"
    local combined=" ${os_id} ${os_like} "
    case "${combined}" in
        *" arch "*|*" cachyos "*|*" endeavouros "*|*" manjaro "*)
            printf 'arch\n'
            ;;
        *" fedora "*|*" rhel "*|*" nobara "*)
            printf 'fedora\n'
            ;;
        *" opensuse"*|*" suse "*)
            printf 'opensuse\n'
            ;;
        *)
            printf 'generic\n'
            ;;
    esac
}

find_qt6_tool() {
    local tool="$1"
    local candidate
    for candidate in \
        "/usr/lib/qt6/bin/${tool}" \
        "/usr/lib64/qt6/bin/${tool}" \
        "/usr/libexec/qt6/${tool}" \
        "$(command -v "${tool}-qt6" 2>/dev/null || true)" \
        "$(command -v "${tool}6" 2>/dev/null || true)" \
        "$(command -v "${tool}" 2>/dev/null || true)"; do
        if [[ -n "${candidate}" && -x "${candidate}" ]]; then
            printf '%s\n' "${candidate}"
            return 0
        fi
    done
    return 1
}

print_distro_install_hint() {
    local distro="$1"
    case "${distro}" in
        arch)
            log "Arch / CachyOS package reference (run manually if missing):"
            log "  sudo pacman -S --needed rust cargo qt6-declarative qt6-shadertools qt6-multimedia qt6-multimedia-ffmpeg ffmpeg imagemagick librsvg hyprcursor grim slurp wl-clipboard wireplumber"
            log "  AUR / extra for Quickshell: yay -S quickshell   (or pacman -S quickshell if in your repos)"
            ;;
        fedora)
            log "Fedora package reference (run manually if missing):"
            log "  sudo dnf install rust cargo qt6-qtdeclarative qt6-qtshadertools-devel qt6-qtmultimedia ffmpeg-free ImageMagick librsvg2-tools grim slurp wl-clipboard wireplumber"
            log "  Quickshell: install from COPR or build from source per https://quickshell.org"
            ;;
        opensuse)
            log "openSUSE package reference (run manually if missing):"
            log "  sudo zypper install rust cargo qt6-declarative-imports qt6-shadertools-devel qt6-multimedia-imports ffmpeg ImageMagick rsvg-convert grim slurp wl-clipboard wireplumber"
            log "  Quickshell: install from OBS or build from source per https://quickshell.org"
            ;;
        *)
            log "Generic Linux package reference (install via your distribution package manager):"
            log "  Required: rust >= 1.85, cargo, quickshell (Qt6), Qt6 Declarative, Qt6 ShaderTools (qsb)"
            log "  Optional: Qt6 Multimedia, ffmpeg, ImageMagick (magick), hyprcursor-util, rsvg-convert, grim, slurp, wl-copy, wpctl, brightnessctl, cava"
            ;;
    esac
}

run_dependency_audit() {
    local distro="$1"
    local missing_required=0
    local missing_optional=0

    log "Detected distribution family: ${distro}"

    local req
    for req in cargo rustc quickshell; do
        if command -v "${req}" >/dev/null 2>&1; then
            log "  [OK]   required: ${req} ($(command -v "${req}"))"
        else
            warn "  [MISS] required: ${req}"
            missing_required=$((missing_required + 1))
        fi
    done

    local qsb_bin=""
    if qsb_bin="$(find_qt6_tool qsb)"; then
        log "  [OK]   required: qt6 qsb (${qsb_bin})"
    else
        warn "  [MISS] required: qt6 qsb (Qt6 ShaderTools)"
        missing_required=$((missing_required + 1))
    fi

    local qmllint_bin=""
    if qmllint_bin="$(find_qt6_tool qmllint)"; then
        log "  [OK]   optional: qt6 qmllint (${qmllint_bin})"
    else
        log "  [OPT]  missing:  qt6 qmllint (recommended for QML linting)"
        missing_optional=$((missing_optional + 1))
    fi

    local compositor_found=0
    if command -v hyprctl >/dev/null 2>&1; then
        log "  [OK]   compositor: Hyprland (hyprctl)"
        compositor_found=1
    fi
    if command -v niri >/dev/null 2>&1; then
        log "  [OK]   compositor: Niri (niri)"
        compositor_found=1
    fi
    if [[ "${compositor_found}" -eq 0 ]]; then
        warn "  [WARN] compositor: neither hyprctl nor niri detected in PATH"
    fi

    local opt
    for opt in ffmpeg magick hyprcursor-util rsvg-convert grim slurp wl-copy wpctl brightnessctl cava; do
        if command -v "${opt}" >/dev/null 2>&1; then
            log "  [OK]   optional: ${opt}"
        else
            log "  [OPT]  missing:  ${opt}"
            missing_optional=$((missing_optional + 1))
        fi
    done

    if [[ "${missing_required}" -gt 0 ]]; then
        print_distro_install_hint "${distro}"
    elif [[ "${missing_optional}" -gt 0 ]]; then
        log "Core dependencies satisfied (${missing_optional} optional tool(s) not installed)."
        print_distro_install_hint "${distro}"
    else
        log "All required and optional dependencies are present."
    fi

    return "${missing_required}"
}

backup_if_exists() {
    local target="$1"
    local new_source="$2"
    if [[ ! -e "${target}" && ! -L "${target}" ]]; then
        return 0
    fi
    if [[ -f "${target}" && -f "${new_source}" ]] && cmp -s -- "${target}" "${new_source}"; then
        return 0
    fi

    local backup_path="${target}.aether.bak"
    if [[ -e "${backup_path}" || -L "${backup_path}" ]]; then
        backup_path="${target}.aether.bak.$(date -u +%Y%m%dT%H%M%SZ)"
    fi

    if [[ "${MODE}" == "dry-run" ]]; then
        log "[dry-run] Would back up existing '${target}' -> '${backup_path}'"
    else
        cp -a -- "${target}" "${backup_path}"
        log "Backed up existing '${target}' -> '${backup_path}'"
    fi
}

install_file_atomic() {
    local src="$1"
    local dest="$2"
    local perms="$3"

    backup_if_exists "${dest}" "${src}"

    if [[ "${MODE}" == "dry-run" ]]; then
        log "[dry-run] Would install (${perms}) '${src}' -> '${dest}'"
        return 0
    fi

    mkdir -p -- "$(dirname -- "${dest}")"
    local stage="${dest}.aether.tmp.$$"
    install -m "${perms}" -- "${src}" "${stage}"
    mv -f -- "${stage}" "${dest}"
    log "Installed ${dest}"
}

write_systemd_units() {
    local bin_dir="$1"
    local shell_qml_path="$2"
    local systemd_dir="${CONFIG_HOME}/systemd/user"
    local quickshell_bin
    quickshell_bin="$(command -v quickshell 2>/dev/null || printf '/usr/bin/quickshell')"

    local aetherd_unit="${TMP_WORK}/aetherd.service"
    cat > "${aetherd_unit}" <<EOF
[Unit]
Description=Aether Engine Daemon
PartOf=graphical-session.target
After=graphical-session.target

[Service]
Type=simple
ExecStart=${bin_dir}/aetherd
Restart=on-failure
RestartSec=1

[Install]
WantedBy=graphical-session.target
EOF

    local shell_unit="${TMP_WORK}/aether-shell.service"
    cat > "${shell_unit}" <<EOF
[Unit]
Description=Aether Engine Quickshell Desktop Shell
PartOf=graphical-session.target
After=aetherd.service graphical-session.target
Requires=aetherd.service
ConditionEnvironment=WAYLAND_DISPLAY

[Service]
Type=simple
ExecStart=${quickshell_bin} -p ${shell_qml_path}
Restart=on-failure
RestartSec=1

[Install]
WantedBy=graphical-session.target
EOF

    install_file_atomic "${aetherd_unit}" "${systemd_dir}/aetherd.service" 0644
    install_file_atomic "${shell_unit}" "${systemd_dir}/aether-shell.service" 0644

    if [[ "${ENABLE_SERVICES}" -eq 1 ]]; then
        if [[ "${MODE}" == "dry-run" ]]; then
            log "[dry-run] Would run: systemctl --user daemon-reload && systemctl --user enable aetherd.service aether-shell.service"
        else
            if command -v systemctl >/dev/null 2>&1; then
                systemctl --user daemon-reload
                systemctl --user enable aetherd.service aether-shell.service
                log "Enabled aetherd.service and aether-shell.service for graphical-session.target"
            else
                warn "systemctl not found; enable user services manually"
            fi
        fi
    else
        log "Systemd units written (pass --enable-services or run 'systemctl --user daemon-reload && systemctl --user enable aetherd.service aether-shell.service')."
    fi
}

install_shell_assets() {
    local target_shell_dir="${DATA_HOME}/aether-engine/shell"
    if [[ "${SHELL_INSTALL_MODE}" == "link" ]]; then
        log "Shell mode 'link': systemd unit will point directly at ${REPO_ROOT}/shell/shell.qml"
        return 0
    fi

    if [[ "${MODE}" == "dry-run" ]]; then
        if [[ -d "${target_shell_dir}" ]]; then
            log "[dry-run] Would back up existing '${target_shell_dir}' -> '${target_shell_dir}.aether.bak' and copy ${REPO_ROOT}/shell/"
        else
            log "[dry-run] Would copy ${REPO_ROOT}/shell/ -> ${target_shell_dir}"
        fi
        return 0
    fi

    mkdir -p -- "$(dirname -- "${target_shell_dir}")"
    if [[ -e "${target_shell_dir}" ]]; then
        local backup_dir="${target_shell_dir}.aether.bak"
        if [[ -e "${backup_dir}" ]]; then
            backup_dir="${target_shell_dir}.aether.bak.$(date -u +%Y%m%dT%H%M%SZ)"
        fi
        mv -- "${target_shell_dir}" "${backup_dir}"
        log "Backed up existing shell directory -> ${backup_dir}"
    fi
    local stage_dir="${target_shell_dir}.aether.tmp.$$"
    cp -a -- "${REPO_ROOT}/shell" "${stage_dir}"
    mv -f -- "${stage_dir}" "${target_shell_dir}"
    log "Installed QML shell into ${target_shell_dir}"
}

main() {
    if [[ "$(id -u)" -eq 0 ]]; then
        die "Refusing to run as root: packaging/aether-setup.sh is strictly user-space only."
    fi

    TMP_WORK="$(mktemp -d)"
    local distro
    distro="$(detect_distro)"

    local missing_required=0
    if ! run_dependency_audit "${distro}"; then
        missing_required=$?
    fi

    if [[ "${MODE}" == "check" ]]; then
        if [[ "${missing_required}" -gt 0 ]]; then
            die "Environment check found ${missing_required} missing required tool(s)."
        fi
        log "Environment check PASSED."
        exit 0
    fi

    local bin_dir="${PREFIX}/bin"
    local apps_dir="${DATA_HOME}/applications"
    local shell_qml_path="${DATA_HOME}/aether-engine/shell/shell.qml"
    if [[ "${SHELL_INSTALL_MODE}" == "link" ]]; then
        shell_qml_path="${REPO_ROOT}/shell/shell.qml"
    fi

    if declare -F quarantine_validate_mode >/dev/null 2>&1; then
        quarantine_validate_mode "${QUARANTINE_MODE}" || die "Invalid --quarantine-mode '${QUARANTINE_MODE}' (expected clean|coexist|abort)"
        if [[ "${MODE}" == "dry-run" || "${MODE}" == "apply" ]]; then
            XDG_CONFIG_HOME="${CONFIG_HOME}" quarantine_scan "${REPO_ROOT}"
            if quarantine_has_conflicts; then
                quarantine_print_summary
                local q_mode
                q_mode="$(quarantine_prompt_mode "${QUARANTINE_MODE}")"
                case "${q_mode}" in
                    abort)
                        log "Aborted by user due to desktop conflicts (0 changes)."
                        exit 0
                        ;;
                    coexist)
                        INSTALL_SYSTEMD=0
                        quarantine_print_coexist_hints
                        ;;
                    clean)
                        if [[ "${MODE}" == "dry-run" ]]; then
                            XDG_CONFIG_HOME="${CONFIG_HOME}" quarantine_apply_clean 1
                        else
                            XDG_CONFIG_HOME="${CONFIG_HOME}" quarantine_apply_clean 0
                        fi
                        ;;
                esac
            fi
        fi
    fi

    if [[ "${SKIP_BUILD}" -eq 0 ]]; then
        if [[ "${MODE}" == "dry-run" ]]; then
            log "[dry-run] Would run: cargo build --release --locked --workspace (in ${REPO_ROOT})"
        else
            [[ "${missing_required}" -eq 0 ]] || die "Cannot build with missing required dependencies (run --check first)"
            (cd -- "${REPO_ROOT}" && cargo build --release --locked --workspace)
        fi
    else
        log "Skipping cargo build (--skip-build)"
    fi

    local aetherd_bin="${REPO_ROOT}/target/release/aetherd"
    local aetherctl_bin="${REPO_ROOT}/target/release/aetherctl"
    if [[ "${MODE}" == "apply" ]]; then
        [[ -x "${aetherd_bin}" ]] || die "Built binary not found: ${aetherd_bin}"
        [[ -x "${aetherctl_bin}" ]] || die "Built binary not found: ${aetherctl_bin}"
    fi

    install_file_atomic "${aetherd_bin}" "${bin_dir}/aetherd" 0755
    install_file_atomic "${aetherctl_bin}" "${bin_dir}/aetherctl" 0755
    install_shell_assets

    local desktop_src="${REPO_ROOT}/packaging/desktop/aether-handler.desktop"
    if [[ -f "${desktop_src}" ]]; then
        local rendered_desktop="${TMP_WORK}/aether-handler.desktop"
        sed "s|^Exec=aetherctl |Exec=${bin_dir}/aetherctl |" "${desktop_src}" > "${rendered_desktop}"
        install_file_atomic "${rendered_desktop}" "${apps_dir}/aether-handler.desktop" 0644
    fi

    if [[ "${INSTALL_SYSTEMD}" -eq 1 ]]; then
        write_systemd_units "${bin_dir}" "${shell_qml_path}"
    else
        log "Skipping systemd user units (--no-systemd)"
    fi

    case ":${PATH}:" in
        *":${bin_dir}:"*) ;;
        *) warn "${bin_dir} is not currently in PATH; add 'export PATH=\"${bin_dir}:\$PATH\"' to your shell profile." ;;
    esac

    log "Setup finished cleanly (mode=${MODE}, prefix=${PREFIX}, config=${CONFIG_HOME}, data=${DATA_HOME})."
}

main
