use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

pub const DEMO_MIN_INTERVAL_MS: u64 = 250;
pub const DEMO_MAX_INTERVAL_MS: u64 = 30_000;
pub const DEMO_DEFAULT_INTERVAL_MS: u64 = 2_500;
pub const DEMO_MIN_STEPS: usize = 1;
pub const DEMO_MAX_STEPS: usize = 20;
pub const DEMO_DEFAULT_STEPS: usize = 4;
pub const DEMO_MAX_JSON_BYTES: usize = 56 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemoPlanRequest {
    pub available_themes: Vec<String>,
    pub requested_themes: Vec<String>,
    pub initial_theme: String,
    pub initial_streamer_mode: bool,
    pub max_steps: usize,
    pub interval_ms: u64,
    pub include_overlay_preview: bool,
    pub safe_streamer_mode: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DemoAction {
    EnableStreamerMode,
    ApplyTheme { theme_id: String },
    ToggleOverlay { overlay: String },
    Wait { duration_ms: u64 },
    RestoreTheme { theme_id: String },
    RestoreStreamerMode { active: bool },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemoStep {
    pub index: usize,
    pub action: DemoAction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemoRestorePlan {
    pub restore_theme: String,
    pub restore_streamer_mode: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DemoPlan {
    pub ok: bool,
    pub code: String,
    pub clamped_interval_ms: u64,
    pub clamped_count: usize,
    pub selected_themes: Vec<String>,
    pub skipped_unknown_themes: Vec<String>,
    pub safe_streamer_mode: bool,
    pub initial_theme: String,
    pub initial_streamer_mode: bool,
    pub steps: Vec<DemoStep>,
    pub restore: DemoRestorePlan,
}

#[must_use]
pub fn parse_theme_list_arg(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

fn dedup_preserve_order(items: &[String]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for item in items {
        let trimmed = item.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_owned()) {
            out.push(trimmed.to_owned());
        }
    }
    out
}

fn select_demo_themes(
    available: &[String],
    requested: &[String],
    initial_theme: &str,
    max_steps: usize,
) -> (Vec<String>, Vec<String>) {
    let avail_dedup = dedup_preserve_order(available);
    let avail_set: BTreeSet<&str> = avail_dedup.iter().map(String::as_str).collect();
    if !requested.is_empty() {
        let mut selected = Vec::new();
        let mut skipped = Vec::new();
        for item in dedup_preserve_order(requested) {
            if avail_set.contains(item.as_str()) {
                if selected.len() < max_steps {
                    selected.push(item);
                }
            } else {
                skipped.push(item);
            }
        }
        return (selected, skipped);
    }
    let mut ordered = Vec::with_capacity(avail_dedup.len());
    for theme in &avail_dedup {
        if theme != initial_theme {
            ordered.push(theme.clone());
        }
    }
    for theme in &avail_dedup {
        if theme == initial_theme {
            ordered.push(theme.clone());
        }
    }
    ordered.truncate(max_steps);
    (ordered, Vec::new())
}

#[must_use]
pub fn build_demo_plan(req: &DemoPlanRequest) -> DemoPlan {
    let clamped_interval_ms = req
        .interval_ms
        .clamp(DEMO_MIN_INTERVAL_MS, DEMO_MAX_INTERVAL_MS);
    let clamped_count = req.max_steps.clamp(DEMO_MIN_STEPS, DEMO_MAX_STEPS);
    let initial_theme = req.initial_theme.trim().to_owned();
    let (selected_themes, skipped_unknown_themes) = select_demo_themes(
        &req.available_themes,
        &req.requested_themes,
        &initial_theme,
        clamped_count,
    );
    let should_toggle_streamer = req.safe_streamer_mode && !req.initial_streamer_mode;
    let restore = DemoRestorePlan {
        restore_theme: initial_theme.clone(),
        restore_streamer_mode: if should_toggle_streamer {
            Some(false)
        } else {
            None
        },
    };
    if selected_themes.is_empty() {
        return DemoPlan {
            ok: false,
            code: "no_valid_themes".to_owned(),
            clamped_interval_ms,
            clamped_count,
            selected_themes,
            skipped_unknown_themes,
            safe_streamer_mode: req.safe_streamer_mode,
            initial_theme,
            initial_streamer_mode: req.initial_streamer_mode,
            steps: Vec::new(),
            restore,
        };
    }

    let mut actions = Vec::new();
    if should_toggle_streamer {
        actions.push(DemoAction::EnableStreamerMode);
    }
    for theme_id in &selected_themes {
        actions.push(DemoAction::ApplyTheme {
            theme_id: theme_id.clone(),
        });
        actions.push(DemoAction::Wait {
            duration_ms: clamped_interval_ms,
        });
        if req.include_overlay_preview {
            actions.push(DemoAction::ToggleOverlay {
                overlay: "palette".to_owned(),
            });
            actions.push(DemoAction::Wait {
                duration_ms: (clamped_interval_ms / 2).max(DEMO_MIN_INTERVAL_MS),
            });
            actions.push(DemoAction::ToggleOverlay {
                overlay: "palette".to_owned(),
            });
        }
    }
    if !initial_theme.is_empty() {
        actions.push(DemoAction::RestoreTheme {
            theme_id: initial_theme.clone(),
        });
    }
    if let Some(active) = restore.restore_streamer_mode {
        actions.push(DemoAction::RestoreStreamerMode { active });
    }

    let steps = actions
        .into_iter()
        .enumerate()
        .map(|(index, action)| DemoStep { index, action })
        .collect();

    DemoPlan {
        ok: true,
        code: "ready".to_owned(),
        clamped_interval_ms,
        clamped_count,
        selected_themes,
        skipped_unknown_themes,
        safe_streamer_mode: req.safe_streamer_mode,
        initial_theme,
        initial_streamer_mode: req.initial_streamer_mode,
        steps,
        restore,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_available() -> Vec<String> {
        vec![
            "pixel-lofi".to_owned(),
            "bauhaus-swiss".to_owned(),
            "glacial".to_owned(),
            "synthwave-84".to_owned(),
        ]
    }

    #[test]
    fn clamps_interval_and_count_and_deduplicates_unknown_themes() {
        let plan = build_demo_plan(&DemoPlanRequest {
            available_themes: sample_available(),
            requested_themes: parse_theme_list_arg(
                "glacial, unknown-one, glacial, bauhaus-swiss, synthwave-84",
            ),
            initial_theme: "pixel-lofi".to_owned(),
            initial_streamer_mode: false,
            max_steps: 2,
            interval_ms: 10,
            include_overlay_preview: false,
            safe_streamer_mode: false,
        });
        assert!(plan.ok);
        assert_eq!(plan.clamped_interval_ms, DEMO_MIN_INTERVAL_MS);
        assert_eq!(plan.clamped_count, 2);
        assert_eq!(plan.selected_themes, vec!["glacial", "bauhaus-swiss"]);
        assert_eq!(plan.skipped_unknown_themes, vec!["unknown-one"]);
        assert_eq!(plan.restore.restore_theme, "pixel-lofi");
        assert_eq!(plan.restore.restore_streamer_mode, None);
        assert!(matches!(
            plan.steps.last().map(|s| &s.action),
            Some(DemoAction::RestoreTheme { theme_id }) if theme_id == "pixel-lofi"
        ));
    }

    #[test]
    fn preserves_preexisting_streamer_mode_during_safe_demo() {
        let plan = build_demo_plan(&DemoPlanRequest {
            available_themes: sample_available(),
            requested_themes: Vec::new(),
            initial_theme: "pixel-lofi".to_owned(),
            initial_streamer_mode: true,
            max_steps: 2,
            interval_ms: 1000,
            include_overlay_preview: false,
            safe_streamer_mode: true,
        });
        assert!(plan.ok);
        assert_eq!(plan.restore.restore_streamer_mode, None);
        assert!(
            !plan
                .steps
                .iter()
                .any(|s| matches!(s.action, DemoAction::EnableStreamerMode))
        );
        assert!(
            !plan
                .steps
                .iter()
                .any(|s| matches!(s.action, DemoAction::RestoreStreamerMode { .. }))
        );
    }

    #[test]
    fn enables_and_restores_streamer_mode_when_initially_off() {
        let plan = build_demo_plan(&DemoPlanRequest {
            available_themes: sample_available(),
            requested_themes: Vec::new(),
            initial_theme: "pixel-lofi".to_owned(),
            initial_streamer_mode: false,
            max_steps: 2,
            interval_ms: 60_000,
            include_overlay_preview: true,
            safe_streamer_mode: true,
        });
        assert!(plan.ok);
        assert_eq!(plan.clamped_interval_ms, DEMO_MAX_INTERVAL_MS);
        assert_eq!(plan.restore.restore_streamer_mode, Some(false));
        assert!(matches!(
            plan.steps.first().map(|s| &s.action),
            Some(DemoAction::EnableStreamerMode)
        ));
        assert!(matches!(
            plan.steps.last().map(|s| &s.action),
            Some(DemoAction::RestoreStreamerMode { active: false })
        ));
    }

    #[test]
    fn rejects_all_unknown_requested_themes() {
        let plan = build_demo_plan(&DemoPlanRequest {
            available_themes: sample_available(),
            requested_themes: vec!["nonexistent".to_owned()],
            initial_theme: "pixel-lofi".to_owned(),
            initial_streamer_mode: false,
            max_steps: 3,
            interval_ms: 1000,
            include_overlay_preview: false,
            safe_streamer_mode: false,
        });
        assert!(!plan.ok);
        assert_eq!(plan.code, "no_valid_themes");
        assert!(plan.steps.is_empty());
    }

    #[test]
    fn serializes_max_plan_under_ipc_budget() {
        let many: Vec<String> = (0..50).map(|i| format!("theme-{i:02}")).collect();
        let plan = build_demo_plan(&DemoPlanRequest {
            available_themes: many,
            requested_themes: Vec::new(),
            initial_theme: "theme-00".to_owned(),
            initial_streamer_mode: false,
            max_steps: 99,
            interval_ms: 1500,
            include_overlay_preview: true,
            safe_streamer_mode: true,
        });
        let encoded = serde_json::to_string(&plan).unwrap_or_default();
        assert!(!encoded.is_empty());
        assert!(encoded.len() < DEMO_MAX_JSON_BYTES);
    }
}
