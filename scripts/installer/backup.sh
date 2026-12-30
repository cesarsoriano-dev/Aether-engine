#!/usr/bin/env bash

AETHER_LAST_SNAPSHOT_ID=""
AETHER_LAST_SNAPSHOT_DIR=""
declare -ga AETHER_SNAPSHOT_BACKED_PATHS=()
declare -ga AETHER_SNAPSHOT_DISABLED_DAEMONS=()
declare -ga AETHER_SNAPSHOT_CREATED_FILES=()

backup_root_dir() {
    local state_home="${XDG_STATE_HOME:-${HOME}/.local/state}"
    printf '%s/aether/backups\n' "${state_home}"
}

backup_json_escape() {
    local s="${1:-}"
    s="${s//\\/\\\\}"
    s="${s//\"/\\\"}"
    s="${s//$'\n'/\\n}"
    s="${s//$'\r'/\\r}"
    s="${s//$'\t'/\\t}"
    printf '%s' "${s}"
}

backup_json_array() {
    local first=1 item escaped
    printf '['
    for item in "$@"; do
        [[ -z "${item}" ]] && continue
        escaped="$(backup_json_escape "${item}")"
        if [[ "${first}" -eq 1 ]]; then
            printf '"%s"' "${escaped}"
            first=0
        else
            printf ', "%s"' "${escaped}"
        fi
    done
    printf ']'
}

backup_rel_from_home() {
    local abs="${1}"
    if [[ "${abs}" == "${HOME}/"* ]]; then
        printf '%s\n' "${abs#"${HOME}/"}"
    else
        printf '%s\n' "${abs#/}"
    fi
}

backup_collect_target_paths() {
    local cfg_home="${XDG_CONFIG_HOME:-${HOME}/.config}"
    local data_home="${XDG_DATA_HOME:-${HOME}/.local/share}"
    local -a candidates=(
        "${cfg_home}/systemd/user/aetherd.service"
        "${cfg_home}/systemd/user/aether-shell.service"
        "${HOME}/.local/bin/aetherd"
        "${HOME}/.local/bin/aetherctl"
    )

    case "${AETHER_SELECTED_COMPOSITOR:-hyprland}" in
        hyprland)
            candidates+=("${cfg_home}/hypr/hyprland.conf" "${cfg_home}/hypr/hyprland.lua")
            ;;
        niri)
            candidates+=("${cfg_home}/niri/config.kdl")
            ;;
        sway)
            candidates+=("${cfg_home}/sway/config")
            ;;
        river)
            candidates+=("${cfg_home}/river/init")
            ;;
        labwc)
            candidates+=("${cfg_home}/labwc/rc.xml")
            ;;
        mangowc)
            candidates+=("${cfg_home}/mango/config.conf")
            ;;
        i3)
            candidates+=("${cfg_home}/i3/config")
            ;;
    esac

    if [[ "${AETHER_INTEGRATION_PROFILE:-recommended}" == "recommended" ]]; then
        candidates+=(
            "${cfg_home}/kitty/kitty.conf"
            "${cfg_home}/gtk-3.0/settings.ini"
            "${cfg_home}/gtk-4.0/settings.ini"
            "${cfg_home}/MangoHud/MangoHud.conf"
        )
    fi

    if [[ -e "${data_home}/aether/shell/shell.qml" ]]; then
        candidates+=("${data_home}/aether/shell/shell.qml")
    fi

    local p
    for p in "${candidates[@]}"; do
        if [[ -e "${p}" || -L "${p}" ]]; then
            printf '%s\n' "${p}"
        fi
    done
}

backup_state_fingerprint() {
    local -a paths=("$@")
    local raw="comp=${AETHER_SELECTED_COMPOSITOR:-base};prof=${AETHER_INTEGRATION_PROFILE:-recommended};"
    local p stat_str
    for p in "${paths[@]}"; do
        if [[ -e "${p}" || -L "${p}" ]]; then
            stat_str="$(stat -c '%s:%Y' "${p}" 2>/dev/null || echo '0:0')"
            raw+="${p}=${stat_str};"
        fi
    done
    if command -v sha256sum >/dev/null 2>&1; then
        printf '%s' "${raw}" | sha256sum | awk '{print $1}'
    else
        printf '%s' "${raw}" | cksum | awk '{print $1}'
    fi
}

backup_write_manifest_atomic() {
    local snap_dir="${1}"
    local timestamp="${2}"
    local fingerprint="${3}"
    local manifest_path="${snap_dir}/manifest.json"
    local tmp_path="${manifest_path}.tmp.$$"

    local backed_json disabled_json created_json
    backed_json="$(backup_json_array "${AETHER_SNAPSHOT_BACKED_PATHS[@]}")"
    disabled_json="$(backup_json_array "${AETHER_SNAPSHOT_DISABLED_DAEMONS[@]}")"
    created_json="$(backup_json_array "${AETHER_SNAPSHOT_CREATED_FILES[@]}")"

    cat > "${tmp_path}" <<EOF
{
  "schema_version": 1,
  "timestamp": "$(backup_json_escape "${timestamp}")",
  "distro_id": "$(backup_json_escape "${AETHER_DISTRO_ID:-other}")",
  "compositor": "$(backup_json_escape "${AETHER_SELECTED_COMPOSITOR:-base}")",
  "profile": "$(backup_json_escape "${AETHER_INTEGRATION_PROFILE:-recommended}")",
  "fingerprint": "$(backup_json_escape "${fingerprint}")",
  "backed_up_paths": ${backed_json},
  "disabled_daemons": ${disabled_json},
  "created_files": ${created_json}
}
EOF
    mv -f "${tmp_path}" "${manifest_path}"
}

backup_latest_snapshot_id() {
    local root
    root="$(backup_root_dir)"
    [[ -d "${root}" ]] || return 1
    local latest=""
    local d
    for d in "${root}"/*; do
        [[ -f "${d}/manifest.json" ]] || continue
        latest="$(basename -- "${d}")"
    done
    if [[ -n "${latest}" ]]; then
        printf '%s\n' "${latest}"
        return 0
    fi
    return 1
}

backup_manifest_field() {
    local manifest="${1}"
    local field="${2}"
    awk -v key="\"${field}\"" '
        index($0, key) {
            sub(/^[^:]*:[[:space:]]*"/, "")
            sub(/",?[[:space:]]*$/, "")
            print
            exit
        }
    ' "${manifest}"
}

backup_manifest_array() {
    local manifest="${1}"
    local field="${2}"
    local line
    line="$(grep -m1 "\"${field}\"" "${manifest}" 2>/dev/null || true)"
    [[ -z "${line}" ]] && return 0
    line="${line#*[}"
    line="${line%]*}"
    [[ -z "${line// /}" ]] && return 0
    local IFS=','
    local -a parts=()
    read -ra parts <<< "${line}"
    local item
    for item in "${parts[@]}"; do
        item="${item#"${item%%[![:space:]]*}"}"
        item="${item%"${item##*[![:space:]]}"}"
        item="${item#\"}"
        item="${item%\"}"
        item="${item//\\\"/\"}"
        item="${item//\\\\/\\}"
        [[ -n "${item}" ]] && printf '%s\n' "${item}"
    done
}

create_backup_snapshot() {
    local disabled_csv="${1:-}"
    local -a existing_paths=()
    mapfile -t existing_paths < <(backup_collect_target_paths)

    AETHER_SNAPSHOT_BACKED_PATHS=()
    AETHER_SNAPSHOT_DISABLED_DAEMONS=()
    AETHER_SNAPSHOT_CREATED_FILES=()

    if [[ -n "${disabled_csv}" ]]; then
        local IFS=','
        read -ra AETHER_SNAPSHOT_DISABLED_DAEMONS <<< "${disabled_csv}"
    fi

    if [[ "${OPT_DRY_RUN:-0}" -eq 1 ]]; then
        AETHER_LAST_SNAPSHOT_ID="dry-run"
        AETHER_LAST_SNAPSHOT_DIR=""
        printf '%s\n' "${existing_paths[@]}"
        return 0
    fi

    local root fp latest_id latest_fp
    root="$(backup_root_dir)"
    fp="$(backup_state_fingerprint "${existing_paths[@]}")"

    if latest_id="$(backup_latest_snapshot_id)"; then
        latest_fp="$(backup_manifest_field "${root}/${latest_id}/manifest.json" "fingerprint")"
        if [[ -n "${latest_fp}" && "${latest_fp}" == "${fp}" && -z "${disabled_csv}" ]]; then
            AETHER_LAST_SNAPSHOT_ID="${latest_id}"
            AETHER_LAST_SNAPSHOT_DIR="${root}/${latest_id}"
            mapfile -t AETHER_SNAPSHOT_BACKED_PATHS < <(backup_manifest_array "${AETHER_LAST_SNAPSHOT_DIR}/manifest.json" "backed_up_paths")
            mapfile -t AETHER_SNAPSHOT_DISABLED_DAEMONS < <(backup_manifest_array "${AETHER_LAST_SNAPSHOT_DIR}/manifest.json" "disabled_daemons")
            mapfile -t AETHER_SNAPSHOT_CREATED_FILES < <(backup_manifest_array "${AETHER_LAST_SNAPSHOT_DIR}/manifest.json" "created_files")
            return 0
        fi
    fi

    local ts snap_id snap_dir suffix=0
    ts="$(date +%Y%m%d-%H%M%S)"
    snap_id="${ts}"
    while [[ -e "${root}/${snap_id}" ]]; do
        suffix=$((suffix + 1))
        snap_id="${ts}-${suffix}"
    done
    snap_dir="${root}/${snap_id}"
    mkdir -p "${snap_dir}/files"

    local p rel dest
    for p in "${existing_paths[@]}"; do
        rel="$(backup_rel_from_home "${p}")"
        dest="${snap_dir}/files/${rel}"
        if [[ ! -e "${dest}" && ! -L "${dest}" ]]; then
            mkdir -p "$(dirname -- "${dest}")"
            cp -a "${p}" "${dest}"
        fi
        AETHER_SNAPSHOT_BACKED_PATHS+=("${p}")
    done

    AETHER_LAST_SNAPSHOT_ID="${snap_id}"
    AETHER_LAST_SNAPSHOT_DIR="${snap_dir}"
    backup_write_manifest_atomic "${snap_dir}" "${ts}" "${fp}"
    return 0
}

backup_record_created_file() {
    local path="${1:-}"
    [[ -z "${path}" ]] && return 0
    [[ "${OPT_DRY_RUN:-0}" -eq 1 ]] && return 0
    [[ -z "${AETHER_LAST_SNAPSHOT_DIR}" || ! -f "${AETHER_LAST_SNAPSHOT_DIR}/manifest.json" ]] && return 0

    local existing
    for existing in "${AETHER_SNAPSHOT_BACKED_PATHS[@]}"; do
        [[ "${existing}" == "${path}" ]] && return 0
    done
    for existing in "${AETHER_SNAPSHOT_CREATED_FILES[@]}"; do
        [[ "${existing}" == "${path}" ]] && return 0
    done

    AETHER_SNAPSHOT_CREATED_FILES+=("${path}")
    local ts fp
    ts="$(backup_manifest_field "${AETHER_LAST_SNAPSHOT_DIR}/manifest.json" "timestamp")"
    fp="$(backup_manifest_field "${AETHER_LAST_SNAPSHOT_DIR}/manifest.json" "fingerprint")"
    backup_write_manifest_atomic "${AETHER_LAST_SNAPSHOT_DIR}" "${ts}" "${fp}"
}

list_backup_snapshots() {
    local root
    root="$(backup_root_dir)"
    [[ -d "${root}" ]] || return 0
    local -a ids=()
    local d
    for d in "${root}"/*; do
        [[ -f "${d}/manifest.json" ]] || continue
        ids+=("$(basename -- "${d}")")
    done
    (( ${#ids[@]} == 0 )) && return 0

    local id comp prof ts
    while IFS= read -r id; do
        ts="$(backup_manifest_field "${root}/${id}/manifest.json" "timestamp")"
        comp="$(backup_manifest_field "${root}/${id}/manifest.json" "compositor")"
        prof="$(backup_manifest_field "${root}/${id}/manifest.json" "profile")"
        printf '%s|%s|%s|%s\n' "${id}" "${ts}" "${comp}" "${prof}"
    done < <(printf '%s\n' "${ids[@]}" | sort -r)
}

restore_backup_snapshot() {
    local snap_id="${1:-}"
    local root snap_dir manifest
    root="$(backup_root_dir)"
    snap_dir="${root}/${snap_id}"
    manifest="${snap_dir}/manifest.json"

    if [[ -z "${snap_id}" || ! -f "${manifest}" ]]; then
        return 1
    fi

    local -a backed=()
    local -a created=()
    local -a disabled=()
    mapfile -t backed < <(backup_manifest_array "${manifest}" "backed_up_paths")
    mapfile -t created < <(backup_manifest_array "${manifest}" "created_files")
    mapfile -t disabled < <(backup_manifest_array "${manifest}" "disabled_daemons")

    if [[ "${OPT_DRY_RUN:-0}" -eq 1 ]]; then
        printf '[dry-run] restore snapshot %s (restore=%d, remove=%d, daemons=%d)\n' \
            "${snap_id}" "${#backed[@]}" "${#created[@]}" "${#disabled[@]}"
        return 0
    fi

    local p rel src
    for p in "${backed[@]}"; do
        rel="$(backup_rel_from_home "${p}")"
        src="${snap_dir}/files/${rel}"
        if [[ -e "${src}" || -L "${src}" ]]; then
            mkdir -p "$(dirname -- "${p}")"
            cp -a "${src}" "${p}"
        fi
    done

    for p in "${created[@]}"; do
        if [[ "${p}" == "${HOME}/"* && ( -e "${p}" || -L "${p}" ) ]]; then
            rm -rf -- "${p}"
        fi
    done

    local d
    for d in "${disabled[@]}"; do
        if [[ "${IS_TTY:-0}" -eq 0 ]] && command -v systemctl >/dev/null 2>&1; then
            systemctl --user enable --now "${d}.service" >/dev/null 2>&1 || true
        fi
    done

    return 0
}
