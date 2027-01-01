use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use aether_protocol::{EffectsConfig, GeometryConfig, KeyboardLayout, PointerAccelProfile};
use tokio::process::Command;

use crate::backend::{
    BackendFuture, CompositorBackend, CompositorBatch, CompositorEvent, MonitorTopologyEntry,
    SurgicalWindowRule, WorkspaceSnapshot,
};
use crate::error::CompositorError;
use crate::i3_config::{PICOM_CONF_FILENAME, PicomConfig, PicomToggle, render_picom_conf};
use crate::labwc_config::{StackingThemeInput, render_openbox_themerc};

const COMPOSITOR_NAME: &str = "openbox";
const OPENBOX_BIN: &str = "openbox";
const OPENBOX_TIMEOUT: Duration = Duration::from_secs(3);
pub const OPENBOX_THEME_NAME: &str = "Aether";
pub const OPENBOX_THEME_SUBPATH: &str = "Aether/openbox-3/themerc";
static OPENBOX_TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[must_use]
pub fn openbox_theme_path(generated_openbox_dir: &Path) -> PathBuf {
    generated_openbox_dir.join(OPENBOX_THEME_SUBPATH)
}

#[must_use]
pub fn openbox_opt_in_symlink_path(data_home: &Path) -> PathBuf {
    data_home.join("themes").join(OPENBOX_THEME_SUBPATH)
}

fn write_file_atomic_with_dir_sync(
    target: &Path,
    content: &str,
) -> Result<PathBuf, CompositorError> {
    let parent = target
        .parent()
        .ok_or_else(|| CompositorError::ProtocolReply {
            compositor: COMPOSITOR_NAME,
            detail: "missing parent directory for openbox theme file".to_owned(),
        })?;
    fs::create_dir_all(parent).map_err(|source| CompositorError::SocketIo {
        path: parent.to_path_buf(),
        source,
    })?;
    let seq = OPENBOX_TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let tmp_path = parent.join(format!(".openbox.tmp.{}.{seq}", std::process::id()));
    let write_res = (|| -> Result<(), std::io::Error> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp_path)?;
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(source) = write_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(CompositorError::SocketIo {
            path: tmp_path,
            source,
        });
    }
    if let Err(source) = fs::rename(&tmp_path, target) {
        let _ = fs::remove_file(&tmp_path);
        return Err(CompositorError::SocketIo {
            path: target.to_path_buf(),
            source,
        });
    }
    let dir = File::open(parent).map_err(|source| CompositorError::SocketIo {
        path: parent.to_path_buf(),
        source,
    })?;
    dir.sync_all().map_err(|source| CompositorError::SocketIo {
        path: parent.to_path_buf(),
        source,
    })?;
    Ok(target.to_path_buf())
}

pub fn write_openbox_themerc_atomic(
    generated_openbox_dir: &Path,
    input: &StackingThemeInput,
) -> Result<PathBuf, CompositorError> {
    let target = openbox_theme_path(generated_openbox_dir);
    let rendered = render_openbox_themerc(input);
    write_file_atomic_with_dir_sync(&target, &rendered)
}

#[must_use]
pub fn build_openbox_picom_config(
    geometry: &GeometryConfig,
    effects: &EffectsConfig,
    eco_mode: bool,
) -> PicomConfig {
    let mut cfg = PicomConfig::from_theme(geometry, effects);
    if eco_mode {
        cfg.blur_enabled = PicomToggle::Disabled;
        cfg.shadows = PicomToggle::Disabled;
    }
    cfg
}

pub fn write_openbox_picom_atomic(
    generated_openbox_dir: &Path,
    geometry: &GeometryConfig,
    effects: &EffectsConfig,
    eco_mode: bool,
) -> Result<PathBuf, CompositorError> {
    let target = generated_openbox_dir.join(PICOM_CONF_FILENAME);
    let cfg = build_openbox_picom_config(geometry, effects, eco_mode);
    write_file_atomic_with_dir_sync(&target, &render_picom_conf(&cfg))
}

pub trait OpenboxTransport: Send + Sync {
    fn reconfigure<'a>(&'a self) -> BackendFuture<'a, ()>;
}

#[derive(Debug, Default)]
pub struct SystemOpenboxTransport;

impl OpenboxTransport for SystemOpenboxTransport {
    fn reconfigure<'a>(&'a self) -> BackendFuture<'a, ()> {
        Box::pin(async move {
            let mut cmd = Command::new(OPENBOX_BIN);
            cmd.arg("--reconfigure")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .kill_on_drop(true);
            let status = tokio::time::timeout(OPENBOX_TIMEOUT, cmd.status())
                .await
                .map_err(|_| CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: "openbox --reconfigure timed out".to_owned(),
                })?
                .map_err(|err| CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: format!("openbox execution failed: {err}"),
                })?;
            if !status.success() {
                return Err(CompositorError::ProtocolReply {
                    compositor: COMPOSITOR_NAME,
                    detail: format!("openbox --reconfigure exited with {status}"),
                });
            }
            Ok(())
        })
    }
}

pub struct OpenboxBackend {
    transport: Box<dyn OpenboxTransport>,
}

impl OpenboxBackend {
    #[must_use]
    pub fn with_transport(transport: Box<dyn OpenboxTransport>) -> Self {
        Self { transport }
    }

    pub async fn sync_theme(
        &self,
        generated_openbox_dir: &Path,
        input: &StackingThemeInput,
        geometry: &GeometryConfig,
        effects: &EffectsConfig,
        eco_mode: bool,
    ) -> Result<(PathBuf, PathBuf), CompositorError> {
        let themerc = write_openbox_themerc_atomic(generated_openbox_dir, input)?;
        let picom = write_openbox_picom_atomic(generated_openbox_dir, geometry, effects, eco_mode)?;
        self.transport.reconfigure().await?;
        Ok((themerc, picom))
    }
}

impl CompositorBackend for OpenboxBackend {
    fn name(&self) -> &'static str {
        COMPOSITOR_NAME
    }

    fn dispatch_batch<'a>(&'a self, _batch: &'a CompositorBatch) -> BackendFuture<'a, ()> {
        self.transport.reconfigure()
    }

    fn apply_surgical_rule<'a>(&'a self, _rule: &'a SurgicalWindowRule) -> BackendFuture<'a, ()> {
        Box::pin(async {
            Err(CompositorError::UnsupportedCapability {
                compositor: COMPOSITOR_NAME,
                capability: "surgical_window_rule",
            })
        })
    }

    fn set_keyboard_layout<'a>(&'a self, _layout: &'a KeyboardLayout) -> BackendFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn set_pointer_accel<'a>(&'a self, _profile: PointerAccelProfile) -> BackendFuture<'a, ()> {
        Box::pin(async { Ok(()) })
    }

    fn switch_workspace<'a>(&'a self, _id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async {
            Err(CompositorError::UnsupportedCapability {
                compositor: COMPOSITOR_NAME,
                capability: "switch_workspace",
            })
        })
    }

    fn move_window_to_workspace<'a>(&'a self, _id: u32) -> BackendFuture<'a, ()> {
        Box::pin(async {
            Err(CompositorError::UnsupportedCapability {
                compositor: COMPOSITOR_NAME,
                capability: "move_window_to_workspace",
            })
        })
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    use aether_protocol::{HexColor, ThemeMode};

    use super::*;

    struct CountingOpenboxTransport {
        reconfigures: Arc<AtomicUsize>,
    }

    impl OpenboxTransport for CountingOpenboxTransport {
        fn reconfigure<'a>(&'a self) -> BackendFuture<'a, ()> {
            let counter = Arc::clone(&self.reconfigures);
            Box::pin(async move {
                counter.fetch_add(1, Ordering::Relaxed);
                Ok(())
            })
        }
    }

    #[test]
    fn reuses_shared_themerc_renderer_for_dark_and_light() -> Result<(), CompositorError> {
        let dark =
            StackingThemeInput::from_mode_and_accent(ThemeMode::Dark, HexColor::new("#7aa2f7")?);
        let light =
            StackingThemeInput::from_mode_and_accent(ThemeMode::Light, HexColor::new("#1d4ed8")?);
        let d_out = render_openbox_themerc(&dark);
        let l_out = render_openbox_themerc(&light);
        assert!(d_out.contains("window.active.title.bg.color: #1e2030"));
        assert!(l_out.contains("window.active.title.bg.color: #f4f1ea"));
        assert_eq!(
            openbox_opt_in_symlink_path(Path::new("/home/u/.local/share")),
            PathBuf::from("/home/u/.local/share/themes/Aether/openbox-3/themerc")
        );
        Ok(())
    }

    #[tokio::test]
    async fn sync_theme_writes_isolated_files_and_triggers_reconfigure()
    -> Result<(), Box<dyn std::error::Error>> {
        let counter = Arc::new(AtomicUsize::new(0));
        let backend = OpenboxBackend::with_transport(Box::new(CountingOpenboxTransport {
            reconfigures: Arc::clone(&counter),
        }));
        let dir = std::env::temp_dir().join(format!("aether-openbox-test-{}", std::process::id()));
        let input =
            StackingThemeInput::from_mode_and_accent(ThemeMode::Dark, HexColor::new("#7aa2f7")?);
        let geom = GeometryConfig {
            rounding: 8,
            border_size: 2,
            gaps_in: 6,
            gaps_out: 10,
        };
        let fx = EffectsConfig {
            blur_enabled: true,
            blur_size: 6,
            blur_passes: 2,
            wallpaper_transition: None,
            screen_shader: None,
        };
        let (themerc, picom) = backend.sync_theme(&dir, &input, &geom, &fx, false).await?;
        assert!(themerc.ends_with(OPENBOX_THEME_SUBPATH));
        assert!(picom.ends_with(PICOM_CONF_FILENAME));
        assert!(themerc.is_file());
        assert!(picom.is_file());
        assert_eq!(counter.load(Ordering::Relaxed), 1);
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[test]
    fn eco_mode_disables_blur_and_shadows_in_openbox_picom() {
        let geom = GeometryConfig {
            rounding: 6,
            border_size: 1,
            gaps_in: 4,
            gaps_out: 8,
        };
        let fx = EffectsConfig {
            blur_enabled: true,
            blur_size: 8,
            blur_passes: 2,
            wallpaper_transition: None,
            screen_shader: None,
        };
        let eco_text = render_picom_conf(&build_openbox_picom_config(&geom, &fx, true));
        assert!(eco_text.contains("blur-background = false;"));
        assert!(eco_text.contains("shadow = false;"));
        let std_text = render_picom_conf(&build_openbox_picom_config(&geom, &fx, false));
        assert!(std_text.contains("blur-background = true;"));
        assert!(std_text.contains("shadow = true;"));
    }

    #[tokio::test]
    async fn tiling_only_operations_return_unsupported_capability() {
        let backend = OpenboxBackend::with_transport(Box::new(CountingOpenboxTransport {
            reconfigures: Arc::new(AtomicUsize::new(0)),
        }));
        assert!(matches!(
            backend.switch_workspace(2).await,
            Err(CompositorError::UnsupportedCapability {
                compositor: "openbox",
                capability: "switch_workspace",
            })
        ));
        assert!(matches!(
            backend.move_window_to_workspace(2).await,
            Err(CompositorError::UnsupportedCapability {
                compositor: "openbox",
                capability: "move_window_to_workspace",
            })
        ));
    }
}
