use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aether_core::{XdgPaths, write_atomic};
use aether_protocol::{
    CropRect, IpcEvent, IpcEventPayload, NotificationDisposition, NotificationRule,
    NotificationUrgency, OverlayVisibility, ScreenshotCaptureMode, ScreenshotSessionInfo,
    SettingsHubState, StoredNotification,
};

use crate::error::DaemonError;
use crate::notifications::HistoryMutation;
use crate::screenshot_runtime::{MAX_ACTIVE_PINS, cleanup_temp_capture};

use super::DaemonState;
use super::theme_assets::refresh_theme_metadata;

pub(super) fn onboarding_marker_path(xdg: &XdgPaths) -> PathBuf {
    xdg.state_generated_dir()
        .parent()
        .unwrap_or_else(|| xdg.state_generated_dir())
        .join("onboarding.json")
}

pub(super) fn read_onboarding_completed(xdg: &XdgPaths) -> bool {
    let path = onboarding_marker_path(xdg);
    let Ok(raw) = fs::read_to_string(&path) else {
        return false;
    };
    serde_json::from_str::<serde_json::Value>(&raw)
        .ok()
        .and_then(|val| val.get("completed").and_then(serde_json::Value::as_bool))
        .unwrap_or(false)
}

pub struct OpenScreenshotSessionParams {
    pub session_id: u64,
    pub image_path: String,
    pub image_width: u32,
    pub image_height: u32,
    pub mode: ScreenshotCaptureMode,
    pub initial_crop: Option<CropRect>,
    pub ocr_available: bool,
    pub external_editor: Option<String>,
}

impl DaemonState {
    pub fn toggle_settings_hub(&mut self) -> IpcEvent {
        let next_state = self.active.settings_hub.toggled();
        self.active.settings_hub = next_state;
        if next_state == SettingsHubState::Visible {
            self.hide_launcher_if_visible();
            self.hide_command_palette_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_files_if_visible();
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

    pub fn toggle_launcher(&mut self) -> IpcEvent {
        let next_state = self.active.launcher.toggled();
        self.active.launcher = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_command_palette_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_files_if_visible();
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

    pub fn toggle_command_palette(&mut self) -> IpcEvent {
        let next_state = self.active.command_palette.toggled();
        self.active.command_palette = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_files_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::CommandPaletteToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    pub fn toggle_clipboard(&mut self) -> IpcEvent {
        let next_state = self.active.clipboard.toggled();
        self.active.clipboard = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_command_palette_if_visible();
            self.hide_files_if_visible();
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

    #[must_use]
    pub const fn settings_hub_state(&self) -> SettingsHubState {
        self.active.settings_hub
    }

    #[must_use]
    pub const fn launcher_state(&self) -> OverlayVisibility {
        self.active.launcher
    }

    #[must_use]
    pub const fn command_palette_state(&self) -> OverlayVisibility {
        self.active.command_palette
    }

    #[must_use]
    pub const fn clipboard_state(&self) -> OverlayVisibility {
        self.active.clipboard
    }

    pub fn toggle_files(&mut self) -> IpcEvent {
        let next_state = self.active.files_overlay.toggled();
        self.active.files_overlay = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_command_palette_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::FilesOverlayToggled { state: next_state },
        );
        self.broadcast(&event);
        event
    }

    #[must_use]
    pub const fn files_overlay_state(&self) -> OverlayVisibility {
        self.active.files_overlay
    }

    pub(super) fn hide_files_if_visible(&mut self) {
        if self.active.files_overlay == OverlayVisibility::Visible {
            self.active.files_overlay = OverlayVisibility::Hidden;
            let hide_files = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::FilesOverlayToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&hide_files);
        }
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

    pub(super) fn hide_command_palette_if_visible(&mut self) {
        if self.active.command_palette == OverlayVisibility::Visible {
            self.active.command_palette = OverlayVisibility::Hidden;
            let hide_palette = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::CommandPaletteToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&hide_palette);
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

    pub fn toggle_wallpaper_picker(&mut self) -> IpcEvent {
        let next_state = self.active.wallpaper_picker.toggled();
        self.active.wallpaper_picker = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_command_palette_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_files_if_visible();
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

    pub fn toggle_session_overlay(&mut self) -> IpcEvent {
        let next_state = self.active.session_overlay.toggled();
        self.active.session_overlay = next_state;
        if next_state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_command_palette_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_files_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_welcome_overlay_if_visible();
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

    pub(super) fn hide_welcome_overlay_if_visible(&mut self) {
        if self.active.welcome_overlay == OverlayVisibility::Visible {
            self.active.welcome_overlay = OverlayVisibility::Hidden;
            let event = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::WelcomeOverlayChanged {
                    state: OverlayVisibility::Hidden,
                    onboarding_completed: self.active.onboarding_completed,
                },
            );
            self.broadcast(&event);
        }
    }

    pub fn set_welcome_overlay(&mut self, state: OverlayVisibility) -> IpcEvent {
        self.active.welcome_overlay = state;
        if state == OverlayVisibility::Visible {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_command_palette_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_files_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WelcomeOverlayChanged {
                state,
                onboarding_completed: self.active.onboarding_completed,
            },
        );
        self.broadcast(&event);
        event
    }

    pub fn complete_onboarding(&mut self) -> Result<IpcEvent, DaemonError> {
        self.active.onboarding_completed = true;
        self.active.welcome_overlay = OverlayVisibility::Hidden;
        let completed_at_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let marker = serde_json::json!({
            "completed": true,
            "completed_at_unix": completed_at_unix,
        });
        let encoded =
            serde_json::to_vec_pretty(&marker).map_err(aether_protocol::ProtocolError::from)?;
        write_atomic(&onboarding_marker_path(&self.xdg), &encoded)?;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WelcomeOverlayChanged {
                state: OverlayVisibility::Hidden,
                onboarding_completed: true,
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn allocate_screenshot_session_id(&mut self) -> u64 {
        let id = self.next_screenshot_session_id;
        self.next_screenshot_session_id = self.next_screenshot_session_id.saturating_add(1);
        id
    }

    pub fn open_screenshot_session(&mut self, params: OpenScreenshotSessionParams) -> IpcEvent {
        if let Some(prev) = self.active.screenshot_session.take() {
            cleanup_temp_capture(Path::new(&prev.image_path));
        }
        self.hide_settings_hub_if_visible();
        self.hide_launcher_if_visible();
        self.hide_command_palette_if_visible();
        self.hide_clipboard_if_visible();
        self.hide_widget_gallery_if_visible();
        self.hide_session_overlay_if_visible();
        self.exit_widget_edit_mode_if_active();

        self.active.screenshot_session = Some(ScreenshotSessionInfo {
            session_id: params.session_id,
            image_path: params.image_path.clone(),
            image_width: params.image_width,
            image_height: params.image_height,
            mode: params.mode,
            initial_crop: params.initial_crop,
            ocr_available: params.ocr_available,
            external_editor: params.external_editor.clone(),
        });
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::ScreenshotSessionOpened {
                session_id: params.session_id,
                image_path: params.image_path,
                image_width: params.image_width,
                image_height: params.image_height,
                mode: params.mode,
                initial_crop: params.initial_crop,
                ocr_available: params.ocr_available,
                external_editor: params.external_editor,
            },
        );
        self.broadcast(&event);
        event
    }

    #[must_use]
    pub const fn has_active_screenshot_session(&self) -> bool {
        self.active.screenshot_session.is_some()
    }

    pub fn register_pinned_screenshot(
        &mut self,
        image_path: PathBuf,
        width: u32,
        height: u32,
    ) -> (u64, IpcEvent) {
        while self.active_pins.len() >= MAX_ACTIVE_PINS {
            let Some((&oldest_id, _)) = self.active_pins.iter().next() else {
                break;
            };
            let _ = self.remove_pinned_screenshot(oldest_id);
        }
        let pin_id = self.next_pin_id;
        self.next_pin_id = self.next_pin_id.saturating_add(1);
        let path_str = image_path.to_string_lossy().into_owned();
        self.active_pins.insert(pin_id, image_path);
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::ScreenshotPinned {
                pin_id,
                image_path: path_str,
                width,
                height,
            },
        );
        self.broadcast(&event);
        (pin_id, event)
    }

    #[must_use]
    pub fn pinned_screenshot_path(&self, pin_id: u64) -> Option<PathBuf> {
        self.active_pins.get(&pin_id).cloned()
    }

    pub fn remove_pinned_screenshot(&mut self, pin_id: u64) -> IpcEvent {
        if let Some(path) = self.active_pins.remove(&pin_id) {
            cleanup_temp_capture(&path);
        }
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::ScreenshotUnpinned { pin_id },
        );
        self.broadcast(&event);
        event
    }

    #[must_use]
    pub fn screenshot_session_temp_path(&self, session_id: u64) -> Option<PathBuf> {
        let current = self.active.screenshot_session.as_ref()?;
        if session_id == 0 || current.session_id == session_id {
            return Some(PathBuf::from(&current.image_path));
        }
        None
    }

    #[must_use]
    pub fn screenshot_session_dimensions(&self, session_id: u64) -> Option<(u32, u32)> {
        let current = self.active.screenshot_session.as_ref()?;
        if session_id == 0 || current.session_id == session_id {
            return Some((current.image_width, current.image_height));
        }
        None
    }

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

    pub fn record_notification(
        &mut self,
        app_name: &str,
        summary: &str,
        body: &str,
        urgency: NotificationUrgency,
    ) -> IpcEvent {
        self.record_notification_with_rules(app_name, summary, body, urgency, false, &[])
    }

    pub fn record_notification_with_rules(
        &mut self,
        app_name: &str,
        summary: &str,
        body: &str,
        urgency: NotificationUrgency,
        snooze_active: bool,
        rules: &[NotificationRule],
    ) -> IpcEvent {
        let disposition = aether_core::evaluate_notification_disposition(
            app_name,
            summary,
            body,
            self.active.notification_mode,
            snooze_active,
            rules,
        );
        if disposition == NotificationDisposition::Drop {
            return self.notification_history_event(self.active.state_revision);
        }
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let (stored, _) = self.notification_history.record(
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

    pub fn dismiss_notification_group(&mut self, app_name: &str) -> IpcEvent {
        if self.notification_history.dismiss_group(app_name) == HistoryMutation::Changed {
            self.sync_notification_snapshot();
            self.active.state_revision = self.active.state_revision.saturating_add(1);
        }
        let event = self.notification_history_event(self.active.state_revision);
        self.broadcast(&event);
        event
    }

    pub fn dismiss_notification_history_item(&mut self, id: u64) -> IpcEvent {
        if self.notification_history.dismiss(id) == HistoryMutation::Changed {
            self.sync_notification_snapshot();
            self.active.state_revision = self.active.state_revision.saturating_add(1);
        }
        let event = self.notification_history_event(self.active.state_revision);
        self.broadcast(&event);
        event
    }

    pub fn clear_notification_history(&mut self) -> IpcEvent {
        if self.notification_history.clear() == HistoryMutation::Changed {
            self.sync_notification_snapshot();
            self.active.state_revision = self.active.state_revision.saturating_add(1);
        }
        let event = self.notification_history_event(self.active.state_revision);
        self.broadcast(&event);
        event
    }

    pub fn mark_notifications_read(&mut self) -> IpcEvent {
        if self.notification_history.mark_all_read() == HistoryMutation::Changed {
            self.sync_notification_snapshot();
            self.active.state_revision = self.active.state_revision.saturating_add(1);
        }
        let event = self.notification_history_event(self.active.state_revision);
        self.broadcast(&event);
        event
    }

    #[must_use]
    pub fn notifications(&self) -> &[StoredNotification] {
        &self.active.notifications
    }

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

#[cfg(test)]
mod onboarding_tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn brand_new_install_opens_welcome_and_completes_atomically()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let themes = dir.path().join("themes");
        let cfg = dir.path().join("config");

        let mut fresh = DaemonState::load_or_default(xdg.clone(), themes.clone(), cfg.clone())?;
        assert!(!fresh.active.onboarding_completed);
        assert_eq!(fresh.active.welcome_overlay, OverlayVisibility::Visible);

        fresh.complete_onboarding()?;
        assert!(fresh.active.onboarding_completed);
        assert_eq!(fresh.active.welcome_overlay, OverlayVisibility::Hidden);
        assert!(onboarding_marker_path(&xdg).is_file());

        let reloaded = DaemonState::load_or_default(xdg, themes, cfg)?;
        assert!(reloaded.active.onboarding_completed);
        assert_eq!(reloaded.active.welcome_overlay, OverlayVisibility::Hidden);
        Ok(())
    }

    #[test]
    fn existing_persisted_session_never_auto_opens_welcome_without_marker()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let themes = dir.path().join("themes");
        let cfg = dir.path().join("config");

        let existing_state = super::super::theme_assets::default_active_state()?;
        let encoded = serde_json::to_vec_pretty(&existing_state)?;
        write_atomic(&xdg.active_state_path(), &encoded)?;

        let mut loaded = DaemonState::load_or_default(xdg, themes, cfg)?;
        assert!(loaded.active.onboarding_completed);
        assert_eq!(loaded.active.welcome_overlay, OverlayVisibility::Hidden);

        let opened = loaded.set_welcome_overlay(OverlayVisibility::Visible);
        assert!(matches!(
            opened.payload,
            IpcEventPayload::WelcomeOverlayChanged {
                state: OverlayVisibility::Visible,
                onboarding_completed: true
            }
        ));
        Ok(())
    }

    #[test]
    fn toggle_command_palette_is_mutually_exclusive_with_other_overlays()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let themes = dir.path().join("themes");
        let cfg = dir.path().join("config");

        let mut state = DaemonState::load_or_default(xdg, themes, cfg)?;
        let _ = state.toggle_launcher();
        assert_eq!(state.launcher_state(), OverlayVisibility::Visible);

        let opened = state.toggle_command_palette();
        assert_eq!(state.command_palette_state(), OverlayVisibility::Visible);
        assert_eq!(state.launcher_state(), OverlayVisibility::Hidden);
        assert!(matches!(
            opened.payload,
            IpcEventPayload::CommandPaletteToggled {
                state: OverlayVisibility::Visible
            }
        ));

        let _ = state.toggle_clipboard();
        assert_eq!(state.clipboard_state(), OverlayVisibility::Visible);
        assert_eq!(state.command_palette_state(), OverlayVisibility::Hidden);
        Ok(())
    }
}
