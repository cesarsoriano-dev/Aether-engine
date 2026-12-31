use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use aether_protocol::{
    EffectsConfig, GeometryConfig, KeyboardLayout, MonitorName, MonitorProfileOutputRule,
    MonitorVrrMode, PointerAccelProfile, SwayAction, SwayContainerLayout, SwayLayoutTarget,
    SwayScratchpadEntry, SwayTreeState, SwayWorkspaceItem, WindowId,
};
use serde::Deserialize;
use serde_json::Value;

use crate::backend::{
    BackendFuture, CompositorAction, CompositorBackend, CompositorBatch, CompositorEvent,
    CompositorWindowInfo, CompositorWorkarea, FeatureToggle, MonitorTopologyEntry,
    SurgicalWindowRule, WorkspaceSnapshot,
};
use crate::error::CompositorError;
use crate::i3ipc_common::{
    I3_EVENT_MODE, I3_EVENT_OUTPUT, I3_EVENT_SHUTDOWN, I3_EVENT_WINDOW, I3_EVENT_WORKSPACE,
    I3_MSG_GET_BINDING_STATE, I3_MSG_GET_OUTPUTS, I3_MSG_GET_TREE, I3_MSG_GET_VERSION,
    I3_MSG_GET_WORKSPACES, I3IpcClient, I3IpcEventStream, I3IpcFrame, RawI3TreeNode, RawI3TreeRect,
    RawI3TreeWindowProps, RawI3Workspace, build_i3_workspace_snapshot, collect_i3_tree_windows,
    find_i3_scratchpad_target, resolve_i3_ipc_socket_from_env,
};

const COMPOSITOR_NAME: &str = "sway";
const SWAY_BORDER_BASE_HEX: &str = "#1a1b26";
const SWAY_TEXT_HEX: &str = "#ffffff";
const SWAY_URGENT_HEX: &str = "#f7768e";
const SWAY_FALLBACK_ACCENT_HEX: &str = "#4c9a6e";
const SWAY_FOCUSED_INACTIVE_MIX: u8 = 55;
const SWAY_UNFOCUSED_MIX: u8 = 85;
const SWAY_URGENT_MIX: u8 = 50;
const SWAYXCURSOR_THEME_MAX_LEN: usize = 64;
const SWAYFX_MAX_BLUR_PASSES: u8 = 10;
const SWAYFX_MAX_BLUR_RADIUS: u8 = 10;
const SWAYFX_MAX_CORNER_RADIUS: u16 = 99;
const SWAYFX_LAYER_NAMESPACES: &[&str] = &[
    "aether:bar",
    "aether:hub",
    "aether:popover",
    "aether:widget-popover",
    "aether:osd",
    "aether:launcher",
    "aether:dock",
    "aether:notifications",
    "aether:clipboard",
    "aether:welcome",
    "aether:screenshot-bar",
    "aether:picker",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwayVersionInfo {
    pub human_readable: String,
    pub variant: String,
    pub is_swayfx: bool,
}

#[derive(Debug, Deserialize)]
struct RawSwayVersion {
    #[serde(default)]
    human_readable: String,
    #[serde(default)]
    variant: String,
}

#[must_use]
pub fn is_swayfx_version_value(val: &Value) -> bool {
    let variant_lower = val
        .get("variant")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let human_lower = val
        .get("human_readable")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    variant_lower.contains("swayfx")
        || human_lower.contains("swayfx")
        || human_lower.contains("sway-fx")
}

#[must_use]
pub fn detect_swayfx_from_version_json(raw_json: &str) -> Option<SwayVersionInfo> {
    let val: Value = serde_json::from_str(raw_json).ok()?;
    let parsed: RawSwayVersion = serde_json::from_value(val.clone()).ok()?;
    let is_swayfx = is_swayfx_version_value(&val);
    Some(SwayVersionInfo {
        human_readable: parsed.human_readable,
        variant: parsed.variant,
        is_swayfx,
    })
}

pub fn validate_sway_token(raw: &str) -> Result<&str, CompositorError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: "invalid empty or oversized Sway command argument".to_owned(),
        });
    }
    if trimmed.chars().any(|c| {
        c.is_control()
            || matches!(
                c,
                ';' | ',' | '"' | '\'' | '\\' | '$' | '`' | '\n' | '\r' | '\0'
            )
    }) {
        return Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: "unsafe characters rejected in Sway command argument".to_owned(),
        });
    }
    Ok(trimmed)
}

fn validate_sway_con_id(raw: &str) -> Result<u64, CompositorError> {
    raw.trim()
        .parse::<u64>()
        .map_err(|_| CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: format!("invalid numeric Sway con_id '{raw}'"),
        })
}

pub fn format_sway_geometry(geometry: &GeometryConfig, is_swayfx: bool) -> String {
    let mut parts = vec![
        format!("gaps inner all set {}", geometry.gaps_in),
        format!("gaps outer all set {}", geometry.gaps_out),
        format!("default_border pixel {}", geometry.border_size),
        format!("default_floating_border pixel {}", geometry.border_size),
    ];
    if is_swayfx {
        parts.push(format!(
            "corner_radius {}",
            geometry.rounding.min(SWAYFX_MAX_CORNER_RADIUS)
        ));
    }
    parts.join("; ")
}

#[must_use]
pub fn format_sway_effects(effects: &EffectsConfig, is_swayfx: bool) -> Option<String> {
    if !is_swayfx {
        return None;
    }
    let state = if effects.blur_enabled {
        "enable"
    } else {
        "disable"
    };
    Some(format!(
        "blur {state}; blur_xray {state}; blur_passes {}; blur_radius {}; shadows {state}",
        effects.blur_passes.min(SWAYFX_MAX_BLUR_PASSES),
        effects.blur_size.min(SWAYFX_MAX_BLUR_RADIUS)
    ))
}

#[must_use]
pub fn build_swayfx_effect_commands(
    effects: &EffectsConfig,
    corner_radius: u16,
    eco_mode: bool,
    solid_glass: bool,
) -> Vec<String> {
    let active = effects.blur_enabled && !eco_mode && !solid_glass;
    let toggle = if active { "enable" } else { "disable" };
    let layer_cmd = if active {
        "layer_effects \"quickshell\" blur enable; shadows enable".to_owned()
    } else {
        "layer_effects \"quickshell\" \"reset\"".to_owned()
    };
    vec![
        format!(
            "corner_radius {}",
            corner_radius.min(SWAYFX_MAX_CORNER_RADIUS)
        ),
        format!("blur {toggle}"),
        format!(
            "blur_passes {}",
            effects.blur_passes.min(SWAYFX_MAX_BLUR_PASSES)
        ),
        format!(
            "blur_radius {}",
            effects.blur_size.min(SWAYFX_MAX_BLUR_RADIUS)
        ),
        format!("shadows {toggle}"),
        layer_cmd,
    ]
}

#[must_use]
pub fn format_swayfx_layer_effects(effects: &EffectsConfig) -> Vec<String> {
    let mut commands = Vec::new();
    for namespace in SWAYFX_LAYER_NAMESPACES {
        if effects.blur_enabled {
            commands.push(format!("layer_effects \"{namespace}\" \"blur enable\""));
            commands.push(format!(
                "layer_effects \"{namespace}\" \"blur_xray enable\""
            ));
            commands.push(format!("layer_effects \"{namespace}\" \"shadows enable\""));
        } else {
            commands.push(format!("layer_effects \"{namespace}\" \"reset\""));
        }
    }
    commands
}

fn validate_sway_xcursor_theme(raw: &str) -> Result<&str, CompositorError> {
    let trimmed = raw.trim();
    let valid_len = !trimmed.is_empty() && trimmed.len() <= SWAYXCURSOR_THEME_MAX_LEN;
    let valid_chars = trimmed
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'));
    if valid_len && valid_chars {
        Ok(trimmed)
    } else {
        Err(CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: "invalid Sway xcursor theme name".to_owned(),
        })
    }
}

fn parse_hex_rgb(raw: &str) -> Option<(u8, u8, u8)> {
    let trimmed = raw.trim().trim_start_matches('#');
    let rgb = trimmed.get(..6)?;
    if trimmed.len() != 6 && trimmed.len() != 8 {
        return None;
    }
    if !rgb.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let red = u8::from_str_radix(rgb.get(0..2)?, 16).ok()?;
    let green = u8::from_str_radix(rgb.get(2..4)?, 16).ok()?;
    let blue = u8::from_str_radix(rgb.get(4..6)?, 16).ok()?;
    Some((red, green, blue))
}

fn mix_hex_toward(active: &str, target: &str, weight_percent: u8) -> String {
    let Some((ar, ag, ab)) = parse_hex_rgb(active) else {
        return SWAY_FALLBACK_ACCENT_HEX.to_owned();
    };
    let Some((tr, tg, tb)) = parse_hex_rgb(target) else {
        return SWAY_FALLBACK_ACCENT_HEX.to_owned();
    };
    let weight = u32::from(weight_percent.min(100));
    let inverse = 100_u32.saturating_sub(weight);
    let blend = |source: u8, dest: u8| -> u8 {
        ((u32::from(source) * inverse + u32::from(dest) * weight) / 100) as u8
    };
    format!(
        "#{:02x}{:02x}{:02x}",
        blend(ar, tr),
        blend(ag, tg),
        blend(ab, tb)
    )
}

fn sway_border_color_commands(active_hex: &str) -> Vec<String> {
    let focused = active_hex.to_ascii_lowercase();
    let focused_inactive =
        mix_hex_toward(&focused, SWAY_BORDER_BASE_HEX, SWAY_FOCUSED_INACTIVE_MIX);
    let unfocused = mix_hex_toward(&focused, SWAY_BORDER_BASE_HEX, SWAY_UNFOCUSED_MIX);
    let urgent = mix_hex_toward(&focused, SWAY_URGENT_HEX, SWAY_URGENT_MIX);
    vec![
        format!("client.focused {focused} {focused} {SWAY_TEXT_HEX} {focused} {focused}"),
        format!(
            "client.focused_inactive {focused_inactive} {focused_inactive} {SWAY_TEXT_HEX} {focused_inactive} {focused_inactive}"
        ),
        format!("client.unfocused {unfocused} {unfocused} {SWAY_TEXT_HEX} {unfocused} {unfocused}"),
        format!("client.urgent {urgent} {urgent} {SWAY_TEXT_HEX} {urgent} {urgent}"),
    ]
}

pub fn format_sway_surgical_rule(
    rule: &SurgicalWindowRule,
    is_swayfx: bool,
) -> Result<Vec<String>, CompositorError> {
    let con_id = validate_sway_con_id(rule.window_id.as_str())?;
    let mut commands = Vec::new();
    if let Some(toggle) = rule.floating_centered {
        match toggle {
            FeatureToggle::Enabled => {
                commands.push(format!(
                    "[con_id={con_id}] floating enable, move position center"
                ));
            }
            FeatureToggle::Disabled => {
                commands.push(format!("[con_id={con_id}] floating disable"));
            }
        }
    }
    if let Some(opacity) = rule.opacity_override {
        let clamped = opacity.clamp(0.10, 1.0);
        commands.push(format!("[con_id={con_id}] opacity set {clamped:.2}"));
    }
    if let Some(blur) = rule.blur_override
        && is_swayfx
    {
        let mode = match blur {
            FeatureToggle::Enabled => "enable",
            FeatureToggle::Disabled => "disable",
        };
        commands.push(format!("[con_id={con_id}] blur {mode}"));
    }
    if rule.border_color.is_some() && commands.is_empty() {
        commands.push(format!("[con_id={con_id}] border pixel 2"));
    }
    Ok(commands)
}

pub fn format_sway_action_command(action: &SwayAction) -> Result<String, CompositorError> {
    match action {
        SwayAction::SetLayout { target } => {
            let cmd = match target {
                SwayLayoutTarget::SplitH => "layout splith",
                SwayLayoutTarget::SplitV => "layout splitv",
                SwayLayoutTarget::ToggleSplit => "layout toggle splith splitv",
                SwayLayoutTarget::Tabbed => "layout tabbed",
                SwayLayoutTarget::Stacking => "layout stacking",
            };
            Ok(cmd.to_owned())
        }
        SwayAction::FocusParent => Ok("focus parent".to_owned()),
        SwayAction::FocusChild => Ok("focus child".to_owned()),
        SwayAction::ScratchpadShowAny => Ok("scratchpad show".to_owned()),
        SwayAction::MoveFocusedToScratchpad => Ok("move scratchpad".to_owned()),
        SwayAction::FocusScratchpadCon { con_id } => {
            if *con_id <= 0 {
                return Err(CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: "scratchpad con_id must be a positive integer".to_owned(),
                });
            }
            Ok(format!("[con_id={con_id}] scratchpad show"))
        }
        SwayAction::ExitBindingMode => Ok("mode \"default\"".to_owned()),
        SwayAction::SwitchWorkspaceByName { name } => {
            let clean = validate_sway_token(name)?;
            Ok(format!("workspace \"{clean}\""))
        }
    }
}

pub fn format_sway_batch(
    batch: &CompositorBatch,
    is_swayfx: bool,
) -> Result<Vec<String>, CompositorError> {
    let mut commands = Vec::new();
    for action in batch.actions() {
        match action {
            CompositorAction::ApplyGeometry(geom) => {
                commands.push(format_sway_geometry(geom, is_swayfx));
            }
            CompositorAction::ApplyEffects(effects) => {
                if let Some(cmd) = format_sway_effects(effects, is_swayfx) {
                    commands.push(cmd);
                }
            }
            CompositorAction::SetActiveBorderColor(hex) => {
                commands.extend(sway_border_color_commands(hex.as_str()));
            }
            CompositorAction::SetKeyboardLayout(layout) => {
                let safe = validate_sway_token(layout.as_str())?;
                commands.push(format!("input type:keyboard xkb_layout {safe}"));
            }
            CompositorAction::SetPointerAccel(profile) => {
                let mode = match profile {
                    PointerAccelProfile::Flat => "flat",
                    PointerAccelProfile::Adaptive => "adaptive",
                };
                commands.push(format!("input type:pointer accel_profile {mode}"));
            }
            CompositorAction::SwitchWorkspace(id) => {
                commands.push(format!("workspace number {id}"));
            }
            CompositorAction::MoveWindowToWorkspace(id) => {
                commands.push(format!("move container to workspace number {id}"));
            }
            CompositorAction::ApplySurgicalRule(rule) => {
                commands.extend(format_sway_surgical_rule(rule, is_swayfx)?);
            }
        }
    }
    Ok(commands)
}

type RawSwayWorkspace = RawI3Workspace;
type RawSwayRect = RawI3TreeRect;
type RawSwayWindowProps = RawI3TreeWindowProps;
type RawSwayTreeNode = RawI3TreeNode;

#[derive(Debug, Deserialize)]
struct RawSwayMode {
    #[serde(default)]
    width: u32,
    #[serde(default)]
    height: u32,
    #[serde(default)]
    refresh: u32,
}

#[derive(Debug, Deserialize)]
struct RawSwayOutput {
    name: String,
    #[serde(default)]
    make: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    serial: String,
    #[serde(default)]
    active: bool,
    #[serde(default)]
    focused: bool,
    #[serde(default)]
    scale: Option<f64>,
    #[serde(default)]
    current_mode: Option<RawSwayMode>,
    #[serde(default)]
    rect: Option<RawSwayRect>,
}

pub fn parse_sway_outputs_json(
    raw_json: &str,
) -> Result<Vec<MonitorTopologyEntry>, CompositorError> {
    let outputs: Vec<RawSwayOutput> =
        serde_json::from_str(raw_json).map_err(|err| CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: format!("failed to parse Sway outputs JSON: {err}"),
        })?;
    let mut result = Vec::with_capacity(outputs.len());
    for out in outputs {
        let mode = out.current_mode.as_ref();
        let rect = out.rect.as_ref();
        let refresh_hz = mode.map_or(60.0, |m| {
            if m.refresh > 1000 {
                f64::from(m.refresh) / 1000.0
            } else if m.refresh > 0 {
                f64::from(m.refresh)
            } else {
                60.0
            }
        });
        let refresh_milli_hz = (refresh_hz * 1000.0).round() as u32;
        let scale_percent = (out.scale.unwrap_or(1.0) * 100.0).round() as u16;
        result.push(MonitorTopologyEntry {
            connector: out.name.clone(),
            make: if out.make.is_empty() {
                "Unknown".to_owned()
            } else {
                out.make
            },
            model: if out.model.is_empty() {
                out.name.clone()
            } else {
                out.model
            },
            serial: out.serial,
            output: MonitorProfileOutputRule {
                connector: out.name,
                enabled: out.active,
                width: mode.map_or(1920, |m| m.width),
                height: mode.map_or(1080, |m| m.height),
                refresh_rate_mhz: refresh_milli_hz,
                x: rect.map_or(0, |r| r.x),
                y: rect.map_or(0, |r| r.y),
                scale_hundredths: scale_percent.max(50),
                vrr_mode: MonitorVrrMode::default(),
                mirror_of: None,
            },
        });
    }
    Ok(result)
}

#[derive(Debug, Deserialize)]
struct RawWorkspaceEvent {
    #[serde(default)]
    change: String,
    #[serde(default)]
    current: Option<RawWorkspaceRef>,
}

#[derive(Debug, Deserialize)]
struct RawWorkspaceRef {
    #[serde(default)]
    num: i32,
}

#[derive(Debug, Deserialize)]
struct RawWindowEvent {
    #[serde(default)]
    change: String,
    #[serde(default)]
    container: Option<RawWindowContainer>,
}

#[derive(Debug, Deserialize)]
struct RawWindowContainer {
    #[serde(default)]
    id: u64,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    app_id: Option<String>,
    #[serde(default)]
    window_properties: Option<RawSwayWindowProps>,
}

#[derive(Debug, Deserialize)]
struct RawOutputEvent {
    #[serde(default)]
    change: String,
    #[serde(default)]
    output: Option<RawOutputEventTarget>,
}

#[derive(Debug, Deserialize)]
struct RawOutputEventTarget {
    #[serde(default)]
    name: String,
    #[serde(default)]
    active: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SwayTreeSummary {
    pub focused_layout: SwayContainerLayout,
    pub focused_marks: Vec<String>,
    pub scratchpad_entries: Vec<SwayScratchpadEntry>,
}

#[must_use]
pub fn parse_sway_tree_summary(tree_json: &Value) -> SwayTreeSummary {
    let mut summary = SwayTreeSummary::default();
    walk_sway_tree_summary(tree_json, SwayContainerLayout::Unknown, false, &mut summary);
    summary
}

fn walk_sway_tree_summary(
    node: &Value,
    parent_layout: SwayContainerLayout,
    in_scratchpad: bool,
    summary: &mut SwayTreeSummary,
) {
    let Some(obj) = node.as_object() else {
        return;
    };
    let node_type = obj.get("type").and_then(Value::as_str).unwrap_or_default();
    let node_name = obj.get("name").and_then(Value::as_str).unwrap_or_default();
    let own_layout = obj.get("layout").and_then(Value::as_str).map_or(
        SwayContainerLayout::Unknown,
        SwayContainerLayout::from_ipc_str,
    );
    let inside_scratch = in_scratchpad || (node_type == "workspace" && node_name == "__i3_scratch");

    if obj.get("focused").and_then(Value::as_bool).unwrap_or(false) {
        summary.focused_layout = if parent_layout != SwayContainerLayout::Unknown {
            parent_layout
        } else {
            own_layout
        };
        summary.focused_marks = extract_sway_marks(obj.get("marks"));
    }

    let is_scratch_window = inside_scratch
        && node_type != "workspace"
        && obj.get("id").and_then(Value::as_i64).is_some()
        && is_sway_leaf_or_window(node);
    if is_scratch_window && let Some(entry) = extract_scratchpad_entry(node) {
        summary.scratchpad_entries.push(entry);
        return;
    }

    let next_parent_layout = if matches!(
        own_layout,
        SwayContainerLayout::SplitH
            | SwayContainerLayout::SplitV
            | SwayContainerLayout::Tabbed
            | SwayContainerLayout::Stacked
            | SwayContainerLayout::Output
    ) {
        own_layout
    } else {
        parent_layout
    };

    for key in ["nodes", "floating_nodes"] {
        if let Some(children) = obj.get(key).and_then(Value::as_array) {
            for child in children {
                walk_sway_tree_summary(child, next_parent_layout, inside_scratch, summary);
            }
        }
    }
}

fn is_sway_leaf_or_window(node: &Value) -> bool {
    let has_app = node
        .get("app_id")
        .and_then(Value::as_str)
        .is_some_and(|s| !s.is_empty());
    let has_win_props = node.get("window_properties").is_some_and(Value::is_object);
    let no_tiled = node
        .get("nodes")
        .and_then(Value::as_array)
        .is_none_or(Vec::is_empty);
    let no_floating = node
        .get("floating_nodes")
        .and_then(Value::as_array)
        .is_none_or(Vec::is_empty);
    has_app || has_win_props || (no_tiled && no_floating)
}

fn extract_scratchpad_entry(node: &Value) -> Option<SwayScratchpadEntry> {
    let con_id = node.get("id").and_then(Value::as_i64)?;
    let app_id = node
        .get("app_id")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .or_else(|| {
            node.get("window_properties")
                .and_then(|props| props.get("class"))
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned)
        });
    let title = node
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let marks = extract_sway_marks(node.get("marks"));
    Some(SwayScratchpadEntry {
        con_id,
        app_id,
        title,
        marks,
    })
}

fn extract_sway_marks(raw: Option<&Value>) -> Vec<String> {
    raw.and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

#[must_use]
pub fn parse_sway_workspaces_detail(ws_json: &Value) -> Vec<SwayWorkspaceItem> {
    let Some(items) = ws_json.as_array() else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let obj = item.as_object()?;
            let name = obj
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())?
                .to_owned();
            let num = obj
                .get("num")
                .and_then(Value::as_i64)
                .and_then(|v| i32::try_from(v).ok())
                .unwrap_or(-1);
            let output = obj
                .get("output")
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
                .map(str::to_owned);
            Some(SwayWorkspaceItem {
                num,
                name,
                focused: obj.get("focused").and_then(Value::as_bool).unwrap_or(false),
                visible: obj.get("visible").and_then(Value::as_bool).unwrap_or(false),
                urgent: obj.get("urgent").and_then(Value::as_bool).unwrap_or(false),
                output,
            })
        })
        .collect()
}

#[must_use]
pub fn parse_sway_binding_mode_event(event_json: &Value) -> Option<String> {
    event_json
        .get("change")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

pub fn parse_sway_event_frame(
    frame: &I3IpcFrame,
) -> Result<Option<CompositorEvent>, CompositorError> {
    let payload = frame
        .payload_str()
        .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
    match frame.msg_type {
        I3_EVENT_WORKSPACE => {
            let ev: RawWorkspaceEvent =
                serde_json::from_str(payload).map_err(|_| CompositorError::InvalidEventLine {
                    compositor: COMPOSITOR_NAME,
                    line: payload.to_owned(),
                })?;
            let Some(num) = ev.current.and_then(|c| u32::try_from(c.num).ok()) else {
                return Ok(None);
            };
            match ev.change.as_str() {
                "focus" => Ok(Some(CompositorEvent::WorkspaceFocused { id: num })),
                "init" => Ok(Some(CompositorEvent::WorkspaceCreated { id: num })),
                "empty" => Ok(Some(CompositorEvent::WorkspaceDestroyed { id: num })),
                _ => Ok(None),
            }
        }
        I3_EVENT_WINDOW => {
            let ev: RawWindowEvent =
                serde_json::from_str(payload).map_err(|_| CompositorError::InvalidEventLine {
                    compositor: COMPOSITOR_NAME,
                    line: payload.to_owned(),
                })?;
            let Some(con) = ev.container else {
                return Ok(None);
            };
            let class = con
                .app_id
                .as_deref()
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .or_else(|| {
                    con.window_properties
                        .as_ref()
                        .and_then(|p| p.class.as_deref())
                        .filter(|s| !s.is_empty())
                        .map(str::to_owned)
                });
            let title = con.name.unwrap_or_default();
            let window_id = WindowId::new(con.id.to_string())?;
            match ev.change.as_str() {
                "new" => Ok(Some(CompositorEvent::WindowOpened {
                    window_id,
                    class: class.unwrap_or_default(),
                    title,
                })),
                "close" => Ok(Some(CompositorEvent::WindowClosed { window_id })),
                "focus" => Ok(Some(CompositorEvent::WindowFocused { window_id })),
                "title" => Ok(Some(CompositorEvent::ActiveWindowChanged { class, title })),
                _ => Ok(None),
            }
        }
        I3_EVENT_OUTPUT => {
            let ev: RawOutputEvent =
                serde_json::from_str(payload).map_err(|_| CompositorError::InvalidEventLine {
                    compositor: COMPOSITOR_NAME,
                    line: payload.to_owned(),
                })?;
            let Some(target) = ev.output.filter(|o| !o.name.is_empty()) else {
                return Ok(None);
            };
            let monitor = MonitorName::new(target.name)?;
            match ev.change.as_str() {
                "added" => Ok(Some(CompositorEvent::MonitorAdded { monitor })),
                "removed" => Ok(Some(CompositorEvent::MonitorRemoved { monitor })),
                _ => match target.active {
                    Some(true) => Ok(Some(CompositorEvent::MonitorAdded { monitor })),
                    Some(false) => Ok(Some(CompositorEvent::MonitorRemoved { monitor })),
                    None => Ok(None),
                },
            }
        }
        I3_EVENT_MODE => {
            let parsed: Value =
                serde_json::from_str(payload).map_err(|_| CompositorError::InvalidEventLine {
                    compositor: COMPOSITOR_NAME,
                    line: payload.to_owned(),
                })?;
            let mode =
                parse_sway_binding_mode_event(&parsed).unwrap_or_else(|| "default".to_owned());
            Ok(Some(CompositorEvent::BindingModeChanged { mode }))
        }
        _ => Ok(None),
    }
}

pub struct SwayBackend {
    client: I3IpcClient,
    swayfx_cached: Mutex<Option<bool>>,
    blur_enabled: AtomicBool,
    event_stream: Option<I3IpcEventStream>,
}

impl SwayBackend {
    pub fn from_env() -> Result<Self, CompositorError> {
        let path = resolve_i3_ipc_socket_from_env("SWAYSOCK")
            .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
        Ok(Self::from_socket_path(path))
    }

    #[must_use]
    pub fn from_socket_path(socket_path: PathBuf) -> Self {
        Self {
            client: I3IpcClient::new(socket_path),
            swayfx_cached: Mutex::new(None),
            blur_enabled: AtomicBool::new(false),
            event_stream: None,
        }
    }

    pub async fn probe_swayfx(&self) -> bool {
        if let Ok(guard) = self.swayfx_cached.lock()
            && let Some(cached) = *guard
        {
            return cached;
        }
        let detected = match self.client.request(I3_MSG_GET_VERSION, b"").await {
            Ok(frame) => frame
                .payload_str()
                .ok()
                .and_then(detect_swayfx_from_version_json)
                .is_some_and(|v| v.is_swayfx),
            Err(_) => false,
        };
        if let Ok(mut guard) = self.swayfx_cached.lock() {
            *guard = Some(detected);
        }
        detected
    }

    #[must_use]
    pub fn parse_binding_state_json(binding_json: &Value) -> Option<String> {
        binding_json
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    }

    async fn run_cmd(&self, cmd: &str) -> Result<(), CompositorError> {
        self.client
            .run_command(cmd)
            .await
            .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))
    }
}

impl CompositorBackend for SwayBackend {
    fn name(&self) -> &'static str {
        COMPOSITOR_NAME
    }

    fn dispatch_batch<'a>(&'a self, batch: &'a CompositorBatch) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let is_swayfx = self.probe_swayfx().await;
            for action in batch.actions() {
                if let CompositorAction::ApplyEffects(effects) = action
                    && is_swayfx
                {
                    self.blur_enabled
                        .store(effects.blur_enabled, Ordering::Relaxed);
                }
            }
            let commands = format_sway_batch(batch, is_swayfx)?;
            for cmd in commands {
                self.run_cmd(&cmd).await?;
            }
            if is_swayfx {
                for action in batch.actions() {
                    if let CompositorAction::ApplyEffects(effects) = action {
                        for cmd in format_swayfx_layer_effects(effects) {
                            let _ = self.run_cmd(&cmd).await;
                        }
                    }
                }
            }
            Ok(())
        })
    }

    fn apply_surgical_rule<'a>(&'a self, rule: &'a SurgicalWindowRule) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let is_swayfx = self.probe_swayfx().await;
            let commands = format_sway_surgical_rule(rule, is_swayfx)?;
            for cmd in commands {
                self.run_cmd(&cmd).await?;
            }
            Ok(())
        })
    }

    fn set_keyboard_layout<'a>(&'a self, layout: &'a KeyboardLayout) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let safe = validate_sway_token(layout.as_str())?;
            self.run_cmd(&format!("input type:keyboard xkb_layout {safe}"))
                .await
        })
    }

    fn set_pointer_accel<'a>(&'a self, profile: PointerAccelProfile) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mode = match profile {
                PointerAccelProfile::Flat => "flat",
                PointerAccelProfile::Adaptive => "adaptive",
            };
            self.run_cmd(&format!("input type:pointer accel_profile {mode}"))
                .await
        })
    }

    fn switch_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move { self.run_cmd(&format!("workspace number {id}")).await })
    }

    fn move_window_to_workspace<'a>(&'a self, id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            self.run_cmd(&format!("move container to workspace number {id}"))
                .await
        })
    }

    fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>> {
        Box::pin(async move {
            let workspaces: Vec<RawSwayWorkspace> = self
                .client
                .request_json(I3_MSG_GET_WORKSPACES, b"")
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            let mut active_window_class = None;
            if let Ok(tree) = self
                .client
                .request_json::<RawSwayTreeNode>(I3_MSG_GET_TREE, b"")
                .await
            {
                let mut windows = Vec::new();
                let mut focused_win = None;
                collect_i3_tree_windows(
                    &tree,
                    "",
                    false,
                    &mut windows,
                    &mut active_window_class,
                    &mut focused_win,
                );
            }

            Ok(Some(build_i3_workspace_snapshot(
                &workspaces,
                active_window_class,
            )))
        })
    }

    fn clone_event_listener(&self) -> Option<Box<dyn CompositorBackend>> {
        Some(Box::new(Self::from_socket_path(
            self.client.socket_path().to_path_buf(),
        )))
    }

    fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<CompositorEvent>> {
        Box::pin(async move {
            if self.event_stream.is_none() {
                let stream = self
                    .client
                    .subscribe(&["workspace", "window", "output", "mode", "shutdown"])
                    .await
                    .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
                self.event_stream = Some(stream);
            }
            let Some(stream) = self.event_stream.as_mut() else {
                return Ok(None);
            };
            loop {
                let frame_opt = stream
                    .next_frame()
                    .await
                    .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
                let Some(frame) = frame_opt else {
                    return Ok(None);
                };
                if frame.msg_type == I3_EVENT_SHUTDOWN {
                    return Ok(None);
                }
                if let Some(event) = parse_sway_event_frame(&frame)? {
                    return Ok(Some(event));
                }
            }
        })
    }

    fn query_monitor_topology<'a>(&'a self) -> BackendFuture<'a, Vec<MonitorTopologyEntry>> {
        Box::pin(async move {
            let frame = self
                .client
                .request(I3_MSG_GET_OUTPUTS, b"")
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            let raw = frame
                .payload_str()
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            parse_sway_outputs_json(raw)
        })
    }

    fn apply_monitor_outputs<'a>(
        &'a self,
        outputs: &'a [MonitorProfileOutputRule],
    ) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            for out in outputs {
                let conn = validate_sway_token(&out.connector)?;
                if !out.enabled {
                    self.run_cmd(&format!("output {conn} disable")).await?;
                    continue;
                }
                let hz = f64::from(out.refresh_rate_mhz.max(1000)) / 1000.0;
                let scale = f64::from(out.scale_hundredths.max(50)) / 100.0;
                let cmd = format!(
                    "output {conn} enable mode {}x{}@{hz:.3}Hz pos {} {} scale {scale:.2}",
                    out.width, out.height, out.x, out.y
                );
                self.run_cmd(&cmd).await?;
            }
            Ok(())
        })
    }

    fn supports_scratchpads_and_pip(&self) -> bool {
        true
    }

    fn query_clients<'a>(&'a self) -> BackendFuture<'a, Vec<CompositorWindowInfo>> {
        Box::pin(async move {
            let tree: RawSwayTreeNode = self
                .client
                .request_json(I3_MSG_GET_TREE, b"")
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            let mut windows = Vec::new();
            let mut focused_class = None;
            let mut focused_win = None;
            collect_i3_tree_windows(
                &tree,
                "",
                false,
                &mut windows,
                &mut focused_class,
                &mut focused_win,
            );
            Ok(windows)
        })
    }

    fn query_active_window<'a>(&'a self) -> BackendFuture<'a, Option<CompositorWindowInfo>> {
        Box::pin(async move {
            let tree: RawSwayTreeNode = self
                .client
                .request_json(I3_MSG_GET_TREE, b"")
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            let mut windows = Vec::new();
            let mut focused_class = None;
            let mut focused_win = None;
            collect_i3_tree_windows(
                &tree,
                "",
                false,
                &mut windows,
                &mut focused_class,
                &mut focused_win,
            );
            Ok(focused_win)
        })
    }

    fn query_active_monitor_workarea<'a>(&'a self) -> BackendFuture<'a, CompositorWorkarea> {
        Box::pin(async move {
            let outputs: Vec<RawSwayOutput> = self
                .client
                .request_json(I3_MSG_GET_OUTPUTS, b"")
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            let chosen = outputs
                .iter()
                .find(|o| o.focused && o.active)
                .or_else(|| outputs.iter().find(|o| o.active));
            let Some(out) = chosen else {
                return Err(CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: "no active Sway output found".to_owned(),
                });
            };
            let rect = out.rect.as_ref();
            Ok(CompositorWorkarea {
                x: rect.map_or(0, |r| r.x),
                y: rect.map_or(0, |r| r.y),
                width: rect.map_or(1920, |r| r.width),
                height: rect.map_or(1080, |r| r.height),
                reserved_left: 0,
                reserved_top: 0,
                reserved_right: 0,
                reserved_bottom: 0,
            })
        })
    }

    fn toggle_special_workspace<'a>(&'a self, slug: &'a str) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let safe = validate_sway_token(slug)?;
            let target = format!("aether-scratchpad-{safe}");
            let tree: RawSwayTreeNode = self
                .client
                .request_json(I3_MSG_GET_TREE, b"")
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            if let Some((con_id, hidden)) = find_i3_scratchpad_target(&tree, "", &target) {
                let command = if hidden {
                    format!("[con_id={con_id}] scratchpad show")
                } else {
                    format!("[con_id={con_id}] move scratchpad")
                };
                self.run_cmd(&command).await?;
            }
            Ok(())
        })
    }

    fn set_window_floating<'a>(
        &'a self,
        address: &'a str,
        floating: bool,
    ) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let con_id = validate_sway_con_id(address)?;
            let state = if floating { "enable" } else { "disable" };
            self.run_cmd(&format!("[con_id={con_id}] floating {state}"))
                .await
        })
    }

    fn set_window_pinned<'a>(&'a self, address: &'a str, pinned: bool) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let con_id = validate_sway_con_id(address)?;
            let state = if pinned { "enable" } else { "disable" };
            self.run_cmd(&format!("[con_id={con_id}] sticky {state}"))
                .await
        })
    }

    fn apply_window_geometry<'a>(
        &'a self,
        address: &'a str,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let con_id = validate_sway_con_id(address)?;
            let safe_w = width.max(64);
            let safe_h = height.max(64);
            let cmd = format!(
                "[con_id={con_id}] resize set {safe_w} px {safe_h} px, move position {x} px {y} px"
            );
            self.run_cmd(&cmd).await
        })
    }

    fn query_blur_capability<'a>(&'a self) -> BackendFuture<'a, (bool, bool)> {
        Box::pin(async move {
            let is_swayfx = self.probe_swayfx().await;
            let enabled = is_swayfx && self.blur_enabled.load(Ordering::Relaxed);
            Ok((is_swayfx, enabled))
        })
    }

    fn query_sway_state<'a>(&'a self) -> BackendFuture<'a, Option<SwayTreeState>> {
        Box::pin(async move {
            let is_swayfx = self.probe_swayfx().await;
            let workspaces = self
                .client
                .request(I3_MSG_GET_WORKSPACES, b"")
                .await
                .ok()
                .and_then(|frame| frame.parse_json::<Value>().ok())
                .map(|val| parse_sway_workspaces_detail(&val))
                .unwrap_or_default();
            let tree_summary = self
                .client
                .request(I3_MSG_GET_TREE, b"")
                .await
                .ok()
                .and_then(|frame| frame.parse_json::<Value>().ok())
                .map(|val| parse_sway_tree_summary(&val))
                .unwrap_or_default();
            let binding_mode = self
                .client
                .request(I3_MSG_GET_BINDING_STATE, b"")
                .await
                .ok()
                .and_then(|frame| frame.parse_json::<Value>().ok())
                .and_then(|val| Self::parse_binding_state_json(&val))
                .unwrap_or_else(|| "default".to_owned());
            let scratchpad_count =
                u16::try_from(tree_summary.scratchpad_entries.len()).unwrap_or(u16::MAX);
            Ok(Some(SwayTreeState {
                binding_mode,
                focused_layout: tree_summary.focused_layout,
                focused_marks: tree_summary.focused_marks,
                workspaces,
                scratchpad_count,
                is_swayfx,
            }))
        })
    }

    fn dispatch_sway_action<'a>(&'a self, action: SwayAction) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let cmd = format_sway_action_command(&action)?;
            self.run_cmd(&cmd).await
        })
    }

    fn query_sway_scratchpad_list<'a>(&'a self) -> BackendFuture<'a, Vec<SwayScratchpadEntry>> {
        Box::pin(async move {
            let frame = self
                .client
                .request(I3_MSG_GET_TREE, b"")
                .await
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            let val: Value = frame
                .parse_json()
                .map_err(|err| err.into_compositor_error(COMPOSITOR_NAME))?;
            Ok(parse_sway_tree_summary(&val).scratchpad_entries)
        })
    }

    fn set_xcursor_theme<'a>(&'a self, theme: &'a str, size: u16) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let safe_theme = validate_sway_xcursor_theme(theme)?;
            let clamped_size = size.clamp(16, 64);
            let cmd = format!("seat seat0 xcursor_theme {safe_theme} {clamped_size}");
            self.run_cmd(&cmd).await
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    use tokio::net::UnixListener;

    use aether_protocol::HexColor;

    use crate::i3ipc_common::{
        I3_MSG_GET_TREE, I3_MSG_RUN_COMMAND, read_i3_ipc_frame, write_i3_ipc_frame,
    };

    use super::*;

    static SWAY_TEST_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(label: &str) -> Result<Self, std::io::Error> {
            let seq = SWAY_TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir()
                .join(format!("aether-sway-{label}-{}-{seq}", std::process::id()));
            fs::create_dir_all(&dir)?;
            Ok(Self(dir))
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn detects_swayfx_vs_vanilla_sway_from_version_json() {
        let fx = detect_swayfx_from_version_json(
            r#"{"human_readable":"0.4.0 (SwayFX)","variant":"swayfx"}"#,
        );
        assert!(fx.is_some_and(|v| v.is_swayfx));

        let vanilla =
            detect_swayfx_from_version_json(r#"{"human_readable":"1.10.1","variant":"sway"}"#);
        assert!(vanilla.is_some_and(|v| !v.is_swayfx));
    }

    #[test]
    fn rejects_command_injection_in_sway_arguments() {
        assert!(validate_sway_token("latam").is_ok());
        assert!(validate_sway_token("Bibata-Modern-Ice").is_ok());
        assert!(validate_sway_token("latam; exec evil").is_err());
        assert!(validate_sway_token("us,ru").is_err());
        assert!(validate_sway_token("bad\nline").is_err());
        assert!(validate_sway_token("quote\"break").is_err());
        assert!(validate_sway_con_id("42; exec id").is_err());
    }

    #[test]
    fn parses_sway_outputs_into_topology_entries() -> Result<(), CompositorError> {
        let raw = r#"[{
            "name":"eDP-1",
            "make":"BOE",
            "model":"0x0C29",
            "serial":"SN123",
            "active":true,
            "focused":true,
            "scale":1.25,
            "current_mode":{"width":1920,"height":1080,"refresh":60000},
            "rect":{"x":0,"y":0,"width":1920,"height":1080}
        }]"#;
        let entries = parse_sway_outputs_json(raw)?;
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].connector, "eDP-1");
        assert_eq!(entries[0].make, "BOE");
        assert_eq!(entries[0].model, "0x0C29");
        assert_eq!(entries[0].serial, "SN123");
        assert_eq!(entries[0].output.width, 1920);
        assert_eq!(entries[0].output.refresh_rate_mhz, 60_000);
        assert_eq!(entries[0].output.scale_hundredths, 125);
        Ok(())
    }

    async fn spawn_mock_sway(
        is_fx: bool,
        label: &str,
    ) -> Result<
        (
            SwayBackend,
            std::sync::Arc<tokio::sync::Mutex<Vec<String>>>,
            tokio::task::JoinHandle<()>,
            TempDir,
        ),
        Box<dyn std::error::Error>,
    > {
        let tmp = TempDir::new(label)?;
        let sock = tmp.0.join("sway.sock");
        let listener = UnixListener::bind(&sock)?;
        let sock_srv = sock.clone();
        let cmds = std::sync::Arc::new(tokio::sync::Mutex::new(Vec::<String>::new()));
        let cmds_srv = std::sync::Arc::clone(&cmds);
        let srv = tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                if let Ok(Some(req)) = read_i3_ipc_frame(&mut stream, &sock_srv).await {
                    match req.msg_type {
                        I3_MSG_GET_VERSION => {
                            let body = if is_fx {
                                br#"{"human_readable":"0.4.0","variant":"swayfx"}"#.as_slice()
                            } else {
                                br#"{"human_readable":"1.10.1","variant":"sway"}"#.as_slice()
                            };
                            let _ = write_i3_ipc_frame(
                                &mut stream,
                                I3_MSG_GET_VERSION,
                                body,
                                &sock_srv,
                            )
                            .await;
                        }
                        I3_MSG_RUN_COMMAND => {
                            if let Ok(s) = req.payload_str() {
                                cmds_srv.lock().await.push(s.to_owned());
                            }
                            let _ = write_i3_ipc_frame(
                                &mut stream,
                                I3_MSG_RUN_COMMAND,
                                br#"[{"success":true}]"#,
                                &sock_srv,
                            )
                            .await;
                        }
                        I3_MSG_GET_TREE => {
                            let body = br#"{"id":1,"type":"root","nodes":[{"id":2,"type":"output","nodes":[{"id":3,"type":"workspace","name":"__i3_scratch","nodes":[{"id":42,"type":"floating_con","app_id":"aether-scratchpad-magic","name":"magic"}]}]}]}"#.as_slice();
                            let _ =
                                write_i3_ipc_frame(&mut stream, I3_MSG_GET_TREE, body, &sock_srv)
                                    .await;
                        }
                        _ => {}
                    }
                }
            }
        });
        Ok((SwayBackend::from_socket_path(sock), cmds, srv, tmp))
    }

    #[tokio::test]
    async fn swayfx_enables_blur_and_corners_while_vanilla_sway_reports_no_blur()
    -> Result<(), Box<dyn std::error::Error>> {
        for (is_fx, label) in [(false, "vanilla"), (true, "swayfx")] {
            let (backend, cmds, srv, _tmp) = spawn_mock_sway(is_fx, label).await?;
            let (supports_blur, blur_on) = backend.query_blur_capability().await?;
            assert_eq!(supports_blur, is_fx);
            assert!(!blur_on);

            let mut batch = CompositorBatch::new();
            batch.push(CompositorAction::ApplyGeometry(GeometryConfig {
                rounding: 12,
                border_size: 2,
                gaps_in: 6,
                gaps_out: 10,
            }));
            batch.push(CompositorAction::ApplyEffects(EffectsConfig {
                blur_enabled: true,
                blur_size: 8,
                blur_passes: 2,
                wallpaper_transition: None,
                screen_shader: None,
            }));
            batch.push(CompositorAction::SetActiveBorderColor(HexColor::new(
                "#34d399",
            )?));
            backend.dispatch_batch(&batch).await?;
            assert_eq!(backend.query_blur_capability().await?, (is_fx, is_fx));
            backend.set_xcursor_theme("Bibata-Modern-Ice", 24).await?;
            assert!(
                backend
                    .set_xcursor_theme("Bibata; exec evil", 24)
                    .await
                    .is_err()
            );
            assert!(
                backend
                    .set_xcursor_theme("Bibata Modern", 24)
                    .await
                    .is_err()
            );

            let mut disabled = CompositorBatch::new();
            disabled.push(CompositorAction::ApplyEffects(EffectsConfig {
                blur_enabled: false,
                blur_size: 8,
                blur_passes: 2,
                wallpaper_transition: None,
                screen_shader: None,
            }));
            backend.dispatch_batch(&disabled).await?;
            assert_eq!(backend.query_blur_capability().await?, (is_fx, false));
            backend.toggle_special_workspace("magic").await?;

            let recorded = cmds.lock().await;
            let joined = recorded.join(" || ");
            assert!(joined.contains("gaps inner all set 6"));
            assert!(joined.contains("default_floating_border pixel 2"));
            assert!(joined.contains("client.focused #34d399"));
            assert!(joined.contains("client.focused_inactive"));
            assert!(joined.contains("client.unfocused"));
            assert!(joined.contains("client.urgent"));
            assert!(joined.contains("seat seat0 xcursor_theme Bibata-Modern-Ice 24"));
            assert!(joined.contains("[con_id=42] scratchpad show"));
            assert_eq!(joined.contains("corner_radius 12"), is_fx);
            assert_eq!(joined.contains("blur enable"), is_fx);
            assert_eq!(joined.contains("blur_xray enable"), is_fx);
            assert_eq!(joined.contains("shadows enable"), is_fx);
            assert_eq!(
                joined.contains("layer_effects \"aether:bar\" \"blur enable\""),
                is_fx
            );
            assert_eq!(joined.contains("blur disable"), is_fx);
            assert_eq!(joined.contains("shadows disable"), is_fx);
            assert_eq!(
                joined.contains("layer_effects \"aether:bar\" \"reset\""),
                is_fx
            );
            if !is_fx {
                assert!(!joined.contains("corner_radius"));
                assert!(!joined.contains("layer_effects"));
                assert!(!joined.contains("shadows"));
            }
            srv.abort();
        }
        Ok(())
    }

    #[test]
    fn parses_nested_tabbed_and_stacked_parent_layouts() {
        let tabbed_tree = serde_json::json!({
            "id": 1,
            "type": "root",
            "layout": "splith",
            "nodes": [{
                "id": 2,
                "type": "output",
                "layout": "output",
                "nodes": [{
                    "id": 3,
                    "type": "workspace",
                    "name": "1:code",
                    "layout": "splith",
                    "nodes": [{
                        "id": 10,
                        "type": "con",
                        "layout": "tabbed",
                        "nodes": [{
                            "id": 42,
                            "type": "con",
                            "layout": "none",
                            "focused": true,
                            "app_id": "foot",
                            "name": "nvim",
                            "marks": ["editor", "focus"]
                        }]
                    }]
                }]
            }]
        });
        let tabbed = parse_sway_tree_summary(&tabbed_tree);
        assert_eq!(tabbed.focused_layout, SwayContainerLayout::Tabbed);
        assert_eq!(tabbed.focused_marks, vec!["editor", "focus"]);

        let stacked_tree = serde_json::json!({
            "id": 1,
            "type": "root",
            "layout": "splith",
            "nodes": [{
                "id": 20,
                "type": "con",
                "layout": "stacked",
                "nodes": [{
                    "id": 55,
                    "type": "con",
                    "layout": "none",
                    "focused": true,
                    "app_id": "firefox",
                    "name": "Docs"
                }]
            }]
        });
        let stacked = parse_sway_tree_summary(&stacked_tree);
        assert_eq!(stacked.focused_layout, SwayContainerLayout::Stacked);
        assert!(stacked.focused_marks.is_empty());
    }

    #[test]
    fn extracts_i3_scratchpad_entries_and_window_class_fallback() {
        let tree = serde_json::json!({
            "id": 1,
            "type": "root",
            "layout": "splith",
            "nodes": [{
                "id": 2,
                "type": "output",
                "name": "__i3",
                "layout": "output",
                "nodes": [{
                    "id": 3,
                    "type": "workspace",
                    "name": "__i3_scratch",
                    "layout": "splith",
                    "nodes": [],
                    "floating_nodes": [
                        {
                            "id": 101,
                            "type": "floating_con",
                            "layout": "none",
                            "app_id": "ghostty",
                            "name": "scratch-term",
                            "marks": ["magic", " "]
                        },
                        {
                            "id": 202,
                            "type": "floating_con",
                            "layout": "none",
                            "window_properties": { "class": "KeePassXC" },
                            "name": "Vault",
                            "marks": ["vault"]
                        }
                    ]
                }]
            }]
        });
        let summary = parse_sway_tree_summary(&tree);
        assert_eq!(summary.scratchpad_entries.len(), 2);
        assert_eq!(summary.scratchpad_entries[0].con_id, 101);
        assert_eq!(
            summary.scratchpad_entries[0].app_id.as_deref(),
            Some("ghostty")
        );
        assert_eq!(summary.scratchpad_entries[0].title, "scratch-term");
        assert_eq!(summary.scratchpad_entries[0].marks, vec!["magic"]);
        assert_eq!(summary.scratchpad_entries[1].con_id, 202);
        assert_eq!(
            summary.scratchpad_entries[1].app_id.as_deref(),
            Some("KeePassXC")
        );
        assert_eq!(summary.scratchpad_entries[1].marks, vec!["vault"]);
    }

    #[test]
    fn parses_sway_workspaces_detail_preserving_names_and_urgent_flags() {
        let ws_json = serde_json::json!([
            {
                "num": 1,
                "name": "1:term",
                "focused": true,
                "visible": true,
                "urgent": false,
                "output": "DP-1"
            },
            {
                "num": -1,
                "name": "music",
                "focused": false,
                "visible": true,
                "urgent": true,
                "output": "HDMI-A-1"
            },
            {
                "num": 2,
                "name": "   ",
                "focused": false
            }
        ]);
        let parsed = parse_sway_workspaces_detail(&ws_json);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].num, 1);
        assert_eq!(parsed[0].name, "1:term");
        assert!(parsed[0].focused);
        assert!(!parsed[0].urgent);
        assert_eq!(parsed[0].output.as_deref(), Some("DP-1"));
        assert_eq!(parsed[1].num, -1);
        assert_eq!(parsed[1].name, "music");
        assert!(parsed[1].urgent);
        assert_eq!(parsed[1].output.as_deref(), Some("HDMI-A-1"));
    }

    #[test]
    fn parses_binding_mode_events_and_default_state() -> Result<(), serde_json::Error> {
        assert_eq!(
            parse_sway_binding_mode_event(&serde_json::json!({ "change": "resize" })),
            Some("resize".to_owned())
        );
        assert_eq!(
            parse_sway_binding_mode_event(&serde_json::json!({ "change": "   " })),
            None
        );
        let decoded: aether_protocol::SwayTreeState = serde_json::from_str("{}")?;
        assert_eq!(decoded.binding_mode, "default");
        assert_eq!(decoded.focused_layout, SwayContainerLayout::Unknown);
        assert!(decoded.focused_marks.is_empty());
        assert!(decoded.workspaces.is_empty());
        assert_eq!(decoded.scratchpad_count, 0);
        assert!(!decoded.is_swayfx);
        Ok(())
    }

    #[test]
    fn handles_malformed_json_shapes_without_panicking() {
        let empty = parse_sway_tree_summary(&serde_json::json!("not-an-object"));
        assert_eq!(empty.focused_layout, SwayContainerLayout::Unknown);
        assert!(empty.focused_marks.is_empty());
        assert!(empty.scratchpad_entries.is_empty());

        let nested_bad = serde_json::json!({
            "type": "root",
            "layout": "weird_layout",
            "nodes": [123, null, { "focused": true, "marks": [42, "ok"] }]
        });
        let summary = parse_sway_tree_summary(&nested_bad);
        assert_eq!(summary.focused_layout, SwayContainerLayout::Unknown);
        assert_eq!(summary.focused_marks, vec!["ok"]);

        assert!(parse_sway_workspaces_detail(&serde_json::json!({ "bad": true })).is_empty());
        assert_eq!(parse_sway_binding_mode_event(&serde_json::json!({})), None);
        assert_eq!(
            parse_sway_binding_mode_event(&serde_json::json!({ "change": 99 })),
            None
        );
    }

    #[test]
    fn translates_mode_event_frame_and_binding_state_json() -> Result<(), CompositorError> {
        let frame = I3IpcFrame {
            msg_type: I3_EVENT_MODE,
            payload: br#"{"change":"resize"}"#.to_vec(),
        };
        assert_eq!(
            parse_sway_event_frame(&frame)?,
            Some(CompositorEvent::BindingModeChanged {
                mode: "resize".to_owned(),
            })
        );
        let default_frame = I3IpcFrame {
            msg_type: I3_EVENT_MODE,
            payload: br#"{"change":"default"}"#.to_vec(),
        };
        assert_eq!(
            parse_sway_event_frame(&default_frame)?,
            Some(CompositorEvent::BindingModeChanged {
                mode: "default".to_owned(),
            })
        );
        assert_eq!(
            SwayBackend::parse_binding_state_json(&serde_json::json!({ "name": "resize" })),
            Some("resize".to_owned())
        );
        assert_eq!(
            SwayBackend::parse_binding_state_json(&serde_json::json!({ "name": "" })),
            None
        );
        Ok(())
    }

    #[tokio::test]
    async fn formats_sway_actions_rejects_injection_and_unsupported_backends()
    -> Result<(), CompositorError> {
        let cases = [
            (
                SwayAction::SetLayout {
                    target: SwayLayoutTarget::SplitH,
                },
                "layout splith",
            ),
            (
                SwayAction::SetLayout {
                    target: SwayLayoutTarget::SplitV,
                },
                "layout splitv",
            ),
            (
                SwayAction::SetLayout {
                    target: SwayLayoutTarget::ToggleSplit,
                },
                "layout toggle splith splitv",
            ),
            (
                SwayAction::SetLayout {
                    target: SwayLayoutTarget::Tabbed,
                },
                "layout tabbed",
            ),
            (
                SwayAction::SetLayout {
                    target: SwayLayoutTarget::Stacking,
                },
                "layout stacking",
            ),
            (SwayAction::FocusParent, "focus parent"),
            (SwayAction::FocusChild, "focus child"),
            (SwayAction::ScratchpadShowAny, "scratchpad show"),
            (SwayAction::MoveFocusedToScratchpad, "move scratchpad"),
            (
                SwayAction::FocusScratchpadCon { con_id: 42 },
                "[con_id=42] scratchpad show",
            ),
            (SwayAction::ExitBindingMode, "mode \"default\""),
            (
                SwayAction::SwitchWorkspaceByName {
                    name: "2:dev".to_owned(),
                },
                "workspace \"2:dev\"",
            ),
        ];
        for (action, expected) in cases {
            assert_eq!(format_sway_action_command(&action)?, expected);
        }

        assert!(format_sway_action_command(&SwayAction::FocusScratchpadCon { con_id: 0 }).is_err());
        assert!(
            format_sway_action_command(&SwayAction::FocusScratchpadCon { con_id: -5 }).is_err()
        );
        assert!(
            format_sway_action_command(&SwayAction::SwitchWorkspaceByName {
                name: "1; exec evil".to_owned(),
            })
            .is_err()
        );
        assert!(
            format_sway_action_command(&SwayAction::SwitchWorkspaceByName {
                name: "1\" && sh".to_owned(),
            })
            .is_err()
        );

        let niri = crate::niri::NiriBackend::from_socket_path(PathBuf::from("/nonexistent/niri"));
        assert!(matches!(
            niri.dispatch_sway_action(SwayAction::FocusParent).await,
            Err(CompositorError::UnsupportedCapability {
                compositor: "niri",
                capability: "sway_action",
            })
        ));
        assert!(matches!(
            niri.query_sway_scratchpad_list().await,
            Err(CompositorError::UnsupportedCapability {
                compositor: "niri",
                capability: "sway_scratchpad_list",
            })
        ));

        let hypr =
            crate::hyprland::HyprlandBackend::from_paths(crate::hyprland::HyprlandPaths::new(
                PathBuf::from("/nonexistent/hypr.sock"),
                PathBuf::from("/nonexistent/hypr2.sock"),
            ));
        assert!(matches!(
            hypr.dispatch_sway_action(SwayAction::ExitBindingMode).await,
            Err(CompositorError::UnsupportedCapability {
                compositor: "hyprland",
                capability: "sway_action",
            })
        ));
        Ok(())
    }

    #[test]
    fn detects_sway_vanilla_and_emits_zero_fx_commands() {
        let vanilla = serde_json::json!({
            "human_readable": "1.12",
            "variant": "sway"
        });
        assert!(!is_swayfx_version_value(&vanilla));
        let effects = EffectsConfig {
            blur_enabled: true,
            blur_size: 8,
            blur_passes: 3,
            wallpaper_transition: None,
            screen_shader: None,
        };
        assert!(format_sway_effects(&effects, false).is_none());
        let geom = format_sway_geometry(
            &GeometryConfig {
                rounding: 14,
                border_size: 2,
                gaps_in: 6,
                gaps_out: 10,
            },
            false,
        );
        assert!(!geom.contains("corner_radius"));
        assert!(!geom.contains("blur"));
        assert!(!geom.contains("shadows"));
        assert!(!geom.contains("layer_effects"));
    }

    #[test]
    fn detects_swayfx_variants_and_builds_full_fx_commands() {
        let by_variant = serde_json::json!({
            "human_readable": "0.4.0",
            "variant": "swayfx"
        });
        let by_human = serde_json::json!({
            "human_readable": "sway-fx 0.5.0",
            "variant": "custom"
        });
        assert!(is_swayfx_version_value(&by_variant));
        assert!(is_swayfx_version_value(&by_human));

        let effects = EffectsConfig {
            blur_enabled: true,
            blur_size: 10,
            blur_passes: 4,
            wallpaper_transition: None,
            screen_shader: None,
        };
        let cmds = build_swayfx_effect_commands(&effects, 16, false, false);
        assert_eq!(cmds[0], "corner_radius 16");
        assert_eq!(cmds[1], "blur enable");
        assert_eq!(cmds[2], "blur_passes 4");
        assert_eq!(cmds[3], "blur_radius 10");
        assert_eq!(cmds[4], "shadows enable");
        assert_eq!(
            cmds[5],
            "layer_effects \"quickshell\" blur enable; shadows enable"
        );
    }

    #[test]
    fn suppresses_swayfx_blur_and_shadows_in_eco_mode() {
        let effects = EffectsConfig {
            blur_enabled: true,
            blur_size: 8,
            blur_passes: 3,
            wallpaper_transition: None,
            screen_shader: None,
        };
        let cmds = build_swayfx_effect_commands(&effects, 12, true, false);
        assert!(cmds.contains(&"blur disable".to_owned()));
        assert!(cmds.contains(&"shadows disable".to_owned()));
        assert!(cmds.contains(&"layer_effects \"quickshell\" \"reset\"".to_owned()));
    }

    #[test]
    fn suppresses_swayfx_blur_and_shadows_for_solid_or_clean_glass() {
        let effects = EffectsConfig {
            blur_enabled: true,
            blur_size: 8,
            blur_passes: 3,
            wallpaper_transition: None,
            screen_shader: None,
        };
        let cmds = build_swayfx_effect_commands(&effects, 12, false, true);
        assert!(cmds.contains(&"blur disable".to_owned()));
        assert!(cmds.contains(&"shadows disable".to_owned()));
        assert!(cmds.contains(&"layer_effects \"quickshell\" \"reset\"".to_owned()));
    }
}
