# Theme Creator Kit (Figma / Krita / Aseprite)

**English** · [Español](./README.es.md)

Practical guide and official vector templates for creating, exporting, auditing, and packaging declarative **v2** themes for **Aether Engine**, respecting **Zero-Idle** discipline, perceptual **APCA** contrast (`|Lc| >= 75` base text, `|Lc| >= 60` syntax), and repository supply-chain quotas.

---

## 1. Files included in this kit

| File | Purpose | Primary tool |
| :--- | :--- | :--- |
| [`wallpaper-4k-safezone.svg`](./wallpaper-4k-safezone.svg) | `3840×2160` (`16:9`) vector guide with safe zones for bar (`Top`/`Left`/`Right`), bottom Dock, widgets, and APCA negative space. | Figma, Krita, Inkscape |
| [`wallpaper-1080p-safezone.svg`](./wallpaper-1080p-safezone.svg) | Proportional `1920×1080` (`16:9`) guide at `1×` scale for static FHD wallpapers and VP9 `1080p30` animated loops. | Figma, Krita, Aseprite |
| [`sprite-pet-fetch-grid.svg`](./sprite-pet-fetch-grid.svg) | `1:1` artboards for terminal fetch sprite (`400×400`) and desktop pet (`≤ 384×512`) with alpha margin and patrol baseline. | Aseprite, Krita, Figma |
| [`cursor-template.svg`](./cursor-template.svg) | `32×32` reference canvas (Hyprcursor `.hlc`) + `24×24` fallback (XCursor), hotspot grids, and table of the 12 canonical roles. | Figma, Inkscape, Krita |
| [`folder-icon-template.svg.tpl`](./folder-icon-template.svg.tpl) | Starter `64×64` template with Jinja placeholders `{{ primary }}` and `{{ surface_container }}` ready for `aether-icon-forge`. | Inkscape, Figma, text editor |
| [`kit-specs.json`](./kit-specs.json) | Machine-readable specification with resolutions, quotas, schema v2 enums, Pixel Art rules, and canonical cursor table. | Automation, plugins, CI |
| [`manifest.template.json`](./manifest.template.json) | Ready-to-edit `manifest.json` v2 template validated by `aetherctl validate`. | Starting point for every theme |

---

## 2. Official theme structure (`7+3+1+1+1+1`)

Every v2 theme package lives under `themes/<theme-id>/` (`kebab-case`, e.g. `evergreen` or `pixel-valley`) and follows this standard layout:

```text
themes/<theme-id>/
├── manifest.json                 # Declarative Schema v2 contract (required)
├── preview.webp                  # 1600×900 WebP q82 cover for AetherStore & PRs (required)
├── wallpapers/                   # 7 static wallpapers 2560×1440 WebP q88 (-strip)
│   ├── 01_hero.webp
│   └── ...
├── animated/                     # 3 animated loops 1920×1080 @ 30fps WebM VP9 (no audio)
│   ├── 01_animated_01.webm
│   └── ...
├── cursor/                       # 1 dual cursor pack (Hyprcursor .hlc + optional XCursor)
│   ├── manifest.hl
│   └── hyprcursors/
│       ├── left_ptr.hlc
│       ├── hand2.hlc
│       ├── question_arrow.hlc
│       ├── xterm.hlc
│       ├── crosshair.hlc
│       ├── watch.hlc
│       ├── fleur.hlc
│       ├── not-allowed.hlc
│       ├── sb_h_double_arrow.hlc
│       ├── sb_v_double_arrow.hlc
│       ├── bd_double_arrow.hlc
│       └── fd_double_arrow.hlc
├── fetch/                        # 1 transparent terminal sprite 400×400 WebP
│   └── <theme-id>_fetch.webp
├── pets/                         # 1 transparent animated desktop pet ≤ 384×512 WebP
│   └── <theme-id>_pet.webp
├── icons/                        # 1 folder template 64×64 for aether-icon-forge (64 SVGs)
│   └── folder.svg.tpl
└── shaders/                      # Optional: GLSL 440 shaders (.frag -> qsb --qt6)
```

### Supply-chain and security quotas

- **Standard quota:** `≤ 50 MiB` (`52,428,800` uncompressed bytes) and `≤ 50` auditable files.
- **Verified exception (`prog-prism`):** `≤ 64 MiB` (`67,108,864` bytes) and `≤ 64` files solely for the official `prog-prism` collection (`crates/aether-core/src/supply_chain.rs`). All new themes must stay within `≤ 50 MiB` / `≤ 50` files.
- **Zero symlinks:** the auditor rejects any symbolic link inside the package.
- **Excluded from audit count:** `*.aether.tar.zst`, `*.sha256`, `*.sig`, `cursor/src/*`, and `cursor/xcursor-src/*`.

---

## 3. Safe zones and APCA contrast

- **Supported bar positions:** `Top` (`40 px` + margin → `86 px` @1× / `172 px` @2× HiDPI safe clearance), `Left`, and `Right` (`50 px` + margin → `88 px` @1× / `176 px` @2×). **The bar never anchors to the bottom edge (`Bottom`).**
- **Floating bottom Dock:** reserve `96 px` @1× (`192 px` @2×) along the bottom edge (`Bottom`).
- **Desktop widgets:** keep top corners clean (clock, calendar, telemetry/Dev HUD) and the bottom-right margin clear for pet patrol.
- **APCA contrast:** `aether-core::color` verifies `|Lc| ≥ 75` for base text and `|Lc| ≥ 60` for syntax tokens (`≥ 90` in high contrast mode). Avoid heavy high-frequency noise directly behind the top bar or widget cards.

---

## 4. Export workflows by tool

### A. Figma (4K/1080p Wallpapers, SVG Cursors, and Folder Icon)

1. **Import the guide:** drag [`wallpaper-4k-safezone.svg`](./wallpaper-4k-safezone.svg) or [`wallpaper-1080p-safezone.svg`](./wallpaper-1080p-safezone.svg) onto your canvas and lock `bar-safe-zones`, `dock-bottom-zone`, and `widget-slots` as top reference layers.
2. **Export master wallpapers:** hide guide layers and export **PNG 1×** (`3840×2160` or `2560×1440`, sRGB). Convert to the final packaged format (`2560×1440` WebP q88) using `magick` or `assemble-theme.sh`.
3. **Export vector cursors:** open [`cursor-template.svg`](./cursor-template.svg), design all 12 roles on exact **`32×32`** frames keeping a `2 px` stroke margin and calibrated hotspots (`(4, 3)` for `left_ptr`/`question_arrow`, `(12, 4)` for `hand2`, `(16, 16)` for centered roles), and export each role as a flat `<role>.svg` (no `<script>` or `on*` attributes).
4. **Export folder template:** use a `64×64` frame based on [`folder-icon-template.svg.tpl`](./folder-icon-template.svg.tpl) and replace static colors with `{{ primary }}` and `{{ surface_container }}` (also supported: `{{ surface }}`, `{{ on_primary }}`, `{{ on_surface }}`, `{{ secondary }}`, `{{ tertiary }}`, and `{{ outline }}`).

### B. Krita (Digital Painting, 4K Wallpapers, Cover, and Painted Sprites)

1. **New document:** `3840×2160` (or `1920×1080`), **RGB/Alpha 8-bit**, profile **sRGB-elle-V2-srgbtrc.icc**.
2. **Guide layer:** import [`wallpaper-4k-safezone.svg`](./wallpaper-4k-safezone.svg) as a vector layer (`Layer → Import/Export → Import Layer`) at 45% opacity and lock it.
3. **Cover and wallpaper export:** hide the guide and export lossless PNG (or WebP q88) to feed into `scripts/assemble-theme.sh`.
4. **Sprites (`fetch` and `pets`):** import [`sprite-pet-fetch-grid.svg`](./sprite-pet-fetch-grid.svg), keep a 100% transparent background, respect the `24 px` alpha margin, and export at `400×400` (`fetch`) or `≤ 384×512` (`pets`, facing right for automatic mirroring in `Patrol` mode).

### C. Aseprite (Crisp Pixel Art Without Bilinear Blur)

1. **Integer native canvases:** design at exact integer-divisor resolutions (`2×`, `3×`, `4×`, `6×`, `8×`):
   - Pixel Art wallpaper: `480×270` (`×4` → `1920×1080`) or `640×360` (`×4` → `2560×1440`, `×3` → `1920×1080`).
   - Terminal Fetch (`400×400`): `50×50` (`×8`) or `100×100` (`×4`).
   - Desktop Pet (`≤ 384×512`): `48×64` (`×8`), `64×64` (`×6`), or `96×128` (`×4`).
2. **Aseprite export:** use *Export* with **integer `Nearest Neighbor` resize** to PNG (static) or GIF/animated WebP without heavy lossy compression.
3. **`manifest.json` flag:** set `"rendering_style": "pixel_art"` (and optionally `"bar_material": "pixel_dither"`) so `WallpaperLayer.qml` disables bilinear smoothing (`smooth: false`, `mipmap: false`).

---

## 5. `magick` and `ffmpeg` commands (Standard vs. Pixel Art)

### Standard assets (illustration, 3D, photography)

```bash
# Static 2560x1440 WebP q88 wallpaper stripped of EXIF metadata
magick input_4k.png -resize 2560x1440^ -gravity center -extent 2560x1440 -strip -quality 88 wallpapers/01_hero.webp

# Cover preview.webp 1600x900 WebP q82
magick input_4k.png -resize 1600x900^ -gravity center -extent 1600x900 -strip -quality 82 preview.webp

# Animated loop 1920x1080 @ 30fps WebM VP9 without audio (raise CRF 30 -> 34 -> 38 if over quota)
ffmpeg -y -i master_loop.mp4 \
  -vf "scale=1920:1080:force_original_aspect_ratio=increase,crop=1920:1080,fps=30" \
  -c:v libvpx-vp9 -crf 30 -b:v 0 -row-mt 1 -deadline good -cpu-used 2 -pix_fmt yuv420p -an \
  animated/01_animated_01.webm

# Terminal sprite (400x400) and pet (<= 384x512)
magick fetch_src.gif -coalesce -resize 400x400 -background none -gravity center -extent 400x400 -quality 82 -loop 0 fetch/my-theme_fetch.webp
magick pet_src.gif -coalesce -resize "384x512>" -quality 78 -loop 0 pets/my-theme_pet.webp
```

### Pixel Art assets (nearest-neighbor required)

```bash
# Static Pixel Art wallpaper (-filter Point preserves sharp edges)
magick pixel_640x360.png -filter Point -resize 2560x1440^ -gravity center -extent 2560x1440 -strip -quality 90 wallpapers/01_hero.webp

# Animated Pixel Art VP9 (:flags=neighbor + CRF 24 for crisp pixels)
ffmpeg -y -i pixel_loop.mp4 \
  -vf "scale=1920:1080:force_original_aspect_ratio=increase:flags=neighbor,crop=1920:1080,fps=30" \
  -c:v libvpx-vp9 -crf 24 -b:v 0 -row-mt 1 -deadline good -cpu-used 2 -pix_fmt yuv420p -an \
  animated/01_animated_01.webm

# Pixel Art sprites (integer scaling without interpolation)
magick pixel_fetch_100x100.gif -coalesce -filter Point -resize 400x400 -background none -gravity center -extent 400x400 -quality 90 -loop 0 fetch/my-theme_fetch.webp
magick pixel_pet_96x128.gif -coalesce -filter Point -resize "384x512>" -quality 88 -loop 0 pets/my-theme_pet.webp
```

---

## 6. Dual cursor compilation and icon forge

### Hyprcursor (`.hlc`) and XCursor fallback

Temporary input structure under `themes/<id>/cursor/src/`:

```text
cursor/src/
├── manifest.hl
└── hyprcursors/
    ├── left_ptr/
    │   ├── meta.hl
    │   └── left_ptr.svg
    └── ... (all 12 canonical roles defined in kit-specs.json)
```

Example `cursor/src/manifest.hl`:

```ini
name = my-theme-id
description = Custom vector cursor for Aether Engine my-theme-id theme
version = 1.0
cursors_directory = hyprcursors
```

Example `cursor/src/hyprcursors/left_ptr/meta.hl`:

```ini
resize_algorithm = none
hotspot_x = 0.125
hotspot_y = 0.0938
define_size = 0, left_ptr.svg
```

Compile `.hlc` files with `hyprcursor-util` (or let `aetherctl theme build` compile both `.hlc` and the `24×24` XCursor fallback automatically):

```bash
hyprcursor-util --create themes/my-theme-id/cursor/src --output /tmp/cursor-out
cp /tmp/cursor-out/theme_my-theme-id/manifest.hl themes/my-theme-id/cursor/manifest.hl
mkdir -p themes/my-theme-id/cursor/hyprcursors
cp /tmp/cursor-out/theme_my-theme-id/hyprcursors/*.hlc themes/my-theme-id/cursor/hyprcursors/
```

### Icon forge (`aether-icon-forge`)

From `themes/<id>/icons/folder.svg.tpl` (`≤ 64 KiB`, no `<script>` or `on*` attributes), Aether Engine generates **64 scalable SVG icons** (`places`, `mimetypes`, `devices`, `actions`, `apps`, `status`) and its `index.theme`:

```bash
aetherctl icons forge my-theme-id --dry-run
```

---

## 7. Full assembly, audit, and packaging workflow

```bash
# 1. Scaffold or copy manifest.template.json
aetherctl theme new my-theme-id --output themes
cp docs/creator-kit/manifest.template.json themes/my-theme-id/manifest.json
cp docs/creator-kit/folder-icon-template.svg.tpl themes/my-theme-id/icons/folder.svg.tpl

# 2. (Optional) Bulk ingest from source directory via scripts/assemble-theme.sh
./scripts/assemble-theme.sh --id my-theme-id --name "My Theme Name" --src /path/to/source --mode dark
# Add --pixel-art for Pixel Art themes

# 3. Validate strict Schema v2
aetherctl validate themes/my-theme-id/manifest.json

# 4. Audit quotas (<= 50 MiB, <= 50 files), 0 symlinks, APCA contrast, and shaders
aetherctl theme audit themes/my-theme-id

# 5. Check duplicates and compression estimate (dry-run)
aetherctl theme dedup themes/my-theme-id --dry-run

# 6. Preview generation of 64 SVG icons
aetherctl icons forge my-theme-id --dry-run

# 7. Build distributable bundle (.aether.tar.zst + .sha256 and optional Ed25519 signature)
aetherctl theme build themes/my-theme-id --output /tmp/my-theme-id.aether.tar.zst
# With cryptographic signing:
# aetherctl theme build themes/my-theme-id --output /tmp/my-theme-id.aether.tar.zst --sign-key ~/.config/aether/keys/release.key
# aetherctl theme verify /tmp/my-theme-id.aether.tar.zst --pubkey-file ~/.config/aether/keys/release.pub

# 8. Test live in your session and inspect the terminal fetch sprite
aetherctl theme apply my-theme-id
aetherctl fetch
```

To verify the integrity of this kit's own templates offline:

```bash
./scripts/verify-creator-kit.sh
```

---

## 8. Pull Request checklist

- [ ] `aetherctl validate themes/<id>/manifest.json` succeeds (Schema v2, no unknown fields).
- [ ] `aetherctl theme audit themes/<id>` passes 100%: `≤ 50 MiB`, `≤ 50` files, `0` symlinks, APCA contrast (`|Lc| ≥ 75` base / `≥ 60` syntax), and valid shaders.
- [ ] `preview.webp` exists at `1600×900` and faithfully represents the theme palette and mood.
- [ ] All wallpapers respect safe zones (`Top`/`Left`/`Right` for the bar, `Bottom` clear for the Dock).
- [ ] For Pixel Art themes: `"rendering_style": "pixel_art"` enabled, zero bilinear blur (`-filter Point` / `:flags=neighbor`).
- [ ] All 12 canonical cursor roles under `cursor/hyprcursors/*.hlc` have calibrated hotspots and `cursor/manifest.hl` has no UTF-8 BOM.
- [ ] `icons/folder.svg.tpl` passes `aetherctl icons forge <id> --dry-run` with no scripts or unresolved tokens.
- [ ] All included assets are original or properly licensed and attributed in the PR description.

---

## 9. Related documentation

- Full JSON Schema v2: [`themes/manifest.schema.json`](../../themes/manifest.schema.json)
- Official v2 assembly script: [`scripts/assemble-theme.sh`](../../scripts/assemble-theme.sh)
- Offline validator for this kit: [`scripts/verify-creator-kit.sh`](../../scripts/verify-creator-kit.sh)
- Curated packs, quotas, and Ed25519 signing: [`docs/book/src/themes-and-packs.md`](../book/src/themes-and-packs.md)
- GPU surface effects engine (`bar_material` & `bar_surface`): [`docs/bar-effects.md`](../bar-effects.md) & [`docs/book/src/surface-effects.md`](../book/src/surface-effects.md)
- CLI quick reference (`aetherctl`): [`docs/book/src/cli-reference.md`](../book/src/cli-reference.md)
