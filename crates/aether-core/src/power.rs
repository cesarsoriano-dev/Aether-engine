use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const BATTERY_THRESHOLD_MIN_PERCENT: u8 = 20;
pub const BATTERY_THRESHOLD_RECOMMENDED_PERCENT: u8 = 80;
pub const BATTERY_THRESHOLD_MAX_PERCENT: u8 = 100;
pub const DEFAULT_POWER_SUPPLY_ROOT: &str = "/sys/class/power_supply";
pub const DEFAULT_ACPI_PLATFORM_ROOT: &str = "/sys/firmware/acpi";
pub const DEFAULT_PLATFORM_PROFILE_PATH: &str = "/sys/firmware/acpi/platform_profile";

const THRESHOLD_FILENAME: &str = "charge_control_end_threshold";
const PLATFORM_PROFILE_FILENAME: &str = "platform_profile";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TdpProfile {
    Eco,
    #[default]
    Balanced,
    Performance,
}

impl TdpProfile {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Eco => "eco",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }

    #[must_use]
    pub const fn acpi_platform_str(self) -> &'static str {
        match self {
            Self::Eco => "low-power",
            Self::Balanced => "balanced",
            Self::Performance => "performance",
        }
    }

    #[must_use]
    pub fn parse_label(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "eco" | "low-power" | "power-saver" | "quiet" => Some(Self::Eco),
            "balanced" | "normal" => Some(Self::Balanced),
            "performance" | "boost" | "turbo" => Some(Self::Performance),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PowerControlError {
    InvalidThreshold(u8),
    InvalidSysfsPath(PathBuf),
    UnsupportedNode(String),
    PermissionDenied(PathBuf),
    Io(String),
}

impl fmt::Display for PowerControlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidThreshold(v) => write!(
                f,
                "battery charge threshold {v}% out of range ({BATTERY_THRESHOLD_MIN_PERCENT}..={BATTERY_THRESHOLD_MAX_PERCENT}%)"
            ),
            Self::InvalidSysfsPath(p) => {
                write!(f, "rejected unsafe sysfs power node path: {}", p.display())
            }
            Self::UnsupportedNode(msg) => write!(f, "power control unsupported: {msg}"),
            Self::PermissionDenied(p) => {
                write!(f, "insufficient permissions to write {}", p.display())
            }
            Self::Io(msg) => write!(f, "power sysfs I/O error: {msg}"),
        }
    }
}

impl std::error::Error for PowerControlError {}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryChargeControlState {
    pub available: bool,
    pub writable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_percent: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub threshold_percent: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sysfs_node: Option<String>,
    #[serde(default)]
    pub tdp_profile: TdpProfile,
    pub platform_profile_available: bool,
    pub platform_profile_writable: bool,
}

pub fn validate_battery_threshold(percent: u8) -> Result<u8, PowerControlError> {
    if (BATTERY_THRESHOLD_MIN_PERCENT..=BATTERY_THRESHOLD_MAX_PERCENT).contains(&percent) {
        Ok(percent)
    } else {
        Err(PowerControlError::InvalidThreshold(percent))
    }
}

pub fn validate_sysfs_power_node(
    candidate: &Path,
    allowed_root: &Path,
) -> Result<PathBuf, PowerControlError> {
    if candidate
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(PowerControlError::InvalidSysfsPath(candidate.to_path_buf()));
    }
    let allowed_name = candidate
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n == THRESHOLD_FILENAME || n == PLATFORM_PROFILE_FILENAME);
    if !allowed_name {
        return Err(PowerControlError::InvalidSysfsPath(candidate.to_path_buf()));
    }
    let canon_root = fs::canonicalize(allowed_root)
        .map_err(|_| PowerControlError::InvalidSysfsPath(allowed_root.to_path_buf()))?;
    let canon_candidate = fs::canonicalize(candidate)
        .map_err(|_| PowerControlError::InvalidSysfsPath(candidate.to_path_buf()))?;
    if !canon_candidate.starts_with(&canon_root) {
        return Err(PowerControlError::InvalidSysfsPath(candidate.to_path_buf()));
    }
    Ok(canon_candidate)
}

#[must_use]
pub fn discover_battery_threshold_node(power_supply_root: &Path) -> Option<(String, PathBuf)> {
    let entries = fs::read_dir(power_supply_root).ok()?;
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .collect();
    names.sort();

    for name in names {
        let dir = power_supply_root.join(&name);
        let node = dir.join(THRESHOLD_FILENAME);
        if node.is_file() {
            return Some((name, node));
        }
    }
    None
}

#[must_use]
pub fn probe_power_control_state_in(
    power_supply_root: &Path,
    platform_profile_path: &Path,
) -> BatteryChargeControlState {
    let mut state = BatteryChargeControlState::default();

    if let Some((bat_name, node_path)) = discover_battery_threshold_node(power_supply_root) {
        state.available = true;
        state.battery_name = Some(bat_name.clone());
        state.sysfs_node = Some(node_path.display().to_string());
        state.threshold_percent = fs::read_to_string(&node_path)
            .ok()
            .and_then(|s| s.trim().parse::<u8>().ok())
            .map(|v| v.min(BATTERY_THRESHOLD_MAX_PERCENT));
        state.current_percent =
            fs::read_to_string(power_supply_root.join(&bat_name).join("capacity"))
                .ok()
                .and_then(|s| s.trim().parse::<u8>().ok())
                .map(|v| v.min(100));
        state.writable = OpenOptions::new().write(true).open(&node_path).is_ok();
    } else if let Ok(entries) = fs::read_dir(power_supply_root) {
        for entry in entries.flatten() {
            let cap_path = entry.path().join("capacity");
            if let Ok(raw) = fs::read_to_string(cap_path)
                && let Ok(pct) = raw.trim().parse::<u8>()
            {
                state.battery_name = entry.file_name().to_str().map(str::to_owned);
                state.current_percent = Some(pct.min(100));
                break;
            }
        }
    }

    if platform_profile_path.is_file() {
        state.platform_profile_available = true;
        state.platform_profile_writable = OpenOptions::new()
            .write(true)
            .open(platform_profile_path)
            .is_ok();
        if let Ok(raw) = fs::read_to_string(platform_profile_path)
            && let Some(parsed) = TdpProfile::parse_label(&raw)
        {
            state.tdp_profile = parsed;
        }
    }

    state
}

pub fn write_battery_threshold_in(
    power_supply_root: &Path,
    percent: u8,
) -> Result<u8, PowerControlError> {
    let valid = validate_battery_threshold(percent)?;
    let Some((_, node_path)) = discover_battery_threshold_node(power_supply_root) else {
        return Err(PowerControlError::UnsupportedNode(
            "no charge_control_end_threshold node found".to_owned(),
        ));
    };
    let safe_path = validate_sysfs_power_node(&node_path, power_supply_root)?;
    write_sysfs_string(&safe_path, &format!("{valid}\n"))?;
    Ok(valid)
}

pub fn apply_tdp_profile_in(
    platform_profile_path: &Path,
    allowed_root: &Path,
    profile: TdpProfile,
) -> Result<TdpProfile, PowerControlError> {
    if !platform_profile_path.is_file() {
        return Err(PowerControlError::UnsupportedNode(
            "ACPI platform_profile node not available".to_owned(),
        ));
    }
    let safe_path = validate_sysfs_power_node(platform_profile_path, allowed_root)?;
    write_sysfs_string(&safe_path, &format!("{}\n", profile.acpi_platform_str()))?;
    Ok(profile)
}

fn write_sysfs_string(path: &Path, content: &str) -> Result<(), PowerControlError> {
    let mut file = OpenOptions::new()
        .write(true)
        .truncate(false)
        .open(path)
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::PermissionDenied {
                PowerControlError::PermissionDenied(path.to_path_buf())
            } else {
                PowerControlError::Io(err.to_string())
            }
        })?;
    file.write_all(content.as_bytes()).map_err(|err| {
        if err.kind() == std::io::ErrorKind::PermissionDenied {
            PowerControlError::PermissionDenied(path.to_path_buf())
        } else {
            PowerControlError::Io(err.to_string())
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_threshold_range_validation_enforces_20_to_100() {
        assert!(validate_battery_threshold(0).is_err());
        assert!(validate_battery_threshold(19).is_err());
        assert_eq!(validate_battery_threshold(20), Ok(20));
        assert_eq!(
            validate_battery_threshold(BATTERY_THRESHOLD_RECOMMENDED_PERCENT),
            Ok(80)
        );
        assert_eq!(validate_battery_threshold(100), Ok(100));
        assert!(validate_battery_threshold(101).is_err());
    }

    #[test]
    fn sysfs_path_validation_rejects_traversal_and_unexpected_filenames()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("power_supply");
        let bat = root.join("BAT0");
        fs::create_dir_all(&bat)?;
        let valid_node = bat.join(THRESHOLD_FILENAME);
        fs::write(&valid_node, "100\n")?;
        let wrong_file = bat.join("uevent");
        fs::write(&wrong_file, "POWER_SUPPLY_NAME=BAT0\n")?;
        let outside = tmp.path().join(THRESHOLD_FILENAME);
        fs::write(&outside, "80\n")?;

        assert!(validate_sysfs_power_node(&valid_node, &root).is_ok());
        assert!(validate_sysfs_power_node(&wrong_file, &root).is_err());
        assert!(validate_sysfs_power_node(&outside, &root).is_err());
        assert!(
            validate_sysfs_power_node(&bat.join("../charge_control_end_threshold"), &root).is_err()
        );
        Ok(())
    }

    #[test]
    fn discovers_reads_writes_threshold_and_tdp_profiles_in_temp_sysfs()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let ps_root = tmp.path().join("power_supply");
        let bat = ps_root.join("BAT0");
        fs::create_dir_all(&bat)?;
        fs::write(bat.join("capacity"), "74\n")?;
        fs::write(bat.join(THRESHOLD_FILENAME), "100\n")?;

        let acpi_root = tmp.path().join("acpi");
        fs::create_dir_all(&acpi_root)?;
        let pp = acpi_root.join(PLATFORM_PROFILE_FILENAME);
        fs::write(&pp, "balanced\n")?;

        let before = probe_power_control_state_in(&ps_root, &pp);
        assert!(before.available);
        assert!(before.writable);
        assert_eq!(before.battery_name.as_deref(), Some("BAT0"));
        assert_eq!(before.current_percent, Some(74));
        assert_eq!(before.threshold_percent, Some(100));
        assert!(before.platform_profile_available);
        assert_eq!(before.tdp_profile, TdpProfile::Balanced);

        assert_eq!(write_battery_threshold_in(&ps_root, 80), Ok(80));
        assert_eq!(
            apply_tdp_profile_in(&pp, &acpi_root, TdpProfile::Eco),
            Ok(TdpProfile::Eco)
        );

        let after = probe_power_control_state_in(&ps_root, &pp);
        assert_eq!(after.threshold_percent, Some(80));
        assert_eq!(after.tdp_profile, TdpProfile::Eco);

        let empty_root = tmp.path().join("empty_ps");
        fs::create_dir_all(&empty_root)?;
        let missing_pp = acpi_root.join("missing_profile");
        let degraded = probe_power_control_state_in(&empty_root, &missing_pp);
        assert!(!degraded.available);
        assert!(!degraded.writable);
        assert!(!degraded.platform_profile_available);
        assert!(matches!(
            write_battery_threshold_in(&empty_root, 80),
            Err(PowerControlError::UnsupportedNode(_))
        ));
        Ok(())
    }
}
