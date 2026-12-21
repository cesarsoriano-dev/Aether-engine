# Backlog Técnico — Aether Engine v3.0

Buzón vivo para mejoras técnicas, hallazgos de telemetría y nuevas ideas surgidas **fuera** del PDF del Plan Maestro Supernova v3.0.
Cuando un ítem entra en ejecución prioritaria, se vincula en la sección **Foco Activo** de [docs/roadmap.md](./roadmap.md).

**Estados:** `[ ] Pendiente` · `[~] Parcial` · `[x] Completado` · `[-] Descartado`

| ID | Prioridad | Estado | Descripción | Impacto |
| :--- | :---: | :---: | :--- | :--- |
| **B-01** | `[P0]` | `[x] Completado` | Refactor `shell/DesktopWidgetsLayer.qml`: introducir `Loader` perezoso por cada widget y montar `theme_pet` únicamente en el monitor primario (eliminando instancias duplicadas y buffers idle cuando un widget está oculto). | Reduce `RssAnon` de `quickshell` y elimina ciclos de decodificación QMovie/SceneGraph en monitores secundarios y widgets inactivos. |
| **B-02** | `[P0]` | `[x] Completado` | Nitidez `sourceSize` escalado con `Screen.devicePixelRatio` + `mipmap: true` en wallpapers estáticos de `shell/components/WallpaperLayer.qml`. | Preserva nitidez nativa en pantallas HiDPI/4K evitando aliasing en downscaling sin inflar VRAM/RAM por decodificación sin techo. |
| **B-03** | `[P0]` | `[~] Parcial (1/50)` | Migración masiva de los 49 temas restantes (piloto `evergreen` ya validado con 4 `.webm`) a `.webm` VP9 `1080p30` (`-an -crf 30 -b:v 0 -row-mt 1 -deadline good -cpu-used 2 -pix_fmt yuv420p`, cuota `<= 50 MiB` por tema; excepción Pixel Art conservando nitidez con `flags=neighbor` / WebP). | Unifica reproducción acelerada/pausable en `VideoWallpaperSurface.qml`, reduce consumo CPU/RAM en fondos animados y garantiza cumplimiento estricto de `supply_chain.rs`. |

---

## Reglas de Triaje
1. Asignar ID secuencial (`B-04`, `B-05`, ...), prioridad (`[P0]`/`[P1]`/`[P2]`) e impacto medible (RAM, CPU idle, latencia, seguridad o UX).
2. Ningún ítem `[P0]` puede violar `AGENTS.md` (cero `unwrap()/expect()/panic!`, `unsafe_code = "forbid"`, Zero-Idle, escrituras atómicas, IPC 64 KiB + `SO_PEERCRED`).
3. Al completar un ítem, actualizar su estado a `[x] Completado` y registrar la verificación en Memory MCP.
