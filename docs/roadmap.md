# Roadmap Vivo — Plan Maestro Supernova v3.0 (Aether Engine)

> **Fuente de verdad viva** del progreso real de **Aether Engine v3.0 (Supernova Edition)** en `/home/lesorius/aether-engine/`.
> Todo ítem marcado `[x]` o `[~]` está estrictamente verificado contra el repositorio actual (Serena MCP + Git) y la memoria persistente (Memory MCP).
> Ideas o tareas técnicas surgidas fuera del PDF maestro se registran en [docs/backlog.md](./backlog.md).

**Leyenda de estado:**
- `[x]` Completo y verificado en código/repositorio/telemetría.
- `[~]` En progreso / base parcial verificada en el repositorio.
- `[ ]` Pendiente.

**Prioridades:** `[P0]` Pre-Release v1.0 · `[P1]` Alto Impacto v2.0 · `[P2]` Supernova v3.0

**Resumen de las 100 mejoras (`#1`–`#100`):** `52` `[x]` completadas · `0` `[~]` parcial · `48` `[ ]` pendientes *(actualizado: 2026-12-24)*.

---

## Foco Activo (Próximos bloques `[P0]`)

Orden ejecutable inmediato para desbloquear v1.0 sin perder disciplina Zero-Idle ni calidad:

1. **Bloque 1 — Optimización QML + Limpieza UI (`B-01` / `B-02` + `#1` + borrar `TopBar.qml`) — COMPLETADO**
   - `[x]` `B-01 [P0]`: Refactorizado `shell/DesktopWidgetsLayer.qml` a `Loader` perezoso por widget + overlay de Edit Mode lazy y `theme_pet` montado únicamente en el monitor primario.
   - `[x]` `B-02 [P0]`: Ajustada nitidez `sourceSize` con `Math.ceil(dim * Math.max(1, Screen.devicePixelRatio))` + `smooth`/`mipmap` (respetando `false` en temas Pixel Art) en `shell/components/WallpaperLayer.qml`.
   - `[x]` Limpieza de `#2 [P0]`: Eliminado el archivo huérfano `shell/components/TopBar.qml` (0 referencias en todo el workspace).
   - `[x]` `#1 [P0]`: Descompuesto `shell/AetherSettingsHub.qml` (`4,553 -> 949 LOC`, `-79.2 %`) en 7 pestañas lazy bajo `shell/hub/` + índice declarativo `HubSearchIndex.js` con `Loader { asynchronous: true }` y limpieza `releaseResources() + gc()`.
2. **Bloque 2 — Refactorización Vertical Slice de Monolitos Rust (`#2`) — COMPLETADO**
   - `[x]` `#2 [P0]`: Modularizados `crates/aether-protocol/src/settings/` (8 archivos), `crates/aetherd/src/state/` (8 archivos), `crates/aetherd/src/server/` (5 archivos) y `crates/aetherctl/src/{main,commands_*}.rs` (6 archivos) en Vertical Slices cohesivos con `274/274` tests `nextest`, `0` warnings `clippy`, `unsafe_code = "forbid"` y binario release recompilado.
3. **Bloque 2B — Lockscreen Studio Aislado + Plugins Vivos + Endurecimiento PAM (`#8` / `#14` + `#10` / `#11` / `#12`) — COMPLETADO**
   - `[x]` `#8 [P0]`: Retirado `shell/AetherLockScreen.qml` y el montaje duplicado en `shell/shell.qml`; unificado en subproceso aislado `shell/lockscreen/Lockscreen.qml` vía `LockscreenSupervisor` con payload público mínimo (`0600`) y failover `< 500 ms` hacia `FailSafeLockscreen.qml`.
   - `[x]` `#14 [P0]`: Endurecimiento `PamSecretBuffer` (`Zeroizing<Vec<u8>>` + `Debug` redactado), PAM aislado sin cruzar IPC/logs, backoff progresivo Tokio `[0, 0, 2, 5, 10, 30]s` y telemetría atómica persistente `AuthFailureTelemetry` descartable tras desbloqueo.
   - `[x]` `#10`/`#11`/`#12 [P1]`: 9 módulos QML bajo `shell/lockscreen/plugins/` (`LockClockHero`, `LockAccessCard`, `LockMediaPlugin`, `LockAtmospherePlugin`, `LockPrivacyPlugin`, `LockInputSecurityPlugin`, `LockPetCompanion`, `LockPowerPill`, `LockTouchKeyboard` lazy bajo `Loader`).
   - `[x]` `B-04 [P0]` (Higiene Runtime + Seguridad): Debounce/histéresis Tokio en `audio_visualizer.rs` (`4 s` hold-off + `3 s` cooldown contra flaping de `cava`), reparación automática de los 7 alias de cursor `aether-*` (`50/50`), precomputación de `default_wallpaper_thumb` faltantes (`50/50`, incl. `kernel-dev` y `lilac-dream`), enlace atómico `gtk4` con respaldo `.aether.bak` y `serde_json` `1.0.154 -> 1.0.157` (`cargo deny check` en verde). *(Acción manual opcional de sesión: `/usr/bin/dunst` en `hyde-Hyprland-notifications.service` posee `org.freedesktop.Notifications`.)*
4. **Bloque 3 — Supply Chain Ed25519 + Pipeline v2 + Auditor CI (`#3` / `#46` / `#47`) — COMPLETADO**
   - `[x]` `#3 [P0]`: `scripts/assemble-theme.sh` v2 (`wallpapers/` + `animated/` VP9, `preview.webp` `1600x900`, paletas híbridas `secondary`/`tertiary`/`harmony`, Pixel Art `-filter Point`/`flags=neighbor`) + compilación dual Hyprcursor `.hlc` / XCursor en `crates/aetherctl/src/cursor_build.rs` integrada en `aetherctl theme build`.
   - `[x]` `#46 [P0]`: Firmas criptográficas Ed25519 (`ed25519-dalek v3.0.0`, `crates/aether-core/src/signing.rs`) con política fail-closed (`--allow-unsigned` opt-in explícito), `Zeroizing` + escritura atómica `0600` y subcomandos `aetherctl theme {keygen,sign,verify,audit}`.
   - `[x]` `#47 [P0]`: Workflow `.github/workflows/theme-audit.yml` ejecutando `aetherctl validate`, `aetherctl theme audit` (`50/50` temas oficiales PASS), 0 symlinks, cuotas `<= 50 MiB`/`<= 50` archivos, contraste APCA vía `aether-core::color` y validación `qsb --qt6`.
5. **Bloque 7 — Distribución, Instalador Universal, Docs mdBook, Instalador Selectivo y Migración VP9 (`#66`, `#62`, `#61`, `#50`, `B-03`) — COMPLETADO (100 % `[P0]` de Oleadas 2/3 y backlog `B-03` cerrados)**
   - `[x]` `#66 [P0]` *(Bloque 7A)*: Implementado `scripts/sync-drive-themes.sh` (`--dry-run` / `--apply`, `rclone`, `aetherctl theme {build,sign,verify,audit}`, cuotas con excepción `prog-prism <= 64 MiB / 64 archivos`, generación atómica + firma Ed25519 de `themes/registry.json`, `bundle_blake3` y publicación opcional GitHub Releases / R2) + alineación de cuota `prog-prism` en `studio.rs` y `supply_chain.rs`.
   - `[x]` `#62 [P0]` *(Bloque 7B)*: Implementada descarga paralela resumible por chunks `HTTP Range` en `crates/aether-core/src/downloader.rs` + `crates/aetherctl/src/downloader_http.rs` (HTTP/1.1 nativo Tokio + `curl --range` para HTTPS, `.part`/`.part.meta.json` con revalidación BLAKE3 por chunk, reintentos con backoff, cuota anti Zip-Bomb, fallback `200 OK` y verificación fail-closed BLAKE3 + SHA-256 + Ed25519) expuesta en `aetherctl theme fetch` e `install`.
   - `[x]` `#61 [P0]` *(Bloque 7B)*: Implementado instalador selectivo TUI + GUI en `crates/aether-core/src/theme_catalog.rs`, `crates/aetherctl/src/theme_selector_tui.rs` (`aetherctl theme select` interactivo y `--pack`/`--themes`/`--list-packs`/`--dry-run`/`--json`) y `shell/hub/HubThemeCatalogSection.qml` (bajo `Loader { asynchronous: true }` en `HubAppearanceTab.qml` + acceso desde `WelcomeThemeStep.qml`, 6 packs curados, cálculo de disco en vivo y paridad 8/8 idiomas).
   - `[x]` `#50 [P0]` *(Bloque 7A + 7C)*: Instalador universal en espacio de usuario `packaging/aether-setup.sh` (detección Arch/Fedora/openSUSE/genérico, `--check`/`--dry-run`/`--apply`, respaldos `.aether.bak`, unidades systemd user), `flake.nix` en raíz reutilizando `packaging/nixos/home-manager-module.nix` sin tocar `Cargo.lock`, y documentación `mdBook` completa en `docs/book/` (`book.toml`, `src/SUMMARY.md` y 6 capítulos validados estructuralmente y en enlaces relativos).
   - `[x]` `B-03 [P0]` *(backlog operativo, 50/50)*: Migrados los `43/43` temas animados (`98` archivos `.webm` VP9 `1080p30`, `0` pendientes no-WebM) vía `scripts/migrate-themes-vp9.sh` en 6 lotes (`6` Pixel Art con `flags=neighbor` y `-crf 24`, `37` estándar con `-crf 30`) + `7` solo estáticos = **`50/50` temas PASS** en `validate` y `theme audit` (`592.97 MiB` totales).

---

## Oleada 0 — Blindaje Git + Drive (Higiene Operativa)

*Hitos operativos previos a las 100 mejoras:*
- [x] Repositorio Git inicializado en `main` (`06411ab`) con `.gitignore` limpio excluyendo activos pesados (`target/`, `*.aether.tar.zst`, `wallpapers/`, `animated/`).
- [x] Bucle de calidad verificado en verde (`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run`, `/usr/lib/qt6/bin/qmllint`, `cargo build --release --workspace`).
- [x] `AGENTS.md` presente en raíz con reglas Zero-Idle, cero `unwrap()/expect()/panic!`, escrituras atómicas, `SO_PEERCRED` y uso de MCPs (`unsafe_code = "forbid"` en `Cargo.toml` y límite IPC 64 KiB en `crates/aether-protocol/src/ipc.rs`).
- [ ] Activar y verificar respaldo semanal automatizado de Google Drive con `rclone sync` hacia `~/aether-assets-master/`.

---

## Oleada 1 — Producción de los 50 Temas + Cimientos Técnicos Verificados

*Hitos de catálogo y auditoría verificados en Memory MCP + Serena MCP (2026-12-19):*
- [x] Catálogo completo de **50/50 temas oficiales** (33 oscuros / 17 claros) integrado en `themes/` (7 actualizados + 43 nuevos, cero duplicados) y `themes/registry.json` con 50 entradas.
- [x] **50/50 cursores `.hlc`** compilados vía `hyprcursor-util` (`598` archivos `.hlc`: 49 temas con 12 `.hlc`, `aquascape` con 10 `.hlc`), UTF-8 BOM eliminado y empaquetado verificado (`50/50` PASS en `aetherctl validate` + `aetherctl theme build`, `<= 50 MiB` y `<= 50` archivos).
- [x] **Auto-cursor `follow_theme`** (`CursorThemeSource::ThemeDefault` en `crates/aetherd/src/cursor_runtime.rs`) con generación runtime de XCursor + alias en `~/.local/share/icons/<manifest_name>/` manteniendo `.aether.tar.zst` sin symlinks.
- [x] **Piloto `.webm` VP9 `1080p30`** validado en `evergreen` (4 archivos `.webm` en `themes/evergreen/animated/`, `WallpaperKind::Video`, thumbnailing `ffmpeg` BLAKE3 en `gallery.rs`, `VideoWallpaperSurface.qml` lazy).
- [x] **Auditoría y optimización Zero-Idle / RAM**: `ContentHash::from_file` streaming BLAKE3 (`media.rs`, `gallery.rs`), `worker_threads=2` en `aetherd` (`RssAnon` `129.5 -> 1.35 MiB`, `-99 %`), ruteo estático `.webp` en `WallpaperLayer.qml` (`quickshell` `RssAnon` `472.0 -> 214.6 MiB`, `-54.5 %`) y gating `SmartPauseEngine` en `DesktopWidgetsLayer.qml`.
- [x] Migración completa de live wallpapers a `.webm` VP9 `1080p30` (`43/43` temas animados migrados, `98` archivos `.webm`, `0` pendientes no-WebM, `6` Pixel Art con `flags=neighbor` + `-crf 24`, `7` solo estáticos = **`50/50` temas PASS**; detalle en `B-03` de [docs/backlog.md](./backlog.md)).

---

## Oleada 2 — Ingesta y Empaquetado Masivo (`[P0]`)

- [x] **#3 `[P0]`** *(Pilar 1)* Pipeline `assemble-theme.sh` v2 + Compilación Dual Hyprcursor/XCursor *(verificado: `scripts/assemble-theme.sh` v2 con separación `wallpapers/` + `animated/` VP9, Pixel Art `-filter Point`/`flags=neighbor`, `preview.webp` `1600x900` y paletas híbridas; compilación dual Hyprcursor `.hlc` + fallback XCursor integrada en `crates/aetherctl/src/cursor_build.rs` y `aetherctl theme build` con cuotas `<= 50 MiB`/`<= 50` archivos)*.
- [x] **#46 `[P0]`** *(Pilar 8)* Firmas Criptográficas Ed25519 para `registry.json` y Paquetes *(verificado: `crates/aether-core/src/signing.rs` con `ed25519-dalek v3.0.0`, `verify_strict` fail-closed en `.aether.tar.zst` y `registry.json`, `Ed25519SecretSeed` `Zeroizing` + `0600` atómico, subcomandos `aetherctl theme {keygen,sign,verify}` y `--allow-unsigned` opt-in explícito, cubiertos por `supply_chain_security.rs`)*.
- [x] **#66 `[P0]`** *(Pilar 10)* Pipeline `sync-drive-themes.sh` (Google Drive / `rclone` → Releases) *(verificado: `scripts/sync-drive-themes.sh` con `--dry-run` / `--apply`, auditoría y empaquetado vía `aetherctl theme {validate,audit,build,sign,verify}`, cuotas con excepción `prog-prism <= 64 MiB / 64 archivos` alineada en `studio.rs` y `supply_chain.rs`, escritura atómica + firma Ed25519 de `themes/registry.json`, publicación opcional `gh release upload` / `rclone copy` R2; probado en `50/50` temas en `--dry-run` y e2e con Ed25519 en `tempdir`)*.

---

## Oleada 3 (v1.0) — Lanzamiento Wayland: Hyprland + Niri (`[P0]`)

- [x] **#1 `[P0]`** *(Pilar 1)* Descomposición Lazy de `AetherSettingsHub.qml` bajo `shell/hub/` con `Loader` asíncrono *(verificado: `AetherSettingsHub.qml` reducido de `4,553 -> 949 LOC` (`-79.2 %`); 7 pestañas lazy `Hub{Dashboard,Appearance,Widgets,Display,Gaming,InputDev,Power}Tab.qml` + `HubSearchIndex.js`; liberación `releaseResources() + gc()` al cerrar)*.
- [x] **#2 `[P0]`** *(Pilar 1)* Refactorización Vertical Slice de Monolitos Rust (`state.rs`, `settings.rs`, `server.rs`, `aetherctl/main.rs` a 200–400 LOC) + borrar huérfano `shell/components/TopBar.qml` *(verificado: `TopBar.qml` eliminado; 4 monolitos `7,483 LOC` divididos en 27 archivos cohesivos bajo `settings/`, `state/`, `server/` y `aetherctl/src/commands_*.rs`; `274/274` tests PASS, `0` warnings `clippy`, `release` PASS)*.
- [x] **#8 `[P0]`** *(Pilar 2)* Unificación y Aislamiento Real bajo `LockscreenSupervisor` *(verificado: eliminado `shell/AetherLockScreen.qml` y su `Loader` en `shell/shell.qml`; `crates/aetherd/src/lockscreen/` modularizado con payload público mínimo `lockscreen_state.json` `0600` sin datos privados, watchdog `< 500 ms` con `ChildKillGuard` hacia `FailSafeLockscreen.qml` probado en `nextest` y UI editorial unificada en `shell/lockscreen/Lockscreen.qml`)*.
- [x] **#14 `[P0]`** *(Pilar 2)* Telemetría de Intentos Fallidos y Endurecimiento PAM (`zeroize`) *(verificado: auditoría `PamSecretBuffer` con `Zeroizing<Vec<u8>>` + `Debug` redactado, PAM nativo aislado sin tránsito de contraseñas por IPC/logs, `AuthBackoffGuard` Tokio `[0, 0, 2, 5, 10, 30]s` y `AuthFailureTelemetry` atómica persistente con aviso descartable en `NotificationOverlay.qml`)*.
- [x] **#16 `[P0]`** *(Pilar 3)* Modularización de `shell/bridge/i18n/locales.js` en `lang/<code>.json` bajo demanda + Validador de Claves en CI (`cargo nextest`) *(verificado: `locales.js` de `1,447 LOC` eliminado y extraído a 8 JSON UTF-8 de `277` claves en `shell/bridge/i18n/lang/`; `AetherI18n.qml` y `LockscreenState.qml` cargan solo el idioma activo bajo demanda vía `FileView` + `I18nRuntime.js`; test dinámico `crates/aether-core/tests/i18n_parity.rs` ejecutado por `cargo nextest run` en CI)*.
- [x] **#45 `[P0]`** *(Pilar 8)* `AetherWelcome` — Asistente Efímero de Primer Arranque (idioma, vitrina, barra/dock y respaldo `.aether.bak`) *(verificado: `shell/AetherWelcome.qml` + 3 pasos modulares bajo `shell/welcome/` montados en `Loader { asynchronous: true }` con `releaseResources() + gc()`, 33 claves `welcome.*` con paridad 8/8 en `i18n_parity`, posiciones de barra estrictas `Top`/`Left`/`Right`, marcador atómico `onboarding.json` retrocompatible que no interrumpe sesiones existentes y subcomandos `aetherctl welcome {open,close,complete,status}`)*.
- [x] **#47 `[P0]`** *(Pilar 8)* CI Auditor Automático de PRs de Temas Comunitarios (`.github/workflows/theme-audit.yml`: JSON v2, cuotas `<= 50 MiB`, APCA, cero symlinks, QSB) *(verificado: `.github/workflows/theme-audit.yml` + `aetherctl theme audit` auditando `50/50` temas oficiales con Schema v2, cuotas `<= 50 MiB`/`<= 50` archivos, 0 symlinks, contraste APCA vía `aether-core::color` y compilación `qsb --qt6`)*.
- [x] **#49 `[P0]`** *(Pilar 8)* Suite de Benchmarks Reproducibles (`bench --report`) + CI Gate (latencia IPC p99, ruta caliente `< 15 ms`, RSS real, failover `< 500 ms`) *(verificado: `crates/aetherctl/src/bench_report.rs` con `aetherctl bench --report <json|markdown> [--out] [--check-budgets] [--offline]`, percentiles IPC p50/p95/p99, caché caliente BLAKE3 + decodificación fría 4K OKLCH/APCA, RSS real `/proc/<pid>/status`, simulación watchdog failover `< 500 ms`, escáner estático Zero-Idle de `shell/` y gate determinista en `.github/workflows/ci.yml`)*.
- [x] **#50 `[P0]`** *(Pilar 8)* Instalador Universal (`aether-setup`), Flake NixOS y Docs `mdBook` *(verificado: recetas base en `packaging/{arch/PKGBUILD,fedora,opensuse,nixos/home-manager-module.nix,desktop}`, instalador universal en espacio de usuario `packaging/aether-setup.sh` con `--check`/`--dry-run`/`--apply` y respaldos `.aether.bak`, `flake.nix` en raíz reutilizando `home-manager-module.nix` sin tocar `Cargo.lock`, y documentación `mdBook` completa en `docs/book/` con `book.toml`, `src/SUMMARY.md` y 6 capítulos validados estructuralmente y en enlaces relativos)*.
- [x] **#61 `[P0]`** *(Pilar 10)* Instalador Interactivo Selectivo de los 50 Temas (TUI + GUI) con packs y cálculo de disco en vivo *(verificado: `crates/aether-core/src/theme_catalog.rs` con 6 packs curados sobre `themes/registry.json` y `estimate_selection_disk_usage`; `crates/aetherctl/src/theme_selector_tui.rs` exponiendo `aetherctl theme select` interactivo y `--pack`/`--themes`/`--list-packs`/`--dry-run`/`--json`; `shell/hub/HubThemeCatalogSection.qml` bajo `Loader { asynchronous: true }` en `HubAppearanceTab.qml` + botón en `WelcomeThemeStep.qml`, 20 claves i18n nuevas con paridad 8/8 en `i18n_parity`, `qmllint -I shell` 0 warnings)*.
- [x] **#62 `[P0]`** *(Pilar 10)* Descarga Paralela Resumible por Chunks (`HTTP Range`) con Verificación BLAKE3/Ed25519 *(verificado: `crates/aether-core/src/downloader.rs` + `crates/aetherctl/src/downloader_http.rs` con cliente HTTP/1.1 Tokio + `curl --range` para HTTPS, `.part`/`.part.meta.json` resumible con verificación BLAKE3 por chunk, reintentos con backoff, cuota anti Zip-Bomb `theme_audit_limits`, fallback `200 OK` y verificación fail-closed BLAKE3 + SHA-256 + Ed25519 en `aetherctl theme fetch` e `install`, cubierto por 4 tests contra servidor HTTP/1.1 local y 3 tests en `theme_catalog_and_downloader.rs`)*.

---

## Oleada 4 (v2.0) — Sway/SwayFX + Apps Nativas + Factor BOOM (`[P1]`)

### Pilar 1 — Optimización Extrema
- [x] **#4 `[P1]`** Caché BLAKE3 con Evicción LRU (512 MiB configurable) y Precarga Especulativa (`< 5 ms`) *(verificado: `Blake3LruCache` en `crates/aether-core/src/media_cache.rs` con cuota configurable default `512 MiB`, seguimiento LRU por `mtime`, escritura atómica protegiendo la entrada recién escrita, limpieza de huérfanos `.tmp.`/0-byte sin tocar archivos ajenos y precarga especulativa cancelable 1-adelante vía `spawn_blocking` respetando Eco/Gaming en `aetherd`; 4 tests deterministas en `media_lru_cache.rs`)*.
- [x] **#5 `[P1]`** Paridad Total del Backend Niri (`crates/aether-compositor/src/niri.rs`) + Suite de Contrato *(verificado: `NiriKdlState` + escritura atómica de fragmento aislado `niri_aether.kdl` para geometría/rounding/gaps/borde/color/XKB/puntero/reglas quirúrgicas + recarga deduplicada `LoadConfigFile`, `MoveWindowToFloating`/`MoveWindowToTiling`, `query_workspace_snapshot` real sobre `"Workspaces"`/`"Windows"`/`"FocusedWindow"`, evento `WorkspaceActivated` y suite compartida de contrato `backend_contract.rs` pasando sobre `HyprlandBackend` y `NiriBackend`; nota de protocolo: Niri stock no expone blur Kawase ni tearing por ventana vía IPC y la validación interactiva en sesión Niri en vivo queda pendiente de host Niri)*.
- [x] **#6 `[P1]`** Desacoplamiento Reactivo de `shell/bridge/AetherBridge.qml` en Sub-Stores (`ThemeStore`, `WidgetsStore`, `SystemStore`, `OverlayStore`) *(verificado: `AetherBridge.qml` reducido de `1,998 -> 375 LOC` (`-81.2 %`) como fachada 100 % retrocompatible con `property alias`, `IpcTransport.qml` y diffing por campo en `StateDiff.js`; `HubWidgetsTab.qml` subdividido de `1,108 -> 256 LOC` (`-76.9 %`) en 4 secciones cohesivas bajo `shell/hub/widgets/`)*.

### Pilar 2 — Lockscreen de Próxima Generación y Seguridad de Sesión
- [ ] **#9 `[P1]`** Autenticación Biométrica Paralela (`fprintd` + FIDO2/YubiKey + PAM sin esperas secuenciales).
- [x] **#10 `[P1]`** Controles MPRIS, Clima Open-Meteo y Batería en Lockscreen Zero-Idle (0 FPS sin interacción) *(verificado: `LockMediaPlugin.qml` con ecualizador activo solo en `Playing`, `LockAtmospherePlugin.qml` leyendo clima cacheado de `weather.rs` sin HTTP y batería UPower con alerta `< 20 %`)*.
- [x] **#11 `[P1]`** Indicador XKB, Aviso CapsLock/NumLock y Teclado Táctil bajo demanda *(verificado: `LockInputSecurityPlugin.qml` con conmutador XKB clicable, badges `CAPS`/`NUM` vía eventos + `/sys/class/leds` y `LockTouchKeyboard.qml` cargado perezosamente bajo `Loader` sin dependencias externas)*.
- [x] **#12 `[P1]`** Modo Privacidad de Notificaciones en Sesión Bloqueada (solo contadores hasta autenticarse) *(verificado: `LockPrivacyPlugin.qml` muestra únicamente `unread_notifications` localizado cuando `> 0`; el payload público nunca serializa remitentes, títulos ni cuerpos)*.

### Pilar 3 — Internacionalización (i18n) Global y Accesibilidad
- [ ] **#15 `[P1]`** Expansión a 15 Idiomas Oficiales (`ja`, `zh-CN`, `ko`, `ru`, `pl`, `tr`, `ar`) + Soporte RTL (`LayoutMirroring.enabled`).
- [x] **#17 `[P1]`** Localización Nativa del CLI `aetherctl` y Mensajes de `aetherd` (`UiLanguage`/`$LC_ALL`) *(verificado: `crates/aether-core/src/cli_i18n.rs` con resolver puro POSIX `LC_ALL=C`/`POSIX` > `explicit_ui_lang` > `LC_ALL` > `LC_MESSAGES` > `LANG` > `En`, normalización BCP-47/POSIX para los 8 idiomas `UiLanguage` incl. `es-419` vs `es-ES` y Runasimi `qu`, tabla estática `const fn` exhaustiva de `38` mensajes sin `HashMap`/I/O, wired en `aetherd` (`monitor_profiles_handlers.rs`, `gaming_handlers.rs`) y `aetherctl` (`main.rs`, `commands_session.rs`, `gaming_cli.rs`, `monitor_cli.rs`, `doctor_fix.rs`) preservando contratos `--json` y códigos de error invariantes; `cargo nextest run` 447 tests exit 0, `bench --offline --check-budgets` PASS, smoke test en vivo en `C`, `es_PE.UTF-8`, `es_ES.UTF-8`, `de_DE.UTF-8` y `qu_PE.UTF-8`, `JSON_INVARIANT=OK`, `CLEAN_LOGS=0`, `GIO_PROCS=0`)*.
- [x] **#18 `[P1]`** Formateo Regional Inteligente (12h/24h, primer día de semana y °C/°F) *(verificado: `TemperatureUnit`, `WeekStartDay`, `RegionalFormatSettings` en `aether-protocol`, `crates/aether-core/src/regional.rs` con defaults automáticos por `UiLanguage`, persistencia atómica en `aetherd`, cableado en `I18nRuntime.js`, `AetherI18n.qml`, `Bar.qml`, `CalendarDesktopWidget.qml`, `DesktopWidgetsLayer.qml` y `HubInputDevTab.qml`, 7 claves i18n nuevas → 559 claves en paridad 8 idiomas, `cargo nextest run` 386/386 PASS, `bench --offline --check-budgets` PASS y smoke test IPC en vivo PASS con `CLEAN_LOGS=0`)*.

### Pilar 4 — Aplicaciones Nativas Adaptive Glassmorphism
- [x] **#20 `[P1]`** `AetherFiles` — Gestor de Archivos Zero-Idle (`files.rs` con `inotify`, miniaturas BLAKE3, papelera XDG) + QuickLook *(v1 `ae4973e` + Fases 1–4 completas `20718e7` / `ce2021a` / `cfb34fc` / `feat/p1-aether-files-phase4`: portapapeles Wayland URI/GNOME, rutas XDG localizadas, cola chunked 64 KiB con conflictos/pausa/cancelación, Undo/Redo acotado incluido `BatchRename`, archivos/anti zip-slip, propiedades + `chmod` + hashes BLAKE3/SHA-256 bajo demanda, montajes `udisksctl`, pestañas, doble panel independiente `F3/F5/F6`, cesta temporal `Ctrl+B`, watchers acotados a 2, búsqueda recursiva `rg` cancelable, renombrado masivo seguro en 2 fases, terminal aquí sin `sh -c`, QuickLook v2 código/Markdown/`ffprobe`, simulación Dry-Run, modo Git `porcelain=v2`, buscador de duplicados BLAKE3 y traductor POSIX a terminal; UI 100 % agnóstica a temas con paridad i18n 8/8 en `694` claves, `415/415` nextest, `bench --offline --check-budgets` PASS con `102` QML, `0 FrameAnimation`, `0` timers incondicionales)*.
- [x] **#21 `[P1]`** `AetherPalette` — Command Palette Universal (`Super+K`: apps, `>`, `@`, `=`, HEX ↔ OKLCH) *(verificado: `shell/AetherPalette.qml` + `shell/palette/PaletteEngine.js` reutilizando `OklchTransition.js`, parser matemático recursivo descendente sin `eval`, conversor bidireccional HEX/RGB/HSL/OKLCH con contraste APCA `Lc`, salto `@` a ventanas/workspaces/temas, acciones `>` + IPC `ToggleCommandPalette`/`aetherctl palette toggle` mutuamente excluyente con otros overlays, `Loader { asynchronous: true }` + `gc()`, 47 claves i18n en los 8 idiomas, `cargo nextest run` 364/364 PASS y `bench --offline --check-budgets` PASS)*.
- [x] **#24 `[P1]`** `AetherAudioMixer` — Consola PipeWire por Aplicación (sliders por app, entrada/salida, RNNoise sin polling) *(verificado: `crates/aether-protocol/src/audio.rs` + `crates/aether-core/src/audio_mixer.rs` + `crates/aetherd/src/audio_mixer_runtime.rs` + `server/audio_handlers.rs` + `shell/popovers/AudioMixerPopover.qml`; suscripción `pactl subscribe` bajo demanda con debounce `120 ms` y cierre inmediato Zero-Idle, `NO_PACTL_SUBSCRIBE` en reposo, control de volumen/mute/default/move-sink-input sin `sh -c`, detección real de `librnnoise_ladspa.so` con degradación `available: false`, 13 claves i18n nuevas → 543 claves en paridad 8 idiomas, `cargo nextest run` 379/379 PASS, `bench --offline --check-budgets` PASS y smoke test IPC en vivo contra PipeWire PASS)*.
- [x] **#25 `[P1]`** `AetherClipboard` v2 — Pines, Auto-Expiración de Secretos (`30 s` `x-kde-passwordManagerHint`) y OCR local (`tesseract`) *(verificado: `crates/aetherd/src/clipboard_runtime.rs` + `server/clipboard_handlers.rs` + `aetherctl clipboard {toggle,pins,pin,unpin,ocr,guard-secret}` + `shell/AetherClipboardModal.qml`; persistencia atómica `0600` en `clipboard_pins.json` hasta 50 pines/16 KiB, `Zeroizing` en hash BLAKE3 para auto-expiración cancelable de `30 s`, OCR `cliphist -> tesseract stdin stdout -> wl-copy` sin `/tmp` ni `sh -c`, 12 claves i18n nuevas → 519 claves en paridad 8 idiomas, `cargo nextest run` 368/368 PASS, `bench --offline --check-budgets` PASS y smoke test en vivo PASS)*.
- [x] **#26 `[P1]`** Centro de Red y Bluetooth v2 (QR Wi-Fi, conmutador WireGuard/Tailscale D-Bus y batería periféricos vía UPower) *(verificado: `crates/aether-core/src/net_bt_v2.rs` + `crates/aetherd/src/net_bt_v2_runtime.rs` + `NetworkPopover.qml`/`BluetoothPopover.qml`; payload `WIFI:` con escape y `Zeroizing<String>` piped a `qrencode -t SVG -o -` en memoria sin `/tmp` ni `sh -c`, limpieza al cerrar popover, perfiles WireGuard vía `nmcli` + Tailscale con degradación `available: false`, batería de periféricos por D-Bus `org.freedesktop.UPower` vía `zbus`, 11 claves i18n nuevas → 530 claves en paridad 8 idiomas, `cargo nextest run` 374/374 PASS, `bench --offline --check-budgets` PASS y smoke test en vivo PASS)*.

### Pilar 5 — Widgets
- [ ] **#27 `[P1]`** SDK Público `aether-ipc` + Widgets Externos Declarativos (NDJSON seguro: `Metric`, `Sparkline`, `ActionButton`).
- [x] **#28 `[P1]`** Dev HUD Unificado como 11.° Widget Nativo (puertos TCP, Docker/Podman, rama Git y `aetherctl watch` OSC 133) *(verificado: `WidgetKind::DevHud` + `DevHudPayload` en `aether-protocol`, `crates/aether-core/src/dev_hud.rs` con truncado seguro `< 64 KiB` NDJSON, `crates/aetherd/src/dev_hud_runtime.rs` + `server/dev_hud_handlers.rs` Zero-Idle bajo demanda cada `10 s` con suspensión en `eco_mode`/`game_mode` y degradación limpia Docker/Podman sin `sh -c`, `shell/components/DevHudDesktopWidget.qml` bajo `Loader` lazy en `DesktopWidgetsLayer.qml` + `WidgetGalleryModal.qml` + `HubWidgetsTab.qml`, 10 claves i18n nuevas → 569 claves en paridad 8 idiomas, `qmllint` sin nuevos avisos, `cargo nextest run` 390/390 PASS, `bench --offline --check-budgets` PASS y smoke test IPC en vivo con `aetherctl watch` y `CLEAN_LOGS=0`)*.
- [x] **#32 `[P1]`** Centro de Notificaciones v2 (agrupación por app, reglas/silenciamiento por palabra clave, acciones nativas y Snooze) *(verificado: `crates/aether-core/src/notifications_v2.rs` + `crates/aetherd/src/server/notification_handlers.rs` + `NotificationOverlay.qml` + `ControlCenterPopover.qml`; reglas literales case-insensitive con persistencia atómica `0600` en `notification_rules.json` (`store_silently`/`drop`), Snooze cancelable con `tokio::time::sleep` Zero-Idle (`15m`/`30m`/`1h`), acciones nativas `notif.actions` en toasts con liberación al cerrar/expirar, agrupación y descarte por app, 9 claves i18n nuevas → 552 claves en paridad 8 idiomas, `cargo nextest run` 383/383 PASS, `bench --offline --check-budgets` PASS y smoke test IPC en vivo PASS con `CLEAN_LOGS=0`)*.

### Pilar 6 — Modo Juego Quirúrgico v2
- [x] **#34 `[P1]`** Perfiles Gaming por `SteamAppId` (VRR, tearing, Performance) + Game Keyboard Lock (restauración `< 20 ms`) *(verificado: `crates/aether-protocol/src/gaming.rs`, `crates/aether-core/src/gaming.rs` con parser `steam_app_*` y `/proc/<pid>/environ` acotado a `64 KiB` + 4 tests unitarios, `HyprlandBackend` usando submap nativo `hl.define_submap`/`hl.dispatch(hl.dsp.submap(...))` y `hl.config(...)` sin mutar dotfiles con cuerda de escape `SUPER + SHIFT + Escape`, `crates/aetherd/src/gaming_runtime.rs` + `server/gaming_handlers.rs` con persistencia atómica `0600` y recovery marker de crash/shutdown, `aetherctl gaming {status,list,set,remove,kbd-lock}`, `shell/hub/HubGamingTab.qml` theme-agnostic + 19 claves i18n nuevas → 776 claves en paridad 8 idiomas; `cargo nextest run` 432/432 PASS, `bench --offline --check-budgets` PASS, latencia real de restauración medida en host **`1.154 ms`** `< 20 ms`, `CLEAN_LOGS=0`, `GIO_PROCS=0`, auditoría visual `grim` aprobada en `pixel-lofi` y `bauhaus-swiss`)*.
- [x] **#36 `[P1]`** Adaptadores de Apps Capa 3 (Firefox/Zen `userChrome.css`, Spotify/Spicetify, Discord/Vesktop, Obsidian, Zellij/tmux, Starship) *(verificado: 8 targets nuevos en `AppIntegrationTarget` → `24` entradas totales, 7 plantillas deterministas en `crates/aether-core/src/layer3_templates.rs` renderizadas bajo `state/generated/layer3/`, parsers puros `profiles.ini` y `obsidian.json` con protección anti-traversal y límite de lectura en `crates/aether-core/src/layer3_adapters.rs`, backup lossless `.aether.bak` sin sobrescritura + `rollback_atomic_symlink` byte-exacto, `Starship` estrictamente opt-in excluido de bulk sync y `doctor --fix`, IPC `SyncAppIntegrationTarget`/`RollbackAppIntegrationTarget`, CLI `aetherctl apps {status,sync [target],rollback <target>}`, `HubAppearanceTab.qml` con nombres reales, etiqueta `apps_opt_in` en 8/8 idiomas → `790` claves y fix de contraste `safeAccent` en `bauhaus-swiss`; `cargo nextest run` 443 tests exit 0, `bench --offline --check-budgets` PASS, `~/.config/starship.toml` y `~/.config/vesktop` verificados 100% intactos por SHA256/mtime, `STARSHIP_CLI_OK`, `CLEAN_LOGS=0`, `GIO_PROCS=0`, auditoría visual `grim` aprobada en `pixel-lofi` y `bauhaus-swiss`)*.
- [x] **#38 `[P1]`** Perfiles Automáticos de Monitores por EDID + Modo Presentación (espejo/extender) *(verificado: `crates/aether-protocol/src/monitor_profiles.rs`, `crates/aether-core/src/monitor_profiles.rs` con clave BLAKE3 de topología independiente del orden, desambiguación de monitores idénticos, invariante anti-blackout y truncado IPC `< 58 KiB`, `HyprlandBackend` leyendo `j/monitors` para EDID real `make`/`model`/`serial` y aplicando `eval hl.monitor({...})` con fallback `keyword monitor` sin mutar dotfiles, `crates/aetherd/src/{monitor_profiles_runtime.rs,state/monitor_profiles.rs,server/monitor_profiles_handlers.rs}` con persistencia atómica `0600` en `monitor_profiles.json` y hotplug deduplicado estrictamente event-driven, `aetherctl monitor {profiles,present}`, tarjeta EDID y Presentación en `shell/hub/HubDisplayTab.qml` theme-agnostic + 13 claves i18n → 789 claves en paridad 8/8 idiomas; `cargo nextest run` 439/439 PASS, `bench --offline --check-budgets` PASS, smoke test real en `eDP-1` `BOE 0x0C29 0x00000067` + rechazo limpio `no_secondary_monitor`, `CLEAN_LOGS=0`, `GIO_PROCS=0`, auditoría visual `grim` aprobada en `pixel-lofi` y `bauhaus-swiss`)*.

### Pilar 7 — Motor Visual
- [x] **#41 `[P1]`** Modo Pixel Art Nativo en el Motor Visual (`rendering_style: "pixel_art"` retrocompatible con `#[serde(default)]` en `manifest.json` v2 + auto-detección de los 6 temas Pixel Art: `smooth: false`, `mipmap: false`, esquinas nítidas `<= 4 px` y shader por defecto `pixel_dissolve`).

### Pilar 9 — Soporte Multi-Compositor Total: Sway / SwayFX
- [x] **#51 `[P1]`** Núcleo Compartido `i3ipc_common.rs` en `crates/aether-compositor` (cliente binario `i3-ipc` Tokio compartido entre Sway e i3).
- [ ] **#52 `[P1]`** Backend Nativo Sway y SwayFX (`sway.rs`: gaps, bordes, XKB, XCursor y auto-detección de SwayFX para blur/corners).
- [x] **#58 `[P1]`** Migrador Automático de Dotfiles (`aetherctl migrate` desde Hyprland, Sway o i3 con respaldos `.aether.bak`).
- [x] **#59 `[P1]`** Matriz de Pruebas Headless Multi-Compositor en CI (`wlroots headless` y `Xvfb` para Hyprland, Niri, Sway e i3).
- [x] **#60 `[P1]`** Glassmorphism Adaptativo por Capacidades GPU/Compositor (blur real vs. degradación con contraste APCA).

### Pilar 10 — Instalador Selectivo y Tienda de los 50 Temas
- [x] **#63 `[P1]`** Tienda In-App (`AetherStore.qml`) con miniaturas ligeras (~40 KB) e Instalación/Borrado en 1 clic sin reiniciar shell.
- [x] **#64 `[P1]`** Perfiles de Calidad de Activos (*Lite 1080p* ~8 MB vs. *Ultra 4K* ~26 MB).
- [x] **#65 `[P1]`** Gestor de Cuota de Disco y Purga Inteligente (`aetherctl theme prune`).

### Pilar 11 — Factor BOOM Viral
- [x] **#71 `[P1]`** `AetherChameleon` — Tema Instantáneo desde Cualquier Imagen (`< 100 ms` paleta OKLCH/APCA + Material 3) *(verificado: `crates/aether-core/src/chameleon.rs` + subcomando `aetherctl theme chameleon` con `--id`/`--name`/`--mode auto|dark|light`/`--harmony`/`--output`/`--dry-run`/`--apply`/`--json`, derivación OKLCH/APCA + `palette_m3.json` y `manifest.json` v2 atómicos validados; 57.5 ms en 2K `prog-prism`, 67.0 ms en 2K `glacial`, 212 ms en WebP gigante de 1.9 MB `evergreen` decode-bound; test determinista en `chameleon_and_doctor.rs`)*.
- [ ] **#73 `[P1]`** `AetherSync` — Respaldo Cifrado de Dotfiles en Git Privado (`Age`/`SSH`, `aetherctl sync push/pull`).
- [x] **#74 `[P1]`** Modo Showcase Automático (`aetherctl demo`) para `r/unixporn` y video.
- [x] **#76 `[P1]`** Gestor de Tipografías Curadas y Descarga de Nerd Fonts (`aetherctl font`).
- [ ] **#77 `[P1]`** Control de Brillo Real por Hardware DDC/CI para Monitores Externos en `ControlCenterPopover` y OSD.
- [x] **#80 `[P1]`** Scratchpads Temáticos y Ventana Picture-in-Picture Inteligente (Hyprland, Niri, Sway e i3).
- [x] **#82 `[P1]`** Modo Streamer / Presentador Seguro (privacidad en 1 clic: IPs, notificaciones, portapapeles, Guardia SSH, Docker).
- [x] **#84 `[P1]`** `aetherctl doctor --fix` (autoreparación guiada interactiva y atómica) *(verificado: `crates/aetherctl/src/doctor_fix.rs` manteniendo `aetherctl doctor` en solo lectura y añadiendo `--fix` con `--dry-run`, `--yes` y `--json` en espacio de usuario: directorios XDG, `onboarding.json` corrupto con respaldo `.aether.bak`, symlinks rotos `aether-*`, integraciones de apps pendientes con `.aether.bak`, miniaturas de portada y chequeo de unidades `systemd --user`; test idempotente en `tempdir` PASS)*.

### Pilar 12 — Ecosistema, Seguridad y Calidad Comunitaria
- [x] **#88 `[P1]`** `aether-icon-forge` — Generador de 60+ Iconos de Sistema por Tema desde `folder.svg.tpl`.
- [ ] **#91 `[P1]`** Integración Automática de Temas con Flatpak y Snap (overrides seguros `gtk-3.0`/`gtk-4.0` y cursores).
- [x] **#94 `[P1]`** Bot de Preview Visual Automático en Pull Requests de GitHub (collage OKLCH, APCA y peso verificado).
- [x] **#96 `[P1]`** Fuzzing (`cargo-fuzz`) y Pruebas de Mutación (`cargo-mutants`) sobre NDJSON, `manifest.json` y extractor `.tar.zst`.
- [x] **#97 `[P1]`** Compilación Reproducible y Atestación SLSA en Releases (GitHub Actions).
- [ ] **#99 `[P1]`** Kits de Diseño para Creadores (Figma/Krita/Aseprite: 4K, 1080p, sprites y cursores).

---

## Oleada 5 (v3.0) — Supernova: i3 X11 + Viralidad Total (`[P2]` + `#100`)

### Pilar 1 — Optimización Extrema
- [ ] **#7 `[P2]`** Compilación AOT QML (`qmlcachegen`) y Auditoría Automática de Wakeups (`0 FrameAnimation`, `0 wakeups/s` en reposo).

### Pilar 2 — Seguridad de Sesión
- [ ] **#13 `[P2]`** Período de Gracia (3–10 s) y Bloqueo por Proximidad Bluetooth/USB.

### Pilar 3 — Accesibilidad Visual
- [ ] **#19 `[P2]`** Perfiles de Accesibilidad Visual en `color.rs` (daltonismo Deuteranopía/Protanopía/Tritanopía, Alto Contraste APCA `|Lc| >= 90`, escala tipográfica 90–140 %).

### Pilar 4 — Aplicaciones Nativas Avanzadas
- [ ] **#22 `[P2]`** `AetherRecorder` — Grabador GPU (`VAAPI`/`NVENC`) y Creador de Live Wallpapers (MP4/WebP/WebM).
- [ ] **#23 `[P2]`** `AetherVault` — Perfiles de Workspace y Restauración en 1 clic (*Rust Dev*, *Gaming*, *Diseño*).

### Pilar 5 — Widgets Avanzados
- [ ] **#29 `[P2]`** Mascota Interactiva v2 (reacción contextual IPC: builds `exit 0`, Guardia SSH `root/prod`, modo Eco, música).
- [ ] **#30 `[P2]`** Sincronización Markdown/ICS en Notas (Obsidian/Logseq) y Calendario (`.ics`/CalDAV local).
- [ ] **#31 `[P2]`** Widget de Telemetría Avanzada (top 5 CPU/RAM con `SIGTERM`, I/O de disco y NVMe S.M.A.R.T. bajo demanda).
- [ ] **#33 `[P2]`** `AetherFetch` v2 — Escalado Pixel-Perfect, plantillas `user.toml` y respaldo Sixel / Unicode half-block.

### Pilar 6 — Gaming y Audio Temático
- [ ] **#35 `[P2]`** Telemetría FPS/Frametime (MangoHud/Gamescope), indicador HDR/VRR e inyección de paleta OKLCH a MangoHud.
- [ ] **#37 `[P2]`** Perfiles Acústicos Temáticos en `sound.rs` (PCM puro: chiptune 8-bit, campanas, madera zen, tubos analógicos, clicks).

### Pilar 7 — Motor Visual Avanzado
- [x] **#39 `[P2]`** Biblioteca de 6 Shaders QSB de Firma Zero-Idle (`crossfade_organic`, `radial_mist`, `prismatic_wipe`, `glacial_fracture`, `pixel_dissolve`, `eclipse_iris` en `shell/shaders/*.{frag,frag.qsb}`, compilados con `qsb --qt6`, doble buffer `ShaderEffect` lazy `~580 ms` con `0 FPS` en reposo, selector IPC + Hub + `aetherctl wallpaper transition`).
- [ ] **#40 `[P2]`** Motor de Automatización Solar Claro/Oscuro (astronomía local con `tokio::time::sleep_until`, cero polling).
- [ ] **#42 `[P2]`** `ThemeStudio` v2 — Multi-Acento (2–12 acentos), previsualización de cursor y prueba de lockscreen.
- [x] **#43 `[P2]`** Interpolación Perceptual OKLCH en Transiciones de Color (`interpolate_oklch` / `interpolate_rgb_oklch` en `crates/aether-core/src/color.rs` + `shell/bridge/OklchTransition.js` + `ThemeStore.qml` event-driven sin grises sRGB ni `FrameAnimation`).
- [ ] **#44 `[P2]`** Fondos Dinámicos por Franja Horaria (`dawn`/`day`/`dusk`/`night`) dentro del Mismo Tema.

### Pilar 8 — Portal Web
- [ ] **#48 `[P2]`** Portal Web Interactivo de los 50 Temas (`aether://` Store en GitHub Pages autogenerado desde `registry.json`).

### Pilar 9 — Soporte Multi-Compositor X11 (i3)
- [ ] **#53 `[P2]`** Backend i3 X11 (`i3.rs`) + Generador atómico de `i3/aether-theme.conf` y `picom.conf`.
- [ ] **#54 `[P2]`** Abstracción `DisplayBackend` (Wayland vs. X11) en `aetherd` (capturas, portapapeles, inhibidor, puntero).
- [ ] **#55 `[P2]`** Host Gráfico `aether-x11-shell` (Qt6/QML sobre `xcb` + átomos EWMH `_NET_WM_WINDOW_TYPE_DOCK` / `_NET_WM_STRUT_PARTIAL`).
- [ ] **#56 `[P2]`** Lockscreen Dual: `ext-session-lock-v1` + `i3lock-color` Aislado (`fail-safe < 500 ms` en X11).
- [ ] **#57 `[P2]`** Wallpaper Animado X11 Zero-Idle en ventana raíz EGL con `SmartPauseEngine`.

### Pilar 10 — Distribución Resiliente
- [ ] **#67 `[P2]`** Compresión Adaptativa AVIF/WebP y Deduplicación de Recursos (reducción hasta 35 % respetando anti Zip-Bomb).
- [ ] **#68 `[P2]`** Paquetes Offline / Air-Gapped (`aetherctl bundle export/import`).
- [ ] **#69 `[P2]`** Actualizaciones Delta de Temas (`aetherctl theme update` verificado por hash).
- [ ] **#70 `[P2]`** Espejos Multi-CDN con Conmutación Automática (GitHub Releases, Cloudflare R2 y espejos comunitarios).

### Pilar 11 — Factor BOOM Avanzado
- [ ] **#72 `[P2]`** Sincronización Hardware RGB (OpenRGB / QMK / Keyboard Backlight por evento IPC, cero polling).
- [ ] **#75 `[P2]`** Share-My-Rice (clonación de escritorio por código QR o enlace compacto).
- [ ] **#78 `[P2]`** Modo Enfoque Zen (Pomodoro + ruido marrón/lluvia PCM puro en `sound.rs`).
- [ ] **#79 `[P2]`** Perfiles de Tabletas Gráficas por App (Wacom/Huion/OpenTabletDriver para Krita/Blender/Inkscape).
- [ ] **#81 `[P2]`** Control de Energía Avanzado y Límite de Carga de Batería (80 % vía `sysfs` + perfiles TDP).
- [ ] **#83 `[P2]`** Traductor y Diccionario Técnico Local en `AetherPalette` (prefijo `tr:`).
- [ ] **#85 `[P2]`** Benchmark Comparativo Reproducible vs. GNOME/KDE/Waybar (RAM, CPU idle y latencia).

### Pilar 12 — Extensibilidad WASM y Lanzamiento Supernova
- [ ] **#86 `[P2]`** Sandbox de Plugins WebAssembly (`wasmtime`) para Widgets con aislamiento estricto y permisos declarativos.
- [ ] **#87 `[P2]`** API Local REST/WebSocket Opcional (solo `localhost` con token para Stream Deck / Home Assistant).
- [ ] **#89 `[P2]`** Editor Visual de Curvas Bézier y Resortes en `ThemeStudio` v3.
- [ ] **#90 `[P2]`** Soporte Multi-Usuario y Sesión Invitado Efímera (aislamiento por UID `SO_PEERCRED` y limpieza automática).
- [ ] **#92 `[P2]`** Modo Dinámico MPRIS Album-Art (coloración OKLCH por carátula musical).
- [ ] **#93 `[P2]`** Sistema Opcional PetXP para las 50 Mascotas (100 % local, desactivable).
- [ ] **#95 `[P2]`** Registros Comunitarios Múltiples Firmados con Ed25519.
- [ ] **#98 `[P2]`** Live ISO / Imagen VM Demo de Prueba en 2 Minutos (Arch/NixOS o script QEMU).
- [ ] **#100 `[P1]`** Estrategia de Lanzamiento Supernova (press kit técnico, tráiler 60s, vitrina de 50 temas, publicación coordinada `r/unixporn`, Hacker News y Discord).
