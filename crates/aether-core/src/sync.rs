use std::env;
use std::fmt;
use std::fs;
use std::io::{Cursor, Read};
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::app_integrations::build_backup_path;
use crate::migrate::is_path_inside_git_checkout;
use crate::storage::write_atomic;
use crate::studio::sha256_hex;

pub const SYNC_MAX_SINGLE_FILE_BYTES: u64 = 2 * 1024 * 1024;
pub const SYNC_MAX_TOTAL_BYTES: u64 = 16 * 1024 * 1024;
pub const SYNC_MAX_FILE_COUNT: usize = 128;
pub const SYNC_ENCRYPTED_BUNDLE_NAME: &str = "aether-dotfiles.tar.zst.age";
pub const SYNC_DEFAULT_BRANCH: &str = "main";
pub const SYNC_SUBPROCESS_TIMEOUT_SECS: u64 = 60;
pub const SYNC_DEFAULT_GIT_SSH_COMMAND: &str = "ssh -o BatchMode=yes -o ConnectTimeout=15";

pub const DEFAULT_SYNC_ALLOWLIST: [&str; 14] = [
    ".config/aether/migrated-hyprland.conf",
    ".config/aether/migrated-sway.conf",
    ".config/aether/migrated-i3.conf",
    ".local/state/aether/state.json",
    ".local/state/aether/monitor_profiles.json",
    ".local/state/aether/gaming_profiles.json",
    ".local/state/aether/notification_rules.json",
    ".config/hypr/hyprland.conf",
    ".config/hypr/hyprland.lua",
    ".config/sway/config",
    ".config/i3/config",
    ".config/ghostty/config",
    ".config/kitty/kitty.conf",
    ".config/starship.toml",
];

static SYNC_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncTools {
    pub git: Option<PathBuf>,
    pub ssh: Option<PathBuf>,
    pub age: Option<PathBuf>,
    pub age_keygen: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncToolAvailability {
    pub git: bool,
    pub ssh: bool,
    pub age: bool,
    pub age_keygen: bool,
}

impl SyncTools {
    #[must_use]
    pub fn detect_from_path(path_env: &str) -> Self {
        Self {
            git: find_bin("git", path_env),
            ssh: find_bin("ssh", path_env),
            age: find_bin("age", path_env),
            age_keygen: find_bin("age-keygen", path_env),
        }
    }

    #[must_use]
    pub fn detect_host() -> Self {
        let path_env = env::var("PATH").unwrap_or_default();
        Self::detect_from_path(&path_env)
    }

    #[must_use]
    pub const fn availability(&self) -> SyncToolAvailability {
        SyncToolAvailability {
            git: self.git.is_some(),
            ssh: self.ssh.is_some(),
            age: self.age.is_some(),
            age_keygen: self.age_keygen.is_some(),
        }
    }
}

fn find_bin(name: &str, path_env: &str) -> Option<PathBuf> {
    for dir in env::split_paths(path_env) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncConfig {
    pub repo_url: String,
    pub branch: String,
    pub recipient: String,
    pub identity_path: Option<String>,
    pub allowlist: Vec<String>,
}

impl SyncConfig {
    #[must_use]
    pub fn new(
        repo_url: String,
        branch: String,
        recipient: String,
        identity_path: Option<String>,
    ) -> Self {
        Self {
            repo_url,
            branch,
            recipient,
            identity_path,
            allowlist: DEFAULT_SYNC_ALLOWLIST
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncReport {
    pub ok: bool,
    pub code: String,
    pub action: String,
    pub dry_run: bool,
    pub tools: SyncToolAvailability,
    pub config_exists: bool,
    pub repo_url: Option<String>,
    pub branch: Option<String>,
    pub files_included: Vec<String>,
    pub blocked_paths: Vec<String>,
    pub backups_created: Vec<String>,
    pub total_plaintext_bytes: u64,
    pub ciphertext_sha256: Option<String>,
    pub detail: Option<String>,
}

struct SecureTempDir {
    path: PathBuf,
}

impl SecureTempDir {
    fn create(label: &str) -> Result<Self, &'static str> {
        let seq = SYNC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = env::temp_dir().join(format!("aether-sync-{label}-{}-{seq}", std::process::id()));
        fs::create_dir_all(&dir).map_err(|_| "temp_dir_failed")?;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
            .map_err(|_| "temp_dir_failed")?;
        Ok(Self { path: dir })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for SecureTempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[must_use]
pub fn default_sync_config_path(config_home: &Path) -> PathBuf {
    config_home.join("aether/sync.json")
}

pub fn validate_sync_repo_url(raw: &str) -> Result<&str, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 512 || trimmed.starts_with('-') {
        return Err("invalid_repo_url");
    }
    if trimmed.to_ascii_lowercase().starts_with("ext::") {
        return Err("invalid_repo_url");
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || matches!(c, '\0' | ';' | '`' | '$'))
    {
        return Err("invalid_repo_url");
    }
    Ok(trimmed)
}

pub fn validate_sync_branch(raw: &str) -> Result<&str, &'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 128
        || trimmed.starts_with('-')
        || trimmed.contains("..")
    {
        return Err("invalid_branch");
    }
    if trimmed.chars().any(|c| {
        c.is_control() || c.is_whitespace() || matches!(c, '~' | '^' | ':' | '?' | '*' | '[' | '\\')
    }) {
        return Err("invalid_branch");
    }
    Ok(trimmed)
}

pub fn validate_age_recipient(raw: &str) -> Result<&str, &'static str> {
    let trimmed = raw.trim();
    if !trimmed.starts_with("age1")
        || trimmed.len() < 10
        || trimmed.len() > 128
        || !trimmed.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return Err("invalid_recipient");
    }
    Ok(trimmed)
}

#[must_use]
pub fn is_blocked_secret_path(rel_path: &str) -> bool {
    let trimmed = rel_path.trim();
    if trimmed.is_empty() || trimmed.starts_with('/') || trimmed.contains('\0') {
        return true;
    }
    let path = Path::new(trimmed);
    if path.components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    let blocked_prefixes = [
        ".ssh/",
        ".gnupg/",
        ".aws/",
        ".kube/",
        ".mozilla/",
        ".config/google-chrome/",
        ".config/chromium/",
        ".config/bravesoftware/",
        ".config/firefox/",
    ];
    if blocked_prefixes
        .iter()
        .any(|p| lower.starts_with(p) || lower == p.trim_end_matches('/'))
    {
        return true;
    }
    let file_name = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if file_name == ".env" || file_name.starts_with(".env.") {
        return true;
    }
    let blocked_exts = [".key", ".pem", ".p12", ".pfx", ".kdbx", ".age"];
    if blocked_exts.iter().any(|ext| file_name.ends_with(ext)) {
        return true;
    }
    let blocked_words = [
        "secret",
        "token",
        "credential",
        "password",
        "passwd",
        "cookie",
        "id_rsa",
        "id_ed25519",
        "id_ecdsa",
    ];
    blocked_words.iter().any(|w| lower.contains(w))
}

#[derive(Debug, Clone)]
pub struct StagedDotfile {
    pub rel_path: String,
    pub bytes: Vec<u8>,
}

pub fn collect_allowlisted_dotfiles(
    home_dir: &Path,
    allowlist: &[String],
) -> Result<(Vec<StagedDotfile>, Vec<String>, u64), &'static str> {
    let canonical_home = home_dir
        .canonicalize()
        .unwrap_or_else(|_| home_dir.to_path_buf());
    let mut staged = Vec::new();
    let mut blocked = Vec::new();
    let mut total_bytes = 0u64;

    for raw_rel in allowlist {
        let rel = raw_rel.trim();
        if is_blocked_secret_path(rel) {
            blocked.push(rel.to_owned());
            continue;
        }
        let full = home_dir.join(rel);
        let Ok(sym_meta) = fs::symlink_metadata(&full) else {
            continue;
        };
        if sym_meta.file_type().is_symlink() {
            let Ok(resolved) = full.canonicalize() else {
                blocked.push(rel.to_owned());
                continue;
            };
            if !resolved.starts_with(&canonical_home) {
                blocked.push(rel.to_owned());
                continue;
            }
        }
        let Ok(meta) = fs::metadata(&full) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        if meta.len() > SYNC_MAX_SINGLE_FILE_BYTES {
            return Err("file_too_large");
        }
        let next_total = total_bytes.saturating_add(meta.len());
        if next_total > SYNC_MAX_TOTAL_BYTES || staged.len() >= SYNC_MAX_FILE_COUNT {
            return Err("bundle_size_exceeded");
        }
        let bytes = fs::read(&full).map_err(|_| "read_failed")?;
        total_bytes = next_total;
        staged.push(StagedDotfile {
            rel_path: rel.to_owned(),
            bytes,
        });
    }
    Ok((staged, blocked, total_bytes))
}

fn encode_tar_zst(files: &[StagedDotfile], out_path: &Path) -> Result<(), &'static str> {
    let mut tar_buf = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_buf);
        for file in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(file.bytes.len() as u64);
            header.set_mode(0o600);
            header.set_mtime(0);
            header.set_cksum();
            builder
                .append_data(&mut header, &file.rel_path, Cursor::new(&file.bytes))
                .map_err(|_| "archive_build_failed")?;
        }
        builder.finish().map_err(|_| "archive_build_failed")?;
    }
    let compressed =
        zstd::stream::encode_all(Cursor::new(tar_buf), 3).map_err(|_| "archive_compress_failed")?;
    write_atomic(out_path, &compressed).map_err(|_| "write_failed")?;
    fs::set_permissions(out_path, fs::Permissions::from_mode(0o600)).map_err(|_| "write_failed")?;
    Ok(())
}

fn decode_and_validate_tar_zst(archive_path: &Path) -> Result<Vec<StagedDotfile>, &'static str> {
    let raw = fs::read(archive_path).map_err(|_| "decrypt_read_failed")?;
    let mut decoder =
        zstd::stream::read::Decoder::new(Cursor::new(raw)).map_err(|_| "decompress_failed")?;
    let mut plain = Vec::new();
    let mut limited = (&mut decoder).take(SYNC_MAX_TOTAL_BYTES.saturating_add(1024 * 1024));
    limited
        .read_to_end(&mut plain)
        .map_err(|_| "decompress_failed")?;

    let mut archive = tar::Archive::new(Cursor::new(plain));
    let entries = archive.entries().map_err(|_| "archive_read_failed")?;
    let mut files = Vec::new();
    let mut total_bytes = 0u64;

    for entry_res in entries {
        let mut entry = entry_res.map_err(|_| "archive_read_failed")?;
        if !entry.header().entry_type().is_file() {
            return Err("unsafe_archive_entry");
        }
        let rel = entry
            .path()
            .map_err(|_| "unsafe_archive_entry")?
            .to_string_lossy()
            .into_owned();
        if is_blocked_secret_path(&rel) {
            return Err("blocked_secret_in_archive");
        }
        let size = entry.size();
        if size > SYNC_MAX_SINGLE_FILE_BYTES {
            return Err("file_too_large");
        }
        total_bytes = total_bytes.saturating_add(size);
        if total_bytes > SYNC_MAX_TOTAL_BYTES || files.len() >= SYNC_MAX_FILE_COUNT {
            return Err("bundle_size_exceeded");
        }
        let mut bytes = Vec::with_capacity(size as usize);
        entry
            .read_to_end(&mut bytes)
            .map_err(|_| "archive_read_failed")?;
        files.push(StagedDotfile {
            rel_path: rel,
            bytes,
        });
    }
    Ok(files)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncSubprocessError {
    SpawnFailed(String),
    TimedOut { timeout_ms: u64 },
    NonZeroExit(String),
}

impl fmt::Display for SyncSubprocessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SpawnFailed(msg) => write!(f, "spawn_failed: {msg}"),
            Self::TimedOut { timeout_ms } => write!(f, "command_timeout: {timeout_ms}ms"),
            Self::NonZeroExit(msg) => f.write_str(msg),
        }
    }
}

fn is_git_binary(bin: &Path) -> bool {
    bin.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("git"))
}

fn spawn_pipe_reader<R: Read + Send + 'static>(pipe: Option<R>) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut reader) = pipe {
            let _ = reader.read_to_end(&mut buf);
        }
        buf
    })
}

fn run_cmd_checked_with_timeout(
    bin: &Path,
    args: &[&str],
    cwd: Option<&Path>,
    timeout: Duration,
) -> Result<(), SyncSubprocessError> {
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    if is_git_binary(bin) {
        cmd.env("GIT_TERMINAL_PROMPT", "0");
        if env::var_os("GIT_SSH_COMMAND").is_none() {
            cmd.env("GIT_SSH_COMMAND", SYNC_DEFAULT_GIT_SSH_COMMAND);
        }
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| SyncSubprocessError::SpawnFailed(e.to_string()))?;
    let stdout_handle = spawn_pipe_reader(child.stdout.take());
    let stderr_handle = spawn_pipe_reader(child.stderr.take());
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break st,
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    let timeout_ms = u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX);
                    return Err(SyncSubprocessError::TimedOut { timeout_ms });
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return Err(SyncSubprocessError::SpawnFailed(e.to_string()));
            }
        }
    };
    let _ = stdout_handle.join();
    let stderr_bytes = stderr_handle.join().unwrap_or_default();
    if status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&stderr_bytes).trim().to_owned();
    Err(SyncSubprocessError::NonZeroExit(if stderr.is_empty() {
        format!("exit status {:?}", status.code())
    } else {
        stderr
    }))
}

fn run_cmd_checked(bin: &Path, args: &[&str], cwd: Option<&Path>) -> Result<(), String> {
    run_cmd_checked_with_timeout(
        bin,
        args,
        cwd,
        Duration::from_secs(SYNC_SUBPROCESS_TIMEOUT_SECS),
    )
    .map_err(|e| e.to_string())
}

fn sync_error_report(
    action: &str,
    code: &str,
    dry_run: bool,
    tools: &SyncTools,
    config_exists: bool,
    detail: Option<String>,
) -> SyncReport {
    SyncReport {
        ok: false,
        code: code.to_owned(),
        action: action.to_owned(),
        dry_run,
        tools: tools.availability(),
        config_exists,
        repo_url: None,
        branch: None,
        files_included: Vec::new(),
        blocked_paths: Vec::new(),
        backups_created: Vec::new(),
        total_plaintext_bytes: 0,
        ciphertext_sha256: None,
        detail,
    }
}

pub fn load_sync_config(config_path: &Path) -> Option<SyncConfig> {
    let raw = fs::read_to_string(config_path).ok()?;
    serde_json::from_str(&raw).ok()
}

#[must_use]
pub fn inspect_sync_status(home_dir: &Path, config_path: &Path, tools: &SyncTools) -> SyncReport {
    let cfg = load_sync_config(config_path);
    let allowlist: Vec<String> = cfg.as_ref().map_or_else(
        || {
            DEFAULT_SYNC_ALLOWLIST
                .iter()
                .map(|s| (*s).to_owned())
                .collect()
        },
        |c| c.allowlist.clone(),
    );
    let (staged, blocked, total_bytes) =
        collect_allowlisted_dotfiles(home_dir, &allowlist).unwrap_or_default();
    SyncReport {
        ok: true,
        code: "ok".to_owned(),
        action: "status".to_owned(),
        dry_run: true,
        tools: tools.availability(),
        config_exists: cfg.is_some(),
        repo_url: cfg.as_ref().map(|c| c.repo_url.clone()),
        branch: cfg.as_ref().map(|c| c.branch.clone()),
        files_included: staged.into_iter().map(|f| f.rel_path).collect(),
        blocked_paths: blocked,
        backups_created: Vec::new(),
        total_plaintext_bytes: total_bytes,
        ciphertext_sha256: None,
        detail: None,
    }
}

#[must_use]
pub fn init_sync_config(
    config_path: &Path,
    repo_url: &str,
    branch: &str,
    recipient: &str,
    identity_path: Option<String>,
    tools: &SyncTools,
) -> SyncReport {
    if is_path_inside_git_checkout(config_path) {
        return sync_error_report("init", "git_checkout_protected", false, tools, false, None);
    }
    let repo = match validate_sync_repo_url(repo_url) {
        Ok(v) => v.to_owned(),
        Err(code) => return sync_error_report("init", code, false, tools, false, None),
    };
    let br = match validate_sync_branch(branch) {
        Ok(v) => v.to_owned(),
        Err(code) => return sync_error_report("init", code, false, tools, false, None),
    };
    let rec = match validate_age_recipient(recipient) {
        Ok(v) => v.to_owned(),
        Err(code) => return sync_error_report("init", code, false, tools, false, None),
    };
    let cfg = SyncConfig::new(repo.clone(), br.clone(), rec, identity_path);
    let Ok(json) = serde_json::to_string_pretty(&cfg) else {
        return sync_error_report("init", "serialize_failed", false, tools, false, None);
    };
    if write_atomic(config_path, json.as_bytes()).is_err() {
        return sync_error_report("init", "write_failed", false, tools, false, None);
    }
    let _ = fs::set_permissions(config_path, fs::Permissions::from_mode(0o600));
    SyncReport {
        ok: true,
        code: "ok".to_owned(),
        action: "init".to_owned(),
        dry_run: false,
        tools: tools.availability(),
        config_exists: true,
        repo_url: Some(repo),
        branch: Some(br),
        files_included: cfg.allowlist,
        blocked_paths: Vec::new(),
        backups_created: Vec::new(),
        total_plaintext_bytes: 0,
        ciphertext_sha256: None,
        detail: None,
    }
}

fn push_ciphertext_to_git(
    git_bin: &Path,
    repo_dir: &Path,
    cfg: &SyncConfig,
    cipher_bytes: &[u8],
    cipher_sha: &str,
    file_count: usize,
) -> Result<(), (&'static str, Option<String>)> {
    let repo_str = repo_dir.to_string_lossy().into_owned();
    let cloned = run_cmd_checked(
        git_bin,
        &[
            "clone",
            "--depth",
            "1",
            "--branch",
            &cfg.branch,
            "--",
            &cfg.repo_url,
            &repo_str,
        ],
        None,
    )
    .is_ok();
    if !cloned {
        run_cmd_checked(git_bin, &["init", "--", &repo_str], None)
            .map_err(|d| ("git_failed", Some(d)))?;
        let _ = run_cmd_checked(
            git_bin,
            &["remote", "add", "origin", "--", &cfg.repo_url],
            Some(repo_dir),
        );
        let _ = run_cmd_checked(git_bin, &["checkout", "-B", &cfg.branch], Some(repo_dir));
    }

    let _ = run_cmd_checked(
        git_bin,
        &["config", "user.name", "AetherSync"],
        Some(repo_dir),
    );
    let _ = run_cmd_checked(
        git_bin,
        &["config", "user.email", "aether-sync@local"],
        Some(repo_dir),
    );
    write_atomic(&repo_dir.join(SYNC_ENCRYPTED_BUNDLE_NAME), cipher_bytes)
        .map_err(|_| ("write_failed", None))?;
    let meta = serde_json::json!({
        "schema_version": 1,
        "file_count": file_count,
        "ciphertext_sha256": cipher_sha,
    });
    let _ = write_atomic(&repo_dir.join("manifest.json"), meta.to_string().as_bytes());
    run_cmd_checked(
        git_bin,
        &["add", "--", SYNC_ENCRYPTED_BUNDLE_NAME, "manifest.json"],
        Some(repo_dir),
    )
    .map_err(|d| ("git_failed", Some(d)))?;
    let _ = run_cmd_checked(
        git_bin,
        &[
            "commit",
            "--allow-empty",
            "-m",
            "chore(sync): encrypted dotfiles snapshot",
        ],
        Some(repo_dir),
    );
    let refspec = format!("HEAD:refs/heads/{}", cfg.branch);
    run_cmd_checked(git_bin, &["push", "origin", &refspec], Some(repo_dir))
        .map_err(|d| ("git_push_failed", Some(d)))
}

#[must_use]
pub fn execute_sync_push(
    home_dir: &Path,
    cfg: &SyncConfig,
    tools: &SyncTools,
    dry_run: bool,
) -> SyncReport {
    if let Err(code) = validate_sync_repo_url(&cfg.repo_url)
        .and_then(|_| validate_sync_branch(&cfg.branch))
        .and_then(|_| validate_age_recipient(&cfg.recipient))
    {
        return sync_error_report("push", code, dry_run, tools, true, None);
    }
    let (staged, blocked, total_bytes) =
        match collect_allowlisted_dotfiles(home_dir, &cfg.allowlist) {
            Ok(v) => v,
            Err(code) => return sync_error_report("push", code, dry_run, tools, true, None),
        };
    let included: Vec<String> = staged.iter().map(|f| f.rel_path.clone()).collect();
    if dry_run {
        return SyncReport {
            ok: true,
            code: "dry_run_ready".to_owned(),
            action: "push".to_owned(),
            dry_run: true,
            tools: tools.availability(),
            config_exists: true,
            repo_url: Some(cfg.repo_url.clone()),
            branch: Some(cfg.branch.clone()),
            files_included: included,
            blocked_paths: blocked,
            backups_created: Vec::new(),
            total_plaintext_bytes: total_bytes,
            ciphertext_sha256: None,
            detail: None,
        };
    }

    let (Some(git_bin), Some(age_bin)) = (tools.git.as_deref(), tools.age.as_deref()) else {
        return sync_error_report(
            "push",
            "missing_dependency",
            false,
            tools,
            true,
            Some("git and age binaries are required; plaintext push refused".to_owned()),
        );
    };

    let Ok(tmp) = SecureTempDir::create("push") else {
        return sync_error_report("push", "temp_dir_failed", false, tools, true, None);
    };
    let plain_tar = tmp.path().join("plain.tar.zst");
    let enc_bundle = tmp.path().join(SYNC_ENCRYPTED_BUNDLE_NAME);
    if let Err(code) = encode_tar_zst(&staged, &plain_tar) {
        return sync_error_report("push", code, false, tools, true, None);
    }

    let enc_str = enc_bundle.to_string_lossy().into_owned();
    let plain_str = plain_tar.to_string_lossy().into_owned();
    if let Err(detail) = run_cmd_checked(
        age_bin,
        &["-e", "-r", &cfg.recipient, "-o", &enc_str, "--", &plain_str],
        None,
    ) {
        return sync_error_report("push", "encrypt_failed", false, tools, true, Some(detail));
    }
    let Ok(cipher_bytes) = fs::read(&enc_bundle) else {
        return sync_error_report("push", "encrypt_failed", false, tools, true, None);
    };
    let cipher_sha = sha256_hex(&cipher_bytes);

    let repo_dir = tmp.path().join("repo");
    if let Err((code, detail)) = push_ciphertext_to_git(
        git_bin,
        &repo_dir,
        cfg,
        &cipher_bytes,
        &cipher_sha,
        included.len(),
    ) {
        return sync_error_report("push", code, false, tools, true, detail);
    }

    SyncReport {
        ok: true,
        code: "ok".to_owned(),
        action: "push".to_owned(),
        dry_run: false,
        tools: tools.availability(),
        config_exists: true,
        repo_url: Some(cfg.repo_url.clone()),
        branch: Some(cfg.branch.clone()),
        files_included: included,
        blocked_paths: blocked,
        backups_created: Vec::new(),
        total_plaintext_bytes: total_bytes,
        ciphertext_sha256: Some(cipher_sha),
        detail: None,
    }
}

fn restore_pulled_files(
    home_dir: &Path,
    files: &[StagedDotfile],
) -> Result<(Vec<String>, Vec<String>), &'static str> {
    let mut restored = Vec::with_capacity(files.len());
    let mut backups = Vec::new();
    for file in files {
        let dest = home_dir.join(&file.rel_path);
        if is_path_inside_git_checkout(&dest) {
            return Err("git_checkout_protected");
        }
        if dest.exists() {
            let bak = build_backup_path(&dest);
            if !bak.exists() {
                fs::copy(&dest, &bak).map_err(|_| "backup_failed")?;
                backups.push(bak.to_string_lossy().into_owned());
            }
        }
        write_atomic(&dest, &file.bytes).map_err(|_| "write_failed")?;
        restored.push(file.rel_path.clone());
    }
    Ok((restored, backups))
}

type SyncOpErr = (&'static str, Option<String>);

fn clone_and_decrypt_bundle(
    git_bin: &Path,
    age_bin: &Path,
    identity_path: &str,
    cfg: &SyncConfig,
    tmp_dir: &Path,
) -> Result<(Vec<StagedDotfile>, String), SyncOpErr> {
    let repo_dir = tmp_dir.join("repo");
    let repo_str = repo_dir.to_string_lossy().into_owned();
    run_cmd_checked(
        git_bin,
        &[
            "clone",
            "--depth",
            "1",
            "--branch",
            &cfg.branch,
            "--",
            &cfg.repo_url,
            &repo_str,
        ],
        None,
    )
    .map_err(|d| ("git_clone_failed", Some(d)))?;

    let enc_bundle = repo_dir.join(SYNC_ENCRYPTED_BUNDLE_NAME);
    let cipher_bytes = fs::read(&enc_bundle).map_err(|_| ("bundle_not_found", None))?;
    let cipher_sha = sha256_hex(&cipher_bytes);

    let plain_tar = tmp_dir.join("decrypted.tar.zst");
    let plain_str = plain_tar.to_string_lossy().into_owned();
    let enc_str = enc_bundle.to_string_lossy().into_owned();
    run_cmd_checked(
        age_bin,
        &["-d", "-i", identity_path, "-o", &plain_str, "--", &enc_str],
        None,
    )
    .map_err(|d| ("decrypt_failed", Some(d)))?;
    let _ = fs::set_permissions(&plain_tar, fs::Permissions::from_mode(0o600));
    let files = decode_and_validate_tar_zst(&plain_tar).map_err(|c| (c, None))?;
    Ok((files, cipher_sha))
}

#[must_use]
pub fn execute_sync_pull(
    home_dir: &Path,
    cfg: &SyncConfig,
    tools: &SyncTools,
    dry_run: bool,
) -> SyncReport {
    if let Err(code) =
        validate_sync_repo_url(&cfg.repo_url).and_then(|_| validate_sync_branch(&cfg.branch))
    {
        return sync_error_report("pull", code, dry_run, tools, true, None);
    }
    if dry_run {
        return SyncReport {
            ok: true,
            code: "dry_run_ready".to_owned(),
            action: "pull".to_owned(),
            dry_run: true,
            tools: tools.availability(),
            config_exists: true,
            repo_url: Some(cfg.repo_url.clone()),
            branch: Some(cfg.branch.clone()),
            files_included: Vec::new(),
            blocked_paths: Vec::new(),
            backups_created: Vec::new(),
            total_plaintext_bytes: 0,
            ciphertext_sha256: None,
            detail: None,
        };
    }

    let (Some(git_bin), Some(age_bin)) = (tools.git.as_deref(), tools.age.as_deref()) else {
        return sync_error_report(
            "pull",
            "missing_dependency",
            false,
            tools,
            true,
            Some("git and age binaries are required".to_owned()),
        );
    };
    let Some(identity_path) = cfg
        .identity_path
        .as_deref()
        .filter(|s| !s.trim().is_empty())
    else {
        return sync_error_report("pull", "missing_identity", false, tools, true, None);
    };

    let Ok(tmp) = SecureTempDir::create("pull") else {
        return sync_error_report("pull", "temp_dir_failed", false, tools, true, None);
    };
    let (files, cipher_sha) =
        match clone_and_decrypt_bundle(git_bin, age_bin, identity_path, cfg, tmp.path()) {
            Ok(v) => v,
            Err((code, detail)) => {
                return sync_error_report("pull", code, false, tools, true, detail);
            }
        };
    let total_bytes: u64 = files.iter().map(|f| f.bytes.len() as u64).sum();
    let (restored, backups) = match restore_pulled_files(home_dir, &files) {
        Ok(v) => v,
        Err(code) => return sync_error_report("pull", code, false, tools, true, None),
    };

    SyncReport {
        ok: true,
        code: "ok".to_owned(),
        action: "pull".to_owned(),
        dry_run: false,
        tools: tools.availability(),
        config_exists: true,
        repo_url: Some(cfg.repo_url.clone()),
        branch: Some(cfg.branch.clone()),
        files_included: restored,
        blocked_paths: Vec::new(),
        backups_created: backups,
        total_plaintext_bytes: total_bytes,
        ciphertext_sha256: Some(cipher_sha),
        detail: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn write_mock_age_script(dir: &Path) -> PathBuf {
        let script_path = dir.join("mock-age");
        let script = r#"#!/usr/bin/env python3
import sys, pathlib
args = sys.argv[1:]
mode = args[0]
out_idx = args.index("-o") + 1
out_path = pathlib.Path(args[out_idx])
in_path = pathlib.Path(args[-1])
data = in_path.read_bytes()
transformed = bytes(b ^ 0x5A for b in data)
out_path.write_bytes(transformed)
"#;
        assert!(fs::write(&script_path, script).is_ok());
        assert!(fs::set_permissions(&script_path, fs::Permissions::from_mode(0o755)).is_ok());
        script_path
    }

    #[test]
    fn roundtrips_encrypted_push_and_pull_against_bare_git_remote_with_mock_age() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let host_tools = SyncTools::detect_host();
        let Some(git_bin) = host_tools.git.clone() else {
            return;
        };

        let bare = tmp.path().join("remote.git");
        assert!(fs::create_dir_all(&bare).is_ok());
        assert!(run_cmd_checked(&git_bin, &["init", "--bare"], Some(&bare)).is_ok());

        let mock_age = write_mock_age_script(tmp.path());
        let tools = SyncTools {
            git: Some(git_bin.clone()),
            ssh: host_tools.ssh,
            age: Some(mock_age),
            age_keygen: None,
        };

        let src_home = tmp.path().join("src_home");
        let cfg_file = src_home.join(".config/starship.toml");
        assert!(fs::create_dir_all(cfg_file.parent().unwrap_or(&src_home)).is_ok());
        let canary = "format = \"$directory\" # AETHER_CANARY_DOTFILE_VALUE_9911\n";
        assert!(fs::write(&cfg_file, canary).is_ok());

        let identity = tmp.path().join("key.txt");
        assert!(fs::write(&identity, "MOCK-AGE-KEY\n").is_ok());

        let cfg = SyncConfig::new(
            bare.to_string_lossy().into_owned(),
            "main".to_owned(),
            "age1ql3z7hjy54pw3hyww5ayyfg7zqgvc7w3j2elw8zmrj2kg5sfn9aqmcac8p".to_owned(),
            Some(identity.to_string_lossy().into_owned()),
        );

        let pushed = execute_sync_push(&src_home, &cfg, &tools, false);
        assert!(pushed.ok, "push failed: {:?}", pushed);
        assert_eq!(pushed.files_included, vec![".config/starship.toml"]);
        assert!(pushed.ciphertext_sha256.is_some());

        let blob = Command::new(&git_bin)
            .args(["show", &format!("main:{SYNC_ENCRYPTED_BUNDLE_NAME}")])
            .current_dir(&bare)
            .output();
        assert!(blob.is_ok());
        let blob_bytes = blob.map(|o| o.stdout).unwrap_or_default();
        assert!(!blob_bytes.is_empty());
        assert!(!String::from_utf8_lossy(&blob_bytes).contains("AETHER_CANARY_DOTFILE_VALUE_9911"));

        let dst_home = tmp.path().join("dst_home");
        let dst_starship = dst_home.join(".config/starship.toml");
        assert!(fs::create_dir_all(dst_starship.parent().unwrap_or(&dst_home)).is_ok());
        assert!(fs::write(&dst_starship, "OLD_LOCAL_STARSHIP").is_ok());

        let pulled = execute_sync_pull(&dst_home, &cfg, &tools, false);
        assert!(pulled.ok, "pull failed: {:?}", pulled);
        assert_eq!(
            fs::read_to_string(&dst_starship).unwrap_or_default(),
            canary
        );
        let bak = build_backup_path(&dst_starship);
        assert_eq!(
            fs::read_to_string(&bak).unwrap_or_default(),
            "OLD_LOCAL_STARSHIP"
        );
    }

    #[test]
    fn fails_closed_with_missing_dependency_when_age_absent() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let tools = SyncTools {
            git: SyncTools::detect_host().git,
            ssh: None,
            age: None,
            age_keygen: None,
        };
        let cfg = SyncConfig::new(
            tmp.path().join("remote.git").to_string_lossy().into_owned(),
            "main".to_owned(),
            "age1ql3z7hjy54pw3hyww5ayyfg7zqgvc7w3j2elw8zmrj2kg5sfn9aqmcac8p".to_owned(),
            None,
        );
        let res = execute_sync_push(tmp.path(), &cfg, &tools, false);
        assert!(!res.ok);
        assert_eq!(res.code, "missing_dependency");
    }

    #[test]
    fn blocks_sensitive_secrets_symlinks_and_option_injection_urls() {
        assert!(is_blocked_secret_path(".ssh/id_ed25519"));
        assert!(is_blocked_secret_path(".gnupg/secring.gpg"));
        assert!(is_blocked_secret_path(".env"));
        assert!(is_blocked_secret_path(".config/aether/.env.local"));
        assert!(is_blocked_secret_path("certs/private.key"));
        assert!(is_blocked_secret_path(".config/api_token.json"));
        assert!(is_blocked_secret_path("../outside"));
        assert!(!is_blocked_secret_path(".config/starship.toml"));

        assert!(validate_sync_repo_url("--upload-pack=evil").is_err());
        assert!(validate_sync_repo_url("ext::sh -c id").is_err());
        assert!(validate_sync_repo_url("git@github.com:user/dotfiles.git").is_ok());
        assert!(validate_age_recipient("-e").is_err());
        assert!(
            validate_age_recipient(
                "age1ql3z7hjy54pw3hyww5ayyfg7zqgvc7w3j2elw8zmrj2kg5sfn9aqmcac8p"
            )
            .is_ok()
        );

        let Ok(tmp) = tempdir() else {
            return;
        };
        let home = tmp.path().join("home");
        let outside = tmp.path().join("outside.txt");
        assert!(fs::create_dir_all(home.join(".config")).is_ok());
        assert!(fs::write(&outside, "outside-secret").is_ok());
        let link = home.join(".config/starship.toml");
        assert!(std::os::unix::fs::symlink(&outside, &link).is_ok());

        let res = collect_allowlisted_dotfiles(
            &home,
            &[
                ".config/starship.toml".to_owned(),
                ".ssh/id_ed25519".to_owned(),
            ],
        );
        assert!(res.is_ok());
        let (staged, blocked, _) = res.unwrap_or_default();
        assert!(staged.is_empty());
        assert_eq!(blocked.len(), 2);
    }

    #[test]
    fn rejects_oversized_file_and_cleans_raii_temp_dir() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let home = tmp.path().join("home");
        let big = home.join(".config/starship.toml");
        assert!(fs::create_dir_all(big.parent().unwrap_or(&home)).is_ok());
        let over_limit = vec![b'a'; (SYNC_MAX_SINGLE_FILE_BYTES as usize) + 16];
        assert!(fs::write(&big, over_limit).is_ok());
        let res = collect_allowlisted_dotfiles(&home, &[".config/starship.toml".to_owned()]);
        assert_eq!(res.err(), Some("file_too_large"));

        let created_path = {
            let Ok(guard) = SecureTempDir::create("raii-check") else {
                return;
            };
            let p = guard.path().to_path_buf();
            assert!(p.is_dir());
            p
        };
        assert!(!created_path.exists());
    }

    #[test]
    fn enforces_subprocess_timeout_without_hanging_or_zombies() {
        let Ok(tmp) = tempdir() else {
            return;
        };
        let script = tmp.path().join("slow-child.sh");
        assert!(fs::write(&script, "#!/usr/bin/env bash\nexec sleep 5\n").is_ok());
        assert!(fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).is_ok());

        let start = Instant::now();
        let res = run_cmd_checked_with_timeout(&script, &[], None, Duration::from_millis(150));
        let elapsed = start.elapsed();
        assert_eq!(res, Err(SyncSubprocessError::TimedOut { timeout_ms: 150 }));
        assert!(elapsed < Duration::from_secs(2));
    }
}
