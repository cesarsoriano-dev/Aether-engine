use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use aether_protocol::so_peercred_allows;

use crate::error::CoreError;

pub const GUEST_SESSION_DIR_PREFIX: &str = "aether-guest-";
pub const MAX_GUEST_SESSION_ID_LEN: usize = 48;
const SCOPED_DIR_MODE: u32 = 0o700;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeerCredential {
    pub uid: u32,
    pub pid: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerAccessDecision {
    Allowed,
    Denied { owner_uid: u32, peer_uid: u32 },
}

#[must_use]
pub fn evaluate_peer_access(owner_uid: u32, peer: PeerCredential) -> PeerAccessDecision {
    if so_peercred_allows(owner_uid, peer.uid) {
        PeerAccessDecision::Allowed
    } else {
        PeerAccessDecision::Denied {
            owner_uid,
            peer_uid: peer.uid,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedUserPaths {
    pub uid: u32,
    pub runtime_dir: PathBuf,
    pub state_dir: PathBuf,
    pub cache_dir: PathBuf,
}

impl ScopedUserPaths {
    #[must_use]
    pub fn build(runtime_root: &Path, state_root: &Path, cache_root: &Path, uid: u32) -> Self {
        let scope = format!("aether-uid-{uid}");
        Self {
            uid,
            runtime_dir: runtime_root.join(&scope),
            state_dir: state_root.join(&scope),
            cache_dir: cache_root.join(&scope),
        }
    }

    pub fn ensure_dirs_0700(&self) -> Result<(), CoreError> {
        for dir in [&self.runtime_dir, &self.state_dir, &self.cache_dir] {
            ensure_real_dir_0700(dir)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EphemeralGuestSession {
    pub uid: u32,
    pub session_id: String,
    pub root_dir: PathBuf,
    pub session_dir: PathBuf,
}

pub fn validate_guest_session_id(session_id: &str) -> Result<(), CoreError> {
    let valid_len = (1..=MAX_GUEST_SESSION_ID_LEN).contains(&session_id.len());
    let valid_chars = session_id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
    let valid_edges = session_id
        .bytes()
        .next()
        .is_some_and(|b| b.is_ascii_alphanumeric())
        && session_id
            .bytes()
            .last()
            .is_some_and(|b| b.is_ascii_alphanumeric());
    if valid_len && valid_chars && valid_edges {
        Ok(())
    } else {
        Err(CoreError::ThemeAuditFailed(format!(
            "invalid guest session id '{session_id}'"
        )))
    }
}

pub fn create_guest_session(
    guest_root: &Path,
    uid: u32,
    session_id: &str,
) -> Result<EphemeralGuestSession, CoreError> {
    validate_guest_session_id(session_id)?;
    ensure_real_dir_0700(guest_root)?;
    let canon_root = fs::canonicalize(guest_root).map_err(|source| CoreError::Io {
        path: guest_root.to_path_buf(),
        source,
    })?;
    let dir_name = format!("{GUEST_SESSION_DIR_PREFIX}{uid}-{session_id}");
    let session_dir = canon_root.join(&dir_name);
    fs::create_dir(&session_dir).map_err(|source| CoreError::Io {
        path: session_dir.clone(),
        source,
    })?;
    fs::set_permissions(&session_dir, fs::Permissions::from_mode(SCOPED_DIR_MODE)).map_err(
        |source| CoreError::Io {
            path: session_dir.clone(),
            source,
        },
    )?;
    Ok(EphemeralGuestSession {
        uid,
        session_id: session_id.to_owned(),
        root_dir: canon_root,
        session_dir,
    })
}

pub fn cleanup_guest_session(
    guest_root: &Path,
    session: &EphemeralGuestSession,
) -> Result<(), CoreError> {
    validate_guest_session_id(&session.session_id)?;
    let expected_name = format!(
        "{GUEST_SESSION_DIR_PREFIX}{}-{}",
        session.uid, session.session_id
    );
    let root_meta = fs::symlink_metadata(guest_root).map_err(|source| CoreError::Io {
        path: guest_root.to_path_buf(),
        source,
    })?;
    if root_meta.file_type().is_symlink() || !root_meta.file_type().is_dir() {
        return Err(CoreError::ThemeAuditFailed(
            "guest root must be a real non-symlink directory".to_owned(),
        ));
    }
    let canon_root = fs::canonicalize(guest_root).map_err(|source| CoreError::Io {
        path: guest_root.to_path_buf(),
        source,
    })?;

    if session
        .session_dir
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(CoreError::ThemeAuditFailed(
            "guest session path must not contain parent traversal".to_owned(),
        ));
    }

    let file_name = session
        .session_dir
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if file_name != expected_name || !file_name.starts_with(GUEST_SESSION_DIR_PREFIX) {
        return Err(CoreError::ThemeAuditFailed(
            "refusing to delete non-guest directory path".to_owned(),
        ));
    }

    let parent = session.session_dir.parent().ok_or_else(|| {
        CoreError::ThemeAuditFailed("guest session path is missing parent directory".to_owned())
    })?;
    let canon_parent = fs::canonicalize(parent).map_err(|source| CoreError::Io {
        path: parent.to_path_buf(),
        source,
    })?;
    if canon_parent != canon_root {
        return Err(CoreError::ThemeAuditFailed(
            "refusing to delete path outside guest root".to_owned(),
        ));
    }

    let meta = fs::symlink_metadata(&session.session_dir).map_err(|source| CoreError::Io {
        path: session.session_dir.clone(),
        source,
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
        return Err(CoreError::ThemeAuditFailed(
            "refusing to delete symlink or non-directory guest path".to_owned(),
        ));
    }

    ensure_tree_has_no_symlinks(&session.session_dir)?;
    fs::remove_dir_all(&session.session_dir).map_err(|source| CoreError::Io {
        path: session.session_dir.clone(),
        source,
    })
}

fn ensure_real_dir_0700(dir: &Path) -> Result<(), CoreError> {
    match fs::symlink_metadata(dir) {
        Ok(meta) => {
            if meta.file_type().is_symlink() || !meta.file_type().is_dir() {
                return Err(CoreError::ThemeAuditFailed(format!(
                    "expected real non-symlink directory: {}",
                    dir.display()
                )));
            }
        }
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
            fs::create_dir_all(dir).map_err(|source| CoreError::Io {
                path: dir.to_path_buf(),
                source,
            })?;
        }
        Err(source) => {
            return Err(CoreError::Io {
                path: dir.to_path_buf(),
                source,
            });
        }
    }
    fs::set_permissions(dir, fs::Permissions::from_mode(SCOPED_DIR_MODE)).map_err(|source| {
        CoreError::Io {
            path: dir.to_path_buf(),
            source,
        }
    })
}

fn ensure_tree_has_no_symlinks(dir: &Path) -> Result<(), CoreError> {
    let entries = fs::read_dir(dir).map_err(|source| CoreError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    for item in entries {
        let entry = item.map_err(|source| CoreError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).map_err(|source| CoreError::Io {
            path: path.clone(),
            source,
        })?;
        if meta.file_type().is_symlink() {
            return Err(CoreError::ThemeAuditFailed(format!(
                "refusing cleanup containing symlink: {}",
                path.display()
            )));
        }
        if meta.file_type().is_dir() {
            ensure_tree_has_no_symlinks(&path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_so_peercred_owner_uid_match() {
        assert_eq!(
            evaluate_peer_access(1000, PeerCredential { uid: 1000, pid: 42 }),
            PeerAccessDecision::Allowed
        );
        assert_eq!(
            evaluate_peer_access(1000, PeerCredential { uid: 1001, pid: 99 }),
            PeerAccessDecision::Denied {
                owner_uid: 1000,
                peer_uid: 1001,
            }
        );
    }

    #[test]
    fn scopes_user_directories_per_uid_with_0700_permissions()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let p1 = ScopedUserPaths::build(
            &tmp.path().join("run"),
            &tmp.path().join("state"),
            &tmp.path().join("cache"),
            1000,
        );
        let p2 = ScopedUserPaths::build(
            &tmp.path().join("run"),
            &tmp.path().join("state"),
            &tmp.path().join("cache"),
            1001,
        );
        assert_ne!(p1.runtime_dir, p2.runtime_dir);
        p1.ensure_dirs_0700()?;
        let mode = fs::metadata(&p1.runtime_dir)?.permissions().mode() & 0o777;
        assert_eq!(mode, 0o700);
        Ok(())
    }

    #[test]
    fn creates_and_cleans_up_ephemeral_guest_session_only() -> Result<(), Box<dyn std::error::Error>>
    {
        let tmp = tempfile::tempdir()?;
        let guest_root = tmp.path().join("guests");
        let session = create_guest_session(&guest_root, 1005, "demo-01")?;
        fs::write(session.session_dir.join("prefs.json"), b"{}")?;
        let keep_file = tmp.path().join("keep.txt");
        fs::write(&keep_file, b"untouched")?;

        cleanup_guest_session(&guest_root, &session)?;
        assert!(!session.session_dir.exists());
        assert_eq!(fs::read(&keep_file)?, b"untouched");
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn refuses_to_delete_symlinks_or_paths_outside_guest_root()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let guest_root = tmp.path().join("guests");
        let outside = tmp.path().join("outside");
        fs::create_dir_all(&guest_root)?;
        fs::create_dir_all(&outside)?;
        fs::write(outside.join("secret.txt"), b"keep")?;

        let symlink_path = guest_root.join("aether-guest-1005-sym");
        std::os::unix::fs::symlink(&outside, &symlink_path)?;
        let forged_sym = EphemeralGuestSession {
            uid: 1005,
            session_id: "sym".to_owned(),
            root_dir: fs::canonicalize(&guest_root)?,
            session_dir: symlink_path,
        };
        let sym_err = cleanup_guest_session(&guest_root, &forged_sym)
            .err()
            .map(|e| e.to_string());
        assert!(sym_err.as_deref().is_some_and(|m| m.contains("symlink")));
        assert!(outside.join("secret.txt").is_file());

        let forged_outside = EphemeralGuestSession {
            uid: 1005,
            session_id: "esc".to_owned(),
            root_dir: fs::canonicalize(&guest_root)?,
            session_dir: outside.clone(),
        };
        assert!(cleanup_guest_session(&guest_root, &forged_outside).is_err());

        let traversal = EphemeralGuestSession {
            uid: 1005,
            session_id: "esc".to_owned(),
            root_dir: fs::canonicalize(&guest_root)?,
            session_dir: guest_root.join("..").join("outside"),
        };
        assert!(cleanup_guest_session(&guest_root, &traversal).is_err());
        assert!(outside.join("secret.txt").is_file());
        Ok(())
    }
}
