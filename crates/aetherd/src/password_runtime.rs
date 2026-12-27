use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use aether_core::{constant_time_eq_str, validate_password_change};
use aether_protocol::{PasswordChangeStatus, RedactedSecret};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::Command as TokioCommand;
use tokio::time::timeout;
use zeroize::{Zeroize, Zeroizing};

use crate::lockscreen::PamSecretBuffer;

pub const REAUTH_TOKEN_TTL: Duration = Duration::from_secs(120);
pub const PASSWD_PTY_TIMEOUT: Duration = Duration::from_secs(15);
pub const PAM_VERIFY_TIMEOUT: Duration = Duration::from_secs(8);

const MAX_PTY_TRANSCRIPT_BYTES: usize = 8_192;
const PASSWD_FIXED_CANDIDATES: [&str; 3] =
    ["/run/wrappers/bin/passwd", "/usr/bin/passwd", "/bin/passwd"];
const UNIX_CHKPWD_CANDIDATES: [&str; 4] = [
    "/run/wrappers/bin/unix_chkpwd",
    "/usr/bin/unix_chkpwd",
    "/usr/sbin/unix_chkpwd",
    "/sbin/unix_chkpwd",
];
const SU_CANDIDATES: [&str; 3] = ["/run/wrappers/bin/su", "/usr/bin/su", "/bin/su"];

struct ReauthEntry {
    token: Zeroizing<String>,
    issued_at: Instant,
}

#[derive(Default)]
pub struct ReauthTokenStore {
    current: Option<ReauthEntry>,
}

impl ReauthTokenStore {
    #[must_use]
    pub const fn new() -> Self {
        Self { current: None }
    }

    pub fn issue(&mut self) -> Result<RedactedSecret, String> {
        self.issue_at(Instant::now())
    }

    pub fn issue_at(&mut self, now: Instant) -> Result<RedactedSecret, String> {
        let raw_token = generate_random_hex_token()?;
        let returned = RedactedSecret::new(raw_token.as_str());
        self.current = Some(ReauthEntry {
            token: raw_token,
            issued_at: now,
        });
        Ok(returned)
    }

    pub fn consume_if_valid(&mut self, candidate: &RedactedSecret) -> bool {
        self.consume_if_valid_at(candidate, Instant::now())
    }

    pub fn consume_if_valid_at(&mut self, candidate: &RedactedSecret, now: Instant) -> bool {
        let Some(entry) = self.current.take() else {
            return false;
        };
        let elapsed = now.saturating_duration_since(entry.issued_at);
        if elapsed > REAUTH_TOKEN_TTL {
            return false;
        }
        if candidate.is_empty() {
            return false;
        }
        constant_time_eq_str(entry.token.as_str(), candidate.as_str())
    }

    pub fn clear(&mut self) {
        self.current = None;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PamVerifyOutcome {
    Authenticated,
    InvalidPassword,
    BackendUnavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PasswdPromptKind {
    Current,
    New,
    ConfirmNew,
}

#[must_use]
pub fn resolve_passwd_binary_with(
    fixed_candidates: &[PathBuf],
    path_dirs: &[PathBuf],
) -> Option<PathBuf> {
    for candidate in fixed_candidates {
        if is_executable_file(candidate) {
            return Some(candidate.clone());
        }
    }
    for dir in path_dirs {
        let candidate = dir.join("passwd");
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

#[must_use]
pub fn resolve_passwd_binary() -> Option<PathBuf> {
    let fixed: Vec<PathBuf> = PASSWD_FIXED_CANDIDATES.iter().map(PathBuf::from).collect();
    resolve_passwd_binary_with(&fixed, &env_path_dirs())
}

#[must_use]
pub fn resolve_unix_chkpwd_binary() -> Option<PathBuf> {
    let fixed: Vec<PathBuf> = UNIX_CHKPWD_CANDIDATES.iter().map(PathBuf::from).collect();
    resolve_named_binary_with(&fixed, &env_path_dirs(), "unix_chkpwd")
}

#[must_use]
pub fn resolve_su_binary() -> Option<PathBuf> {
    let fixed: Vec<PathBuf> = SU_CANDIDATES.iter().map(PathBuf::from).collect();
    resolve_named_binary_with(&fixed, &env_path_dirs(), "su")
}

pub async fn verify_user_password_pam(username: &str, secret: PamSecretBuffer) -> PamVerifyOutcome {
    if secret.is_empty() {
        return PamVerifyOutcome::InvalidPassword;
    }
    if let Some(chkpwd_bin) = resolve_unix_chkpwd_binary() {
        let outcome = verify_via_unix_chkpwd(&chkpwd_bin, username, &secret).await;
        if outcome != PamVerifyOutcome::BackendUnavailable {
            return outcome;
        }
    }
    if let Some(su_bin) = resolve_su_binary() {
        return verify_via_su_pty(&su_bin, username, &secret).await;
    }
    PamVerifyOutcome::BackendUnavailable
}

pub async fn execute_password_change(
    binary: &Path,
    username: &str,
    current_password: &Zeroizing<String>,
    new_password: &Zeroizing<String>,
    confirm_password: &Zeroizing<String>,
    timeout_duration: Duration,
) -> PasswordChangeStatus {
    if let Err(rejection) = validate_password_change(
        username,
        current_password.as_str(),
        new_password.as_str(),
        confirm_password.as_str(),
    ) {
        return PasswordChangeStatus::PolicyRejected {
            reason: rejection.code().to_owned(),
        };
    }
    run_passwd_pty(binary, current_password, new_password, timeout_duration).await
}

pub async fn run_passwd_pty(
    binary: &Path,
    current_password: &Zeroizing<String>,
    new_password: &Zeroizing<String>,
    timeout_duration: Duration,
) -> PasswordChangeStatus {
    if !is_executable_file(binary) {
        return PasswordChangeStatus::BackendUnavailable;
    }
    let Ok((mut pty, pts)) = pty_process::open() else {
        return PasswordChangeStatus::BackendUnavailable;
    };
    let _ = pty.resize(pty_process::Size::new(24, 80));

    let cmd = pty_process::Command::new(binary)
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .env("TERM", "dumb")
        .kill_on_drop(true);
    let Ok(mut child) = cmd.spawn(pts) else {
        return PasswordChangeStatus::BackendUnavailable;
    };

    let interaction = interact_passwd_pty(&mut pty, &mut child, current_password, new_password);
    match timeout(timeout_duration, interaction).await {
        Ok(status) => status,
        Err(_) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            PasswordChangeStatus::BackendError {
                message: "password_change_timeout".to_owned(),
            }
        }
    }
}

async fn interact_passwd_pty(
    pty: &mut pty_process::Pty,
    child: &mut tokio::process::Child,
    current_password: &Zeroizing<String>,
    new_password: &Zeroizing<String>,
) -> PasswordChangeStatus {
    let mut transcript = Zeroizing::new(String::new());
    let mut cursor = 0usize;
    let mut sent_current = false;
    let mut sent_new = false;
    let mut sent_confirm = false;
    let mut buf = Zeroizing::new(vec![0u8; 512]);
    let mut abort_early = false;

    loop {
        match pty.read(&mut buf[..]).await {
            Ok(0) => break,
            Ok(n) => {
                let chunk = String::from_utf8_lossy(&buf[..n]);
                append_bounded(&mut transcript, &chunk);
                let tail = transcript.get(cursor..).unwrap_or("");
                let tail_lower = tail.to_ascii_lowercase();

                if detect_terminal_failure_hint(&tail_lower) && (sent_current || sent_new) {
                    abort_early = true;
                    break;
                }

                if let Some(prompt) = classify_passwd_prompt(&tail_lower) {
                    let write_res = match prompt {
                        PasswdPromptKind::Current if !sent_current => {
                            sent_current = true;
                            cursor = transcript.len();
                            write_secret_line(pty, current_password).await
                        }
                        PasswdPromptKind::New if !sent_new => {
                            sent_new = true;
                            cursor = transcript.len();
                            write_secret_line(pty, new_password).await
                        }
                        PasswdPromptKind::ConfirmNew if !sent_confirm => {
                            sent_confirm = true;
                            cursor = transcript.len();
                            write_secret_line(pty, new_password).await
                        }
                        PasswdPromptKind::Current
                        | PasswdPromptKind::New
                        | PasswdPromptKind::ConfirmNew => {
                            abort_early = true;
                            break;
                        }
                    };
                    if write_res.is_err() {
                        break;
                    }
                }
            }
            Err(err) if is_pty_eof(&err) => break,
            Err(_) => break,
        }
    }

    if abort_early {
        let _ = pty.write_all(&[0x03]).await;
        let _ = pty.flush().await;
        if timeout(Duration::from_millis(500), child.wait())
            .await
            .is_err()
        {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
        return classify_passwd_outcome(
            false,
            &transcript,
            &[current_password.as_str(), new_password.as_str()],
        );
    }

    let exit_success = child.wait().await.is_ok_and(|status| status.success());
    classify_passwd_outcome(
        exit_success,
        &transcript,
        &[current_password.as_str(), new_password.as_str()],
    )
}

async fn write_secret_line(
    pty: &mut pty_process::Pty,
    secret: &Zeroizing<String>,
) -> std::io::Result<()> {
    let mut line = Zeroizing::new(Vec::with_capacity(secret.len() + 1));
    line.extend_from_slice(secret.as_bytes());
    line.push(b'\n');
    pty.write_all(&line).await?;
    pty.flush().await
}

fn classify_passwd_prompt(tail_lower: &str) -> Option<PasswdPromptKind> {
    if !tail_lower.contains(':') {
        return None;
    }
    let last_line = tail_lower
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())?;
    if !last_line.contains(':') {
        return None;
    }
    if last_line.contains("retype")
        || last_line.contains("confirm")
        || last_line.contains("re-enter")
        || last_line.contains("again")
    {
        return Some(PasswdPromptKind::ConfirmNew);
    }
    if last_line.contains("current") && last_line.contains("password") {
        return Some(PasswdPromptKind::Current);
    }
    if last_line.contains("new") && last_line.contains("password") {
        return Some(PasswdPromptKind::New);
    }
    None
}

fn detect_terminal_failure_hint(tail_lower: &str) -> bool {
    tail_lower.contains("bad password")
        || tail_lower.contains("read-only file system")
        || tail_lower.contains("immutable")
        || tail_lower.contains("cannot lock /etc/passwd")
        || tail_lower.contains("cannot lock /etc/shadow")
        || tail_lower.contains("authentication failure")
        || tail_lower.contains("incorrect password")
}

#[must_use]
pub fn classify_passwd_outcome(
    exit_success: bool,
    raw_transcript: &str,
    secrets: &[&str],
) -> PasswordChangeStatus {
    if exit_success {
        return PasswordChangeStatus::PasswordChanged;
    }
    let scrubbed = scrub_secrets(raw_transcript, secrets);
    let lower = scrubbed.to_ascii_lowercase();

    if lower.contains("read-only file system")
        || lower.contains("immutable")
        || lower.contains("mutableusers")
        || lower.contains("cannot lock /etc/passwd")
        || lower.contains("cannot lock /etc/shadow")
        || lower.contains("authentication token manipulation error")
    {
        return PasswordChangeStatus::ImmutableUserDatabase;
    }
    if lower.contains("authentication failure")
        || lower.contains("incorrect password")
        || lower.contains("wrong password")
        || (lower.contains("current") && lower.contains("incorrect"))
        || lower.contains("authentication information cannot be recovered")
    {
        return PasswordChangeStatus::InvalidCurrentPassword;
    }
    if lower.contains("bad password")
        || lower.contains("too short")
        || lower.contains("too simple")
        || lower.contains("dictionary")
        || lower.contains("unchanged")
        || lower.contains("must be different")
        || lower.contains("already used")
        || lower.contains("not match")
        || lower.contains("do not match")
    {
        return PasswordChangeStatus::PolicyRejected {
            reason: extract_safe_policy_reason(&lower),
        };
    }
    PasswordChangeStatus::BackendError {
        message: "password_update_failed".to_owned(),
    }
}

fn extract_safe_policy_reason(lower_scrubbed: &str) -> String {
    if lower_scrubbed.contains("too short") || lower_scrubbed.contains("shorter than") {
        return "too_short".to_owned();
    }
    if lower_scrubbed.contains("dictionary") {
        return "dictionary_word".to_owned();
    }
    if lower_scrubbed.contains("unchanged") || lower_scrubbed.contains("must be different") {
        return "unchanged".to_owned();
    }
    if lower_scrubbed.contains("not match") || lower_scrubbed.contains("do not match") {
        return "mismatch".to_owned();
    }
    if lower_scrubbed.contains("already used") {
        return "reused".to_owned();
    }
    "policy_rejected".to_owned()
}

fn scrub_secrets(input: &str, secrets: &[&str]) -> String {
    let mut cleaned = input.to_owned();
    for secret in secrets {
        if !secret.is_empty() {
            cleaned = cleaned.replace(secret, "[REDACTED]");
        }
    }
    cleaned
}

async fn verify_via_unix_chkpwd(
    binary: &Path,
    username: &str,
    secret: &PamSecretBuffer,
) -> PamVerifyOutcome {
    let mut cmd = TokioCommand::new(binary);
    cmd.arg(username)
        .arg("nullok")
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let Ok(mut child) = cmd.spawn() else {
        return PamVerifyOutcome::BackendUnavailable;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let mut payload = Zeroizing::new(Vec::with_capacity(secret.len() + 1));
        payload.extend_from_slice(secret.as_bytes());
        payload.push(0);
        let _ = stdin.write_all(&payload).await;
        let _ = stdin.shutdown().await;
    }
    match timeout(PAM_VERIFY_TIMEOUT, child.wait()).await {
        Ok(Ok(status)) if status.success() => PamVerifyOutcome::Authenticated,
        Ok(Ok(_)) => PamVerifyOutcome::InvalidPassword,
        Ok(Err(_)) | Err(_) => {
            let _ = child.kill().await;
            PamVerifyOutcome::BackendUnavailable
        }
    }
}

async fn verify_via_su_pty(
    binary: &Path,
    username: &str,
    secret: &PamSecretBuffer,
) -> PamVerifyOutcome {
    let Ok((mut pty, pts)) = pty_process::open() else {
        return PamVerifyOutcome::BackendUnavailable;
    };
    let _ = pty.resize(pty_process::Size::new(24, 80));
    let cmd = pty_process::Command::new(binary)
        .arg("-c")
        .arg("true")
        .arg("--")
        .arg(username)
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .env("TERM", "dumb")
        .kill_on_drop(true);
    let Ok(mut child) = cmd.spawn(pts) else {
        return PamVerifyOutcome::BackendUnavailable;
    };

    let outcome = timeout(PAM_VERIFY_TIMEOUT, async {
        let mut transcript = Zeroizing::new(String::new());
        let mut sent = false;
        let mut buf = Zeroizing::new(vec![0u8; 256]);
        loop {
            match pty.read(&mut buf[..]).await {
                Ok(0) => break,
                Ok(n) => {
                    append_bounded(&mut transcript, &String::from_utf8_lossy(&buf[..n]));
                    if !sent && transcript.to_ascii_lowercase().contains("password:") {
                        sent = true;
                        let mut line = Zeroizing::new(Vec::with_capacity(secret.len() + 1));
                        line.extend_from_slice(secret.as_bytes());
                        line.push(b'\n');
                        if pty.write_all(&line).await.is_err() {
                            break;
                        }
                        let _ = pty.flush().await;
                    }
                }
                Err(err) if is_pty_eof(&err) => break,
                Err(_) => break,
            }
        }
        child.wait().await.is_ok_and(|s| s.success())
    })
    .await;

    match outcome {
        Ok(true) => PamVerifyOutcome::Authenticated,
        Ok(false) => PamVerifyOutcome::InvalidPassword,
        Err(_) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            PamVerifyOutcome::BackendUnavailable
        }
    }
}

fn generate_random_hex_token() -> Result<Zeroizing<String>, String> {
    let mut raw = [0u8; 32];
    let mut file = File::open("/dev/urandom").map_err(|err| err.to_string())?;
    file.read_exact(&mut raw).map_err(|err| err.to_string())?;
    let mut hex = Zeroizing::new(String::with_capacity(64));
    for byte in raw {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    raw.zeroize();
    Ok(hex)
}

fn append_bounded(target: &mut Zeroizing<String>, chunk: &str) {
    if target.len() >= MAX_PTY_TRANSCRIPT_BYTES {
        return;
    }
    let remaining = MAX_PTY_TRANSCRIPT_BYTES - target.len();
    if chunk.len() <= remaining {
        target.push_str(chunk);
    } else {
        let mut end = remaining;
        while end > 0 && !chunk.is_char_boundary(end) {
            end -= 1;
        }
        target.push_str(&chunk[..end]);
    }
}

fn is_pty_eof(err: &std::io::Error) -> bool {
    err.kind() == std::io::ErrorKind::UnexpectedEof || err.raw_os_error() == Some(5)
}

fn resolve_named_binary_with(
    fixed_candidates: &[PathBuf],
    path_dirs: &[PathBuf],
    name: &str,
) -> Option<PathBuf> {
    for candidate in fixed_candidates {
        if is_executable_file(candidate) {
            return Some(candidate.clone());
        }
    }
    for dir in path_dirs {
        let candidate = dir.join(name);
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

fn env_path_dirs() -> Vec<PathBuf> {
    env::var("PATH")
        .ok()
        .map(|v| env::split_paths(&v).collect())
        .unwrap_or_default()
}

fn is_executable_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|meta| meta.is_file() && (meta.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    fn write_mock_script(dir: &Path, name: &str, body: &str) -> Result<PathBuf, std::io::Error> {
        let path = dir.join(name);
        fs::write(&path, body)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))?;
        Ok(path)
    }

    #[test]
    fn binary_resolver_prioritizes_nixos_wrapper_over_usr_bin_and_bin()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let nix_wrap = write_mock_script(dir.path(), "nix_passwd", "#!/bin/sh\nexit 0\n")?;
        let usr_bin = write_mock_script(dir.path(), "usr_passwd", "#!/bin/sh\nexit 0\n")?;
        let bin_bin = write_mock_script(dir.path(), "bin_passwd", "#!/bin/sh\nexit 0\n")?;

        let resolved =
            resolve_passwd_binary_with(&[nix_wrap.clone(), usr_bin.clone(), bin_bin.clone()], &[]);
        assert_eq!(resolved, Some(nix_wrap));

        let missing = dir.path().join("nonexistent_wrapper");
        let resolved_usr =
            resolve_passwd_binary_with(&[missing.clone(), usr_bin.clone(), bin_bin.clone()], &[]);
        assert_eq!(resolved_usr, Some(usr_bin));

        let resolved_bin = resolve_passwd_binary_with(&[missing, bin_bin.clone()], &[]);
        assert_eq!(resolved_bin, Some(bin_bin));
        Ok(())
    }

    #[test]
    fn reauth_token_is_single_use_and_expires_after_ttl() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut store = ReauthTokenStore::new();
        let t0 = Instant::now();
        let token = store.issue_at(t0)?;
        assert_eq!(format!("{token:?}"), "[REDACTED]");
        assert!(!store.consume_if_valid_at(&RedactedSecret::new("wrong"), t0));
        assert!(!store.consume_if_valid_at(&token, t0));

        let token2 = store.issue_at(t0)?;
        assert!(store.consume_if_valid_at(&token2, t0 + Duration::from_secs(30)));
        assert!(!store.consume_if_valid_at(&token2, t0 + Duration::from_secs(31)));

        let token3 = store.issue_at(t0)?;
        assert!(
            !store.consume_if_valid_at(&token3, t0 + REAUTH_TOKEN_TTL + Duration::from_secs(1))
        );
        Ok(())
    }

    #[tokio::test]
    async fn pty_handles_shadow_and_linux_pam_prompts() -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let shadow_script = write_mock_script(
            dir.path(),
            "mock_shadow_passwd",
            "#!/bin/sh\n\
             printf 'Current password: '\n\
             IFS= read -r cur\n\
             [ \"$cur\" = 'OldPass!123' ] || { echo 'Authentication failure'; exit 1; }\n\
             printf 'New password: '\n\
             IFS= read -r p1\n\
             printf 'Retype new password: '\n\
             IFS= read -r p2\n\
             [ \"$p1\" = \"$p2\" ] || { echo 'Sorry, passwords do not match.'; exit 1; }\n\
             echo 'passwd: password updated successfully'\n\
             exit 0\n",
        )?;

        let cur = Zeroizing::new("OldPass!123".to_owned());
        let next = Zeroizing::new("Cedar$Moon9942".to_owned());
        let status = run_passwd_pty(&shadow_script, &cur, &next, Duration::from_secs(5)).await;
        assert_eq!(status, PasswordChangeStatus::PasswordChanged);

        let pam_script = write_mock_script(
            dir.path(),
            "mock_pam_passwd",
            "#!/bin/sh\n\
             echo 'Changing password for user alice.'\n\
             printf '(current) UNIX password: '\n\
             IFS= read -r cur\n\
             [ \"$cur\" = 'OldPass!123' ] || { echo 'passwd: Authentication failure'; exit 1; }\n\
             printf 'New password: '\n\
             IFS= read -r p1\n\
             printf 'Retype new password: '\n\
             IFS= read -r p2\n\
             [ \"$p1\" = \"$p2\" ] || exit 1\n\
             echo 'passwd: all authentication tokens updated successfully.'\n\
             exit 0\n",
        )?;
        let pam_status = run_passwd_pty(&pam_script, &cur, &next, Duration::from_secs(5)).await;
        assert_eq!(pam_status, PasswordChangeStatus::PasswordChanged);
        Ok(())
    }

    #[tokio::test]
    async fn pty_maps_wrong_current_bad_password_immutable_and_timeout_without_leaking_secrets()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let cur = Zeroizing::new("SecretOld#991".to_owned());
        let next = Zeroizing::new("SecretNew#772".to_owned());

        let wrong_script = write_mock_script(
            dir.path(),
            "mock_wrong",
            "#!/bin/sh\n\
             printf '(current) UNIX password: '\n\
             IFS= read -r cur\n\
             echo \"Authentication failure for $cur\"\n\
             exit 1\n",
        )?;
        let wrong_res = run_passwd_pty(&wrong_script, &cur, &next, Duration::from_secs(5)).await;
        assert_eq!(wrong_res, PasswordChangeStatus::InvalidCurrentPassword);
        assert!(!format!("{wrong_res:?}").contains("SecretOld#991"));

        let bad_pw_script = write_mock_script(
            dir.path(),
            "mock_bad_pw",
            "#!/bin/sh\n\
             printf 'Current password: '\n\
             IFS= read -r _\n\
             printf 'New password: '\n\
             IFS= read -r np\n\
             echo \"BAD PASSWORD: The password $np is based on a dictionary word\"\n\
             printf 'New password: '\n\
             IFS= read -r _\n\
             exit 1\n",
        )?;
        let bad_res = run_passwd_pty(&bad_pw_script, &cur, &next, Duration::from_secs(5)).await;
        assert!(matches!(
            bad_res,
            PasswordChangeStatus::PolicyRejected { .. }
        ));
        let bad_dbg = format!("{bad_res:?}");
        assert!(!bad_dbg.contains("SecretNew#772"));
        assert!(!bad_dbg.contains("SecretOld#991"));

        let immutable_script = write_mock_script(
            dir.path(),
            "mock_immutable",
            "#!/bin/sh\n\
             echo 'passwd: cannot lock /etc/shadow: Read-only file system'\n\
             exit 1\n",
        )?;
        let imm_res = run_passwd_pty(&immutable_script, &cur, &next, Duration::from_secs(5)).await;
        assert_eq!(imm_res, PasswordChangeStatus::ImmutableUserDatabase);

        let hang_script = write_mock_script(
            dir.path(),
            "mock_hang",
            "#!/bin/sh\n\
             printf 'Current password: '\n\
             sleep 10\n",
        )?;
        let timeout_res =
            run_passwd_pty(&hang_script, &cur, &next, Duration::from_millis(300)).await;
        assert_eq!(
            timeout_res,
            PasswordChangeStatus::BackendError {
                message: "password_change_timeout".to_owned()
            }
        );
        Ok(())
    }
}
