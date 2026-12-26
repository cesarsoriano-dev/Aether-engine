use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use aether_protocol::{
    BarMaterialMode, BarPosition, BarStyle, BarSurfaceMode, DockVisibilityMode, HexColor,
    MotionPreference, ThemeId, UiLanguage,
};
use serde::{Deserialize, Serialize};

use crate::downloader::blake3_bytes_hex;
use crate::error::CoreError;
use crate::studio::sha256_hex;

pub const SHARE_RICE_SCHEME_HOST: &str = "aether://rice/";
pub const SHARE_RICE_V1_PREFIX: &str = "aether://rice/v1?";
pub const SHARE_RICE_VERSION: u32 = 1;
pub const MAX_SHARE_RICE_URI_BYTES: usize = 1024;
pub const MAX_SHARE_RICE_FIELDS: usize = 24;
pub const MAX_SHARE_RICE_RADIUS_PX: u16 = 48;
pub const MAX_SHARE_RICE_BLUR_SIZE: u8 = 24;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RiceShareProfile {
    pub theme_id: String,
    pub bar_position: BarPosition,
    pub bar_style: BarStyle,
    pub bar_surface_mode: BarSurfaceMode,
    pub bar_material_mode: BarMaterialMode,
    pub dock_mode: DockVisibilityMode,
    pub motion: MotionPreference,
    pub language: UiLanguage,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rounding_px: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blur_size: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accent_override: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DecodedRiceShare {
    pub version: u32,
    pub profile: RiceShareProfile,
    pub dropped_unsafe_fields: Vec<String>,
}

pub fn encode_share_rice_uri(profile: &RiceShareProfile) -> Result<String, CoreError> {
    let theme_id = ThemeId::new(&profile.theme_id)?;
    let mut params = vec![
        (
            "bar_material",
            bar_material_token(profile.bar_material_mode).to_owned(),
        ),
        (
            "bar_pos",
            bar_position_token(profile.bar_position).to_owned(),
        ),
        ("bar_style", bar_style_token(profile.bar_style).to_owned()),
        ("dock", dock_mode_token(profile.dock_mode).to_owned()),
        ("lang", percent_encode_component(profile.language.as_code())),
        ("motion", motion_token(profile.motion).to_owned()),
        (
            "surface_mode",
            bar_surface_mode_token(profile.bar_surface_mode).to_owned(),
        ),
        ("theme", percent_encode_component(theme_id.as_str())),
    ];

    if let Some(radius) = profile.rounding_px {
        if radius > MAX_SHARE_RICE_RADIUS_PX {
            return Err(CoreError::InvalidAetherUri(format!(
                "rounding_px {radius} exceeds maximum {MAX_SHARE_RICE_RADIUS_PX}"
            )));
        }
        params.push(("radius", radius.to_string()));
    }

    if let Some(blur) = profile.blur_size {
        if blur > MAX_SHARE_RICE_BLUR_SIZE {
            return Err(CoreError::InvalidAetherUri(format!(
                "blur_size {blur} exceeds maximum {MAX_SHARE_RICE_BLUR_SIZE}"
            )));
        }
        params.push(("blur", blur.to_string()));
    }

    if let Some(accent) = profile.accent_override.as_deref() {
        let parsed = HexColor::new(accent)?;
        params.push(("accent", percent_encode_component(parsed.as_str())));
    }

    params.sort_by(|a, b| a.0.cmp(b.0));
    let query = params
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("&");
    let uri = format!("{SHARE_RICE_V1_PREFIX}{query}");
    if uri.len() > MAX_SHARE_RICE_URI_BYTES {
        return Err(CoreError::InvalidAetherUri(format!(
            "encoded URI length {} exceeds maximum {MAX_SHARE_RICE_URI_BYTES} bytes",
            uri.len()
        )));
    }
    Ok(uri)
}

pub fn decode_share_rice_uri(uri: &str) -> Result<DecodedRiceShare, CoreError> {
    if uri.is_empty() || uri.len() > MAX_SHARE_RICE_URI_BYTES {
        return Err(CoreError::InvalidAetherUri(
            "share URI is empty or exceeds maximum length".to_owned(),
        ));
    }
    if uri
        .bytes()
        .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
        || uri.contains('#')
    {
        return Err(CoreError::InvalidAetherUri(
            "share URI contains disallowed whitespace, control characters, or fragment".to_owned(),
        ));
    }

    let rest = uri.strip_prefix(SHARE_RICE_SCHEME_HOST).ok_or_else(|| {
        CoreError::InvalidAetherUri("share URI must start with aether://rice/".to_owned())
    })?;
    let (version_seg, query) = rest.split_once('?').ok_or_else(|| {
        CoreError::InvalidAetherUri("share URI is missing query payload".to_owned())
    })?;
    if version_seg != "v1" {
        return Err(CoreError::InvalidAetherUri(format!(
            "unsupported share URI version '{version_seg}'"
        )));
    }
    if query.is_empty() {
        return Err(CoreError::InvalidAetherUri(
            "share URI query payload is empty".to_owned(),
        ));
    }

    let pairs: Vec<&str> = query.split('&').collect();
    if pairs.len() > MAX_SHARE_RICE_FIELDS {
        return Err(CoreError::InvalidAetherUri(format!(
            "share URI exceeds maximum field count ({MAX_SHARE_RICE_FIELDS})"
        )));
    }

    let mut allowed: BTreeMap<String, String> = BTreeMap::new();
    let mut dropped_set: BTreeSet<String> = BTreeSet::new();

    for pair in pairs {
        let (raw_key, raw_val) = pair.split_once('=').ok_or_else(|| {
            CoreError::InvalidAetherUri("malformed query pair in share URI".to_owned())
        })?;
        let key = raw_key.trim().to_ascii_lowercase();
        if !is_allowed_share_key(&key) {
            dropped_set.insert(sanitize_key_label(&key));
            continue;
        }
        let decoded_val = percent_decode_component(raw_val)?;
        if decoded_val.contains('/')
            || decoded_val.contains('\\')
            || decoded_val.contains("..")
            || decoded_val.bytes().any(|b| b.is_ascii_control())
        {
            return Err(CoreError::InvalidAetherUri(format!(
                "unsafe value rejected for field '{key}'"
            )));
        }
        if allowed.insert(key.clone(), decoded_val).is_some() {
            return Err(CoreError::InvalidAetherUri(format!(
                "duplicate field '{key}' in share URI"
            )));
        }
    }

    let profile = build_profile_from_map(&allowed)?;
    Ok(DecodedRiceShare {
        version: SHARE_RICE_VERSION,
        profile,
        dropped_unsafe_fields: dropped_set.into_iter().collect(),
    })
}

#[must_use]
pub fn render_share_rice_block_preview(uri: &str) -> String {
    let sha = sha256_hex(uri.as_bytes());
    let b3 = blake3_bytes_hex(uri.as_bytes());
    let mut bits = Vec::with_capacity(144);
    for hex_pair in sha
        .as_bytes()
        .chunks_exact(2)
        .chain(b3.as_bytes().chunks_exact(2))
    {
        let hi = hex_nibble(hex_pair[0]);
        let lo = hex_nibble(hex_pair[1]);
        let byte = (hi << 4) | lo;
        for shift in 0..8 {
            bits.push(((byte >> shift) & 1) == 1);
        }
    }

    let side = 12usize;
    let mut lines = Vec::new();
    lines.push("┌──────────────────────────┐".to_owned());
    for row_pair in 0..(side / 2) {
        let top_row = row_pair * 2;
        let bot_row = top_row + 1;
        let mut line = String::from("│ ");
        for col in 0..side {
            let top = bits.get(top_row * side + col).copied().unwrap_or(false);
            let bot = bits.get(bot_row * side + col).copied().unwrap_or(false);
            let glyph = match (top, bot) {
                (true, true) => "██",
                (true, false) => "▀▀",
                (false, true) => "▄▄",
                (false, false) => "  ",
            };
            line.push_str(glyph);
        }
        line.push_str(" │");
        lines.push(line);
    }
    lines.push("└──────────────────────────┘".to_owned());
    lines.push(
        "URI preview fingerprint (non-scannable; pipe URI to qrencode for camera QR)".to_owned(),
    );
    lines.join("\n")
}

fn build_profile_from_map(map: &BTreeMap<String, String>) -> Result<RiceShareProfile, CoreError> {
    let raw_theme = map.get("theme").ok_or_else(|| {
        CoreError::InvalidAetherUri("share URI is missing required 'theme' field".to_owned())
    })?;
    let theme_id = ThemeId::new(raw_theme)?.as_str().to_owned();

    let bar_position = parse_optional_enum(map, "bar_pos", BarPosition::Top)?;
    let bar_style = parse_optional_enum(map, "bar_style", BarStyle::FloatingIslands)?;
    let bar_surface_mode = parse_optional_enum(map, "surface_mode", BarSurfaceMode::Theme)?;
    let bar_material_mode = parse_optional_enum(map, "bar_material", BarMaterialMode::Theme)?;
    let dock_mode = parse_optional_enum(map, "dock", DockVisibilityMode::IntelliHide)?;
    let motion = parse_optional_enum(map, "motion", MotionPreference::Full)?;
    let language = parse_optional_enum(map, "lang", UiLanguage::EsLatam)?;

    let rounding_px = match map.get("radius") {
        Some(raw) => {
            let parsed: u16 = raw
                .parse()
                .map_err(|_| CoreError::InvalidAetherUri(format!("invalid radius '{raw}'")))?;
            if parsed > MAX_SHARE_RICE_RADIUS_PX {
                return Err(CoreError::InvalidAetherUri(format!(
                    "radius {parsed} exceeds maximum {MAX_SHARE_RICE_RADIUS_PX}"
                )));
            }
            Some(parsed)
        }
        None => None,
    };

    let blur_size = match map.get("blur") {
        Some(raw) => {
            let parsed: u8 = raw
                .parse()
                .map_err(|_| CoreError::InvalidAetherUri(format!("invalid blur '{raw}'")))?;
            if parsed > MAX_SHARE_RICE_BLUR_SIZE {
                return Err(CoreError::InvalidAetherUri(format!(
                    "blur {parsed} exceeds maximum {MAX_SHARE_RICE_BLUR_SIZE}"
                )));
            }
            Some(parsed)
        }
        None => None,
    };

    let accent_override = match map.get("accent") {
        Some(raw) => Some(HexColor::new(raw)?.as_str().to_owned()),
        None => None,
    };

    Ok(RiceShareProfile {
        theme_id,
        bar_position,
        bar_style,
        bar_surface_mode,
        bar_material_mode,
        dock_mode,
        motion,
        language,
        rounding_px,
        blur_size,
        accent_override,
    })
}

fn parse_optional_enum<T>(
    map: &BTreeMap<String, String>,
    key: &str,
    default_value: T,
) -> Result<T, CoreError>
where
    T: FromStr,
    T::Err: std::fmt::Display,
{
    match map.get(key) {
        Some(raw) => raw.parse::<T>().map_err(|err| {
            CoreError::InvalidAetherUri(format!("invalid value '{raw}' for '{key}': {err}"))
        }),
        None => Ok(default_value),
    }
}

fn is_allowed_share_key(key: &str) -> bool {
    matches!(
        key,
        "theme"
            | "bar_pos"
            | "bar_style"
            | "surface_mode"
            | "bar_material"
            | "dock"
            | "motion"
            | "lang"
            | "radius"
            | "blur"
            | "accent"
    )
}

fn sanitize_key_label(key: &str) -> String {
    let mut out = String::new();
    for ch in key.chars().take(32) {
        if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
            out.push(ch);
        }
    }
    if out.is_empty() {
        "unknown".to_owned()
    } else {
        out
    }
}

fn bar_position_token(pos: BarPosition) -> &'static str {
    match pos {
        BarPosition::Top => "top",
        BarPosition::Left => "left",
        BarPosition::Right => "right",
    }
}

fn bar_style_token(style: BarStyle) -> &'static str {
    match style {
        BarStyle::FloatingIslands => "islands",
        BarStyle::FullGlass => "full",
        BarStyle::MinimalPill => "minimal",
    }
}

fn bar_surface_mode_token(mode: BarSurfaceMode) -> &'static str {
    match mode {
        BarSurfaceMode::Clean => "clean",
        BarSurfaceMode::Theme => "theme",
        BarSurfaceMode::Custom => "custom",
    }
}

fn bar_material_token(mode: BarMaterialMode) -> &'static str {
    match mode {
        BarMaterialMode::Theme => "theme",
        BarMaterialMode::Clean => "clean",
    }
}

fn dock_mode_token(mode: DockVisibilityMode) -> &'static str {
    match mode {
        DockVisibilityMode::AlwaysVisible => "always",
        DockVisibilityMode::IntelliHide => "intellihide",
        DockVisibilityMode::Disabled => "disabled",
    }
}

fn motion_token(motion: MotionPreference) -> &'static str {
    match motion {
        MotionPreference::Full => "full",
        MotionPreference::Reduced => "reduced",
        MotionPreference::Disabled => "disabled",
    }
}

fn percent_encode_component(raw: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.') {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(byte >> 4)]));
            out.push(char::from(HEX[usize::from(byte & 0x0f)]));
        }
    }
    out
}

fn percent_decode_component(raw: &str) -> Result<String, CoreError> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut idx = 0usize;
    while idx < bytes.len() {
        if bytes[idx] == b'%' {
            if idx + 2 >= bytes.len() {
                return Err(CoreError::InvalidAetherUri(
                    "truncated percent-encoding in share URI".to_owned(),
                ));
            }
            let hi = decode_hex_strict(bytes[idx + 1])?;
            let lo = decode_hex_strict(bytes[idx + 2])?;
            let val = (hi << 4) | lo;
            if val == 0 {
                return Err(CoreError::InvalidAetherUri(
                    "NUL byte rejected in share URI".to_owned(),
                ));
            }
            out.push(val);
            idx += 3;
        } else {
            out.push(bytes[idx]);
            idx += 1;
        }
    }
    String::from_utf8(out)
        .map_err(|_| CoreError::InvalidAetherUri("non-UTF-8 value in share URI".to_owned()))
}

fn decode_hex_strict(byte: u8) -> Result<u8, CoreError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(CoreError::InvalidAetherUri(
            "invalid hex escape in share URI".to_owned(),
        )),
    }
}

fn hex_nibble(byte: u8) -> u8 {
    match byte {
        b'0'..=b'9' => byte - b'0',
        b'a'..=b'f' => byte - b'a' + 10,
        b'A'..=b'F' => byte - b'A' + 10,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_share_rice_uri_and_block_preview() -> Result<(), CoreError> {
        let profile = RiceShareProfile {
            theme_id: "evergreen".to_owned(),
            bar_position: BarPosition::Left,
            bar_style: BarStyle::MinimalPill,
            bar_surface_mode: BarSurfaceMode::Custom,
            bar_material_mode: BarMaterialMode::Clean,
            dock_mode: DockVisibilityMode::Disabled,
            motion: MotionPreference::Reduced,
            language: UiLanguage::En,
            rounding_px: Some(14),
            blur_size: Some(8),
            accent_override: Some("#7aa2f7".to_owned()),
        };
        let uri = encode_share_rice_uri(&profile)?;
        assert!(uri.starts_with(SHARE_RICE_V1_PREFIX));
        let decoded = decode_share_rice_uri(&uri)?;
        assert_eq!(decoded.version, 1);
        assert_eq!(decoded.profile, profile);
        assert!(decoded.dropped_unsafe_fields.is_empty());

        let p1 = render_share_rice_block_preview(&uri);
        let p2 = render_share_rice_block_preview(&uri);
        assert_eq!(p1, p2);
        assert!(p1.contains("non-scannable"));
        Ok(())
    }

    #[test]
    fn rejects_unknown_version_and_oversized_uri() {
        let v2 = "aether://rice/v2?theme=evergreen";
        let err_v2 = decode_share_rice_uri(v2).err().map(|e| e.to_string());
        assert!(err_v2.as_deref().is_some_and(|m| m.contains("v2")));

        let huge = format!(
            "{SHARE_RICE_V1_PREFIX}theme={}",
            "a".repeat(MAX_SHARE_RICE_URI_BYTES)
        );
        let err_huge = decode_share_rice_uri(&huge).err().map(|e| e.to_string());
        assert!(
            err_huge
                .as_deref()
                .is_some_and(|m| m.contains("maximum length"))
        );
    }

    #[test]
    fn sanitizes_unsafe_unknown_fields_and_rejects_traversal_values() -> Result<(), CoreError> {
        let uri = "aether://rice/v1?theme=evergreen&bar_pos=top&token=secret123&path=/etc/passwd&ssh_key=id_ed25519";
        let decoded = decode_share_rice_uri(uri)?;
        assert_eq!(decoded.profile.theme_id, "evergreen");
        assert_eq!(
            decoded.dropped_unsafe_fields,
            vec!["path", "ssh_key", "token"]
        );

        let traversal = "aether://rice/v1?theme=..%2Fetc";
        let err_trav = decode_share_rice_uri(traversal)
            .err()
            .map(|e| e.to_string());
        assert!(
            err_trav
                .as_deref()
                .is_some_and(|m| m.contains("unsafe value"))
        );
        Ok(())
    }
}
