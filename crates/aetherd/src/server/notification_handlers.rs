use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aether_core::{
    clamp_snooze_minutes, sanitize_rule_app_filter, sanitize_rule_keyword,
    truncate_notification_rules_for_ipc, write_atomic,
};
use aether_protocol::{MAX_NOTIFICATION_RULES, NotificationRule, NotificationRuleAction};
use serde_json::{Value, json};
use tokio::sync::watch;

use super::ServerContext;
use aether_protocol::{IpcEvent, IpcEventPayload};

const RULES_FILE_MODE: u32 = 0o600;

#[derive(Debug, Clone)]
struct RulesStore {
    schema_version: u32,
    next_id: u64,
    rules: Vec<NotificationRule>,
}

impl Default for RulesStore {
    fn default() -> Self {
        Self {
            schema_version: 1,
            next_id: 1,
            rules: Vec::new(),
        }
    }
}

#[must_use]
pub(super) fn resolve_rules_path(state_generated_dir: &Path) -> PathBuf {
    state_generated_dir
        .parent()
        .unwrap_or(state_generated_dir)
        .join("notification_rules.json")
}

fn load_rules_store(path: &Path) -> RulesStore {
    let Ok(raw) = fs::read_to_string(path) else {
        return RulesStore::default();
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return RulesStore::default();
    };
    let schema_version = val
        .get("schema_version")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .filter(|&v| v > 0)
        .unwrap_or(1);
    let mut next_id = val
        .get("next_id")
        .and_then(Value::as_u64)
        .filter(|&v| v > 0)
        .unwrap_or(1);
    let rules = val
        .get("rules")
        .cloned()
        .and_then(|v| serde_json::from_value::<Vec<NotificationRule>>(v).ok())
        .unwrap_or_default();
    let max_seen = rules.iter().map(|r| r.id).max().unwrap_or(0);
    if next_id <= max_seen {
        next_id = max_seen.saturating_add(1);
    }
    RulesStore {
        schema_version,
        next_id,
        rules,
    }
}

fn save_rules_store(path: &Path, store: &RulesStore) -> Result<(), String> {
    let payload = json!({
        "schema_version": store.schema_version,
        "next_id": store.next_id,
        "rules": store.rules,
    });
    let bytes = serde_json::to_vec_pretty(&payload)
        .map_err(|err| format!("failed to serialize notification rules: {err}"))?;
    write_atomic(path, &bytes)
        .map_err(|err| format!("failed to write notification rules: {err}"))?;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(RULES_FILE_MODE));
    Ok(())
}

#[must_use]
pub(super) fn load_rules(path: &Path) -> Vec<NotificationRule> {
    truncate_notification_rules_for_ipc(load_rules_store(path).rules)
}

pub(super) fn upsert_rule(
    path: &Path,
    app_filter: Option<&str>,
    keyword: &str,
    action: NotificationRuleAction,
) -> Result<Vec<NotificationRule>, String> {
    let clean_kw = sanitize_rule_keyword(keyword)?;
    let clean_app = sanitize_rule_app_filter(app_filter);
    let mut store = load_rules_store(path);
    if let Some(existing) = store.rules.iter_mut().find(|r| {
        r.keyword.eq_ignore_ascii_case(&clean_kw)
            && r.app_filter.as_deref().map(str::to_ascii_lowercase)
                == clean_app.as_deref().map(str::to_ascii_lowercase)
    }) {
        existing.action = action;
        existing.enabled = true;
    } else {
        if store.rules.len() >= MAX_NOTIFICATION_RULES {
            return Err("notification rules limit reached (32)".to_owned());
        }
        let id = store.next_id;
        store.next_id = store.next_id.saturating_add(1);
        store.rules.push(NotificationRule {
            id,
            app_filter: clean_app,
            keyword: clean_kw,
            action,
            enabled: true,
        });
    }
    save_rules_store(path, &store)?;
    Ok(truncate_notification_rules_for_ipc(store.rules))
}

pub(super) fn remove_rule(path: &Path, id: u64) -> Result<Vec<NotificationRule>, String> {
    let mut store = load_rules_store(path);
    store.rules.retain(|r| r.id != id);
    save_rules_store(path, &store)?;
    Ok(truncate_notification_rules_for_ipc(store.rules))
}

pub(super) fn set_rule_enabled(
    path: &Path,
    id: u64,
    enabled: bool,
) -> Result<Vec<NotificationRule>, String> {
    let mut store = load_rules_store(path);
    if let Some(rule) = store.rules.iter_mut().find(|r| r.id == id) {
        rule.enabled = enabled;
    }
    save_rules_store(path, &store)?;
    Ok(truncate_notification_rules_for_ipc(store.rules))
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

pub(super) fn is_snooze_active(ctx: &ServerContext) -> bool {
    let until = ctx
        .notification_snooze_until
        .load(std::sync::atomic::Ordering::SeqCst);
    until > 0 && now_unix_secs() < until
}

fn cancel_snooze_task(ctx: &ServerContext) {
    if let Some(tx) = ctx
        .notification_snooze_cancel
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
    {
        let _ = tx.send(true);
    }
}

pub(super) async fn handle_get_notification_rules(ctx: &ServerContext) -> Option<IpcEvent> {
    let rules = load_rules(&ctx.notification_rules_path);
    let until = ctx
        .notification_snooze_until
        .load(std::sync::atomic::Ordering::SeqCst);
    let active_until = (until > 0 && now_unix_secs() < until).then_some(until);
    let mut guard = ctx.state.lock().await;
    guard.broadcast_ephemeral(IpcEventPayload::NotificationRulesUpdated { rules });
    guard.broadcast_ephemeral(IpcEventPayload::NotificationSnoozeUpdated {
        until_unix: active_until,
    });
    None
}

pub(super) async fn handle_upsert_notification_rule(
    ctx: &ServerContext,
    app_filter: Option<String>,
    keyword: String,
    action: NotificationRuleAction,
) -> Option<IpcEvent> {
    match upsert_rule(
        &ctx.notification_rules_path,
        app_filter.as_deref(),
        &keyword,
        action,
    ) {
        Ok(rules) => {
            ctx.state
                .lock()
                .await
                .broadcast_ephemeral(IpcEventPayload::NotificationRulesUpdated { rules });
            None
        }
        Err(msg) => {
            let rev = ctx.state.lock().await.state_revision();
            Some(super::error_event(rev, "notification_rule_failed", msg))
        }
    }
}

pub(super) async fn handle_remove_notification_rule(
    ctx: &ServerContext,
    id: u64,
) -> Option<IpcEvent> {
    match remove_rule(&ctx.notification_rules_path, id) {
        Ok(rules) => {
            ctx.state
                .lock()
                .await
                .broadcast_ephemeral(IpcEventPayload::NotificationRulesUpdated { rules });
            None
        }
        Err(msg) => {
            let rev = ctx.state.lock().await.state_revision();
            Some(super::error_event(rev, "notification_rule_failed", msg))
        }
    }
}

pub(super) async fn handle_set_notification_rule_enabled(
    ctx: &ServerContext,
    id: u64,
    enabled: bool,
) -> Option<IpcEvent> {
    match set_rule_enabled(&ctx.notification_rules_path, id, enabled) {
        Ok(rules) => {
            ctx.state
                .lock()
                .await
                .broadcast_ephemeral(IpcEventPayload::NotificationRulesUpdated { rules });
            None
        }
        Err(msg) => {
            let rev = ctx.state.lock().await.state_revision();
            Some(super::error_event(rev, "notification_rule_failed", msg))
        }
    }
}

pub(super) async fn handle_set_notification_snooze(
    ctx: &ServerContext,
    minutes: u32,
) -> Option<IpcEvent> {
    cancel_snooze_task(ctx);
    let clamped = clamp_snooze_minutes(minutes);
    if clamped == 0 {
        ctx.notification_snooze_until
            .store(0, std::sync::atomic::Ordering::SeqCst);
        ctx.state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::NotificationSnoozeUpdated { until_unix: None });
        return None;
    }

    let secs = u64::from(clamped).saturating_mul(60);
    let until = now_unix_secs().saturating_add(secs);
    ctx.notification_snooze_until
        .store(until, std::sync::atomic::Ordering::SeqCst);
    let (tx, mut rx) = watch::channel(false);
    {
        let mut slot = ctx
            .notification_snooze_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some(tx);
    }
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::NotificationSnoozeUpdated {
            until_unix: Some(until),
        });

    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let timer = tokio::time::sleep(Duration::from_secs(secs));
        tokio::pin!(timer);
        let cancelled = tokio::select! {
            changed = rx.changed() => changed.is_err() || *rx.borrow(),
            () = &mut timer => false,
        };
        if cancelled {
            return;
        }
        if task_ctx
            .notification_snooze_until
            .load(std::sync::atomic::Ordering::SeqCst)
            == until
        {
            task_ctx
                .notification_snooze_until
                .store(0, std::sync::atomic::Ordering::SeqCst);
            task_ctx.state.lock().await.broadcast_ephemeral(
                IpcEventPayload::NotificationSnoozeUpdated { until_unix: None },
            );
        }
    });
    None
}

pub(super) fn shutdown_notification_snooze(ctx: &ServerContext) {
    cancel_snooze_task(ctx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn persists_rules_with_0600_mode_and_supports_toggle_and_remove()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let path = dir.path().join("notification_rules.json");
        let rules = upsert_rule(
            &path,
            Some("Discord"),
            "spoiler",
            NotificationRuleAction::StoreSilently,
        )?;
        assert_eq!(rules.len(), 1);
        let mode = fs::metadata(&path)?.permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let toggled = set_rule_enabled(&path, rules[0].id, false)?;
        assert!(!toggled[0].enabled);
        let after = remove_rule(&path, rules[0].id)?;
        assert!(after.is_empty());
        Ok(())
    }
}
