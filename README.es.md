<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/banner-dark.jpg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/banner-light.png">
    <img alt="Aether Engine" src="docs/assets/banner-dark.jpg" width="880">
  </picture>

  <p>
    <strong>Un motor de escritorio Linux cohesivo y Zero-Idle, construido con Rust 2024, Qt6/QML (Quickshell) y GLSL 440.</strong>
  </p>

  <p>
    <a href="README.md">English</a> ·
    <a href="README.es.md"><strong>Español</strong></a>
  </p>

  <p>
    <img src="https://img.shields.io/badge/Rust-2024%20Edition-orange?style=flat-square&logo=rust" alt="Rust 2024">
    <img src="https://img.shields.io/badge/UI-Qt6%2FQML%20(Quickshell)-41CD52?style=flat-square&logo=qt" alt="Qt6/QML">
    <img src="https://img.shields.io/badge/Idle-0.0%20wakeups%2Fs-00C853?style=flat-square" alt="Zero-Idle">
    <img src="https://img.shields.io/badge/unsafe__code-forbid-0284C7?style=flat-square" alt="Sin Unsafe">
    <img src="https://img.shields.io/badge/tests-754%2F754%20passing-10B981?style=flat-square" alt="Tests en verde">
    <img src="https://img.shields.io/badge/themes-53%20curated-8B5CF6?style=flat-square" alt="53 Temas">
    <img src="https://img.shields.io/badge/i18n-15%20languages%20%2B%20RTL-EC4899?style=flat-square" alt="15 Idiomas + RTL">
    <img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-3B82F6?style=flat-square" alt="Licencia">
  </p>
</div>

<!-- SHOWCASE PRINCIPAL: Cuando tengas tu clip .mp4 de 10-15s o captura 16:9 dark/light, descomenta y reemplaza la URL.
<br>
<div align="center">
  <img src="https://github.com/user-attachments/assets/REPLACE_WITH_HERO_SHOWCASE" alt="Aether Engine Desktop Showcase" width="900">
  <br>
  <sub><em>Cambio de tema en vivo con transiciones perceptuales OKLCH, shaders GLSL 440 en la barra y sincronización instantánea de cursor y apps.</em></sub>
</div>
-->

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Por qué existe Aether Engine

Si alguna vez has armado un escritorio Wayland moderno en Linux, ya conoces la historia: pegar una barra por aquí, un lanzador por allá, un demonio de notificaciones, otra herramienta para el fondo, un script frágil para teñir la terminal y una pantalla de bloqueo que cruzas los dedos para que no se congele. En las capturas se ve increíble… hasta que el ventilador del portátil despega mientras lees un PDF, o una actualización rompe tres scripts a la vez.

**Aether Engine** propone otro camino. En lugar de una pila suelta de *dotfiles*, es una **plataforma de escritorio unificada y guiada por eventos**:

- Un demonio ligero en Rust (**`aetherd`**) es dueño del estado, valida los temas, calcula colores legibles y habla directamente con tu compositor.
- Un shell reactivo en Qt6/QML (**`Quickshell`**) redibuja únicamente lo que cambia —y se queda en absoluto silencio cuando no interactúas con él.
- Un CLI (**`aetherctl`**) te da a ti, a tus atajos y a tus scripts control total sobre el mismo socket Unix endurecido.

<br>

<div align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/benchmarks-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="docs/assets/benchmarks-light.svg">
    <img src="docs/assets/benchmarks-dark.svg" alt="Gráfico de benchmarks verificados de Aether Engine" width="900">
  </picture>
</div>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Qué lo hace diferente

- **Disciplina Zero-Idle real (`0.0 wakeups/s`)** — Auditado estáticamente en los `131` archivos QML: **0 bucles `FrameAnimation`** y **0 temporizadores incondicionales**. Los overlays pesados (*Settings Hub, Launcher, Palette, Files*) se montan con `Loader` asíncrono y liberan memoria al cerrarse. La automatización solar claro/oscuro duerme hasta el amanecer o atardecer astronómico exacto mediante `tokio::time::sleep_until`.
- **Motor perceptual de color (`OKLCH` + `APCA`)** — Sin grises apagados de sRGB durante las transiciones. Las paletas se derivan en OKLCH y se validan con contraste APCA (`|Lc| ≥ 75` texto base, `≥ 60` sintaxis, `≥ 90` alto contraste), incluyendo perfiles de accesibilidad visual (*Deuteranopía, Protanopía, Tritanopía*).
- **3 shaders paramétricos GLSL 440 = 27 materiales de barra y dock** — Precompilados a `.frag.qsb` para Qt6 RHI: vidrio esmerilado, prisma, *kintsugi*, aurora, cáusticas de océano, lluvia, CRT, *pixel dither* y más —degradándose automáticamente a vidrio limpio en modo Eco o GameMode.
- **8 personalidades de Launcher (`Super + A`) y paleta universal (`Super + K`)** — Alterna al instante entre *Classic, Spotlight, Categories, Dock, SmartList, Carousel, Compact* y *Modular*. La paleta incluye calculadora recursiva segura (sin `eval()`), conversor HEX/RGB/HSL/OKLCH en vivo, diccionario técnico local `tr:` y salto rápido `@` a ventanas, escritorios y temas.
- **Suite diaria integrada** — Gestor de archivos nativo de doble panel (**AetherFiles**) con Undo/Redo de 50 pasos, papelera XDG, cuotas seguras en archivos comprimidos y arrastrar/soltar nativo `Drag.Automatic` (`text/uri-list`); sonidos **PCM 44.1 kHz** en Rust puro y modo Zen Focus (ruido marrón/lluvia + Pomodoro, sin archivos WAV pesados); grabador GPU (`NVENC`/`VAAPI`); **AetherFetch v2** (Kitty / Sixel / half-block Unicode); brillo externo **DDC/CI**; perfiles de tabletas gráficas; y **15 idiomas** (`1,053` claves cada uno) con espejado **RTL** completo para árabe.
- **Seguridad en profundidad** — `unsafe_code = "forbid"` en `111,381` líneas de Rust, `0` `unwrap()`/`expect()`/`panic!` en producción, socket Unix verificado por UID con `SO_PEERCRED` (límite `64 KiB` NDJSON), secretos en `Zeroizing` / `RedactedSecret`, cambio de contraseña en 2 pasos PAM + PTY (token de un solo uso de `120 s`), paquetes firmados con **Ed25519** y lockscreen aislado supervisado con fail-safe `< 500 ms` (`0.030 ms` simulado).

<!-- GALERÍA: Descomenta y reemplaza estas 4 URLs con tus capturas reales cuando quieras.
<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Galería

| Shaders de Barra y Widgets | Launcher (8 Personalidades) |
| :---: | :---: |
| <img src="https://github.com/user-attachments/assets/REPLACE_BAR_WIDGETS" width="430" alt="Shaders de barra y widgets"> | <img src="https://github.com/user-attachments/assets/REPLACE_LAUNCHER" width="430" alt="Personalidades del Launcher"> |
| **AetherFiles (Doble Panel y DnD Nativo)** | **AetherFetch v2 y Mascotas** |
| <img src="https://github.com/user-attachments/assets/REPLACE_FILES" width="430" alt="AetherFiles"> | <img src="https://github.com/user-attachments/assets/REPLACE_FETCH_PETS" width="430" alt="AetherFetch v2 y Mascotas"> |
-->

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Arquitectura y soporte de compositores

```mermaid
flowchart LR
  classDef client fill:#0284c7,stroke:#38bdf8,stroke-width:2px,color:#ffffff
  classDef socket fill:#10b981,stroke:#6ee7b7,stroke-width:2px,color:#ffffff
  classDef daemon fill:#7c3aed,stroke:#c4b5fd,stroke-width:2px,color:#ffffff
  classDef core fill:#db2777,stroke:#f9a8d4,stroke-width:2px,color:#ffffff
  classDef comp fill:#d97706,stroke:#fcd34d,stroke-width:2px,color:#ffffff
  classDef target fill:#0f172a,stroke:#38bdf8,stroke-width:1.5px,color:#f8fafc
  classDef pending fill:#1e293b,stroke:#f59e0b,stroke-width:1.5px,stroke-dasharray: 5 5,color:#fde68a

  CLI["aetherctl (CLI)"]:::client
  SDK["aether-ipc SDK"]:::client
  UI["Quickshell (Qt6/QML)\n4 sub-stores + StateDiff.js"]:::client

  SOCK(("Socket Unix\n0600 · SO_PEERCRED\nNDJSON ≤ 64 KiB")):::socket

  DAEMON["aetherd (Tokio)\nestado · zbus · PTY\nSmartPauseEngine"]:::daemon
  CORE["aether-core (puro)\nOKLCH/APCA · BLAKE3\nEd25519 · audio PCM"]:::core
  COMP["aether-compositor\nCompositorBackend"]:::comp

  HYPR["Hyprland (Lua / IPC)"]:::target
  NIRI["Niri (KDL / socket)"]:::target
  SWAY["Sway / SwayFX (i3-ipc)"]:::target
  I3["i3 X11 (backend listo)"]:::pending

  CLI <--> SOCK
  SDK <--> SOCK
  UI <--> SOCK
  SOCK <--> DAEMON
  DAEMON --> CORE
  DAEMON --> COMP
  COMP --> HYPR
  COMP --> NIRI
  COMP --> SWAY
  COMP -.-> I3
```

| Compositor | Servidor | Estado | Integración |
| :--- | :--- | :--- | :--- |
| **Hyprland** | Wayland | **Soportado (Principal)** | Sockets Lua/IPC nativos, despacho por lotes y `layer-shell` de Quickshell |
| **Niri** | Wayland | **Soportado** | IPC `$NIRI_SOCKET` + fragmento aislado `niri_aether.kdl` |
| **Sway / SwayFX** | Wayland | **Soportado** | Protocolo binario `i3-ipc` compartido |
| **i3** | X11 | **Backend listo** | `I3Backend` implementado y probado en `aether-compositor`; autodetección en `aetherd` pendiente |

<details>
<summary><strong>Explorar los 5 crates de Rust y métricas verificadas de auditoría</strong></summary>

<br>

| Crate / Área | Archivos | Líneas | Responsabilidad |
| :--- | :---: | :---: | :--- |
| `crates/aether-protocol` | 37 | 10,704 | Contratos IPC NDJSON, esquema `manifest.json` v2, ajustes, SDK `aether-ipc` |
| `crates/aether-core` | 91 | 46,776 | Dominio puro: color OKLCH/APCA, caché BLAKE3 LRU, Ed25519, audio PCM, archivos |
| `crates/aether-compositor` | 11 | 6,559 | Trait `CompositorBackend` para Hyprland, Niri, Sway/SwayFX e i3 |
| `crates/aetherd` | 89 | 33,652 | Demonio asíncrono Tokio, gestor de estado, D-Bus (`zbus`), PTY, supervisor de lockscreen |
| `crates/aetherctl` | 40 | 13,690 | CLI, validador/empaquetador de temas, suite de benchmarks offline, `doctor --fix`, TUI |
| `shell/` (QML + JS + GLSL) | 151 | 64,612 | UI Quickshell, 4 sub-stores reactivos + `StateDiff.js`, 9 shaders GLSL 440 |

> [!NOTE]
> **Nota de honestidad:** `crates/aether-core/src/wasm_sandbox.rs` (sandbox de plugins) y `crates/aether-core/src/local_api.rs` (API REST/WS local) están implementados y probados como contratos puros de dominio; todavía no hay runtime `wasmtime` ni servidor HTTP/WS enlazado en `aetherd`.

</details>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Instalación

Aether Engine está diseñado para ser **no destructivo y reversible**. Nunca ejecuta `sudo`, respalda con `.aether.bak` cualquier configuración existente que toque y te permite restaurar el estado generado en cualquier momento con `aetherctl restore`.

### 1. Requisitos previos

- **Rust** `1.85+` (Edición 2024)
- **Qt 6** + **Quickshell** (`quickshell`, `qsb`)
- **Compositor Wayland:** Hyprland, Niri o Sway/SwayFX
- **Herramientas opcionales:** `wpctl`, `brightnessctl`, `cava`, `grim`, `slurp`, `wl-copy`, `ddcutil`, `hyprcursor-util`

### 2. Clonar e instalar en espacio de usuario (Recomendado)

```bash
git clone https://github.com/cesarsoriano-dev/Aether-engine.git
cd Aether-engine

# 1. Revisar distro, dependencias y estado Wayland (solo lectura)
./packaging/aether-setup.sh --check

# 2. Previsualizar cada paso de compilación, copia, respaldo y systemd
./packaging/aether-setup.sh --dry-run

# 3. Compilar e instalar en ~/.local (crea respaldos .aether.bak automáticamente)
./packaging/aether-setup.sh --apply
```

O compila e instala los binarios manualmente:

```bash
cargo build --release --workspace
install -Dm755 target/release/aetherd target/release/aetherctl ~/.local/bin/
```

### 3. Verificar y arrancar

```bash
# Verificar salud del demonio, Qt6/Quickshell y compositor (añade --fix --dry-run para previsualizar)
aetherctl doctor

# Aplicar un tema y probar AetherFetch v2 en tu terminal
aetherctl theme apply evergreen && aetherctl fetch

# Ejecutar la suite offline de benchmarks y Zero-Idle
aetherctl bench --offline --report json --shell-dir shell --check-budgets
```

<details>
<summary><strong>Flake NixOS, empaquetado Arch/Fedora/openSUSE y rollback seguro</strong></summary>

<br>

- **NixOS / Home Manager:** Incluye `flake.nix` en raíz y `packaging/nixos/home-manager-module.nix`.
- **Arch / Fedora / openSUSE:** Plantillas bajo `packaging/arch/PKGBUILD`, `packaging/fedora/aether-engine.spec` y `packaging/opensuse/aether-engine.spec`.
- **Rollback seguro:**
  ```bash
  # Restaurar atómicamente el estado generado desde un snapshot previo
  aetherctl restore

  # Revertir una integración de app específica (conserva tu .aether.bak original)
  aetherctl apps rollback <target>
  ```

</details>

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Crea tu propio tema

A Aether Engine solo le importan los archivos finales dentro de tu carpeta de tema: usa el flujo creativo que prefieras, **sin necesidad de saber Rust**.

```text
themes/mi-tema/
├── manifest.json          # Obligatorio: ID en kebab-case, semillas de paleta, shader y metadatos (Schema v2)
├── preview.webp           # Obligatorio: portada 1600×900
├── wallpapers/            # Obligatorio: fondos estáticos 2560×1440 / 4K (.webp / .jpg)
├── animated/              # Opcional: loops animados (1080p30 VP9 .webm)
├── cursor/                # Opcional: Hyprcursor (.hlc) + fallback XCursor
├── fetch/                 # Opcional: mascota de terminal (400×400 .webp transparente)
├── pets/                  # Opcional: mascota animada de escritorio (≤ 384×512 .webp transparente)
└── icons/                 # Opcional: plantilla folder.svg.tpl (genera 64 iconos SVG)
```

### Las únicas 4 reglas a tener en cuenta

1. **Cuotas (anti Zip-Bomb):** mantén tu tema bajo **50 MiB descomprimidos** y **50 archivos**, con **cero symlinks**.
2. **Colores legibles:** el texto base debe pasar **APCA `|Lc| ≥ 75`** (`≥ 60` en sintaxis); `aetherctl` lo valida automáticamente por ti.
3. **Exportación limpia:** exporta fondos estáticos en `2560×1440` o `3840×2160`, y usa escalado *nearest-neighbor* (`-filter Point` / `:flags=neighbor`) si tu tema es pixel art.
4. **Plantillas opcionales:** si quieres guías de zonas seguras para barra, dock, widgets o hotspots de cursor, toma los SVG y `manifest.template.json` en [`docs/creator-kit/`](./docs/creator-kit/README.es.md).

```bash
# 1. Validar esquema, cuotas y contraste APCA
aetherctl validate themes/mi-tema/manifest.json
aetherctl theme audit themes/mi-tema

# 2. Empaquetar en .aether.tar.zst (+ SHA-256)
aetherctl theme build themes/mi-tema

# 3. Probarlo en vivo en tu escritorio
aetherctl theme apply mi-tema
```

<p align="center">
  <img src="docs/assets/divider.png" width="100%" alt="">
</p>

## Documentación y contribución

- **Documentación (`mdBook`):** [`docs/book/src/SUMMARY.md`](./docs/book/src/SUMMARY.md)
- **Kit para creadores de temas:** [English](./docs/creator-kit/README.md) · [Español](./docs/creator-kit/README.es.md)
- **Guías técnicas:** [Efectos de barra](./docs/bar-effects.md) · [Personalidades del Launcher](./docs/launcher-personalities.md) · [Ventanas y multitarea](./docs/window-multitasking.md) · [SDK IPC (`aether-ipc`)](./docs/aether-ipc-sdk.md) · [Benchmarks](./docs/benchmarks.md) · [Empaquetado](./docs/packaging.md)
- **Antes de abrir un PR, ejecuta:**
  ```bash
  cargo fmt --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo nextest run --workspace --no-fail-fast
  ```

<br>

<div align="center">
  <img src="docs/assets/icon.png" width="56" alt="Icono de Aether Engine">
  <p><strong>Construido con obsesión por el detalle, el silencio y la velocidad.</strong></p>
  <p><sub>Licencia dual MIT OR Apache-2.0 · Si Aether Engine inspiró tu escritorio, considera dejar una ⭐ en GitHub.</sub></p>
</div>
