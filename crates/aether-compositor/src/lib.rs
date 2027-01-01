pub mod awesome;
pub mod backend;
pub mod bspwm;
pub mod error;
pub mod hyprland;
pub mod i3;
pub mod i3_config;
pub mod i3ipc_common;
pub mod labwc_config;
pub mod mangowc;
pub mod niri;
pub mod niri_kdl;
pub mod niri_strip;
pub mod openbox;
pub mod qtile;
pub mod river;
pub mod sway;
pub mod sway_config;
pub mod wayland_std;

pub use awesome::{
    AWESOME_RESTART_EXPR, AWESOME_SIGNAL_EXPR, AWESOME_THEME_LUA_FILENAME, AwesomeBackend,
    AwesomeClientPlan, AwesomeThemeInput, AwesomeTransport, SystemAwesomeTransport,
    plan_awesome_restart, plan_awesome_signal, render_awesome_beautiful_lua,
    write_awesome_theme_lua_atomic,
};
pub use backend::{
    BackendFuture, CompositorAction, CompositorBackend, CompositorBatch, CompositorEvent,
    CompositorWindowInfo, CompositorWorkarea, FeatureToggle, MonitorTopologyEntry,
    SurgicalWindowRule, WorkspaceSnapshot,
};
pub use bspwm::{
    BSPWM_THEME_SCRIPT_FILENAME, BspcCommandPlan, BspcReport, BspcTransport, BspwmBackend,
    BspwmThemeInput, SystemBspcTransport, ensure_bspwm_theme_script_materialized,
    parse_bspc_report_line, plan_bspwm_config_batch, render_bspwm_theme_script,
    validate_bspwm_desktop, write_bspwm_theme_script_atomic,
};
pub use error::CompositorError;
pub use hyprland::{
    HyprlandBackend, HyprlandPaths, format_hyprland_batch, format_hyprland_monitor_legacy,
    format_hyprland_monitor_lua, parse_hyprland_event_line, parse_hyprland_monitors_json,
    parse_hyprland_workspace_snapshot,
};
pub use i3::{
    I3Backend, I3CommandTransport, format_i3_batch, format_i3_geometry, format_i3_surgical_rule,
    parse_i3_event_frame, parse_i3_outputs_json, validate_i3_token,
};
pub use i3_config::{
    I3_THEME_CONF_FILENAME, I3ClientColors, I3ThemeConfig, PICOM_CONF_FILENAME, PicomBackendKind,
    PicomConfig, PicomToggle, default_i3_generated_dir, render_i3_theme_conf, render_picom_conf,
    write_i3_theme_conf_atomic, write_picom_conf_atomic,
};
pub use i3ipc_common::{
    DEFAULT_I3_IPC_TIMEOUT, I3_EVENT_MODE, I3_EVENT_OUTPUT, I3_EVENT_SHUTDOWN, I3_EVENT_TICK,
    I3_EVENT_WINDOW, I3_EVENT_WORKSPACE, I3_IPC_EVENT_MASK, I3_IPC_HEADER_LEN, I3_IPC_MAGIC,
    I3_MSG_GET_BAR_CONFIG, I3_MSG_GET_BINDING_MODES, I3_MSG_GET_BINDING_STATE, I3_MSG_GET_CONFIG,
    I3_MSG_GET_INPUTS, I3_MSG_GET_MARKS, I3_MSG_GET_OUTPUTS, I3_MSG_GET_SEATS, I3_MSG_GET_TREE,
    I3_MSG_GET_VERSION, I3_MSG_GET_WORKSPACES, I3_MSG_RUN_COMMAND, I3_MSG_SEND_TICK,
    I3_MSG_SUBSCRIBE, I3IpcClient, I3IpcError, I3IpcEventStream, I3IpcFrame,
    MAX_I3_IPC_PAYLOAD_BYTES, SWAY_EVENT_INPUT, decode_i3_ipc_frame, decode_i3_ipc_header,
    encode_i3_ipc_frame, read_i3_ipc_frame, resolve_i3_ipc_socket_from_env,
    validate_run_command_reply, write_i3_ipc_frame,
};
pub use labwc_config::{
    StackingThemeInput, ensure_labwc_themerc_override_materialized, render_openbox_themerc,
    sanitize_themerc_hex, write_labwc_themerc_override_from_input,
};
pub use mangowc::{
    MANGOWC_THEME_CONF_FILENAME, MangoBackend, MangoCommandPlan, MangoStatusEvent, MangoThemeInput,
    MangoTransport, UnconnectedMangoTransport, apply_mangowc_status_event,
    ensure_mangowc_theme_conf_materialized, parse_mangowc_status_line, plan_mango_action,
    render_mangowc_theme_conf, write_mangowc_theme_conf_atomic,
};
pub use niri::format_niri_action_json;
pub use niri::{
    NiriBackend, format_niri_actions, parse_niri_event_line, parse_niri_workspace_snapshot,
};
pub use niri_kdl::{
    NiriKdlState, NiriTabPosition, NiriThemeTokens, default_niri_kdl_path,
    ensure_niri_kdl_materialized, render_niri_kdl, write_niri_kdl_atomic,
};
pub use niri_strip::{NiriStripReducer, parse_niri_strip_state};
pub use openbox::{
    OPENBOX_THEME_NAME, OPENBOX_THEME_SUBPATH, OpenboxBackend, OpenboxTransport,
    SystemOpenboxTransport, build_openbox_picom_config, openbox_opt_in_symlink_path,
    openbox_theme_path, write_openbox_picom_atomic, write_openbox_themerc_atomic,
};
pub use qtile::{
    QTILE_PALETTE_PY_FILENAME, QtileBackend, QtileCmdPlan, QtileThemeInput, QtileTransport,
    SystemQtileTransport, detect_qtile_env, plan_qtile_reload, plan_qtile_switch_group,
    render_qtile_palette_py, write_qtile_palette_py_atomic,
};
pub use river::{
    RIVER_THEME_SCRIPT_FILENAME, RiverBackend, RiverStatusEvent, RiverStatusReducer,
    RiverThemeInput, RiverWorkspaceState, RiverctlCommandPlan, RiverctlTransport,
    SystemRiverctlTransport, compute_occupied_mask, decode_river_tag_mask, decode_tag_mask,
    detect_river_env, detect_river_from_env, encode_river_tag_mask, encode_tag_mask,
    ensure_river_theme_script_materialized, format_river_hex_color, map_river_status_to_workspaces,
    plan_background_color, plan_border_color_focused, plan_border_color_unfocused,
    plan_border_color_urgent, plan_river_action, plan_river_border_width, plan_set_focused_tags,
    plan_toggle_focused_tags, plan_xcursor_theme, render_river_theme_script,
    write_river_theme_script_atomic,
};
pub use sway::{
    SwayBackend, SwayTreeSummary, SwayVersionInfo, build_swayfx_effect_commands,
    detect_swayfx_from_version_json, format_sway_action_command, format_sway_batch,
    format_sway_effects, format_sway_geometry, format_sway_surgical_rule, is_swayfx_version_value,
    parse_sway_binding_mode_event, parse_sway_event_frame, parse_sway_outputs_json,
    parse_sway_tree_summary, parse_sway_workspaces_detail, validate_sway_token,
};
pub use sway_config::{
    SWAY_THEME_CONF_FILENAME, SwayThemeConfigInput, default_sway_generated_dir,
    ensure_sway_theme_conf_materialized, render_sway_theme_conf, sanitize_sway_cursor_theme,
    write_sway_theme_conf_atomic,
};
pub use wayland_std::{
    DwlIpcTagEvent, EXT_WORKSPACE_STATE_ACTIVE, EXT_WORKSPACE_STATE_HIDDEN,
    EXT_WORKSPACE_STATE_URGENT, ExtWorkspaceEvent, ForeignToplevelEvent,
    LABWC_THEMERC_OVERRIDE_FILENAME, LabwcThemeConfig, UnconnectedWaylandStdTransport,
    WaylandStdBackend, WaylandStdCommand, WaylandStdFlavor, WaylandStdProtocolEvent,
    WaylandStdState, WaylandStdStateReducer, WaylandStdTransport, default_labwc_generated_dir,
    detect_wayland_std_flavor, detect_wayland_std_flavor_from_env, parse_dwl_ipc_tag_line,
    render_labwc_themerc_override, write_labwc_themerc_override_atomic,
};

#[cfg(test)]
mod tests {
    use aether_protocol::{
        GeometryConfig, HexColor, KeyboardLayout, MonitorName, PointerAccelProfile, WindowId,
    };

    use super::*;

    #[test]
    fn hyprland_batch_formats_geometry_with_batch_prefix() {
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::ApplyGeometry(GeometryConfig {
            rounding: 16,
            border_size: 2,
            gaps_in: 6,
            gaps_out: 12,
        }));

        let payload = format_hyprland_batch(&batch);
        assert_eq!(
            payload,
            "[[BATCH]] keyword decoration:rounding 16; keyword general:border_size 2; keyword general:gaps_in 6; keyword general:gaps_out 12"
        );
    }

    #[test]
    fn hyprland_surgical_rule_formats_border_color_for_window() -> Result<(), CompositorError> {
        let rule = SurgicalWindowRule::for_window(WindowId::new("0x55a8f12c")?)
            .with_border_color(HexColor::new("#ff3333")?);
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::ApplySurgicalRule(rule));

        let payload = format_hyprland_batch(&batch);
        assert_eq!(
            payload,
            "[[BATCH]] dispatch setprop address:0x55a8f12c activebordercolor rgb(ff3333)"
        );
        Ok(())
    }

    #[test]
    fn hyprland_parses_openwindow_event_line() -> Result<(), CompositorError> {
        let event = parse_hyprland_event_line("openwindow>>55a8f12c,1,ghostty,nvim main.rs\n")?;
        assert_eq!(
            event,
            Some(CompositorEvent::WindowOpened {
                window_id: WindowId::new("0x55a8f12c")?,
                class: "ghostty".to_owned(),
                title: "nvim main.rs".to_owned(),
            })
        );
        Ok(())
    }

    #[test]
    fn hyprland_parses_monitoradded_event_line() -> Result<(), CompositorError> {
        let event = parse_hyprland_event_line("monitoradded>>DP-1\n")?;
        assert_eq!(
            event,
            Some(CompositorEvent::MonitorAdded {
                monitor: MonitorName::new("DP-1")?,
            })
        );
        Ok(())
    }

    #[test]
    fn niri_formats_floating_surgical_rule_as_ndjson() -> Result<(), CompositorError> {
        let rule = SurgicalWindowRule::for_window(WindowId::new("42")?)
            .with_floating_centered(FeatureToggle::Enabled);
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::ApplySurgicalRule(rule));

        let lines = format_niri_actions(&batch)?;
        assert_eq!(
            lines,
            vec!["{\"Action\":{\"MoveWindowToFloating\":{\"id\":42}}}\n".to_owned()]
        );
        Ok(())
    }

    #[test]
    fn niri_parses_window_opened_event_line() -> Result<(), CompositorError> {
        let raw = r#"{"WindowOpenedOrChanged":{"window":{"id":42,"app_id":"steam_app_730","title":"CS2"}}}"#;
        let event = parse_niri_event_line(raw)?;
        assert_eq!(
            event,
            Some(CompositorEvent::WindowOpened {
                window_id: WindowId::new("42")?,
                class: "steam_app_730".to_owned(),
                title: "CS2".to_owned(),
            })
        );
        Ok(())
    }

    #[test]
    fn hyprland_batch_formats_keyboard_layout_keyword() -> Result<(), CompositorError> {
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::SetKeyboardLayout(KeyboardLayout::new(
            "latam",
        )?));

        let payload = format_hyprland_batch(&batch);
        assert_eq!(payload, "[[BATCH]] keyword input:kb_layout latam");
        Ok(())
    }

    #[test]
    fn hyprland_batch_formats_pointer_accel_profile_keyword() {
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::SetPointerAccel(PointerAccelProfile::Flat));

        let payload = format_hyprland_batch(&batch);
        assert_eq!(payload, "[[BATCH]] keyword input:accel_profile flat");
    }

    #[test]
    fn niri_reloads_config_for_keyboard_and_pointer_updates() -> Result<(), CompositorError> {
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::SetKeyboardLayout(KeyboardLayout::new(
            "es",
        )?));

        let lines = format_niri_actions(&batch)?;
        assert_eq!(
            lines,
            vec!["{\"Action\":{\"LoadConfigFile\":{}}}\n".to_owned()]
        );
        Ok(())
    }

    #[test]
    fn hyprland_parses_workspacev2_and_activewindow_events() -> Result<(), CompositorError> {
        let ws = parse_hyprland_event_line("workspacev2>>3,3\n")?;
        assert_eq!(ws, Some(CompositorEvent::WorkspaceFocused { id: 3 }));
        Ok(())
    }

    #[test]
    fn hyprland_parses_activewindow_class_event() -> Result<(), CompositorError> {
        let win = parse_hyprland_event_line("activewindow>>com.mitchellh.ghostty,nvim\n")?;
        assert_eq!(
            win,
            Some(CompositorEvent::ActiveWindowChanged {
                class: Some("com.mitchellh.ghostty".to_owned()),
                title: "nvim".to_owned(),
            })
        );
        Ok(())
    }

    #[test]
    fn hyprland_batch_formats_workspace_switch_and_move() {
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::SwitchWorkspace(4));
        batch.push(CompositorAction::MoveWindowToWorkspace(2));
        assert_eq!(
            format_hyprland_batch(&batch),
            "[[BATCH]] dispatch workspace 4; dispatch movetoworkspace 2"
        );
    }

    #[test]
    fn hyprland_workspace_snapshot_hydrates_sorted_occupied_ids() {
        let snap = parse_hyprland_workspace_snapshot(
            r#"{"id": 2, "name": "2"}"#,
            r#"[{"id": 4, "windows": 1}, {"id": 1, "windows": 2}, {"id": 3, "windows": 0}]"#,
            Some(r#"{"class": "firefox"}"#),
        );
        assert_eq!(
            snap,
            Some(WorkspaceSnapshot {
                active_workspace: 2,
                occupied_workspaces: vec![1, 2, 4],
                active_window_class: Some("firefox".to_owned()),
            })
        );
    }

    #[test]
    fn niri_batch_deduplicates_config_reload_and_formats_tiling_toggle()
    -> Result<(), CompositorError> {
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::ApplyGeometry(GeometryConfig {
            rounding: 12,
            border_size: 2,
            gaps_in: 6,
            gaps_out: 10,
        }));
        batch.push(CompositorAction::SetActiveBorderColor(HexColor::new(
            "#4c9a6e",
        )?));
        batch.push(CompositorAction::SetKeyboardLayout(KeyboardLayout::new(
            "latam",
        )?));
        batch.push(CompositorAction::ApplySurgicalRule(
            SurgicalWindowRule::for_window(WindowId::new("77")?)
                .with_floating_centered(FeatureToggle::Disabled),
        ));

        let lines = format_niri_actions(&batch)?;
        assert_eq!(
            lines,
            vec![
                "{\"Action\":{\"LoadConfigFile\":{}}}\n".to_owned(),
                "{\"Action\":{\"MoveWindowToTiling\":{\"id\":77}}}\n".to_owned(),
            ]
        );
        Ok(())
    }

    #[test]
    fn niri_ignores_hyprland_only_effects_without_error() -> Result<(), CompositorError> {
        let rule = SurgicalWindowRule::for_window(WindowId::new("42")?)
            .with_blur(FeatureToggle::Enabled)
            .with_tearing(FeatureToggle::Enabled);
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::ApplySurgicalRule(rule));
        assert!(format_niri_actions(&batch)?.is_empty());
        Ok(())
    }

    #[test]
    fn niri_kdl_renders_geometry_borders_xkb_pointer_and_window_rule() -> Result<(), CompositorError>
    {
        let mut state = NiriKdlState::new();
        state.apply_action(&CompositorAction::ApplyGeometry(GeometryConfig {
            rounding: 16,
            border_size: 3,
            gaps_in: 8,
            gaps_out: 14,
        }));
        state.apply_action(&CompositorAction::SetActiveBorderColor(HexColor::new(
            "#34d399",
        )?));
        state.apply_action(&CompositorAction::SetKeyboardLayout(KeyboardLayout::new(
            "es",
        )?));
        state.apply_action(&CompositorAction::SetPointerAccel(
            PointerAccelProfile::Adaptive,
        ));
        state.apply_action(&CompositorAction::ApplySurgicalRule(
            SurgicalWindowRule::for_window(WindowId::new("com.mitchellh.ghostty")?)
                .with_border_color(HexColor::new("#ff3333")?)
                .with_opacity(0.95)
                .with_floating_centered(FeatureToggle::Enabled),
        ));

        let rendered = render_niri_kdl(&state);
        assert!(rendered.contains("layout \"es\""));
        assert!(rendered.contains("accel-profile \"adaptive\""));
        assert!(rendered.contains("gaps 8"));
        assert!(rendered.contains("width 3"));
        assert!(rendered.contains("geometry-corner-radius 16"));
        assert!(rendered.contains("active-color \"#34d399\""));
        assert!(rendered.contains("opacity 0.95"));
        assert!(rendered.contains("open-floating true"));
        assert!(rendered.contains("active-color \"#ff3333\""));
        Ok(())
    }
}
