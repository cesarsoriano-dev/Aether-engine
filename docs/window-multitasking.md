# Multitarea ergonómica entre compositores

## Hyprland 0.57+

- `dwindle.preserve_split = true`, `smart_split = false`, `force_split = 2`, `split_width_multiplier = 1.25`, `precise_mouse_move = true` y `smart_resizing = true` evitan columnas de ~475 px en una mitad 16:9 y hacen predecible el reacomodo al soltar.
- `SUPER + J` alterna `togglesplit`; `SUPER + SHIFT + J` ejecuta `swapsplit`.
- `general.resize_on_border = true` y `general.extend_border_grab_area = 15` permiten redimensionar desde bordes/huecos.
- `SUPER + F` alterna `fullscreen, 1` (maximizado conservando la barra de Aether) y vuelve al mosaico exacto.
- Reglas flotantes centradas para `Aether Settings Hub`, `AetherFiles`, `Aether Theme Studio`, `Aether Monitor Manager`, `Aether Dev Inspector`, calculadoras, `pavucontrol`, diálogos y selectores; `Aether Screenshot Pin` flota y queda fijado.

## Niri 26.04 — scrollable-tiling nativo

El fragmento dinámico `$XDG_STATE_HOME/aether/generated/niri_aether.kdl` es la única fuente de `layout`, `window-rule` y `layer-rule` de Aether; la plantilla `systemd/niri-aether-binds.kdl` aporta solo `prefer-no-csd`, `hotkey-overlay` y `binds`. Así no hay reglas duplicadas.

Capacidades verificadas en el host con `niri validate` (Niri 26.04): `default-column-width`, `preset-column-widths`, `preset-window-heights`, `center-focused-column "on-overflow"`, `shadow`, `tab-indicator`, `insert-hint`, `background-effect` (`blur`/`xray`) en `window-rule` y `layer-rule`, `open-floating`, `open-focused`, `default-column-width`/`default-window-height` por regla, `consume-or-expel-window-left/right`, `switch-preset-column-width`, `switch-preset-window-height`, `reset-window-height`, `maximize-column`, `fullscreen-window`, `toggle-windowed-fullscreen`, `toggle-column-tabbed-display`, `toggle-overview`, `toggle-window-floating`, `switch-focus-between-floating-and-tiling`, `center-column`, `show-hotkey-overlay` y `{"Action":{"LoadConfigFile":{}}}`. No existe `include-optional`; el archivo incluido debe existir antes de arrancar Niri.

### Tabla Hyprland (Dwindle) ↔ Niri (Scrollable)

| Acción | Hyprland | Niri | Nota de convivencia |
| :--- | :--- | :--- | :--- |
| Terminal principal / alternativo | `SUPER+T` / `SUPER+SHIFT+T` | `Mod+T` / `Mod+Shift+T` | Ghostty / Kitty, coherente entre compositores |
| Hub de Ajustes | `SUPER+Return` | `Mod+Return` | El terminal pasa a `Mod+T` para no chocar |
| Launcher / Picker | `SUPER+Space` / `SUPER+SHIFT+W` | `Mod+Space` / `Mod+Shift+W` | Coherente |
| Clipboard | `SUPER+V` | `Mod+V` | `Mod+V` se conserva para Clipboard |
| AetherFiles | `SUPER+E` | `Mod+E` | Coherente |
| Foco izquierda/derecha | `SUPER+Left/Right` | `Mod+H/L`, `Mod+Left/Right` | Columnas en Niri |
| Foco arriba/abajo | `SUPER+Up/Down` | `Mod+J/K`, `Mod+Up/Down` | En Niri `J/K` navega la columna apilada, no hace split |
| Mover columna/ventana | `SUPER+Shift+arrows` | `Mod+Shift+H/J/K/L` | Nativo scrollable |
| Apilar/desapilar terminal | `SUPER+J` (`togglesplit`) | focus en la 2.ª terminal + `Mod+BracketLeft` | `consume-or-expel-window-left`; `Mod+BracketRight` expulsa hacia la derecha |
| Ancho de columna | resize manual | `Mod+R` | Ciclo 33 % → 50 % → 66 % → 100 % |
| Alto de ventana | resize manual | `Mod+Shift+R` / `Mod+Ctrl+R` | Ciclo y reset de altura |
| Ajuste fino | `SUPER+Shift+arrows` | `Mod+Minus/Equal` y `Mod+Shift+Minus/Equal` | ±5 % por pulsación |
| Maximizar conservando barra | `SUPER+F` (`fullscreen, 1`) | `Mod+F` (`maximize-column`) | Barra layer-shell visible |
| Pantalla completa real | `SUPER+F` modo 2 | `Mod+Shift+F` (`fullscreen-window`) | Salida con el mismo atajo |
| Fullscreen con ventana | — | `Mod+Alt+F` (`toggle-windowed-fullscreen`) | Extra nativo Niri |
| Ventana flotante | `SUPER+Shift+F` | `Mod+Shift+Space` | `Mod+V` ocupado por Clipboard; foco flotante en `Mod+Ctrl+Space` |
| Pestañas en columna | — | `Mod+Alt+W` (`toggle-column-tabbed-display`) | Evita choque con `Mod+W` = siguiente wallpaper |
| Overview | — | `Mod+O` (`toggle-overview`) | Evita choque con Launcher `Mod+Space` |
| Centrar columna | — | `Mod+C` / `Mod+Ctrl+C` | Columna enfocada / columnas visibles |
| Restaurar snapshot Aether | `SUPER+SHIFT+R` | `Mod+Alt+R` | `Mod+Shift+R` pasa a altura de ventana |
| Lock Aether | `SUPER+L` | `Mod+Alt+L` | `Mod+L` reservado a foco de columna derecha |
| Workspaces 1–9 | `SUPER+1..9` | `Mod+1..9` | Mover columna con `Mod+Shift+1..9` |
| Rueda de workspace | `SUPER+wheel` | `Mod+WheelScrollDown/Up` | `cooldown-ms=150`; rueda horizontal mueve foco entre columnas |

### Primer uso en Niri en 4 pasos

1. Aplica `niri_aether.kdl` con la plantilla: las nuevas ventanas nacen al 50 % y las columnas cómodas usan `Mod+R` (33/50/66/100 %).
2. Abre tu app/navegador y dos terminales; cada una entra como columna al 50 %, nunca en columnas de ~25 %.
3. Enfoca la terminal derecha y pulsa `Mod+BracketLeft`: se apila debajo de la primera terminal en la misma columna; el mismo atajo la vuelve a expulsar. `Mod+Shift+R` ajusta la altura apilada y `Mod+Ctrl+R` la restablece.
4. `Mod+F` maximiza la columna conservando la barra de Aether; `Mod+Shift+F` alterna pantalla completa real; `Mod+O` abre el overview y `Mod+Alt+W` muestra la columna como pestañas.

### Reglas de ventana verificadas

En la sesión anidada real de Niri 26.04, `niri msg --json windows` reportó `app_id: "org.quickshell"` para `Aether Settings Hub` y `AetherFiles — tmp`; ambas abrieron con `is_floating: true` mediante las reglas por título del fragmento dinámico. También se verificaron `app_id: "org.gnome.Calculator"` y `app_id: "org.pulseaudio.pavucontrol"` flotantes por `app-id`. El fragmento incluye además reglas por `app-id`/`title` para `Theme Studio`, `Monitor Manager`, `Dev Inspector`, `Aether Screenshot Pin`, diálogos del sistema, portales XDG y selectores de archivo.

### Inclusión en `~/.config/niri/config.kdl` (manual, no aplicada en esta sesión)

Crear primero el fragmento vacío para que `include` no falle si Niri arranca antes que `aetherd`:

```bash
mkdir -p ~/.local/state/aether/generated
touch ~/.local/state/aether/generated/niri_aether.kdl
```

Añadir al final de `~/.config/niri/config.kdl` (rutas absolutas; Niri no expande `~` en `include`):

```kdl
include "/home/lesorius/aether-engine/systemd/niri-aether-binds.kdl"
include "/home/lesorius/.local/state/aether/generated/niri_aether.kdl"
```

Después: `niri msg action load-config-file`. `aetherd` reescribe `niri_aether.kdl` de forma atómica y envía `{"Action":{"LoadConfigFile":{}}}` al aplicar tema o cambiar eco/clean/glass.

## Sway

Sway no tiene multiplicador de proporción por contenedor equivalente a `split_width_multiplier`. La paridad segura sin tocar el backend es:

```conf
gaps inner 6
gaps outer 12

bindsym $mod+j layout toggle splith splitv
bindsym $mod+Shift+f fullscreen toggle
```

y reglas flotantes para utilidades:

```conf
for_window [title="^(Aether Settings Hub|Aether Theme Studio|Aether Monitor Manager|Aether Dev Inspector|AetherFiles( — .*)?)$"] floating enable, border none, move position center
for_window [class="^(pavucontrol|pavucontrol-qt|gnome-calculator|org\.gnome\.Calculator)$"] floating enable, move position center
for_window [title="^(Open File|Save File|Save As|Choose Files|Choose Folder|Open Folder|Select Folder).*$"] floating enable, move position center
```

El mínimo de ancho se controla en Sway con `resize set width 480 px` en reglas concretas o con el layout manual `splith`/`splitv`; no existe una opción global de "proporción mínima" en Sway stock.
