use std::fmt;
use std::time::{Duration, Instant};

use zeroize::{Zeroize, Zeroizing};

pub const BACKOFF_SCHEDULE_SECS: [u64; 6] = [0, 0, 2, 5, 10, 30];

pub struct PamSecretBuffer(Zeroizing<Vec<u8>>);

impl PamSecretBuffer {
    #[must_use]
    pub fn new(mut secret: String) -> Self {
        let bytes = secret.as_bytes().to_vec();
        secret.zeroize();
        Self(Zeroizing::new(bytes))
    }

    #[must_use]
    pub fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(Zeroizing::new(bytes))
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_slice()
    }

    pub fn wipe(&mut self) {
        self.0.zeroize();
        self.0.clear();
    }

    pub fn consume_with<F, R>(mut self, f: F) -> R
    where
        F: FnOnce(&[u8]) -> R,
    {
        let outcome = f(self.as_bytes());
        self.wipe();
        outcome
    }
}

impl fmt::Debug for PamSecretBuffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PamSecretBuffer([REDACTED])")
    }
}

#[derive(Debug, Default)]
pub struct AuthBackoffGuard {
    consecutive_failures: u32,
    locked_until: Option<Instant>,
}

impl AuthBackoffGuard {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            consecutive_failures: 0,
            locked_until: None,
        }
    }

    #[must_use]
    pub const fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }

    #[must_use]
    pub const fn cooldown_for_failure_count(failures: u32) -> Duration {
        if failures == 0 {
            return Duration::ZERO;
        }
        let idx = (failures as usize).saturating_sub(1);
        let capped = if idx >= BACKOFF_SCHEDULE_SECS.len() {
            BACKOFF_SCHEDULE_SECS.len() - 1
        } else {
            idx
        };
        Duration::from_secs(BACKOFF_SCHEDULE_SECS[capped])
    }

    pub fn record_failure(&mut self) -> Duration {
        self.record_failure_at(Instant::now())
    }

    pub fn record_failure_at(&mut self, now: Instant) -> Duration {
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        let delay = Self::cooldown_for_failure_count(self.consecutive_failures);
        self.locked_until = if delay.is_zero() {
            None
        } else {
            now.checked_add(delay)
        };
        delay
    }

    #[must_use]
    pub fn remaining_cooldown_at(&self, now: Instant) -> Duration {
        self.locked_until
            .and_then(|until| until.checked_duration_since(now))
            .unwrap_or(Duration::ZERO)
    }

    #[must_use]
    pub fn remaining_cooldown_ms(&self) -> u64 {
        let ms = self.remaining_cooldown_at(Instant::now()).as_millis();
        u64::try_from(ms).unwrap_or(u64::MAX)
    }

    pub async fn wait_until_ready(&self) {
        if let Some(until) = self.locked_until {
            let now = Instant::now();
            if until > now {
                tokio::time::sleep_until(tokio::time::Instant::from_std(until)).await;
            }
        }
    }

    pub fn reset(&mut self) {
        self.consecutive_failures = 0;
        self.locked_until = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pam_secret_buffer_redacts_debug_and_wipes_bytes() {
        let mut secret = PamSecretBuffer::new("s3cr3t-passphrase".to_owned());
        let debug_repr = format!("{secret:?}");
        assert!(!debug_repr.contains("s3cr3t"));
        assert_eq!(debug_repr, "PamSecretBuffer([REDACTED])");
        assert_eq!(secret.len(), 17);
        secret.wipe();
        assert!(secret.is_empty());
        assert!(secret.as_bytes().is_empty());
    }

    #[test]
    fn pam_secret_buffer_consume_with_passes_bytes_and_drops_cleanly() {
        let secret = PamSecretBuffer::new("verify-me".to_owned());
        let matched = secret.consume_with(|bytes| bytes == b"verify-me");
        assert!(matched);
    }

    #[test]
    fn backoff_guard_progresses_caps_at_30s_and_resets_on_success() {
        let mut guard = AuthBackoffGuard::new();
        let t0 = Instant::now();

        let observed: Vec<u64> = (0..7)
            .map(|_| guard.record_failure_at(t0).as_secs())
            .collect();
        assert_eq!(observed, vec![0, 0, 2, 5, 10, 30, 30]);
        assert_eq!(guard.consecutive_failures(), 7);
        assert_eq!(guard.remaining_cooldown_at(t0), Duration::from_secs(30));

        guard.reset();
        assert_eq!(guard.consecutive_failures(), 0);
        assert_eq!(guard.remaining_cooldown_at(t0), Duration::ZERO);
    }

    #[tokio::test]
    async fn backoff_guard_async_wait_completes_cleanly() {
        let mut guard = AuthBackoffGuard::new();
        guard.locked_until = Instant::now().checked_add(Duration::from_millis(15));
        let started = Instant::now();
        guard.wait_until_ready().await;
        assert!(started.elapsed() >= Duration::from_millis(10));
    }
}
