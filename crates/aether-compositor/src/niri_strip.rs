use std::collections::BTreeMap;

use aether_protocol::{NiriColumnSummary, NiriStripState, NiriWorkspacePill};
use serde_json::Value;

#[derive(Debug, Clone, Default)]
pub struct NiriStripReducer {
    workspaces: Vec<RawNiriWorkspace>,
    windows: Vec<RawNiriWindow>,
    overview_open: bool,
}

#[derive(Debug, Clone)]
struct RawNiriWorkspace {
    id: u64,
    idx: u32,
    name: Option<String>,
    is_active: bool,
    is_focused: bool,
}

#[derive(Debug, Clone)]
struct RawNiriWindow {
    id: u64,
    workspace_id: Option<u64>,
    app_id: Option<String>,
    is_focused: bool,
    is_floating: bool,
    column_index: Option<u32>,
    tile_width: f32,
}

impl NiriStripReducer {
    #[must_use]
    pub fn from_snapshots(workspaces_json: &str, windows_json: &str, overview_open: bool) -> Self {
        let mut reducer = Self {
            workspaces: parse_workspaces_json(workspaces_json),
            windows: parse_windows_json(windows_json),
            overview_open,
        };
        reducer.workspaces.sort_by_key(|ws| (ws.idx, ws.id));
        reducer
    }

    pub fn apply_event_json_line(&mut self, line: &str) -> bool {
        let trimmed = line.trim();
        let Ok(parsed) = serde_json::from_str::<Value>(trimmed) else {
            return false;
        };
        if let Some(ev) = parsed.get("OverviewOpenedOrClosed")
            && let Some(is_open) = ev.get("is_open").and_then(Value::as_bool)
        {
            self.overview_open = is_open;
            return true;
        }
        if let Some(ev) = parsed.get("WorkspacesChanged")
            && let Some(arr) = ev.get("workspaces").and_then(Value::as_array)
        {
            self.workspaces = parse_workspaces_array(arr);
            self.workspaces.sort_by_key(|ws| (ws.idx, ws.id));
            return true;
        }
        if let Some(ev) = parsed.get("WindowsChanged")
            && let Some(arr) = ev.get("windows").and_then(Value::as_array)
        {
            self.windows = parse_windows_array(arr);
            return true;
        }
        if let Some(ev) = parsed.get("WindowOpenedOrChanged")
            && let Some(win_val) = ev.get("window")
            && let Some(win) = parse_single_window(win_val)
        {
            self.upsert_window(win);
            return true;
        }
        if let Some(ev) = parsed.get("WindowClosed")
            && let Some(id) = ev.get("id").and_then(Value::as_u64)
        {
            self.windows.retain(|w| w.id != id);
            return true;
        }
        if let Some(ev) = parsed.get("WindowFocusChanged") {
            let target_id = ev.get("id").and_then(Value::as_u64);
            for win in &mut self.windows {
                win.is_focused = target_id == Some(win.id);
            }
            return true;
        }
        if let Some(ev) = parsed.get("WorkspaceActivated")
            && let Some(id) = ev.get("id").and_then(Value::as_u64)
        {
            let focused = ev.get("focused").and_then(Value::as_bool).unwrap_or(true);
            for ws in &mut self.workspaces {
                if ws.id == id {
                    ws.is_active = true;
                    ws.is_focused = focused;
                } else if focused {
                    ws.is_focused = false;
                }
            }
            return true;
        }
        false
    }

    #[must_use]
    pub fn reduce_strip_state(&self) -> NiriStripState {
        let active_ws_id = self
            .workspaces
            .iter()
            .find(|ws| ws.is_focused)
            .or_else(|| self.workspaces.iter().find(|ws| ws.is_active))
            .map(|ws| ws.id);

        let mut col_counts_by_ws: BTreeMap<u64, BTreeMap<u32, ()>> = BTreeMap::new();
        for win in &self.windows {
            if !win.is_floating
                && let (Some(ws_id), Some(col)) = (win.workspace_id, win.column_index)
            {
                col_counts_by_ws.entry(ws_id).or_default().insert(col, ());
            }
        }

        let workspaces: Vec<NiriWorkspacePill> = self
            .workspaces
            .iter()
            .map(|ws| {
                let cols = col_counts_by_ws
                    .get(&ws.id)
                    .and_then(|map| u16::try_from(map.len()).ok())
                    .unwrap_or(0);
                NiriWorkspacePill {
                    id: ws.id,
                    idx: ws.idx,
                    name: ws.name.clone(),
                    is_active: ws.is_active,
                    is_focused: ws.is_focused,
                    column_count: cols,
                }
            })
            .collect();

        let (active_columns, focused_column_index, floating_window_count) =
            build_active_columns(&self.windows, active_ws_id);

        NiriStripState {
            workspaces,
            active_columns,
            focused_column_index,
            floating_window_count,
            overview_open: self.overview_open,
        }
    }

    fn upsert_window(&mut self, incoming: RawNiriWindow) {
        if incoming.is_focused {
            for win in &mut self.windows {
                win.is_focused = false;
            }
        }
        if let Some(slot) = self.windows.iter_mut().find(|w| w.id == incoming.id) {
            *slot = incoming;
        } else {
            self.windows.push(incoming);
        }
    }
}

#[must_use]
pub fn parse_niri_strip_state(
    workspaces_json: &str,
    windows_json: &str,
    overview_open: bool,
) -> NiriStripState {
    NiriStripReducer::from_snapshots(workspaces_json, windows_json, overview_open)
        .reduce_strip_state()
}

fn build_active_columns(
    windows: &[RawNiriWindow],
    active_ws_id: Option<u64>,
) -> (Vec<NiriColumnSummary>, Option<u32>, u16) {
    let mut floating_count: u16 = 0;
    let mut columns: BTreeMap<u32, ColumnAccum> = BTreeMap::new();
    let mut total_width: f32 = 0.0;

    for win in windows {
        if active_ws_id.is_some() && win.workspace_id != active_ws_id {
            continue;
        }
        if win.is_floating {
            floating_count = floating_count.saturating_add(1);
            continue;
        }
        let col_idx = win.column_index.unwrap_or(1);
        let entry = columns.entry(col_idx).or_default();
        entry.window_count = entry.window_count.saturating_add(1);
        if win.is_focused {
            entry.is_focused = true;
            entry.active_app_id.clone_from(&win.app_id);
        } else if entry.active_app_id.is_none() {
            entry.active_app_id.clone_from(&win.app_id);
        }
        if win.tile_width > entry.max_width {
            entry.max_width = win.tile_width;
        }
    }

    for acc in columns.values() {
        if acc.max_width.is_finite() && acc.max_width > 0.0 {
            total_width += acc.max_width;
        }
    }

    let mut focused_col = None;
    let active_columns: Vec<NiriColumnSummary> = columns
        .into_iter()
        .map(|(column_index, acc)| {
            if acc.is_focused {
                focused_col = Some(column_index);
            }
            let width_proportion = if total_width > 0.0 && acc.max_width.is_finite() {
                (acc.max_width / total_width).clamp(0.0, 1.0)
            } else {
                0.0
            };
            NiriColumnSummary {
                column_index,
                window_count: acc.window_count,
                is_focused: acc.is_focused,
                is_tabbed: acc.window_count > 1,
                is_floating: false,
                active_app_id: acc.active_app_id,
                width_proportion,
            }
        })
        .collect();

    (active_columns, focused_col, floating_count)
}

#[derive(Default)]
struct ColumnAccum {
    window_count: u16,
    is_focused: bool,
    active_app_id: Option<String>,
    max_width: f32,
}

fn parse_workspaces_json(raw: &str) -> Vec<RawNiriWorkspace> {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let arr = val
        .as_array()
        .or_else(|| val.get("Workspaces").and_then(Value::as_array));
    arr.map(|items| parse_workspaces_array(items))
        .unwrap_or_default()
}

fn parse_workspaces_array(items: &[Value]) -> Vec<RawNiriWorkspace> {
    items
        .iter()
        .filter_map(|item| {
            let id = item.get("id").and_then(Value::as_u64)?;
            let idx = item
                .get("idx")
                .and_then(Value::as_u64)
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(1);
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned);
            Some(RawNiriWorkspace {
                id,
                idx,
                name,
                is_active: item
                    .get("is_active")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                is_focused: item
                    .get("is_focused")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            })
        })
        .collect()
}

fn parse_windows_json(raw: &str) -> Vec<RawNiriWindow> {
    let Ok(val) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let arr = val
        .as_array()
        .or_else(|| val.get("Windows").and_then(Value::as_array));
    arr.map(|items| parse_windows_array(items))
        .unwrap_or_default()
}

fn parse_windows_array(items: &[Value]) -> Vec<RawNiriWindow> {
    items.iter().filter_map(parse_single_window).collect()
}

fn parse_single_window(item: &Value) -> Option<RawNiriWindow> {
    let id = item.get("id").and_then(Value::as_u64)?;
    let workspace_id = item.get("workspace_id").and_then(Value::as_u64);
    let app_id = item
        .get("app_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let is_focused = item
        .get("is_focused")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let is_floating = item
        .get("is_floating")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let layout = item.get("layout");
    let column_index = layout
        .and_then(|l| l.get("pos_in_scrolling_layout"))
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());
    let tile_width = extract_tile_width(layout);
    Some(RawNiriWindow {
        id,
        workspace_id,
        app_id,
        is_focused,
        is_floating,
        column_index,
        tile_width,
    })
}

fn extract_tile_width(layout: Option<&Value>) -> f32 {
    let Some(layout_val) = layout else {
        return 0.0;
    };
    let raw = layout_val
        .get("tile_size")
        .or_else(|| layout_val.get("window_size"))
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(Value::as_f64)
        .unwrap_or(0.0);
    if !raw.is_finite() || raw <= 0.0 {
        return 0.0;
    }
    let clamped = raw.clamp(0.0, 100_000.0);
    let narrowed = format!("{clamped:.2}").parse::<f32>().unwrap_or(0.0);
    if narrowed.is_finite() { narrowed } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_WORKSPACES: &str = r#"[
        {"id": 10, "idx": 1, "name": "code", "is_active": true, "is_focused": true},
        {"id": 20, "idx": 2, "name": null, "is_active": false, "is_focused": false}
    ]"#;

    #[test]
    fn groups_multi_column_tiled_windows_and_computes_proportions() {
        let windows = r#"[
            {"id": 1, "workspace_id": 10, "app_id": "kitty", "is_focused": false, "is_floating": false, "layout": {"pos_in_scrolling_layout": [1, 1], "tile_size": [640.0, 1080.0]}},
            {"id": 2, "workspace_id": 10, "app_id": "firefox", "is_focused": true, "is_floating": false, "layout": {"pos_in_scrolling_layout": [2, 1], "tile_size": [1280.0, 1080.0]}},
            {"id": 3, "workspace_id": 20, "app_id": "slack", "is_focused": false, "is_floating": false, "layout": {"pos_in_scrolling_layout": [1, 1], "tile_size": [960.0, 1080.0]}}
        ]"#;
        let state = parse_niri_strip_state(SAMPLE_WORKSPACES, windows, false);
        assert_eq!(state.workspaces.len(), 2);
        assert_eq!(state.workspaces[0].column_count, 2);
        assert_eq!(state.workspaces[1].column_count, 1);
        assert_eq!(state.active_columns.len(), 2);
        assert_eq!(state.focused_column_index, Some(2));
        assert_eq!(
            state.active_columns[0].active_app_id.as_deref(),
            Some("kitty")
        );
        assert_eq!(
            state.active_columns[1].active_app_id.as_deref(),
            Some("firefox")
        );
        assert!(
            state.active_columns[1].width_proportion > state.active_columns[0].width_proportion
        );
    }

    #[test]
    fn detects_stacked_tabbed_columns_when_multiple_tiles_share_column() {
        let windows = r#"[
            {"id": 1, "workspace_id": 10, "app_id": "kitty", "is_focused": false, "is_floating": false, "layout": {"pos_in_scrolling_layout": [1, 1], "tile_size": [960.0, 540.0]}},
            {"id": 2, "workspace_id": 10, "app_id": "code", "is_focused": true, "is_floating": false, "layout": {"pos_in_scrolling_layout": [1, 2], "tile_size": [960.0, 540.0]}}
        ]"#;
        let state = parse_niri_strip_state(SAMPLE_WORKSPACES, windows, false);
        assert_eq!(state.active_columns.len(), 1);
        assert_eq!(state.active_columns[0].window_count, 2);
        assert!(state.active_columns[0].is_tabbed);
        assert!(state.active_columns[0].is_focused);
        assert_eq!(
            state.active_columns[0].active_app_id.as_deref(),
            Some("code")
        );
    }

    #[test]
    fn separates_floating_windows_from_tiled_column_strip() {
        let windows = r#"[
            {"id": 1, "workspace_id": 10, "app_id": "kitty", "is_focused": true, "is_floating": false, "layout": {"pos_in_scrolling_layout": [1, 1], "tile_size": [960.0, 1080.0]}},
            {"id": 2, "workspace_id": 10, "app_id": "pavucontrol", "is_focused": false, "is_floating": true, "layout": {"window_size": [500, 400]}},
            {"id": 3, "workspace_id": 10, "app_id": "calculator", "is_focused": false, "is_floating": true, "layout": {"window_size": [300, 400]}}
        ]"#;
        let state = parse_niri_strip_state(SAMPLE_WORKSPACES, windows, false);
        assert_eq!(state.active_columns.len(), 1);
        assert_eq!(state.floating_window_count, 2);
        assert!(!state.active_columns[0].is_floating);
    }

    #[test]
    fn applies_overview_and_window_stream_events_deterministically() {
        let mut reducer = NiriStripReducer::from_snapshots(SAMPLE_WORKSPACES, "[]", false);
        assert!(reducer.apply_event_json_line(r#"{"OverviewOpenedOrClosed":{"is_open":true}}"#));
        assert!(reducer.reduce_strip_state().overview_open);
        assert!(reducer.apply_event_json_line(
            r#"{"WindowOpenedOrChanged":{"window":{"id":5,"workspace_id":10,"app_id":"kitty","is_focused":true,"is_floating":false,"layout":{"pos_in_scrolling_layout":[1,1],"tile_size":[800.0,900.0]}}}}"#
        ));
        assert_eq!(reducer.reduce_strip_state().active_columns.len(), 1);
        assert!(reducer.apply_event_json_line(
            r#"{"WindowOpenedOrChanged":{"window":{"id":6,"workspace_id":20,"app_id":"nautilus","is_focused":true,"is_floating":false,"layout":{"pos_in_scrolling_layout":[1,1],"tile_size":[800.0,900.0]}}}}"#
        ));
        assert!(
            reducer.apply_event_json_line(r#"{"WorkspaceActivated":{"id":20,"focused":true}}"#)
        );
        assert!(reducer.apply_event_json_line(r#"{"WindowFocusChanged":{"id":6}}"#));
        let activated = reducer.reduce_strip_state();
        assert_eq!(activated.focused_column_index, Some(1));
        assert_eq!(
            activated.active_columns[0].active_app_id.as_deref(),
            Some("nautilus")
        );
        assert!(reducer.apply_event_json_line(r#"{"WindowClosed":{"id":6}}"#));
        assert!(reducer.reduce_strip_state().active_columns.is_empty());
        assert!(reducer.apply_event_json_line(r#"{"OverviewOpenedOrClosed":{"is_open":false}}"#));
        assert!(!reducer.reduce_strip_state().overview_open);
    }

    #[test]
    fn handles_malformed_and_empty_payloads_safely() {
        let empty = parse_niri_strip_state("", "", false);
        assert!(empty.workspaces.is_empty());
        assert!(empty.active_columns.is_empty());
        assert_eq!(empty.focused_column_index, None);
        assert_eq!(empty.floating_window_count, 0);

        let mut reducer = NiriStripReducer::from_snapshots("{bad", "not-json", false);
        assert!(!reducer.apply_event_json_line("{broken"));
        assert!(!reducer.apply_event_json_line(""));
        assert!(reducer.reduce_strip_state().active_columns.is_empty());
    }
}
