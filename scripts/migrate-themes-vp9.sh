#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd -- "${SCRIPT_DIR}/.." && pwd)"

MODE="dry-run"
THEMES_DIR="${REPO_ROOT}/themes"
SOURCES_DIR="${HOME}/Descargas/TEMAS ZIP"
PIXEL_MODE="vp9-neighbor"
AETHERCTL_BIN=""
declare -a SELECTED_THEMES=()

usage() {
    cat <<'EOF'
Usage: scripts/migrate-themes-vp9.sh [OPTIONS]

Idempotent batch migration of Aether Engine animated wallpapers to VP9 1080p30 (.webm)
using original 1080p master videos when available (with fallback to existing animated WebP),
atomic .tmp.webm writes, ffprobe verification, automatic CRF quota fallback (30 -> 34 -> 38),
and per-theme aetherctl validate + theme audit.

Modes:
  --dry-run                       Show exact source mappings and encoding plan without modifying files (default)
  --apply                         Transcode, verify with ffprobe, replace atomically, and audit each theme

Options:
  --themes <id1,id2,...>          Comma-separated theme IDs to process (repeatable; defaults to all themes)
  --themes-dir <dir>              Themes root directory (default: <repo>/themes)
  --sources-dir <dir>             Master archive/folder directory (default: ~/Descargas/TEMAS ZIP)
  --pixel-mode <vp9-neighbor|keep-webp>
                                  Handling for Pixel Art themes (default: vp9-neighbor)
  --aetherctl <path>              Explicit path to aetherctl binary
  -h, --help                      Show this help message
EOF
}

die() {
    printf '[migrate-vp9] ERROR: %s\n' "$*" >&2
    exit 1
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --dry-run)
            MODE="dry-run"
            shift
            ;;
        --apply)
            MODE="apply"
            shift
            ;;
        --themes)
            [[ $# -ge 2 ]] || die "--themes requires a comma-separated list"
            SELECTED_THEMES+=("$2")
            shift 2
            ;;
        --themes-dir)
            [[ $# -ge 2 ]] || die "--themes-dir requires a directory"
            THEMES_DIR="$2"
            shift 2
            ;;
        --sources-dir)
            [[ $# -ge 2 ]] || die "--sources-dir requires a directory"
            SOURCES_DIR="$2"
            shift 2
            ;;
        --pixel-mode)
            [[ $# -ge 2 ]] || die "--pixel-mode requires 'vp9-neighbor' or 'keep-webp'"
            case "$2" in
                vp9-neighbor|keep-webp) PIXEL_MODE="$2" ;;
                *) die "Invalid --pixel-mode '$2'" ;;
            esac
            shift 2
            ;;
        --aetherctl)
            [[ $# -ge 2 ]] || die "--aetherctl requires a path"
            AETHERCTL_BIN="$2"
            shift 2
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

command -v ffmpeg >/dev/null 2>&1 || die "ffmpeg is required"
command -v ffprobe >/dev/null 2>&1 || die "ffprobe is required"
command -v python3 >/dev/null 2>&1 || die "python3 is required"

if [[ -z "${AETHERCTL_BIN}" ]]; then
    if [[ -x "${REPO_ROOT}/target/release/aetherctl" ]]; then
        AETHERCTL_BIN="${REPO_ROOT}/target/release/aetherctl"
    elif [[ -x "${REPO_ROOT}/target/debug/aetherctl" ]]; then
        AETHERCTL_BIN="${REPO_ROOT}/target/debug/aetherctl"
    elif command -v aetherctl >/dev/null 2>&1; then
        AETHERCTL_BIN="$(command -v aetherctl)"
    else
        die "aetherctl binary not found"
    fi
fi

THEMES_CSV=""
if [[ ${#SELECTED_THEMES[@]} -gt 0 ]]; then
    THEMES_CSV="$(IFS=,; printf '%s' "${SELECTED_THEMES[*]}")"
fi

python3 - "${MODE}" "${THEMES_DIR}" "${SOURCES_DIR}" "${PIXEL_MODE}" "${AETHERCTL_BIN}" "${THEMES_CSV}" <<'PY'
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import zipfile
from pathlib import Path

mode = sys.argv[1]
themes_dir = Path(sys.argv[2])
sources_dir = Path(sys.argv[3])
pixel_mode = sys.argv[4]
aetherctl_bin = sys.argv[5]
themes_csv = sys.argv[6]

PIXEL_ART_IDS = {
    "cyber-bit",
    "gameboy-sage",
    "pixel-arcade",
    "pixel-dungeon",
    "pixel-lofi",
    "pixel-valley",
}
VIDEO_EXTS = {".mp4", ".webm", ".mov", ".mkv", ".gif"}
SKIP_NAME_TOKENS = ("pet", "terminal", "fetch", "cursor", "icon")


def norm_alnum(text: str) -> str:
    return "".join(ch for ch in text.lower() if ch.isalnum())


def strip_num_prefix(stem: str) -> str:
    return re.sub(r"^\d+_", "", stem)


def quota_for_theme(theme_id: str) -> tuple[int, int]:
    if theme_id == "prog-prism":
        return 64 * 1024 * 1024, 64
    return 50 * 1024 * 1024, 50


def theme_total_bytes(theme_dir: Path) -> tuple[int, int]:
    files = [
        p
        for p in theme_dir.rglob("*")
        if p.is_file()
        and not p.name.endswith((".aether.tar.zst", ".sha256", ".sig", ".blake3", ".tmp.webm"))
        and "cursor/src/" not in p.as_posix()
        and "cursor/xcursor-src/" not in p.as_posix()
    ]
    return sum(p.stat().st_size for p in files), len(files)


def ffprobe_is_valid_vp9(path: Path) -> bool:
    if not path.is_file() or path.stat().st_size < 1024:
        return False
    proc = subprocess.run(
        [
            "ffprobe",
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=codec_name,width,height",
            "-of",
            "json",
            str(path),
        ],
        capture_output=True,
        text=True,
        check=False,
    )
    if proc.returncode != 0:
        return False
    try:
        data = json.loads(proc.stdout)
        streams = data.get("streams") or []
        if not streams:
            return False
        s0 = streams[0]
        return (
            s0.get("codec_name") == "vp9"
            and int(s0.get("width", 0)) > 0
            and int(s0.get("height", 0)) > 0
        )
    except Exception:
        return False


def find_source_container(theme_id: str) -> Path | None:
    if not sources_dir.is_dir():
        return None
    target = norm_alnum(theme_id)
    candidates = sorted(sources_dir.iterdir())
    for item in candidates:
        if target in norm_alnum(item.name):
            return item
    return None


def list_master_videos(container: Path | None) -> list[tuple[str, str]]:
    if container is None:
        return []
    found: list[tuple[str, str]] = []
    if container.is_dir():
        for p in sorted(container.rglob("*")):
            if not p.is_file() or p.suffix.lower() not in VIDEO_EXTS:
                continue
            rel = p.relative_to(container).as_posix()
            low = rel.lower()
            if any(tok in low for tok in SKIP_NAME_TOKENS) and "wallpaper" not in low:
                continue
            found.append(("file", str(p)))
    elif container.suffix.lower() == ".zip":
        with zipfile.ZipFile(container) as zf:
            for name in sorted(zf.namelist()):
                if name.endswith("/"):
                    continue
                if Path(name).suffix.lower() not in VIDEO_EXTS:
                    continue
                low = name.lower()
                if any(tok in low for tok in SKIP_NAME_TOKENS) and "wallpaper" not in low:
                    continue
                found.append(("zip", name))
    return found


def match_master(cur_stem: str, masters: list[tuple[str, str]], used: set[str]) -> tuple[str, str] | None:
    bare = strip_num_prefix(cur_stem)
    nbare = norm_alnum(bare)

    best_score = -1
    best_item = None
    for kind, ref in masters:
        if ref in used:
            continue
        mstem = Path(ref).stem
        nm = norm_alnum(mstem)
        nm_nop = norm_alnum(re.sub(r"p(\(\d+\))?$", "", mstem, flags=re.IGNORECASE))
        score = -1
        if nm == nbare or nm_nop == nbare:
            score = 100
        elif nm.startswith(nbare) or nbare.startswith(nm) or nm_nop.startswith(nbare) or nbare.startswith(nm_nop):
            score = 80 - abs(len(nm) - len(nbare))
        elif nbare in nm or nm in nbare:
            score = 60 - abs(len(nm) - len(nbare))
        if score > best_score:
            best_score = score
            best_item = (kind, ref)

    if best_item is not None and best_score >= 40:
        used.add(best_item[1])
        return best_item
    return None


def encode_vp9(src_path: Path, dst_path: Path, is_pixel: bool, crf: int) -> None:
    tmp_path = dst_path.with_suffix(".tmp.webm")
    if tmp_path.exists():
        tmp_path.unlink()

    if is_pixel:
        vf = "scale=1920:1080:force_original_aspect_ratio=increase:flags=neighbor,crop=1920:1080,fps=30"
    else:
        vf = "scale=1920:1080:force_original_aspect_ratio=increase,crop=1920:1080,fps=30"

    cmd = [
        "ffmpeg",
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-i",
        str(src_path),
        "-an",
        "-vf",
        vf,
        "-c:v",
        "libvpx-vp9",
        "-crf",
        str(crf),
        "-b:v",
        "0",
        "-row-mt",
        "1",
        "-deadline",
        "good",
        "-cpu-used",
        "2",
        "-pix_fmt",
        "yuv420p",
        str(tmp_path),
    ]
    subprocess.run(cmd, check=True)
    if not ffprobe_is_valid_vp9(tmp_path):
        tmp_path.unlink(missing_ok=True)
        raise RuntimeError(f"ffprobe verification failed for {tmp_path}")
    os.replace(tmp_path, dst_path)


if themes_csv.strip():
    selected = [t.strip() for t in themes_csv.split(",") if t.strip()]
else:
    selected = sorted(p.parent.name for p in themes_dir.glob("*/manifest.json"))

summary_rows = []
for tid in selected:
    tdir = themes_dir / tid
    manifest_path = tdir / "manifest.json"
    if not manifest_path.is_file():
        raise SystemExit(f"[migrate-vp9] ERROR: manifest not found for '{tid}'")
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    is_pixel = tid in PIXEL_ART_IDS or manifest.get("rendering_style") == "pixel_art"
    anim_dir = tdir / "animated"
    if not anim_dir.is_dir():
        print(f"[migrate-vp9] SKIP {tid}: no animated/ directory")
        continue

    before_bytes, before_files = theme_total_bytes(tdir)
    max_bytes, max_files = quota_for_theme(tid)

    anim_entries = sorted(p for p in anim_dir.iterdir() if p.is_file() and not p.name.endswith(".tmp.webm"))
    pending_webps = [p for p in anim_entries if p.suffix.lower() in (".webp", ".gif", ".mp4")]

    if not pending_webps:
        print(f"[migrate-vp9] OK   {tid}: already migrated ({before_bytes/1024/1024:.2f} MiB, {before_files} files)")
        continue

    if is_pixel and pixel_mode == "keep-webp":
        print(f"[migrate-vp9] KEEP {tid}: pixel-art preserved as WebP (--pixel-mode keep-webp)")
        continue

    container = find_source_container(tid)
    masters = list_master_videos(container)
    used_masters: set[str] = set()
    plan = []
    for cur in pending_webps:
        dst = anim_dir / f"{cur.stem}.webm"
        matched = match_master(cur.stem, masters, used_masters)
        plan.append((cur, dst, matched))

    if mode == "dry-run":
        print(f"[migrate-vp9] [dry-run] {tid} (pixel={is_pixel}, before={before_bytes/1024/1024:.2f} MiB, limit={max_bytes//1024//1024} MiB):")
        for cur, dst, matched in plan:
            src_desc = f"{matched[0]}:{Path(matched[1]).name}" if matched else f"fallback:{cur.name}"
            status = "skip(valid vp9 exists)" if ffprobe_is_valid_vp9(dst) else f"encode -> {dst.name}"
            print(f"    {cur.name} <= {src_desc} | {status}")
        continue

    t0 = time.monotonic()
    base_crf = 24 if is_pixel else 30
    crf_ladder = [base_crf, base_crf + 4, base_crf + 8]
    applied_crf = base_crf

    with tempfile.TemporaryDirectory(prefix=f"aether-vp9-{tid}-") as tmpdir:
        tmp_root = Path(tmpdir)
        resolved_inputs: list[tuple[Path, Path, Path]] = []
        for idx, (cur, dst, matched) in enumerate(plan):
            if matched is None:
                resolved_inputs.append((cur, dst, cur))
            elif matched[0] == "file":
                resolved_inputs.append((cur, dst, Path(matched[1])))
            else:
                assert container is not None
                out_ext = Path(matched[1]).suffix
                extracted = tmp_root / f"src_{idx}{out_ext}"
                with zipfile.ZipFile(container) as zf, zf.open(matched[1]) as src_f, extracted.open("wb") as out_f:
                    shutil.copyfileobj(src_f, out_f)
                resolved_inputs.append((cur, dst, extracted))

        for pass_idx, crf in enumerate(crf_ladder):
            applied_crf = crf
            for cur, dst, src_path in resolved_inputs:
                if pass_idx == 0 and ffprobe_is_valid_vp9(dst):
                    if cur.exists() and cur != dst:
                        cur.unlink()
                    continue
                encode_vp9(src_path, dst, is_pixel, crf)
                if cur.exists() and cur != dst:
                    cur.unlink()

            after_bytes, after_files = theme_total_bytes(tdir)
            if after_bytes <= max_bytes and after_files <= max_files:
                break
            print(
                f"[migrate-vp9] WARN {tid}: {after_bytes/1024/1024:.2f} MiB exceeds limit {max_bytes/1024/1024:.0f} MiB at crf={crf}; escalating CRF..."
            )

    elapsed = time.monotonic() - t0
    after_bytes, after_files = theme_total_bytes(tdir)

    subprocess.run([aetherctl_bin, "validate", str(manifest_path)], check=True, stdout=subprocess.DEVNULL)
    audit_proc = subprocess.run([aetherctl_bin, "theme", "audit", str(tdir)], check=True, capture_output=True, text=True)
    audit = json.loads(audit_proc.stdout)

    delta_mb = (before_bytes - after_bytes) / (1024 * 1024)
    print(
        f"[migrate-vp9] DONE {tid}: {before_bytes/1024/1024:.2f} -> {after_bytes/1024/1024:.2f} MiB "
        f"(saved {delta_mb:+.2f} MiB, crf={applied_crf}, files={after_files}, apca={audit['passes_apca']}, time={elapsed:.1f}s)"
    )
    summary_rows.append(
        {
            "id": tid,
            "before_mb": round(before_bytes / (1024 * 1024), 2),
            "after_mb": round(after_bytes / (1024 * 1024), 2),
            "saved_mb": round(delta_mb, 2),
            "crf": applied_crf,
            "files": after_files,
            "apca": audit["passes_apca"],
            "elapsed_s": round(elapsed, 1),
        }
    )

if summary_rows:
    print("SUMMARY_JSON=" + json.dumps(summary_rows))
PY
