# Kit de Diseño para Creadores de Temas (Figma / Krita / Aseprite)

Guía práctica y plantillas vectoriales oficiales para crear, exportar, auditar y empaquetar temas declarativos **v2** para **Aether Engine** respetando la disciplina **Zero-Idle**, el contraste perceptual **APCA** (`|Lc| >= 75` texto base, `|Lc| >= 60` sintaxis) y las cuotas de supply-chain del repositorio.

---

## 1. Archivos incluidos en este kit

| Archivo | Propósito | Uso principal |
| :--- | :--- | :--- |
| [`wallpaper-4k-safezone.svg`](./wallpaper-4k-safezone.svg) | Guía vectorial `3840×2160` (`16:9`) con zonas seguras de barra (`Top`/`Left`/`Right`), Dock inferior, widgets y espacio negativo APCA. | Figma, Krita, Inkscape |
| [`wallpaper-1080p-safezone.svg`](./wallpaper-1080p-safezone.svg) | Guía proporcional `1920×1080` (`16:9`) a escala `1×` para fondos estáticos FHD y loops animados VP9 `1080p30`. | Figma, Krita, Aseprite |
| [`sprite-pet-fetch-grid.svg`](./sprite-pet-fetch-grid.svg) | Mesas de trabajo `1:1` para sprite de terminal (`400×400`) y mascota de escritorio (`≤ 384×512`) con margen alfa y línea base de patrulla. | Aseprite, Krita, Figma |
| [`cursor-template.svg`](./cursor-template.svg) | Lienzo de referencia `32×32` (Hyprcursor `.hlc`) + fallback `24×24` (XCursor), retículas de hotspot y tabla de los 12 roles canónicos. | Figma, Inkscape, Krita |
| [`folder-icon-template.svg.tpl`](./folder-icon-template.svg.tpl) | Plantilla inicial `64×64` con placeholders Jinja `{{ primary }}` y `{{ surface_container }}` lista para `aether-icon-forge`. | Inkscape, Figma, editor de texto |
| [`kit-specs.json`](./kit-specs.json) | Especificación legible por máquina con resoluciones, cuotas, enums del schema v2, reglas Pixel Art y tabla exacta de cursores. | Automatización, plugins, CI |
| [`manifest.template.json`](./manifest.template.json) | Plantilla `manifest.json` v2 lista para editar y validable con `aetherctl validate`. | Punto de partida de todo tema |

---

## 2. Estructura oficial de un tema (`7+3+1+1+1+1`)

Todo paquete de tema v2 vive en `themes/<theme-id>/` (donde `<theme-id>` es `kebab-case`, p. ej. `evergreen` o `pixel-valley`) y sigue la anatomía estándar:

```text
themes/<theme-id>/
├── manifest.json                 # Contrato declarativo Schema v2 (obligatorio)
├── preview.webp                  # Portada 1600×900 WebP q82 para AetherStore y PRs (obligatorio)
├── wallpapers/                   # 7 fondos estáticos 2560×1440 WebP q88 (-strip)
│   ├── 01_hero.webp
│   └── ...
├── animated/                     # 3 fondos animados 1920×1080 @ 30fps WebM VP9 (sin audio)
│   ├── 01_animated_01.webm
│   └── ...
├── cursor/                       # 1 paquete de cursor dual (Hyprcursor .hlc + XCursor opcional)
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
├── fetch/                        # 1 sprite de terminal 400×400 WebP transparente
│   └── <theme-id>_fetch.webp
├── pets/                         # 1 mascota animada ≤ 384×512 WebP transparente
│   └── <theme-id>_pet.webp
├── icons/                        # 1 plantilla de carpeta 64×64 para aether-icon-forge (64 SVGs)
│   └── folder.svg.tpl
└── shaders/                      # Opcional: shaders GLSL 440 (.frag -> qsb --qt6)
```

### Cuotas de supply-chain y seguridad

- **Cuota estándar:** `≤ 50 MiB` (`52,428,800` bytes descomprimidos) y `≤ 50` archivos auditables.
- **Excepción verificada (`prog-prism`):** `≤ 64 MiB` (`67,108,864` bytes) y `≤ 64` archivos únicamente para la colección oficial `prog-prism` (`crates/aether-core/src/supply_chain.rs`). Todo tema nuevo debe respetar `≤ 50 MiB` / `≤ 50` archivos.
- **Cero symlinks:** el auditor rechaza cualquier enlace simbólico dentro del paquete.
- **Archivos excluidos del conteo de auditoría:** `*.aether.tar.zst`, `*.sha256`, `*.sig`, `cursor/src/*` y `cursor/xcursor-src/*`.

---

## 3. Zonas seguras y contraste APCA

- **Posiciones de barra soportadas:** `Top` (`40 px` + margen → despeje seguro `86 px` @1× / `172 px` @2× HiDPI), `Left` y `Right` (`50 px` + margen → `88 px` @1× / `176 px` @2×). **La barra nunca se ancla en el borde inferior (`Bottom`).**
- **Dock flotante inferior:** reserva `96 px` @1× (`192 px` @2×) en el borde inferior (`Bottom`).
- **Widgets de escritorio:** deja aire limpio en esquinas superiores (reloj, calendario, telemetría/Dev HUD) y margen inferior derecho para la patrulla de la mascota.
- **Contraste APCA:** el motor `aether-core::color` verifica `|Lc| ≥ 75` para texto base y `|Lc| ≥ 60` para tokens de sintaxis (`≥ 90` en alto contraste). Evita texturas de alto ruido justo detrás de la barra superior o las tarjetas de widgets.

---

## 4. Flujos de exportación por herramienta

### A. Figma (Fondos 4K/1080p, Cursores SVG e Icono de Carpeta)

1. **Importa la guía:** arrastra [`wallpaper-4k-safezone.svg`](./wallpaper-4k-safezone.svg) o [`wallpaper-1080p-safezone.svg`](./wallpaper-1080p-safezone.svg) a tu lienzo y bloquea las capas `bar-safe-zones`, `dock-bottom-zone` y `widget-slots` como referencia superior.
2. **Exporta los fondos maestros:** oculta las capas guía y exporta en **PNG 1×** (`3840×2160` o `2560×1440`, espacio sRGB). Luego convierte al formato empaquetado final (`2560×1440` WebP q88) con `magick` o `assemble-theme.sh`.
3. **Exporta cursores vectoriales:** abre [`cursor-template.svg`](./cursor-template.svg), diseña los 12 roles sobre frames exactos de **`32×32`** respetando `2 px` de margen de trazo y los hotspots (`(4, 3)` para `left_ptr`/`question_arrow`, `(12, 4)` para `hand2`, `(16, 16)` para roles centrados) y exporta cada rol como `<rol>.svg` plano (sin `<script>` ni atributos `on*`).
4. **Exporta la plantilla de carpeta:** usa un frame `64×64` basado en [`folder-icon-template.svg.tpl`](./folder-icon-template.svg.tpl) y sustituye los colores estáticos por `{{ primary }}` y `{{ surface_container }}` (también puedes usar `{{ surface }}`, `{{ on_primary }}`, `{{ on_surface }}`, `{{ secondary }}`, `{{ tertiary }}` y `{{ outline }}`).

### B. Krita (Ilustración digital, fondos 4K, portada y sprites pintados)

1. **Nuevo documento:** `3840×2160` (o `1920×1080`), **RGB/Alpha 8-bit**, perfil **sRGB-elle-V2-srgbtrc.icc**.
2. **Capa guía:** importa [`wallpaper-4k-safezone.svg`](./wallpaper-4k-safezone.svg) como capa vectorial (`Capa → Importar/Exportar → Importar capa`) al 45 % de opacidad y bloquéala.
3. **Exportación de portada y fondos:** oculta la guía y exporta PNG sin pérdida (o WebP calidad 88) para pasarlos por `scripts/assemble-theme.sh`.
4. **Sprites (`fetch` y `pets`):** importa [`sprite-pet-fetch-grid.svg`](./sprite-pet-fetch-grid.svg), mantén fondo 100 % transparente, respeta el margen alfa de `24 px` y exporta a `400×400` (`fetch`) o `≤ 384×512` (`pets`, con el personaje mirando hacia la derecha para el espejo automático del modo `Patrol`).

### C. Aseprite (Pixel Art nítido sin desenfoque bilineal)

1. **Lienzos nativos enteros:** diseña en resoluciones divisoras exactas para escalar por enteros (`2×`, `3×`, `4×`, `6×`, `8×`):
   - Fondo Pixel Art: `480×270` (`×4` → `1920×1080`) o `640×360` (`×4` → `2560×1440`, `×3` → `1920×1080`).
   - Terminal Fetch (`400×400`): `50×50` (`×8`) o `100×100` (`×4`).
   - Desktop Pet (`≤ 384×512`): `48×64` (`×8`), `64×64` (`×6`) o `96×128` (`×4`).
2. **Exportación en Aseprite:** usa *Export* con **Resize entero (`Nearest Neighbor`)** a PNG (estáticos) o GIF/WebP animado sin compresión con pérdida excesiva.
3. **Bandera en `manifest.json`:** declara `"rendering_style": "pixel_art"` (y opcionalmente `"bar_material": "pixel_dither"`) para que `WallpaperLayer.qml` desactive el suavizado bilineal (`smooth: false`, `mipmap: false`).

---

## 5. Comandos `magick` y `ffmpeg` (Estándar vs. Pixel Art)

### Activos estándar (ilustración, 3D, fotografía)

```bash
# Fondo estático 2560x1440 WebP q88 sin metadatos EXIF
magick input_4k.png -resize 2560x1440^ -gravity center -extent 2560x1440 -strip -quality 88 wallpapers/01_hero.webp

# Portada preview.webp 1600x900 WebP q82
magick input_4k.png -resize 1600x900^ -gravity center -extent 1600x900 -strip -quality 82 preview.webp

# Fondo animado 1920x1080 @ 30fps WebM VP9 sin audio (si excede cuota, sube CRF: 30 -> 34 -> 38)
ffmpeg -y -i master_loop.mp4 \
  -vf "scale=1920:1080:force_original_aspect_ratio=increase,crop=1920:1080,fps=30" \
  -c:v libvpx-vp9 -crf 30 -b:v 0 -row-mt 1 -deadline good -cpu-used 2 -pix_fmt yuv420p -an \
  animated/01_animated_01.webm

# Sprite de terminal (400x400) y mascota (<= 384x512)
magick fetch_src.gif -coalesce -resize 400x400 -background none -gravity center -extent 400x400 -quality 82 -loop 0 fetch/mi-tema_fetch.webp
magick pet_src.gif -coalesce -resize "384x512>" -quality 78 -loop 0 pets/mi-tema_pet.webp
```

### Activos Pixel Art (vecino más cercano obligatorio)

```bash
# Fondo estático Pixel Art (-filter Point evita borrosidad)
magick pixel_640x360.png -filter Point -resize 2560x1440^ -gravity center -extent 2560x1440 -strip -quality 90 wallpapers/01_hero.webp

# Fondo animado Pixel Art VP9 (:flags=neighbor + CRF 24 para bordes limpios)
ffmpeg -y -i pixel_loop.mp4 \
  -vf "scale=1920:1080:force_original_aspect_ratio=increase:flags=neighbor,crop=1920:1080,fps=30" \
  -c:v libvpx-vp9 -crf 24 -b:v 0 -row-mt 1 -deadline good -cpu-used 2 -pix_fmt yuv420p -an \
  animated/01_animated_01.webm

# Sprites Pixel Art (escalado entero sin interpolación)
magick pixel_fetch_100x100.gif -coalesce -filter Point -resize 400x400 -background none -gravity center -extent 400x400 -quality 90 -loop 0 fetch/mi-tema_fetch.webp
magick pixel_pet_96x128.gif -coalesce -filter Point -resize "384x512>" -quality 88 -loop 0 pets/mi-tema_pet.webp
```

---

## 6. Compilación dual de cursores e iconos temáticos

### Cursores Hyprcursor (`.hlc`) y XCursor fallback

Estructura de entrada temporal en `themes/<id>/cursor/src/`:

```text
cursor/src/
├── manifest.hl
└── hyprcursors/
    ├── left_ptr/
    │   ├── meta.hl
    │   └── left_ptr.svg
    └── ... (los 12 roles canónicos definidos en kit-specs.json)
```

Ejemplo de `cursor/src/manifest.hl`:

```ini
name = my-theme-id
description = Custom vector cursor for Aether Engine my-theme-id theme
version = 1.0
cursors_directory = hyprcursors
```

Ejemplo de `cursor/src/hyprcursors/left_ptr/meta.hl`:

```ini
resize_algorithm = none
hotspot_x = 0.125
hotspot_y = 0.0938
define_size = 0, left_ptr.svg
```

Compila los `.hlc` con `hyprcursor-util` (o deja que `aetherctl theme build` compile tanto `.hlc` como el fallback XCursor `24×24` automáticamente):

```bash
hyprcursor-util --create themes/my-theme-id/cursor/src --output /tmp/cursor-out
cp /tmp/cursor-out/theme_my-theme-id/manifest.hl themes/my-theme-id/cursor/manifest.hl
mkdir -p themes/my-theme-id/cursor/hyprcursors
cp /tmp/cursor-out/theme_my-theme-id/hyprcursors/*.hlc themes/my-theme-id/cursor/hyprcursors/
```

### Forja de iconos (`aether-icon-forge`)

A partir de `themes/<id>/icons/folder.svg.tpl` (máximo `64 KiB`, sin `<script>` ni atributos `on*`), Aether Engine genera **64 iconos SVG escalables** (`places`, `mimetypes`, `devices`, `actions`, `apps`, `status`) y su `index.theme`:

```bash
aetherctl icons forge my-theme-id --dry-run
```

---

## 7. Flujo completo de ensamblado, auditoría y empaquetado

```bash
# 1. Crear esqueleto o copiar manifest.template.json
aetherctl theme new my-theme-id --output themes
cp docs/creator-kit/manifest.template.json themes/my-theme-id/manifest.json
cp docs/creator-kit/folder-icon-template.svg.tpl themes/my-theme-id/icons/folder.svg.tpl

# 2. (Opcional) Ingesta masiva desde carpeta de origen con scripts/assemble-theme.sh
./scripts/assemble-theme.sh --id my-theme-id --name "My Theme Name" --src /ruta/origen --mode dark
# Para Pixel Art agrega: --pixel-art

# 3. Validar Schema v2 estricto
aetherctl validate themes/my-theme-id/manifest.json

# 4. Auditar cuotas (<= 50 MiB, <= 50 archivos), 0 symlinks, contraste APCA y shaders
aetherctl theme audit themes/my-theme-id

# 5. Revisar duplicados y estimación de compresión (sin modificar archivos)
aetherctl theme dedup themes/my-theme-id --dry-run

# 6. Previsualizar forja de 64 iconos SVG
aetherctl icons forge my-theme-id --dry-run

# 7. Compilar paquete distribuible (.aether.tar.zst + .sha256 y firma Ed25519 opcional)
aetherctl theme build themes/my-theme-id --output /tmp/my-theme-id.aether.tar.zst
# Con firma criptográfica:
# aetherctl theme build themes/my-theme-id --output /tmp/my-theme-id.aether.tar.zst --sign-key ~/.config/aether/keys/release.key
# aetherctl theme verify /tmp/my-theme-id.aether.tar.zst --pubkey-file ~/.config/aether/keys/release.pub

# 8. Probar en vivo en tu sesión local y verificar el sprite de terminal
aetherctl theme apply my-theme-id
aetherctl fetch
```

Para validar la integridad de las plantillas de este propio kit de forma offline:

```bash
./scripts/verify-creator-kit.sh
```

---

## 8. Checklist antes de abrir tu Pull Request

- [ ] `aetherctl validate themes/<id>/manifest.json` termina con éxito (Schema v2 sin campos desconocidos).
- [ ] `aetherctl theme audit themes/<id>` pasa al 100 %: `≤ 50 MiB`, `≤ 50` archivos, `0` symlinks, contraste APCA (`|Lc| ≥ 75` base / `≥ 60` sintaxis) y shaders válidos.
- [ ] `preview.webp` existe en `1600×900` y representa fielmente la paleta y atmósfera del tema.
- [ ] Todos los fondos respetan las zonas seguras (`Top`/`Left`/`Right` para la barra y `Bottom` libre para el Dock).
- [ ] Si el tema es Pixel Art: `"rendering_style": "pixel_art"` activo, cero desenfoque bilineal (`-filter Point` / `:flags=neighbor`).
- [ ] Los 12 roles canónicos de cursor en `cursor/hyprcursors/*.hlc` tienen hotspots calibrados y `cursor/manifest.hl` sin BOM UTF-8.
- [ ] `icons/folder.svg.tpl` pasa `aetherctl icons forge <id> --dry-run` sin scripts ni tokens sin resolver.
- [ ] Todos los activos incluidos cuentan con autoría propia o licencia libre compatible debidamente atribuida en la descripción del PR.

---

## 9. Documentación relacionada

- Esquema JSON v2 completo: [`themes/manifest.schema.json`](../../themes/manifest.schema.json)
- Script oficial de ensamblado v2: [`scripts/assemble-theme.sh`](../../scripts/assemble-theme.sh)
- Validador offline de este kit: [`scripts/verify-creator-kit.sh`](../../scripts/verify-creator-kit.sh)
- Packs curados, cuotas y firma Ed25519: [`docs/book/src/themes-and-packs.md`](../book/src/themes-and-packs.md)
- Motor de efectos de superficie GPU (`bar_material` y `bar_surface`): [`docs/bar-effects.md`](../bar-effects.md) y [`docs/book/src/surface-effects.md`](../book/src/surface-effects.md)
- Referencia rápida de CLI (`aetherctl`): [`docs/book/src/cli-reference.md`](../book/src/cli-reference.md)
- Roadmap maestro de Aether Engine: [`docs/roadmap.md`](../roadmap.md)
