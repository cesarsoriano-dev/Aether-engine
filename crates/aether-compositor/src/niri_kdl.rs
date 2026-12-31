use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use aether_protocol::{
    EffectsConfig, GeometryConfig, HexColor, KeyboardLayout, PointerAccelProfile,
    SurfacePhilosophy, ThemeMode,
};

use crate::backend::{CompositorAction, FeatureToggle, SurgicalWindowRule};
use crate::error::CompositorError;

const KDL_FILENAME: &str = "niri_aether.kdl";
const DEFAULT_ACCENT: &str = "#4c9a6e";
const DEFAULT_INACTIVE_ALPHA: &str = "aa";
const DEFAULT_LIGHT_INACTIVE_COLOR: &str = "#52525b";
const DEFAULT_DARK_URGENT_COLOR: &str = "#f7768e";
const DEFAULT_LIGHT_URGENT_COLOR: &str = "#dc2626";
const INSERT_HINT_ALPHA: &str = "66";
const GRADIENT_ANGLE: u16 = 45;
const DEFAULT_COLUMN_PROPORTION: &str = "0.5";
const PRESET_PROPORTIONS: [&str; 4] = ["0.33333", "0.5", "0.66667", "1.0"];
const DARK_SHADOW_SOFTNESS: u16 = 30;
const DARK_SHADOW_SPREAD: u16 = 5;
const DARK_SHADOW_OFFSET_Y: i32 = 5;
const DARK_SHADOW_COLOR: &str = "#00000070";
const LIGHT_SHADOW_SOFTNESS: u16 = 16;
const LIGHT_SHADOW_SPREAD: u16 = 2;
const LIGHT_SHADOW_OFFSET_Y: i32 = 4;
const LIGHT_SHADOW_COLOR: &str = "#00000024";
const TAB_INDICATOR_WIDTH: u16 = 4;
const TAB_INDICATOR_GAP: u16 = 4;
const SETTINGS_HUB_WIDTH: &str = "0.55";
const SETTINGS_HUB_HEIGHT: &str = "0.65";
const FILES_WIDTH: &str = "0.62";
const FILES_HEIGHT: &str = "0.72";
const STUDIO_WIDTH: &str = "0.36";
const STUDIO_HEIGHT: &str = "0.78";
const MONITOR_WIDTH: &str = "0.29";
const MONITOR_HEIGHT: &str = "0.42";
const INSPECTOR_WIDTH: &str = "0.27";
const INSPECTOR_HEIGHT: &str = "0.36";
const CALCULATOR_WIDTH: &str = "0.24";
const CALCULATOR_HEIGHT: &str = "0.55";
const PULSE_WIDTH: &str = "0.32";
const PULSE_HEIGHT: &str = "0.55";
const DIALOG_WIDTH: &str = "0.36";
const DIALOG_HEIGHT: &str = "0.42";
const PICKER_WIDTH: &str = "0.5";
const PICKER_HEIGHT: &str = "0.55";
const DEFAULT_NIRI_GEOMETRY: GeometryConfig = GeometryConfig {
    rounding: 16,
    border_size: 2,
    gaps_in: 6,
    gaps_out: 12,
};
static KDL_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

const SETTINGS_HUB_TITLE: &str = r"^Aether Settings Hub$";
const AETHER_FILES_TITLE: &str = r"^AetherFiles( — .*)?$";
const THEME_STUDIO_TITLE: &str = r"^Aether Theme Studio$";
const MONITOR_MANAGER_TITLE: &str = r"^Aether Monitor Manager$";
const DEV_INSPECTOR_TITLE: &str = r"^Aether Dev Inspector$";
const SCREENSHOT_PIN_TITLE: &str = r"^Aether Screenshot Pin$";
const CALCULATOR_APPS: &str = r"^(gnome-calculator|org\.gnome\.Calculator|org\.kde\.kcalc|kcalc|qalculate-gtk|qalculate-qt|galculator|mate-calc|xfce4-calculator)$";
const PULSE_APPS: &str = r"^(pavucontrol|pavucontrol-qt|org\.pulseaudio\.pavucontrol)$";
const SYSTEM_DIALOG_APPS: &str = r"^(zenity|yad|kdialog|hyprpolkitagent|org\.kde\.polkit-kde-authentication-agent-1|nm-connection-editor|blueman-manager|nwg-displays|qt5ct|qt6ct)$";
const XDG_PORTAL_APPS: &str =
    r"^(xdg-desktop-portal-gtk|xdg-desktop-portal-kde|org\.gnome\.file-roller|file-roller|ark)$";
const FILE_PICKER_TITLES: &str = r"^(Open File|Save File|Save As|Choose Files|Choose Folder|Open Folder|Save Folder|Select a File|Select Folder|Select File|Confirm to replace files|File Operation Progress).*$";
const AETHER_LAYER_NAMESPACES: &str = r"^(aether:bar|aether:dock|aether:widgets|aether:notifications|aether:launcher|aether:hub|aether:popover|aether:widget-popover|aether:osd|aether:clipboard|aether:welcome|aether:screenshot-bar|aether:picker)$";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlurMode {
    Enabled,
    Disabled,
}

struct FloatingWindowRuleSpec<'a> {
    attribute: &'a str,
    pattern: &'a str,
    width: Option<&'a str>,
    height: Option<&'a str>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NiriTabPosition {
    #[default]
    Left,
    Top,
}

impl NiriTabPosition {
    #[must_use]
    pub const fn as_kdl_str(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Top => "top",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NiriThemeTokens {
    pub theme_mode: ThemeMode,
    pub active_color: Option<HexColor>,
    pub secondary_color: Option<HexColor>,
    pub inactive_color: Option<HexColor>,
    pub urgent_color: Option<HexColor>,
    pub tab_position: NiriTabPosition,
    pub surface_philosophy: SurfacePhilosophy,
    pub eco_mode: bool,
    pub blur_supported: bool,
}

impl Default for NiriThemeTokens {
    fn default() -> Self {
        Self {
            theme_mode: ThemeMode::Dark,
            active_color: None,
            secondary_color: None,
            inactive_color: None,
            urgent_color: None,
            tab_position: NiriTabPosition::Left,
            surface_philosophy: SurfacePhilosophy::AdaptiveGlass,
            eco_mode: false,
            blur_supported: true,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct ShadowProfile {
    softness: u16,
    spread: u16,
    offset_y: i32,
    color: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NiriKdlState {
    pub geometry: Option<GeometryConfig>,
    pub active_border_color: Option<HexColor>,
    pub secondary_border_color: Option<HexColor>,
    pub inactive_border_color: Option<HexColor>,
    pub urgent_border_color: Option<HexColor>,
    pub theme_mode: ThemeMode,
    pub tab_position: NiriTabPosition,
    pub surface_philosophy: SurfacePhilosophy,
    pub eco_mode: bool,
    pub blur_supported: bool,
    pub keyboard_layout: Option<KeyboardLayout>,
    pub pointer_accel: Option<PointerAccelProfile>,
    pub effects: Option<EffectsConfig>,
    pub surgical_rules: BTreeMap<String, SurgicalWindowRule>,
}

impl Default for NiriKdlState {
    fn default() -> Self {
        Self::new()
    }
}

impl NiriKdlState {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            geometry: None,
            active_border_color: None,
            secondary_border_color: None,
            inactive_border_color: None,
            urgent_border_color: None,
            theme_mode: ThemeMode::Dark,
            tab_position: NiriTabPosition::Left,
            surface_philosophy: SurfacePhilosophy::AdaptiveGlass,
            eco_mode: false,
            blur_supported: true,
            keyboard_layout: None,
            pointer_accel: None,
            effects: None,
            surgical_rules: BTreeMap::new(),
        }
    }

    pub fn apply_theme_tokens(&mut self, tokens: &NiriThemeTokens) -> bool {
        let mut mutated = false;
        mutated |= set_if_changed(&mut self.theme_mode, tokens.theme_mode);
        mutated |= set_if_changed(&mut self.tab_position, tokens.tab_position);
        mutated |= set_if_changed(&mut self.surface_philosophy, tokens.surface_philosophy);
        mutated |= set_if_changed(&mut self.eco_mode, tokens.eco_mode);
        mutated |= set_if_changed(&mut self.blur_supported, tokens.blur_supported);
        mutated |= set_if_changed(
            &mut self.secondary_border_color,
            tokens.secondary_color.clone(),
        );
        mutated |= set_if_changed(
            &mut self.inactive_border_color,
            tokens.inactive_color.clone(),
        );
        mutated |= set_if_changed(&mut self.urgent_border_color, tokens.urgent_color.clone());
        if let Some(active) = &tokens.active_color {
            mutated |= set_if_changed(&mut self.active_border_color, Some(active.clone()));
        }
        mutated
    }

    #[must_use]
    pub fn effective_blur_enabled(&self) -> bool {
        let effects_on = self
            .effects
            .as_ref()
            .is_none_or(|effects| effects.blur_enabled);
        effects_on
            && self.blur_supported
            && !self.eco_mode
            && self.surface_philosophy != SurfacePhilosophy::CrispFlat
    }

    pub fn apply_action(&mut self, action: &CompositorAction) -> bool {
        match action {
            CompositorAction::ApplyGeometry(geometry) => {
                if self.geometry.as_ref() == Some(geometry) {
                    false
                } else {
                    self.geometry = Some(geometry.clone());
                    true
                }
            }
            CompositorAction::ApplyEffects(effects) => {
                if self.effects.as_ref() == Some(effects) {
                    false
                } else {
                    self.effects = Some(effects.clone());
                    true
                }
            }
            CompositorAction::SetActiveBorderColor(color) => {
                if self.active_border_color.as_ref() == Some(color) {
                    false
                } else {
                    self.active_border_color = Some(color.clone());
                    true
                }
            }
            CompositorAction::SetKeyboardLayout(layout) => {
                if self.keyboard_layout.as_ref() == Some(layout) {
                    false
                } else {
                    self.keyboard_layout = Some(layout.clone());
                    true
                }
            }
            CompositorAction::SetPointerAccel(profile) => {
                if self.pointer_accel == Some(*profile) {
                    false
                } else {
                    self.pointer_accel = Some(*profile);
                    true
                }
            }
            CompositorAction::ApplySurgicalRule(rule) => self.record_surgical_rule(rule),
            CompositorAction::SwitchWorkspace(_) | CompositorAction::MoveWindowToWorkspace(_) => {
                false
            }
        }
    }

    fn record_surgical_rule(&mut self, rule: &SurgicalWindowRule) -> bool {
        let needs_kdl = rule.border_color.is_some()
            || rule.opacity_override.is_some()
            || (rule.floating_centered.is_some()
                && rule.window_id.as_str().parse::<u64>().is_err());
        if !needs_kdl {
            return false;
        }
        if self.surgical_rules.get(rule.window_id.as_str()) == Some(rule) {
            return false;
        }
        self.surgical_rules
            .insert(rule.window_id.as_str().to_owned(), rule.clone());
        true
    }
}

#[must_use]
pub fn default_niri_kdl_path() -> Option<PathBuf> {
    if let Ok(state_home) = env::var("XDG_STATE_HOME")
        && !state_home.is_empty()
    {
        return Some(
            PathBuf::from(state_home)
                .join("aether")
                .join("generated")
                .join(KDL_FILENAME),
        );
    }
    let home = env::var("HOME").ok().filter(|value| !value.is_empty())?;
    Some(
        PathBuf::from(home)
            .join(".local")
            .join("state")
            .join("aether")
            .join("generated")
            .join(KDL_FILENAME),
    )
}

#[must_use]
pub fn render_niri_kdl(state: &NiriKdlState) -> String {
    let mut out = String::new();
    append_input_block(&mut out, state);
    append_layout_block(&mut out, state);
    append_global_rounding_rule(&mut out, state);
    append_aether_window_rules(&mut out, state);
    append_utility_window_rules(&mut out, state);
    append_surgical_window_rules(&mut out, state);
    append_layer_effects(&mut out, state);
    out
}

pub fn ensure_niri_kdl_materialized(
    path: &Path,
    state: &NiriKdlState,
) -> Result<bool, CompositorError> {
    if path.is_file() {
        return Ok(false);
    }
    write_niri_kdl_atomic(path, state)?;
    Ok(true)
}

pub fn write_niri_kdl_atomic(path: &Path, state: &NiriKdlState) -> Result<(), CompositorError> {
    let rendered = render_niri_kdl(state);
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| CompositorError::SocketIo {
        path: parent.to_path_buf(),
        source,
    })?;

    let seq = KDL_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let base_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(KDL_FILENAME);
    let tmp_path = parent.join(format!(".{base_name}.tmp.{}.{seq}", std::process::id()));

    let write_res = write_and_sync_file(&tmp_path, rendered.as_bytes());
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }

    if let Err(source) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(CompositorError::SocketIo {
            path: path.to_path_buf(),
            source,
        });
    }

    let dir_handle = File::open(parent).map_err(|source| CompositorError::SocketIo {
        path: parent.to_path_buf(),
        source,
    })?;
    dir_handle
        .sync_all()
        .map_err(|source| CompositorError::SocketIo {
            path: parent.to_path_buf(),
            source,
        })
}

fn write_and_sync_file(path: &Path, bytes: &[u8]) -> Result<(), CompositorError> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|source| CompositorError::SocketIo {
            path: path.to_path_buf(),
            source,
        })?;
    file.write_all(bytes)
        .map_err(|source| CompositorError::SocketIo {
            path: path.to_path_buf(),
            source,
        })?;
    file.sync_all().map_err(|source| CompositorError::SocketIo {
        path: path.to_path_buf(),
        source,
    })
}

fn append_input_block(out: &mut String, state: &NiriKdlState) {
    if state.keyboard_layout.is_none() && state.pointer_accel.is_none() {
        return;
    }
    out.push_str("input {\n");
    if let Some(layout) = &state.keyboard_layout {
        let escaped = escape_kdl_string(layout.as_str());
        let _ = writeln!(out, "    keyboard {{");
        let _ = writeln!(out, "        xkb {{");
        let _ = writeln!(out, "            layout \"{escaped}\"");
        let _ = writeln!(out, "        }}");
        let _ = writeln!(out, "    }}");
    }
    if let Some(profile) = state.pointer_accel {
        let token = profile.as_compositor_token();
        let _ = writeln!(out, "    mouse {{");
        let _ = writeln!(out, "        accel-profile \"{token}\"");
        let _ = writeln!(out, "    }}");
        let _ = writeln!(out, "    touchpad {{");
        let _ = writeln!(out, "        accel-profile \"{token}\"");
        let _ = writeln!(out, "    }}");
    }
    out.push_str("}\n");
}

fn set_if_changed<T: PartialEq>(slot: &mut T, next: T) -> bool {
    if *slot == next {
        false
    } else {
        *slot = next;
        true
    }
}

fn append_layout_block(out: &mut String, state: &NiriKdlState) {
    let geometry = state.geometry.as_ref().unwrap_or(&DEFAULT_NIRI_GEOMETRY);
    let accent = active_accent_hex(state);
    let secondary = secondary_accent_hex(state);
    let inactive = resolved_inactive_hex(state, accent);
    let urgent = resolved_urgent_hex(state);

    out.push_str("layout {\n");
    let _ = writeln!(out, "    gaps {}", geometry.gaps_in);
    out.push_str("    struts {\n");
    let _ = writeln!(out, "        left {}", geometry.gaps_out);
    let _ = writeln!(out, "        right {}", geometry.gaps_out);
    let _ = writeln!(out, "        top {}", geometry.gaps_out);
    let _ = writeln!(out, "        bottom {}", geometry.gaps_out);
    out.push_str("    }\n");
    out.push_str("    default-column-width {\n");
    let _ = writeln!(out, "        proportion {DEFAULT_COLUMN_PROPORTION}");
    out.push_str("    }\n");
    append_preset_block(out, "preset-column-widths");
    append_preset_block(out, "preset-window-heights");
    out.push_str("    center-focused-column \"on-overflow\"\n");
    append_focus_and_border_block(
        out,
        geometry.border_size,
        accent,
        secondary,
        &inactive,
        urgent,
    );
    append_shadow_block(out, state);
    append_insert_hint_block(out, state, accent);
    append_tab_indicator_block(out, state, accent, secondary, &inactive, urgent);
    out.push_str("}\n");
}

fn append_focus_and_border_block(
    out: &mut String,
    border_size: u16,
    accent: &str,
    secondary: Option<&str>,
    inactive: &str,
    urgent: &str,
) {
    if border_size == 0 {
        out.push_str("    border {\n        off\n    }\n");
        out.push_str("    focus-ring {\n        off\n    }\n");
        return;
    }
    let escaped_inactive = escape_kdl_string(inactive);
    let escaped_urgent = escape_kdl_string(urgent);
    for section in ["border", "focus-ring"] {
        let _ = writeln!(out, "    {section} {{");
        let _ = writeln!(out, "        width {border_size}");
        append_color_or_gradient(out, "active", accent, secondary);
        let _ = writeln!(out, "        inactive-color \"{escaped_inactive}\"");
        let _ = writeln!(out, "        urgent-color \"{escaped_urgent}\"");
        out.push_str("    }\n");
    }
}

fn append_color_or_gradient(out: &mut String, prefix: &str, active: &str, secondary: Option<&str>) {
    let escaped_active = escape_kdl_string(active);
    if let Some(to) = secondary
        && !to.eq_ignore_ascii_case(active)
    {
        let escaped_to = escape_kdl_string(to);
        let _ = writeln!(
            out,
            "        {prefix}-gradient from=\"{escaped_active}\" to=\"{escaped_to}\" angle={GRADIENT_ANGLE}"
        );
    } else {
        let _ = writeln!(out, "        {prefix}-color \"{escaped_active}\"");
    }
}

fn append_shadow_block(out: &mut String, state: &NiriKdlState) {
    let effects_on = state
        .effects
        .as_ref()
        .is_none_or(|effects| effects.blur_enabled);
    if !effects_on || state.eco_mode {
        out.push_str("    shadow {\n        off\n    }\n");
        return;
    }
    let profile = shadow_profile_for_mode(state.theme_mode);
    out.push_str("    shadow {\n");
    out.push_str("        on\n");
    let _ = writeln!(out, "        softness {}", profile.softness);
    let _ = writeln!(out, "        spread {}", profile.spread);
    let _ = writeln!(out, "        offset x=0 y={}", profile.offset_y);
    let _ = writeln!(out, "        color \"{}\"", profile.color);
    out.push_str("    }\n");
}

fn append_insert_hint_block(out: &mut String, state: &NiriKdlState, accent: &str) {
    let effects_on = state
        .effects
        .as_ref()
        .is_none_or(|effects| effects.blur_enabled);
    if !effects_on {
        out.push_str("    insert-hint {\n        off\n    }\n");
        return;
    }
    let tinted = tint_hex_with_alpha(accent, INSERT_HINT_ALPHA);
    let escaped_tint = escape_kdl_string(&tinted);
    out.push_str("    insert-hint {\n");
    let _ = writeln!(out, "        color \"{escaped_tint}\"");
    out.push_str("    }\n");
}

fn append_tab_indicator_block(
    out: &mut String,
    state: &NiriKdlState,
    accent: &str,
    secondary: Option<&str>,
    inactive: &str,
    urgent: &str,
) {
    let escaped_inactive = escape_kdl_string(inactive);
    let escaped_urgent = escape_kdl_string(urgent);
    let position = state.tab_position.as_kdl_str();
    out.push_str("    tab-indicator {\n");
    out.push_str("        hide-when-single-tab\n");
    out.push_str("        place-within-column\n");
    let _ = writeln!(out, "        position \"{position}\"");
    let _ = writeln!(out, "        width {TAB_INDICATOR_WIDTH}");
    let _ = writeln!(out, "        gap {TAB_INDICATOR_GAP}");
    append_color_or_gradient(out, "active", accent, secondary);
    let _ = writeln!(out, "        inactive-color \"{escaped_inactive}\"");
    let _ = writeln!(out, "        urgent-color \"{escaped_urgent}\"");
    out.push_str("    }\n");
}

fn append_preset_block(out: &mut String, name: &str) {
    let _ = writeln!(out, "    {name} {{");
    for proportion in PRESET_PROPORTIONS {
        let _ = writeln!(out, "        proportion {proportion}");
    }
    out.push_str("    }\n");
}

fn append_global_rounding_rule(out: &mut String, state: &NiriKdlState) {
    let geometry = state.geometry.as_ref().unwrap_or(&DEFAULT_NIRI_GEOMETRY);
    out.push_str("window-rule {\n");
    let _ = writeln!(out, "    geometry-corner-radius {}", geometry.rounding);
    out.push_str("    clip-to-geometry true\n");
    out.push_str("}\n");
}

fn append_aether_window_rules(out: &mut String, state: &NiriKdlState) {
    let geometry = state.geometry.as_ref().unwrap_or(&DEFAULT_NIRI_GEOMETRY);
    let blur = blur_mode(state);
    append_floating_window_rule(
        out,
        geometry,
        blur,
        FloatingWindowRuleSpec {
            attribute: "title",
            pattern: SETTINGS_HUB_TITLE,
            width: Some(SETTINGS_HUB_WIDTH),
            height: Some(SETTINGS_HUB_HEIGHT),
        },
    );
    append_floating_window_rule(
        out,
        geometry,
        blur,
        FloatingWindowRuleSpec {
            attribute: "title",
            pattern: AETHER_FILES_TITLE,
            width: Some(FILES_WIDTH),
            height: Some(FILES_HEIGHT),
        },
    );
    append_floating_window_rule(
        out,
        geometry,
        blur,
        FloatingWindowRuleSpec {
            attribute: "title",
            pattern: THEME_STUDIO_TITLE,
            width: Some(STUDIO_WIDTH),
            height: Some(STUDIO_HEIGHT),
        },
    );
    append_floating_window_rule(
        out,
        geometry,
        blur,
        FloatingWindowRuleSpec {
            attribute: "title",
            pattern: MONITOR_MANAGER_TITLE,
            width: Some(MONITOR_WIDTH),
            height: Some(MONITOR_HEIGHT),
        },
    );
    append_floating_window_rule(
        out,
        geometry,
        blur,
        FloatingWindowRuleSpec {
            attribute: "title",
            pattern: DEV_INSPECTOR_TITLE,
            width: Some(INSPECTOR_WIDTH),
            height: Some(INSPECTOR_HEIGHT),
        },
    );
    append_pinned_window_rule(out, geometry, blur, SCREENSHOT_PIN_TITLE);
}

fn append_utility_window_rules(out: &mut String, state: &NiriKdlState) {
    let geometry = state.geometry.as_ref().unwrap_or(&DEFAULT_NIRI_GEOMETRY);
    let blur = blur_mode(state);
    append_floating_window_rule(
        out,
        geometry,
        blur,
        FloatingWindowRuleSpec {
            attribute: "app-id",
            pattern: CALCULATOR_APPS,
            width: Some(CALCULATOR_WIDTH),
            height: Some(CALCULATOR_HEIGHT),
        },
    );
    append_floating_window_rule(
        out,
        geometry,
        blur,
        FloatingWindowRuleSpec {
            attribute: "app-id",
            pattern: PULSE_APPS,
            width: Some(PULSE_WIDTH),
            height: Some(PULSE_HEIGHT),
        },
    );
    append_floating_window_rule(
        out,
        geometry,
        blur,
        FloatingWindowRuleSpec {
            attribute: "app-id",
            pattern: SYSTEM_DIALOG_APPS,
            width: Some(DIALOG_WIDTH),
            height: Some(DIALOG_HEIGHT),
        },
    );
    append_floating_window_rule(
        out,
        geometry,
        blur,
        FloatingWindowRuleSpec {
            attribute: "app-id",
            pattern: XDG_PORTAL_APPS,
            width: Some(PICKER_WIDTH),
            height: Some(PICKER_HEIGHT),
        },
    );
    append_floating_window_rule(
        out,
        geometry,
        blur,
        FloatingWindowRuleSpec {
            attribute: "title",
            pattern: FILE_PICKER_TITLES,
            width: Some(PICKER_WIDTH),
            height: Some(PICKER_HEIGHT),
        },
    );
}

fn append_floating_window_rule(
    out: &mut String,
    geometry: &GeometryConfig,
    blur: BlurMode,
    spec: FloatingWindowRuleSpec<'_>,
) {
    out.push_str("window-rule {\n");
    let _ = writeln!(out, "    match {}=r#\"{}\"#", spec.attribute, spec.pattern);
    out.push_str("    open-floating true\n");
    if let Some(width) = spec.width {
        out.push_str("    default-column-width {\n");
        let _ = writeln!(out, "        proportion {width}");
        out.push_str("    }\n");
    }
    if let Some(height) = spec.height {
        out.push_str("    default-window-height {\n");
        let _ = writeln!(out, "        proportion {height}");
        out.push_str("    }\n");
    }
    let _ = writeln!(out, "    geometry-corner-radius {}", geometry.rounding);
    out.push_str("    clip-to-geometry true\n");
    append_background_effect(out, blur);
    out.push_str("}\n");
}

fn append_pinned_window_rule(
    out: &mut String,
    geometry: &GeometryConfig,
    blur: BlurMode,
    title_pattern: &str,
) {
    out.push_str("window-rule {\n");
    let _ = writeln!(out, "    match title=r#\"{title_pattern}\"#");
    out.push_str("    open-floating true\n");
    out.push_str("    open-focused false\n");
    let _ = writeln!(out, "    geometry-corner-radius {}", geometry.rounding);
    out.push_str("    clip-to-geometry true\n");
    append_background_effect(out, blur);
    out.push_str("}\n");
}

fn append_background_effect(out: &mut String, blur: BlurMode) {
    if matches!(blur, BlurMode::Enabled) {
        out.push_str("    background-effect {\n");
        out.push_str("        blur true\n");
        out.push_str("        xray true\n");
        out.push_str("    }\n");
    }
}

fn append_surgical_window_rules(out: &mut String, state: &NiriKdlState) {
    for (window_key, rule) in &state.surgical_rules {
        let matcher = escape_kdl_string(&format!("^{}$", escape_regex_literal(window_key)));
        out.push_str("window-rule {\n");
        let _ = writeln!(out, "    match app-id=\"{matcher}\"");
        if let Some(opacity) = rule.opacity_override {
            let clamped = opacity.clamp(0.0, 1.0);
            let _ = writeln!(out, "    opacity {clamped:.2}");
        }
        if let Some(color) = &rule.border_color {
            let escaped = escape_kdl_string(color.as_str());
            out.push_str("    border {\n");
            let _ = writeln!(out, "        active-color \"{escaped}\"");
            out.push_str("    }\n");
        }
        if let Some(toggle) = rule.floating_centered {
            let flag = matches!(toggle, FeatureToggle::Enabled);
            let _ = writeln!(out, "    open-floating {flag}");
        }
        out.push_str("}\n");
    }
}

fn append_layer_effects(out: &mut String, state: &NiriKdlState) {
    if !matches!(blur_mode(state), BlurMode::Enabled) {
        return;
    }
    out.push_str("layer-rule {\n");
    let _ = writeln!(out, "    match namespace=r#\"{AETHER_LAYER_NAMESPACES}\"#");
    out.push_str("    background-effect {\n");
    out.push_str("        blur true\n");
    out.push_str("        xray true\n");
    out.push_str("    }\n");
    out.push_str("}\n");
}

fn blur_mode(state: &NiriKdlState) -> BlurMode {
    if state.effective_blur_enabled() {
        BlurMode::Enabled
    } else {
        BlurMode::Disabled
    }
}

fn shadow_profile_for_mode(mode: ThemeMode) -> ShadowProfile {
    match mode {
        ThemeMode::Dark => ShadowProfile {
            softness: DARK_SHADOW_SOFTNESS,
            spread: DARK_SHADOW_SPREAD,
            offset_y: DARK_SHADOW_OFFSET_Y,
            color: DARK_SHADOW_COLOR,
        },
        ThemeMode::Light => ShadowProfile {
            softness: LIGHT_SHADOW_SOFTNESS,
            spread: LIGHT_SHADOW_SPREAD,
            offset_y: LIGHT_SHADOW_OFFSET_Y,
            color: LIGHT_SHADOW_COLOR,
        },
    }
}

fn active_accent_hex(state: &NiriKdlState) -> &str {
    state
        .active_border_color
        .as_ref()
        .map_or(DEFAULT_ACCENT, HexColor::as_str)
}

fn secondary_accent_hex(state: &NiriKdlState) -> Option<&str> {
    state.secondary_border_color.as_ref().map(HexColor::as_str)
}

fn resolved_inactive_hex(state: &NiriKdlState, accent: &str) -> String {
    if let Some(color) = &state.inactive_border_color {
        return color.as_str().to_owned();
    }
    match state.theme_mode {
        ThemeMode::Dark => tint_hex_with_alpha(accent, DEFAULT_INACTIVE_ALPHA),
        ThemeMode::Light => DEFAULT_LIGHT_INACTIVE_COLOR.to_owned(),
    }
}

fn resolved_urgent_hex(state: &NiriKdlState) -> &str {
    if let Some(color) = &state.urgent_border_color {
        return color.as_str();
    }
    match state.theme_mode {
        ThemeMode::Dark => DEFAULT_DARK_URGENT_COLOR,
        ThemeMode::Light => DEFAULT_LIGHT_URGENT_COLOR,
    }
}

fn tint_hex_with_alpha(active: &str, alpha: &str) -> String {
    let trimmed = active.trim().trim_start_matches('#');
    let mut rgb = String::with_capacity(6);
    for ch in trimmed.chars().take(6) {
        if ch.is_ascii_hexdigit() {
            rgb.push(ch);
        }
    }
    if rgb.len() == 6 {
        format!("#{rgb}{alpha}")
    } else {
        format!("{DEFAULT_ACCENT}{alpha}")
    }
}

fn escape_kdl_string(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\t' => escaped.push_str("\\t"),
            c if c.is_control() => {}
            other => escaped.push(other),
        }
    }
    escaped
}

fn escape_regex_literal(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(
            ch,
            '.' | '+' | '*' | '?' | '^' | '$' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '\\'
        ) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use aether_protocol::EffectsConfig;

    use super::*;

    fn blur_effects(enabled: bool) -> EffectsConfig {
        EffectsConfig {
            blur_enabled: enabled,
            blur_size: 8,
            blur_passes: 3,
            wallpaper_transition: None,
            screen_shader: None,
        }
    }

    #[test]
    fn renders_ergonomic_layout_and_floating_window_rules() -> Result<(), CompositorError> {
        let mut state = NiriKdlState::new();
        state.apply_action(&CompositorAction::ApplyGeometry(GeometryConfig {
            rounding: 16,
            border_size: 2,
            gaps_in: 8,
            gaps_out: 14,
        }));
        state.apply_action(&CompositorAction::SetActiveBorderColor(HexColor::new(
            "#34d399",
        )?));
        let rendered = render_niri_kdl(&state);
        assert!(rendered.contains("default-column-width {\n        proportion 0.5\n"));
        assert!(rendered.contains("preset-column-widths {"));
        assert!(rendered.contains("preset-window-heights {"));
        assert!(rendered.contains("proportion 0.33333"));
        assert!(rendered.contains("proportion 0.66667"));
        assert!(rendered.contains("proportion 1.0"));
        assert!(rendered.contains("center-focused-column \"on-overflow\""));
        assert!(rendered.contains("shadow {\n        on"));
        assert!(rendered.contains("insert-hint {\n        color \"#34d39966\""));
        assert!(rendered.contains("tab-indicator {"));
        assert!(rendered.contains("position \"left\""));
        assert!(rendered.contains("urgent-color \"#f7768e\""));
        assert!(rendered.contains("match title=r#\"^Aether Settings Hub$\"#"));
        assert!(rendered.contains("match title=r#\"^AetherFiles( — .*)?$\"#"));
        assert!(rendered.contains("match title=r#\"^Aether Theme Studio$\"#"));
        assert!(rendered.contains(
            "match app-id=r#\"^(pavucontrol|pavucontrol-qt|org\\.pulseaudio\\.pavucontrol)$\"#"
        ));
        assert!(rendered.contains("match title=r#\"^Aether Screenshot Pin$\"#"));
        assert!(rendered.contains("background-effect {"));
        assert!(rendered.contains("match namespace=r#\"^("));
        assert!(rendered.contains("active-color \"#34d399\""));
        assert!(rendered.contains("inactive-color \"#34d399aa\""));
        Ok(())
    }

    #[test]
    fn renders_distinct_dark_and_light_theme_tokens() -> Result<(), CompositorError> {
        let mut dark = NiriKdlState::new();
        assert!(dark.apply_theme_tokens(&NiriThemeTokens {
            theme_mode: ThemeMode::Dark,
            active_color: Some(HexColor::new("#7aa2f7")?),
            secondary_color: Some(HexColor::new("#bb9af7")?),
            inactive_color: None,
            urgent_color: None,
            tab_position: NiriTabPosition::Left,
            surface_philosophy: SurfacePhilosophy::AdaptiveGlass,
            eco_mode: false,
            blur_supported: true,
        }));
        let dark_kdl = render_niri_kdl(&dark);
        assert!(dark_kdl.contains("active-gradient from=\"#7aa2f7\" to=\"#bb9af7\" angle=45"));
        assert!(dark_kdl.contains("color \"#00000070\""));
        assert!(dark_kdl.contains("urgent-color \"#f7768e\""));
        assert!(dark_kdl.contains("insert-hint {\n        color \"#7aa2f766\""));
        assert!(dark_kdl.contains("background-effect {"));

        let mut light = NiriKdlState::new();
        assert!(light.apply_theme_tokens(&NiriThemeTokens {
            theme_mode: ThemeMode::Light,
            active_color: Some(HexColor::new("#1f2937")?),
            secondary_color: Some(HexColor::new("#52525b")?),
            inactive_color: None,
            urgent_color: None,
            tab_position: NiriTabPosition::Top,
            surface_philosophy: SurfacePhilosophy::AdaptiveGlass,
            eco_mode: false,
            blur_supported: true,
        }));
        let light_kdl = render_niri_kdl(&light);
        assert!(light_kdl.contains("active-gradient from=\"#1f2937\" to=\"#52525b\" angle=45"));
        assert!(light_kdl.contains("inactive-color \"#52525b\""));
        assert!(light_kdl.contains("urgent-color \"#dc2626\""));
        assert!(light_kdl.contains("position \"top\""));
        assert!(light_kdl.contains("color \"#00000024\""));
        assert!(light_kdl.contains("softness 16"));
        assert!(!light_kdl.contains("color \"#00000070\""));
        Ok(())
    }

    #[test]
    fn disables_blur_for_eco_mode_crisp_flat_and_unsupported_blur() -> Result<(), CompositorError> {
        let mut eco = NiriKdlState::new();
        eco.apply_theme_tokens(&NiriThemeTokens {
            eco_mode: true,
            ..NiriThemeTokens::default()
        });
        assert!(!eco.effective_blur_enabled());
        let eco_kdl = render_niri_kdl(&eco);
        assert!(eco_kdl.contains("shadow {\n        off"));
        assert!(!eco_kdl.contains("background-effect"));

        let mut flat = NiriKdlState::new();
        flat.apply_theme_tokens(&NiriThemeTokens {
            surface_philosophy: SurfacePhilosophy::CrispFlat,
            ..NiriThemeTokens::default()
        });
        assert!(!flat.effective_blur_enabled());
        assert!(!render_niri_kdl(&flat).contains("background-effect"));

        let mut unsupported = NiriKdlState::new();
        unsupported.apply_theme_tokens(&NiriThemeTokens {
            blur_supported: false,
            ..NiriThemeTokens::default()
        });
        assert!(!unsupported.effective_blur_enabled());
        assert!(!render_niri_kdl(&unsupported).contains("background-effect"));
        Ok(())
    }

    #[test]
    fn disables_shadow_and_blur_when_effects_are_off() -> Result<(), CompositorError> {
        let mut state = NiriKdlState::new();
        assert!(state.apply_action(&CompositorAction::ApplyEffects(blur_effects(false))));
        assert!(!state.apply_action(&CompositorAction::ApplyEffects(blur_effects(false))));
        let rendered = render_niri_kdl(&state);
        assert!(rendered.contains("shadow {\n        off"));
        assert!(rendered.contains("insert-hint {\n        off"));
        assert!(!rendered.contains("background-effect"));
        Ok(())
    }

    #[test]
    fn escapes_dynamic_window_rule_strings() {
        let mut state = NiriKdlState::new();
        if let Ok(window_id) = aether_protocol::WindowId::new("com.example.\"#x") {
            let rule = SurgicalWindowRule::for_window(window_id)
                .with_border_color(match HexColor::new("#ff5555") {
                    Ok(color) => color,
                    Err(_) => return,
                })
                .with_opacity(0.9);
            state.apply_action(&CompositorAction::ApplySurgicalRule(rule));
        }
        let rendered = render_niri_kdl(&state);
        assert!(rendered.contains(r##"match app-id="^com\\.example\\.\"#x$""##));
        assert!(!rendered.contains("match app-id=r#\"^com"));
        assert_eq!(escape_kdl_string("a\"#b\n\tc\\d\x07"), "a\\\"#b\\tc\\\\d");
    }

    #[test]
    fn materializes_kdl_once_and_validates_with_niri_if_installed() -> Result<(), CompositorError> {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or_default();
        let dir = env::temp_dir().join(format!(
            "aether-niri-kdl-test-{}-{stamp}",
            std::process::id()
        ));
        let kdl_path = dir.join(KDL_FILENAME);
        let mut state = NiriKdlState::new();
        state.apply_theme_tokens(&NiriThemeTokens {
            theme_mode: ThemeMode::Light,
            active_color: Some(HexColor::new("#1f2937")?),
            secondary_color: Some(HexColor::new("#52525b")?),
            tab_position: NiriTabPosition::Top,
            ..NiriThemeTokens::default()
        });
        assert!(ensure_niri_kdl_materialized(&kdl_path, &state)?);
        assert!(!ensure_niri_kdl_materialized(&kdl_path, &state)?);

        if let Ok(output) = std::process::Command::new("niri")
            .args(["validate", "-c"])
            .arg(&kdl_path)
            .output()
        {
            assert!(
                output.status.success(),
                "niri validate failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
