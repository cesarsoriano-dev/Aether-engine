<div align="center">

# Aether Engine

**Motor de escritorio Linux Zero-Idle y multi-compositor construido con Rust 2024, Qt6/QML (Quickshell) y GLSL 440.**

[English](./README.md) · **Español**

[![Rust](https://img.shields.io/badge/Rust-2024%20(1.85%2B)-orange?logo=rust)](./Cargo.toml)
[![Safety](https://img.shields.io/badge/unsafe__code-forbid-2B6E52)](./Cargo.toml)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](./Cargo.toml)
[![Tests](https://img.shields.io/badge/nextest-754%2F754%20passed-2B6E52)](#verificación-y-benchmarks)

</div>

---

**Aether Engine** reemplaza el típico conjunto frágil de scripts sueltos por un único demonio cohesivo (`aetherd`), una interfaz gráfica reactiva en Qt6/QML (`shell/`), un controlador CLI (`aetherctl`) y un formato declarativo de temas firmado criptográficamente.

Todo gira alrededor de una regla innegociable: **Zero-Idle**. Cero bucles `FrameAnimation`, cero temporizadores incondicionales en segundo plano, overlays cargados bajo demanda que liberan memoria al cerrarse y transiciones perceptuales **OKLCH / APCA** que garantizan buena lectura tanto en temas oscuros como claros.

## Puntos destacados

- **Arquitectura multi-compositor:** trait unificado `CompositorBackend` compatible con **Hyprland** (IPC Lua), **Niri** (KDL) y **Sway / SwayFX** (`i3-ipc`). Incluye un backend **i3 (X11)** y utilidades EWMH probados con tests unitarios (la autodetección de `I3Backend` en `aetherd` está pendiente de conectar).
- **Shell Qt6/QML Zero-Idle:** barra `Top`/`Left`/`Right` (3 estilos, nunca inferior), dock flotante, centro de notificaciones, 8 personalidades de lanzador, paleta de comandos (`Super+K`), portapapeles con pines y auto-expiración de secretos, gestor de archivos nativo (**AetherFiles**) con doble panel, papelera XDG, cuotas seguras en archivos comprimidos y arrastrar/soltar nativo `Drag.Automatic` (`text/uri-list`).
- **27 efectos GPU de superficie + 6 shaders de transición:** condensados en 3 shaders paramétricos GLSL 440 (`surface_craft`, `surface_elemental`, `surface_optical`) y 6 transiciones `.frag.qsb` precompiladas, con degradación automática a `glass_clean` en modo Eco/Juego.
- **Color perceptual y seguridad de supply-chain:** derivación automática de paletas **OKLCH** y contraste **APCA** (`|Lc| >= 75` texto base, `>= 60` sintaxis, `>= 90` alto contraste), caché multimedia **BLAKE3** LRU, paquetes firmados con **Ed25519** (cuota `50 MiB / 50 archivos`, cero symlinks), IPC por socket Unix validado con `SO_PEERCRED` (frames NDJSON `≤ 64 KiB`), manejo de secretos con `Zeroizing` / `RedactedSecret` y pantalla de bloqueo supervisada con failover `< 500 ms`.
- **Extras en Rust puro:** sonidos procedurales **PCM 44.1 kHz** y ambientes Zen, **AetherFetch v2** (Kitty / Sixel / half-block Unicode), brillo externo **DDC/CI**, perfiles **OpenTabletDriver / xsetwacom**, **PetXP** y curvas Bézier cúbicas / resortes analíticos en **ThemeStudio v3**.
- **i18n global con soporte RTL:** 15 idiomas (`ar`, `de`, `en`, `es-419`, `es-ES`, `fr`, `it`, `ja`, `ko`, `pl`, `pt`, `qu`, `ru`, `tr`, `zh-CN`) cargados bajo demanda con paridad alfabética exacta de **1,053 / 1,053** claves y espejado RTL en árabe.
- **Catálogo de temas:** 53 directorios bajo `themes/` (incluyendo temas Pixel Art con escalado *nearest-neighbor*).

> **Nota de transparencia:** `crates/aether-core/src/wasm_sandbox.rs` y `crates/aether-core/src/local_api.rs` proporcionan actualmente contratos y políticas probadas en dominio puro (todavía no hay runtime `wasmtime` ni servidor HTTP/WS enlazado en `aetherd`).

## Arquitectura

| Crate / Carpeta | Función |
| :--- | :--- |
| `crates/aether-protocol` | Protocolo IPC NDJSON (`MAX_IPC_FRAME_BYTES = 64 KiB`), esquemas de ajustes, SDK de widgets (`aether-ipc`) y `RedactedSecret`. |
| `crates/aether-core` | Dominio puro: matemática OKLCH/APCA, caché BLAKE3 LRU, firmas Ed25519, seguridad de archivos comprimidos, audio PCM y `AetherFetch`. |
| `crates/aether-compositor` | Implementaciones de `CompositorBackend` para Hyprland, Niri, Sway/SwayFX e i3 (X11). |
| `crates/aetherd` | Demonio asíncrono Tokio, servidor socket Unix con `SO_PEERCRED`, D-Bus (`zbus`), cambio de contraseña vía PTY, `SmartPauseEngine` y supervisor de lockscreen. |
| `crates/aetherctl` | CLI para compilar/firmar/auditar temas, benchmarks, `doctor --fix`, instalador selectivo TUI y control del escritorio. |
| `shell/` | UI Qt6/QML en Quickshell con sub-stores reactivos (`ThemeStore`, `WidgetsStore`, `SystemStore`, `OverlayStore`), `StateDiff.js`, shaders GLSL 440 y 15 archivos JSON de i18n. |
| `themes/` | 53 manifiestos Schema v2 y metadatos de temas. |
| `packaging/` y `systemd/` | Instalador en espacio de usuario (`aether-setup.sh`), recetas Arch/Fedora/openSUSE/NixOS, unidades `systemd --user` y plantillas de atajos. |

## Inicio rápido

```bash
git clone https://github.com/cesarsoriano-dev/Aether-engine.git
cd Aether-engine

# 1. Revisar entorno y dependencias (solo lectura, sin sudo)
./packaging/aether-setup.sh --check

# 2. Previsualizar pasos de instalación en espacio de usuario
./packaging/aether-setup.sh --dry-run

# 3. Instalar en ~/.local (genera respaldos .aether.bak de archivos existentes)
./packaging/aether-setup.sh --apply
```

Compilación manual desde fuentes (requiere Rust `1.85+` y Quickshell / Qt6):

```bash
cargo build --release --workspace
install -Dm755 target/release/aetherd target/release/aetherctl ~/.local/bin/
```

Para la guía completa de instalación, Flake NixOS y empaquetado, consulta [`docs/book/src/installation.md`](./docs/book/src/installation.md) y [`docs/packaging.md`](./docs/packaging.md).

## Comandos frecuentes

```bash
aetherctl status                          # Inspeccionar estado vivo del demonio (JSON)
aetherctl theme apply <theme-id>          # Cambiar de tema en vivo con transición OKLCH
aetherctl theme validate themes/<id>/manifest.json
aetherctl theme audit themes/<id>         # Schema v2, cuotas, 0 symlinks, APCA y shaders
aetherctl theme select                    # Instalador selectivo interactivo (TUI)
aetherctl doctor --fix --dry-run          # Diagnosticar y previsualizar reparaciones atómicas
aetherctl files open                      # Abrir ventana nativa de AetherFiles
aetherctl settings toggle                 # Abrir/cerrar Aether Settings Hub
aetherctl bench --offline --report json --shell-dir shell --check-budgets
```

## Verificación y benchmarks

Verificado sobre `main` (Rust 2024, `unsafe_code = "forbid"`, cero `unwrap()`/`expect()`/`panic!` en producción):

| Verificación | Resultado | Presupuesto |
| :--- | :--- | :--- |
| `cargo fmt --check` | **PASS** | 0 diffs |
| `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** | 0 warnings |
| `cargo nextest run --workspace --no-fail-fast` | **754 / 754 pasaron** (`0.987 s`) | 100 % verde |
| Auditoría estática Zero-Idle (`131` QML) | **0 `FrameAnimation`, 0 timers incondicionales, `0.0 wakeups/s`** | `0.0 wakeups/s` |
| Decodificación fría 4K + derivación OKLCH | **`11.014 ms`** | `≤ 80.0 ms` |
| Hit caché caliente BLAKE3 | **`0.00507 ms` (`5.07 µs`)** | `≤ 15.0 ms` |
| Failover simulado de lockscreen | **`0.030 ms` (`30.06 µs`)** | `≤ 500.0 ms` |

## Documentación

- **Libro (`mdBook`):** [`docs/book/src/SUMMARY.md`](./docs/book/src/SUMMARY.md)
- **Kit para creadores de temas (Figma / Krita / Aseprite):** [English](./docs/creator-kit/README.md) · [Español](./docs/creator-kit/README.es.md)
- **Efectos GPU de barra y superficies:** [`docs/bar-effects.md`](./docs/bar-effects.md)
- **Personalidades del Launcher:** [`docs/launcher-personalities.md`](./docs/launcher-personalities.md)
- **Ventanas y multitarea:** [`docs/window-multitasking.md`](./docs/window-multitasking.md)
- **SDK IPC de widgets (`aether-ipc`):** [`docs/aether-ipc-sdk.md`](./docs/aether-ipc-sdk.md)
- **Benchmarks:** [`docs/benchmarks.md`](./docs/benchmarks.md)

## Licencia

Licencia dual **MIT OR Apache-2.0** (ver [`Cargo.toml`](./Cargo.toml)).
