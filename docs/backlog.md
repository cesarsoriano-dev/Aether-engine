# Backlog Técnico — Aether Engine v3.0

Buzón vivo para mejoras técnicas, hallazgos de telemetría y nuevas ideas surgidas **fuera** del PDF del Plan Maestro Supernova v3.0.
Cuando un ítem entra en ejecución prioritaria, se vincula en la sección **Foco Activo** de [docs/roadmap.md](./roadmap.md).

**Estados:** `[ ] Pendiente` · `[~] Parcial` · `[x] Completado` · `[-] Descartado`

| ID | Prioridad | Estado | Descripción | Impacto |
| :--- | :---: | :---: | :--- | :--- |
| **B-01** | `[P0]` | `[x] Completado` | Refactor `shell/DesktopWidgetsLayer.qml`: introducir `Loader` perezoso por cada widget y montar `theme_pet` únicamente en el monitor primario (eliminando instancias duplicadas y buffers idle cuando un widget está oculto). | Reduce `RssAnon` de `quickshell` y elimina ciclos de decodificación QMovie/SceneGraph en monitores secundarios y widgets inactivos. |
| **B-02** | `[P0]` | `[x] Completado` | Nitidez `sourceSize` escalado con `Screen.devicePixelRatio` + `mipmap: true` en wallpapers estáticos de `shell/components/WallpaperLayer.qml`. | Preserva nitidez nativa en pantallas HiDPI/4K evitando aliasing en downscaling sin inflar VRAM/RAM por decodificación sin techo. |
| **B-03** | `[P0]` | `[~] Parcial (1/50)` | Migración masiva de los 49 temas restantes (piloto `evergreen` ya validado con 4 `.webm`) a `.webm` VP9 `1080p30` (`-an -crf 30 -b:v 0 -row-mt 1 -deadline good -cpu-used 2 -pix_fmt yuv420p`, cuota `<= 50 MiB` por tema; excepción Pixel Art conservando nitidez con `flags=neighbor` / WebP). | Unifica reproducción acelerada/pausable en `VideoWallpaperSurface.qml`, reduce consumo CPU/RAM en fondos animados y garantiza cumplimiento estricto de `supply_chain.rs`. |
| **B-04** | `[P0]` | `[x] Completado` | Higiene runtime y seguridad: histéresis/debounce Tokio (`4 s` hold-off + `3 s` cooldown) en `audio_visualizer.rs` para eliminar bucle `start`/`stop` de `cava`, sincronización tolerante a fallos de los `50/50` alias de cursor `aether-*` en `cursor_runtime.rs`, precomputación automática de `default_wallpaper_thumb` faltantes en `gallery.rs`, respaldo `.aether.bak` de symlinks externos en `app_integrations.rs` (`gtk4`) y actualización `serde_json` (`1.0.154 -> 1.0.157`). *(Nota sesión: `org.freedesktop.Notifications` está ocupado por `/usr/bin/dunst` bajo `hyde-Hyprland-notifications.service`; queda a decisión del usuario detenerlo).* | Elimina flaping de `cava` preservando Zero-Idle, restaura `50/50` alias de cursor y `50/50` miniaturas de portada, enlaza `gtk4` sin pérdida de configuración y deja `cargo deny check` sin vulnerabilidades (`RUSTSEC-2026-0649/0650/0659`). |
| **B-05** | `[P1]` | `[x] Completado` | Materiales y texturas temáticas procedurales Zero-Idle (`BarMaterial` con 12 materiales: `glass_clean`, `frost_crystal`, `prism_spectrum`, `aero_gloss`, `pixel_dither`, `halftone_ink`, `paper_grain`, `scanline_crt`, `cad_grid`, `kintsugi_veins`, `brass_rivets`, `stained_lead`) para `Bar.qml` (3 estilos × 3 bordes `Top`/`Left`/`Right`) y `AetherDock.qml` vía `AetherSurfaceMaterial.qml` + `BarMaterialDefs.js`, con preferencia `bar_material_mode` (`theme`/`clean`), `aetherctl bar material` y degradación automática a `glass_clean` en Eco/Gaming. | Eleva la identidad visual de los 50 temas con 0 KB añadidos a `themes/`, 0 FPS y 0 timers en reposo (`Canvas` pintado 1 vez y cacheado en VRAM), preservando contraste APCA y contratos de barra/dock. |

---

## Reglas de Triaje
1. Asignar ID secuencial (`B-04`, `B-05`, ...), prioridad (`[P0]`/`[P1]`/`[P2]`) e impacto medible (RAM, CPU idle, latencia, seguridad o UX).
2. Ningún ítem `[P0]` puede violar `AGENTS.md` (cero `unwrap()/expect()/panic!`, `unsafe_code = "forbid"`, Zero-Idle, escrituras atómicas, IPC 64 KiB + `SO_PEERCRED`).
3. Al completar un ítem, actualizar su estado a `[x] Completado` y registrar la verificación en Memory MCP.
