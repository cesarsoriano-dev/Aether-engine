use std::env;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use aether_core::{
    collect_dev_hud_snapshot, parse_container_ps_count, parse_git_status_porcelain_branch,
    truncate_dev_hud_for_ipc, validate_repo_dir,
};
use aether_protocol::{DevHudContainerRuntime, DevHudGitStatus, DevHudPayload, DevHudPortEntry};
use tokio::process::Command;

pub const DEV_HUD_REFRESH_INTERVAL: Duration = Duration::from_secs(10);
const COMMAND_TIMEOUT: Duration = Duration::from_secs(3);

fn resolve_repo_candidate_from(
    override_env: Option<&str>,
    home_env: Option<&str>,
) -> Option<PathBuf> {
    if let Some(raw) = override_env
        && !raw.is_empty()
    {
        let candidate = PathBuf::from(raw);
        if validate_repo_dir(&candidate) {
            return Some(candidate);
        }
    }
    if let Some(home) = home_env
        && !home.is_empty()
    {
        let fallback = PathBuf::from(home).join("aether-engine");
        if validate_repo_dir(&fallback) {
            return Some(fallback);
        }
    }
    None
}

#[must_use]
pub fn resolve_dev_hud_repo_dir_with_override(configured: Option<&str>) -> Option<PathBuf> {
    if let Some(raw) = configured.map(str::trim).filter(|s| !s.is_empty()) {
        let candidate = PathBuf::from(raw);
        if validate_repo_dir(&candidate) {
            return Some(candidate);
        }
    }
    let override_env = env::var("AETHER_DEV_HUD_REPO").ok();
    let home_env = env::var("HOME").ok();
    resolve_repo_candidate_from(override_env.as_deref(), home_env.as_deref())
}

#[must_use]
pub fn resolve_dev_hud_repo_dir() -> Option<PathBuf> {
    resolve_dev_hud_repo_dir_with_override(None)
}

async fn run_command_stdout(program: &str, args: &[&str]) -> Option<String> {
    let future = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(COMMAND_TIMEOUT, future)
        .await
        .ok()?
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok()
}

async fn query_container_runtime(runtime: &str, socket_present: bool) -> DevHudContainerRuntime {
    if !socket_present {
        return DevHudContainerRuntime {
            runtime: runtime.to_owned(),
            available: false,
            running_count: 0,
        };
    }
    match run_command_stdout(runtime, &["ps", "-q"]).await {
        Some(stdout) => DevHudContainerRuntime {
            runtime: runtime.to_owned(),
            available: true,
            running_count: parse_container_ps_count(&stdout),
        },
        None => DevHudContainerRuntime {
            runtime: runtime.to_owned(),
            available: false,
            running_count: 0,
        },
    }
}

async fn query_git_status(repo_dir: &Path) -> Option<DevHudGitStatus> {
    let repo_arg = repo_dir.to_str()?;
    let repo_name = repo_dir
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("repo");
    let stdout = run_command_stdout(
        "git",
        &["-C", repo_arg, "status", "--porcelain=v2", "--branch"],
    )
    .await?;
    Some(parse_git_status_porcelain_branch(repo_name, &stdout))
}

pub async fn collect_dev_hud_payload() -> DevHudPayload {
    collect_dev_hud_payload_for_repo(None).await
}

pub async fn collect_dev_hud_payload_for_repo(configured_repo: Option<&str>) -> DevHudPayload {
    let snapshot = tokio::task::spawn_blocking(collect_dev_hud_snapshot)
        .await
        .ok();
    let (listening_ports, docker_socket, podman_socket) = match snapshot {
        Some(snap) => {
            let has_docker = snap
                .container_sockets
                .iter()
                .any(|entry| entry.runtime == "docker");
            let has_podman = snap
                .container_sockets
                .iter()
                .any(|entry| entry.runtime == "podman");
            let ports = snap
                .listening_ports
                .into_iter()
                .map(|entry| DevHudPortEntry {
                    bind_addr: entry.bind_addr,
                    port: entry.port,
                })
                .collect();
            (ports, has_docker, has_podman)
        }
        None => (Vec::new(), false, false),
    };

    let repo_dir = resolve_dev_hud_repo_dir_with_override(configured_repo);
    let git_future = async {
        match repo_dir.as_deref() {
            Some(dir) => query_git_status(dir).await,
            None => None,
        }
    };
    let (docker, podman, git) = tokio::join!(
        query_container_runtime("docker", docker_socket),
        query_container_runtime("podman", podman_socket),
        git_future
    );

    let mut payload = DevHudPayload {
        listening_ports,
        containers: vec![docker, podman],
        git,
    };
    truncate_dev_hud_for_ipc(&mut payload);
    payload
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::tempdir;

    use super::*;

    #[test]
    fn resolves_repo_override_or_home_fallback_only_with_git_dir() -> Result<(), std::io::Error> {
        let dir = tempdir()?;
        let override_repo = dir.path().join("custom");
        fs::create_dir_all(override_repo.join(".git"))?;
        let home_dir = dir.path().join("home");
        let fallback_repo = home_dir.join("aether-engine");
        fs::create_dir_all(fallback_repo.join(".git"))?;

        let chosen_override =
            resolve_repo_candidate_from(override_repo.to_str(), home_dir.to_str());
        assert_eq!(chosen_override.as_deref(), Some(override_repo.as_path()));

        let chosen_fallback =
            resolve_repo_candidate_from(dir.path().join("missing").to_str(), home_dir.to_str());
        assert_eq!(chosen_fallback.as_deref(), Some(fallback_repo.as_path()));

        let none_found = resolve_repo_candidate_from(None, dir.path().join("empty").to_str());
        assert_eq!(none_found, None);
        Ok(())
    }
}
