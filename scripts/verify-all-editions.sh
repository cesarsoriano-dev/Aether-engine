#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/.." && pwd)"
cd "${REPO_ROOT}"

FAILURES=0

run_check() {
  local label="$1"
  shift
  printf '[check] %s ... ' "${label}"
  if "$@"; then
    printf 'PASS\n'
  else
    printf 'FAIL\n'
    FAILURES=$((FAILURES + 1))
  fi
}

check_no_dwm() {
  if grep -rnI -i -E '\baether-dwm\b|\bedition.*dwm\b|\bdwm\b' \
    editions/*/edition.json \
    crates/aether-core/src/editions.rs \
    install.sh; then
    return 1
  fi
  local prod_code
  prod_code="$(sed '/^#\[cfg(test)\]/,$d' crates/aether-protocol/src/edition.rs)"
  if printf '%s\n' "${prod_code}" | grep -ni -w 'dwm'; then
    return 1
  fi
}

check_shell_scripts() {
  local script
  local has_shellcheck=0
  if command -v shellcheck >/dev/null 2>&1; then
    has_shellcheck=1
  fi
  local files=("install.sh")
  if [[ -f "packaging/arch/update-aur-checksums.sh" ]]; then
    files+=("packaging/arch/update-aur-checksums.sh")
  fi
  for script in scripts/*.sh scripts/installer/*.sh; do
    [[ -f "${script}" ]] || continue
    files+=("${script}")
  done
  for script in "${files[@]}"; do
    bash -n "${script}"
    if [[ "${has_shellcheck}" -eq 1 ]]; then
      shellcheck "${script}"
    fi
  done
  if [[ "${has_shellcheck}" -eq 0 ]]; then
    printf '(shellcheck not installed; bash -n OK for %d scripts) ' "${#files[@]}"
  fi
}

check_qmllint() {
  local qmllint_bin="/usr/lib/qt6/bin/qmllint"
  if [[ ! -x "${qmllint_bin}" ]]; then
    if command -v qmllint >/dev/null 2>&1; then
      qmllint_bin="$(command -v qmllint)"
    else
      printf '(qmllint unavailable; skipped) '
      return 0
    fi
  fi
  local qml_files=()
  while IFS= read -r -d '' f; do
    qml_files+=("${f}")
  done < <(find shell -name '*.qml' -print0 | sort -z)
  local output
  output="$("${qmllint_bin}" -I shell "${qml_files[@]}" 2>&1 || true)"
  if printf '%s\n' "${output}" | grep -qE '^Error:'; then
    printf '\n%s\n' "${output}" >&2
    return 1
  fi
}

check_i18n_parity() {
  python3 - <<'PY'
import json, pathlib

lang_dir = pathlib.Path("shell/bridge/i18n/lang")
files = sorted(lang_dir.glob("*.json"))
if len(files) != 15:
    raise SystemExit(f"expected 15 locale files, found {len(files)}")

ref_keys = None
for f in files:
    data = json.loads(f.read_text(encoding="utf-8"))
    keys = set(data["strings"].keys())
    if ref_keys is None:
        ref_keys = keys
    elif keys != ref_keys:
        missing = sorted(ref_keys - keys)
        extra = sorted(keys - ref_keys)
        raise SystemExit(f"i18n drift in {f.name}: missing={missing} extra={extra}")
PY
}

check_bench_budgets() {
  local bin="./target/release/aetherctl"
  if [[ ! -x "${bin}" ]]; then
    printf '(release binary missing; skipped) '
    return 1
  fi
  local report
  report="$("${bin}" bench --offline --report json --shell-dir shell --check-budgets)"
  python3 -c 'import json,sys; d=json.loads(sys.argv[1]); assert d.get("all_budgets_passed") is True and d["zero_idle_audit"]["estimated_idle_wakeups_per_sec"] == 0.0 and d["zero_idle_audit"]["frame_animation_count"] == 0 and d["zero_idle_audit"]["unconditional_running_timer_count"] == 0' "${report}"
}

run_check "11 editions schema & slugs" ./scripts/validate-editions.sh
run_check "zero dwm leftovers" check_no_dwm
run_check "shell scripts syntax (bash -n / shellcheck)" check_shell_scripts
run_check "i18n 15/15 key parity" check_i18n_parity
run_check "qmllint syntax across shell/" check_qmllint
if [[ -x "./scripts/verify-pages-gallery.sh" ]]; then
  run_check "pages gallery audit" ./scripts/verify-pages-gallery.sh
fi
if [[ -x "./scripts/verify-creator-kit.sh" ]]; then
  run_check "creator kit audit" ./scripts/verify-creator-kit.sh
fi
run_check "offline zero-idle bench budgets" check_bench_budgets

if [[ "${FAILURES}" -gt 0 ]]; then
  printf '\nVERIFICATION FAILED: %d check(s) failed\n' "${FAILURES}" >&2
  exit 1
fi
printf '\nALL_EDITION_CHECKS_PASSED\n'
