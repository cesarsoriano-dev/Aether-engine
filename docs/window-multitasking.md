# Multitarea ergonómica entre compositores

## Matriz de filosofía Tier 1 (`Aether-HY` · `Aether-Niri` · `Aether-Sway` / `Aether-SwayFX`)

| Dimensión | `Aether-HY` (`aether-hy`, Hyprland) | `Aether-Niri` (`aether-niri`, Niri) | `Aether-Sway` / `Aether-SwayFX` (`aether-sway` / `aether-swayfx`) |
| :--- | :--- | :--- | :--- |
| **Nivel / Tier** | `tier1_full_wayland` | `tier1_full_wayland` | `tier1_full_wayland` |
| **Barra (`BarPhilosophy`)** | `FloatingIslands` (`floating_islands`) | `EdgeRibbon` (`full_glass`) | `CompactKeyboardFirst` (`30 px`/`42 px`, hairline `1 px`, `minimal_pill`) |
| **Navegación (`WorkspacePhilosophy`)** | `NumericPills` (`HyprlandNavCapsule`: `1..5`, ocupados `6..99`, badge de *Special Workspace*) | `ScrollableColumns` (`NiriRibbonNav`: cinta horizontal proporcional, pip *tabbed*, scroll rueda, puntos verticales y *Overview*) | `BindingModeAndLayouts` (`SwayKeyboardNav`: workspaces con *urgent* estático, badge `RESIZE`, pill `H`/`V`/`TAB`/`STK`, contador scratchpad + `[mark]` chip y `SwayScratchpadPopover` lazy) |
| **Dock (`DockPhilosophy`)** | `IntellihideFloating` (`intelli_hide`) | `DisabledByDefault` (`0 MB / 0 FPS` salvo override) | `DisabledByDefault` (`0 MB / 0 FPS` salvo override) |
| **Movimiento (`MotionLanguage`)** | `CinematicSpring` (`180 ms` `OutBack`, bypass en `eco_mode`) | `HorizontalGlide` (`150 ms` `OutCubic`, bypass en `eco_mode`) | `CrispInstant` (`0 ms` en vanilla) / `SubtleFade` (`160 ms` en SwayFX, bypass en `eco_mode`) |
| **Superficie (`SurfacePhilosophy`)** | `GlassBlur` (OKLCH + blur/glass) | `AdaptiveGlass` (`niri_aether.kdl` con blur/xray solo si `blur_supported && !eco_mode`) | `CrispFlat` (matte opaco `0.98`, borde `1 px`, 0 FX en vanilla) / `GlassBlur` (auto-promovido en SwayFX) |
| **Configuración generada** | `hyprland-theme.conf` | `$XDG_STATE_HOME/aether/generated/niri_aether.kdl` (pre-sembrado) | `$XDG_STATE_HOME/aether/generated/sway/aether-theme.conf` (pre-sembrado) |
| **Atajos ergonómicos clave** | `SUPER+J` (`togglesplit`), `SUPER+F` (`fullscreen, 1`), `SUPER+Shift+F` (flotante), `SUPER+Shift+Return` (scratchpad) | `Mod+H/L` (columnas), `Mod+J/K` (ventana en columna), `Mod+O`/`Mod+Tab` (Overview), `Mod+R`/`Shift+R` (presets), `Mod+C` (centrar), `Mod+Alt+W` (tabbed), `Mod+Comma/Period` o `[`/`]` (consume/expel), `Mod+F`/`Shift+F` | `$mod+V` (Clipboard), `$mod+Shift+V` (`splitv`), `$mod+W` (wallpaper), `$mod+Alt+W` (`tabbed`), `$mod+S` (Session), `$mod+Alt+S` (`stacking`), `$mod+B` (`splith`), `$mod+Shift+B` (navegador), `$mod+R` (resize mode), `$mod+Shift+P` (`focus parent`), `$mod+Ctrl+M` (salir modo) |
| **Overrides del usuario** | Prevalecen siempre sobre `"auto"` / `"edition_default"` | Prevalecen siempre sobre `"auto"` / `"edition_default"` | Prevalecen siempre sobre `"auto"` / `"edition_default"` |

## Matriz de filosofía Tier 2 (`Aether-LabWC` · `Aether-Mango` · `Aether-River`)

| Dimensión | `Aether-LabWC` (`aether-labwc`, LabWC) | `Aether-Mango` (`aether-mangowc`, MangoWC) | `Aether-River` (`aether-river`, River) |
| :--- | :--- | :--- | :--- |
| **Nivel / Tier** | `tier2_wlroots_wayland` | `tier2_wlroots_wayland` | `tier2_wlroots_wayland` |
| **Barra (`BarPhilosophy`)** | `StackingPanel` (`36 px`, panel clásico-moderno) | `UltraMinimalTags` (`26 px`, sin adornos) | `CompactKeyboardFirst` (`30 px`, teclado primero) |
| **Navegación (`WorkspacePhilosophy`)** | `StackingTaskbar` (`LabwcTaskbarNav`: botones elididos de ventanas, activo/minimizado, menú contextual clic derecho, selector `1 / N`) | `MasterStackTags` (`MangoTagsNav`: celdas `1..9` con pip ocupado, clic izq. `ViewTag` / der. `ToggleTag`, glifo `[]=`, `><>`, `[M]`) | `BitmaskTags` (`RiverBitmaskNav`: unión multi-etiqueta `focused_mask`, izq. foco / der. toggle / medio enviar ventana, pill de generador `rivertile`) |
| **Dock (`DockPhilosophy`)** | `MinimalTaskbar` | `DisabledByDefault` (`0 MB / 0 FPS`) | `DisabledByDefault` (`0 MB / 0 FPS`) |
| **Movimiento (`MotionLanguage`)** | `SubtleFade` (`140 ms` en barra, bypass en `eco_mode`) | `CrispInstant` (`0 ms`, cero animaciones) | `CrispInstant` (`0 ms`, cero animaciones) |
| **Superficie (`SurfacePhilosophy`)** | `AdaptiveGlass` | `CrispFlat` | `CrispFlat` |
| **Configuración generada** | `$XDG_STATE_HOME/aether/generated/labwc/themerc-override` | `$XDG_STATE_HOME/aether/generated/mangowc/aether-theme.conf` | `$XDG_STATE_HOME/aether/generated/river/aether-theme.sh` |
| **Integración en 1 línea** | `ln -sf ~/.local/state/aether/generated/labwc/themerc-override ~/.config/labwc/themerc-override && labwc --reconfigure` | `source = ~/.local/state/aether/generated/mangowc/aether-theme.conf` | `. ~/.local/state/aether/generated/river/aether-theme.sh` |
| **Atajos / CLI** | `systemd/labwc-aether-rc-snippet.xml` | `systemd/mangowc-aether-binds.conf` | `systemd/river-aether-init-snippet.sh` · `aetherctl river <focus-tags\|toggle-tags\|layout-cmd>` |

## Matriz de filosofía Tier 3 (`i3` · `bspwm` · `Openbox` · `Qtile` · `AwesomeWM`)

> Todas las ediciones Tier 3 son **Daemon + Native Theme Bridge** (`tier3_theme_bridge`, `requires_wayland_shell: false`): **conservan tu barra nativa** (`i3bar`/`polybar`/`tint2`/`wibox`/barra de Qtile) y no requieren Quickshell. Además reciben `.Xresources` (`xrdb -merge`), `aether-rofi.rasi`, XCursor y fondo estático (`xwallpaper` → `feh` → `xsetroot`).

| Edición | Servidor | Archivo generado aislado | Integración en 1 línea | Snippet / Reload |
| :--- | :--- | :--- | :--- | :--- |
| **`Aether-i3`** | X11 | `$XDG_STATE_HOME/aether/generated/i3/aether-theme.conf` (+ `picom.conf`) | `include ~/.local/state/aether/generated/i3/aether-theme.conf` | [`systemd/i3-aether-binds.conf`](../systemd/i3-aether-binds.conf) · `i3-msg` + `picom SIGUSR1` |
| **`Aether-bspwm`** | X11 | `$XDG_STATE_HOME/aether/generated/bspwm/aether-theme.sh` | `. ~/.local/state/aether/generated/bspwm/aether-theme.sh` | [`systemd/bspwm-sxhkd-aether-binds`](../systemd/bspwm-sxhkd-aether-binds) · `bspc config` |
| **`Aether-Openbox`** | X11 | `$XDG_STATE_HOME/aether/generated/openbox/Aether/openbox-3/themerc` (+ `picom.conf`) | `ln -sf ~/.local/state/aether/generated/openbox/Aether ~/.local/share/themes/Aether` | [`systemd/openbox-aether-rc-snippet.xml`](../systemd/openbox-aether-rc-snippet.xml) · `openbox --reconfigure` |
| **`Aether-Qtile`** | Wayland & X11 | `$XDG_STATE_HOME/aether/generated/qtile/aether_palette.py` | Ver [`systemd/qtile-aether-snippet.py`](../systemd/qtile-aether-snippet.py) | `qtile cmd-obj -o cmd -f reload_config` |
| **`Aether-Awesome`** | X11 | `$XDG_STATE_HOME/aether/generated/awesome/aether_theme.lua` | `dofile((os.getenv('XDG_STATE_HOME') or (os.getenv('HOME') .. '/.local/state')) .. '/aether/generated/awesome/aether_theme.lua')` | [`systemd/awesome-aether-rc-snippet.lua`](../systemd/awesome-aether-rc-snippet.lua) · `awesome-client` |

## Hyprland 0.57+

- `dwindle.preserve_split = true`, `smart_split = false`, `force_split = 2`, `split_width_multiplier = 1.25`, `precise_mouse_move = true` y `smart_resizing = true` evitan columnas de ~475 px en una mitad 16:9 y hacen predecible el reacomodo al soltar.
- `SUPER + J` alterna `togglesplit`; `SUPER + SHIFT + J` ejecuta `swapsplit`.
- `general.resize_on_border = true` y `general.extend_border_grab_area = 15` permiten redimensionar desde bordes/huecos.
- `SUPER + F` alterna `fullscreen, 1` (maximizado conservando la barra de Aether) y vuelve al mosaico exacto.
- Reglas flotantes centradas para `Aether Settings Hub`, `AetherFiles`, `Aether Theme Studio`, `Aether Monitor Manager`, `Aether Dev Inspector`, calculadoras, `pavucontrol`, diálogos y selectores; `Aether Screenshot Pin` flota y queda fijado.

## Niri 26.04 — scrollable-tiling nativo

El fragmento dinámico `$XDG_STATE_HOME/aether/generated/niri_aether.kdl` es la única fuente de `layout`, `window-rule` y `layer-rule` de Aether; la plantilla `systemd/niri-aether-binds.kdl` aporta solo `prefer-no-csd`, `hotkey-overlay` y `binds`. Así no hay reglas duplicadas.

Capacidades verificadas con `niri validate` (Niri 26.04): `default-column-width`, `preset-column-widths`, `preset-window-heights`, `center-focused-column "on-overflow"`, `shadow`, `tab-indicator`, `insert-hint`, `background-effect` (`blur`/`xray`) en `window-rule` y `layer-rule`, `open-floating`, `open-focused`, `default-column-width`/`default-window-height` por regla, `consume-or-expel-window-left/right`, `switch-preset-column-width`, `switch-preset-window-height`, `reset-window-height`, `maximize-column`, `fullscreen-window`, `toggle-windowed-fullscreen`, `toggle-column-tabbed-display`, `toggle-overview`, `toggle-window-floating`, `switch-focus-between-floating-and-tiling`, `center-column`, `show-hotkey-overlay` y `{"Action":{"LoadConfigFile":{}}}`. No existe `include-optional`; el archivo incluido debe existir antes de arrancar Niri.

## Sway / SwayFX — árbol manual

El host de referencia ejecuta **Sway 1.12 vanilla**. `systemd/sway-aether-binds.conf` concentra atajos, `input type:keyboard` sin fijar `xkb_layout` (para no pisar el XKB dinámico de `aetherd`) y reglas `for_window`. `aetherd` sincroniza en vivo `client.focused`, `client.focused_inactive`, `client.unfocused`, `client.urgent`, `gaps inner/outer`, `default_border`, `default_floating_border` y efectos al arrancar, en `theme apply`, eco, clean y glass.

- **Sway vanilla:** `query_blur_capability` devuelve `(false, false)` y nunca se emiten `corner_radius`, `blur*`, `shadows` ni `layer_effects`; se mantiene contraste APCA/glass de respaldo.
- **SwayFX:** detectado por `swaymsg -t get_version` (`variant`/`human_readable`) y aplica `corner_radius`, `blur`, `blur_xray`, `blur_passes`, `blur_radius`, `shadows` y `layer_effects` para las capas `aether:*`. En `eco_mode`, material `clean` o `glass set solid` el batch de `aetherd` desactiva blur/sombras y SwayFX recibe `disable`/`reset`.

### Tabla Hyprland (Dwindle) ↔ Niri (Scrollable) ↔ Sway/SwayFX (Árbol manual)

| Acción | Hyprland | Niri | Sway / SwayFX |
| :--- | :--- | :--- | :--- |
| Terminal principal / alternativo | `SUPER+T` / `SUPER+SHIFT+T` | `Mod+T` / `Mod+Shift+T` | `$mod+t` / `$mod+Shift+t` |
| Hub de Ajustes | `SUPER+Return` | `Mod+Return` | `$mod+Return` |
| Launcher / Picker | `SUPER+Space` / `SUPER+SHIFT+W` | `Mod+Space` / `Mod+Shift+W` | `$mod+space` / `$mod+Shift+w` |
| Clipboard | `SUPER+V` | `Mod+V` | `$mod+v` |
| AetherFiles | `SUPER+E` | `Mod+E` | `$mod+e` |
| Navegador | `SUPER+B` | `Mod+B` | `$mod+Shift+b` |
| Foco izquierda/derecha | `SUPER+Left/Right` | `Mod+H/L` | `$mod+h/l` y flechas |
| Foco arriba/abajo | `SUPER+Up/Down` | `Mod+J/K` | `$mod+j/k` y flechas |
| Mover ventana | `SUPER+Shift+arrows` | `Mod+Shift+H/J/K/L` | `$mod+Shift+h/j/k/l` y `Shift+flechas` |
| Split horizontal / vertical | `SUPER+J` (`togglesplit`) | `Mod+BracketLeft` (`consume-or-expel`) | `$mod+b` (`splith`) / `$mod+Shift+v` (`splitv`) |
| Corregir orientación en 1 toque | `SUPER+J` | `consume-or-expel-window-*` | `$mod+ctrl+j` o `$mod+backslash` (`layout toggle splith splitv`) |
| Pestañas / apilado | — | `Mod+Alt+W` | `$mod+Alt+w` (`tabbed`) / `$mod+Alt+s` (`stacking`) |
| Seleccionar contenedor padre | — | — | `$mod+a` (`focus parent`) |
| Scratchpad | `SUPER+SHIFT+Return` | — | `$mod+Shift+minus` (`move scratchpad`), `$mod+minus` (`scratchpad show`), `$mod+grave` (`aetherctl scratchpad toggle magic`) |
| Ancho / alto | resize manual | `Mod+R` / `Mod+Shift+R` / `Mod+Ctrl+R` | `$mod+r` (modo resize H/J/K/L/flechas 20 px), `$mod+ctrl+h/l`, `$mod+Alt+minus/equal` |
| Maximizar / pantalla completa | `SUPER+F` (`fullscreen, 1`) | `Mod+F` (`maximize-column`) / `Mod+Shift+F` | `$mod+f` (`fullscreen toggle`) |
| Flotante / foco flotante | `SUPER+Shift+F` | `Mod+Shift+Space` / `Mod+Ctrl+Space` | `$mod+Shift+space` / `$mod+ctrl+space` |
| Restaurar snapshot Aether / Lock | `SUPER+SHIFT+R` / `SUPER+L` | `Mod+Alt+R` / `Mod+Alt+L` | `$mod+Alt+r` / `$mod+Alt+l` |
| Workspaces 1–9 | `SUPER+1..9` | `Mod+1..9` | `$mod+1..9` |
| Mover a workspace | `SUPER+Shift+1..9` | `Mod+Shift+1..9` | `$mod+Shift+1..9` |

Colisiones resueltas en Sway: `$mod+v` conserva Clipboard (split vertical en `$mod+Shift+v`); `$mod+w` conserva wallpaper next (tabbed en `$mod+Alt+w`); `$mod+s` conserva Session/Power (stacking en `$mod+Alt+s`); `$mod+r` abre resize mode (el ancho fino directo usa `$mod+ctrl+h/l`, sin pisar `Mod+R` de Niri); `$mod+b` prepara `splith` y el navegador pasa a `$mod+Shift+b`.

### Primer uso en Sway en 4 pasos

1. Incluye la plantilla y arranca Aether (`aetherd` + `aether-shell.service`): las nuevas ventanas nacen con borde 2 px, gaps 6/12 y `smart_borders on`.
2. Abre tu app y una terminal; enfoca la terminal y pulsa `$mod+b` (`splith`) o `$mod+Shift+v` (`splitv`) antes de abrir la segunda terminal, o corrige el árbol con `$mod+ctrl+j` / `$mod+backslash`.
3. Para 3+ ventanas usa `$mod+Alt+w` (`tabbed`) o `$mod+Alt+s` (`stacking`); `$mod+a` selecciona el contenedor padre para moverlo o cambiar su layout.
4. Usa `$mod+grave` para el scratchpad Aether (`aetherctl scratchpad toggle magic`), `$mod+minus`/`$mod+Shift+minus` para el scratchpad nativo, y `$mod+Shift+space`/`$mod+ctrl+space` para flotantes. En SwayFX se añaden automáticamente `corner_radius`, blur, sombras y `layer_effects`; en Sway vanilla todo degrada a bordes/gaps estándar con `blur_supported=false`.

### Reglas `for_window` verificadas

En la sesión aislada real de Sway 1.12, `swaymsg -t get_tree` reportó como `floating_con`: `Aether Settings Hub` (`app_id=org.quickshell`), `AetherFiles — tmp` (`org.quickshell`), `Calculadora` (`org.gnome.Calculator`) y `Control de volumen` (`org.pulseaudio.pavucontrol`). La plantilla incluye además `Aether Theme Studio`, `Aether Monitor Manager`, `Aether Dev Inspector`, `Aether Screenshot Pin` (`sticky enable`), calculadoras/`pavucontrol` por `app_id` y `class`, `window_role` de diálogos y `xdg-desktop-portal-gtk`/`-kde` + selectores por título.

### Inclusión en `~/.config/sway/config` (manual, no aplicada en esta sesión)

```conf
include /home/<user>/aether-engine/systemd/sway-aether-binds.conf
```

La plantilla define `set $mod Mod4`; si usas otro modificador, ajusta esa línea o copia las definiciones con tu variable. Tras guardar: `swaymsg reload`. No se modificó `~/.config/sway/`.

## Inclusión en Niri (manual, no aplicada en esta sesión)

Crear primero el fragmento vacío para que `include` no falle si Niri arranca antes que `aetherd`:

```bash
mkdir -p ~/.local/state/aether/generated
touch ~/.local/state/aether/generated/niri_aether.kdl
```

Añadir al final de `~/.config/niri/config.kdl` (rutas absolutas; Niri no expande `~` en `include`):

```kdl
include "/home/<user>/aether-engine/systemd/niri-aether-binds.kdl"
include "/home/<user>/.local/state/aether/generated/niri_aether.kdl"
```

Después: `niri msg action load-config-file`.
