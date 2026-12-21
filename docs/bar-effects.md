# Motor Universal de Efectos de Superficie (`Bar.qml` + `AetherDock.qml`)

Aether Engine renderiza `Bar.qml` y `AetherDock.qml` de forma nativa en **Qt6/QML con shaders GLSL 440 compilados vía `qsb --qt6`** (sin CSS de Waybar). El motor ofrece 27 efectos integrados, personalización completa por usuario o por tema, disciplina **Zero-Idle (`0 FPS` por defecto)** y soporte seguro para shaders personalizados del usuario.

---

## 1. Modos de Operación (`bar_surface_mode`)

| Modo | Comportamiento |
| :--- | :--- |
| `clean` | Fuerza cristal esmerilado minimalista puro (`glass_clean`), descargando el `ShaderEffect` (`Loader { active: false }`, **0 VRAM extra**). |
| `theme` *(default)* | Usa `manifest.json → bar_surface` si existe; si no, aplica la sugerencia curada del tema (y `glass_clean` para temas minimalistas/fotográficos). |
| `custom` | Aplica el efecto y parámetros elegidos por el usuario sobre **cualquier tema**. |

> En `eco_mode` o `GameModeState::Active`, el daemon degrada automáticamente la superficie resuelta a `glass_clean` + `motion: "static"` para garantizar `0.0 %` de sobrecarga GPU.

---

## 2. Control Rápido por CLI (`aetherctl bar`)

```bash
# Listar los 27 efectos integrados y shaders propios detectados
aetherctl bar effects

# Aplicar fuego nativo o hielo glaciar sobre el tema actual
aetherctl bar --effect ember_fire --color-source native --intensity 65 --scrim 80 --glow 75
aetherctl bar --effect frost_ice --color-source theme --motion static

# Usar paleta personalizada con dos hex válidos (#RRGGBB)
aetherctl bar --effect prism_spectrum --color-source custom --color-a '#ec4899' --color-b '#38bdf8'

# Activar movimiento ambiental suave (~22 fps, auto-pausado en Eco/Gaming/Fullscreen)
aetherctl bar --motion ambient
aetherctl bar --motion static

# Volver a cristal minimalista puro o al diseño del tema
aetherctl bar --surface-mode clean
aetherctl bar --surface-mode theme

# Activar un shader personalizado del usuario
aetherctl bar --custom-shader mi-efecto
```

---

## 3. Declaración Opcional en `manifest.json` v2

Cualquier tema puede declarar un bloque opcional `bar_surface` (retrocompatible, `#[serde(default)]`):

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

---

## 4. Cómo Crear tu Propio Shader (`.frag.qsb`)

Aether escanea de forma segura `$XDG_CONFIG_HOME/aether/bar-effects/*.frag.qsb` (por defecto `~/.config/aether/bar-effects/`):

### Requisitos de Seguridad
- Nombre de archivo: `<id>.frag.qsb` donde `<id>` solo permite `[a-z0-9_-]` (`1..=48` caracteres, sin rutas ni puntos).
- Archivo regular únicamente (**los symlinks son rechazados**).
- Tamaño máximo: **`<= 512 KiB`**.
- Si un shader falla al cargar en GPU (`ShaderEffect.Error`), Aether cae de forma segura a `glass_clean`.

### Bloque de Uniformes Estándar (`std140`, binding `0`)

Usa exclusivamente tipos flotantes (`float`, `vec2`, `vec4`, `mat4`, sin operaciones bit a bit) para mantener compatibilidad total con GLSL 100 ES, OpenGL, Vulkan y Metal:

```glsl
#version 440

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 u_resolution;
    float u_radius;
    float u_orientation;
    float u_variant;
    float u_intensity;
    float u_scrim;
    float u_glow;
    float u_time;
    float u_seed;
    float u_dark_mode;
    vec4 u_color_a;
    vec4 u_color_b;
    vec4 u_color_c;
    vec4 u_surface_color;
    vec4 u_surface_top;
};

void main() {
    vec2 res = max(u_resolution, vec2(4.0));
    vec2 px = qt_TexCoord0 * res;
    vec2 halfSize = res * 0.5;
    float r = min(u_radius, min(halfSize.x, halfSize.y));
    vec2 q = abs(px - halfSize) - halfSize + vec2(r);
    float sdf = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - r;
    float mask = 1.0 - smoothstep(-0.75, 0.75, sdf);

    vec3 base = mix(u_surface_top.rgb, u_surface_color.rgb, qt_TexCoord0.y);
    float wave = 0.5 + 0.5 * sin(qt_TexCoord0.x * 8.0 + u_time);
    vec3 tint = mix(u_color_a.rgb, u_color_b.rgb, wave);
    vec3 rgb = mix(base, tint, 0.25 * u_intensity);

    float alpha = clamp(u_scrim, 0.50, 0.95) * mask;
    fragColor = vec4(rgb * alpha, alpha) * qt_Opacity;
}
```

### Compilación y Activación

```bash
mkdir -p ~/.config/aether/bar-effects
/usr/lib/qt6/bin/qsb --qt6 -o ~/.config/aether/bar-effects/mi-onda.frag.qsb mi-onda.frag
aetherctl bar --custom-shader mi-onda
```
