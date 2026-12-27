use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use aether_core::write_atomic;
use aether_protocol::{ActiveState, LockscreenPublicPayload};

use crate::error::DaemonError;

pub const LOCKSCREEN_STATE_FILENAME: &str = "lockscreen_state.json";
const LOCKSCREEN_STATE_MODE: u32 = 0o600;
const DEFAULT_LAYOUT_PRESETS: [&str; 6] = ["latam", "es", "us", "de", "br", "fr"];

#[must_use]
pub fn build_public_lockscreen_payload(
    active: &ActiveState,
    backoff_remaining_ms: u64,
) -> LockscreenPublicPayload {
    let mut wallpapers = BTreeMap::new();
    let mut fallback_wallpaper = None;
    for (monitor, entry) in &active.wallpapers {
        if let Some(resolved) = entry.resolved_path.as_ref().filter(|p| !p.is_empty()) {
            if fallback_wallpaper.is_none() {
                fallback_wallpaper = Some(resolved.clone());
            }
            wallpapers.insert(monitor.clone(), resolved.clone());
        }
    }

    let mut available_layouts = Vec::with_capacity(DEFAULT_LAYOUT_PRESETS.len() + 1);
    let active_layout = active.keyboard_layout.as_str().to_owned();
    available_layouts.push(active_layout.clone());
    for preset in DEFAULT_LAYOUT_PRESETS {
        if preset != active_layout {
            available_layouts.push(preset.to_owned());
        }
    }

    let primary = active.accent_color.clone();
    let secondary = active
        .secondary_color
        .clone()
        .unwrap_or_else(|| primary.clone());
    let tertiary = active
        .tertiary_color
        .clone()
        .unwrap_or_else(|| secondary.clone());
    let username = env::var("USER")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| String::from("linux"));
    let display_name = if active.user_profile.display_name.trim().is_empty() {
        username.clone()
    } else {
        active.user_profile.display_name.clone()
    };

    LockscreenPublicPayload {
        theme_id: active.active_theme.clone(),
        mode: active.mode,
        primary,
        secondary,
        tertiary,
        geometry_rounding: active.geometry.rounding,
        wallpapers,
        fallback_wallpaper,
        resolved_pet_asset: active.resolved_pet_asset.clone(),
        resolved_clock_quote: active.resolved_clock_quote.clone(),
        clock_format: active.desktop_widgets.clock_widget.format,
        weather: active.weather.clone(),
        unread_notifications: active.unread_notifications,
        keyboard_layout: active.keyboard_layout.clone(),
        available_layouts,
        ui_language: active.ui_language,
        effective_motion_ms: active.effective_motion_ms,
        username,
        auth_failures: active.auth_failures,
        backoff_remaining_ms,
        auth_factors: aether_protocol::AuthFactorsState::default(),
        grace_state: aether_protocol::LockscreenGraceState::default(),
        display_name,
        avatar_path: active.user_profile.avatar_path.clone(),
        avatar_static_path: active.user_profile.avatar_static_path.clone(),
        avatar_is_animated: active.user_profile.avatar_is_animated,
        avatar_ring_style: active.user_profile.avatar_ring_style,
        show_avatar_on_lockscreen: active.user_profile.show_avatar_on_lockscreen,
    }
}

pub fn lockscreen_state_path(socket_path: &Path) -> PathBuf {
    socket_path
        .parent()
        .unwrap_or_else(|| Path::new("/tmp"))
        .join(LOCKSCREEN_STATE_FILENAME)
}

pub fn write_lockscreen_payload_atomic(
    socket_path: &Path,
    payload: &LockscreenPublicPayload,
) -> Result<PathBuf, DaemonError> {
    let target = lockscreen_state_path(socket_path);
    let json = serde_json::to_vec(payload).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic(&target, &json)?;
    fs::set_permissions(&target, fs::Permissions::from_mode(LOCKSCREEN_STATE_MODE)).map_err(
        |source| DaemonError::Io {
            path: target.clone(),
            source,
        },
    )?;
    Ok(target)
}

pub fn remove_lockscreen_payload(socket_path: &Path) {
    let target = lockscreen_state_path(socket_path);
    let _ = fs::remove_file(target);
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_protocol::{
        CalendarEventItem, EventAccentTag, IsoDateString, NotificationUrgency, QuickNoteItem,
        QuickNoteKind, QuickNoteState, QuickNoteText, ReadStatus, StoredNotification,
    };

    #[test]
    fn public_payload_excludes_private_notifications_notes_and_calendar_entries()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut active = crate::state::default_state_for_tests()?;
        active.notifications.push(StoredNotification {
            id: 1,
            app_name: "Signal".to_owned(),
            summary: "TOP_SECRET_SENDER".to_owned(),
            body: "PRIVATE_OTP_CODE_998877".to_owned(),
            urgency: NotificationUrgency::Normal,
            timestamp_unix: 1_700_000_000,
            read: ReadStatus::Unread,
        });
        active.unread_notifications = 3;
        active.quick_notes.push(QuickNoteItem {
            id: 1,
            text: QuickNoteText::new("SECRET_NOTE_CONTENT")?,
            state: QuickNoteState::default(),
            body: "CONFIDENTIAL_BODY".to_owned(),
            kind: QuickNoteKind::Note,
            date: None,
            pinned: true,
            updated_at: 1_700_000_000,
        });
        active.calendar_events.push(CalendarEventItem {
            id: 1,
            date: IsoDateString::new("2026-12-20")?,
            title: QuickNoteText::new("PRIVATE_MEDICAL_APPT")?,
            time: Some("09:00".to_owned()),
            done: false,
            accent_tag: EventAccentTag::Primary,
        });

        let payload = build_public_lockscreen_payload(&active, 2_000);
        let serialized = serde_json::to_string(&payload)?;

        assert_eq!(payload.unread_notifications, 3);
        assert_eq!(payload.backoff_remaining_ms, 2_000);
        assert!(!serialized.contains("TOP_SECRET_SENDER"));
        assert!(!serialized.contains("PRIVATE_OTP_CODE_998877"));
        assert!(!serialized.contains("SECRET_NOTE_CONTENT"));
        assert!(!serialized.contains("CONFIDENTIAL_BODY"));
        assert!(!serialized.contains("PRIVATE_MEDICAL_APPT"));
        Ok(())
    }

    #[test]
    fn public_payload_includes_sanitized_avatar_and_x11_i3lock_plan_stays_clean()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut active = crate::state::default_state_for_tests()?;
        active.user_profile.display_name = "Alice Dev".to_owned();
        active.user_profile.avatar_path = Some("/tmp/profile/avatar.webp".to_owned());
        active.user_profile.avatar_static_path = Some("/tmp/profile/avatar_static.png".to_owned());
        active.user_profile.avatar_is_animated = true;
        active.user_profile.avatar_ring_style = aether_protocol::AvatarRingStyle::GlassRing;
        active.user_profile.show_avatar_on_lockscreen = true;

        let payload = build_public_lockscreen_payload(&active, 0);
        let serialized = serde_json::to_string(&payload)?;
        assert_eq!(payload.display_name, "Alice Dev");
        assert!(payload.avatar_is_animated);
        assert!(payload.show_avatar_on_lockscreen);
        assert!(!serialized.contains("reauth_token"));
        assert!(!serialized.contains("current_password"));

        let x11_plan = super::super::build_i3lock_color_plan(
            &super::super::I3LockColorPalette::default(),
            None,
        )?;
        assert_eq!(x11_plan.program, super::super::I3LOCK_COLOR_BIN);
        assert!(!x11_plan.args.iter().any(|arg| arg.contains("avatar.webp")));
        Ok(())
    }
}
