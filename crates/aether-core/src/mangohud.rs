use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::{HexColor, MonitorVrrMode};
use serde::{Deserialize, Serialize};

use crate::color::ThemePalette;
use crate::error::CoreError;
use crate::storage::{XdgPaths, write_atomic};

pub const MANGOHUD_GENERATED_FILENAME: &str = "MangoHud.conf";
pub const GAMING_HDR_VRR_STATE_FILENAME: &str = "gaming_hdr_vrr.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MangoHudOklchPalette {
    pub background: String,
    pub text: String,
    pub cpu: String,
    pub gpu: String,
    pub vram: String,
    pub ram: String,
    pub engine: String,
    pub frametime: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamingTelemetryConfig {
    #[serde(default = "default_true")]
    pub show_fps: bool,
    #[serde(default = "default_true")]
    pub show_frametime_graph: bool,
    #[serde(default)]
    pub show_hdr_indicator: bool,
    #[serde(default)]
    pub show_vrr_indicator: bool,
    #[serde(default)]
    pub gamescope_detected: bool,
    #[serde(default = "default_bg_alpha")]
    pub background_alpha: u8,
    #[serde(default = "default_hud_position")]
    pub position: String,
}

const fn default_true() -> bool {
    true
}

const fn default_bg_alpha() -> u8 {
    78
}

fn default_hud_position() -> String {
    "top-left".to_owned()
}

impl Default for GamingTelemetryConfig {
    fn default() -> Self {
        Self {
            show_fps: true,
            show_frametime_graph: true,
            show_hdr_indicator: true,
            show_vrr_indicator: true,
            gamescope_detected: false,
            background_alpha: default_bg_alpha(),
            position: default_hud_position(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayHdrVrrState {
    pub monitor: String,
    #[serde(default)]
    pub hdr_enabled: bool,
    #[serde(default)]
    pub vrr_mode: MonitorVrrMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub steam_app_id: Option<String>,
}

fn strip_hash_hex(hex: &HexColor) -> String {
    hex.as_str()
        .trim()
        .trim_start_matches('#')
        .to_ascii_uppercase()
}

#[must_use]
pub fn derive_mangohud_oklch_palette(palette: &ThemePalette) -> MangoHudOklchPalette {
    MangoHudOklchPalette {
        background: strip_hash_hex(&palette.material.surface),
        text: strip_hash_hex(&palette.material.on_surface),
        cpu: strip_hash_hex(&palette.material.primary),
        gpu: strip_hash_hex(&palette.material.secondary),
        vram: strip_hash_hex(&palette.material.tertiary),
        ram: strip_hash_hex(&palette.syntax.string),
        engine: strip_hash_hex(&palette.syntax.keyword),
        frametime: strip_hash_hex(&palette.syntax.function),
    }
}

#[must_use]
pub fn mangohud_generated_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir().join(MANGOHUD_GENERATED_FILENAME)
}

#[must_use]
pub fn gaming_hdr_vrr_state_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir()
        .join(GAMING_HDR_VRR_STATE_FILENAME)
}

#[must_use]
pub fn mangohud_env_vars(xdg: &XdgPaths) -> [(&'static str, String); 2] {
    [
        ("MANGOHUD", "1".to_owned()),
        (
            "MANGOHUD_CONFIGFILE",
            mangohud_generated_path(xdg).display().to_string(),
        ),
    ]
}

#[must_use]
pub fn detect_gamescope_session(
    wayland_display: Option<&str>,
    xdg_current_desktop: Option<&str>,
    gamescope_ws: Option<&str>,
) -> bool {
    if gamescope_ws.is_some_and(|v| !v.trim().is_empty()) {
        return true;
    }
    if wayland_display.is_some_and(|v| v.to_ascii_lowercase().contains("gamescope")) {
        return true;
    }
    xdg_current_desktop.is_some_and(|v| v.to_ascii_lowercase().contains("gamescope"))
}

#[must_use]
pub fn render_mangohud_config(
    theme_id: &str,
    palette: &ThemePalette,
    cfg: &GamingTelemetryConfig,
    hdr_vrr: Option<&DisplayHdrVrrState>,
) -> String {
    let colors = derive_mangohud_oklch_palette(palette);
    let alpha = f64::from(cfg.background_alpha.min(100)) / 100.0;
    let position = sanitize_hud_position(&cfg.position);
    let mut lines = vec![
        format!("position={position}"),
        format!("background_alpha={alpha:.2}"),
        "round_corners=8".to_owned(),
        format!("background_color={}", colors.background),
        format!("text_color={}", colors.text),
        format!("cpu_color={}", colors.cpu),
        format!("gpu_color={}", colors.gpu),
        format!("vram_color={}", colors.vram),
        format!("ram_color={}", colors.ram),
        format!("engine_color={}", colors.engine),
        format!("frametime_color={}", colors.frametime),
        "gpu_stats".to_owned(),
        "cpu_stats".to_owned(),
        "vram".to_owned(),
        "ram".to_owned(),
    ];
    if cfg.show_fps {
        lines.push("fps".to_owned());
        lines.push("fps_metrics=avg,0.01".to_owned());
    }
    if cfg.show_frametime_graph {
        lines.push("frame_timing=1".to_owned());
        lines.push("frametime".to_owned());
    }
    let mut badges: Vec<&str> = Vec::new();
    if cfg.show_hdr_indicator && hdr_vrr.is_some_and(|s| s.hdr_enabled) {
        lines.push("hdr".to_owned());
        badges.push("HDR");
    }
    if cfg.show_vrr_indicator && hdr_vrr.is_some_and(|s| !matches!(s.vrr_mode, MonitorVrrMode::Off))
    {
        badges.push("VRR");
    }
    if cfg.gamescope_detected {
        lines.push("winesync".to_owned());
        badges.push("GAMESCOPE");
    }
    let badge_suffix = if badges.is_empty() {
        String::new()
    } else {
        format!(" [{}]", badges.join(" | "))
    };
    lines.push(format!("custom_text=Aether {theme_id}{badge_suffix}"));
    lines.join("\n") + "\n"
}

fn sanitize_hud_position(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "top-right" => "top-right",
        "bottom-left" => "bottom-left",
        "bottom-right" => "bottom-right",
        "top-center" => "top-center",
        _ => "top-left",
    }
}

pub fn write_mangohud_config_atomic(
    xdg: &XdgPaths,
    theme_id: &str,
    palette: &ThemePalette,
    cfg: &GamingTelemetryConfig,
    hdr_vrr: Option<&DisplayHdrVrrState>,
) -> Result<PathBuf, CoreError> {
    let target = mangohud_generated_path(xdg);
    let rendered = render_mangohud_config(theme_id, palette, cfg, hdr_vrr);
    write_atomic(&target, rendered.as_bytes())?;
    Ok(target)
}

#[must_use]
pub fn load_hdr_vrr_states(path: &Path) -> Vec<DisplayHdrVrrState> {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<DisplayHdrVrrState>>(&raw).ok())
        .unwrap_or_default()
}

pub fn save_hdr_vrr_states_atomic(
    path: &Path,
    states: &[DisplayHdrVrrState],
) -> Result<(), CoreError> {
    let bytes = serde_json::to_vec_pretty(states).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic(path, &bytes)
}

pub fn upsert_hdr_vrr_state(
    states: &mut Vec<DisplayHdrVrrState>,
    monitor: &str,
    hdr: Option<bool>,
    vrr: Option<MonitorVrrMode>,
    steam_app_id: Option<String>,
) -> Result<DisplayHdrVrrState, CoreError> {
    let clean_mon = monitor.trim();
    if clean_mon.is_empty()
        || clean_mon.len() > 64
        || !clean_mon
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(CoreError::CatalogError(format!(
            "invalid monitor name '{monitor}'"
        )));
    }
    let clean_app = steam_app_id
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()));

    if let Some(existing) = states
        .iter_mut()
        .find(|s| s.monitor == clean_mon && s.steam_app_id == clean_app)
    {
        if let Some(h) = hdr {
            existing.hdr_enabled = h;
        }
        if let Some(v) = vrr {
            existing.vrr_mode = v;
        }
        return Ok(existing.clone());
    }

    let created = DisplayHdrVrrState {
        monitor: clean_mon.to_owned(),
        hdr_enabled: hdr.unwrap_or(false),
        vrr_mode: vrr.unwrap_or(MonitorVrrMode::FullscreenOnly),
        steam_app_id: clean_app,
    };
    states.push(created.clone());
    states.sort_by(|a, b| {
        a.monitor
            .cmp(&b.monitor)
            .then_with(|| a.steam_app_id.cmp(&b.steam_app_id))
    });
    Ok(created)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{OklchColor, derive_palette_from_seed};
    use aether_protocol::ThemeMode;

    #[test]
    fn generates_oklch_mangohud_config_atomically_without_touching_user_config()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let xdg = XdgPaths::from_roots(tmp.path().join("state"), tmp.path().join("cache"));
        let personal_dir = tmp.path().join("user_config/MangoHud");
        fs::create_dir_all(&personal_dir)?;
        let personal_conf = personal_dir.join("MangoHud.conf");
        fs::write(&personal_conf, "fps_limit=60\n")?;

        let palette =
            derive_palette_from_seed(OklchColor::new(0.62, 0.14, 150.0), ThemeMode::Dark)?;
        let cfg = GamingTelemetryConfig {
            gamescope_detected: true,
            ..GamingTelemetryConfig::default()
        };
        let hdr_vrr = DisplayHdrVrrState {
            monitor: "DP-1".to_owned(),
            hdr_enabled: true,
            vrr_mode: MonitorVrrMode::On,
            steam_app_id: Some("1091500".to_owned()),
        };

        let out_path =
            write_mangohud_config_atomic(&xdg, "evergreen", &palette, &cfg, Some(&hdr_vrr))?;
        let rendered = fs::read_to_string(&out_path)?;
        assert!(rendered.contains("frame_timing=1"));
        assert!(rendered.contains("background_color="));
        assert!(rendered.contains("frametime_color="));
        assert!(rendered.contains("hdr\n"));
        assert!(rendered.contains("Aether evergreen [HDR | VRR | GAMESCOPE]"));
        assert!(!rendered.contains('#'));
        assert_eq!(fs::read_to_string(&personal_conf)?, "fps_limit=60\n");

        let envs = mangohud_env_vars(&xdg);
        assert_eq!(envs[0], ("MANGOHUD", "1".to_owned()));
        assert_eq!(envs[1].0, "MANGOHUD_CONFIGFILE");
        assert!(envs[1].1.ends_with("MangoHud.conf"));
        Ok(())
    }

    #[test]
    fn persists_hdr_vrr_toggles_per_monitor_and_detects_gamescope()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let state_path = tmp.path().join(GAMING_HDR_VRR_STATE_FILENAME);
        let mut states = load_hdr_vrr_states(&state_path);
        assert!(states.is_empty());

        let updated = upsert_hdr_vrr_state(
            &mut states,
            "DP-1",
            Some(true),
            Some(MonitorVrrMode::On),
            Some("730".to_owned()),
        )?;
        assert!(updated.hdr_enabled);
        assert_eq!(updated.vrr_mode, MonitorVrrMode::On);
        save_hdr_vrr_states_atomic(&state_path, &states)?;

        let reloaded = load_hdr_vrr_states(&state_path);
        assert_eq!(reloaded.len(), 1);
        assert_eq!(reloaded[0].steam_app_id.as_deref(), Some("730"));
        assert!(upsert_hdr_vrr_state(&mut states, "../bad", None, None, None).is_err());

        assert!(detect_gamescope_session(Some("gamescope-0"), None, None));
        assert!(detect_gamescope_session(None, Some("gamescope"), None));
        assert!(!detect_gamescope_session(
            Some("wayland-1"),
            Some("Hyprland"),
            None
        ));
        Ok(())
    }
}
