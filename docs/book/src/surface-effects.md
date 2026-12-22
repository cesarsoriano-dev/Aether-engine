# Motor Universal de Efectos de Superficie GPU

`Bar.qml` y `AetherDock.qml` se renderizan nativamente en **Qt6/QML con 3 shaders paramétricos GLSL 440** compilados con `qsb --qt6` (`shell/shaders/surface/{surface_elemental,surface_optical,surface_craft}.frag.qsb`), cubriendo **27 efectos integrados** en 4 familias más soporte seguro para shaders personalizados del usuario.

> Referencia fuente complementaria en el repositorio: [`docs/bar-effects.md`](../../bar-effects.md).

## 1. Modos de operación (`bar_surface_mode`)

| Modo | Comportamiento |
| :--- | :--- |
| `clean` | Cristal esmerilado minimalista puro (`glass_clean`), descargando el `ShaderEffect` (`Loader { active: false }`, **0 VRAM extra**). |
| `theme` *(default)* | Usa `manifest.json → bar_surface` si existe; si no, aplica la sugerencia curada del tema (o `glass_clean` en temas fotográficos). |
| `custom` | Aplica libremente cualquier efecto, intensidad, scrim APCA, brillo de borde y paleta sobre **cualquier tema**. |

En **Modo Eco** (`eco_mode`) o **Modo Juego** (`GameModeState::Active`), el daemon degrada automáticamente la superficie a `glass_clean` + `motion: "static"` para mantener `0.0 %` de sobrecarga GPU.

## 2. Control por CLI (`aetherctl bar`)

```bash
# Listar los 27 efectos integrados y shaders propios detectados
aetherctl bar effects

# Aplicar efecto elemental u óptico con control fino de scrim APCA (50–95 %)
aetherctl bar --effect ember_fire --color-source native --intensity 65 --scrim 80 --glow 75
aetherctl bar --effect frost_ice --color-source theme --motion static
aetherctl bar --effect prism_spectrum --color-source custom --color-a '#ec4899' --color-b '#38bdf8'

# Alternar entre reposo estático (0 FPS) y movimiento ambiental (~22 fps, auto-pausado en fullscreen)
aetherctl bar --motion ambient
aetherctl bar --motion static

# Posiciones válidas de barra: Top, Left o Right (nunca Bottom)
aetherctl bar edge top
aetherctl bar style islands

# Activar shader personalizado del usuario
aetherctl bar --custom-shader mi-efecto
```

## 3. Declaración opcional en `manifest.json` v2

```json
"bar_surface": {
  "effect": "frost_ice",
  "intensity": 60,
  "scrim_opacity": 82,
  "border_glow": 70,
  "color_source": "theme_palette",
  "motion": "static",
  "seed": 42
}
```

## 4. Shaders personalizados del usuario (`.frag.qsb`)

Aether escanea `$XDG_CONFIG_HOME/aether/bar-effects/*.frag.qsb` aplicando validación estricta:

- Identificador seguro `[a-z0-9_-]` (`1..=48` caracteres).
- Solo archivos regulares (**symlinks rechazados**).
- Tamaño máximo **`<= 512 KiB`**.
- Fallback automático a `glass_clean` ante cualquier error de compilación/carga GPU.

Compilación con Qt6 ShaderTools:

```bash
mkdir -p ~/.config/aether/bar-effects
/usr/lib/qt6/bin/qsb --qt6 -o ~/.config/aether/bar-effects/mi-efecto.frag.qsb mi-efecto.frag
aetherctl bar --custom-shader mi-efecto
```

Consulta el bloque `std140` completo de uniformes GLSL 440 en [`docs/bar-effects.md`](../../bar-effects.md).
