use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use aether_core::{
    XdgPaths, resolve_welcome_launch_mode, resolve_welcome_profile_preset,
    sync_placements_from_toggles, write_atomic_with_mode,
};
use aether_protocol::{
    CURRENT_WELCOME_VERSION, CropRect, IpcEvent, IpcEventPayload, NotificationDisposition,
    NotificationRule, NotificationUrgency, OverlayVisibility, PreferredFileManager,
    PreferredTerminal, ScreenshotCaptureMode, ScreenshotSessionInfo, SettingsHubState,
    StoredNotification, WelcomeLaunchMode, WelcomeSetupPatch, WidgetToggle,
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

pub(super) fn read_onboarding_version(
    xdg: &XdgPaths,
    has_existing_state: bool,
    persisted_version: u32,
) -> u32 {
    let path = onboarding_marker_path(xdg);
    if let Ok(raw) = fs::read_to_string(&path)
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw)
    {
        if let Some(ver) = val
            .get("welcome_version")
            .and_then(serde_json::Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
        {
            return ver;
        }
        if val
            .get("completed")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        {
            return 1;
        }
    }
    if persisted_version > 0 {
        return persisted_version;
    }
    if has_existing_state {
        return CURRENT_WELCOME_VERSION;
    }
    0
}

fn write_onboarding_marker(xdg: &XdgPaths, welcome_version: u32) -> Result<(), DaemonError> {
    let completed = welcome_version >= CURRENT_WELCOME_VERSION;
    let updated_at_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let marker = serde_json::json!({
        "completed": completed,
        "welcome_version": welcome_version,
        "completed_at_unix": updated_at_unix,
    });
    let encoded =
        serde_json::to_vec_pretty(&marker).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic_with_mode(&onboarding_marker_path(xdg), &encoded, 0o600)?;
    Ok(())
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
        let next_state = if self.is_clipboard_blocked_by_streamer() {
            OverlayVisibility::Hidden
        } else {
            self.active.clipboard.toggled()
        };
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

    fn build_welcome_state_event(&self) -> IpcEvent {
        IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WelcomeStateChanged {
                state: self.active.welcome_overlay,
                mode: self.active.welcome_launch_mode,
                welcome_version: self.active.welcome_version,
                onboarding_completed: self.active.onboarding_completed,
                profile_preset: self.active.welcome_profile_preset,
                preferred_file_manager: self.active.preferred_file_manager.clone(),
                preferred_terminal: self.active.preferred_terminal.clone(),
                dev_hud_repo_path: self.active.dev_hud_repo_path.clone(),
            },
        )
    }

    pub(super) fn hide_welcome_overlay_if_visible(&mut self) {
        if self.active.welcome_overlay == OverlayVisibility::Visible {
            self.active.welcome_overlay = OverlayVisibility::Hidden;
            self.active.welcome_launch_mode = WelcomeLaunchMode::Hidden;
            let legacy = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::WelcomeOverlayChanged {
                    state: OverlayVisibility::Hidden,
                    onboarding_completed: self.active.onboarding_completed,
                },
            );
            self.broadcast(&legacy);
            let event = self.build_welcome_state_event();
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
            if self.active.welcome_launch_mode == WelcomeLaunchMode::Hidden {
                self.active.welcome_launch_mode = WelcomeLaunchMode::Full;
            }
        } else {
            self.active.welcome_launch_mode = WelcomeLaunchMode::Hidden;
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
        let state_ev = self.build_welcome_state_event();
        self.broadcast(&state_ev);
        event
    }

    pub fn open_welcome(&mut self, mode_override: Option<WelcomeLaunchMode>) -> IpcEvent {
        let mode = match mode_override {
            Some(WelcomeLaunchMode::Delta) => WelcomeLaunchMode::Delta,
            Some(WelcomeLaunchMode::Full) => WelcomeLaunchMode::Full,
            Some(WelcomeLaunchMode::Hidden) | None => {
                match resolve_welcome_launch_mode(
                    self.active.welcome_version,
                    CURRENT_WELCOME_VERSION,
                ) {
                    WelcomeLaunchMode::Delta => WelcomeLaunchMode::Delta,
                    WelcomeLaunchMode::Full | WelcomeLaunchMode::Hidden => WelcomeLaunchMode::Full,
                }
            }
        };
        self.active.welcome_launch_mode = mode;
        self.active.welcome_overlay = OverlayVisibility::Visible;
        self.hide_settings_hub_if_visible();
        self.hide_launcher_if_visible();
        self.hide_command_palette_if_visible();
        self.hide_clipboard_if_visible();
        self.hide_files_if_visible();
        self.hide_wallpaper_picker_if_visible();
        self.hide_widget_gallery_if_visible();
        self.hide_session_overlay_if_visible();
        self.exit_widget_edit_mode_if_active();
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let legacy = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WelcomeOverlayChanged {
                state: OverlayVisibility::Visible,
                onboarding_completed: self.active.onboarding_completed,
            },
        );
        self.broadcast(&legacy);
        let event = self.build_welcome_state_event();
        self.broadcast(&event);
        event
    }

    pub fn dismiss_welcome(&mut self, target_version: u32) -> Result<IpcEvent, DaemonError> {
        let next_ver = target_version.max(CURRENT_WELCOME_VERSION);
        self.active.welcome_version = next_ver;
        self.active.onboarding_completed = next_ver >= CURRENT_WELCOME_VERSION;
        self.active.welcome_overlay = OverlayVisibility::Hidden;
        self.active.welcome_launch_mode = WelcomeLaunchMode::Hidden;
        write_onboarding_marker(&self.xdg, next_ver)?;
        self.bump_and_persist()?;
        let legacy = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WelcomeOverlayChanged {
                state: OverlayVisibility::Hidden,
                onboarding_completed: self.active.onboarding_completed,
            },
        );
        self.broadcast(&legacy);
        let event = self.build_welcome_state_event();
        self.broadcast(&event);
        Ok(event)
    }

    pub fn reset_welcome(&mut self, version: u32) -> Result<IpcEvent, DaemonError> {
        let mode = resolve_welcome_launch_mode(version, CURRENT_WELCOME_VERSION);
        self.active.welcome_version = version;
        self.active.onboarding_completed = version >= CURRENT_WELCOME_VERSION;
        self.active.welcome_launch_mode = mode;
        self.active.welcome_overlay = if mode == WelcomeLaunchMode::Hidden {
            OverlayVisibility::Hidden
        } else {
            self.hide_settings_hub_if_visible();
            self.hide_launcher_if_visible();
            self.hide_command_palette_if_visible();
            self.hide_clipboard_if_visible();
            self.hide_files_if_visible();
            self.hide_wallpaper_picker_if_visible();
            self.hide_widget_gallery_if_visible();
            self.hide_session_overlay_if_visible();
            self.exit_widget_edit_mode_if_active();
            OverlayVisibility::Visible
        };
        write_onboarding_marker(&self.xdg, version)?;
        self.bump_and_persist()?;
        let legacy = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WelcomeOverlayChanged {
                state: self.active.welcome_overlay,
                onboarding_completed: self.active.onboarding_completed,
            },
        );
        self.broadcast(&legacy);
        let event = self.build_welcome_state_event();
        self.broadcast(&event);
        Ok(event)
    }

    pub fn apply_welcome_setup(
        &mut self,
        setup: &WelcomeSetupPatch,
    ) -> Result<IpcEvent, DaemonError> {
        if let Some(preset) = setup.profile_preset {
            self.active.welcome_profile_preset = preset;
            let targets = resolve_welcome_profile_preset(preset);
            self.active.eco_mode = targets.eco_mode;
            if targets.disable_heavy_widgets {
                self.active.desktop_widgets.visualizer_widget = WidgetToggle::Disabled;
                self.active.desktop_widgets.pet_widget.enabled = WidgetToggle::Disabled;
            }
            if setup.enable_dev_hud.is_none() {
                self.active.desktop_widgets.dev_hud_widget = if targets.enable_dev_hud {
                    WidgetToggle::Enabled
                } else {
                    WidgetToggle::Disabled
                };
            }
        }
        if let Some(enable_dev) = setup.enable_dev_hud {
            self.active.desktop_widgets.dev_hud_widget = if enable_dev {
                WidgetToggle::Enabled
            } else {
                WidgetToggle::Disabled
            };
        }
        if setup.profile_preset.is_some() || setup.enable_dev_hud.is_some() {
            sync_placements_from_toggles(&mut self.active.desktop_widgets);
            self.recompute_desktop_widgets_state();
        }
        if let Some(fm) = setup.preferred_file_manager.clone() {
            self.active.preferred_file_manager = fm;
        }
        if let Some(term) = setup.preferred_terminal.clone() {
            self.active.preferred_terminal = term;
        }
        if let Some(repo) = setup.dev_hud_repo_path.as_ref() {
            let trimmed = repo.trim();
            self.active.dev_hud_repo_path = if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_owned())
            };
        }
        if setup.mark_complete {
            self.active.welcome_version = CURRENT_WELCOME_VERSION;
            self.active.onboarding_completed = true;
            self.active.welcome_overlay = OverlayVisibility::Hidden;
            self.active.welcome_launch_mode = WelcomeLaunchMode::Hidden;
            write_onboarding_marker(&self.xdg, CURRENT_WELCOME_VERSION)?;
        }
        self.bump_and_persist()?;
        let snapshot = self.snapshot_event();
        self.broadcast(&snapshot);
        let event = self.build_welcome_state_event();
        self.broadcast(&event);
        Ok(event)
    }

    pub fn set_default_apps(
        &mut self,
        preferred_file_manager: PreferredFileManager,
        preferred_terminal: PreferredTerminal,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.preferred_file_manager = preferred_file_manager;
        self.active.preferred_terminal = preferred_terminal;
        self.bump_and_persist()?;
        let event = self.build_welcome_state_event();
        self.broadcast(&event);
        Ok(event)
    }

    pub fn open_files_window(&mut self, path: Option<String>) -> IpcEvent {
        self.hide_launcher_if_visible();
        self.hide_command_palette_if_visible();
        self.hide_clipboard_if_visible();
        self.hide_wallpaper_picker_if_visible();
        self.hide_widget_gallery_if_visible();
        self.hide_session_overlay_if_visible();
        self.exit_widget_edit_mode_if_active();
        self.active.state_revision = self.active.state_revision.saturating_add(1);
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::FilesWindowRequested { path },
        );
        self.broadcast(&event);
        event
    }

    pub fn ensure_files_visible(&mut self) -> IpcEvent {
        self.open_files_window(None)
    }

    pub fn complete_onboarding(&mut self) -> Result<IpcEvent, DaemonError> {
        self.active.welcome_version = CURRENT_WELCOME_VERSION;
        self.active.onboarding_completed = true;
        self.active.welcome_overlay = OverlayVisibility::Hidden;
        self.active.welcome_launch_mode = WelcomeLaunchMode::Hidden;
        write_onboarding_marker(&self.xdg, CURRENT_WELCOME_VERSION)?;
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::WelcomeOverlayChanged {
                state: OverlayVisibility::Hidden,
                onboarding_completed: true,
            },
        );
        self.broadcast(&event);
        let state_ev = self.build_welcome_state_event();
        self.broadcast(&state_ev);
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
    use aether_core::write_atomic;
    use aether_protocol::WelcomeProfilePreset;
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

    #[test]
    fn welcome_v2_versioned_modes_delta_and_setup_persist() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let themes = dir.path().join("themes");
        let cfg = dir.path().join("config");

        let mut state = DaemonState::load_or_default(xdg.clone(), themes.clone(), cfg.clone())?;
        assert_eq!(state.active.welcome_version, 0);
        assert_eq!(state.active.welcome_launch_mode, WelcomeLaunchMode::Full);

        let _ = state.reset_welcome(1)?;
        assert_eq!(state.active.welcome_version, 1);
        assert_eq!(state.active.welcome_launch_mode, WelcomeLaunchMode::Delta);
        assert_eq!(state.active.welcome_overlay, OverlayVisibility::Visible);

        let patch = WelcomeSetupPatch {
            profile_preset: Some(WelcomeProfilePreset::Developer),
            preferred_file_manager: Some(PreferredFileManager::External {
                desktop_id: "thunar.desktop".to_owned(),
                name: "Thunar".to_owned(),
            }),
            preferred_terminal: Some(PreferredTerminal::Command {
                command: "kitty".to_owned(),
            }),
            register_xdg_mime: false,
            enable_dev_hud: Some(true),
            dev_hud_repo_path: Some("/tmp/repo".to_owned()),
            active_theme_id: None,
            selected_theme_packs: Vec::new(),
            mark_complete: true,
        };
        let _ = state.apply_welcome_setup(&patch)?;
        assert_eq!(state.active.welcome_version, CURRENT_WELCOME_VERSION);
        assert_eq!(state.active.welcome_launch_mode, WelcomeLaunchMode::Hidden);
        assert_eq!(state.active.welcome_overlay, OverlayVisibility::Hidden);
        assert_eq!(
            state.active.desktop_widgets.dev_hud_widget,
            WidgetToggle::Enabled
        );

        let reloaded = DaemonState::load_or_default(xdg, themes, cfg)?;
        assert_eq!(reloaded.active.welcome_version, CURRENT_WELCOME_VERSION);
        assert_eq!(
            reloaded.active.preferred_file_manager,
            PreferredFileManager::External {
                desktop_id: "thunar.desktop".to_owned(),
                name: "Thunar".to_owned(),
            }
        );
        assert_eq!(
            reloaded.active.preferred_terminal,
            PreferredTerminal::Command {
                command: "kitty".to_owned(),
            }
        );
        assert_eq!(
            reloaded.active.dev_hud_repo_path.as_deref(),
            Some("/tmp/repo")
        );
        Ok(())
    }

    #[test]
    fn open_files_window_emits_request_without_latching_files_overlay()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let themes = dir.path().join("themes");
        let cfg = dir.path().join("config");

        let mut state = DaemonState::load_or_default(xdg, themes, cfg)?;
        assert_eq!(state.files_overlay_state(), OverlayVisibility::Hidden);

        let opened = state.open_files_window(Some("/tmp".to_owned()));
        assert!(matches!(
            opened.payload,
            IpcEventPayload::FilesWindowRequested {
                path: Some(ref p)
            } if p == "/tmp"
        ));
        assert_eq!(state.files_overlay_state(), OverlayVisibility::Hidden);

        let _ = state.toggle_settings_hub();
        assert_eq!(state.settings_hub_state(), SettingsHubState::Visible);
        assert_eq!(state.files_overlay_state(), OverlayVisibility::Hidden);
        Ok(())
    }
}
