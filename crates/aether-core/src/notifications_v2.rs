use std::collections::BTreeMap;

use aether_protocol::{
    IpcEvent, IpcEventPayload, MAX_IPC_FRAME_BYTES, MAX_NOTIFICATION_RULES,
    NotificationDisposition, NotificationMode, NotificationRule, NotificationRuleAction,
    StoredNotification, encode_ndjson,
};

pub const MAX_RULE_KEYWORD_CHARS: usize = 64;
pub const MAX_RULE_APP_CHARS: usize = 64;
pub const MAX_SNOOZE_MINUTES: u32 = 240;
pub const SAFE_NOTIFICATION_RULES_IPC_BYTES: usize = MAX_IPC_FRAME_BYTES - 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationGroup<'a> {
    pub app_name: String,
    pub latest_unix: u64,
    pub unread_count: usize,
    pub items: Vec<&'a StoredNotification>,
}

pub fn sanitize_rule_keyword(raw: &str) -> Result<String, String> {
    let cleaned: String = raw
        .trim()
        .chars()
        .filter(|ch| !ch.is_control())
        .take(MAX_RULE_KEYWORD_CHARS)
        .collect();
    if cleaned.is_empty() {
        return Err("rule keyword cannot be empty".to_owned());
    }
    Ok(cleaned)
}

#[must_use]
pub fn sanitize_rule_app_filter(raw: Option<&str>) -> Option<String> {
    let cleaned: String = raw?
        .trim()
        .chars()
        .filter(|ch| !ch.is_control())
        .take(MAX_RULE_APP_CHARS)
        .collect();
    (!cleaned.is_empty()).then_some(cleaned)
}

#[must_use]
pub fn clamp_snooze_minutes(minutes: u32) -> u32 {
    minutes.min(MAX_SNOOZE_MINUTES)
}

#[must_use]
pub fn rule_matches(rule: &NotificationRule, app_name: &str, summary: &str, body: &str) -> bool {
    if !rule.enabled {
        return false;
    }
    if let Some(app_filter) = rule.app_filter.as_deref()
        && !app_filter.is_empty()
        && !app_name
            .to_ascii_lowercase()
            .contains(&app_filter.to_ascii_lowercase())
    {
        return false;
    }
    let needle = rule.keyword.to_ascii_lowercase();
    if needle.is_empty() {
        return false;
    }
    app_name.to_ascii_lowercase().contains(&needle)
        || summary.to_ascii_lowercase().contains(&needle)
        || body.to_ascii_lowercase().contains(&needle)
}

#[must_use]
pub fn evaluate_notification_disposition(
    app_name: &str,
    summary: &str,
    body: &str,
    mode: NotificationMode,
    snooze_active: bool,
    rules: &[NotificationRule],
) -> NotificationDisposition {
    let mut mute_matched = false;
    for rule in rules {
        if rule_matches(rule, app_name, summary, body) {
            match rule.action {
                NotificationRuleAction::Drop => return NotificationDisposition::Drop,
                NotificationRuleAction::StoreSilently => mute_matched = true,
            }
        }
    }
    if mute_matched || snooze_active || mode == NotificationMode::DoNotDisturb {
        NotificationDisposition::StoreSilently
    } else {
        NotificationDisposition::DisplayAndStore
    }
}

#[must_use]
pub fn group_notifications_by_app(items: &[StoredNotification]) -> Vec<NotificationGroup<'_>> {
    let mut by_app: BTreeMap<String, NotificationGroup<'_>> = BTreeMap::new();
    for item in items {
        let key = item.app_name.to_ascii_lowercase();
        let entry = by_app.entry(key).or_insert_with(|| NotificationGroup {
            app_name: item.app_name.clone(),
            latest_unix: item.timestamp_unix,
            unread_count: 0,
            items: Vec::new(),
        });
        entry.latest_unix = entry.latest_unix.max(item.timestamp_unix);
        if item.read == aether_protocol::ReadStatus::Unread {
            entry.unread_count += 1;
        }
        entry.items.push(item);
    }
    let mut groups: Vec<NotificationGroup<'_>> = by_app.into_values().collect();
    groups.sort_by(|a, b| {
        b.latest_unix.cmp(&a.latest_unix).then_with(|| {
            a.app_name
                .to_ascii_lowercase()
                .cmp(&b.app_name.to_ascii_lowercase())
        })
    });
    groups
}

#[must_use]
pub fn truncate_notification_rules_for_ipc(
    mut rules: Vec<NotificationRule>,
) -> Vec<NotificationRule> {
    rules.truncate(MAX_NOTIFICATION_RULES);
    while !rules.is_empty() {
        let probe = IpcEvent::new(
            0,
            IpcEventPayload::NotificationRulesUpdated {
                rules: rules.clone(),
            },
        );
        if encode_ndjson(&probe).is_ok_and(|f| f.len() <= SAFE_NOTIFICATION_RULES_IPC_BYTES) {
            break;
        }
        let _ = rules.pop();
    }
    rules
}

#[cfg(test)]
mod tests {
    use aether_protocol::{NotificationUrgency, ReadStatus};

    use super::*;

    #[test]
    fn evaluates_drop_mute_snooze_and_normal_precedence() {
        let rules = vec![
            NotificationRule {
                id: 1,
                app_filter: None,
                keyword: "promo".to_owned(),
                action: NotificationRuleAction::StoreSilently,
                enabled: true,
            },
            NotificationRule {
                id: 2,
                app_filter: Some("spam".to_owned()),
                keyword: "sale".to_owned(),
                action: NotificationRuleAction::Drop,
                enabled: true,
            },
        ];
        assert_eq!(
            evaluate_notification_disposition(
                "SpamApp",
                "Big SALE today",
                "",
                NotificationMode::Normal,
                false,
                &rules
            ),
            NotificationDisposition::Drop
        );
        assert_eq!(
            evaluate_notification_disposition(
                "Mail",
                "Weekly promo",
                "",
                NotificationMode::Normal,
                false,
                &rules
            ),
            NotificationDisposition::StoreSilently
        );
        assert_eq!(
            evaluate_notification_disposition(
                "Mail",
                "Hello",
                "Body",
                NotificationMode::Normal,
                true,
                &rules
            ),
            NotificationDisposition::StoreSilently
        );
        assert_eq!(
            evaluate_notification_disposition(
                "Mail",
                "Hello",
                "Body",
                NotificationMode::Normal,
                false,
                &rules
            ),
            NotificationDisposition::DisplayAndStore
        );
    }

    #[test]
    fn groups_notifications_by_app_newest_first() {
        let items = vec![
            StoredNotification {
                id: 1,
                app_name: "Firefox".to_owned(),
                summary: "A".to_owned(),
                body: String::new(),
                urgency: NotificationUrgency::Normal,
                timestamp_unix: 100,
                read: ReadStatus::Unread,
            },
            StoredNotification {
                id: 2,
                app_name: "Discord".to_owned(),
                summary: "B".to_owned(),
                body: String::new(),
                urgency: NotificationUrgency::Normal,
                timestamp_unix: 250,
                read: ReadStatus::Unread,
            },
            StoredNotification {
                id: 3,
                app_name: "firefox".to_owned(),
                summary: "C".to_owned(),
                body: String::new(),
                urgency: NotificationUrgency::Normal,
                timestamp_unix: 300,
                read: ReadStatus::Read,
            },
        ];
        let groups = group_notifications_by_app(&items);
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].app_name.to_ascii_lowercase(), "firefox");
        assert_eq!(groups[0].items.len(), 2);
        assert_eq!(groups[0].unread_count, 1);
        assert_eq!(groups[1].app_name, "Discord");
    }

    #[test]
    fn sanitizes_keywords_and_clamps_snooze() {
        assert_eq!(sanitize_rule_keyword("  hola\n ").as_deref(), Ok("hola"));
        assert!(sanitize_rule_keyword("   ").is_err());
        assert_eq!(sanitize_rule_app_filter(Some("  ")), None);
        assert_eq!(clamp_snooze_minutes(999), MAX_SNOOZE_MINUTES);
    }
}
