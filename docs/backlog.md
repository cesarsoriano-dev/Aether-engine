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
| **B-05** | `[P1]` | `[x] Completado` | Motor Universal de Efectos de Superficie GPU Zero-Idle (`BarSurfaceSpec` + 3 shaders paramétricos GLSL 440 compilados con `qsb --qt6` bajo `shell/shaders/surface/`: `surface_elemental`, `surface_optical`, `surface_craft` cubriendo 27 efectos en 4 familias + soporte seguro de shaders personalizados en `$XDG_CONFIG_HOME/aether/bar-effects/*.frag.qsb`), integrado en `Bar.qml` (3 estilos × 3 bordes `Top`/`Left`/`Right`), `AetherDock.qml`, `HubBarSurfaceSection.qml` (miniaturas shader reales `0 FPS`, sliders `intensity`/`scrim`/`glow`, color `theme`/`native`/`hex`, `static`/`ambient`) y CLI `aetherctl bar --effect ...` / `aetherctl bar effects`. | Permite tanto cristal minimalista puro (`glass_clean`, `Loader { active: false }`, 0 VRAM extra) como 27 efectos GPU personalizables o shaders de usuario sobre cualquier tema con `0 FPS` en modo `static` por defecto, contraste APCA protegido (`scrim 50–95 %`) y auto-pausa/degradación en Eco/Gaming/Fullscreen. |

---

## Reglas de Triaje
1. Asignar ID secuencial (`B-04`, `B-05`, ...), prioridad (`[P0]`/`[P1]`/`[P2]`) e impacto medible (RAM, CPU idle, latencia, seguridad o UX).
2. Ningún ítem `[P0]` puede violar `AGENTS.md` (cero `unwrap()/expect()/panic!`, `unsafe_code = "forbid"`, Zero-Idle, escrituras atómicas, IPC 64 KiB + `SO_PEERCRED`).
3. Al completar un ítem, actualizar su estado a `[x] Completado` y registrar la verificación en Memory MCP.
