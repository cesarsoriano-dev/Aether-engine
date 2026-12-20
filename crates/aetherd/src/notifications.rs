//! Bounded in-RAM desktop notification history (`MAX_NOTIFICATION_HISTORY = 30`).
//!
//! Captures incoming notifications both in `NotificationMode::Normal` and under
//! `NotificationMode::DoNotDisturb` without unbounded allocations or `bool` flags.

use std::collections::VecDeque;

use aether_protocol::{
    MAX_NOTIFICATION_HISTORY, NotificationDisposition, NotificationMode, NotificationUrgency,
    ReadStatus, StoredNotification,
};

const MAX_APP_NAME_CHARS: usize = 64;
const MAX_SUMMARY_CHARS: usize = 140;
const MAX_BODY_CHARS: usize = 512;

/// Outcome of a notification history mutation without primitive `bool` flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryMutation {
    Changed,
    Unchanged,
}

/// Bounded circular RAM buffer holding up to `MAX_NOTIFICATION_HISTORY` recent notifications.
#[derive(Debug, Clone)]
pub struct NotificationHistory {
    entries: VecDeque<StoredNotification>,
    next_id: u64,
}

impl Default for NotificationHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl NotificationHistory {
    /// Creates an empty notification history buffer.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(MAX_NOTIFICATION_HISTORY),
            next_id: 1,
        }
    }

    /// Hydrates a bounded history buffer from existing entries (clamping to `MAX_NOTIFICATION_HISTORY`).
    #[must_use]
    pub fn from_stored(items: Vec<StoredNotification>) -> Self {
        let mut entries = VecDeque::with_capacity(MAX_NOTIFICATION_HISTORY);
        let mut max_id = 0u64;
        for item in items.into_iter().take(MAX_NOTIFICATION_HISTORY) {
            max_id = max_id.max(item.id);
            entries.push_back(item);
        }
        Self {
            entries,
            next_id: max_id.saturating_add(1),
        }
    }

    /// Records a notification (always stored in both `Normal` and `DoNotDisturb` modes),
    /// evicting the oldest entry if the buffer exceeds `MAX_NOTIFICATION_HISTORY`.
    pub fn record(
        &mut self,
        app_name: &str,
        summary: &str,
        body: &str,
        urgency: NotificationUrgency,
        timestamp_unix: u64,
        mode: NotificationMode,
    ) -> (StoredNotification, NotificationDisposition) {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);

        let clean_app = sanitize_bounded_text(app_name, MAX_APP_NAME_CHARS);
        let entry = StoredNotification {
            id,
            app_name: if clean_app.is_empty() {
                "System".to_owned()
            } else {
                clean_app
            },
            summary: sanitize_bounded_text(summary, MAX_SUMMARY_CHARS),
            body: sanitize_bounded_text(body, MAX_BODY_CHARS),
            urgency,
            timestamp_unix,
            read: ReadStatus::Unread,
        };

        self.entries.push_front(entry.clone());
        while self.entries.len() > MAX_NOTIFICATION_HISTORY {
            self.entries.pop_back();
        }

        let disposition = match mode {
            NotificationMode::Normal => NotificationDisposition::DisplayAndStore,
            NotificationMode::DoNotDisturb => NotificationDisposition::StoreSilently,
        };
        (entry, disposition)
    }

    /// Removes a single notification by `id`.
    pub fn dismiss(&mut self, id: u64) -> HistoryMutation {
        let before = self.entries.len();
        self.entries.retain(|item| item.id != id);
        if self.entries.len() == before {
            HistoryMutation::Unchanged
        } else {
            HistoryMutation::Changed
        }
    }

    /// Clears all stored notifications from the history buffer.
    pub fn clear(&mut self) -> HistoryMutation {
        if self.entries.is_empty() {
            return HistoryMutation::Unchanged;
        }
        self.entries.clear();
        HistoryMutation::Changed
    }

    /// Marks every stored notification as `ReadStatus::Read`.
    pub fn mark_all_read(&mut self) -> HistoryMutation {
        let mut changed = false;
        for item in &mut self.entries {
            if item.read == ReadStatus::Unread {
                item.read = ReadStatus::Read;
                changed = true;
            }
        }
        if changed {
            HistoryMutation::Changed
        } else {
            HistoryMutation::Unchanged
        }
    }

    /// Returns a newest-first snapshot vector suitable for IPC serialization.
    #[must_use]
    pub fn items(&self) -> Vec<StoredNotification> {
        self.entries.iter().cloned().collect()
    }

    /// Counts unread notifications currently stored in history.
    #[must_use]
    pub fn unread_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|item| item.read == ReadStatus::Unread)
            .count()
    }

    /// Returns the number of stored notifications.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns true when the history buffer contains no notifications.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn sanitize_bounded_text(raw: &str, max_chars: usize) -> String {
    raw.trim()
        .chars()
        .filter(|ch| !ch.is_control() || *ch == ' ')
        .take(max_chars)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_history_caps_entries_at_thirty() {
        let mut history = NotificationHistory::new();
        for idx in 1..=45u64 {
            let _ = history.record(
                "App",
                &format!("Msg {idx}"),
                "Body",
                NotificationUrgency::Normal,
                1_700_000_000 + idx,
                NotificationMode::Normal,
            );
        }
        assert_eq!(history.len(), MAX_NOTIFICATION_HISTORY);
    }

    #[test]
    fn notification_history_evicts_oldest_and_keeps_newest_first() {
        let mut history = NotificationHistory::new();
        for idx in 1..=35u64 {
            let _ = history.record(
                "App",
                &format!("Msg {idx}"),
                "Body",
                NotificationUrgency::Normal,
                idx,
                NotificationMode::Normal,
            );
        }
        assert_eq!(
            history.items().first().map(|item| item.summary.as_str()),
            Some("Msg 35")
        );
    }

    #[test]
    fn notification_history_captures_silently_under_do_not_disturb() {
        let mut history = NotificationHistory::new();
        let (_entry, disposition) = history.record(
            "Chat",
            "Silent Ping",
            "Message body",
            NotificationUrgency::Normal,
            1_700_000_100,
            NotificationMode::DoNotDisturb,
        );
        assert_eq!(disposition, NotificationDisposition::StoreSilently);
    }

    #[test]
    fn notification_history_retains_dnd_notification_as_unread() {
        let mut history = NotificationHistory::new();
        let _ = history.record(
            "Chat",
            "Silent Ping",
            "Message body",
            NotificationUrgency::Normal,
            1_700_000_100,
            NotificationMode::DoNotDisturb,
        );
        assert_eq!(history.unread_count(), 1);
    }

    #[test]
    fn mark_all_read_resets_unread_count_to_zero() {
        let mut history = NotificationHistory::new();
        let _ = history.record(
            "Mail",
            "Hello",
            "World",
            NotificationUrgency::Low,
            10,
            NotificationMode::Normal,
        );
        let _ = history.mark_all_read();
        assert_eq!(history.unread_count(), 0);
    }

    #[test]
    fn clear_empties_notification_history() {
        let mut history = NotificationHistory::new();
        let _ = history.record(
            "Mail",
            "Hello",
            "World",
            NotificationUrgency::Critical,
            10,
            NotificationMode::Normal,
        );
        let _ = history.clear();
        assert!(history.is_empty());
    }

    #[test]
    fn dismiss_removes_matching_notification_by_id() {
        let mut history = NotificationHistory::new();
        let (first, _) = history.record(
            "Mail",
            "One",
            "Body",
            NotificationUrgency::Normal,
            1,
            NotificationMode::Normal,
        );
        let _ = history.record(
            "Mail",
            "Two",
            "Body",
            NotificationUrgency::Normal,
            2,
            NotificationMode::Normal,
        );
        let _ = history.dismiss(first.id);
        assert_eq!(history.len(), 1);
    }
}
