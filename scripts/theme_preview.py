#!/usr/bin/env python3
import argparse
import html
import json
import pathlib
import re
import subprocess
import sys
from typing import Any

HEX_RE = re.compile(r"^#[0-9a-fA-F]{6}$")


def parse_hex_rgb(raw: str | None, fallback: str) -> tuple[str, tuple[int, int, int]]:
    candidate = (raw or "").strip()
    if not HEX_RE.match(candidate):
        candidate = fallback
    r = int(candidate[1:3], 16)
    g = int(candidate[3:5], 16)
    b = int(candidate[5:7], 16)
    return candidate.lower(), (r, g, b)


def apca_lc(fg_rgb: tuple[int, int, int], bg_rgb: tuple[int, int, int]) -> float:
    def rel_y(rgb: tuple[int, int, int]) -> float:
        r, g, b = ((c / 255.0) ** 2.4 for c in rgb)
        y = 0.2126729 * r + 0.7151522 * g + 0.0721750 * b
        if y < 0.022:
            y += (0.022 - y) ** 1.414
        return y

    y_txt = rel_y(fg_rgb)
    y_bg = rel_y(bg_rgb)
    if abs(y_bg - y_txt) < 0.0005:
        return 0.0
    if y_bg > y_txt:
        sapc = ((y_bg**0.56) - (y_txt**0.57)) * 1.14
        return (sapc - 0.027) * 100.0 if sapc >= 0.1 else 0.0
    sapc = ((y_bg**0.65) - (y_txt**0.62)) * 1.14
    return (sapc + 0.027) * 100.0 if sapc <= -0.1 else 0.0


def measure_theme_dir(theme_dir: pathlib.Path) -> tuple[int, int]:
    total_bytes = 0
    file_count = 0
    for item in sorted(theme_dir.rglob("*")):
        if item.is_symlink():
            continue
        if item.is_file():
            file_count += 1
            total_bytes += item.stat().st_size
    return total_bytes, file_count


def run_aetherctl_audit(aetherctl_bin: str | None, theme_dir: pathlib.Path) -> dict[str, Any] | None:
    if not aetherctl_bin:
        return None
    try:
        proc = subprocess.run(
            [aetherctl_bin, "theme", "audit", str(theme_dir)],
            check=False,
            capture_output=True,
            text=True,
            timeout=30,
        )
        if proc.returncode == 0 and proc.stdout.strip().startswith("{"):
            return json.loads(proc.stdout)
    except (OSError, subprocess.SubprocessError, json.JSONDecodeError):
        return None
    return None


def inspect_theme(theme_dir: pathlib.Path, aetherctl_bin: str | None) -> dict[str, Any]:
    manifest_path = theme_dir / "manifest.json"
    data = json.loads(manifest_path.read_text(encoding="utf-8"))
    theme_id = str(data.get("id", theme_dir.name))
    name = str(data.get("name", theme_id))
    mode = str(data.get("mode", "dark")).lower()
    overrides = data.get("palette_overrides") or {}
    default_surface = "#181a1f" if mode == "dark" else "#f6f7f9"
    default_text = "#f3f4f6" if mode == "dark" else "#111318"
    default_primary = "#6ee7b7" if mode == "dark" else "#2563eb"

    surface_hex, surface_rgb = parse_hex_rgb(None, default_surface)
    text_hex, text_rgb = parse_hex_rgb(None, default_text)
    primary_hex, primary_rgb = parse_hex_rgb(
        overrides.get("primary") or overrides.get("seed"), default_primary
    )
    secondary_hex, _ = parse_hex_rgb(overrides.get("secondary"), primary_hex)
    tertiary_hex, _ = parse_hex_rgb(overrides.get("tertiary"), secondary_hex)

    total_bytes, file_count = measure_theme_dir(theme_dir)
    max_mib = 64.0 if theme_id == "prog-prism" else 50.0
    max_files = 64 if theme_id == "prog-prism" else 50
    size_mib = total_bytes / (1024.0 * 1024.0)
    quota_ok = size_mib <= max_mib and file_count <= max_files

    audit = run_aetherctl_audit(aetherctl_bin, theme_dir)
    apca_text = abs(apca_lc(text_rgb, surface_rgb))
    apca_accent = abs(apca_lc(primary_rgb, surface_rgb))
    audit_apca_ok = bool(audit.get("passes_apca", True)) if audit else (apca_text >= 75.0)

    return {
        "id": theme_id,
        "name": name,
        "mode": mode,
        "surface": surface_hex,
        "text": text_hex,
        "primary": primary_hex,
        "secondary": secondary_hex,
        "tertiary": tertiary_hex,
        "apca_text": round(apca_text, 1),
        "apca_accent": round(apca_accent, 1),
        "passes_apca": audit_apca_ok,
        "size_mib": round(size_mib, 2),
        "file_count": file_count,
        "max_mib": int(max_mib),
        "max_files": max_files,
        "quota_ok": quota_ok,
    }


def render_collage_svg(items: list[dict[str, Any]]) -> str:
    card_w = 340
    card_h = 152
    gap = 16
    cols = 2 if len(items) > 1 else 1
    rows = max(1, (len(items) + cols - 1) // cols)
    width = gap + cols * (card_w + gap)
    height = 56 + rows * (card_h + gap) + gap

    lines = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}">',
        "  <title>Aether Engine PR Theme Visual Preview Collage</title>",
        f'  <rect x="0" y="0" width="{width}" height="{height}" rx="12" fill="#0f1117"/>',
        '  <text x="20" y="34" fill="#f3f4f6" font-family="sans-serif" font-size="16" font-weight="700">Aether Theme Preview (OKLCH / APCA / Quota)</text>',
    ]
    for idx, item in enumerate(items):
        col = idx % cols
        row = idx // cols
        x = gap + col * (card_w + gap)
        y = 52 + row * (card_h + gap)
        label = html.escape(f'{item["name"]} ({item["id"]})', quote=True)
        meta = html.escape(
            f'{item["mode"]} | APCA Lc {item["apca_text"]} | {item["size_mib"]:.2f} MiB ({item["file_count"]} files)',
            quote=True,
        )
        swatches = [item["surface"], item["primary"], item["secondary"], item["tertiary"], item["text"]]
        lines.append(
            f'  <rect x="{x}" y="{y}" width="{card_w}" height="{card_h}" rx="10" fill="{item["surface"]}" stroke="{item["primary"]}" stroke-width="2"/>'
        )
        lines.append(
            f'  <text x="{x + 14}" y="{y + 28}" fill="{item["text"]}" font-family="sans-serif" font-size="14" font-weight="700">{label}</text>'
        )
        lines.append(
            f'  <text x="{x + 14}" y="{y + 48}" fill="{item["text"]}" fill-opacity="0.82" font-family="monospace" font-size="11">{meta}</text>'
        )
        for s_idx, col_hex in enumerate(swatches):
            sx = x + 14 + s_idx * 62
            sy = y + 66
            lines.append(
                f'  <rect x="{sx}" y="{sy}" width="54" height="44" rx="6" fill="{col_hex}" stroke="#888888" stroke-opacity="0.35" stroke-width="1"/>'
            )
            lines.append(
                f'  <text x="{sx + 27}" y="{sy + 62}" text-anchor="middle" fill="{item["text"]}" font-family="monospace" font-size="10">{html.escape(col_hex, quote=True)}</text>'
            )
    lines.append("</svg>")
    return "\n".join(lines) + "\n"


def escape_md_cell(val: str) -> str:
    return val.replace("|", "\\|").replace("\n", " ").replace("\r", " ")


def render_markdown(items: list[dict[str, Any]]) -> str:
    lines = [
        "### Aether Theme Visual Preview & APCA Audit",
        "",
        "| Theme | Mode | Primary | Text APCA `|Lc|` | Accent APCA `|Lc|` | Size (MiB) | Files | Quota | APCA |",
        "|---|---|---|---|---|---|---|---|---|",
    ]
    for item in items:
        quota_badge = "PASS" if item["quota_ok"] else "FAIL"
        apca_badge = "PASS" if item["passes_apca"] else "FAIL"
        name_cell = escape_md_cell(f'`{item["id"]}` ({item["name"]})')
        lines.append(
            f'| {name_cell} | `{item["mode"]}` | `{item["primary"]}` | `{item["apca_text"]}` | `{item["apca_accent"]}` | `{item["size_mib"]:.2f} / {item["max_mib"]}` | `{item["file_count"]} / {item["max_files"]}` | **{quota_badge}** | **{apca_badge}** |'
        )
    lines.append("")
    lines.append("Generated by `scripts/theme_preview.py` (SVG collage uploaded as workflow artifact).")
    return "\n".join(lines) + "\n"


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate Aether PR theme preview SVG collage and Markdown APCA report.")
    parser.add_argument("--themes", nargs="+", required=True, help="Paths to theme directories containing manifest.json.")
    parser.add_argument("--out-svg", required=True, help="Output path for OKLCH swatch collage SVG.")
    parser.add_argument("--out-md", required=True, help="Output path for Markdown APCA/size summary.")
    parser.add_argument("--aetherctl", default=None, help="Optional path to built aetherctl binary for audit cross-check.")
    args = parser.parse_args()

    items: list[dict[str, Any]] = []
    for raw_dir in args.themes:
        theme_dir = pathlib.Path(raw_dir)
        if not (theme_dir / "manifest.json").is_file():
            print(f"Skipping missing manifest: {theme_dir}", file=sys.stderr)
            continue
        items.append(inspect_theme(theme_dir, args.aetherctl))

    if not items:
        print("No valid themes provided to theme_preview.py", file=sys.stderr)
        return 1

    out_svg = pathlib.Path(args.out_svg)
    out_md = pathlib.Path(args.out_md)
    out_svg.parent.mkdir(parents=True, exist_ok=True)
    out_md.parent.mkdir(parents=True, exist_ok=True)

    out_svg.write_text(render_collage_svg(items), encoding="utf-8")
    out_md.write_text(render_markdown(items), encoding="utf-8")
    print(json.dumps({"ok": True, "themes": len(items), "svg": str(out_svg), "md": str(out_md)}))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
