use std::env;
use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use aether_protocol::{EffectsConfig, GeometryConfig, HexColor};

use crate::error::CompositorError;

pub const I3_THEME_CONF_FILENAME: &str = "aether-theme.conf";
pub const PICOM_CONF_FILENAME: &str = "picom.conf";
static I3_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PicomBackendKind {
    #[default]
    Glx,
    XRender,
}

impl PicomBackendKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Glx => "glx",
            Self::XRender => "xrender",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PicomToggle {
    #[default]
    Enabled,
    Disabled,
}

impl PicomToggle {
    #[must_use]
    pub const fn as_conf_bool(self) -> &'static str {
        match self {
            Self::Enabled => "true",
            Self::Disabled => "false",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct I3ClientColors {
    pub border: HexColor,
    pub background: HexColor,
    pub text: HexColor,
    pub indicator: HexColor,
    pub child_border: HexColor,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct I3ThemeConfig {
    pub geometry: GeometryConfig,
    pub focused: I3ClientColors,
    pub focused_inactive: I3ClientColors,
    pub unfocused: I3ClientColors,
    pub urgent: I3ClientColors,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PicomConfig {
    pub backend: PicomBackendKind,
    pub vsync: PicomToggle,
    pub shadows: PicomToggle,
    pub corner_radius: u16,
    pub shadow_radius: u16,
    pub shadow_opacity: f32,
    pub blur_enabled: PicomToggle,
    pub blur_strength: u8,
}

impl PicomConfig {
    #[must_use]
    pub const fn from_theme(geometry: &GeometryConfig, effects: &EffectsConfig) -> Self {
        let blur_enabled = if effects.blur_enabled {
            PicomToggle::Enabled
        } else {
            PicomToggle::Disabled
        };
        Self {
            backend: PicomBackendKind::Glx,
            vsync: PicomToggle::Enabled,
            shadows: PicomToggle::Enabled,
            corner_radius: geometry.rounding,
            shadow_radius: 14,
            shadow_opacity: 0.35,
            blur_enabled,
            blur_strength: effects.blur_size,
        }
    }
}

#[must_use]
pub fn default_i3_generated_dir() -> Option<PathBuf> {
    if let Ok(state_home) = env::var("XDG_STATE_HOME")
        && !state_home.is_empty()
    {
        return Some(
            PathBuf::from(state_home)
                .join("aether")
                .join("generated")
                .join("i3"),
        );
    }
    let home = env::var("HOME").ok().filter(|v| !v.is_empty())?;
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("aether")
            .join("generated")
            .join("i3"),
    )
}

#[must_use]
pub fn render_i3_theme_conf(cfg: &I3ThemeConfig) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "default_border pixel {}", cfg.geometry.border_size);
    let _ = writeln!(
        out,
        "default_floating_border pixel {}",
        cfg.geometry.border_size
    );
    let _ = writeln!(out, "gaps inner {}", cfg.geometry.gaps_in);
    let _ = writeln!(out, "gaps outer {}", cfg.geometry.gaps_out);
    write_client_color_line(&mut out, "client.focused", &cfg.focused);
    write_client_color_line(&mut out, "client.focused_inactive", &cfg.focused_inactive);
    write_client_color_line(&mut out, "client.unfocused", &cfg.unfocused);
    write_client_color_line(&mut out, "client.urgent", &cfg.urgent);
    out
}

#[must_use]
pub fn render_picom_conf(cfg: &PicomConfig) -> String {
    let mut out = String::new();
    let clamped_opacity = cfg.shadow_opacity.clamp(0.0, 1.0);
    let _ = writeln!(out, "backend = \"{}\";", cfg.backend.as_str());
    let _ = writeln!(out, "vsync = {};", cfg.vsync.as_conf_bool());
    let _ = writeln!(out, "shadow = {};", cfg.shadows.as_conf_bool());
    let _ = writeln!(out, "shadow-radius = {};", cfg.shadow_radius);
    let _ = writeln!(out, "shadow-opacity = {clamped_opacity:.2};");
    let _ = writeln!(out, "corner-radius = {};", cfg.corner_radius);
    let _ = writeln!(
        out,
        "blur-background = {};",
        cfg.blur_enabled.as_conf_bool()
    );
    if matches!(cfg.blur_enabled, PicomToggle::Enabled) {
        let strength = cfg.blur_strength.clamp(1, 20);
        let _ = writeln!(out, "blur-method = \"dual_kawase\";");
        let _ = writeln!(out, "blur-strength = {strength};");
    }
    out
}

pub fn write_i3_theme_conf_atomic(
    output_dir: &Path,
    cfg: &I3ThemeConfig,
) -> Result<PathBuf, CompositorError> {
    let path = output_dir.join(I3_THEME_CONF_FILENAME);
    let rendered = render_i3_theme_conf(cfg);
    write_atomic_file(&path, rendered.as_bytes())?;
    Ok(path)
}

pub fn write_picom_conf_atomic(
    output_dir: &Path,
    cfg: &PicomConfig,
) -> Result<PathBuf, CompositorError> {
    let path = output_dir.join(PICOM_CONF_FILENAME);
    let rendered = render_picom_conf(cfg);
    write_atomic_file(&path, rendered.as_bytes())?;
    Ok(path)
}

fn write_client_color_line(out: &mut String, label: &str, colors: &I3ClientColors) {
    let _ = writeln!(
        out,
        "{label} {} {} {} {} {}",
        colors.border.as_str(),
        colors.background.as_str(),
        colors.text.as_str(),
        colors.indicator.as_str(),
        colors.child_border.as_str()
    );
}

fn write_atomic_file(target: &Path, bytes: &[u8]) -> Result<(), CompositorError> {
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| CompositorError::SocketIo {
        path: parent.to_path_buf(),
        source,
    })?;
    let seq = I3_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("aether.conf");
    let tmp_path = parent.join(format!(".{name}.tmp.{}.{seq}", std::process::id()));

    let write_res = (|| -> Result<(), std::io::Error> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(source) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(CompositorError::SocketIo {
            path: tmp_path,
            source,
        });
    }

    if let Err(source) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(CompositorError::SocketIo {
            path: target.to_path_buf(),
            source,
        });
    }

    let dir = File::open(parent).map_err(|source| CompositorError::SocketIo {
        path: parent.to_path_buf(),
        source,
    })?;
    dir.sync_all().map_err(|source| CompositorError::SocketIo {
        path: parent.to_path_buf(),
        source,
    })?;
    Ok(())
}
