use std::fs;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Duration;

use aether_compositor::{
    CompositorBackend, CompositorBatch, I3ClientColors, I3ThemeConfig, PicomConfig,
    write_i3_theme_conf_atomic, write_picom_conf_atomic,
};
use aether_protocol::{ActiveState, EffectsConfig, HexColor, ThemeMode};
use tokio::process::Command;
use tokio::time::timeout;

use crate::error::DaemonError;

const PICOM_RELOAD_TIMEOUT: Duration = Duration::from_secs(2);
const DARK_INACTIVE_HEX: &str = "#414868";
const DARK_UNFOCUSED_HEX: &str = "#24283b";
const LIGHT_INACTIVE_HEX: &str = "#cbd5e1";
const LIGHT_UNFOCUSED_HEX: &str = "#e2e8f0";
const DARK_TEXT_HEX: &str = "#ffffff";
const LIGHT_TEXT_HEX: &str = "#111827";
const URGENT_HEX: &str = "#f7768e";

pub(super) type ReloadFuture<'a> =
    Pin<Box<dyn Future<Output = Result<(), DaemonError>> + Send + 'a>>;

pub(super) trait PicomReloadRunner: Send + Sync {
    fn reload_pid<'a>(&'a self, pid: u32) -> ReloadFuture<'a>;
}

pub(super) struct SystemPicomReloadRunner;

impl PicomReloadRunner for SystemPicomReloadRunner {
    fn reload_pid<'a>(&'a self, pid: u32) -> ReloadFuture<'a> {
        Box::pin(async move {
            let pid_arg = pid.to_string();
            let mut cmd = Command::new("kill");
            cmd.arg("-USR1").arg(&pid_arg).kill_on_drop(true);
            let status = timeout(PICOM_RELOAD_TIMEOUT, cmd.status())
                .await
                .map_err(|_| DaemonError::Io {
                    path: PathBuf::from("picom-reload"),
                    source: std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "picom reload timed out",
                    ),
                })?
                .map_err(|source| DaemonError::Io {
                    path: PathBuf::from("picom-reload"),
                    source,
                })?;
            if !status.success() {
                return Err(DaemonError::Io {
                    path: PathBuf::from("picom-reload"),
                    source: std::io::Error::other(format!("kill -USR1 {pid_arg} exited {status}")),
                });
            }
            Ok(())
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct I3SyncOutcome {
    pub i3_conf_path: PathBuf,
    pub picom_conf_path: PathBuf,
    pub picom_reloaded_pids: Vec<u32>,
}

fn color_or_fallback(raw: &str, fallback: &HexColor) -> HexColor {
    HexColor::new(raw).unwrap_or_else(|_| fallback.clone())
}

fn make_client_colors(border: &HexColor, text: &HexColor) -> I3ClientColors {
    I3ClientColors {
        border: border.clone(),
        background: border.clone(),
        text: text.clone(),
        indicator: border.clone(),
        child_border: border.clone(),
    }
}

#[must_use]
pub(super) fn build_i3_theme_config(state: &ActiveState) -> I3ThemeConfig {
    let accent = &state.accent_color;
    let (inactive_raw, unfocused_raw, text_raw) = match state.mode {
        ThemeMode::Dark => (DARK_INACTIVE_HEX, DARK_UNFOCUSED_HEX, DARK_TEXT_HEX),
        ThemeMode::Light => (LIGHT_INACTIVE_HEX, LIGHT_UNFOCUSED_HEX, LIGHT_TEXT_HEX),
    };
    let text = color_or_fallback(text_raw, accent);
    let inactive = state
        .secondary_color
        .clone()
        .unwrap_or_else(|| color_or_fallback(inactive_raw, accent));
    let unfocused = state
        .tertiary_color
        .clone()
        .unwrap_or_else(|| color_or_fallback(unfocused_raw, &inactive));
    let urgent = color_or_fallback(URGENT_HEX, accent);
    I3ThemeConfig {
        geometry: state.geometry.clone(),
        focused: make_client_colors(accent, &text),
        focused_inactive: make_client_colors(&inactive, &text),
        unfocused: make_client_colors(&unfocused, &text),
        urgent: make_client_colors(&urgent, &text),
    }
}

#[must_use]
pub(super) fn build_picom_config(state: &ActiveState, effects: &EffectsConfig) -> PicomConfig {
    let mut cfg = PicomConfig::from_theme(&state.geometry, effects);
    if state.eco_mode {
        cfg.blur_enabled = aether_compositor::PicomToggle::Disabled;
        cfg.shadows = aether_compositor::PicomToggle::Disabled;
    }
    cfg
}

#[must_use]
pub(super) fn should_reload_picom(running_pids: &[u32]) -> bool {
    !running_pids.is_empty()
}

fn parse_proc_real_uid(status_text: &str) -> Option<u32> {
    for line in status_text.lines() {
        if let Some(rest) = line.strip_prefix("Uid:") {
            return rest.split_whitespace().next()?.parse::<u32>().ok();
        }
    }
    None
}

#[must_use]
pub(super) fn find_user_picom_pids_in_proc(proc_dir: &Path, target_uid: u32) -> Vec<u32> {
    let Ok(entries) = fs::read_dir(proc_dir) else {
        return Vec::new();
    };
    let mut pids = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        let entry_path = entry.path();
        let Ok(comm) = fs::read_to_string(entry_path.join("comm")) else {
            continue;
        };
        if comm.trim() != "picom" {
            continue;
        }
        let Ok(status) = fs::read_to_string(entry_path.join("status")) else {
            continue;
        };
        if parse_proc_real_uid(&status) == Some(target_uid) {
            pids.push(pid);
        }
    }
    pids.sort_unstable();
    pids
}

pub(super) struct I3SyncRequest<'a> {
    pub output_dir: &'a Path,
    pub theme_cfg: &'a I3ThemeConfig,
    pub picom_cfg: &'a PicomConfig,
    pub batch: &'a CompositorBatch,
    pub backend: &'a dyn CompositorBackend,
    pub proc_dir: &'a Path,
    pub owner_uid: u32,
    pub reload_runner: &'a dyn PicomReloadRunner,
}

pub(super) async fn sync_i3_theme_and_picom(
    req: I3SyncRequest<'_>,
) -> Result<I3SyncOutcome, DaemonError> {
    let i3_conf_path =
        write_i3_theme_conf_atomic(req.output_dir, req.theme_cfg).map_err(|err| {
            DaemonError::Io {
                path: req
                    .output_dir
                    .join(aether_compositor::I3_THEME_CONF_FILENAME),
                source: std::io::Error::other(err.to_string()),
            }
        })?;
    let picom_conf_path =
        write_picom_conf_atomic(req.output_dir, req.picom_cfg).map_err(|err| DaemonError::Io {
            path: req.output_dir.join(aether_compositor::PICOM_CONF_FILENAME),
            source: std::io::Error::other(err.to_string()),
        })?;

    req.backend
        .dispatch_batch(req.batch)
        .await
        .map_err(|err| DaemonError::Io {
            path: PathBuf::from("i3-ipc"),
            source: std::io::Error::other(err.to_string()),
        })?;

    let picom_pids = find_user_picom_pids_in_proc(req.proc_dir, req.owner_uid);
    let mut picom_reloaded_pids = Vec::new();
    if should_reload_picom(&picom_pids) {
        for pid in picom_pids {
            if req.reload_runner.reload_pid(pid).await.is_ok() {
                picom_reloaded_pids.push(pid);
            }
        }
    }

    Ok(I3SyncOutcome {
        i3_conf_path,
        picom_conf_path,
        picom_reloaded_pids,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use aether_compositor::{
        BackendFuture, CompositorAction, CompositorEvent, MonitorTopologyEntry, SurgicalWindowRule,
        WorkspaceSnapshot,
    };
    use aether_protocol::{GeometryConfig, KeyboardLayout, PointerAccelProfile};
    use tempfile::TempDir;

    use super::*;

    struct RecordingBackend {
        dispatched: Arc<Mutex<Vec<String>>>,
    }

    impl CompositorBackend for RecordingBackend {
        fn name(&self) -> &'static str {
            "i3"
        }

        fn dispatch_batch<'a>(&'a self, batch: &'a CompositorBatch) -> BackendFuture<'a, ()> {
            let formatted = aether_compositor::format_i3_batch(batch);
            Box::pin(async move {
                let cmds = formatted?;
                if let Ok(mut guard) = self.dispatched.lock() {
                    guard.extend(cmds);
                }
                Ok(())
            })
        }

        fn apply_surgical_rule<'a>(
            &'a self,
            _rule: &'a SurgicalWindowRule,
        ) -> BackendFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }

        fn set_keyboard_layout<'a>(&'a self, _layout: &'a KeyboardLayout) -> BackendFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }

        fn set_pointer_accel<'a>(&'a self, _profile: PointerAccelProfile) -> BackendFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }

        fn switch_workspace<'a>(&'a self, _id: u32) -> BackendFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }

        fn move_window_to_workspace<'a>(&'a self, _id: u32) -> BackendFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }

        fn query_workspace_snapshot<'a>(&'a self) -> BackendFuture<'a, Option<WorkspaceSnapshot>> {
            Box::pin(async { Ok(None) })
        }

        fn query_monitor_topology<'a>(&'a self) -> BackendFuture<'a, Vec<MonitorTopologyEntry>> {
            Box::pin(async { Ok(Vec::new()) })
        }

        fn clone_event_listener(&self) -> Option<Box<dyn CompositorBackend>> {
            None
        }

        fn next_event<'a>(&'a mut self) -> BackendFuture<'a, Option<CompositorEvent>> {
            Box::pin(async { Ok(None) })
        }
    }

    struct RecordingReloadRunner {
        pids: Arc<Mutex<Vec<u32>>>,
    }

    impl PicomReloadRunner for RecordingReloadRunner {
        fn reload_pid<'a>(&'a self, pid: u32) -> ReloadFuture<'a> {
            Box::pin(async move {
                if let Ok(mut guard) = self.pids.lock() {
                    guard.push(pid);
                }
                Ok(())
            })
        }
    }

    fn seed_proc_entry(
        proc_dir: &Path,
        pid: u32,
        comm: &str,
        uid: u32,
    ) -> Result<(), std::io::Error> {
        let dir = proc_dir.join(pid.to_string());
        fs::create_dir_all(&dir)?;
        fs::write(dir.join("comm"), format!("{comm}\n"))?;
        fs::write(
            dir.join("status"),
            format!("Name:\t{comm}\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\n"),
        )?;
        Ok(())
    }

    #[tokio::test]
    async fn writes_isolated_artifacts_dispatches_batch_and_reloads_only_owned_picom()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = TempDir::new()?;
        let out_dir = tmp.path().join("state/aether/generated/i3");
        let user_i3 = tmp.path().join(".config/i3/config");
        if let Some(parent) = user_i3.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&user_i3, b"personal i3 config\n")?;

        let proc_dir = tmp.path().join("proc");
        seed_proc_entry(&proc_dir, 1001, "picom", 1000)?;
        seed_proc_entry(&proc_dir, 1002, "picom", 1001)?;
        seed_proc_entry(&proc_dir, 1003, "bash", 1000)?;

        let mut state = crate::state::default_state_for_tests()?;
        state.geometry = GeometryConfig {
            rounding: 12,
            border_size: 2,
            gaps_in: 6,
            gaps_out: 10,
        };
        let theme_cfg = build_i3_theme_config(&state);
        let effects = EffectsConfig {
            blur_enabled: true,
            blur_size: 7,
            blur_passes: 2,
            wallpaper_transition: None,
            screen_shader: None,
        };
        let picom_cfg = build_picom_config(&state, &effects);
        let mut batch = CompositorBatch::new();
        batch.push(CompositorAction::ApplyGeometry(state.geometry.clone()));
        batch.push(CompositorAction::SetActiveBorderColor(
            state.accent_color.clone(),
        ));

        let dispatched = Arc::new(Mutex::new(Vec::new()));
        let reloaded = Arc::new(Mutex::new(Vec::new()));
        let backend = RecordingBackend {
            dispatched: Arc::clone(&dispatched),
        };
        let runner = RecordingReloadRunner {
            pids: Arc::clone(&reloaded),
        };

        let outcome = sync_i3_theme_and_picom(I3SyncRequest {
            output_dir: &out_dir,
            theme_cfg: &theme_cfg,
            picom_cfg: &picom_cfg,
            batch: &batch,
            backend: &backend,
            proc_dir: &proc_dir,
            owner_uid: 1000,
            reload_runner: &runner,
        })
        .await?;

        assert_eq!(outcome.i3_conf_path, out_dir.join("aether-theme.conf"));
        assert_eq!(outcome.picom_conf_path, out_dir.join("picom.conf"));
        assert_eq!(outcome.picom_reloaded_pids, vec![1001]);
        assert_eq!(
            reloaded.lock().map(|g| g.clone()).unwrap_or_default(),
            vec![1001]
        );
        let cmds = dispatched.lock().map(|g| g.clone()).unwrap_or_default();
        assert_eq!(cmds.len(), 2);
        assert!(cmds[0].contains("gaps inner all set 6"));
        assert!(cmds[1].starts_with("client.focused "));
        assert!(fs::read_to_string(&outcome.i3_conf_path)?.contains("default_border pixel 2"));
        assert!(fs::read_to_string(&outcome.picom_conf_path)?.contains("corner-radius = 12;"));
        assert_eq!(fs::read(&user_i3)?, b"personal i3 config\n");
        Ok(())
    }

    #[tokio::test]
    async fn skips_picom_reload_when_no_user_picom_is_running()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = TempDir::new()?;
        let out_dir = tmp.path().join("state/aether/generated/i3");
        let proc_dir = tmp.path().join("proc");
        seed_proc_entry(&proc_dir, 2001, "picom", 1001)?;

        let state = crate::state::default_state_for_tests()?;
        let theme_cfg = build_i3_theme_config(&state);
        let effects = EffectsConfig {
            blur_enabled: false,
            blur_size: 4,
            blur_passes: 1,
            wallpaper_transition: None,
            screen_shader: None,
        };
        let picom_cfg = build_picom_config(&state, &effects);
        let batch = CompositorBatch::new();
        let backend = RecordingBackend {
            dispatched: Arc::new(Mutex::new(Vec::new())),
        };
        let reloaded = Arc::new(Mutex::new(Vec::new()));
        let runner = RecordingReloadRunner {
            pids: Arc::clone(&reloaded),
        };

        let outcome = sync_i3_theme_and_picom(I3SyncRequest {
            output_dir: &out_dir,
            theme_cfg: &theme_cfg,
            picom_cfg: &picom_cfg,
            batch: &batch,
            backend: &backend,
            proc_dir: &proc_dir,
            owner_uid: 1000,
            reload_runner: &runner,
        })
        .await?;

        assert!(outcome.picom_reloaded_pids.is_empty());
        assert!(reloaded.lock().map(|g| g.is_empty()).unwrap_or(false));
        assert!(fs::read_to_string(&outcome.picom_conf_path)?.contains("blur-background = false;"));
        Ok(())
    }

    #[test]
    fn eco_mode_disables_picom_blur_and_shadows_and_light_mode_uses_dark_text()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut dark = crate::state::default_state_for_tests()?;
        dark.mode = ThemeMode::Dark;
        dark.eco_mode = true;
        let effects = EffectsConfig {
            blur_enabled: true,
            blur_size: 8,
            blur_passes: 2,
            wallpaper_transition: None,
            screen_shader: None,
        };
        let picom_eco = aether_compositor::render_picom_conf(&build_picom_config(&dark, &effects));
        assert!(picom_eco.contains("blur-background = false;"));
        assert!(picom_eco.contains("shadow = false;"));

        let mut light = dark;
        light.mode = ThemeMode::Light;
        light.eco_mode = false;
        let i3_light = aether_compositor::render_i3_theme_conf(&build_i3_theme_config(&light));
        assert!(i3_light.contains("#111827"));
        let picom_light =
            aether_compositor::render_picom_conf(&build_picom_config(&light, &effects));
        assert!(picom_light.contains("blur-background = true;"));
        assert!(picom_light.contains("shadow = true;"));
        Ok(())
    }

    #[test]
    fn i3_is_selected_only_when_no_wayland_socket_is_present() {
        use crate::server::transport::{CompositorEnvSnapshot, select_compositor_kind_from_env};
        use aether_protocol::EditionId;

        let wayland = CompositorEnvSnapshot {
            wayland_display: Some("wayland-1"),
            i3_sock: Some("/tmp/i3.sock"),
            ..CompositorEnvSnapshot::default()
        };
        assert!(select_compositor_kind_from_env(&wayland).is_none());

        let x11 = CompositorEnvSnapshot {
            i3_sock: Some("/tmp/i3.sock"),
            ..CompositorEnvSnapshot::default()
        };
        assert!(select_compositor_kind_from_env(&x11).is_some());
        let env_snap = aether_core::EditionEnvSnapshot {
            i3sock: Some("/tmp/i3.sock".to_owned()),
            ..aether_core::EditionEnvSnapshot::default()
        };
        assert_eq!(
            aether_core::resolve_edition_from_env(&env_snap),
            Some(EditionId::I3)
        );
    }
}
