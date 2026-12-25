use std::fs;
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::process::Stdio;
use std::time::{Duration, Instant};

use aether_protocol::{LockscreenGraceProximityConfig, LockscreenGraceState, ProximityDeviceKind};
use tokio::process::Command;
use tokio::time::timeout;

use super::security::{AuthBackoffGuard, PamSecretBuffer};

pub const PROXIMITY_PROBE_TIMEOUT: Duration = Duration::from_millis(800);
pub const DEFAULT_USB_SYSFS_ROOT: &str = "/sys/bus/usb/devices";

pub type ProximityProbeFuture<'a> = Pin<Box<dyn Future<Output = bool> + Send + 'a>>;

pub trait ProximityPresenceProbe: Send + Sync {
    fn is_device_present<'a>(
        &'a self,
        kind: ProximityDeviceKind,
        device_id: &'a str,
    ) -> ProximityProbeFuture<'a>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemProximityProbe;

impl ProximityPresenceProbe for SystemProximityProbe {
    fn is_device_present<'a>(
        &'a self,
        kind: ProximityDeviceKind,
        device_id: &'a str,
    ) -> ProximityProbeFuture<'a> {
        Box::pin(async move {
            match kind {
                ProximityDeviceKind::Bluetooth => probe_bluetooth_connected(device_id).await,
                ProximityDeviceKind::UsbToken => {
                    usb_sysfs_contains_device(Path::new(DEFAULT_USB_SYSFS_ROOT), device_id)
                }
            }
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProximityLockAction {
    StayUnlocked,
    TriggerLock,
    IgnoredDisabled,
}

#[derive(Debug, Clone)]
pub struct GraceWindowTracker {
    locked_at: Instant,
    grace_duration: Duration,
    enabled: bool,
}

impl GraceWindowTracker {
    #[must_use]
    pub fn start(config: &LockscreenGraceProximityConfig, locked_at: Instant) -> Self {
        let secs = u64::from(config.clamped_grace_secs());
        Self {
            locked_at,
            grace_duration: if config.grace_enabled {
                Duration::from_secs(secs)
            } else {
                Duration::ZERO
            },
            enabled: config.grace_enabled,
        }
    }

    #[must_use]
    pub fn remaining_grace_ms(&self, now: Instant) -> u64 {
        if !self.enabled {
            return 0;
        }
        let elapsed = now.saturating_duration_since(self.locked_at);
        let remaining = self.grace_duration.saturating_sub(elapsed);
        u64::try_from(remaining.as_millis()).unwrap_or(u64::MAX)
    }

    #[must_use]
    pub fn can_unlock_without_password(&self, now: Instant, backoff: &AuthBackoffGuard) -> bool {
        if !self.enabled {
            return false;
        }
        if backoff.remaining_cooldown_ms() > 0 {
            return false;
        }
        self.remaining_grace_ms(now) > 0
    }

    #[must_use]
    pub fn snapshot_state(
        &self,
        now: Instant,
        backoff: &AuthBackoffGuard,
        proximity_device_present: bool,
    ) -> LockscreenGraceState {
        let active = self.can_unlock_without_password(now, backoff);
        LockscreenGraceState {
            grace_active: active,
            grace_remaining_ms: if active {
                self.remaining_grace_ms(now)
            } else {
                0
            },
            proximity_device_present,
        }
    }
}

#[must_use]
pub fn evaluate_grace_unlock_with_secret_cleanup(
    tracker: &GraceWindowTracker,
    now: Instant,
    secret: Option<PamSecretBuffer>,
    backoff: &AuthBackoffGuard,
) -> bool {
    if let Some(mut buf) = secret {
        buf.wipe();
    }
    tracker.can_unlock_without_password(now, backoff)
}

pub async fn evaluate_proximity_transition(
    config: &LockscreenGraceProximityConfig,
    probe: &dyn ProximityPresenceProbe,
    was_present: bool,
) -> (ProximityLockAction, bool) {
    if !config.proximity_enabled {
        return (ProximityLockAction::IgnoredDisabled, false);
    }
    let Some(device_id) = config
        .trusted_device_id
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty())
    else {
        return (ProximityLockAction::IgnoredDisabled, false);
    };

    let present = matches!(
        timeout(
            PROXIMITY_PROBE_TIMEOUT,
            probe.is_device_present(config.proximity_kind, device_id),
        )
        .await,
        Ok(true)
    );

    if was_present && !present {
        (ProximityLockAction::TriggerLock, false)
    } else {
        (ProximityLockAction::StayUnlocked, present)
    }
}

#[must_use]
pub fn is_valid_bt_mac(raw: &str) -> bool {
    let bytes = raw.as_bytes();
    if bytes.len() != 17 {
        return false;
    }
    for (idx, &b) in bytes.iter().enumerate() {
        if idx % 3 == 2 {
            if b != b':' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

#[must_use]
pub fn parse_bluetoothctl_connected(output: &str) -> bool {
    output.lines().any(|line| {
        line.trim()
            .strip_prefix("Connected:")
            .is_some_and(|val| val.trim().eq_ignore_ascii_case("yes"))
    })
}

pub async fn probe_bluetooth_connected(mac: &str) -> bool {
    if !is_valid_bt_mac(mac) {
        return false;
    }
    let mut cmd = Command::new("bluetoothctl");
    cmd.args(["info", mac])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let Ok(Ok(output)) = timeout(PROXIMITY_PROBE_TIMEOUT, cmd.output()).await else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    parse_bluetoothctl_connected(&text)
}

#[must_use]
pub fn usb_sysfs_contains_device(usb_root: &Path, vid_pid: &str) -> bool {
    let Some((raw_vid, raw_pid)) = vid_pid.trim().split_once(':') else {
        return false;
    };
    let target_vid = raw_vid.trim().to_ascii_lowercase();
    let target_pid = raw_pid.trim().to_ascii_lowercase();
    if target_vid.len() != 4
        || target_pid.len() != 4
        || !target_vid.bytes().all(|b| b.is_ascii_hexdigit())
        || !target_pid.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return false;
    }

    let Ok(entries) = fs::read_dir(usb_root) else {
        return false;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        let Ok(vid) = fs::read_to_string(dir.join("idVendor")) else {
            continue;
        };
        let Ok(pid) = fs::read_to_string(dir.join("idProduct")) else {
            continue;
        };
        if vid.trim().eq_ignore_ascii_case(&target_vid)
            && pid.trim().eq_ignore_ascii_case(&target_pid)
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use aether_protocol::{
        LOCKSCREEN_GRACE_DEFAULT_SECS, LOCKSCREEN_GRACE_MAX_SECS, LOCKSCREEN_GRACE_MIN_SECS,
    };

    use super::*;

    struct MockProbe {
        present: Arc<AtomicBool>,
        delay: Duration,
    }

    impl ProximityPresenceProbe for MockProbe {
        fn is_device_present<'a>(
            &'a self,
            _kind: ProximityDeviceKind,
            _device_id: &'a str,
        ) -> ProximityProbeFuture<'a> {
            let flag = Arc::clone(&self.present);
            let delay = self.delay;
            Box::pin(async move {
                if !delay.is_zero() {
                    tokio::time::sleep(delay).await;
                }
                flag.load(Ordering::SeqCst)
            })
        }
    }

    #[test]
    fn config_defaults_and_clamps_grace_period_to_3_through_10_secs()
    -> Result<(), serde_json::Error> {
        let empty: LockscreenGraceProximityConfig = serde_json::from_str("{}")?;
        assert!(!empty.grace_enabled);
        assert_eq!(empty.grace_secs, LOCKSCREEN_GRACE_DEFAULT_SECS);
        assert!(!empty.proximity_enabled);
        assert_eq!(empty.clamped_grace_secs(), LOCKSCREEN_GRACE_DEFAULT_SECS);

        let too_low = LockscreenGraceProximityConfig {
            grace_secs: 1,
            ..Default::default()
        };
        assert_eq!(too_low.clamped_grace_secs(), LOCKSCREEN_GRACE_MIN_SECS);

        let too_high = LockscreenGraceProximityConfig {
            grace_secs: 45,
            ..Default::default()
        };
        assert_eq!(too_high.clamped_grace_secs(), LOCKSCREEN_GRACE_MAX_SECS);
        Ok(())
    }

    #[test]
    fn grace_window_respects_expiry_and_never_bypasses_backoff() {
        let cfg = LockscreenGraceProximityConfig {
            grace_enabled: true,
            grace_secs: 5,
            ..Default::default()
        };
        let t0 = Instant::now();
        let tracker = GraceWindowTracker::start(&cfg, t0);
        let mut backoff = AuthBackoffGuard::new();

        let within = t0 + Duration::from_secs(2);
        assert!(evaluate_grace_unlock_with_secret_cleanup(
            &tracker,
            within,
            Some(PamSecretBuffer::new("transient".to_owned())),
            &backoff,
        ));
        let snap = tracker.snapshot_state(within, &backoff, true);
        assert!(snap.grace_active);
        assert!(snap.grace_remaining_ms >= 2_500);

        let expired = t0 + Duration::from_secs(6);
        assert!(!tracker.can_unlock_without_password(expired, &backoff));

        let _ = backoff.record_failure();
        let _ = backoff.record_failure();
        let delay = backoff.record_failure();
        assert!(delay > Duration::ZERO);
        assert!(!tracker.can_unlock_without_password(within, &backoff));
    }

    #[tokio::test]
    async fn proximity_detector_triggers_lock_on_departure_and_handles_disabled() {
        let present = Arc::new(AtomicBool::new(true));
        let probe = MockProbe {
            present: Arc::clone(&present),
            delay: Duration::ZERO,
        };
        let cfg = LockscreenGraceProximityConfig {
            proximity_enabled: true,
            proximity_kind: ProximityDeviceKind::Bluetooth,
            trusted_device_id: Some("AA:BB:CC:DD:EE:FF".to_owned()),
            ..Default::default()
        };

        let (action1, state1) = evaluate_proximity_transition(&cfg, &probe, false).await;
        assert_eq!(action1, ProximityLockAction::StayUnlocked);
        assert!(state1);

        present.store(false, Ordering::SeqCst);
        let (action2, state2) = evaluate_proximity_transition(&cfg, &probe, state1).await;
        assert_eq!(action2, ProximityLockAction::TriggerLock);
        assert!(!state2);

        let disabled = LockscreenGraceProximityConfig::default();
        let (action3, _) = evaluate_proximity_transition(&disabled, &probe, true).await;
        assert_eq!(action3, ProximityLockAction::IgnoredDisabled);
    }

    #[test]
    fn parses_bluetoothctl_and_temp_usb_sysfs_tokens() -> Result<(), Box<dyn std::error::Error>> {
        assert!(is_valid_bt_mac("AA:BB:CC:DD:EE:FF"));
        assert!(!is_valid_bt_mac("not-a-mac"));
        assert!(parse_bluetoothctl_connected(
            "Device AA:BB\n\tConnected: yes\n"
        ));
        assert!(!parse_bluetoothctl_connected(
            "Device AA:BB\n\tConnected: no\n"
        ));

        let tmp = tempfile::tempdir()?;
        let dev = tmp.path().join("1-2");
        fs::create_dir_all(&dev)?;
        fs::write(dev.join("idVendor"), "1050\n")?;
        fs::write(dev.join("idProduct"), "0407\n")?;

        assert!(usb_sysfs_contains_device(tmp.path(), "1050:0407"));
        assert!(!usb_sysfs_contains_device(tmp.path(), "1234:5678"));
        assert!(!usb_sysfs_contains_device(tmp.path(), "invalid"));
        Ok(())
    }
}
