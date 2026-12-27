# Personalidades del Launcher

Aether Engine ofrece **8 personalidades** intercambiables para `AetherLauncher.qml`, todas construidas en Qt6/QML puro (sin imports exclusivos de Wayland/Hyprland, compatibles con `aether-x11-shell` / i3), sobre el mismo motor de datos compartido y bajo el contrato **Zero-Idle** (`0` `FrameAnimation`, `0` timers ociosos y `0.0` wakeups/s en reposo).

## Las 8 personalidades

| Token (`kebab-case`) | Vista QML | Enfoque | Atajos principales |
| --- | --- | --- | --- |
| `classic` | `views/LauncherClassicView.qml` | Cuadrícula completa con barra lateral de categorías y mascota reactiva | `Enter`, `Esc`, `←↑↓→`, `Ctrl+D` |
| `spotlight` | `views/LauncherSpotlightView.qml` | Cápsula rápida centrada en tercio superior-medio con chips horizontales | `Enter`, `Esc`, `←↑↓→`, `Tab`, `Ctrl+D` |
| `categories` | `views/LauncherCategoriesView.qml` | Exploración visual en 2 niveles (`Inicio` → `Inicio / Categoría`) | `Enter`/`Space`, `Backspace`, `/`, `Ctrl+F`, `Ctrl+D`, `Esc` |
| `dock` | `views/LauncherDockView.qml` | Panel lateral anclado (espejado en RTL) con rail expandible y despeje dinámico de `Bar.qml` | `↑↓`, `PageUp`/`PageDown`, `Home`/`End`, `Ctrl+Tab`, `Alt+↑↓`, `Ctrl+D`, `Esc` |
| `smart-list` | `views/LauncherSmartListView.qml` | Lista analítica densa virtualizada con orden (`name`/`recent`/`favorites`) y panel de detalles | `↑↓`, `PageUp`/`PageDown`, `Home`/`End`, `Ctrl+1`/`2`/`3`, `Ctrl+D`, `Enter`, `Esc` |
| `carousel` | `views/LauncherCarouselView.qml` | Escenario horizontal de 3 o 5 slots con `DragHandler` + `WheelHandler` e indicadores de progreso | `←→`, `Home`/`End`, `PageUp`/`PageDown`, `/`, `Ctrl+F`, `Ctrl+←→`, `Ctrl+D`, `Ctrl+Enter`, `Esc` |
| `compact` | `views/LauncherCompactView.qml` | Mini-cuadrícula discreta de 2–3 filas con expansión temporal a `classic` | `Enter`, `←↑↓→`, `Tab`, `Ctrl+Enter`, `Ctrl+D`, `Esc` |
| `modular` | `views/LauncherModularView.qml` | Tablero por bloques (`favorites`, `recents`, `categories`, `recommended`, `system`) editables en 3 formatos (`compact`, `list`, `grid_2_col`) | `Enter`, `Ctrl+D`, drag/botones `↑↓`, `Esc` (cancela borrador o cierra) |

## Motor compartido y componentes

- **`shell/launcher/LauncherHost.qml`**: único `Loader` asíncrono con `releaseResources()` + `gc()` al cerrar, preservación de `searchQuery` y `selectedCategory`, y expansión transitoria (`requestExpandFullView()`) sin mutar el estilo persistido.
- **`shell/launcher/LauncherEngine.js`** (`.pragma library`): deduplicación `.desktop` por firma y puntaje de metadatos, clasificación multi-etiqueta, búsqueda difusa, ranking de uso/favoritas, enrutamiento `resolveStyleViewUrl(style)`, y helpers puros de cada vista (incluyendo manipulación inmutable del tablero modular).
- **`shell/launcher/components/`**: `LauncherBackdrop`, `LauncherSearchBar`, `LauncherAppIcon`, `LauncherCategoryChip`, `LauncherActionMenu`, `LauncherDetailPane`, `LauncherCategoryCard`, `LauncherDockRail`, `LauncherCarouselCard` y `ModularBlockFrame`.

## Galería y vista previa en vivo

En el Hub (`Super + Enter` → **Apariencia** → **Diseño del launcher**, `shell/hub/appearance/LauncherStyleGallery.qml`):

- Miniaturas esquemáticas vectoriales en QML puro (sin imágenes raster).
- **Probar** (`setLauncherPreviewStyle`): activa la personalidad en memoria sin sobrescribir la preferencia persistida.
- **Usar esta interfaz** (`setLauncherStyle` + limpia vista previa): persiste atómicamente en `aetherd`.
- **Cancelar vista previa** y **Restaurar predeterminado** (`classic`).

## Persistencia atómica y `LauncherUsageStore`

`aetherd` gestiona el estado y la persistencia atómica de:

- Estilo persistido (`launcher_style`), vista previa efímera en memoria (`preview_style`) y configuración modular (`launcher_modular_config`: `{ blocks: [{ id, visible, size }] }`).
- Registro de uso (`LauncherUsageStore`) alimentado por `RecordLauncherAppLaunch`, exponiendo `frequent` y `recents` (`count`, `last_launched_unix`) vía eventos `LauncherConfigReady`, `LauncherConfigChanged` y `LauncherUsageUpdated`.
- Compatibilidad directa con perfiles de **AetherVault**: `launcher_style` y `launcher_modular_config` forman parte del estado serializado de configuración del usuario.

## Referencia CLI (`aetherctl launcher`)

```bash
aetherctl launcher toggle
aetherctl launcher style get
aetherctl launcher style list
aetherctl launcher style set <classic|spotlight|categories|dock|smart-list|carousel|compact|modular>
aetherctl launcher style preview <style|clear>
aetherctl launcher style reset
```
