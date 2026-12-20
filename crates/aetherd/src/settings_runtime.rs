//! System settings runtime controllers: Night Light (`hyprsunset`/`wlsunset`),
//! `net.hadess.PowerProfiles` via `zbus`, Caffeine D-Bus inhibitor, and atomic
//! `compositor_tokens.conf` generation, and the native Monitor Manager.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use aether_core::write_atomic;
use aether_protocol::ipc::{
    MonitorConfigOutcome, MonitorInfo, MonitorModeGroup, MonitorScale, MonitorVrrMode, RefreshRate,
};
use aether_protocol::{
    ActiveState, CaffeineMode, ColorTemperature, IpcCommand, IpcEvent, IpcEventPayload,
    MonitorName, NightLightState, PerformanceProfile,
};
use serde_json::Value as JsonValue;
use tokio::sync::Mutex;
use tracing::{debug, info, warn};
use zbus::Connection;
use zbus::zvariant::Value;

use crate::audio_visualizer::AudioVisualizerController;
use crate::error::DaemonError;
use crate::inhibitor::{
    InhibitorCookie, acquire_screensaver_inhibitor, release_screensaver_inhibitor,
};
use crate::sound_runtime::SoundRuntime;
use crate::state::{DaemonState, PendingMonitorConfig};

const POWER_PROFILES_SERVICE: &str = "net.hadess.PowerProfiles";
const POWER_PROFILES_PATH: &str = "/net/hadess/PowerProfiles";
const POWER_PROFILES_IFACE: &str = "net.hadess.PowerProfiles";
const DBUS_PROPERTIES_IFACE: &str = "org.freedesktop.DBus.Properties";
const CAFFEINE_INHIBIT_REASON: &str = "Aether Settings Hub Caffeine Mode";

/// Available Wayland gamma/night-light backend discovered in `$PATH`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NightLightBackend {
    Hyprsunset(PathBuf),
    Wlsunset(PathBuf),
}

/// Manages an owned `hyprsunset` or `wlsunset` child process without polling or leaks.
#[derive(Default)]
pub struct NightLightController {
    active_child: Option<Child>,
}

impl NightLightController {
    /// Creates an idle controller with no active child process.
    #[must_use]
    pub const fn new() -> Self {
        Self { active_child: None }
    }

    /// Applies `state`, preferring `hyprsunset` and falling back to `wlsunset`.
    /// Returns `DaemonError::NightLightUnavailable` if neither binary exists in `$PATH`.
    pub fn apply(&mut self, state: NightLightState) -> Result<(), DaemonError> {
        self.stop();

        let NightLightState::Enabled(temperature) = state else {
            return Ok(());
        };

        let path_env = env::var("PATH").ok();
        let backend = detect_night_light_backend(path_env.as_deref())
            .ok_or(DaemonError::NightLightUnavailable)?;

        let child = spawn_night_light_backend(&backend, temperature)?;
        self.active_child = Some(child);
        info!(kelvin = temperature.kelvin(), "applied Wayland night light");
        Ok(())
    }

    /// Stops any active night-light child process owned by this controller.
    pub fn stop(&mut self) {
        if let Some(mut child) = self.active_child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Drop for NightLightController {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Manages the manual Caffeine idle/screensaver inhibitor reusing `org.freedesktop.ScreenSaver`.
#[derive(Default)]
pub struct CaffeineController {
    cookie: Option<InhibitorCookie>,
}

impl CaffeineController {
    /// Creates an inactive Caffeine controller.
    #[must_use]
    pub const fn new() -> Self {
        Self { cookie: None }
    }

    /// Synchronizes the D-Bus screensaver inhibitor with `mode` (degrades gracefully headless).
    pub async fn apply(&mut self, mode: CaffeineMode) {
        match mode {
            CaffeineMode::Active => {
                if self.cookie.is_none() {
                    self.cookie = acquire_screensaver_inhibitor(CAFFEINE_INHIBIT_REASON).await;
                }
            }
            CaffeineMode::Inactive => {
                if let Some(cookie) = self.cookie.take() {
                    release_screensaver_inhibitor(cookie).await;
                }
            }
        }
    }
}

/// Combined runtime controllers stored outside `DaemonState` so async calls never block IPC reads.
#[derive(Default)]
pub struct RuntimeControllers {
    pub night_light: NightLightController,
    pub caffeine: CaffeineController,
    pub sound: SoundRuntime,
    pub audio_visualizer: AudioVisualizerController,
}

impl RuntimeControllers {
    /// Creates fresh runtime controllers.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            night_light: NightLightController::new(),
            caffeine: CaffeineController::new(),
            sound: SoundRuntime::new(),
            audio_visualizer: AudioVisualizerController::new(),
        }
    }
}

/// Synchronizes `PerformanceProfile` with `net.hadess.PowerProfiles` over the system D-Bus.
/// Degrades cleanly when `power-profiles-daemon` or the system bus is unavailable.
pub async fn sync_power_profile(profile: PerformanceProfile) {
    let Ok(connection) = Connection::system().await else {
        debug!("system D-Bus unavailable; skipping power profile sync");
        return;
    };

    let target = profile.as_dbus_profile();
    let result = connection
        .call_method(
            Some(POWER_PROFILES_SERVICE),
            POWER_PROFILES_PATH,
            Some(DBUS_PROPERTIES_IFACE),
            "Set",
            &(POWER_PROFILES_IFACE, "ActiveProfile", Value::from(target)),
        )
        .await;

    match result {
        Ok(_) => info!(profile = target, "synchronized net.hadess.PowerProfiles"),
        Err(err) => debug!(
            error = %err,
            profile = target,
            "net.hadess.PowerProfiles unavailable; persisted locally"
        ),
    }
}

/// Detects `hyprsunset` (preferred) or `wlsunset` (fallback) inside a colon-separated `PATH`.
#[must_use]
pub fn detect_night_light_backend(path_env: Option<&str>) -> Option<NightLightBackend> {
    let path_str = path_env?;
    if let Some(bin) = find_executable_in_path(path_str, "hyprsunset") {
        return Some(NightLightBackend::Hyprsunset(bin));
    }
    if let Some(bin) = find_executable_in_path(path_str, "wlsunset") {
        return Some(NightLightBackend::Wlsunset(bin));
    }
    None
}

/// Resolves the secondary border hex (6 chars, no `#`) for Hyprland's active border gradient.
/// Uses `secondary_color` for hybrid themes, or a darkened variant of `accent_color` for monochrome.
#[must_use]
fn resolve_border_secondary_hex(state: &ActiveState) -> String {
    let primary_hex = state.accent_color.as_str().trim_start_matches('#');
    if state.palette_harmony != aether_protocol::PaletteHarmony::Monochrome {
        if let Some(sec) = &state.secondary_color {
            return sec.as_str().trim_start_matches('#').to_owned();
        }
    }
    darken_hex_rgb(primary_hex, 0.42)
}

fn darken_hex_rgb(hex: &str, factor: f32) -> String {
    if hex.len() != 6 {
        return hex.to_owned();
    }
    let r = u8::from_str_radix(&hex[0..2], 16).unwrap_or(0);
    let g = u8::from_str_radix(&hex[2..4], 16).unwrap_or(0);
    let b = u8::from_str_radix(&hex[4..6], 16).unwrap_or(0);
    let scale = factor.clamp(0.0, 1.0);
    let dr = (f32::from(r) * scale).round() as u8;
    let dg = (f32::from(g) * scale).round() as u8;
    let db = (f32::from(b) * scale).round() as u8;
    format!("{dr:02x}{dg:02x}{db:02x}")
}

/// Resolves up to 10 `rgba(<hex>ee)` stops for Hyprland's rotating `col.active_border`.
#[must_use]
fn resolve_border_gradient_stops(state: &ActiveState) -> Vec<String> {
    if state.accents.len() >= 2 {
        return state
            .accents
            .iter()
            .take(10)
            .map(|c| format!("rgba({}ee)", c.as_str().trim_start_matches('#')))
            .collect();
    }
    let primary_rgb = state.accent_color.as_str().trim_start_matches('#');
    let secondary_rgb = resolve_border_secondary_hex(state);
    vec![
        format!("rgba({primary_rgb}ee)"),
        format!("rgba({secondary_rgb}ee)"),
    ]
}

/// Renders atomic `compositor_tokens.conf` content for Hyprland/compositor sourcing.
#[must_use]
pub fn render_compositor_tokens(state: &ActiveState) -> String {
    let layout = state.keyboard_layout.as_str();
    let accel = state.pointer_accel.as_compositor_token();
    let accent_rgb = state.accent_color.as_str().trim_start_matches('#');
    let secondary_rgb = resolve_border_secondary_hex(state);
    let border_stops = resolve_border_gradient_stops(state).join(" ");

    format!(
        "# Generated atomically by aetherd — do not edit manually\n\
         $aether_theme = {}\n\
         $aether_accent = rgb({accent_rgb})\n\
         $aether_primary = rgba({accent_rgb}ee)\n\
         $aether_secondary = rgba({secondary_rgb}ee)\n\
         $aether_kb_layout = {layout}\n\
         $aether_accel_profile = {accel}\n\
         \n\
         input {{\n\
             kb_layout = {layout}\n\
             accel_profile = {accel}\n\
         }}\n\
         \n\
         general {{\n\
             col.active_border = {border_stops} 45deg\n\
         }}\n\
         \n\
         animations {{\n\
             bezier = snappy, 0.16, 1, 0.3, 1\n\
             bezier = aether_linear, 0, 0, 1, 1\n\
             animation = borderangle, 1, 60, aether_linear, loop\n\
         }}\n\
         \n\
         # Hyprland 0.57+ adaptive glassmorphism layer blur rules (0% QML shader cost)\n\
         layerrule = blur on, match:namespace ^(aether:bar|aether:picker|aether:hub|aether:popover|aether:widget-popover|aether:osd|aether:launcher|aether:dock|aether:notifications|aether:clipboard)$\n\
         layerrule = ignore_alpha 0.25, match:namespace ^(aether:bar|aether:picker|aether:hub|aether:popover|aether:widget-popover|aether:osd|aether:launcher|aether:dock|aether:notifications|aether:clipboard)$\n\
         layerrule = blur_popups on, match:namespace ^(aether:bar|aether:picker|aether:hub|aether:launcher|aether:dock|aether:clipboard)$\n",
        state.active_theme.as_str()
    )
}

/// Renders atomic `compositor_tokens.lua` for Hyprland 0.57+ Lua (`hyprland.lua`) configurations.
#[must_use]
pub fn render_compositor_tokens_lua(state: &ActiveState) -> String {
    let lua_stops = resolve_border_gradient_stops(state)
        .into_iter()
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>()
        .join(", ");

    format!(
        "-- Generated atomically by aetherd — do not edit manually\n\
         hl.config({{\n\
             general = {{\n\
                 col = {{\n\
                     active_border = {{ colors = {{ {lua_stops} }}, angle = 45 }},\n\
                 }},\n\
             }},\n\
         }})\n\
         \n\
         hl.curve(\"snappy\", {{ type = \"bezier\", points = {{ {{ 0.16, 1.0 }}, {{ 0.3, 1.0 }} }} }})\n\
         hl.curve(\"aether_linear\", {{ type = \"bezier\", points = {{ {{ 0.0, 0.0 }}, {{ 1.0, 1.0 }} }} }})\n\
         hl.animation({{ leaf = \"borderangle\", enabled = true, speed = 60, bezier = \"aether_linear\", style = \"loop\" }})\n\
         \n\
         hl.layer_rule({{\n\
             name = \"aether_layer_blur\",\n\
             match = {{ namespace = \"^(aether:bar|aether:picker|aether:hub|aether:popover|aether:widget-popover|aether:osd|aether:launcher|aether:dock|aether:notifications|aether:clipboard)$\" }},\n\
             blur = true,\n\
             ignore_alpha = 0.25,\n\
         }})\n"
    )
}

/// Renders isolated `aether.conf` for Hyprland `.conf` sourcing (tokens, layer rules, and keybinds).
#[must_use]
pub fn render_aether_hypr_conf(state: &ActiveState) -> String {
    let base = render_compositor_tokens(state);
    format!(
        "{base}\n\
         # Aether Engine primary shell keybinds\n\
         bind = SUPER, Space, exec, aetherctl launcher toggle\n\
         bind = SUPER SHIFT, W, exec, aetherctl toggle-picker\n\
         bind = SUPER, comma, exec, aetherctl settings toggle\n"
    )
}

/// Renders isolated `aether.lua` for Hyprland 0.57+ Lua (`hyprland.lua`) sourcing.
#[must_use]
pub fn render_aether_hypr_lua(state: &ActiveState) -> String {
    let base = render_compositor_tokens_lua(state);
    format!(
        "{base}\n\
         -- Aether Engine primary shell keybinds\n\
         hl.bind(\"SUPER + Space\", hl.dsp.exec_cmd(\"aetherctl launcher toggle\"), {{\n\
             description = \"[Aether] App Launcher\",\n\
         }})\n\
         hl.bind(\"SUPER + SHIFT + W\", hl.dsp.exec_cmd(\"aetherctl toggle-picker\"), {{\n\
             description = \"[Aether] Fast Wallpaper & Theme Picker\",\n\
         }})\n\
         hl.bind(\"SUPER + comma\", hl.dsp.exec_cmd(\"aetherctl settings toggle\"), {{\n\
             description = \"[Aether] Settings Hub\",\n\
         }})\n"
    )
}

/// Renders atomic `hyprlock.conf` with active wallpaper blur, gradient input field, and themed clock.
#[must_use]
pub fn render_hyprlock_conf(state: &ActiveState) -> String {
    let accent_rgb = state.accent_color.as_str().trim_start_matches('#');
    let secondary_rgb = resolve_border_secondary_hex(state);
    let bg_path = state
        .wallpapers
        .values()
        .next()
        .and_then(|wp| wp.resolved_path.as_deref())
        .filter(|p| !p.is_empty())
        .unwrap_or("screenshot");
    let rounding = state.geometry.rounding;

    format!(
        "# Generated atomically by aetherd — do not edit manually\n\
         general {{\n\
             disable_loading_bar = true\n\
             hide_cursor = true\n\
             grace = 0\n\
         }}\n\
         \n\
         background {{\n\
             monitor =\n\
             path = {bg_path}\n\
             blur_passes = 3\n\
             blur_size = 8\n\
             noise = 0.0117\n\
             contrast = 0.95\n\
             brightness = 0.72\n\
             vibrancy = 0.20\n\
         }}\n\
         \n\
         label {{\n\
             monitor =\n\
             text = cmd[update:1000] echo \"$(date +\"%H:%M\")\"\n\
             color = rgba(e6dbdaff)\n\
             font_size = 92\n\
             font_family = JetBrainsMono Nerd Font Bold\n\
             position = 0, 120\n\
             halign = center\n\
             valign = center\n\
             shadow_passes = 2\n\
         }}\n\
         \n\
         label {{\n\
             monitor =\n\
             text = cmd[update:60000] echo \"$(date +\"%A, %d %B\")\"\n\
             color = rgba({accent_rgb}ee)\n\
             font_size = 18\n\
             font_family = JetBrainsMono Nerd Font\n\
             position = 0, 34\n\
             halign = center\n\
             valign = center\n\
         }}\n\
         \n\
         input-field {{\n\
             monitor =\n\
             size = 280, 48\n\
             outline_thickness = 2\n\
             dots_size = 0.28\n\
             dots_spacing = 0.22\n\
             dots_center = true\n\
             outer_color = rgba({accent_rgb}ee) rgba({secondary_rgb}ee) 45deg\n\
             inner_color = rgba(18, 12, 18, 0.78)\n\
             font_color = rgb(e6dbda)\n\
             fade_on_empty = false\n\
             placeholder_text = <span foreground=\"##c2adaa\">Contraseña...</span>\n\
             hide_input = false\n\
             rounding = {rounding}\n\
             check_color = rgba({secondary_rgb}ee)\n\
             fail_color = rgb(ef4444)\n\
             fail_text = <i>$FAIL <b>($ATTEMPTS)</b></i>\n\
             position = 0, -64\n\
             halign = center\n\
             valign = center\n\
         }}\n"
    )
}

fn find_executable_in_path(path_str: &str, binary_name: &str) -> Option<PathBuf> {
    env::split_paths(path_str)
        .map(|dir| dir.join(binary_name))
        .find(|candidate| is_regular_file(candidate))
}

fn is_regular_file(path: &Path) -> bool {
    path.is_file()
}

fn spawn_night_light_backend(
    backend: &NightLightBackend,
    temperature: ColorTemperature,
) -> Result<Child, DaemonError> {
    let kelvin = temperature.kelvin();
    let (binary, args): (&Path, Vec<String>) = match backend {
        NightLightBackend::Hyprsunset(path) => (path, vec!["-t".to_owned(), kelvin.to_string()]),
        NightLightBackend::Wlsunset(path) => {
            let low = kelvin.min(ColorTemperature::MAX_KELVIN.saturating_sub(1));
            let high = low.saturating_add(1);
            (
                path,
                vec![
                    "-t".to_owned(),
                    low.to_string(),
                    "-T".to_owned(),
                    high.to_string(),
                ],
            )
        }
    };

    Command::new(binary)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|source| DaemonError::Io {
            path: binary.to_path_buf(),
            source,
        })
}

// ---------------------------------------------------------------------------
// Native Monitor Manager (`hyprctl monitors -j` + 10 s safe-revert confirmation)
// ---------------------------------------------------------------------------

const HYPRCTL_BINARY: &str = "hyprctl";
const MONITOR_CONFIRM_WINDOW_SECS: u8 = 10;
const MONITOR_FILE_HEADER: &str = "Generated by Aether Monitor Manager (confirmed modes only)";

/// Placement of an output inside the compositor layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorPosition {
    Auto,
    At { x: i32, y: i32 },
}

impl MonitorPosition {
    fn as_token(self) -> String {
        match self {
            Self::Auto => "auto".to_owned(),
            Self::At { x, y } => format!("{x}x{y}"),
        }
    }
}

/// Fully resolved output rule: mode, placement, scale and VRR policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitorRule {
    pub monitor: MonitorName,
    pub width: u32,
    pub height: u32,
    pub refresh: RefreshRate,
    pub position: MonitorPosition,
    pub scale: MonitorScale,
    pub vrr: MonitorVrrMode,
}

impl MonitorRule {
    fn mode_token(&self) -> String {
        format!(
            "{}x{}@{}",
            self.width,
            self.height,
            self.refresh.as_mode_token()
        )
    }

    fn hyprlang_rule(&self) -> String {
        format!(
            "{},{},{},{}",
            self.monitor.as_str(),
            self.mode_token(),
            self.position.as_token(),
            self.scale.as_scale_token()
        )
    }
}

/// Polymorphic compositor configuration dialect used to apply and persist monitor rules.
pub trait MonitorRuleDialect: Send + Sync {
    /// `hyprctl` argument vectors applying `rule` live.
    fn apply_invocations(&self, rule: &MonitorRule) -> Vec<Vec<String>>;
    /// Persistent configuration lines describing `rule`.
    fn persisted_lines(&self, rule: &MonitorRule) -> Vec<String>;
    /// Returns `true` when an existing persisted `line` is superseded by a rule for `monitor`.
    fn supersedes(&self, line: &str, monitor: &MonitorName) -> bool;
    /// File name created inside `$XDG_CONFIG_HOME/hypr/`.
    fn persisted_file_name(&self) -> &'static str;
    /// Line comment prefix of the dialect.
    fn comment_prefix(&self) -> &'static str;
}

/// Classic `hyprland.conf` dialect: `hyprctl keyword monitor …` + `hyprctl keyword misc:vrr …`.
pub struct HyprlangKeywordDialect;

impl MonitorRuleDialect for HyprlangKeywordDialect {
    fn apply_invocations(&self, rule: &MonitorRule) -> Vec<Vec<String>> {
        vec![
            vec![
                "keyword".to_owned(),
                "monitor".to_owned(),
                rule.hyprlang_rule(),
            ],
            vec![
                "keyword".to_owned(),
                "misc:vrr".to_owned(),
                rule.vrr.as_compositor_value().to_string(),
            ],
        ]
    }

    fn persisted_lines(&self, rule: &MonitorRule) -> Vec<String> {
        vec![
            format!("monitor = {}", rule.hyprlang_rule()),
            format!("misc:vrr = {}", rule.vrr.as_compositor_value()),
        ]
    }

    fn supersedes(&self, line: &str, monitor: &MonitorName) -> bool {
        let trimmed = line.trim_start();
        trimmed.starts_with(&format!("monitor = {},", monitor.as_str()))
            || trimmed.starts_with("misc:vrr")
    }

    fn persisted_file_name(&self) -> &'static str {
        "aether-monitors.conf"
    }

    fn comment_prefix(&self) -> &'static str {
        "#"
    }
}

/// Lua-configured Hyprland (0.57+ `hyprland.lua`): `hyprctl eval 'hl.monitor({…})'`.
pub struct HyprLuaEvalDialect;

impl HyprLuaEvalDialect {
    fn monitor_script(rule: &MonitorRule) -> String {
        format!(
            "hl.monitor({{ output = \"{}\", mode = \"{}\", position = \"{}\", scale = {}, vrr = {} }})",
            rule.monitor.as_str(),
            rule.mode_token(),
            rule.position.as_token(),
            rule.scale.as_scale_token(),
            rule.vrr.as_compositor_value()
        )
    }

    fn vrr_script(rule: &MonitorRule) -> String {
        format!(
            "hl.config({{ misc = {{ vrr = {} }} }})",
            rule.vrr.as_compositor_value()
        )
    }
}

impl MonitorRuleDialect for HyprLuaEvalDialect {
    fn apply_invocations(&self, rule: &MonitorRule) -> Vec<Vec<String>> {
        vec![
            vec!["eval".to_owned(), Self::monitor_script(rule)],
            vec!["eval".to_owned(), Self::vrr_script(rule)],
        ]
    }

    fn persisted_lines(&self, rule: &MonitorRule) -> Vec<String> {
        vec![Self::monitor_script(rule), Self::vrr_script(rule)]
    }

    fn supersedes(&self, line: &str, monitor: &MonitorName) -> bool {
        line.contains(&format!("output = \"{}\"", monitor.as_str()))
            || line.trim_start().starts_with("hl.config({ misc = { vrr")
    }

    fn persisted_file_name(&self) -> &'static str {
        "aether-monitors.lua"
    }

    fn comment_prefix(&self) -> &'static str {
        "--"
    }
}

/// Selects the dialect matching the user's compositor config (`hyprland.lua` wins, as in Hyprland).
#[must_use]
pub fn detect_monitor_dialect(config_home: &Path) -> Box<dyn MonitorRuleDialect> {
    if config_home.join("hypr").join("hyprland.lua").is_file() {
        Box::new(HyprLuaEvalDialect)
    } else {
        Box::new(HyprlangKeywordDialect)
    }
}

/// Failures surfaced to clients as `IpcEventPayload::Error`.
#[derive(Debug, thiserror::Error)]
pub enum MonitorManagerError {
    #[error("hyprctl unavailable: {0}")]
    HyprctlUnavailable(String),
    #[error("compositor rejected request: {0}")]
    HyprctlRejected(String),
    #[error("could not parse `hyprctl monitors -j`: {0}")]
    InvalidMonitorsJson(String),
    #[error("monitor '{0}' is not connected")]
    MonitorNotFound(String),
    #[error("mode {0} is not supported by this monitor")]
    UnsupportedMode(String),
    #[error("another monitor configuration is awaiting confirmation")]
    ConfirmationPending,
    #[error("no monitor configuration is awaiting confirmation")]
    NothingPending,
    #[error("failed to persist monitor configuration: {0}")]
    PersistFailed(String),
}

impl MonitorManagerError {
    const fn code(&self) -> &'static str {
        match self {
            Self::HyprctlUnavailable(_) => "hyprctl_unavailable",
            Self::HyprctlRejected(_) => "monitor_config_rejected",
            Self::InvalidMonitorsJson(_) => "monitors_json_invalid",
            Self::MonitorNotFound(_) => "monitor_not_found",
            Self::UnsupportedMode(_) => "monitor_mode_unsupported",
            Self::ConfirmationPending => "monitor_confirmation_pending",
            Self::NothingPending => "monitor_nothing_pending",
            Self::PersistFailed(_) => "monitor_persist_failed",
        }
    }
}

/// Parses one `availableModes` token such as `"1920x1080@144.00Hz"`.
#[must_use]
pub fn parse_mode_token(token: &str) -> Option<(u32, u32, RefreshRate)> {
    let (resolution, hz) = token.trim().split_once('@')?;
    let (width, height) = resolution.split_once('x')?;
    let hz = hz.trim_end_matches("Hz").parse::<f64>().ok()?;
    Some((
        width.parse().ok()?,
        height.parse().ok()?,
        RefreshRate::from_hz(hz).ok()?,
    ))
}

/// Groups mode tokens into unique resolutions (largest first) with refresh rates sorted descending.
#[must_use]
pub fn group_available_modes(tokens: &[String]) -> Vec<MonitorModeGroup> {
    let mut buckets: BTreeMap<(u32, u32), BTreeSet<RefreshRate>> = BTreeMap::new();
    for (width, height, rate) in tokens.iter().filter_map(|t| parse_mode_token(t)) {
        buckets.entry((width, height)).or_default().insert(rate);
    }
    let mut groups: Vec<MonitorModeGroup> = buckets
        .into_iter()
        .map(|((width, height), rates)| MonitorModeGroup {
            width,
            height,
            refresh_rates: rates.into_iter().rev().collect(),
        })
        .collect();
    groups.sort_by_key(|g| Reverse((u64::from(g.width) * u64::from(g.height), g.width)));
    groups
}

fn json_u32(raw: &JsonValue, key: &str) -> Option<u32> {
    raw.get(key)?.as_u64().and_then(|v| u32::try_from(v).ok())
}

fn json_i32(raw: &JsonValue, key: &str) -> i32 {
    raw.get(key)
        .and_then(JsonValue::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or_default()
}

fn convert_raw_monitor(raw: &JsonValue) -> Option<MonitorInfo> {
    let name = MonitorName::new(raw.get("name")?.as_str()?).ok()?;
    let width = json_u32(raw, "width")?;
    let height = json_u32(raw, "height")?;
    let refresh_rate = RefreshRate::from_hz(raw.get("refreshRate")?.as_f64()?).ok()?;
    let scale = MonitorScale::from_factor(raw.get("scale")?.as_f64()?).ok()?;
    let tokens: Vec<String> = raw
        .get("availableModes")
        .and_then(JsonValue::as_array)
        .map(|modes| {
            modes
                .iter()
                .filter_map(JsonValue::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    let mut modes = group_available_modes(&tokens);
    if modes.is_empty() {
        modes.push(MonitorModeGroup {
            width,
            height,
            refresh_rates: vec![refresh_rate],
        });
    }
    Some(MonitorInfo {
        name,
        description: raw
            .get("description")
            .and_then(JsonValue::as_str)
            .unwrap_or_default()
            .to_owned(),
        width,
        height,
        refresh_rate,
        scale,
        x: json_i32(raw, "x"),
        y: json_i32(raw, "y"),
        modes,
    })
}

/// Parses the full `hyprctl monitors -j` payload into validated [`MonitorInfo`] snapshots.
pub fn parse_monitors_json(json: &str) -> Result<Vec<MonitorInfo>, MonitorManagerError> {
    let raw: Vec<JsonValue> = serde_json::from_str(json)
        .map_err(|err| MonitorManagerError::InvalidMonitorsJson(err.to_string()))?;
    Ok(raw.iter().filter_map(convert_raw_monitor).collect())
}

/// Merges `rule` into an existing persisted monitor file, replacing superseded lines.
#[must_use]
pub fn merge_persisted_rules(
    dialect: &dyn MonitorRuleDialect,
    existing: &str,
    rule: &MonitorRule,
) -> String {
    let header = format!("{} {MONITOR_FILE_HEADER}", dialect.comment_prefix());
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|line| !line.trim().is_empty() && line.trim() != header)
        .filter(|line| !dialect.supersedes(line, &rule.monitor))
        .map(str::to_owned)
        .collect();
    lines.extend(dialect.persisted_lines(rule));
    format!("{header}\n{}\n", lines.join("\n"))
}

fn is_safe_output_name(name: &MonitorName) -> bool {
    name.as_str()
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

async fn run_hyprctl(args: &[&str]) -> Result<String, MonitorManagerError> {
    let output = tokio::process::Command::new(HYPRCTL_BINARY)
        .args(args)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|err| MonitorManagerError::HyprctlUnavailable(err.to_string()))?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    if output.status.success() {
        Ok(stdout)
    } else {
        Err(MonitorManagerError::HyprctlRejected(
            stdout.trim().to_owned(),
        ))
    }
}

async fn apply_rule(
    dialect: &dyn MonitorRuleDialect,
    rule: &MonitorRule,
) -> Result<(), MonitorManagerError> {
    for invocation in dialect.apply_invocations(rule) {
        let args: Vec<&str> = invocation.iter().map(String::as_str).collect();
        let reply = run_hyprctl(&args).await?;
        if reply.trim() != "ok" {
            return Err(MonitorManagerError::HyprctlRejected(
                reply.trim().to_owned(),
            ));
        }
    }
    info!(rule = %rule.hyprlang_rule(), vrr = rule.vrr.as_compositor_value(), "applied monitor rule");
    Ok(())
}

async fn query_monitors() -> Result<(Vec<MonitorInfo>, MonitorVrrMode), MonitorManagerError> {
    let monitors = parse_monitors_json(&run_hyprctl(&["monitors", "-j"]).await?)?;
    let vrr = run_hyprctl(&["getoption", "misc:vrr", "-j"])
        .await
        .ok()
        .and_then(|json| serde_json::from_str::<JsonValue>(&json).ok())
        .and_then(|opt| opt.get("int").and_then(JsonValue::as_i64))
        .map_or(MonitorVrrMode::Off, MonitorVrrMode::from_compositor_value);
    Ok((monitors, vrr))
}

async fn refresh_and_broadcast_monitors(
    state: &Arc<Mutex<DaemonState>>,
) -> Result<(), MonitorManagerError> {
    let (monitors, vrr) = query_monitors().await?;
    state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::MonitorsRefreshed { monitors, vrr });
    Ok(())
}

fn previous_rule_for(current: &MonitorInfo, vrr: MonitorVrrMode) -> MonitorRule {
    MonitorRule {
        monitor: current.name.clone(),
        width: current.width,
        height: current.height,
        refresh: current.refresh_rate,
        position: MonitorPosition::At {
            x: current.x,
            y: current.y,
        },
        scale: current.scale,
        vrr,
    }
}

async fn apply_monitor_config(
    state: &Arc<Mutex<DaemonState>>,
    target: MonitorRule,
) -> Result<(), MonitorManagerError> {
    let not_found = || MonitorManagerError::MonitorNotFound(target.monitor.as_str().to_owned());
    if !is_safe_output_name(&target.monitor) {
        return Err(not_found());
    }
    let (monitors, current_vrr) = query_monitors().await?;
    let current = monitors
        .iter()
        .find(|m| m.name == target.monitor)
        .ok_or_else(not_found)?;
    let supported = current.modes.iter().any(|g| {
        g.width == target.width
            && g.height == target.height
            && g.refresh_rates.contains(&target.refresh)
    });
    if !supported {
        return Err(MonitorManagerError::UnsupportedMode(target.mode_token()));
    }

    let dialect = {
        let guard = state.lock().await;
        if guard
            .pending_monitor_name()
            .is_some_and(|m| *m != target.monitor)
        {
            return Err(MonitorManagerError::ConfirmationPending);
        }
        detect_monitor_dialect(guard.config_home_dir())
    };
    apply_rule(dialect.as_ref(), &target).await?;

    let monitor = target.monitor.clone();
    let pending = PendingMonitorConfig {
        previous: previous_rule_for(current, current_vrr),
        applied: target,
    };
    let token = {
        let mut guard = state.lock().await;
        let token = guard.begin_monitor_confirmation(pending);
        guard.broadcast_ephemeral(IpcEventPayload::MonitorConfigPendingConfirmation {
            monitor,
            remaining_secs: MONITOR_CONFIRM_WINDOW_SECS,
        });
        token
    };
    tokio::spawn(run_confirmation_countdown(Arc::clone(state), token));
    Ok(())
}

/// Single-shot 10 s countdown; exits immediately once confirmed, reverted or superseded.
async fn run_confirmation_countdown(state: Arc<Mutex<DaemonState>>, token: u64) {
    let mut remaining = MONITOR_CONFIRM_WINDOW_SECS;
    while remaining > 0 {
        tokio::time::sleep(Duration::from_secs(1)).await;
        remaining = remaining.saturating_sub(1);
        let mut guard = state.lock().await;
        if guard.pending_monitor_token() != Some(token) {
            return;
        }
        let monitor = guard.pending_monitor_name().cloned();
        if let (Some(monitor), true) = (monitor, remaining > 0) {
            guard.broadcast_ephemeral(IpcEventPayload::MonitorConfigPendingConfirmation {
                monitor,
                remaining_secs: remaining,
            });
        }
    }
    let expired = state.lock().await.take_pending_monitor_if_current(token);
    if let Some(pending) = expired {
        if let Err(err) = rollback_monitor_config(&state, pending).await {
            warn!(error = %err, "automatic monitor rollback failed");
        }
    }
}

async fn rollback_monitor_config(
    state: &Arc<Mutex<DaemonState>>,
    pending: PendingMonitorConfig,
) -> Result<(), MonitorManagerError> {
    let dialect = detect_monitor_dialect(state.lock().await.config_home_dir());
    let applied = apply_rule(dialect.as_ref(), &pending.previous).await;
    state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::MonitorConfigResolved {
            monitor: pending.applied.monitor,
            outcome: MonitorConfigOutcome::Reverted,
        });
    let _ = refresh_and_broadcast_monitors(state).await;
    applied
}

fn persist_monitor_rule(
    dialect: &dyn MonitorRuleDialect,
    config_home: &Path,
    rule: &MonitorRule,
) -> Result<PathBuf, MonitorManagerError> {
    let target = config_home.join("hypr").join(dialect.persisted_file_name());
    let existing = std::fs::read_to_string(&target).unwrap_or_default();
    let content = merge_persisted_rules(dialect, &existing, rule);
    write_atomic(&target, content.as_bytes())
        .map_err(|err| MonitorManagerError::PersistFailed(err.to_string()))?;
    Ok(target)
}

async fn confirm_monitor_config(
    state: &Arc<Mutex<DaemonState>>,
) -> Result<(), MonitorManagerError> {
    let (pending, config_home) = {
        let mut guard = state.lock().await;
        let pending = guard
            .take_pending_monitor()
            .ok_or(MonitorManagerError::NothingPending)?;
        (pending, guard.config_home_dir().to_path_buf())
    };
    let dialect = detect_monitor_dialect(&config_home);
    let persisted = persist_monitor_rule(dialect.as_ref(), &config_home, &pending.applied);
    state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::MonitorConfigResolved {
            monitor: pending.applied.monitor,
            outcome: MonitorConfigOutcome::Confirmed,
        });
    let path = persisted?;
    info!(path = %path.display(), "persisted confirmed monitor configuration");
    Ok(())
}

async fn revert_monitor_config(state: &Arc<Mutex<DaemonState>>) -> Result<(), MonitorManagerError> {
    let pending = state
        .lock()
        .await
        .take_pending_monitor()
        .ok_or(MonitorManagerError::NothingPending)?;
    rollback_monitor_config(state, pending).await
}

/// Routes Monitor Manager IPC commands; failures are returned as `IpcEventPayload::Error`.
pub async fn dispatch_monitor_command(
    command: IpcCommand,
    state: Arc<Mutex<DaemonState>>,
) -> Option<IpcEvent> {
    let result = match command {
        IpcCommand::RefreshMonitors => refresh_and_broadcast_monitors(&state).await,
        IpcCommand::ApplyMonitorConfig {
            monitor,
            width,
            height,
            refresh_hz,
            scale,
            vrr,
        } => {
            let target = MonitorRule {
                monitor,
                width,
                height,
                refresh: refresh_hz,
                position: MonitorPosition::Auto,
                scale,
                vrr,
            };
            apply_monitor_config(&state, target).await
        }
        IpcCommand::ConfirmMonitorConfig => confirm_monitor_config(&state).await,
        IpcCommand::RevertMonitorConfig => revert_monitor_config(&state).await,
        _ => Ok(()),
    };
    let err = result.err()?;
    let rev = state.lock().await.state_revision();
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::Error {
            code: err.code().to_owned(),
            message: err.to_string(),
        },
    ))
}

#[cfg(test)]
mod monitor_manager_tests {
    use super::{
        HyprLuaEvalDialect, HyprlangKeywordDialect, MonitorPosition, MonitorRule,
        group_available_modes, merge_persisted_rules, parse_mode_token,
    };
    use aether_protocol::MonitorName;
    use aether_protocol::ipc::{MonitorScale, MonitorVrrMode, RefreshRate};

    fn sample_rule() -> Option<MonitorRule> {
        Some(MonitorRule {
            monitor: MonitorName::new("eDP-1").ok()?,
            width: 1920,
            height: 1080,
            refresh: RefreshRate::from_hz(144.0).ok()?,
            position: MonitorPosition::Auto,
            scale: MonitorScale::from_factor(1.25).ok()?,
            vrr: MonitorVrrMode::On,
        })
    }

    #[test]
    fn parses_hyprland_mode_token_resolution() {
        let parsed = parse_mode_token("2560x1440@164.96Hz").map(|(w, h, _)| (w, h));
        assert_eq!(parsed, Some((2560, 1440)));
    }

    #[test]
    fn groups_refresh_rates_highest_first() {
        let tokens = vec![
            "1920x1080@60.00Hz".to_owned(),
            "1920x1080@144.00Hz".to_owned(),
            "1920x1080@120.00Hz".to_owned(),
        ];
        let rates: Vec<u32> = group_available_modes(&tokens)
            .first()
            .map(|g| g.refresh_rates.iter().map(|r| r.millihertz()).collect())
            .unwrap_or_default();
        assert_eq!(rates, vec![144_000, 120_000, 60_000]);
    }

    #[test]
    fn groups_largest_resolution_first() {
        let tokens = vec![
            "1280x720@60.00Hz".to_owned(),
            "2560x1440@60.00Hz".to_owned(),
        ];
        let first = group_available_modes(&tokens).first().map(|g| g.width);
        assert_eq!(first, Some(2560));
    }

    #[test]
    fn hyprlang_merge_replaces_previous_monitor_line() {
        let merged = sample_rule().map(|rule| {
            merge_persisted_rules(
                &HyprlangKeywordDialect,
                "monitor = eDP-1,1280x720@60.00,auto,1.00\n",
                &rule,
            )
        });
        assert_eq!(
            merged.as_deref(),
            Some(
                "# Generated by Aether Monitor Manager (confirmed modes only)\nmonitor = eDP-1,1920x1080@144.00,auto,1.25\nmisc:vrr = 1\n"
            )
        );
    }

    #[test]
    fn lua_dialect_renders_hl_monitor_call() {
        let lines = sample_rule()
            .map(|rule| super::MonitorRuleDialect::persisted_lines(&HyprLuaEvalDialect, &rule))
            .unwrap_or_default();
        assert_eq!(
            lines.first().map(String::as_str),
            Some(
                "hl.monitor({ output = \"eDP-1\", mode = \"1920x1080@144.00\", position = \"auto\", scale = 1.25, vrr = 1 })"
            )
        );
    }
}
