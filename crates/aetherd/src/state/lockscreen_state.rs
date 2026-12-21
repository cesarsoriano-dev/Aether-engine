use std::time::{SystemTime, UNIX_EPOCH};

use aether_protocol::{AuthFailureTelemetry, IpcEvent, IpcEventPayload, LockscreenPublicPayload};

use crate::error::DaemonError;
use crate::lockscreen::build_public_lockscreen_payload;

use super::DaemonState;

impl DaemonState {
    pub fn hide_all_overlays_for_lock(&mut self) {
        self.hide_settings_hub_if_visible();
        self.hide_launcher_if_visible();
        self.hide_clipboard_if_visible();
        self.hide_wallpaper_picker_if_visible();
        self.hide_widget_gallery_if_visible();
        self.hide_session_overlay_if_visible();
        self.exit_widget_edit_mode_if_active();
    }

    #[must_use]
    pub fn lockscreen_public_payload(&self, backoff_remaining_ms: u64) -> LockscreenPublicPayload {
        build_public_lockscreen_payload(&self.active, backoff_remaining_ms)
    }

    pub fn lockscreen_snapshot_event(&self, backoff_remaining_ms: u64) -> IpcEvent {
        IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::LockscreenSnapshot {
                payload: Box::new(self.lockscreen_public_payload(backoff_remaining_ms)),
            },
        )
    }

    pub fn record_lock_auth_failure(
        &mut self,
        backoff_remaining_ms: u64,
    ) -> Result<IpcEvent, DaemonError> {
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        self.active.auth_failures.count = self.active.auth_failures.count.saturating_add(1);
        self.active.auth_failures.last_failed_unix = Some(now_unix);
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::LockAuthStatus {
                auth_failures: self.active.auth_failures,
                backoff_remaining_ms,
            },
        );
        self.broadcast(&event);
        Ok(event)
    }

    pub fn record_lock_auth_success(&mut self) -> IpcEvent {
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::SessionUnlocked {
                auth_failures: self.active.auth_failures,
            },
        );
        self.broadcast(&event);
        event
    }

    pub fn dismiss_auth_failure_telemetry(&mut self) -> Result<IpcEvent, DaemonError> {
        self.active.auth_failures = AuthFailureTelemetry::default();
        self.bump_and_persist()?;
        let event = IpcEvent::new(
            self.active.state_revision,
            IpcEventPayload::AuthFailureTelemetryDismissed,
        );
        self.broadcast(&event);
        Ok(event)
    }

    #[must_use]
    pub const fn auth_failures(&self) -> AuthFailureTelemetry {
        self.active.auth_failures
    }
}

#[cfg(test)]
mod tests {
    use aether_core::XdgPaths;
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn auth_failure_telemetry_persists_across_reload_and_dismisses_atomically()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = TempDir::new()?;
        let xdg = XdgPaths::from_roots(temp.path().join("state"), temp.path().join("cache"));
        let themes = temp.path().join("themes");
        let cfg = temp.path().join("config");

        let mut state = DaemonState::load_or_default(xdg.clone(), themes.clone(), cfg.clone())?;
        assert_eq!(state.auth_failures().count, 0);

        let ev1 = state.record_lock_auth_failure(0)?;
        assert!(matches!(
            ev1.payload,
            IpcEventPayload::LockAuthStatus {
                auth_failures: AuthFailureTelemetry {
                    count: 1,
                    last_failed_unix: Some(_)
                },
                backoff_remaining_ms: 0,
            }
        ));

        let ev2 = state.record_lock_auth_failure(2_000)?;
        assert!(matches!(
            ev2.payload,
            IpcEventPayload::LockAuthStatus {
                auth_failures: AuthFailureTelemetry {
                    count: 2,
                    last_failed_unix: Some(_)
                },
                backoff_remaining_ms: 2_000,
            }
        ));

        let reloaded = DaemonState::load_or_default(xdg.clone(), themes.clone(), cfg.clone())?;
        assert_eq!(reloaded.auth_failures().count, 2);
        assert!(reloaded.auth_failures().last_failed_unix.is_some());

        let unlock_ev = state.record_lock_auth_success();
        assert!(matches!(
            unlock_ev.payload,
            IpcEventPayload::SessionUnlocked {
                auth_failures: AuthFailureTelemetry { count: 2, .. }
            }
        ));

        let dismiss_ev = state.dismiss_auth_failure_telemetry()?;
        assert_eq!(
            dismiss_ev.payload,
            IpcEventPayload::AuthFailureTelemetryDismissed
        );
        assert_eq!(state.auth_failures().count, 0);
        assert_eq!(state.auth_failures().last_failed_unix, None);

        let reloaded_after_dismiss = DaemonState::load_or_default(xdg, themes, cfg)?;
        assert_eq!(reloaded_after_dismiss.auth_failures().count, 0);
        Ok(())
    }
}
