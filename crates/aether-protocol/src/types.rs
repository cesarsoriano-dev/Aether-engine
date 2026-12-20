//! Validated domain newtypes for Aether Engine v2.1.

use std::fmt;
use std::str::FromStr;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::ProtocolError;

/// Validated theme identifier (e.g., `evergreen`, `catppuccin-mocha`).
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct ThemeId(String);

impl ThemeId {
    /// Creates a new validated `ThemeId`.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let valid_len = (1..=64).contains(&raw.len());
        let valid_chars = raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
        let valid_edges = raw
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && raw
                .bytes()
                .last()
                .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());

        if valid_len && valid_chars && valid_edges {
            Ok(Self(raw))
        } else {
            Err(ProtocolError::InvalidThemeId(raw))
        }
    }

    /// Returns the inner identifier slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for ThemeId {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<ThemeId> for String {
    fn from(value: ThemeId) -> Self {
        value.0
    }
}

impl FromStr for ThemeId {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl AsRef<str> for ThemeId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for ThemeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Validated Wayland output / monitor connector name (e.g., `DP-1`, `HDMI-A-1`, `eDP-1`).
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct MonitorName(String);

impl MonitorName {
    /// Creates a new validated `MonitorName`.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let valid_len = (1..=64).contains(&raw.len());
        let valid_chars = raw
            .bytes()
            .all(|b| b.is_ascii_graphic() && b != b'/' && b != b'\\' && b != b'.');

        if valid_len && valid_chars {
            Ok(Self(raw))
        } else {
            Err(ProtocolError::InvalidMonitorName(raw))
        }
    }

    /// Returns the inner monitor name slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for MonitorName {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<MonitorName> for String {
    fn from(value: MonitorName) -> Self {
        value.0
    }
}

impl FromStr for MonitorName {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl AsRef<str> for MonitorName {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for MonitorName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Validated hexadecimal sRGB/sRGBA color (`#RRGGBB` or `#RRGGBBAA`), normalized to lowercase.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct HexColor(String);

impl HexColor {
    /// Creates a new validated `HexColor`.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let Some(hex_digits) = raw.strip_prefix('#') else {
            return Err(ProtocolError::InvalidHexColor(raw));
        };

        let valid_len = hex_digits.len() == 6 || hex_digits.len() == 8;
        let valid_hex = hex_digits.bytes().all(|b| b.is_ascii_hexdigit());

        if valid_len && valid_hex {
            Ok(Self(raw.to_ascii_lowercase()))
        } else {
            Err(ProtocolError::InvalidHexColor(raw))
        }
    }

    /// Returns the normalized lowercase hex string (including leading `#`).
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for HexColor {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<HexColor> for String {
    fn from(value: HexColor) -> Self {
        value.0
    }
}

impl FromStr for HexColor {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl AsRef<str> for HexColor {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for HexColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Validated compositor window identifier (e.g., Hyprland `0x55a8f12c` or Niri `42`).
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct WindowId(String);

impl WindowId {
    /// Creates a new validated `WindowId`.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let valid_len = (1..=128).contains(&raw.len());
        let valid_chars = raw.bytes().all(|b| b.is_ascii_graphic());

        if valid_len && valid_chars {
            Ok(Self(raw))
        } else {
            Err(ProtocolError::InvalidWindowId(raw))
        }
    }

    /// Returns the inner window identifier slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for WindowId {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<WindowId> for String {
    fn from(value: WindowId) -> Self {
        value.0
    }
}

impl FromStr for WindowId {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl AsRef<str> for WindowId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for WindowId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Validated relative asset path guaranteed to be free of path traversal (`..`),
/// absolute roots, backslashes, or control characters.
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct SafeRelativePath(String);

impl SafeRelativePath {
    /// Creates a new validated `SafeRelativePath`.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();

        if raw.is_empty()
            || raw.starts_with('/')
            || raw.ends_with('/')
            || raw.contains('\\')
            || raw.bytes().any(|b| b.is_ascii_control())
        {
            return Err(ProtocolError::UnsafeRelativePath(raw));
        }

        for segment in raw.split('/') {
            if segment.is_empty() || segment == "." || segment == ".." {
                return Err(ProtocolError::UnsafeRelativePath(raw));
            }
        }

        Ok(Self(raw))
    }

    /// Returns the validated relative path slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for SafeRelativePath {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<SafeRelativePath> for String {
    fn from(value: SafeRelativePath) -> Self {
        value.0
    }
}

impl FromStr for SafeRelativePath {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl AsRef<str> for SafeRelativePath {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for SafeRelativePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Validated external widget identifier (e.g., `git-status`, `k8s_ctx`).
#[derive(
    Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(try_from = "String", into = "String")]
pub struct WidgetId(String);

impl WidgetId {
    /// Creates a new validated `WidgetId`.
    pub fn new(value: impl Into<String>) -> Result<Self, ProtocolError> {
        let raw = value.into();
        let valid_len = (1..=64).contains(&raw.len());
        let valid_chars = raw
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
        let valid_edges = raw
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
            && raw
                .bytes()
                .last()
                .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit());

        if valid_len && valid_chars && valid_edges {
            Ok(Self(raw))
        } else {
            Err(ProtocolError::InvalidWidgetId(raw))
        }
    }

    /// Returns the inner widget identifier slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for WidgetId {
    type Error = ProtocolError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<WidgetId> for String {
    fn from(value: WidgetId) -> Self {
        value.0
    }
}

impl FromStr for WidgetId {
    type Err = ProtocolError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::new(s)
    }
}

impl AsRef<str> for WidgetId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl fmt::Display for WidgetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
