use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const DEFAULT_LEDS_SYSFS_ROOT: &str = "/sys/class/leds";
pub const OPENRGB_TIMEOUT_SECS: u64 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RgbTargetKind {
    SysfsMultiIntensity,
    SysfsColorHex,
    OpenRgbCli,
    QmkViaHint,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgbSyncTarget {
    pub kind: RgbTargetKind,
    pub path: PathBuf,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RgbSyncReport {
    pub hex: String,
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub sysfs_updated: usize,
    pub openrgb_invoked: bool,
    pub openrgb_succeeded: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub degraded_reason: Option<String>,
}

#[must_use]
pub fn parse_accent_hex_rgb(raw: &str) -> Option<(u8, u8, u8, String)> {
    let trimmed = raw.trim().trim_start_matches('#');
    if trimmed.len() != 6 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&trimmed[0..2], 16).ok()?;
    let g = u8::from_str_radix(&trimmed[2..4], 16).ok()?;
    let b = u8::from_str_radix(&trimmed[4..6], 16).ok()?;
    Some((r, g, b, trimmed.to_ascii_uppercase()))
}

#[must_use]
pub fn discover_sysfs_rgb_backlights_in(leds_root: &Path) -> Vec<RgbSyncTarget> {
    let Ok(entries) = fs::read_dir(leds_root) else {
        return Vec::new();
    };
    let mut targets = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let lower = name.to_ascii_lowercase();
        let is_rgb_or_kbd =
            lower.contains("kbd_backlight") || lower.contains("rgb") || lower.contains("keyboard");
        if !is_rgb_or_kbd {
            continue;
        }
        let dir = entry.path();
        let multi = dir.join("multi_intensity");
        if multi.is_file() {
            targets.push(RgbSyncTarget {
                kind: RgbTargetKind::SysfsMultiIntensity,
                path: multi,
                name,
            });
            continue;
        }
        let color_node = dir.join("color");
        if color_node.is_file() {
            targets.push(RgbSyncTarget {
                kind: RgbTargetKind::SysfsColorHex,
                path: color_node,
                name,
            });
        }
    }
    targets.sort_by(|a, b| a.name.cmp(&b.name));
    targets
}

#[must_use]
pub fn apply_sysfs_rgb_color_in(leds_root: &Path, r: u8, g: u8, b: u8, hex_no_hash: &str) -> usize {
    let targets = discover_sysfs_rgb_backlights_in(leds_root);
    let mut updated = 0usize;
    for target in targets {
        let payload = match target.kind {
            RgbTargetKind::SysfsMultiIntensity => format!("{r} {g} {b}\n"),
            RgbTargetKind::SysfsColorHex => format!("{hex_no_hash}\n"),
            RgbTargetKind::OpenRgbCli | RgbTargetKind::QmkViaHint => continue,
        };
        if fs::write(&target.path, payload.as_bytes()).is_ok() {
            updated += 1;
        }
    }
    updated
}

#[must_use]
pub fn build_openrgb_cli_args(hex_no_hash: &str) -> Vec<String> {
    vec![
        "--mode".to_owned(),
        "static".to_owned(),
        "--color".to_owned(),
        hex_no_hash.to_ascii_uppercase(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_accent_hex_and_updates_simulated_sysfs_rgb_backlights()
    -> Result<(), Box<dyn std::error::Error>> {
        let parsed = parse_accent_hex_rgb("#4c9a6e");
        assert_eq!(parsed, Some((0x4c, 0x9a, 0x6e, "4C9A6E".to_owned())));
        assert_eq!(parse_accent_hex_rgb("invalid"), None);

        let tmp = tempfile::tempdir()?;
        let multi_dir = tmp.path().join("asus::kbd_backlight");
        let hex_dir = tmp.path().join("system76_acpi::rgb_kbd");
        let ignored_dir = tmp.path().join("input0::capslock");
        fs::create_dir_all(&multi_dir)?;
        fs::create_dir_all(&hex_dir)?;
        fs::create_dir_all(&ignored_dir)?;
        fs::write(multi_dir.join("multi_intensity"), "0 0 0\n")?;
        fs::write(hex_dir.join("color"), "000000\n")?;
        fs::write(ignored_dir.join("brightness"), "0\n")?;

        let count = apply_sysfs_rgb_color_in(tmp.path(), 0x4c, 0x9a, 0x6e, "4C9A6E");
        assert_eq!(count, 2);
        assert_eq!(
            fs::read_to_string(multi_dir.join("multi_intensity"))?,
            "76 154 110\n"
        );
        assert_eq!(fs::read_to_string(hex_dir.join("color"))?, "4C9A6E\n");

        let args = build_openrgb_cli_args("4c9a6e");
        assert_eq!(args, vec!["--mode", "static", "--color", "4C9A6E"]);
        assert_eq!(
            apply_sysfs_rgb_color_in(&tmp.path().join("missing"), 1, 2, 3, "010203"),
            0
        );
        Ok(())
    }
}
