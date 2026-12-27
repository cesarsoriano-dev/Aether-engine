use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use aether_protocol::{ShellHookEntry, ShellHookTarget, TerminalFetchHookStatusPayload};

use crate::app_integrations::build_backup_path;
use crate::error::CoreError;
use crate::storage::{write_atomic, write_atomic_with_mode};

pub const HOOK_BEGIN_MARKER: &str = "# >>> aether-fetch >>>";
pub const HOOK_END_MARKER: &str = "# <<< aether-fetch <<<";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ManagedShell {
    Zsh,
    Bash,
    Fish,
}

impl ManagedShell {
    pub const ALL: [Self; 3] = [Self::Zsh, Self::Bash, Self::Fish];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Zsh => "zsh",
            Self::Bash => "bash",
            Self::Fish => "fish",
        }
    }

    #[must_use]
    pub fn from_shell_env(shell_var: Option<&str>) -> Self {
        let base = shell_var
            .and_then(|s| Path::new(s.trim()).file_name())
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        match base.as_str() {
            "bash" => Self::Bash,
            "fish" => Self::Fish,
            _ => Self::Zsh,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ShellHookPaths {
    pub home_dir: PathBuf,
    pub zdotdir: Option<PathBuf>,
    pub xdg_config_home: Option<PathBuf>,
    pub active_shell: ManagedShell,
}

impl ShellHookPaths {
    pub fn from_env() -> Result<Self, CoreError> {
        let home = env::var("HOME")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from)
            .ok_or(CoreError::MissingXdgDirectory("HOME"))?;
        let zdotdir = env::var("ZDOTDIR")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from);
        let xdg_config_home = env::var("XDG_CONFIG_HOME")
            .ok()
            .filter(|v| !v.trim().is_empty())
            .map(PathBuf::from);
        let active_shell = ManagedShell::from_shell_env(env::var("SHELL").ok().as_deref());
        Ok(Self {
            home_dir: home,
            zdotdir,
            xdg_config_home,
            active_shell,
        })
    }

    #[must_use]
    pub fn rc_path(&self, shell: ManagedShell) -> PathBuf {
        match shell {
            ManagedShell::Zsh => self
                .zdotdir
                .as_deref()
                .unwrap_or(&self.home_dir)
                .join(".zshrc"),
            ManagedShell::Bash => self.home_dir.join(".bashrc"),
            ManagedShell::Fish => self
                .xdg_config_home
                .as_deref()
                .map_or_else(|| self.home_dir.join(".config"), Path::to_path_buf)
                .join("fish")
                .join("config.fish"),
        }
    }

    #[must_use]
    pub fn resolve_targets(&self, target: ShellHookTarget) -> Vec<ManagedShell> {
        match target {
            ShellHookTarget::Auto => vec![self.active_shell],
            ShellHookTarget::Zsh => vec![ManagedShell::Zsh],
            ShellHookTarget::Bash => vec![ManagedShell::Bash],
            ShellHookTarget::Fish => vec![ManagedShell::Fish],
            ShellHookTarget::All => ManagedShell::ALL.to_vec(),
        }
    }
}

#[must_use]
pub fn render_shell_hook_block(shell: ManagedShell) -> String {
    match shell {
        ManagedShell::Zsh | ManagedShell::Bash => format!(
            "{HOOK_BEGIN_MARKER}\n\
if [[ $- == *i* && -t 1 && -z \"${{AETHER_NO_FETCH:-}}\" && -z \"${{NVIM:-}}\" && -z \"${{VSCODE_INJECTION:-}}\" && \"${{TERM_PROGRAM:-}}\" != \"vscode\" && -z \"${{JETBRAINS_IDE:-}}\" && -z \"${{INSIDE_EMACS:-}}\" && -z \"${{ZED_TERM:-}}\" ]]; then\n\
  if command -v aetherctl >/dev/null 2>&1; then\n\
    aetherctl fetch 2>/dev/null || true\n\
  elif [[ -x \"$HOME/.local/bin/aetherctl\" ]]; then\n\
    \"$HOME/.local/bin/aetherctl\" fetch 2>/dev/null || true\n\
  fi\n\
fi\n\
{HOOK_END_MARKER}\n"
        ),
        ManagedShell::Fish => format!(
            "{HOOK_BEGIN_MARKER}\n\
if status is-interactive; and test -t 1; and not set -q AETHER_NO_FETCH; and not set -q NVIM; and not set -q VSCODE_INJECTION; and test \"$TERM_PROGRAM\" != \"vscode\"; and not set -q JETBRAINS_IDE; and not set -q INSIDE_EMACS; and not set -q ZED_TERM\n\
  if type -q aetherctl\n\
    aetherctl fetch 2>/dev/null; or true\n\
  else if test -x \"$HOME/.local/bin/aetherctl\"\n\
    \"$HOME/.local/bin/aetherctl\" fetch 2>/dev/null; or true\n\
  end\n\
end\n\
{HOOK_END_MARKER}\n"
        ),
    }
}

#[must_use]
pub fn has_hook_block(content: &str) -> bool {
    find_hook_span(content).is_some()
}

#[must_use]
pub fn upsert_hook_block(existing: &str, block: &str) -> String {
    if let Some((start, end)) = find_hook_span(existing) {
        let mut out = String::with_capacity(existing.len() + block.len());
        out.push_str(&existing[..start]);
        out.push_str(block);
        out.push_str(&existing[end..]);
        return out;
    }

    if existing.is_empty() {
        return block.to_owned();
    }

    let mut out = String::with_capacity(existing.len() + block.len() + 2);
    out.push_str(existing);
    if !existing.ends_with('\n') {
        out.push('\n');
    }
    if !existing.ends_with("\n\n") {
        out.push('\n');
    }
    out.push_str(block);
    out
}

#[must_use]
pub fn remove_hook_block(existing: &str) -> String {
    let Some((start, end)) = find_hook_span(existing) else {
        return existing.to_owned();
    };
    let before = &existing[..start];
    let after = &existing[end..];
    if before.is_empty() {
        return after.trim_start_matches('\n').to_owned();
    }
    if after.is_empty() {
        let trimmed = before.trim_end_matches('\n');
        if trimmed.is_empty() {
            return String::new();
        }
        return format!("{trimmed}\n");
    }
    let trimmed_before = before.trim_end_matches('\n');
    let trimmed_after = after.trim_start_matches('\n');
    format!("{trimmed_before}\n\n{trimmed_after}")
}

#[must_use]
pub fn inspect_shell_hooks(paths: &ShellHookPaths) -> TerminalFetchHookStatusPayload {
    let mut shells = Vec::with_capacity(ManagedShell::ALL.len());
    let mut active_installed = false;
    for shell in ManagedShell::ALL {
        let rc_path = paths.rc_path(shell);
        let file_exists = rc_path.is_file();
        let installed = fs::read_to_string(&rc_path)
            .ok()
            .is_some_and(|raw| has_hook_block(&raw));
        if shell == paths.active_shell {
            active_installed = installed;
        }
        shells.push(ShellHookEntry {
            shell: shell.as_str().to_owned(),
            rc_path: rc_path.to_string_lossy().into_owned(),
            file_exists,
            installed,
        });
    }
    TerminalFetchHookStatusPayload {
        active_shell: paths.active_shell.as_str().to_owned(),
        active_installed,
        shells,
    }
}

pub fn install_shell_hook(
    paths: &ShellHookPaths,
    target: ShellHookTarget,
) -> Result<TerminalFetchHookStatusPayload, CoreError> {
    for shell in paths.resolve_targets(target) {
        let rc_path = paths.rc_path(shell);
        let (existing, original_mode) = read_existing_rc(&rc_path)?;
        if rc_path.is_file() {
            let backup_path = build_backup_path(&rc_path);
            if !backup_path.exists() {
                write_atomic(&backup_path, existing.as_bytes())?;
            }
        }
        let block = render_shell_hook_block(shell);
        let updated = upsert_hook_block(&existing, &block);
        if updated != existing || !rc_path.exists() {
            write_rc_preserving_mode(&rc_path, updated.as_bytes(), original_mode)?;
        }
    }
    Ok(inspect_shell_hooks(paths))
}

pub fn uninstall_shell_hook(
    paths: &ShellHookPaths,
    target: ShellHookTarget,
) -> Result<TerminalFetchHookStatusPayload, CoreError> {
    for shell in paths.resolve_targets(target) {
        let rc_path = paths.rc_path(shell);
        if !rc_path.is_file() {
            continue;
        }
        let (existing, original_mode) = read_existing_rc(&rc_path)?;
        if !has_hook_block(&existing) {
            continue;
        }
        let updated = remove_hook_block(&existing);
        write_rc_preserving_mode(&rc_path, updated.as_bytes(), original_mode)?;
    }
    Ok(inspect_shell_hooks(paths))
}

fn read_existing_rc(rc_path: &Path) -> Result<(String, Option<u32>), CoreError> {
    if !rc_path.exists() {
        return Ok((String::new(), None));
    }
    let meta = fs::metadata(rc_path).map_err(|source| CoreError::Io {
        path: rc_path.to_path_buf(),
        source,
    })?;
    let mode = meta.permissions().mode() & 0o777;
    let content = fs::read_to_string(rc_path).map_err(|source| CoreError::Io {
        path: rc_path.to_path_buf(),
        source,
    })?;
    Ok((content, Some(mode)))
}

fn write_rc_preserving_mode(
    rc_path: &Path,
    bytes: &[u8],
    mode: Option<u32>,
) -> Result<(), CoreError> {
    if let Some(bits) = mode {
        write_atomic_with_mode(rc_path, bytes, bits)
    } else {
        write_atomic(rc_path, bytes)
    }
}

fn find_hook_span(content: &str) -> Option<(usize, usize)> {
    let mut offset = 0usize;
    let mut start_idx = None;
    for line in content.split_inclusive('\n') {
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if start_idx.is_none() && trimmed == HOOK_BEGIN_MARKER {
            start_idx = Some(offset);
        } else if let Some(begin) = start_idx
            && trimmed == HOOK_END_MARKER
        {
            return Some((begin, offset + line.len()));
        }
        offset += line.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn install_is_idempotent_creates_backup_and_uninstall_restores_user_content()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let home = dir.path().join("home");
        fs::create_dir_all(&home)?;
        let bashrc = home.join(".bashrc");
        let original = "export EDITOR=nvim\nalias ll='ls -la'\n";
        fs::write(&bashrc, original)?;
        fs::set_permissions(&bashrc, fs::Permissions::from_mode(0o640))?;

        let paths = ShellHookPaths {
            home_dir: home.clone(),
            zdotdir: None,
            xdg_config_home: None,
            active_shell: ManagedShell::Bash,
        };

        let status1 = install_shell_hook(&paths, ShellHookTarget::Auto)?;
        assert!(status1.active_installed);
        let backup = build_backup_path(&bashrc);
        assert_eq!(fs::read_to_string(&backup)?, original);
        let first_installed = fs::read_to_string(&bashrc)?;
        assert!(has_hook_block(&first_installed));
        assert_eq!(fs::metadata(&bashrc)?.permissions().mode() & 0o777, 0o640);

        let status2 = install_shell_hook(&paths, ShellHookTarget::Bash)?;
        assert!(status2.active_installed);
        assert_eq!(fs::read_to_string(&bashrc)?, first_installed);

        let status3 = uninstall_shell_hook(&paths, ShellHookTarget::Bash)?;
        assert!(!status3.active_installed);
        assert_eq!(fs::read_to_string(&bashrc)?, original);
        assert_eq!(fs::metadata(&bashrc)?.permissions().mode() & 0o777, 0o640);
        Ok(())
    }

    #[test]
    fn respects_zdotdir_and_xdg_config_home_for_zsh_and_fish()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let zdot = dir.path().join("zdot");
        let xdg_cfg = dir.path().join("xdg_cfg");
        let paths = ShellHookPaths {
            home_dir: dir.path().join("home"),
            zdotdir: Some(zdot.clone()),
            xdg_config_home: Some(xdg_cfg.clone()),
            active_shell: ManagedShell::Zsh,
        };

        let status = install_shell_hook(&paths, ShellHookTarget::All)?;
        assert!(status.active_installed);
        assert!(zdot.join(".zshrc").is_file());
        assert!(paths.home_dir.join(".bashrc").is_file());
        assert!(xdg_cfg.join("fish/config.fish").is_file());
        assert!(status.shells.iter().all(|s| s.installed));
        Ok(())
    }

    #[test]
    fn generated_shell_snippets_pass_native_syntax_checks_when_available()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let cases = [
            (ManagedShell::Zsh, "zsh", "test.zshrc"),
            (ManagedShell::Bash, "bash", "test.bashrc"),
            (ManagedShell::Fish, "fish", "test.fish"),
        ];
        for (shell, bin, file_name) in cases {
            let script_path = dir.path().join(file_name);
            fs::write(&script_path, render_shell_hook_block(shell))?;
            if let Ok(output) = Command::new(bin).arg("-n").arg(&script_path).output() {
                assert!(
                    output.status.success(),
                    "{bin} -n failed: {}",
                    String::from_utf8_lossy(&output.stderr)
                );
            }
        }
        Ok(())
    }
}
