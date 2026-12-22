# Introducción y Arquitectura

**Aether Engine** es un motor de escritorio Wayland reactivo y **Zero-Idle** escrito en **Rust 2024** (`aetherd` + `aetherctl`) con una capa visual nativa en **Qt6/QML sobre Quickshell** para **Hyprland** y **Niri**.

## Principios de diseño

- **Zero-Idle absoluto:** `0 FPS` y `0.0 %` de carga GPU en reposo. Las transiciones de wallpaper (`~580 ms`), la interpolación perceptual OKLCH y los overlays pesados (`AetherSettingsHub`, `AetherWelcome`, catálogo selectivo) operan bajo `Loader { asynchronous: true }` y liberan recursos al cerrarse (`releaseResources() + gc()`).
- **Seguridad sin compromisos:** `#![forbid(unsafe_code)]` en todo el workspace Rust, cero `unwrap()`/`expect()`/`panic!` en producción, escrituras atómicas (`tmp + fsync + rename`), límite estricto de `64 KiB` por frame IPC NDJSON con autenticación `SO_PEERCRED` y lockscreen aislado en subproceso dedicado con `zeroize` en memoria PAM.
- **Color perceptual y contraste garantizado:** motor OKLCH + APCA (`aether-core::color`) que deriva paletas armónicas con contraste legible en modo oscuro y claro para los **50 temas oficiales**.

## Arquitectura del workspace

```text
crates/
  aether-protocol/    Contratos tipados (manifest v2, IPC NDJSON 64 KiB, BarSurfaceSpec, settings)
  aether-core/        Color OKLCH/APCA, caché BLAKE3 LRU, supply-chain Ed25519, downloader, catálogo
  aether-compositor/  Backends Hyprland y Niri (con suite compartida de contrato)
  aetherd/            Daemon asíncrono Tokio (estado, IPC, lockscreen supervisor, audio/clima)
  aetherctl/          CLI nativa, TUI selectivo, fetcher HTTP Range, bench --report y auditoría
shell/
  shell.qml           Entrada principal de Quickshell
  bridge/             AetherBridge + 4 sub-stores reactivos + AetherI18n (8 idiomas bajo demanda)
  hub/                AetherSettingsHub modular (7 pestañas lazy + HubThemeCatalogSection)
  lockscreen/         Subproceso aislado ext-session-lock-v1 + FailSafeLockscreen (< 500 ms)
  shaders/            6 shaders de transición de wallpaper + 3 shaders paramétricos de superficie
  welcome/            AetherWelcome efímero de primer arranque (0 MB al cerrarse)
```

## Requisitos del entorno

### Obligatorios

- **Linux Wayland** con **Hyprland** (`hyprctl`) o **Niri** (`niri`).
- **Rust >= 1.85** (`cargo`, `rustc`, edición 2024).
- **Quickshell** con **Qt6** (`qt6-declarative`, `qt6-shadertools` con `/usr/lib/qt6/bin/qsb`).

### Opcionales recomendados

- **Multimedia y fondos animados:** `qt6-multimedia`, `qt6-multimedia-ffmpeg`, `ffmpeg`.
- **Herramientas de escritorio y temas:** `magick` (ImageMagick), `hyprcursor-util`, `rsvg-convert`, `grim`, `slurp`, `wl-copy`, `wpctl`, `brightnessctl`, `cava`.
- **Distribución remota:** `rclone`, `gh` (GitHub CLI) y `curl` (HTTPS Range).

Para comenzar a instalar en tu distribución sin permisos destructivos de administrador, continúa con [Instalación Universal y NixOS](./installation.md).
