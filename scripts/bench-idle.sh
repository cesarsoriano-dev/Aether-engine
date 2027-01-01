#!/usr/bin/env bash
set -euo pipefail

WINDOW_SECS=30
OUT_DIR="bench-results"
AETHERCTL_BIN="./target/release/aetherctl"
SHELL_DIR="./shell"
OFFLINE_ONLY=0
DRY_RUN=0
COMPARE_PID=""
COMPARE_CMD=""
ORIG_ARGS=("$@")

usage() {
  cat <<'EOF'
Usage: scripts/bench-idle.sh [OPTIONS]

Reproducible, root-free Zero-Idle and memory benchmark harness for Aether Engine.

Options:
  --window <secs>        Idle sampling window in seconds (default: 30)
  --out <dir>            Output directory for JSON and Markdown reports (default: bench-results)
  --out-dir <dir>        Alias for --out
  --offline-only         Skip live /proc sampling and sleep (CI-safe fast path)
  --dry-run              Print planned commands and exit without writing files
  --compare-pid <pid>    Optional local baseline process PID to measure alongside Aether
  --compare-cmd <name>   Optional local baseline process name (e.g. waybar, ags)
  --bin <path>           Path to aetherctl binary (default: ./target/release/aetherctl)
  --shell-dir <dir>      Path to QML shell directory (default: ./shell)
  -h, --help             Show this help message
EOF
}

parse_args() {
  while [[ $# -gt 0 ]]; do
    case "$1" in
      --window)
        WINDOW_SECS="${2:-}"
        shift 2
        ;;
      --out|--out-dir)
        OUT_DIR="${2:-}"
        shift 2
        ;;
      --offline-only)
        OFFLINE_ONLY=1
        shift
        ;;
      --dry-run)
        DRY_RUN=1
        shift
        ;;
      --compare-pid)
        COMPARE_PID="${2:-}"
        shift 2
        ;;
      --compare-cmd)
        COMPARE_CMD="${2:-}"
        shift 2
        ;;
      --bin)
        AETHERCTL_BIN="${2:-}"
        shift 2
        ;;
      --shell-dir)
        SHELL_DIR="${2:-}"
        shift 2
        ;;
      -h|--help)
        usage
        exit 0
        ;;
      *)
        printf 'Unknown argument: %s\n' "$1" >&2
        usage >&2
        exit 2
        ;;
    esac
  done
}

validate_inputs() {
  if ! [[ "${WINDOW_SECS}" =~ ^[0-9]+$ ]] || [[ "${WINDOW_SECS}" -lt 1 ]]; then
    printf 'Error: --window must be a positive integer (got: %s)\n' "${WINDOW_SECS}" >&2
    exit 2
  fi
  if [[ -n "${COMPARE_PID}" ]] && ! [[ "${COMPARE_PID}" =~ ^[0-9]+$ ]]; then
    printf 'Error: --compare-pid must be numeric (got: %s)\n' "${COMPARE_PID}" >&2
    exit 2
  fi
  if [[ ! -x "${AETHERCTL_BIN}" ]]; then
    printf 'Error: executable aetherctl binary not found at %s\n' "${AETHERCTL_BIN}" >&2
    printf 'Build it first with: cargo build --release --workspace\n' >&2
    exit 1
  fi
  if [[ ! -d "${SHELL_DIR}" ]]; then
    printf 'Error: shell directory not found at %s\n' "${SHELL_DIR}" >&2
    exit 1
  fi
}

detect_compositor() {
  if [[ -n "${HYPRLAND_INSTANCE_SIGNATURE:-}" ]]; then
    printf 'hyprland'
  elif [[ -n "${NIRI_SOCKET:-}" ]]; then
    printf 'niri'
  elif [[ -n "${SWAYSOCK:-}" ]]; then
    printf 'sway'
  elif [[ -n "${I3SOCK:-}" ]]; then
    printf 'i3'
  elif [[ -n "${WAYLAND_DISPLAY:-}" ]]; then
    printf 'wayland-generic'
  elif [[ -n "${DISPLAY:-}" ]]; then
    printf 'x11-generic'
  else
    printf 'headless'
  fi
}

detect_qt_version() {
  if command -v qmake6 >/dev/null 2>&1; then
    qmake6 -query QT_VERSION 2>/dev/null || printf 'unknown'
  elif command -v qtdiag6 >/dev/null 2>&1; then
    qtdiag6 2>/dev/null | awk '/^Qt / { print $2; exit }' || printf 'unknown'
  else
    printf 'unavailable'
  fi
}

detect_quickshell_version() {
  if command -v quickshell >/dev/null 2>&1; then
    quickshell --version 2>/dev/null | head -n 1 || printf 'unknown'
  else
    printf 'unavailable'
  fi
}

detect_active_edition() {
  if [[ "${OFFLINE_ONLY}" -eq 1 ]]; then
    printf 'offline'
    return
  fi
  local raw
  raw="$("${AETHERCTL_BIN}" edition status --json 2>/dev/null || true)"
  if [[ -z "${raw}" ]]; then
    printf 'unavailable'
    return
  fi
  python3 -c 'import json,sys; d=json.loads(sys.argv[1]); print(d.get("slug") or d.get("active_edition") or "unknown")' "${raw}" 2>/dev/null || printf 'unknown'
}

find_user_pid() {
  local proc_name="$1"
  local uid
  uid="$(id -u)"
  pgrep -u "${uid}" -x "${proc_name}" 2>/dev/null | head -n 1 || true
}

read_proc_status_field() {
  local pid="$1"
  local field="$2"
  if [[ -z "${pid}" ]] || [[ ! -r "/proc/${pid}/status" ]]; then
    printf '0'
    return
  fi
  awk -v key="${field}:" '$1 == key { print $2; found=1; exit } END { if (!found) print 0 }' "/proc/${pid}/status"
}

read_proc_pss_kb() {
  local pid="$1"
  if [[ -z "${pid}" ]] || [[ ! -r "/proc/${pid}/smaps_rollup" ]]; then
    printf '0'
    return
  fi
  awk '$1 == "Pss:" { print $2; found=1; exit } END { if (!found) print 0 }' "/proc/${pid}/smaps_rollup"
}

format_repro_command() {
  local cmd="./scripts/bench-idle.sh"
  local arg
  for arg in "${ORIG_ARGS[@]}"; do
    cmd+=" $(printf '%q' "${arg}")"
  done
  printf '%s' "${cmd}"
}

print_dry_run() {
  printf '[dry-run] out_dir=%s window_secs=%s offline_only=%s\n' "${OUT_DIR}" "${WINDOW_SECS}" "${OFFLINE_ONLY}"
  printf '[dry-run] would run: %s bench --offline --report json --shell-dir %s --check-budgets\n' "${AETHERCTL_BIN}" "${SHELL_DIR}"
  printf '[dry-run] would run: %s bench --offline --compare --report json --shell-dir %s --check-budgets\n' "${AETHERCTL_BIN}" "${SHELL_DIR}"
  if [[ "${OFFLINE_ONLY}" -eq 0 ]]; then
    printf '[dry-run] would sample /proc/<pid>/status for aetherd, quickshell'
    if [[ -n "${COMPARE_PID}" ]]; then
      printf ', compare_pid=%s' "${COMPARE_PID}"
    elif [[ -n "${COMPARE_CMD}" ]]; then
      printf ', compare_cmd=%s' "${COMPARE_CMD}"
    fi
    printf ' over %ss\n' "${WINDOW_SECS}"
  fi
  printf '[dry-run] would write: %s/bench-idle-report.json and %s/bench-idle-report.md\n' "${OUT_DIR}" "${OUT_DIR}"
}

parse_args "$@"
validate_inputs

if [[ "${DRY_RUN}" -eq 1 ]]; then
  print_dry_run
  exit 0
fi

mkdir -p "${OUT_DIR}"

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "${TMP_DIR}"' EXIT

OFFLINE_JSON_FILE="${TMP_DIR}/offline-bench.json"
COMPARE_JSON_FILE="${TMP_DIR}/compare-bench.json"

"${AETHERCTL_BIN}" bench --offline --report json --shell-dir "${SHELL_DIR}" --check-budgets > "${OFFLINE_JSON_FILE}"
"${AETHERCTL_BIN}" bench --offline --compare --report json --shell-dir "${SHELL_DIR}" --check-budgets > "${COMPARE_JSON_FILE}"

TIMESTAMP_UTC="$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
GIT_REV="$(git rev-parse --short HEAD 2>/dev/null || printf 'unknown')"
KERNEL_INFO="$(uname -r)"
CPU_MODEL="$(awk -F': ' '/model name/ { print $2; exit }' /proc/cpuinfo 2>/dev/null || printf 'unknown')"
MEM_TOTAL_KB="$(awk '/MemTotal:/ { print $2; exit }' /proc/meminfo 2>/dev/null || printf '0')"
COMPOSITOR="$(detect_compositor)"
ACTIVE_EDITION="$(detect_active_edition)"
QT_VERSION="$(detect_qt_version)"
QUICKSHELL_VERSION="$(detect_quickshell_version)"
REPRO_CMD="$(format_repro_command)"

AETHERD_PID=""
QUICKSHELL_PID=""
BASE_PID=""
BASE_LABEL="none"

if [[ "${OFFLINE_ONLY}" -eq 0 ]]; then
  AETHERD_PID="$(find_user_pid "aetherd")"
  QUICKSHELL_PID="$(find_user_pid "quickshell")"
  if [[ -n "${COMPARE_PID}" ]]; then
    BASE_PID="${COMPARE_PID}"
    BASE_LABEL="pid:${COMPARE_PID}"
  elif [[ -n "${COMPARE_CMD}" ]]; then
    BASE_PID="$(find_user_pid "${COMPARE_CMD}")"
    BASE_LABEL="${COMPARE_CMD}"
  fi
fi

AETHERD_VOL_0="$(read_proc_status_field "${AETHERD_PID}" "voluntary_ctxt_switches")"
AETHERD_NONVOL_0="$(read_proc_status_field "${AETHERD_PID}" "nonvoluntary_ctxt_switches")"
QUICKSHELL_VOL_0="$(read_proc_status_field "${QUICKSHELL_PID}" "voluntary_ctxt_switches")"
QUICKSHELL_NONVOL_0="$(read_proc_status_field "${QUICKSHELL_PID}" "nonvoluntary_ctxt_switches")"
BASE_VOL_0="$(read_proc_status_field "${BASE_PID}" "voluntary_ctxt_switches")"
BASE_NONVOL_0="$(read_proc_status_field "${BASE_PID}" "nonvoluntary_ctxt_switches")"

SAMPLED_LIVE=0
if [[ "${OFFLINE_ONLY}" -eq 0 ]] && { [[ -n "${AETHERD_PID}" ]] || [[ -n "${QUICKSHELL_PID}" ]] || [[ -n "${BASE_PID}" ]]; }; then
  SAMPLED_LIVE=1
  sleep "${WINDOW_SECS}"
fi

AETHERD_RSS_KB="$(read_proc_status_field "${AETHERD_PID}" "VmRSS")"
AETHERD_PSS_KB="$(read_proc_pss_kb "${AETHERD_PID}")"
AETHERD_VOL_1="$(read_proc_status_field "${AETHERD_PID}" "voluntary_ctxt_switches")"
AETHERD_NONVOL_1="$(read_proc_status_field "${AETHERD_PID}" "nonvoluntary_ctxt_switches")"

QUICKSHELL_RSS_KB="$(read_proc_status_field "${QUICKSHELL_PID}" "VmRSS")"
QUICKSHELL_PSS_KB="$(read_proc_pss_kb "${QUICKSHELL_PID}")"
QUICKSHELL_VOL_1="$(read_proc_status_field "${QUICKSHELL_PID}" "voluntary_ctxt_switches")"
QUICKSHELL_NONVOL_1="$(read_proc_status_field "${QUICKSHELL_PID}" "nonvoluntary_ctxt_switches")"

BASE_RSS_KB="$(read_proc_status_field "${BASE_PID}" "VmRSS")"
BASE_PSS_KB="$(read_proc_pss_kb "${BASE_PID}")"
BASE_VOL_1="$(read_proc_status_field "${BASE_PID}" "voluntary_ctxt_switches")"
BASE_NONVOL_1="$(read_proc_status_field "${BASE_PID}" "nonvoluntary_ctxt_switches")"

REPORT_JSON="${OUT_DIR}/bench-idle-report.json"
REPORT_MD="${OUT_DIR}/bench-idle-report.md"

python3 - \
  "${OFFLINE_JSON_FILE}" "${COMPARE_JSON_FILE}" "${REPORT_JSON}" "${REPORT_MD}" \
  "${TIMESTAMP_UTC}" "${GIT_REV}" "${KERNEL_INFO}" "${CPU_MODEL}" "${MEM_TOTAL_KB}" \
  "${COMPOSITOR}" "${ACTIVE_EDITION}" "${QT_VERSION}" "${QUICKSHELL_VERSION}" \
  "${WINDOW_SECS}" "${OFFLINE_ONLY}" "${SAMPLED_LIVE}" "${REPRO_CMD}" \
  "${AETHERD_PID:-none}" "${AETHERD_RSS_KB}" "${AETHERD_PSS_KB}" "${AETHERD_VOL_0}" "${AETHERD_VOL_1}" "${AETHERD_NONVOL_0}" "${AETHERD_NONVOL_1}" \
  "${QUICKSHELL_PID:-none}" "${QUICKSHELL_RSS_KB}" "${QUICKSHELL_PSS_KB}" "${QUICKSHELL_VOL_0}" "${QUICKSHELL_VOL_1}" "${QUICKSHELL_NONVOL_0}" "${QUICKSHELL_NONVOL_1}" \
  "${BASE_LABEL}" "${BASE_PID:-none}" "${BASE_RSS_KB}" "${BASE_PSS_KB}" "${BASE_VOL_0}" "${BASE_VOL_1}" "${BASE_NONVOL_0}" "${BASE_NONVOL_1}" <<'PY'
import json
import pathlib
import sys

(
    offline_path,
    compare_path,
    report_json_path,
    report_md_path,
    ts_utc,
    git_rev,
    kernel,
    cpu,
    mem_total_kb,
    compositor,
    active_edition,
    qt_version,
    qs_version,
    window_secs,
    offline_only,
    sampled_live,
    repro_cmd,
    ad_pid, ad_rss, ad_pss, ad_v0, ad_v1, ad_nv0, ad_nv1,
    qs_pid, qs_rss, qs_pss, qs_v0, qs_v1, qs_nv0, qs_nv1,
    base_label, base_pid, base_rss, base_pss, base_v0, base_v1, base_nv0, base_nv1,
) = sys.argv[1:]

window = int(window_secs)
offline = json.loads(pathlib.Path(offline_path).read_text(encoding="utf-8"))
compare = json.loads(pathlib.Path(compare_path).read_text(encoding="utf-8"))

if offline.get("all_budgets_passed") is not True:
    raise SystemExit("Error: offline bench reported all_budgets_passed != true")

def proc_entry(pid_str, rss_kb, pss_kb, v0, v1, nv0, nv1):
    if pid_str == "none":
        return {"running": False, "provenance": "measured_local", "pid": None}
    dv = max(0, int(v1) - int(v0))
    dnv = max(0, int(nv1) - int(nv0))
    return {
        "running": True,
        "provenance": "measured_local",
        "pid": int(pid_str),
        "vm_rss_mib": round(int(rss_kb) / 1024.0, 2),
        "pss_mib": round(int(pss_kb) / 1024.0, 2) if int(pss_kb) > 0 else None,
        "voluntary_ctxt_switches_delta": dv,
        "voluntary_ctxt_switches_per_sec": round(dv / window, 3),
        "nonvoluntary_ctxt_switches_delta": dnv,
        "nonvoluntary_ctxt_switches_per_sec": round(dnv / window, 3),
    }

live_sample = {
    "aetherd": proc_entry(ad_pid, ad_rss, ad_pss, ad_v0, ad_v1, ad_nv0, ad_nv1),
    "quickshell": proc_entry(qs_pid, qs_rss, qs_pss, qs_v0, qs_v1, qs_nv0, qs_nv1),
}
if base_label != "none":
    entry = proc_entry(base_pid, base_rss, base_pss, base_v0, base_v1, base_nv0, base_nv1)
    entry["label"] = base_label
    live_sample["local_baseline"] = entry

report = {
    "schema_version": 2,
    "provenance": "measured_local",
    "timestamp_utc": ts_utc,
    "git_rev": git_rev,
    "host": {
        "kernel": kernel,
        "cpu": cpu,
        "mem_total_mib": round(int(mem_total_kb) / 1024.0, 1),
        "compositor": compositor,
        "active_edition": active_edition,
        "qt_version": qt_version,
        "quickshell_version": qs_version,
    },
    "offline_only": offline_only == "1",
    "sampled_live": sampled_live == "1",
    "sampling_window_secs": window,
    "all_budgets_passed": True,
    "offline_bench": offline,
    "compare_bench": compare,
    "live_idle_sample": live_sample,
    "reproduce_command": repro_cmd,
}

pathlib.Path(report_json_path).write_text(
    json.dumps(report, indent=2) + "\n", encoding="utf-8"
)

def fmt_proc_row(name, data):
    if not data["running"]:
        return f"| `{name}` | `measured_local` | not running | — | — | — |"
    pss_txt = f"{data['pss_mib']} MiB" if data["pss_mib"] is not None else "n/a"
    return (
        f"| `{name}` (PID {data['pid']}) | `measured_local` | {data['vm_rss_mib']} MiB | {pss_txt} | "
        f"{data['voluntary_ctxt_switches_per_sec']}/s | {data['nonvoluntary_ctxt_switches_per_sec']}/s |"
    )

zi = offline.get("zero_idle_audit", {})
mp = offline.get("media_pipeline", {})
lf = offline.get("lockscreen_failover", {})

md_lines = [
    "# Aether Engine — Reproducible Zero-Idle Benchmark Report",
    "",
    f"- **Timestamp (UTC):** `{ts_utc}`",
    f"- **Git Revision:** `{git_rev}`",
    f"- **Kernel:** `{kernel}`",
    f"- **CPU:** `{cpu}`",
    f"- **Total RAM:** `{report['host']['mem_total_mib']} MiB`",
    f"- **Compositor / Edition:** `{compositor}` / `{active_edition}`",
    f"- **Qt6 / Quickshell:** `{qt_version}` / `{qs_version}`",
    f"- **Mode:** `{'offline-only' if offline_only == '1' else 'live+offline'}` (`window={window}s`)",
    "",
    "## Offline Budget Verification (`aetherctl bench --offline --check-budgets`)",
    "",
    "| Metric | Provenance | Measured | Budget | Pass |",
    "| :--- | :--- | ---: | ---: | :---: |",
    f"| All Budgets Passed | `measured_local` | `{offline.get('all_budgets_passed')}` | `true` | `{offline.get('all_budgets_passed')}` |",
    f"| Estimated Idle Wakeups | `measured_local` | `{zi.get('estimated_idle_wakeups_per_sec')}/s` | `0.0/s` | `{zi.get('within_budget')}` |",
    f"| QML `FrameAnimation` Count | `measured_local` | `{zi.get('frame_animation_count')}` | `0` | `{zi.get('frame_animation_count') == 0}` |",
    f"| Unconditional Running Timers | `measured_local` | `{zi.get('unconditional_running_timer_count')}` | `0` | `{zi.get('unconditional_running_timer_count') == 0}` |",
    f"| Cold 4K Decode + OKLCH | `measured_local` | `{round(mp.get('cold_4k_decode_oklch_ms', 0.0), 3)} ms` | `<= {mp.get('cold_budget_ms')} ms` | `{mp.get('cold_within_budget')}` |",
    f"| Hot BLAKE3 Cache Hit | `measured_local` | `{round(mp.get('hot_cache_hit_ms', 0.0), 4)} ms` | `<= {mp.get('hot_budget_ms')} ms` | `{mp.get('hot_within_budget')}` |",
    f"| Lockscreen Failover | `measured_local` | `{round(lf.get('simulated_failover_ms', 0.0), 4)} ms` | `<= {lf.get('budget_ms')} ms` | `{lf.get('within_budget')}` |",
    "",
    f"## Live Rootless `/proc` Idle Sample ({window} s)",
    "",
    "| Process | Provenance | VmRSS | PSS (`smaps_rollup`) | Voluntary Ctx/s | Non-Voluntary Ctx/s |",
    "| :--- | :--- | ---: | ---: | ---: | ---: |",
    fmt_proc_row("aetherd", live_sample["aetherd"]),
    fmt_proc_row("quickshell", live_sample["quickshell"]),
]
if "local_baseline" in live_sample:
    md_lines.append(fmt_proc_row(base_label, live_sample["local_baseline"]))

md_lines.extend([
    "",
    "## Reference Baselines (Order-of-Magnitude Context Only)",
    "",
    f"> {compare.get('provenance_disclaimer', '')}",
    "",
    "| Desktop | Provenance | RSS | Idle Wakeups | IPC p99 |",
    "| :--- | :--- | ---: | ---: | ---: |",
])
for ref in compare.get("reference_baselines", []):
    md_lines.append(
        f"| `{ref.get('desktop')}` | `{ref.get('provenance')}` | `{ref.get('rss_mib')} MiB` | "
        f"`{ref.get('idle_wakeups_per_sec')}/s` | `{ref.get('ipc_p99_ms')} ms` |"
    )

md_lines.extend([
    "",
    "## Reproduction Command",
    "",
    "```bash",
    repro_cmd,
    "```",
    "",
])

pathlib.Path(report_md_path).write_text("\n".join(md_lines), encoding="utf-8")
PY

printf 'Benchmark reports written to:\n  - %s\n  - %s\n' "${REPORT_JSON}" "${REPORT_MD}"
