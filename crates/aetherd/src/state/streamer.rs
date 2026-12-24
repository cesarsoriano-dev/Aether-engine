use aether_core::resolve_streamer_transition;
use aether_protocol::{
    IpcEvent, IpcEventPayload, NotificationMode, OverlayVisibility, StreamerPrivacyConfig,
};

use crate::error::DaemonError;
use crate::streamer_runtime::{
    clear_streamer_baseline, load_streamer_baseline, save_streamer_baseline, streamer_baseline_path,
};

use super::DaemonState;

impl DaemonState {
    #[must_use]
    pub const fn streamer_mode(&self) -> bool {
        self.active.streamer_mode
    }

    #[must_use]
    pub const fn streamer_privacy(&self) -> StreamerPrivacyConfig {
        self.active.streamer_privacy
    }

    #[must_use]
    pub const fn is_clipboard_blocked_by_streamer(&self) -> bool {
        self.active.streamer_mode && self.active.streamer_privacy.hide_clipboard
    }

    pub fn set_streamer_mode_active(
        &mut self,
        target_active: bool,
    ) -> Result<IpcEvent, DaemonError> {
        let marker_path = streamer_baseline_path(&self.xdg);
        let existing_baseline = load_streamer_baseline(&marker_path);
        let prev_notif_mode = self.active.notification_mode;
        let transition = resolve_streamer_transition(
            self.active.streamer_mode,
            target_active,
            prev_notif_mode,
            existing_baseline,
            self.active.streamer_privacy,
        );

        if let Some(baseline) = transition.save_baseline {
            save_streamer_baseline(&marker_path, baseline)?;
        }
        if transition.clear_baseline {
            clear_streamer_baseline(&marker_path);
        }

        self.active.streamer_mode = transition.next_active;
        let notif_changed = transition.next_notification_mode != prev_notif_mode;
        self.active.notification_mode = transition.next_notification_mode;

        let mut clipboard_dismissed = false;
        if transition.dismiss_clipboard && self.active.clipboard == OverlayVisibility::Visible {
            self.active.clipboard = OverlayVisibility::Hidden;
            clipboard_dismissed = true;
        }

        self.bump_and_persist()?;
        if notif_changed {
            let notif_ev = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::NotificationModeChanged {
                    mode: self.active.notification_mode,
                },
            );
            self.broadcast(&notif_ev);
        }
        if clipboard_dismissed {
            let clip_ev = IpcEvent::new(
                self.active.state_revision,
                IpcEventPayload::ClipboardToggled {
                    state: OverlayVisibility::Hidden,
                },
            );
            self.broadcast(&clip_ev);
        }
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::StreamerModeChanged {
                active: self.active.streamer_mode,
                privacy: self.active.streamer_privacy,
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn update_streamer_privacy(
        &mut self,
        config: StreamerPrivacyConfig,
    ) -> Result<IpcEvent, DaemonError> {
        self.active.streamer_privacy = config;
        if self.active.streamer_mode {
            return self.set_streamer_mode_active(true);
        }
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::StreamerModeChanged {
                active: self.active.streamer_mode,
                privacy: self.active.streamer_privacy,
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    #[must_use]
    pub const fn notification_mode(&self) -> NotificationMode {
        self.active.notification_mode
    }
}

#[cfg(test)]
mod streamer_state_tests {
    use aether_core::XdgPaths;
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn streamer_mode_saves_restores_dnd_and_blocks_clipboard()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let mut state = DaemonState::load_or_default(
            xdg.clone(),
            dir.path().join("themes"),
            dir.path().join("cfg"),
        )?;
        let _ = state.toggle_clipboard();
        assert_eq!(state.active.clipboard, OverlayVisibility::Visible);
        assert_eq!(state.notification_mode(), NotificationMode::Normal);

        let _ = state.set_streamer_mode_active(true)?;
        assert!(state.streamer_mode());
        assert_eq!(state.notification_mode(), NotificationMode::DoNotDisturb);
        assert_eq!(state.active.clipboard, OverlayVisibility::Hidden);
        assert!(streamer_baseline_path(&xdg).is_file());

        let _ = state.toggle_clipboard();
        assert_eq!(state.active.clipboard, OverlayVisibility::Hidden);

        let _ = state.set_streamer_mode_active(false)?;
        assert!(!state.streamer_mode());
        assert_eq!(state.notification_mode(), NotificationMode::Normal);
        assert!(!streamer_baseline_path(&xdg).exists());

        let _ = state.toggle_clipboard();
        assert_eq!(state.active.clipboard, OverlayVisibility::Visible);
        Ok(())
    }
}
