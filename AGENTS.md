# AGENTS.md — Aether Engine v2.1

Reglas operativas, arquitectura base y estándares de calidad para **Aether Engine v2.1**. Este documento es la fuente de verdad para cualquier agente o desarrollador que trabaje en el repositorio.

---

## 1. Propósito y Stack Tecnológico

**Aether Engine v2.1** es un motor de tematización dinámica, gestión de estado visual y shell de escritorio reactivo para **Linux / Wayland**, diseñado bajo principios de cero desperdicio en reposo (**Zero-Idle**), seguridad por diseño y modularidad estricta.

- **Daemon (`aetherd`):** Escrito en Rust sobre `tokio` (asíncrono orientado a eventos) con integración `systemd` (`sd-notify` y watchdog).
- **CLI (`aetherctl`):** Herramienta de control, diagnóstico y utilidades en Rust.
- **Workspace modular en Rust:** `aether-protocol`, `aether-core` y `aether-compositor`.
- **Frontend (`shell/`):** Interfaz Zero-Idle en **Quickshell (`Qt6/QML`)** sobre Wayland, con soporte nativo para **Hyprland** y **Niri**.

---

## 2. Estructura Objetivo del Repositorio

```text
aether-engine/
├── AGENTS.md                   # Reglas inmutables, prohibiciones y comandos de calidad
├── Cargo.toml                  # Workspace maestro y perfiles release optimizados
├── deny.toml                   # Auditoría de licencias y vulnerabilidades con cargo-deny
├── crates/
│   ├── aether-protocol/        # Solo tipos: newtypes, IPC NDJSON, manifest.json v2, thiserror
│   ├── aether-core/            # Lógica pura: OKLCH/APCA, minijinja, reglas, tests insta/proptest
│   ├── aether-compositor/      # trait CompositorBackend con hyprland.rs y niri.rs
│   ├── aetherd/                # Binario daemon: tokio, sockets Unix, D-Bus, sd-notify, watchdog
│   └── aetherctl/              # Binario CLI: fetch GIF/WebP, doctor, bench, watch, restore
├── shell/                      # Frontend Quickshell en Qt6/QML + lockscreen aislado + shaders .qsb
└── themes/                     # Temas oficiales de referencia y manifest.schema.json
```

### Responsabilidades por módulo
- `aether-protocol`: Cero lógica de negocio ni I/O. Define exclusivamente contratos de datos, newtypes validados, mensajes IPC en formato NDJSON, esquema `manifest.json` v2 y errores tipados con `thiserror`.
- `aether-core`: Lógica pura y determinista sin dependencias de sistema ni compositor. Cálculo de color perceptual (**OKLCH**) y contraste (**APCA**), renderizado de plantillas con `minijinja`, motor de reglas y pruebas de snapshot (`insta`) y propiedades (`proptest`).
- `aether-compositor`: Abstracción de compositores Wayland mediante `trait CompositorBackend`, implementado en `hyprland.rs` y `niri.rs`.
- `aetherd`: Orquestador residente. Gestiona el socket Unix IPC, señales D-Bus, ciclo de vida `sd-notify`/watchdog y aplicación atómica de estado.
- `aetherctl`: Cliente CLI para operaciones de usuario y mantenimiento (`fetch` GIF/WebP, `doctor`, `bench`, `watch`, `restore`).
- `shell/`: Componentes Quickshell en Qt6/QML, lockscreen aislado y shaders precompilados.
- `themes/`: Colección de temas oficiales de referencia y esquema JSON (`manifest.schema.json`).

---

## 3. Prohibiciones Estrictas (No Negociables)

1. **Cero `unwrap()` ni `expect()` en `aetherd`:**
   - El crate `aetherd` debe declarar `#![deny(clippy::unwrap_used, clippy::expect_used)]`.
   - Todo error en tiempo de ejecución debe propagarse o manejarse explícitamente sin provocar `panic!`.
2. **Cero polling en reposo:**
   - Prohibidos los bucles con `sleep`, intervalos periódicos o sondeos activos cuando el sistema está en reposo. Toda reacción debe ser dirigida por eventos (sockets, D-Bus, watchers del kernel o eventos Wayland).
3. **0 FPS / 0.0% GPU en reposo en Quickshell:**
   - En estado idle, `shell/` no debe mantener timers activos, animaciones continuas, `FrameAnimation` ni repintados innecesarios. El consumo de GPU en reposo debe mantenerse en 0 FPS y 0.0%.

---

## 4. Rutas XDG, Seguridad y Atomicidad

- **Cumplimiento estricto de XDG Base Directory:**
  - Configuración: `$XDG_CONFIG_HOME/aether/`
  - Estado persistente: `$XDG_STATE_HOME/aether/`
  - Caché direccionada por contenido (**BLAKE3**): `$XDG_CACHE_HOME/aether/`
  - Socket Unix IPC: `$XDG_RUNTIME_DIR/aether/aether.sock` con verificación de credenciales del peer mediante `SO_PEERCRED`.
- **Escrituras atómicas:**
  - Toda escritura de configuración, estado o artefacto generado debe realizarse mediante archivo temporal en el mismo sistema de archivos seguido de `rename` atómico (`tmp` + `rename`). Nunca truncar ni sobrescribir archivos destino directamente.
- **Lockscreen aislado y fail-safe:**
  - Implementado sobre el protocolo Wayland `ext-session-lock-v1` en proceso/contexto aislado.
  - Respaldo fail-safe con tiempo de respuesta **< 500 ms** ante fallos del frontend principal.
  - Limpieza explícita de secretos y credenciales en memoria usando `zeroize`.
- **Shaders auditables:**
  - Todos los shaders utilizados en `shell/` deben compilarse a formato binario `.qsb` a partir de fuentes `.frag` versionadas y auditables en el repositorio.

---

## 5. Bucle Obligatorio de Calidad

Antes de dar por válida cualquier modificación en Rust o QML, debe ejecutarse y aprobarse sin advertencias el siguiente bucle de verificación:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo nextest run
cargo deny check
qmllint shell/**/*.qml
```

- `cargo nextest run` debe cubrir las suites unitarias, de snapshot (`insta`) y basadas en propiedades (`proptest`).
- `cargo deny check` audita licencias, fuentes y vulnerabilidades declaradas en `deny.toml`.
- `qmllint` valida la sintaxis, tipos y buenas prácticas de todos los archivos Qt6/QML en `shell/`.

---

## 6. Estándares de Clean Code (Obligatorios)

Se mantiene la arquitectura de **módulos cohesivos de 200–400 líneas por Vertical Slice** aplicando las siguientes reglas verificadas por `rustfmt.toml` y `clippy`:

- **Diseño y objetos:**
  - Usar *Value Objects* / newtypes en lugar de primitivos sueltos (`OklchColor`, `ApcaContrast`, `ThemeId`, `SafeRelativePath`).
  - Preferir polimorfismo mediante `trait` (`CompositorBackend`, `ImageDecoder`) antes que cadenas extensas de `if/else` o `match`.
  - Inyección de dependencias explícita, respeto a la **Ley de Demeter** y separación estricta entre lógica pura/determinista y código concurrente/multi-hilo.
- **Funciones y nombres:**
  - Funciones pequeñas con una sola responsabilidad; **cero argumentos bandera (`bool` flags)** — dividir en funciones explícitas o tipos de dominio.
  - Sin efectos secundarios ocultos; condiciones positivas; condiciones de borde encapsuladas en un solo lugar.
  - Constantes con nombre en lugar de números mágicos, variables explicativas y nombres pronunciables y buscables sin prefijos de tipo.
- **Estructura y comentarios:**
  - Separación vertical de conceptos, variables declaradas cerca de su uso y **regla de descenso** (funciones invocadas debajo de quien las llama).
  - Líneas cortas (**máx. 100 columnas**, forzado por `rustfmt.toml`), sin alineación horizontal artificial y sin código comentado.
  - Comentarios únicamente para explicar *intención* o advertir consecuencias; nunca ruido redundante.
- **Tests:**
  - Independientes, rápidos, repetibles, legibles y con **una sola aserción lógica por prueba**.

---

## 7. Flujo Híbrido de Ingeniería y Uso de MCPs

El desarrollo combina **ingeniería crítica manual** (invariantes de seguridad, protocolo IPC, `ext-session-lock-v1`, gestión de memoria/credenciales y diseño de traits) con **aceleración asistida por IA** para implementación modular, pruebas y documentación.

### Servidores MCP integrados en el flujo
- **Serena:** Navegación y refactorización semántica basada en símbolos (LSP) para Rust y QML. Priorizar sus herramientas simbólicas frente a lecturas/ediciones planas de archivos grandes.
- **Memory:** Grafo de conocimiento persistente para registrar decisiones arquitectónicas, invariantes y estado del proyecto entre sesiones.
- **Context7:** Consulta de documentación actualizada de crates de Rust (`tokio`, `minijinja`, `thiserror`, `insta`, `proptest`, `zeroize`, etc.) y APIs de Qt6/QML/Quickshell.
- **Fetch:** Obtención puntual de especificaciones técnicas, esquemas o documentación web oficial.
- **GitHub:** Gestión de ramas, issues, pull requests y revisión de cambios en el repositorio remoto.
