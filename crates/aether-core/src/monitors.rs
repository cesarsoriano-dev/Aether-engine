//! Visual Monitor Manager domain model, atomic `monitors.conf` renderer,
//! and reversible transaction snapshot for the 15-second confirmation guard.

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use aether_protocol::MonitorName;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::storage::{XdgPaths, write_atomic};

/// Mandatory automatic rollback window when a new monitor profile is not confirmed.
pub const MONITOR_CONFIRM_TIMEOUT: Duration = Duration::from_secs(15);

/// Variable Refresh Rate policy per Wayland output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VrrMode {
    Off,
    On,
    FullscreenOnly,
}

impl VrrMode {
    #[must_use]
    const fn hyprland_value(self) -> u8 {
        match self {
            Self::Off => 0,
            Self::On => 1,
            Self::FullscreenOnly => 2,
        }
    }
}

/// XWayland fractional scaling behavior preventing blurry upscaled games.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum XWaylandScaling {
    Default,
    ForceZeroScaling,
}

/// Validated layout, mode, refresh rate, scale, and VRR configuration for one output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonitorLayoutEntry {
    pub name: MonitorName,
    pub width: u32,
    pub height: u32,
    pub refresh_hz: f32,
    pub pos_x: i32,
    pub pos_y: i32,
    pub scale: f32,
    pub vrr: VrrMode,
}

impl MonitorLayoutEntry {
    /// Validates basic geometric and refresh-rate bounds.
    pub fn validate(&self) -> Result<(), CoreError> {
        let valid_dims = self.width > 0 && self.height > 0;
        let valid_hz = self.refresh_hz.is_finite() && self.refresh_hz >= 24.0;
        let valid_scale = self.scale.is_finite() && self.scale > 0.0 && self.scale <= 4.0;
        if valid_dims && valid_hz && valid_scale {
            Ok(())
        } else {
            Err(CoreError::InvalidDimensions {
                width: self.width,
                height: self.height,
            })
        }
    }
}

/// Complete multi-monitor display profile managed by the Visual Monitor Manager.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonitorProfile {
    pub outputs: Vec<MonitorLayoutEntry>,
    pub xwayland_scaling: XWaylandScaling,
}

impl MonitorProfile {
    /// Validates every output entry in the profile before touching disk.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.outputs.is_empty() {
            return Err(CoreError::InvalidDimensions {
                width: 0,
                height: 0,
            });
        }
        for output in &self.outputs {
            output.validate()?;
        }
        Ok(())
    }
}

/// Reversible atomic snapshot of `monitors.conf` enabling automatic 15-second rollback.
#[derive(Debug, Clone)]
pub struct MonitorTransactionSnapshot {
    target_path: PathBuf,
    previous_content: Option<Vec<u8>>,
}

impl MonitorTransactionSnapshot {
    /// Reverts `monitors.conf` atomically to its previous state (or removes it if newly created).
    pub fn revert(&self) -> Result<(), CoreError> {
        match &self.previous_content {
            Some(previous) => write_atomic(&self.target_path, previous),
            None => {
                if self.target_path.exists() {
                    fs::remove_file(&self.target_path).map_err(|source| CoreError::Io {
                        path: self.target_path.clone(),
                        source,
                    })?;
                }
                Ok(())
            }
        }
    }

    /// Returns the managed `monitors.conf` path.
    #[must_use]
    pub fn target_path(&self) -> &PathBuf {
        &self.target_path
    }
}

/// Renders a Hyprland-compatible `monitors.conf` including `force_zero_scaling`.
#[must_use]
pub fn render_hyprland_monitors_conf(profile: &MonitorProfile) -> String {
    let mut out = String::from("# Generated atomically by Aether Engine v2.1 Monitor Manager\n");
    for output in &profile.outputs {
        let _ = writeln!(
            out,
            "monitor = {},{}x{}@{:.2},{}x{},{:.2},vrr,{}",
            output.name,
            output.width,
            output.height,
            output.refresh_hz,
            output.pos_x,
            output.pos_y,
            output.scale,
            output.vrr.hyprland_value()
        );
    }

    let zero_scale = match profile.xwayland_scaling {
        XWaylandScaling::ForceZeroScaling => "true",
        XWaylandScaling::Default => "false",
    };
    let _ = writeln!(
        out,
        "\nxwayland {{\n    force_zero_scaling = {zero_scale}\n}}"
    );
    out
}

/// Renders an equivalent Niri KDL output configuration block.
#[must_use]
pub fn render_niri_outputs_kdl(profile: &MonitorProfile) -> String {
    let mut out = String::from("// Generated atomically by Aether Engine v2.1 Monitor Manager\n");
    for output in &profile.outputs {
        let _ = writeln!(out, "output \"{}\" {{", output.name);
        let _ = writeln!(
            out,
            "    mode \"{}x{}@{:.3}\"",
            output.width, output.height, output.refresh_hz
        );
        let _ = writeln!(out, "    scale {:.2}", output.scale);
        let _ = writeln!(out, "    position x={} y={}", output.pos_x, output.pos_y);
        if matches!(output.vrr, VrrMode::On | VrrMode::FullscreenOnly) {
            out.push_str("    variable-refresh-rate\n");
        }
        out.push_str("}\n");
    }
    out
}

/// Validates and atomically writes `monitors.conf`, returning a reversible snapshot.
pub fn apply_monitor_profile_atomic(
    xdg: &XdgPaths,
    profile: &MonitorProfile,
) -> Result<MonitorTransactionSnapshot, CoreError> {
    profile.validate()?;
    let target_path = xdg.state_generated_dir().join("monitors.conf");
    let previous_content = fs::read(&target_path).ok();
    let rendered = render_hyprland_monitors_conf(profile);
    write_atomic(&target_path, rendered.as_bytes())?;

    Ok(MonitorTransactionSnapshot {
        target_path,
        previous_content,
    })
}
