//! Mutual-exclusion shell overlays, screenshot session lifecycle, and notification history.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aether_protocol::{
    IpcEvent, IpcEventPayload, NotificationUrgency, OverlayVisibility, ScreenshotCaptureMode,
    ScreenshotSessionInfo, SettingsHubState, StoredNotification,
};

use crate::notifications::HistoryMutation;
use crate::screenshot_runtime::cleanup_temp_capture;

use super::DaemonState;
use super::theme_assets::refresh_theme_metadata;

impl DaemonState {
    /// Toggles `AetherSettingsHub.qml` visibility in-memory and enforces mutual exclusion
    /// against `AetherLauncher` and `AetherClipboardModal`.
    pub fn toggle_settings_hub(&mut self) -> IpcEvent {
        let next_state = self.active.settings_hub.toggled();
        self.active.settings_hub = next_state;
        if next_state == SettingsHubState::Visible {
            self.hide_launcher_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::SettingsHubToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    /// Toggles `AetherLauncher.qml` visibility in-memory and enforces mutual exclusion
    /// against `AetherSettingsHub` and `AetherClipboardModal`.
    pub fn toggle_launcher(&mut self) -> IpcEvent {
        let next_state = self.active.launcher.toggled();
        self.active.launcher = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::LauncherToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    /// Toggles `AetherClipboardModal.qml` visibility in-memory and enforces mutual exclusion
    /// against `AetherLauncher` and `AetherSettingsHub`.
    pub fn toggle_clipboard(&mut self) -> IpcEvent {
        let next_state = self.active.clipboard.toggled();
        self.active.clipboard = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::ClipboardToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    /// Returns the current visibility state of `AetherSettingsHub`.
    #[must_use]
    pub const fn settings_hub_state(&self) -> SettingsHubState {
        self.active.settings_hub
    }

    /// Returns the current visibility state of `AetherLauncher`.
    #[must_use]
    pub const fn launcher_state(&self) -> OverlayVisibility {
        self.active.launcher
    }

    /// Returns the current visibility state of `AetherClipboardModal`.
    #[must_use]
    pub const fn clipboard_state(&self) -> OverlayVisibility {
        self.active.clipboard
    }

    pub(super) fn hide_settings_hub_if_visible(&mut self) {
        if self.active.settings_hub == SettingsHubState::Visible {
            self.active.settings_hub = SettingsHubState::Hidden;
            let hide_hub = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::SettingsHubToggled {
                    state: SettingsHubState::Hidden,
                },
            );
            self.broadcast(&hide_hub);
        }
    }

    pub(super) fn hide_launcher_if_visible(&mut self) {
        if self.active.launcher == OverlayVisibility::Visible {
            self.active.launcher = OverlayVisibility::Hidden;
            let hide_launcher = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::LauncherToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&hide_launcher);
        }
    }

    pub(super) fn hide_clipboard_if_visible(&mut self) {
        if self.active.clipboard == OverlayVisibility::Visible {
            self.active.clipboard = OverlayVisibility::Hidden;
            let hide_clip = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::ClipboardToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&hide_clip);
        }
    }

    pub(super) fn hide_wallpaper_picker_if_visible(&mut self) {
        if self.active.wallpaper_picker == OverlayVisibility::Visible {
            self.active.wallpaper_picker = OverlayVisibility::Hidden;
            let event = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::WallpaperPickerToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&event);
        }
    }

    /// Toggles the cinematic full-screen Wallpaper & Theme Fast Picker (`Super + Shift + W`)
    /// with mutual exclusion across all other overlays.
    pub fn toggle_wallpaper_picker(&mut self) -> IpcEvent {
        let next_state = self.active.wallpaper_picker.toggled();
        self.active.wallpaper_picker = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
            refresh_theme_metadata(&self.themes_root, &self.xdg, &mut self.active);
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WallpaperPickerToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    /// Returns the current visibility state of `FastPicker.qml`.
    #[must_use]
    pub const fn wallpaper_picker_state(&self) -> OverlayVisibility {
        self.active.wallpaper_picker
    }

    pub(super) fn hide_widget_gallery_if_visible(&mut self) {
        if self.active.widget_gallery == OverlayVisibility::Visible {
            self.active.widget_gallery = OverlayVisibility::Hidden;
            let event = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::WidgetGalleryToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&event);
        }
    }

    pub(super) fn hide_session_overlay_if_visible(&mut self) {
        if self.active.session_overlay == OverlayVisibility::Visible {
            self.active.session_overlay = OverlayVisibility::Hidden;
            let event = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::SessionOverlayToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&event);
        }
    }

    /// Toggles the full-screen Glassmorphism Session/Suspend overlay (`Super + S`) with mutual exclusion.
    pub fn toggle_session_overlay(&mut self) -> IpcEvent {
        let next_state = self.active.session_overlay.toggled();
        self.active.session_overlay = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::SessionOverlayToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    /// Allocates a monotonically increasing ephemeral screenshot session ID.
    pub fn allocate_screenshot_session_id(&mut self) -> u64 {
        let id = self.next_screenshot_session_id;
        self.next_screenshot_session_id = self.next_screenshot_session_id.saturating_add(1);
        id
    }

    /// Opens a native Screenshot Studio session with mutual exclusion across all overlays.
    pub fn open_screenshot_session(
        &mut self,
        session_id: u64,
        image_path: String,
        image_width: u32,
        image_height: u32,
        mode: ScreenshotCaptureMode,
    ) -> IpcEvent {
        if let Some(prev) = self.active.screenshot_session.take() {
            cleanup_temp_capture(Path::new(&prev.image_path));
        }
        self.hide_settings_hub_if_visible();
        self.hide_launcher_if_visible();
        self.hide_clipboard_if_visible();
        self.hide_widget_gallery_if_visible();
        self.hide_session_overlay_if_visible();
        self.exit_widget_edit_mode_if_active();

        self.active.screenshot_session = Some(ScreenshotSessionInfo {
            session_id,
            image_path: image_path.clone(),
            image_width,
            image_height,
            mode,
        });
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::ScreenshotSessionOpened {
                session_id,
                image_path,
                image_width,
                image_height,
                mode,
            },
        );
        self.broadcast(&event);
        event
    }

    /// Looks up the active temporary capture PNG path for `session_id`.
    #[must_use]
    pub fn screenshot_session_temp_path(&self, session_id: u64) -> Option<PathBuf> {
        let current = self.active.screenshot_session.as_ref()?;
        if session_id == 0 || current.session_id == session_id {
            return Some(PathBuf::from(&current.image_path));
        }
        None
    }

    /// Cancels or finishes a screenshot session, deletes its temporary PNG, and broadcasts close.
    pub fn cancel_screenshot_session(&mut self, session_id: u64) -> IpcEvent {
        let closed_id = if let Some(active_session) = self.active.screenshot_session.take() {
            cleanup_temp_capture(Path::new(&active_session.image_path));
            active_session.session_id
        } else {
            session_id
        };
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::ScreenshotSessionClosed {
                session_id: closed_id,
            },
        );
        self.broadcast(&event);
        event
    }

    /// Records an incoming desktop notification into the bounded RAM ring buffer
    /// (both in `Normal` and `DoNotDisturb` modes) and broadcasts the live & history events.
    pub fn record_notification(
        &mut self,
        app_name: &str,
        summary: &str,
        body: &str,
        urgency: NotificationUrgency,
    ) -> IpcEvent {
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let (stored, disposition) = self.notification_history.record(
            app_name,
            summary,
            body,
            urgency,
            now_unix,
            self.active.notification_mode,
        );
        self.sync_notification_snapshot();
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let rev = self.active.state_revision;
        let received = IpcEvent::new(
            rev,
            IpcEventPayload::NotificationReceived {
                notification: stored,
                disposition,
            },
        );
        let history_event = self.notification_history_event(rev);
        self.broadcast(&received);
        self.broadcast(&history_event);
        history_event
    }

    /// Removes a single notification from RAM history by ID and broadcasts if changed.
    pub fn dismiss_notification_history_item(&mut self, id: u64) -> IpcEvent {
        if self.notification_history.dismiss(id) == HistoryMutation::Changed {
            self.sync_notification_snapshot();
            self.active.state_revision = self.active.state_revision.saturating_add(1);
        }
        let event = self.notification_history_event(self.active.state_revision);
        self.broadcast(&event);
        event
    }

    /// Clears all notifications from RAM history and broadcasts the empty state.
    pub fn clear_notification_history(&mut self) -> IpcEvent {
        if self.notification_history.clear() == HistoryMutation::Changed {
            self.sync_notification_snapshot();
            self.active.state_revision = self.active.state_revision.saturating_add(1);
        }
        let event = self.notification_history_event(self.active.state_revision);
        self.broadcast(&event);
        event
    }

    /// Marks every stored notification as `ReadStatus::Read` and broadcasts the updated count.
    pub fn mark_notifications_read(&mut self) -> IpcEvent {
        if self.notification_history.mark_all_read() == HistoryMutation::Changed {
            self.sync_notification_snapshot();
            self.active.state_revision = self.active.state_revision.saturating_add(1);
        }
        let event = self.notification_history_event(self.active.state_revision);
        self.broadcast(&event);
        event
    }

    /// Returns the stored notification history slice for diagnostics/tests.
    #[must_use]
    pub fn notifications(&self) -> &[StoredNotification] {
        &self.active.notifications
    }

    /// Returns the unread notification count.
    #[must_use]
    pub const fn unread_notifications(&self) -> usize {
        self.active.unread_notifications
    }

    fn sync_notification_snapshot(&mut self) {
        self.active.notifications = self.notification_history.items();
        self.active.unread_notifications = self.notification_history.unread_count();
    }

    fn notification_history_event(&self, rev: u64) -> IpcEvent {
        IpcEvent::new(
            rev,
            IpcEventPayload::NotificationHistoryUpdated {
                notifications: self.active.notifications.clone(),
                unread_count: self.active.unread_notifications,
            },
        )
    }
}
