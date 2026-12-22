# Seguridad, Zero-Idle y Benchmarks

## 1. Endurecimiento del daemon y protocolo IPC

- **`unsafe_code = "forbid"`** en `Cargo.toml` y denegación estricta de `unwrap()`, `expect()` y `panic!` en todo el workspace.
- **Socket Unix autenticado (`SO_PEERCRED`):** solo procesos del mismo `UID` pueden enviar comandos a `aether.sock`.
- **Límite de frame NDJSON (`64 KiB`):** protege `aetherd` frente a agotamiento de memoria por tramas malformadas.
- **Escrituras atómicas (`tmp + fsync + rename`):** estado activo, configuración, `registry.json` y archivos `.part.meta.json` nunca quedan truncados ante un corte abrupto.

## 2. Lockscreen aislado (`ext-session-lock-v1`)

- El lockscreen corre en un subproceso independiente supervisado por `LockscreenSupervisor` (`crates/aetherd/src/lockscreen/`), manteniendo `0 MB` en `aether-shell.service` mientras la sesión está desbloqueada.
- Las contraseñas viven únicamente en `PamSecretBuffer` (`Zeroizing<Vec<u8>>` con `Debug` redactado) sin cruzar jamás IPC ni logs, con backoff progresivo `[0, 0, 2, 5, 10, 30] s`.
- El archivo de estado del lockscreen (`0600`) nunca serializa contenido privado de notificaciones (solo contador numérico).
- Watchdog con `ChildKillGuard` y failover automático a `FailSafeLockscreen.qml` en `< 500 ms`.

## 3. Auditoría Zero-Idle y presupuestos de rendimiento (`aetherctl bench`)

El gate determinista de CI verifica automáticamente:

| Métrica | Presupuesto |
| :--- | :--- |
| Escáner estático QML (`FrameAnimation`) | `0` archivos |
| Timers incondicionales activos en reposo | `0` archivos |
| Ruta caliente de caché BLAKE3 LRU | `< 15 ms` |
| Decodificación fría 4K + derivación OKLCH/APCA | `< 80 ms` |
| Latencia IPC hot-path p99 (con daemon activo) | `< 15 ms` |
| Failover de watchdog del lockscreen | `< 500 ms` |

Ejecución local reproducible:

```bash
aetherctl bench --offline --report markdown --shell-dir shell --check-budgets
```

## 4. Documentación viva del proyecto

- Plan Maestro y estado real de las 100 mejoras: [`docs/roadmap.md`](../../roadmap.md).
- Backlog técnico operativo: [`docs/backlog.md`](../../backlog.md).
- Motor de efectos de superficie GPU: [`docs/bar-effects.md`](../../bar-effects.md).
