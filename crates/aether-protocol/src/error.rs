//! Error types for `aether-protocol`.

use thiserror::Error;

/// Errors produced while validating protocol newtypes, theme manifests, or NDJSON IPC frames.
#[derive(Debug, Error)]
pub enum ProtocolError {
    /// Theme identifier failed format or length validation.
    #[error(
        "invalid theme id '{0}': must be 1..=64 lowercase ASCII alphanumeric chars, '-' or '_'"
    )]
    InvalidThemeId(String),

    /// Monitor name failed format or length validation.
    #[error(
        "invalid monitor name '{0}': must be 1..=64 printable ASCII chars without whitespace or path separators"
    )]
    InvalidMonitorName(String),

    /// Hex color failed `#RRGGBB` / `#RRGGBBAA` validation.
    #[error("invalid hex color '{0}': expected #RRGGBB or #RRGGBBAA")]
    InvalidHexColor(String),

    /// Window identifier failed format or length validation.
    #[error("invalid window id '{0}': must be 1..=128 printable ASCII chars without whitespace")]
    InvalidWindowId(String),

    /// Widget identifier failed format or length validation.
    #[error(
        "invalid widget id '{0}': must be 1..=64 lowercase ASCII alphanumeric chars, '-' or '_'"
    )]
    InvalidWidgetId(String),

    /// Keyboard layout failed XKB layout identifier validation.
    #[error(
        "invalid keyboard layout '{0}': expected 1..=32 lowercase ASCII alphanumeric chars, '-', '_', or comma-separated layouts"
    )]
    InvalidKeyboardLayout(String),

    /// Night-light color temperature is outside the safe Kelvin range (`2500..=6500`).
    #[error("invalid color temperature {0}K: must be within 2500..=6500 Kelvin")]
    InvalidColorTemperature(u16),

    /// UI language code is not one of the supported locales (`es-419`, `es-ES`, `qu`, `en`, `de`, `pt`, `fr`, `it`).
    #[error(
        "invalid UI language '{0}': expected one of 'es-419', 'es-ES', 'qu', 'en', 'de', 'pt', 'fr', 'it'"
    )]
    InvalidUiLanguage(String),

    /// Workspace identifier must be a positive non-zero integer (`>= 1`).
    #[error("invalid workspace id {0}: must be >= 1")]
    InvalidWorkspaceId(u32),

    /// Desktop application identifier failed format or security validation.
    #[error(
        "invalid desktop app id '{0}': must be 1..=128 ASCII chars without path traversal, slashes, or whitespace"
    )]
    InvalidDesktopAppId(String),

    /// Dock visibility mode string is not supported (`always`, `intellihide`, `disabled`).
    #[error("invalid dock mode '{0}': expected 'always', 'intellihide', or 'disabled'")]
    InvalidDockVisibilityMode(String),

    /// Motion preference string is not supported (`full`, `reduced`, `disabled`).
    #[error("invalid motion preference '{0}': expected 'full', 'reduced', or 'disabled'")]
    InvalidMotionPreference(String),

    /// System sound event string is not recognized.
    #[error(
        "invalid sound event '{0}': expected 'volume', 'startup', 'shutdown', 'lock', 'theme', or 'overlay'"
    )]
    InvalidSystemSoundEvent(String),

    /// Desktop widget scale percentage is outside safe bounds (`50..=200`).
    #[error("invalid widget scale {0}%: must be within 50..=200")]
    InvalidWidgetScale(u16),

    /// Animated desktop pet speed is outside safe bounds (`20..=240` px/s).
    #[error("invalid pet speed {0} px/s: must be within 20..=240")]
    InvalidPetSpeed(u16),

    /// Animated desktop pet asset path failed extension or security validation.
    #[error(
        "invalid pet asset path '{0}': expected a safe .gif or .webp path without traversal or control characters"
    )]
    InvalidPetAssetPath(String),

    /// Desktop pet motion mode string is not supported (`static`, `patrol`, `patrol_bottom`, `patrol_wallpaper`).
    #[error(
        "invalid pet motion mode '{0}': expected 'static', 'patrol', 'patrol_bottom', or 'patrol_wallpaper'"
    )]
    InvalidPetMotionMode(String),

    /// Desktop widget anchor string is not recognized.
    #[error(
        "invalid widget anchor '{0}': expected 'top_left', 'top_center', 'top_right', 'center', 'bottom_left', 'bottom_center', or 'bottom_right'"
    )]
    InvalidWidgetAnchor(String),

    /// Bar visual style string is not supported (`islands`, `full`, `minimal`).
    #[error("invalid bar style '{0}': expected 'islands', 'full', or 'minimal'")]
    InvalidBarStyle(String),

    /// Bar edge position string is not supported (`top`, `left`, `right`; `bottom` is reserved for AetherDock).
    #[error(
        "invalid bar position '{0}': expected 'top', 'left', or 'right' ('bottom' is reserved for AetherDock)"
    )]
    InvalidBarPosition(String),

    /// Quick note text failed length or HTML/control character validation.
    #[error("invalid quick note text '{0}': must be 1..=140 printable chars without '<' or '>'")]
    InvalidQuickNote(String),

    /// Quick notes list reached its maximum bound (`12`).
    #[error("quick notes limit reached: maximum {0} notes allowed")]
    QuickNoteLimitExceeded(usize),

    /// Weather city/location failed format or safety validation.
    #[error("invalid weather location '{0}': must be 1..=80 safe printable characters")]
    InvalidWeatherLocation(String),

    /// Cursor size in pixels is outside safe bounds (`16..=64`).
    #[error("invalid cursor size {0}px: must be within 16..=64")]
    InvalidCursorSize(u32),

    /// Cursor theme name failed length or path-safety validation.
    #[error(
        "invalid cursor theme name '{0}': must be 1..=128 safe printable chars without slashes or traversal"
    )]
    InvalidCursorThemeName(String),

    /// Audio visualizer style string is not supported (`theme_default`, `liquid_wave`, `harmonic_bars`, `minimal_line`).
    #[error(
        "invalid visualizer style '{0}': expected 'theme_default', 'liquid_wave', 'harmonic_bars', or 'minimal_line'"
    )]
    InvalidVisualizerStyle(String),

    /// Widget placement permille coordinate is outside `0..=1000`.
    #[error("invalid widget placement coordinate {0}: must be within 0..=1000 permille")]
    InvalidWidgetPlacementCoord(u16),

    /// Declarative `palette_overrides.accents` array violates the strict `1..=12` length bound.
    #[error(
        "invalid palette_overrides.accents length {count}: must contain between 1 and 12 hex colors"
    )]
    InvalidAccentPalette { count: usize },

    /// Widget placement scale percentage is outside `75..=175`.
    #[error("invalid widget placement scale {0}%: must be within 75..=175")]
    InvalidWidgetPlacementScale(u16),

    /// Native desktop widget kind string is not recognized.
    #[error("invalid desktop widget kind '{0}'")]
    InvalidWidgetKind(String),

    /// Desktop widget layout preset string is not recognized.
    #[error(
        "invalid widget layout preset '{0}': expected 'aether_classic', 'minimal_focus', 'system_monitor', or 'clean_canvas'"
    )]
    InvalidWidgetLayoutPreset(String),

    /// Crop rectangle had zero width or zero height.
    #[error("invalid crop rectangle {width}x{height}: width and height must be > 0")]
    InvalidCropRect { width: u32, height: u32 },

    /// Crop rectangle exceeded the captured image dimensions.
    #[error("crop rectangle exceeds captured image bounds ({width}x{height})")]
    CropRectOutOfBounds { width: u32, height: u32 },

    /// Annotation stroke width is outside safe bounds (`2..=12` px).
    #[error("invalid annotation stroke width {0}px: must be within 2..=12")]
    InvalidAnnotationStrokeWidth(u8),

    /// Clock motivational quote failed length or safety validation.
    #[error("invalid clock quote '{0}': must be at most 96 safe printable characters")]
    InvalidClockQuote(String),

    /// Relative path inside a theme package attempted traversal or used invalid characters.
    #[error(
        "unsafe relative path '{0}': must be a clean relative path without '..', leading '/', '\\\\', or control characters"
    )]
    UnsafeRelativePath(String),

    /// Manifest `schema_version` does not match the supported version.
    #[error("unsupported manifest schema_version: expected {expected}, found {found}")]
    UnsupportedSchemaVersion { expected: u32, found: u32 },

    /// IPC `protocol_version` does not match the supported version.
    #[error("unsupported IPC protocol_version: expected {expected}, found {found}")]
    UnsupportedProtocolVersion { expected: u32, found: u32 },

    /// Encoded or incoming NDJSON frame exceeds the 64 KiB security bound.
    #[error("IPC frame exceeds maximum size of {max_bytes} bytes (got {actual_bytes} bytes)")]
    FrameTooLarge {
        max_bytes: usize,
        actual_bytes: usize,
    },

    /// Incoming NDJSON line contained an embedded newline character.
    #[error("IPC NDJSON frame contains an embedded newline")]
    FrameContainsNewline,

    /// Underlying JSON serialization or deserialization error.
    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),
}
