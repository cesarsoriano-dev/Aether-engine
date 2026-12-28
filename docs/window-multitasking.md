# Multitarea ergonómica entre compositores

## Hyprland 0.57+

- `dwindle.preserve_split = true` mantiene la orientación elegida.
- `dwindle.smart_split = false`, `dwindle.force_split = 2`, `dwindle.split_width_multiplier = 1.25`, `dwindle.precise_mouse_move = true` y `dwindle.smart_resizing = true` evitan que una mitad 16:9 (~950×912 px) se vuelva a dividir en dos columnas de ~475 px; el nuevo terminal cae arriba/abajo a la derecha.
- `SUPER + J` alterna `togglesplit`; `SUPER + SHIFT + J` ejecuta `swapsplit`.
- `general.resize_on_border = true` y `general.extend_border_grab_area = 15` permiten redimensionar arrastrando bordes/huecos.
- `SUPER + F` alterna `fullscreen, 1` (maximizado conservando la barra de Aether) y vuelve al mosaico exacto.
- Ventanas flotantes centradas: `Aether Settings Hub`, `AetherFiles`, `Aether Theme Studio`, `Aether Monitor Manager`, `Aether Dev Inspector`, cálculos, `pavucontrol`, diálogos del sistema, selectores de archivo y portal XDG; `Aether Screenshot Pin` flota y queda fijada.

## Niri

Niri usa columnas con scroll, no BSP con división automática por proporción. La paridad segura en los configs de prueba es:

```kdl
window-rule {
    min-width 480
    max-width 960
}
```

para evitar columnas por debajo de ~480 px lógicos, y usar acciones nativas para apilar/desapilar:

```kdl
Mod+BracketRight { consume-or-expel-window-right; }
Mod+BracketLeft { consume-or-expel-window-left; }
Mod+Alt+F { toggle-windowed-fullscreen; }
```

`consume-or-expel-window-*` alterna entre par vertical (misma columna) y columnas lado a lado; `toggle-windowed-fullscreen` maximiza conservando capas/barra. No requiere cambios en `NiriBackend` ni en `niri_aether.kdl`.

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
