use std::future::Future;
use std::pin::Pin;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use aether_protocol::{AuthFactorKind, AuthFactorsState};
use tokio::process::Command;
use tokio::sync::{Mutex, Notify};
use tokio::task::JoinSet;
use tokio::time::timeout;
use tracing::{info, warn};

use super::security::{AuthBackoffGuard, PamSecretBuffer};

pub const BIOMETRIC_PROBE_TIMEOUT: Duration = Duration::from_millis(800);
pub const BIOMETRIC_AUTH_TIMEOUT: Duration = Duration::from_secs(30);
pub const AUTH_CANCEL_GRACE: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthOutcome {
    Success(AuthFactorKind),
    Failed(AuthFactorKind),
    Unavailable(AuthFactorKind),
    Cancelled(AuthFactorKind),
    TimedOut(AuthFactorKind),
}

impl AuthOutcome {
    #[must_use]
    pub const fn kind(self) -> AuthFactorKind {
        match self {
            Self::Success(k)
            | Self::Failed(k)
            | Self::Unavailable(k)
            | Self::Cancelled(k)
            | Self::TimedOut(k) => k,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AuthCancelSignal {
    cancelled: Arc<AtomicBool>,
    notify: Arc<Notify>,
}

impl Default for AuthCancelSignal {
    fn default() -> Self {
        Self::new()
    }
}

impl AuthCancelSignal {
    #[must_use]
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
            notify: Arc::new(Notify::new()),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.notify.notify_waiters();
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub async fn cancelled(&self) {
        if self.is_cancelled() {
            return;
        }
        let notified = self.notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        if self.is_cancelled() {
            return;
        }
        notified.await;
    }
}

pub type AuthBoolFuture<'a> = Pin<Box<dyn Future<Output = bool> + Send + 'a>>;
pub type AuthOutcomeFuture<'a> = Pin<Box<dyn Future<Output = AuthOutcome> + Send + 'a>>;

pub trait AuthFactorProvider: Send + Sync {
    fn kind(&self) -> AuthFactorKind;

    fn is_available(&self) -> AuthBoolFuture<'_>;

    fn authenticate(
        &self,
        secret: Option<Arc<Mutex<PamSecretBuffer>>>,
        cancel: AuthCancelSignal,
    ) -> AuthOutcomeFuture<'_>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParallelAuthResult {
    pub winner: Option<AuthFactorKind>,
    pub attempted_factors: Vec<AuthFactorKind>,
    pub failed_factors: Vec<AuthFactorKind>,
    pub cancelled_other_factors: bool,
    pub backoff_delay: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelAuthError {
    BackoffActive { remaining_ms: u64 },
}

pub async fn run_parallel_auth(
    providers: Vec<Arc<dyn AuthFactorProvider>>,
    secret: Option<PamSecretBuffer>,
    backoff: &Arc<Mutex<AuthBackoffGuard>>,
) -> Result<ParallelAuthResult, ParallelAuthError> {
    let remaining_ms = backoff.lock().await.remaining_cooldown_ms();
    if remaining_ms > 0 {
        return Err(ParallelAuthError::BackoffActive { remaining_ms });
    }

    let secret_slot = secret.map(|buf| Arc::new(Mutex::new(buf)));
    let cancel = AuthCancelSignal::new();

    let mut available_providers = Vec::with_capacity(providers.len());
    for provider in providers {
        let probe = timeout(BIOMETRIC_PROBE_TIMEOUT, provider.is_available()).await;
        if matches!(probe, Ok(true)) {
            available_providers.push(provider);
        }
    }

    let attempted_factors: Vec<AuthFactorKind> =
        available_providers.iter().map(|p| p.kind()).collect();

    if available_providers.is_empty() {
        wipe_secret_slot(secret_slot.as_ref()).await;
        let delay = backoff.lock().await.record_failure();
        return Ok(ParallelAuthResult {
            winner: None,
            attempted_factors,
            failed_factors: Vec::new(),
            cancelled_other_factors: false,
            backoff_delay: delay,
        });
    }

    let mut join_set = JoinSet::new();
    for provider in available_providers {
        let provider_secret = secret_slot.clone();
        let provider_cancel = cancel.clone();
        join_set.spawn(async move {
            let kind = provider.kind();
            let fut = provider.authenticate(provider_secret, provider_cancel.clone());
            match timeout(BIOMETRIC_AUTH_TIMEOUT, fut).await {
                Ok(outcome) => outcome,
                Err(_) => AuthOutcome::TimedOut(kind),
            }
        });
    }

    let mut winner = None;
    let mut failed_factors = Vec::new();
    let mut cancelled_other_factors = false;

    while let Some(joined) = join_set.join_next().await {
        let Ok(outcome) = joined else {
            continue;
        };
        match outcome {
            AuthOutcome::Success(kind) => {
                winner = Some(kind);
                if !join_set.is_empty() {
                    cancelled_other_factors = true;
                }
                cancel.cancel();
                let _ = timeout(AUTH_CANCEL_GRACE, async {
                    while join_set.join_next().await.is_some() {}
                })
                .await;
                if !join_set.is_empty() {
                    join_set.abort_all();
                    while join_set.join_next().await.is_some() {}
                }
                break;
            }
            AuthOutcome::Failed(kind) | AuthOutcome::TimedOut(kind) => {
                warn!(factor = ?kind, outcome = ?outcome, "auth factor did not unlock");
                failed_factors.push(kind);
            }
            AuthOutcome::Unavailable(_) | AuthOutcome::Cancelled(_) => {}
        }
    }

    wipe_secret_slot(secret_slot.as_ref()).await;

    let backoff_delay = if let Some(kind) = winner {
        backoff.lock().await.reset();
        info!(factor = ?kind, cancelled_other_factors, "parallel auth succeeded");
        Duration::ZERO
    } else {
        let delay = backoff.lock().await.record_failure();
        warn!(
            failed = ?failed_factors,
            backoff_ms = delay.as_millis(),
            "parallel auth failed across active factors"
        );
        delay
    };

    Ok(ParallelAuthResult {
        winner,
        attempted_factors,
        failed_factors,
        cancelled_other_factors,
        backoff_delay,
    })
}

async fn wipe_secret_slot(slot: Option<&Arc<Mutex<PamSecretBuffer>>>) {
    if let Some(arc) = slot {
        arc.lock().await.wipe();
    }
}

#[must_use]
pub fn fprintd_list_has_enrolled_fingers(output: &str) -> bool {
    let lower = output.to_ascii_lowercase();
    if lower.contains("has no fingers enrolled") || lower.contains("no devices available") {
        return false;
    }
    output
        .lines()
        .any(|line| line.trim_start().starts_with("- #"))
}

#[must_use]
pub fn fido2_token_list_has_device(output: &str) -> bool {
    output.lines().any(|line| !line.trim().is_empty())
}

pub async fn probe_fprintd_available() -> bool {
    let Ok(user) = std::env::var("USER") else {
        return false;
    };
    if user.trim().is_empty() {
        return false;
    }
    let mut cmd = Command::new("fprintd-list");
    cmd.arg(user)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let Ok(Ok(output)) = timeout(BIOMETRIC_PROBE_TIMEOUT, cmd.output()).await else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    fprintd_list_has_enrolled_fingers(&stdout)
}

pub async fn probe_fido2_available() -> bool {
    let mut cmd = Command::new("fido2-token");
    cmd.arg("-L")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let Ok(Ok(output)) = timeout(BIOMETRIC_PROBE_TIMEOUT, cmd.output()).await else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    fido2_token_list_has_device(&stdout)
}

pub async fn detect_auth_factors_state() -> AuthFactorsState {
    let (fp, fido) = tokio::join!(probe_fprintd_available(), probe_fido2_available());
    AuthFactorsState {
        password: true,
        fingerprint_available: fp,
        fido2_available: fido,
        active_auth_provider: Some(AuthFactorKind::Password),
        last_auth_hint: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    struct MockProvider {
        kind: AuthFactorKind,
        available: bool,
        delay: Duration,
        succeeds: bool,
        was_cancelled: Arc<AtomicBool>,
    }

    impl AuthFactorProvider for MockProvider {
        fn kind(&self) -> AuthFactorKind {
            self.kind
        }

        fn is_available(&self) -> AuthBoolFuture<'_> {
            let av = self.available;
            Box::pin(async move { av })
        }

        fn authenticate(
            &self,
            _secret: Option<Arc<Mutex<PamSecretBuffer>>>,
            cancel: AuthCancelSignal,
        ) -> AuthOutcomeFuture<'_> {
            let kind = self.kind;
            let delay = self.delay;
            let succeeds = self.succeeds;
            let flag = Arc::clone(&self.was_cancelled);
            Box::pin(async move {
                tokio::select! {
                    () = tokio::time::sleep(delay) => {
                        if succeeds {
                            AuthOutcome::Success(kind)
                        } else {
                            AuthOutcome::Failed(kind)
                        }
                    }
                    () = cancel.cancelled() => {
                        flag.store(true, Ordering::SeqCst);
                        AuthOutcome::Cancelled(kind)
                    }
                }
            })
        }
    }

    fn mock(
        kind: AuthFactorKind,
        available: bool,
        delay_ms: u64,
        succeeds: bool,
    ) -> (Arc<dyn AuthFactorProvider>, Arc<AtomicBool>) {
        let cancelled = Arc::new(AtomicBool::new(false));
        let p = Arc::new(MockProvider {
            kind,
            available,
            delay: Duration::from_millis(delay_ms),
            succeeds,
            was_cancelled: Arc::clone(&cancelled),
        });
        (p, cancelled)
    }

    #[tokio::test]
    async fn password_wins_race_and_cancels_biometrics() -> Result<(), ParallelAuthError> {
        let (pw, _) = mock(AuthFactorKind::Password, true, 10, true);
        let (fp, fp_cancel) = mock(AuthFactorKind::Fingerprint, true, 5_000, true);
        let (fido, fido_cancel) = mock(AuthFactorKind::Fido2, true, 5_000, true);
        let backoff = Arc::new(Mutex::new(AuthBackoffGuard::new()));
        let start = Instant::now();

        let ok = run_parallel_auth(
            vec![pw, fp, fido],
            Some(PamSecretBuffer::new("secret".to_owned())),
            &backoff,
        )
        .await?;
        assert!(start.elapsed() < Duration::from_millis(500));
        assert_eq!(ok.winner, Some(AuthFactorKind::Password));
        assert!(ok.cancelled_other_factors);
        assert!(fp_cancel.load(Ordering::SeqCst) || fido_cancel.load(Ordering::SeqCst));
        Ok(())
    }

    #[tokio::test]
    async fn fingerprint_wins_race_and_cancels_password_and_fido2() -> Result<(), ParallelAuthError>
    {
        let (pw, pw_cancel) = mock(AuthFactorKind::Password, true, 5_000, true);
        let (fp, _) = mock(AuthFactorKind::Fingerprint, true, 10, true);
        let (fido, fido_cancel) = mock(AuthFactorKind::Fido2, true, 5_000, true);
        let backoff = Arc::new(Mutex::new(AuthBackoffGuard::new()));

        let res = run_parallel_auth(vec![pw, fp, fido], None, &backoff).await?;
        assert_eq!(res.winner, Some(AuthFactorKind::Fingerprint));
        assert!(res.cancelled_other_factors);
        assert!(pw_cancel.load(Ordering::SeqCst) || fido_cancel.load(Ordering::SeqCst));
        Ok(())
    }

    #[tokio::test]
    async fn fido2_wins_race_and_cancels_others() -> Result<(), ParallelAuthError> {
        let (pw, _) = mock(AuthFactorKind::Password, true, 5_000, true);
        let (fp, _) = mock(AuthFactorKind::Fingerprint, true, 5_000, true);
        let (fido, _) = mock(AuthFactorKind::Fido2, true, 10, true);
        let backoff = Arc::new(Mutex::new(AuthBackoffGuard::new()));

        let res = run_parallel_auth(vec![pw, fp, fido], None, &backoff).await?;
        assert_eq!(res.winner, Some(AuthFactorKind::Fido2));
        assert!(res.cancelled_other_factors);
        Ok(())
    }

    #[tokio::test]
    async fn biometric_failures_do_not_block_password_fallback() -> Result<(), ParallelAuthError> {
        let (pw, _) = mock(AuthFactorKind::Password, true, 40, true);
        let (fp, _) = mock(AuthFactorKind::Fingerprint, true, 5, false);
        let (fido, _) = mock(AuthFactorKind::Fido2, true, 8, false);
        let backoff = Arc::new(Mutex::new(AuthBackoffGuard::new()));

        let res = run_parallel_auth(vec![pw, fp, fido], None, &backoff).await?;
        assert_eq!(res.winner, Some(AuthFactorKind::Password));
        assert_eq!(res.failed_factors.len(), 2);
        assert_eq!(res.backoff_delay, Duration::ZERO);
        Ok(())
    }

    #[tokio::test]
    async fn unavailable_biometrics_degrade_cleanly_to_password_only()
    -> Result<(), ParallelAuthError> {
        let (pw, _) = mock(AuthFactorKind::Password, true, 5, true);
        let (fp, _) = mock(AuthFactorKind::Fingerprint, false, 5, false);
        let (fido, _) = mock(AuthFactorKind::Fido2, false, 5, false);
        let backoff = Arc::new(Mutex::new(AuthBackoffGuard::new()));

        let res = run_parallel_auth(vec![pw, fp, fido], None, &backoff).await?;
        assert_eq!(res.winner, Some(AuthFactorKind::Password));
        assert_eq!(res.attempted_factors, vec![AuthFactorKind::Password]);
        assert!(res.failed_factors.is_empty());
        assert!(!res.cancelled_other_factors);
        Ok(())
    }

    #[tokio::test]
    async fn backoff_guard_stays_intact_on_failure_and_blocks_until_reset() {
        let (pw1, _) = mock(AuthFactorKind::Password, true, 5, false);
        let (pw2, _) = mock(AuthFactorKind::Password, true, 5, false);
        let (pw3, _) = mock(AuthFactorKind::Password, true, 5, false);
        let (pw4, _) = mock(AuthFactorKind::Password, true, 5, true);
        let backoff = Arc::new(Mutex::new(AuthBackoffGuard::new()));

        let r1 = run_parallel_auth(vec![pw1], None, &backoff).await;
        assert!(matches!(r1, Ok(r) if r.winner.is_none() && r.backoff_delay == Duration::ZERO));
        let r2 = run_parallel_auth(vec![pw2], None, &backoff).await;
        assert!(matches!(r2, Ok(r) if r.winner.is_none() && r.backoff_delay == Duration::ZERO));
        let r3 = run_parallel_auth(vec![pw3], None, &backoff).await;
        assert!(
            matches!(r3, Ok(r) if r.winner.is_none() && r.backoff_delay == Duration::from_secs(2))
        );

        let blocked = run_parallel_auth(vec![pw4], None, &backoff).await;
        assert!(matches!(
            blocked,
            Err(ParallelAuthError::BackoffActive { remaining_ms }) if remaining_ms > 0
        ));

        backoff.lock().await.reset();
        let (pw_ok, _) = mock(AuthFactorKind::Password, true, 5, true);
        let after_reset = run_parallel_auth(vec![pw_ok], None, &backoff).await;
        assert!(matches!(
            after_reset,
            Ok(r) if r.winner == Some(AuthFactorKind::Password)
        ));
    }

    #[test]
    fn parses_fprintd_and_fido2_probe_outputs() {
        assert!(!fprintd_list_has_enrolled_fingers(
            "found 1 devices\nUser alice has no fingers enrolled for Goodix."
        ));
        assert!(!fprintd_list_has_enrolled_fingers("No devices available"));
        assert!(fprintd_list_has_enrolled_fingers(
            "found 1 devices\nFingerprints for user alice on Goodix:\n - #0: right-index-finger"
        ));
        assert!(!fido2_token_list_has_device("\n  \n"));
        assert!(fido2_token_list_has_device(
            "/dev/hidraw3: vendor=0x1050, product=0x0407 (Yubico YubiKey)"
        ));
    }
}
