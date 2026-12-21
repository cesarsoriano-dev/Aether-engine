use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as FmtWrite;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use aether_protocol::{GeometryConfig, HexColor, KeyboardLayout, PointerAccelProfile};

use crate::backend::{CompositorAction, FeatureToggle, SurgicalWindowRule};
use crate::error::CompositorError;

const KDL_FILENAME: &str = "niri_aether.kdl";
static KDL_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct NiriKdlState {
    pub geometry: Option<GeometryConfig>,
    pub active_border_color: Option<HexColor>,
    pub keyboard_layout: Option<KeyboardLayout>,
    pub pointer_accel: Option<PointerAccelProfile>,
    pub surgical_rules: BTreeMap<String, SurgicalWindowRule>,
}

impl NiriKdlState {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            geometry: None,
            active_border_color: None,
            keyboard_layout: None,
            pointer_accel: None,
            surgical_rules: BTreeMap::new(),
        }
    }

    pub fn apply_action(&mut self, action: &CompositorAction) -> bool {
        match action {
            CompositorAction::ApplyGeometry(geometry) => {
                self.geometry = Some(geometry.clone());
                true
            }
            CompositorAction::SetActiveBorderColor(color) => {
                self.active_border_color = Some(color.clone());
                true
            }
            CompositorAction::SetKeyboardLayout(layout) => {
                self.keyboard_layout = Some(layout.clone());
                true
            }
            CompositorAction::SetPointerAccel(profile) => {
                self.pointer_accel = Some(*profile);
                true
            }
            CompositorAction::ApplySurgicalRule(rule) => self.record_surgical_rule(rule),
            CompositorAction::ApplyEffects(_)
            | CompositorAction::SwitchWorkspace(_)
            | CompositorAction::MoveWindowToWorkspace(_) => false,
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
    append_settings_hub_window_rule(&mut out);
    append_surgical_window_rules(&mut out, state);
    out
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

fn append_layout_block(out: &mut String, state: &NiriKdlState) {
    if state.geometry.is_none() && state.active_border_color.is_none() {
        return;
    }
    out.push_str("layout {\n");
    if let Some(geometry) = &state.geometry {
        let _ = writeln!(out, "    gaps {}", geometry.gaps_in);
        let _ = writeln!(out, "    struts {{");
        let _ = writeln!(out, "        left {}", geometry.gaps_out);
        let _ = writeln!(out, "        right {}", geometry.gaps_out);
        let _ = writeln!(out, "        top {}", geometry.gaps_out);
        let _ = writeln!(out, "        bottom {}", geometry.gaps_out);
        let _ = writeln!(out, "    }}");
    }
    if state.geometry.is_some() || state.active_border_color.is_some() {
        out.push_str("    border {\n");
        if let Some(geometry) = &state.geometry {
            if geometry.border_size == 0 {
                out.push_str("        off\n");
            } else {
                let _ = writeln!(out, "        width {}", geometry.border_size);
            }
        }
        if let Some(color) = &state.active_border_color {
            let escaped = escape_kdl_string(color.as_str());
            let _ = writeln!(out, "        active-color \"{escaped}\"");
        }
        out.push_str("    }\n");
    }
    if let Some(color) = &state.active_border_color {
        let escaped = escape_kdl_string(color.as_str());
        out.push_str("    focus-ring {\n");
        let _ = writeln!(out, "        active-color \"{escaped}\"");
        out.push_str("    }\n");
    }
    out.push_str("}\n");
}

fn append_global_rounding_rule(out: &mut String, state: &NiriKdlState) {
    let Some(geometry) = &state.geometry else {
        return;
    };
    out.push_str("window-rule {\n");
    let _ = writeln!(out, "    geometry-corner-radius {}", geometry.rounding);
    out.push_str("    clip-to-geometry true\n");
    out.push_str("}\n");
}

fn append_settings_hub_window_rule(out: &mut String) {
    out.push_str("window-rule {\n");
    out.push_str("    match title=r#\"^Aether Settings Hub$\"#\n");
    out.push_str("    open-floating true\n");
    out.push_str("    border {\n");
    out.push_str("        off\n");
    out.push_str("    }\n");
    out.push_str("}\n");
}

fn append_surgical_window_rules(out: &mut String, state: &NiriKdlState) {
    for (window_key, rule) in &state.surgical_rules {
        let matcher = escape_kdl_string(&format!("^{}$", escape_regex_literal(window_key)));
        out.push_str("window-rule {\n");
        let _ = writeln!(out, "    match app-id=r#\"{matcher}\"#");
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

fn escape_kdl_string(input: &str) -> String {
    let mut escaped = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '"' => escaped.push_str("\\\""),
            '\n' | '\r' => {}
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
