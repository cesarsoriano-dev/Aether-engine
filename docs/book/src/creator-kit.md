# Kits de Diseño para Creadores (Figma / Krita / Aseprite)

> Guía completa, plantillas vectoriales y especificación legible por máquina en el repositorio: [`docs/creator-kit/README.md`](../../creator-kit/README.md).

Aether Engine incluye un **Creator Design Kit** 100 % vectorial, ligero y verificable offline para diseñar temas declarativos **v2** compatibles con **Figma**, **Krita**, **Inkscape** y **Aseprite**.

## Plantillas incluidas

- **Fondos con zonas seguras:** [`wallpaper-4k-safezone.svg`](../../creator-kit/wallpaper-4k-safezone.svg) (`3840×2160`) y [`wallpaper-1080p-safezone.svg`](../../creator-kit/wallpaper-1080p-safezone.svg) (`1920×1080`), demarcando despeje para barra (`Top` / `Left` / `Right`, nunca `Bottom`), Dock flotante inferior, slots de widgets y espacio negativo APCA (`|Lc| ≥ 75` texto base, `≥ 60` sintaxis).
- **Sprites (`fetch` y `pets`):** [`sprite-pet-fetch-grid.svg`](../../creator-kit/sprite-pet-fetch-grid.svg) (`400×400` para terminal y `≤ 384×512` para mascota con línea base de patrulla).
- **Cursores duales:** [`cursor-template.svg`](../../creator-kit/cursor-template.svg) (lienzo `32×32` Hyprcursor `.hlc`, fallback `24×24` XCursor y los 12 roles canónicos).
- **Iconos y contrato:** [`folder-icon-template.svg.tpl`](../../creator-kit/folder-icon-template.svg.tpl), [`manifest.template.json`](../../creator-kit/manifest.template.json) y [`kit-specs.json`](../../creator-kit/kit-specs.json).

## Verificación offline del kit y de nuevos temas

```bash
# Validar integridad XML/JSON/Schema/enlaces del Creator Kit
./scripts/verify-creator-kit.sh

# Validar y auditar un tema nuevo antes de abrir PR
aetherctl validate themes/<id>/manifest.json
aetherctl theme audit themes/<id>
aetherctl theme build themes/<id>
```
