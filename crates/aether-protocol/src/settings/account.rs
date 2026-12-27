use std::fmt;

use schemars::{JsonSchema, r#gen::SchemaGenerator, schema::Schema};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use zeroize::Zeroizing;

pub const MAX_DISPLAY_NAME_LEN: usize = 64;
pub const MIN_AVATAR_CROP_ZOOM_MILLI: u32 = 1_000;
pub const MAX_AVATAR_CROP_ZOOM_MILLI: u32 = 3_000;
pub const MAX_AVATAR_CROP_OFFSET_MILLI: i32 = 1_000;

#[derive(Clone, Default, PartialEq, Eq)]
pub struct RedactedSecret(Zeroizing<String>);

impl RedactedSecret {
    #[must_use]
    pub fn new(value: impl Into<String>) -> Self {
        Self(Zeroizing::new(value.into()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn to_zeroizing(&self) -> Zeroizing<String> {
        Zeroizing::new(self.0.as_str().to_owned())
    }
}

impl fmt::Debug for RedactedSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[REDACTED]")
    }
}

impl Serialize for RedactedSecret {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0.as_str())
    }
}

impl<'de> Deserialize<'de> for RedactedSecret {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Ok(Self(Zeroizing::new(raw)))
    }
}

impl JsonSchema for RedactedSecret {
    fn schema_name() -> String {
        "RedactedSecret".to_owned()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        <String as JsonSchema>::json_schema(generator)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct AvatarCropOffset(i32);

impl AvatarCropOffset {
    pub fn from_f64(value: f64) -> Result<Self, String> {
        if !value.is_finite() {
            return Err("crop offset must be finite".to_owned());
        }
        let clamped = value.clamp(-1.0, 1.0);
        let scaled = (clamped * 1_000.0).round() as i32;
        Ok(Self(scaled.clamp(
            -MAX_AVATAR_CROP_OFFSET_MILLI,
            MAX_AVATAR_CROP_OFFSET_MILLI,
        )))
    }

    #[must_use]
    pub fn as_f64(self) -> f64 {
        f64::from(self.0) / 1_000.0
    }
}

impl TryFrom<f64> for AvatarCropOffset {
    type Error = String;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::from_f64(value)
    }
}

impl From<AvatarCropOffset> for f64 {
    fn from(value: AvatarCropOffset) -> Self {
        value.as_f64()
    }
}

impl JsonSchema for AvatarCropOffset {
    fn schema_name() -> String {
        "AvatarCropOffset".to_owned()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        <f64 as JsonSchema>::json_schema(generator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "f64", into = "f64")]
pub struct AvatarCropZoom(u32);

impl Default for AvatarCropZoom {
    fn default() -> Self {
        Self(MIN_AVATAR_CROP_ZOOM_MILLI)
    }
}

impl AvatarCropZoom {
    pub fn from_f64(value: f64) -> Result<Self, String> {
        if !value.is_finite() {
            return Err("crop zoom must be finite".to_owned());
        }
        let clamped = value.clamp(1.0, 3.0);
        let scaled = (clamped * 1_000.0).round() as u32;
        Ok(Self(scaled.clamp(
            MIN_AVATAR_CROP_ZOOM_MILLI,
            MAX_AVATAR_CROP_ZOOM_MILLI,
        )))
    }

    #[must_use]
    pub fn as_f64(self) -> f64 {
        f64::from(self.0) / 1_000.0
    }
}

impl TryFrom<f64> for AvatarCropZoom {
    type Error = String;

    fn try_from(value: f64) -> Result<Self, Self::Error> {
        Self::from_f64(value)
    }
}

impl From<AvatarCropZoom> for f64 {
    fn from(value: AvatarCropZoom) -> Self {
        value.as_f64()
    }
}

impl JsonSchema for AvatarCropZoom {
    fn schema_name() -> String {
        "AvatarCropZoom".to_owned()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        <f64 as JsonSchema>::json_schema(generator)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AvatarRingStyle {
    #[default]
    AccentRing,
    GlassRing,
    None,
}

const fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct UserProfileSettings {
    #[serde(default)]
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_static_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_thumb_path: Option<String>,
    #[serde(default)]
    pub avatar_is_animated: bool,
    #[serde(default)]
    pub avatar_ring_style: AvatarRingStyle,
    #[serde(default = "default_true")]
    pub show_avatar_on_lockscreen: bool,
    #[serde(default = "default_true")]
    pub sync_dot_face: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_password_changed_unix: Option<i64>,
}

impl Default for UserProfileSettings {
    fn default() -> Self {
        Self {
            display_name: String::new(),
            avatar_path: None,
            avatar_static_path: None,
            avatar_thumb_path: None,
            avatar_is_animated: false,
            avatar_ring_style: AvatarRingStyle::AccentRing,
            show_avatar_on_lockscreen: true,
            sync_dot_face: true,
            last_password_changed_unix: None,
        }
    }
}

impl UserProfileSettings {
    #[must_use]
    pub fn sanitize_display_name(raw: &str) -> String {
        let cleaned: String = raw
            .chars()
            .filter(|ch| !ch.is_control())
            .collect::<String>();
        let trimmed = cleaned.trim();
        trimmed.chars().take(MAX_DISPLAY_NAME_LEN).collect()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AccountSecuritySnapshot {
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_static_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub avatar_thumb_path: Option<String>,
    #[serde(default)]
    pub avatar_is_animated: bool,
    #[serde(default)]
    pub avatar_ring_style: AvatarRingStyle,
    #[serde(default = "default_true")]
    pub show_avatar_on_lockscreen: bool,
    #[serde(default = "default_true")]
    pub sync_dot_face: bool,
    #[serde(default)]
    pub compositor_name: String,
    #[serde(default)]
    pub display_server: String,
    #[serde(default)]
    pub keyboard_layout: String,
    #[serde(default = "default_true")]
    pub pam_available: bool,
    #[serde(default)]
    pub fingerprint_available: bool,
    #[serde(default)]
    pub fido2_available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_password_changed_display: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_password_changed_unix: Option<i64>,
    #[serde(default)]
    pub failed_unlock_count: u32,
    #[serde(default)]
    pub last_failed_unlock_unix: u64,
    #[serde(default)]
    pub backoff_remaining_secs: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PasswordChangeStatus {
    PasswordChanged,
    InvalidCurrentPassword,
    PolicyRejected { reason: String },
    ImmutableUserDatabase,
    BackoffActive { retry_after_secs: u64 },
    ReauthExpired,
    BackendUnavailable,
    BackendError { message: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacted_secret_never_exposes_plaintext_in_debug() {
        let secret = RedactedSecret::new("S3cr3t!Pass#42");
        let dbg = format!("{secret:?}");
        assert_eq!(dbg, "[REDACTED]");
        assert!(!dbg.contains("S3cr3t"));
        assert!(!dbg.contains("42"));
    }

    #[test]
    fn user_profile_settings_deserializes_with_defaults_from_empty_json() {
        let parsed: Result<UserProfileSettings, _> = serde_json::from_str("{}");
        assert!(parsed.is_ok());
        if let Ok(profile) = parsed {
            assert_eq!(profile.avatar_ring_style, AvatarRingStyle::AccentRing);
            assert!(profile.show_avatar_on_lockscreen);
            assert!(profile.sync_dot_face);
            assert!(!profile.avatar_is_animated);
            assert!(profile.avatar_path.is_none());
        }
    }

    #[test]
    fn crop_newtypes_reject_non_finite_and_clamp_ranges() {
        assert!(AvatarCropOffset::from_f64(f64::NAN).is_err());
        assert!(AvatarCropOffset::from_f64(f64::INFINITY).is_err());
        assert!(AvatarCropZoom::from_f64(f64::NEG_INFINITY).is_err());
        assert_eq!(
            AvatarCropOffset::from_f64(2.5).map(AvatarCropOffset::as_f64),
            Ok(1.0)
        );
        assert_eq!(
            AvatarCropOffset::from_f64(-9.0).map(AvatarCropOffset::as_f64),
            Ok(-1.0)
        );
        assert_eq!(
            AvatarCropZoom::from_f64(0.2).map(AvatarCropZoom::as_f64),
            Ok(1.0)
        );
        assert_eq!(
            AvatarCropZoom::from_f64(9.0).map(AvatarCropZoom::as_f64),
            Ok(3.0)
        );
    }
}
