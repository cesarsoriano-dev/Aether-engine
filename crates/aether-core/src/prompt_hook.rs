use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use aether_protocol::{ShellHookEntry, ShellHookTarget, TerminalFetchHookStatusPayload};

use crate::app_integrations::build_backup_path;
use crate::error::CoreError;
use crate::shell_hook::{ManagedShell, ShellHookPaths};
use crate::storage::{write_atomic, write_atomic_with_mode};

pub const PROMPT_HOOK_BEGIN_MARKER: &str = "# >>> aether-prompt >>>";
pub const PROMPT_HOOK_END_MARKER: &str = "# <<< aether-prompt <<<";

#[must_use]
pub fn render_prompt_hook_block(shell: ManagedShell) -> String {
    match shell {
        ManagedShell::Zsh => format!(
            "{PROMPT_HOOK_BEGIN_MARKER}\n\
if [[ $- == *i* && -z \"${{AETHER_NO_PROMPT:-}}\" ]]; then\n\
  _aether_state_gen=\"${{XDG_STATE_HOME:-$HOME/.local/state}}/aether/generated\"\n\
  if command -v starship >/dev/null 2>&1 && [[ -f \"$_aether_state_gen/starship.toml\" ]]; then\n\
    export STARSHIP_CONFIG=\"$_aether_state_gen/starship.toml\"\n\
    eval \"$(starship init zsh)\"\n\
  elif [[ -f \"$_aether_state_gen/prompt-fallback.zsh\" ]]; then\n\
    source \"$_aether_state_gen/prompt-fallback.zsh\"\n\
  fi\n\
  unset _aether_state_gen\n\
fi\n\
{PROMPT_HOOK_END_MARKER}\n"
        ),
        ManagedShell::Bash => format!(
            "{PROMPT_HOOK_BEGIN_MARKER}\n\
if [[ $- == *i* && -z \"${{AETHER_NO_PROMPT:-}}\" ]]; then\n\
  _aether_state_gen=\"${{XDG_STATE_HOME:-$HOME/.local/state}}/aether/generated\"\n\
  if command -v starship >/dev/null 2>&1 && [[ -f \"$_aether_state_gen/starship.toml\" ]]; then\n\
    export STARSHIP_CONFIG=\"$_aether_state_gen/starship.toml\"\n\
    eval \"$(starship init bash)\"\n\
  elif [[ -f \"$_aether_state_gen/prompt-fallback.bash\" ]]; then\n\
    source \"$_aether_state_gen/prompt-fallback.bash\"\n\
  fi\n\
  unset _aether_state_gen\n\
fi\n\
{PROMPT_HOOK_END_MARKER}\n"
        ),
        ManagedShell::Fish => format!(
            "{PROMPT_HOOK_BEGIN_MARKER}\n\
if status is-interactive; and not set -q AETHER_NO_PROMPT\n\
  set -l _aether_state_home (set -q XDG_STATE_HOME; and echo $XDG_STATE_HOME; or echo \"$HOME/.local/state\")\n\
  set -l _aether_state_gen \"$_aether_state_home/aether/generated\"\n\
  if type -q starship; and test -f \"$_aether_state_gen/starship.toml\"\n\
    set -gx STARSHIP_CONFIG \"$_aether_state_gen/starship.toml\"\n\
    starship init fish | source\n\
  else if test -f \"$_aether_state_gen/prompt-fallback.fish\"\n\
    source \"$_aether_state_gen/prompt-fallback.fish\"\n\
  end\n\
end\n\
{PROMPT_HOOK_END_MARKER}\n"
        ),
    }
}

#[must_use]
pub fn has_prompt_hook_block(content: &str) -> bool {
    find_prompt_hook_span(content).is_some()
}

#[must_use]
pub fn upsert_prompt_hook_block(existing: &str, block: &str) -> String {
    if let Some((start, end)) = find_prompt_hook_span(existing) {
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
pub fn remove_prompt_hook_block(existing: &str) -> String {
    let Some((start, end)) = find_prompt_hook_span(existing) else {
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
pub fn inspect_prompt_hooks(paths: &ShellHookPaths) -> TerminalFetchHookStatusPayload {
    let mut shells = Vec::with_capacity(ManagedShell::ALL.len());
    let mut active_installed = false;
    for shell in ManagedShell::ALL {
        let rc_path = paths.rc_path(shell);
        let file_exists = rc_path.is_file();
        let installed = fs::read_to_string(&rc_path)
            .ok()
            .is_some_and(|raw| has_prompt_hook_block(&raw));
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

pub fn install_prompt_hook(
    paths: &ShellHookPaths,
    target: ShellHookTarget,
) -> Result<TerminalFetchHookStatusPayload, CoreError> {
    for shell in paths.resolve_targets(target) {
        let rc_path = paths.rc_path(shell);
        let (existing, original_mode) = read_existing_file(&rc_path)?;
        if rc_path.is_file() {
            let backup_path = build_backup_path(&rc_path);
            if !backup_path.exists() {
                write_atomic(&backup_path, existing.as_bytes())?;
            }
        }
        let block = render_prompt_hook_block(shell);
        let updated = upsert_prompt_hook_block(&existing, &block);
        if updated != existing || !rc_path.exists() {
            write_preserving_mode(&rc_path, updated.as_bytes(), original_mode)?;
        }
    }
    Ok(inspect_prompt_hooks(paths))
}

pub fn uninstall_prompt_hook(
    paths: &ShellHookPaths,
    target: ShellHookTarget,
) -> Result<TerminalFetchHookStatusPayload, CoreError> {
    for shell in paths.resolve_targets(target) {
        let rc_path = paths.rc_path(shell);
        if !rc_path.is_file() {
            continue;
        }
        let (existing, original_mode) = read_existing_file(&rc_path)?;
        if !has_prompt_hook_block(&existing) {
            continue;
        }
        let updated = remove_prompt_hook_block(&existing);
        write_preserving_mode(&rc_path, updated.as_bytes(), original_mode)?;
    }
    Ok(inspect_prompt_hooks(paths))
}

fn read_existing_file(path: &Path) -> Result<(String, Option<u32>), CoreError> {
    if !path.is_file() {
        return Ok((String::new(), None));
    }
    let meta = fs::metadata(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mode = meta.permissions().mode() & 0o7777;
    let content = fs::read_to_string(path).map_err(|source| CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok((content, Some(mode)))
}

fn write_preserving_mode(path: &Path, bytes: &[u8], mode: Option<u32>) -> Result<(), CoreError> {
    match mode {
        Some(m) => write_atomic_with_mode(path, bytes, m),
        None => write_atomic(path, bytes),
    }
}

fn find_prompt_hook_span(content: &str) -> Option<(usize, usize)> {
    let start = content.find(PROMPT_HOOK_BEGIN_MARKER)?;
    let rest = &content[start..];
    let end_rel = rest.find(PROMPT_HOOK_END_MARKER)?;
    let mut end = start + end_rel + PROMPT_HOOK_END_MARKER.len();
    if content.as_bytes().get(end) == Some(&b'\r') {
        end += 1;
    }
    if content.as_bytes().get(end) == Some(&b'\n') {
        end += 1;
    }
    Some((start, end))
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn install_reinstall_idempotent_and_uninstall_byte_exact_with_zdotdir()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let home = dir.path().join("home");
        let zdotdir = home.join(".config/zsh");
        fs::create_dir_all(&zdotdir)?;
        let zshrc = zdotdir.join(".zshrc");
        let original = "export EDITOR=nvim\nalias ll='ls -la'\n";
        fs::write(&zshrc, original)?;

        let paths = ShellHookPaths {
            home_dir: home.clone(),
            zdotdir: Some(zdotdir.clone()),
            xdg_config_home: Some(home.join(".config")),
            active_shell: ManagedShell::Zsh,
        };

        let status1 = install_prompt_hook(&paths, ShellHookTarget::Auto)?;
        assert!(status1.active_installed);
        let backup = build_backup_path(&zshrc);
        assert!(backup.is_file());
        assert_eq!(fs::read_to_string(&backup)?, original);

        let after_first = fs::read_to_string(&zshrc)?;
        assert!(after_first.contains(PROMPT_HOOK_BEGIN_MARKER));
        assert!(after_first.contains("STARSHIP_CONFIG"));
        assert!(after_first.contains("prompt-fallback.zsh"));

        let _status2 = install_prompt_hook(&paths, ShellHookTarget::Auto)?;
        assert_eq!(fs::read_to_string(&zshrc)?, after_first);
        assert_eq!(fs::read_to_string(&backup)?, original);

        let status3 = uninstall_prompt_hook(&paths, ShellHookTarget::Auto)?;
        assert!(!status3.active_installed);
        assert_eq!(fs::read_to_string(&zshrc)?, original);
        Ok(())
    }

    #[test]
    fn prompt_hook_blocks_pass_native_shell_syntax_checks() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = tempdir()?;
        for (shell, bin) in [
            (ManagedShell::Zsh, "zsh"),
            (ManagedShell::Bash, "bash"),
            (ManagedShell::Fish, "fish"),
        ] {
            let block = render_prompt_hook_block(shell);
            let path = dir.path().join(format!("hook.{}", shell.as_str()));
            fs::write(&path, &block)?;
            if let Ok(out) = Command::new(bin).arg("-n").arg(&path).output() {
                assert!(
                    out.status.success(),
                    "{bin} -n failed: {}",
                    String::from_utf8_lossy(&out.stderr)
                );
            }
        }
        Ok(())
    }
}
