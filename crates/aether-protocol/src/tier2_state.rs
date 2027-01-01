use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const DEFAULT_TAG_COUNT: u8 = 9;
pub const MAX_TAG_COUNT: u8 = 32;
pub const MAX_HANDLE_ID_LEN: usize = 64;
pub const MAX_LAYOUT_TOKEN_LEN: usize = 64;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ToplevelWindowItem {
    #[serde(default)]
    pub handle_id: String,
    #[serde(default)]
    pub app_id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub is_active: bool,
    #[serde(default)]
    pub is_minimized: bool,
    #[serde(default)]
    pub is_maximized: bool,
    #[serde(default)]
    pub is_fullscreen: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LabwcTaskbarState {
    #[serde(default)]
    pub windows: Vec<ToplevelWindowItem>,
    #[serde(default = "default_desktop_count")]
    pub desktop_count: u16,
    #[serde(default = "default_active_desktop")]
    pub active_desktop: u16,
    #[serde(default)]
    pub desktop_names: Vec<String>,
}

const fn default_desktop_count() -> u16 {
    1
}

const fn default_active_desktop() -> u16 {
    1
}

impl Default for LabwcTaskbarState {
    fn default() -> Self {
        Self {
            windows: Vec::new(),
            desktop_count: default_desktop_count(),
            active_desktop: default_active_desktop(),
            desktop_names: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TagBitmaskState {
    #[serde(default)]
    pub focused_mask: u32,
    #[serde(default)]
    pub occupied_mask: u32,
    #[serde(default)]
    pub urgent_mask: u32,
    #[serde(default = "default_tag_count")]
    pub tag_count: u8,
    #[serde(default)]
    pub layout_symbol: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_namespace: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focused_title: Option<String>,
}

const fn default_tag_count() -> u8 {
    DEFAULT_TAG_COUNT
}

impl Default for TagBitmaskState {
    fn default() -> Self {
        Self {
            focused_mask: 0,
            occupied_mask: 0,
            urgent_mask: 0,
            tag_count: DEFAULT_TAG_COUNT,
            layout_symbol: String::new(),
            layout_namespace: None,
            focused_title: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum LabwcWindowAction {
    Focus { handle_id: String },
    ToggleMinimize { handle_id: String },
    ToggleMaximize { handle_id: String },
    Close { handle_id: String },
    SwitchDesktop { index: u16 },
}

impl LabwcWindowAction {
    pub fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::Focus { handle_id }
            | Self::ToggleMinimize { handle_id }
            | Self::ToggleMaximize { handle_id }
            | Self::Close { handle_id } => validate_handle_id(handle_id),
            Self::SwitchDesktop { index } => {
                if *index == 0 {
                    Err("desktop index must be >= 1")
                } else {
                    Ok(())
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RiverTagAction {
    SetFocusedTags { mask: u32 },
    ToggleFocusedTags { mask: u32 },
    SetViewTags { mask: u32 },
    ToggleViewTags { mask: u32 },
    SendLayoutCmd { namespace: String, command: String },
}

impl RiverTagAction {
    pub fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::SetFocusedTags { mask }
            | Self::ToggleFocusedTags { mask }
            | Self::SetViewTags { mask }
            | Self::ToggleViewTags { mask } => {
                if *mask == 0 {
                    Err("tag bitmask must be non-zero")
                } else {
                    Ok(())
                }
            }
            Self::SendLayoutCmd { namespace, command } => {
                validate_layout_token(namespace)?;
                validate_layout_token(command)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MangoAction {
    ViewTag { mask: u32 },
    ToggleTag { mask: u32 },
    CycleLayout,
    FocusStackNext,
    FocusStackPrev,
}

impl MangoAction {
    pub fn validate(&self) -> Result<(), &'static str> {
        match self {
            Self::ViewTag { mask } | Self::ToggleTag { mask } => {
                if *mask == 0 {
                    Err("tag bitmask must be non-zero")
                } else {
                    Ok(())
                }
            }
            Self::CycleLayout | Self::FocusStackNext | Self::FocusStackPrev => Ok(()),
        }
    }
}

fn validate_handle_id(raw: &str) -> Result<(), &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_HANDLE_ID_LEN {
        return Err("handle_id must be 1..=64 bytes");
    }
    if trimmed
        .bytes()
        .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return Err("handle_id must not contain whitespace or control chars");
    }
    Ok(())
}

fn validate_layout_token(raw: &str) -> Result<(), &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_LAYOUT_TOKEN_LEN {
        return Err("layout token must be 1..=64 bytes");
    }
    if trimmed.chars().any(|c| {
        c.is_control()
            || matches!(
                c,
                ';' | '|' | '&' | '$' | '`' | '"' | '\'' | '\\' | '<' | '>'
            )
    }) {
        return Err("layout token contains unsafe characters");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_labwc_taskbar_and_tag_bitmask_json() -> Result<(), serde_json::Error> {
        let taskbar = LabwcTaskbarState {
            windows: vec![ToplevelWindowItem {
                handle_id: "wl-101".to_owned(),
                app_id: "foot".to_owned(),
                title: "Shell".to_owned(),
                is_active: true,
                is_minimized: false,
                is_maximized: false,
                is_fullscreen: false,
                workspace_id: Some("1".to_owned()),
            }],
            desktop_count: 4,
            active_desktop: 2,
            desktop_names: vec!["main".to_owned(), "web".to_owned()],
        };
        let encoded_tb = serde_json::to_string(&taskbar)?;
        let decoded_tb: LabwcTaskbarState = serde_json::from_str(&encoded_tb)?;
        assert_eq!(decoded_tb, taskbar);

        let tags = TagBitmaskState {
            focused_mask: 0b0101,
            occupied_mask: 0b1111,
            urgent_mask: 0b0010,
            tag_count: 9,
            layout_symbol: "[]=".to_owned(),
            layout_namespace: Some("rivertile".to_owned()),
            focused_title: Some("nvim".to_owned()),
        };
        let encoded_tags = serde_json::to_string(&tags)?;
        let decoded_tags: TagBitmaskState = serde_json::from_str(&encoded_tags)?;
        assert_eq!(decoded_tags, tags);
        Ok(())
    }

    #[test]
    fn defaults_gracefully_when_optional_fields_are_omitted() -> Result<(), serde_json::Error> {
        let tags: TagBitmaskState = serde_json::from_str("{}")?;
        assert_eq!(tags.tag_count, 9);
        assert_eq!(tags.focused_mask, 0);
        assert_eq!(tags.occupied_mask, 0);
        assert_eq!(tags.urgent_mask, 0);
        assert!(tags.layout_symbol.is_empty());
        assert!(tags.layout_namespace.is_none());

        let taskbar: LabwcTaskbarState = serde_json::from_str("{}")?;
        assert!(taskbar.windows.is_empty());
        assert_eq!(taskbar.desktop_count, 1);
        assert_eq!(taskbar.active_desktop, 1);
        Ok(())
    }

    #[test]
    fn validates_labwc_river_and_mango_action_payloads() {
        assert!(
            LabwcWindowAction::Focus {
                handle_id: "wl-42".to_owned()
            }
            .validate()
            .is_ok()
        );
        assert!(
            LabwcWindowAction::Focus {
                handle_id: "bad id".to_owned()
            }
            .validate()
            .is_err()
        );
        assert!(
            LabwcWindowAction::SwitchDesktop { index: 0 }
                .validate()
                .is_err()
        );
        assert!(
            LabwcWindowAction::SwitchDesktop { index: 2 }
                .validate()
                .is_ok()
        );

        assert!(
            RiverTagAction::SetFocusedTags { mask: 0 }
                .validate()
                .is_err()
        );
        assert!(
            RiverTagAction::SetFocusedTags { mask: 0b100 }
                .validate()
                .is_ok()
        );
        assert!(
            RiverTagAction::SendLayoutCmd {
                namespace: "rivertile".to_owned(),
                command: "main-count +1".to_owned(),
            }
            .validate()
            .is_ok()
        );
        assert!(
            RiverTagAction::SendLayoutCmd {
                namespace: "river;rm".to_owned(),
                command: "main-count +1".to_owned(),
            }
            .validate()
            .is_err()
        );

        assert!(MangoAction::ViewTag { mask: 0 }.validate().is_err());
        assert!(MangoAction::ToggleTag { mask: 0b10 }.validate().is_ok());
        assert!(MangoAction::CycleLayout.validate().is_ok());
        assert!(MangoAction::FocusStackNext.validate().is_ok());
        assert!(MangoAction::FocusStackPrev.validate().is_ok());
    }

    #[test]
    fn roundtrips_tier2_ipc_commands_and_keeps_legacy_snapshot_compatible()
    -> Result<(), serde_json::Error> {
        let cmd_labwc = crate::ipc::IpcCommand::LabwcAction {
            action: LabwcWindowAction::ToggleMaximize {
                handle_id: "wl-9".to_owned(),
            },
        };
        let cmd_river = crate::ipc::IpcCommand::RiverAction {
            action: RiverTagAction::ToggleFocusedTags { mask: 0b0010 },
        };
        let cmd_mango = crate::ipc::IpcCommand::MangoAction {
            action: MangoAction::CycleLayout,
        };
        for cmd in [cmd_labwc, cmd_river, cmd_mango] {
            let encoded = serde_json::to_string(&cmd)?;
            let decoded: crate::ipc::IpcCommand = serde_json::from_str(&encoded)?;
            assert_eq!(decoded, cmd);
        }

        let legacy_snapshot = serde_json::json!({
            "protocol_version": crate::ipc::IPC_PROTOCOL_VERSION,
            "state_revision": 1,
            "active_theme": "evergreen",
            "mode": "dark",
            "accent_color": "#4c9a6e",
            "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
            "wallpapers": {}
        });
        let decoded: crate::ipc::ActiveState = serde_json::from_value(legacy_snapshot)?;
        assert!(decoded.labwc_taskbar.is_none());
        assert!(decoded.tag_bitmask_state.is_none());
        Ok(())
    }
}
