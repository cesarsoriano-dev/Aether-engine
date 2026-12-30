#!/usr/bin/env bash
set -euo pipefail

WINDOW_SECS=30
OUT_DIR="bench-results"
AETHERCTL_BIN="./target/release/aetherctl"
SHELL_DIR="./shell"

usage() {
  cat <<'EOF'
Usage: scripts/bench-idle.sh [OPTIONS]

Reproducible, rootless Zero-Idle benchmark harness for Aether Engine.

Options:
  --window <secs>     Idle sampling window in seconds (default: 30)
  --out-dir <dir>     Output directory for JSON and Markdown reports (default: bench-results)
  --bin <path>        Path to aetherctl binary (default: ./target/release/aetherctl)
  --shell-dir <dir>   Path to QML shell directory (default: ./shell)
  -h, --help          Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --window)
      WINDOW_SECS="${2:-}"
      shift 2
      ;;
    --out-dir)
      OUT_DIR="${2:-}"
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

if ! [[ "${WINDOW_SECS}" =~ ^[0-9]+$ ]] || [[ "${WINDOW_SECS}" -lt 1 ]]; then
  printf 'Error: --window must be a positive integer (got: %s)\n' "${WINDOW_SECS}" >&2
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

mkdir -p "${OUT_DIR}"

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

TIMESTAMP_UTC="$(date -u '+%Y-%m-%dT%H:%M:%SZ')"
GIT_REV="$(git rev-parse --short HEAD 2>/dev/null || printf 'unknown')"
KERNEL_INFO="$(uname -sr)"
CPU_MODEL="$(awk -F': ' '/model name/ { print $2; exit }' /proc/cpuinfo 2>/dev/null || printf 'unknown')"
MEM_TOTAL_KB="$(awk '/MemTotal:/ { print $2; exit }' /proc/meminfo 2>/dev/null || printf '0')"
COMPOSITOR="$(detect_compositor)"

OFFLINE_JSON_FILE="${OUT_DIR}/offline-bench.json"
"${AETHERCTL_BIN}" bench --offline --report json --shell-dir "${SHELL_DIR}" --check-budgets > "${OFFLINE_JSON_FILE}"

AETHERD_PID="$(find_user_pid "aetherd")"
QUICKSHELL_PID="$(find_user_pid "quickshell")"

AETHERD_VOL_0="$(read_proc_status_field "${AETHERD_PID}" "voluntary_ctxt_switches")"
AETHERD_NONVOL_0="$(read_proc_status_field "${AETHERD_PID}" "nonvoluntary_ctxt_switches")"
QUICKSHELL_VOL_0="$(read_proc_status_field "${QUICKSHELL_PID}" "voluntary_ctxt_switches")"
QUICKSHELL_NONVOL_0="$(read_proc_status_field "${QUICKSHELL_PID}" "nonvoluntary_ctxt_switches")"

sleep "${WINDOW_SECS}"

AETHERD_RSS_KB="$(read_proc_status_field "${AETHERD_PID}" "VmRSS")"
AETHERD_PSS_KB="$(read_proc_pss_kb "${AETHERD_PID}")"
AETHERD_VOL_1="$(read_proc_status_field "${AETHERD_PID}" "voluntary_ctxt_switches")"
AETHERD_NONVOL_1="$(read_proc_status_field "${AETHERD_PID}" "nonvoluntary_ctxt_switches")"

QUICKSHELL_RSS_KB="$(read_proc_status_field "${QUICKSHELL_PID}" "VmRSS")"
QUICKSHELL_PSS_KB="$(read_proc_pss_kb "${QUICKSHELL_PID}")"
QUICKSHELL_VOL_1="$(read_proc_status_field "${QUICKSHELL_PID}" "voluntary_ctxt_switches")"
QUICKSHELL_NONVOL_1="$(read_proc_status_field "${QUICKSHELL_PID}" "nonvoluntary_ctxt_switches")"

REPORT_JSON="${OUT_DIR}/benchmark-report.json"
REPORT_MD="${OUT_DIR}/benchmark-report.md"

python3 - "${OFFLINE_JSON_FILE}" "${REPORT_JSON}" "${REPORT_MD}" \
  "${TIMESTAMP_UTC}" "${GIT_REV}" "${KERNEL_INFO}" "${CPU_MODEL}" "${MEM_TOTAL_KB}" "${COMPOSITOR}" "${WINDOW_SECS}" \
  "${AETHERD_PID:-none}" "${AETHERD_RSS_KB}" "${AETHERD_PSS_KB}" "${AETHERD_VOL_0}" "${AETHERD_VOL_1}" "${AETHERD_NONVOL_0}" "${AETHERD_NONVOL_1}" \
  "${QUICKSHELL_PID:-none}" "${QUICKSHELL_RSS_KB}" "${QUICKSHELL_PSS_KB}" "${QUICKSHELL_VOL_0}" "${QUICKSHELL_VOL_1}" "${QUICKSHELL_NONVOL_0}" "${QUICKSHELL_NONVOL_1}" <<'PY'
import json
import pathlib
import sys

(
    offline_path,
    report_json_path,
    report_md_path,
    ts_utc,
    git_rev,
    kernel,
    cpu,
    mem_total_kb,
    compositor,
    window_secs,
    ad_pid, ad_rss, ad_pss, ad_v0, ad_v1, ad_nv0, ad_nv1,
    qs_pid, qs_rss, qs_pss, qs_v0, qs_v1, qs_nv0, qs_nv1,
) = sys.argv[1:]

window = int(window_secs)
offline = json.loads(pathlib.Path(offline_path).read_text(encoding="utf-8"))

def proc_entry(pid_str, rss_kb, pss_kb, v0, v1, nv0, nv1):
    if pid_str == "none":
        return {"running": False, "pid": None}
    dv = max(0, int(v1) - int(v0))
    dnv = max(0, int(nv1) - int(nv0))
    return {
        "running": True,
        "pid": int(pid_str),
        "vm_rss_mib": round(int(rss_kb) / 1024.0, 2),
        "pss_mib": round(int(pss_kb) / 1024.0, 2) if int(pss_kb) > 0 else None,
        "voluntary_ctxt_switches_delta": dv,
        "voluntary_ctxt_switches_per_sec": round(dv / window, 3),
        "nonvoluntary_ctxt_switches_delta": dnv,
        "nonvoluntary_ctxt_switches_per_sec": round(dnv / window, 3),
    }

report = {
    "timestamp_utc": ts_utc,
    "git_rev": git_rev,
    "host": {
        "kernel": kernel,
        "cpu": cpu,
        "mem_total_mib": round(int(mem_total_kb) / 1024.0, 1),
        "compositor": compositor,
    },
    "sampling_window_secs": window,
    "offline_bench": offline,
    "live_idle_sample": {
        "aetherd": proc_entry(ad_pid, ad_rss, ad_pss, ad_v0, ad_v1, ad_nv0, ad_nv1),
        "quickshell": proc_entry(qs_pid, qs_rss, qs_pss, qs_v0, qs_v1, qs_nv0, qs_nv1),
    },
}

pathlib.Path(report_json_path).write_text(
    json.dumps(report, indent=2) + "\n", encoding="utf-8"
)

def fmt_proc_row(name, data):
    if not data["running"]:
        return f"| `{name}` | not running | — | — | — |"
    pss_txt = f"{data['pss_mib']} MiB" if data["pss_mib"] is not None else "n/a"
    return (
        f"| `{name}` (PID {data['pid']}) | {data['vm_rss_mib']} MiB | {pss_txt} | "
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
    f"- **Compositor:** `{compositor}`",
    f"- **Sampling Window:** `{window} s`",
    "",
    "## Offline Budget Verification (`aetherctl bench --offline --check-budgets`)",
    "",
    "| Metric | Measured | Budget | Pass |",
    "| :--- | ---: | ---: | :---: |",
    f"| All Budgets Passed | `{offline.get('all_budgets_passed')}` | `true` | `{offline.get('all_budgets_passed')}` |",
    f"| Estimated Idle Wakeups | `{zi.get('estimated_idle_wakeups_per_sec')}/s` | `0.0/s` | `{zi.get('within_budget')}` |",
    f"| QML `FrameAnimation` Count | `{zi.get('frame_animation_count')}` | `0` | `{zi.get('frame_animation_count') == 0}` |",
    f"| Unconditional Running Timers | `{zi.get('unconditional_running_timer_count')}` | `0` | `{zi.get('unconditional_running_timer_count') == 0}` |",
    f"| Cold 4K Decode + OKLCH | `{round(mp.get('cold_4k_decode_oklch_ms', 0.0), 3)} ms` | `<= {mp.get('cold_budget_ms')} ms` | `{mp.get('cold_within_budget')}` |",
    f"| Hot BLAKE3 Cache Hit | `{round(mp.get('hot_cache_hit_ms', 0.0), 4)} ms` | `<= {mp.get('hot_budget_ms')} ms` | `{mp.get('hot_within_budget')}` |",
    f"| Lockscreen Failover | `{round(lf.get('simulated_failover_ms', 0.0), 4)} ms` | `<= {lf.get('budget_ms')} ms` | `{lf.get('within_budget')}` |",
    "",
    f"## Live Rootless `/proc` Idle Sample ({window} s)",
    "",
    "| Process | VmRSS | PSS (`smaps_rollup`) | Voluntary Ctx/s | Non-Voluntary Ctx/s |",
    "| :--- | ---: | ---: | ---: | ---: |",
    fmt_proc_row("aetherd", report["live_idle_sample"]["aetherd"]),
    fmt_proc_row("quickshell", report["live_idle_sample"]["quickshell"]),
    "",
]

pathlib.Path(report_md_path).write_text("\n".join(md_lines), encoding="utf-8")
PY

printf 'Benchmark reports written to:\n  - %s\n  - %s\n' "${REPORT_JSON}" "${REPORT_MD}"
