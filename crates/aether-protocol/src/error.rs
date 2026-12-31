use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error(
        "invalid theme id '{0}': must be 1..=64 lowercase ASCII alphanumeric chars, '-' or '_'"
    )]
    InvalidThemeId(String),

    #[error(
        "invalid monitor name '{0}': must be 1..=64 printable ASCII chars without whitespace or path separators"
    )]
    InvalidMonitorName(String),

    #[error("invalid hex color '{0}': expected #RRGGBB or #RRGGBBAA")]
    InvalidHexColor(String),

    #[error("invalid window id '{0}': must be 1..=128 printable ASCII chars without whitespace")]
    InvalidWindowId(String),

    #[error(
        "invalid widget id '{0}': must be 1..=64 lowercase ASCII alphanumeric chars, '-' or '_'"
    )]
    InvalidWidgetId(String),

    #[error(
        "invalid keyboard layout '{0}': expected 1..=32 lowercase ASCII alphanumeric chars, '-', '_', or comma-separated layouts"
    )]
    InvalidKeyboardLayout(String),

    #[error("invalid color temperature {0}K: must be within 2500..=6500 Kelvin")]
    InvalidColorTemperature(u16),

    #[error(
        "invalid UI language '{0}': expected one of 'es-419', 'es-ES', 'qu', 'en', 'de', 'pt', 'fr', 'it'"
    )]
    InvalidUiLanguage(String),

    #[error("invalid workspace id {0}: must be >= 1")]
    InvalidWorkspaceId(u32),
    #[error("invalid special workspace name '{0}': expected 1-32 ASCII alphanumeric, '-', or '_'")]
    InvalidSpecialWorkspaceName(String),

    #[error(
        "invalid desktop app id '{0}': must be 1..=128 ASCII chars without path traversal, slashes, or whitespace"
    )]
    InvalidDesktopAppId(String),

    #[error("invalid dock mode '{0}': expected 'always', 'intellihide', or 'disabled'")]
    InvalidDockVisibilityMode(String),

    #[error(
        "invalid launcher style '{0}': expected 'classic', 'spotlight', 'categories', 'dock', 'smart-list', 'carousel', 'compact', or 'modular'"
    )]
    InvalidLauncherStyle(String),

    #[error("invalid motion preference '{0}': expected 'full', 'reduced', or 'disabled'")]
    InvalidMotionPreference(String),

    #[error(
        "invalid wallpaper transition '{0}': expected 'auto', 'crossfade_organic', 'radial_mist', 'prismatic_wipe', 'glacial_fracture', 'pixel_dissolve', or 'eclipse_iris'"
    )]
    InvalidWallpaperTransition(String),

    #[error(
        "invalid sound event '{0}': expected 'volume', 'startup', 'shutdown', 'lock', 'theme', or 'overlay'"
    )]
    InvalidSystemSoundEvent(String),

    #[error("invalid widget scale {0}%: must be within 50..=200")]
    InvalidWidgetScale(u16),

    #[error("invalid pet speed {0} px/s: must be within 20..=240")]
    InvalidPetSpeed(u16),

    #[error(
        "invalid pet asset path '{0}': expected a safe .gif or .webp path without traversal or control characters"
    )]
    InvalidPetAssetPath(String),

    #[error(
        "invalid pet motion mode '{0}': expected 'static', 'patrol', 'patrol_bottom', or 'patrol_wallpaper'"
    )]
    InvalidPetMotionMode(String),

    #[error(
        "invalid widget anchor '{0}': expected 'top_left', 'top_center', 'top_right', 'center', 'bottom_left', 'bottom_center', or 'bottom_right'"
    )]
    InvalidWidgetAnchor(String),

    #[error("invalid bar style '{0}': expected 'islands', 'full', or 'minimal'")]
    InvalidBarStyle(String),

    #[error(
        "invalid bar position '{0}': expected 'top', 'left', or 'right' ('bottom' is reserved for AetherDock)"
    )]
    InvalidBarPosition(String),

    #[error("invalid bar material mode '{0}': expected 'theme' or 'clean'")]
    InvalidBarMaterialMode(String),

    #[error("invalid bar material intensity {0}: must be within 0..=100")]
    InvalidBarMaterialIntensity(u8),

    #[error("invalid bar surface mode '{0}': expected 'clean', 'theme', or 'custom'")]
    InvalidBarSurfaceMode(String),

    #[error("invalid bar surface effect '{0}'")]
    InvalidBarSurfaceEffect(String),

    #[error("invalid bar color source '{0}': expected 'theme', 'native', or 'custom'")]
    InvalidBarColorSource(String),

    #[error("invalid bar motion mode '{0}': expected 'static' or 'ambient'")]
    InvalidBarMotionMode(String),

    #[error("invalid bar surface percentage {0}: must be within 0..=100")]
    InvalidBarSurfacePercent(u8),

    #[error("invalid bar scrim opacity {0}: must be within 50..=95")]
    InvalidBarScrimOpacity(u8),

    #[error(
        "invalid custom shader id '{0}': expected 1..=48 lowercase ASCII alphanumeric chars, '-' or '_' without path separators"
    )]
    InvalidCustomShaderId(String),

    #[error("invalid quick note text '{0}': must be 1..=140 printable chars without '<' or '>'")]
    InvalidQuickNote(String),

    #[error("quick notes limit reached: maximum {0} notes allowed")]
    QuickNoteLimitExceeded(usize),

    #[error("invalid weather location '{0}': must be 1..=80 safe printable characters")]
    InvalidWeatherLocation(String),

    #[error("invalid cursor size {0}px: must be within 16..=64")]
    InvalidCursorSize(u32),

    #[error(
        "invalid cursor theme name '{0}': must be 1..=128 safe printable chars without slashes or traversal"
    )]
    InvalidCursorThemeName(String),

    #[error(
        "invalid visualizer style '{0}': expected 'theme_default', 'liquid_wave', 'harmonic_bars', or 'minimal_line'"
    )]
    InvalidVisualizerStyle(String),

    #[error("invalid widget placement coordinate {0}: must be within 0..=1000 permille")]
    InvalidWidgetPlacementCoord(u16),

    #[error(
        "invalid palette_overrides.accents length {count}: must contain between 1 and 12 hex colors"
    )]
    InvalidAccentPalette { count: usize },

    #[error("invalid widget placement scale {0}%: must be within 75..=175")]
    InvalidWidgetPlacementScale(u16),

    #[error("invalid desktop widget kind '{0}'")]
    InvalidWidgetKind(String),

    #[error(
        "invalid widget layout preset '{0}': expected 'aether_classic', 'minimal_focus', 'system_monitor', or 'clean_canvas'"
    )]
    InvalidWidgetLayoutPreset(String),

    #[error("invalid crop rectangle {width}x{height}: width and height must be > 0")]
    InvalidCropRect { width: u32, height: u32 },

    #[error("crop rectangle exceeds captured image bounds ({width}x{height})")]
    CropRectOutOfBounds { width: u32, height: u32 },

    #[error("invalid annotation stroke width {0}px: must be within 2..=12")]
    InvalidAnnotationStrokeWidth(u8),

    #[error("invalid clock quote '{0}': must be at most 96 safe printable characters")]
    InvalidClockQuote(String),

    #[error(
        "unsafe relative path '{0}': must be a clean relative path without '..', leading '/', '\\\\', or control characters"
    )]
    UnsafeRelativePath(String),

    #[error("unsupported manifest schema_version: expected {expected}, found {found}")]
    UnsupportedSchemaVersion { expected: u32, found: u32 },

    #[error("unsupported IPC protocol_version: expected {expected}, found {found}")]
    UnsupportedProtocolVersion { expected: u32, found: u32 },

    #[error("IPC frame exceeds maximum size of {max_bytes} bytes (got {actual_bytes} bytes)")]
    FrameTooLarge {
        max_bytes: usize,
        actual_bytes: usize,
    },

    #[error("IPC NDJSON frame contains an embedded newline")]
    FrameContainsNewline,

    #[error("invalid declarative widget payload: {0}")]
    InvalidWidgetPayload(String),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}
