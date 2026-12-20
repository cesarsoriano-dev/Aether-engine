//! Universal & auto-detected application theme synchronization for Aether Engine v2.1.
//!
//! Architecture:
//! - **Layer 1 (`IntegrationTier::SystemStandard`)**: Universal desktop standards (`XDG Portal`,
//!   `Universal Palette` exports `palette.json`/`colors.sh`/`base16.yaml`, `GTK3`, `GTK4`, and
//!   `Qt5ct`/`Qt6ct` when installed).
//! - **Layer 2 (`IntegrationTier::DetectedApp`)**: Auto-detected terminals, editors, and system
//!   monitors (`Ghostty`, `Kitty`, `Alacritty`, `Foot`, `WezTerm`, `Neovim`, `Zed`, `Helix`,
//!   `VS Code`, `btop`) via the polymorphic `AppAdapter` trait.
//!
//! Never creates junk directories or symlinks for applications not installed on the user's machine.
//! Pre-existing regular user files are safely backed up to `<file>.aether.bak`.

use std::env;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use aether_protocol::{
    AppIntegrationEntry, AppIntegrationTarget, IntegrationPresence, IntegrationTier,
};

use crate::error::CoreError;
use crate::storage::XdgPaths;

static SYMLINK_SEQ: AtomicU64 = AtomicU64::new(0);

/// Polymorphic adapter contract for universal system standards and auto-detected applications.
pub trait AppAdapter: Send + Sync {
    /// Target identifier reported over IPC.
    fn target(&self) -> AppIntegrationTarget;

    /// Classification layer (`SystemStandard` or `DetectedApp`).
    fn tier(&self) -> IntegrationTier {
        self.target().tier()
    }

    /// Inspects installation and link presence without modifying disk.
    fn inspect(&self, config_home: &Path, xdg: &XdgPaths, path_env: &str) -> AppIntegrationEntry;

    /// Synchronizes links/artifacts ONLY when applicable and installed.
    fn sync(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError>;
}

/// Virtual adapter for `org.freedesktop.portal.Settings` managed natively by `aetherd`.
struct XdgPortalAdapter;

impl AppAdapter for XdgPortalAdapter {
    fn target(&self) -> AppIntegrationTarget {
        AppIntegrationTarget::XdgPortal
    }

    fn inspect(&self, _config_home: &Path, xdg: &XdgPaths, _path_env: &str) -> AppIntegrationEntry {
        AppIntegrationEntry {
            target: self.target(),
            tier: self.tier(),
            presence: IntegrationPresence::InstalledAndLinked,
            config_path: "org.freedesktop.portal.Settings".to_owned(),
            generated_path: xdg
                .state_generated_dir()
                .join("palette.json")
                .to_string_lossy()
                .into_owned(),
        }
    }

    fn sync(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError> {
        Ok(self.inspect(config_home, xdg, path_env))
    }
}

/// Adapter verifying universal palette exports (`palette.json`, `colors.sh`, `base16.yaml`).
struct UniversalPaletteAdapter;

impl AppAdapter for UniversalPaletteAdapter {
    fn target(&self) -> AppIntegrationTarget {
        AppIntegrationTarget::UniversalPalette
    }

    fn inspect(&self, _config_home: &Path, xdg: &XdgPaths, _path_env: &str) -> AppIntegrationEntry {
        let base = xdg.state_generated_dir();
        let all_ready = ["palette.json", "colors.sh", "base16.yaml"]
            .into_iter()
            .all(|name| base.join(name).is_file());
        let presence = if all_ready {
            IntegrationPresence::InstalledAndLinked
        } else {
            IntegrationPresence::InstalledPending
        };
        AppIntegrationEntry {
            target: self.target(),
            tier: self.tier(),
            presence,
            config_path: base.to_string_lossy().into_owned(),
            generated_path: base.join("palette.json").to_string_lossy().into_owned(),
        }
    }

    fn sync(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError> {
        Ok(self.inspect(config_home, xdg, path_env))
    }
}

/// Strategy describing whether a symlink adapter is always active or requires host detection.
#[derive(Debug, Clone, Copy)]
enum DetectionPolicy {
    AlwaysActive,
    ProbeEnvironment {
        binaries: &'static [&'static str],
        config_dir: &'static str,
    },
}

/// Symlink-backed adapter used for GTK3/4, Qt5ct/Qt6ct, and all auto-detected user apps.
struct SymlinkAppAdapter {
    target: AppIntegrationTarget,
    config_rel: &'static str,
    generated_rel: &'static str,
    policy: DetectionPolicy,
}

impl SymlinkAppAdapter {
    fn is_installed(&self, config_home: &Path, path_env: &str) -> bool {
        match self.policy {
            DetectionPolicy::AlwaysActive => true,
            DetectionPolicy::ProbeEnvironment {
                binaries,
                config_dir,
            } => {
                config_home.join(config_dir).exists()
                    || binaries
                        .iter()
                        .any(|bin| binary_exists_in_path(bin, path_env))
            }
        }
    }

    fn build_entry(
        &self,
        config_path: &Path,
        generated_path: &Path,
        presence: IntegrationPresence,
    ) -> AppIntegrationEntry {
        AppIntegrationEntry {
            target: self.target,
            tier: self.tier(),
            presence,
            config_path: config_path.to_string_lossy().into_owned(),
            generated_path: generated_path.to_string_lossy().into_owned(),
        }
    }
}

impl AppAdapter for SymlinkAppAdapter {
    fn target(&self) -> AppIntegrationTarget {
        self.target
    }

    fn inspect(&self, config_home: &Path, xdg: &XdgPaths, path_env: &str) -> AppIntegrationEntry {
        let config_path = config_home.join(self.config_rel);
        let generated_path = xdg.state_generated_dir().join(self.generated_rel);

        let presence = if !self.is_installed(config_home, path_env) {
            IntegrationPresence::NotInstalled
        } else if is_linked_to(&config_path, &generated_path) {
            IntegrationPresence::InstalledAndLinked
        } else {
            IntegrationPresence::InstalledPending
        };

        self.build_entry(&config_path, &generated_path, presence)
    }

    fn sync(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError> {
        let config_path = config_home.join(self.config_rel);
        let generated_path = xdg.state_generated_dir().join(self.generated_rel);

        if !self.is_installed(config_home, path_env) {
            return Ok(self.build_entry(
                &config_path,
                &generated_path,
                IntegrationPresence::NotInstalled,
            ));
        }

        ensure_atomic_symlink(&config_path, &generated_path)?;
        Ok(self.build_entry(
            &config_path,
            &generated_path,
            IntegrationPresence::InstalledAndLinked,
        ))
    }
}

fn default_adapters() -> Vec<Box<dyn AppAdapter>> {
    let mut adapters = system_standard_adapters();
    adapters.extend(detected_app_adapters());
    adapters
}

fn system_standard_adapters() -> Vec<Box<dyn AppAdapter>> {
    vec![
        Box::new(XdgPortalAdapter),
        Box::new(UniversalPaletteAdapter),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Gtk3,
            config_rel: "gtk-3.0/gtk.css",
            generated_rel: "gtk-theme.css",
            policy: DetectionPolicy::AlwaysActive,
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Gtk4,
            config_rel: "gtk-4.0/gtk.css",
            generated_rel: "gtk-theme.css",
            policy: DetectionPolicy::AlwaysActive,
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Qt5ct,
            config_rel: "qt5ct/colors/aether.conf",
            generated_rel: "qtct.conf",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["qt5ct"],
                config_dir: "qt5ct",
            },
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Qt6ct,
            config_rel: "qt6ct/colors/aether.conf",
            generated_rel: "qtct.conf",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["qt6ct"],
                config_dir: "qt6ct",
            },
        }),
    ]
}

fn detected_app_adapters() -> Vec<Box<dyn AppAdapter>> {
    vec![
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Ghostty,
            config_rel: "ghostty/themes/aether",
            generated_rel: "ghostty.conf",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["ghostty"],
                config_dir: "ghostty",
            },
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Kitty,
            config_rel: "kitty/themes/aether.conf",
            generated_rel: "editors/kitty.conf",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["kitty"],
                config_dir: "kitty",
            },
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Alacritty,
            config_rel: "alacritty/themes/aether.toml",
            generated_rel: "editors/alacritty.toml",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["alacritty"],
                config_dir: "alacritty",
            },
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Foot,
            config_rel: "foot/themes/aether.ini",
            generated_rel: "editors/foot.ini",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["foot"],
                config_dir: "foot",
            },
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Wezterm,
            config_rel: "wezterm/colors/aether.lua",
            generated_rel: "editors/wezterm.lua",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["wezterm"],
                config_dir: "wezterm",
            },
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Neovim,
            config_rel: "nvim/colors/aether.lua",
            generated_rel: "editors/neovim.lua",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["nvim"],
                config_dir: "nvim",
            },
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Zed,
            config_rel: "zed/themes/aether.json",
            generated_rel: "editors/zed.json",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["zed", "zeditor"],
                config_dir: "zed",
            },
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Helix,
            config_rel: "helix/themes/aether.toml",
            generated_rel: "editors/helix.toml",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["hx", "helix"],
                config_dir: "helix",
            },
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Vscode,
            config_rel: "Code/User/aether-theme.json",
            generated_rel: "editors/vscode.json",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["code", "codium", "code-oss"],
                config_dir: "Code",
            },
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Btop,
            config_rel: "btop/themes/aether.theme",
            generated_rel: "editors/btop.theme",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["btop"],
                config_dir: "btop",
            },
        }),
    ]
}

/// Resolves `$XDG_CONFIG_HOME` or falls back to `$HOME/.config`.
pub fn resolve_config_home() -> Result<PathBuf, CoreError> {
    if let Ok(value) = env::var("XDG_CONFIG_HOME")
        && !value.is_empty()
    {
        return Ok(PathBuf::from(value));
    }

    let home = env::var("HOME")
        .ok()
        .filter(|value| !value.is_empty())
        .ok_or(CoreError::MissingXdgDirectory("XDG_CONFIG_HOME"))?;
    Ok(PathBuf::from(home).join(".config"))
}

/// Inspects universal standards and detected applications using an explicit `PATH` string.
#[must_use]
pub fn inspect_app_integrations_in(
    config_home: &Path,
    xdg: &XdgPaths,
    path_env: &str,
) -> Vec<AppIntegrationEntry> {
    default_adapters()
        .iter()
        .map(|adapter| adapter.inspect(config_home, xdg, path_env))
        .collect()
}

/// Synchronizes universal standards and ONLY installed applications using an explicit `PATH`.
pub fn sync_app_integrations_in(
    config_home: &Path,
    xdg: &XdgPaths,
    path_env: &str,
) -> Result<Vec<AppIntegrationEntry>, CoreError> {
    let adapters = default_adapters();
    let mut entries = Vec::with_capacity(adapters.len());
    for adapter in &adapters {
        entries.push(adapter.sync(config_home, xdg, path_env)?);
    }
    Ok(entries)
}

/// Inspects current symlink status for all universal standards and auto-detected applications.
#[must_use]
pub fn inspect_app_integrations(config_home: &Path, xdg: &XdgPaths) -> Vec<AppIntegrationEntry> {
    let path_env = env::var("PATH").unwrap_or_default();
    inspect_app_integrations_in(config_home, xdg, &path_env)
}

/// Atomically links universal standards and ONLY detected applications into `$XDG_STATE_HOME/aether/generated/`.
/// Any pre-existing regular file at a config destination is backed up to `<file>.aether.bak`.
pub fn sync_app_integrations(
    config_home: &Path,
    xdg: &XdgPaths,
) -> Result<Vec<AppIntegrationEntry>, CoreError> {
    let path_env = env::var("PATH").unwrap_or_default();
    sync_app_integrations_in(config_home, xdg, &path_env)
}

fn binary_exists_in_path(binary_name: &str, path_env: &str) -> bool {
    if path_env.is_empty() {
        return false;
    }
    env::split_paths(path_env).any(|dir| {
        let candidate = dir.join(binary_name);
        candidate.is_file()
    })
}

fn is_linked_to(link_path: &Path, expected_target: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(link_path) else {
        return false;
    };
    if !meta.file_type().is_symlink() {
        return false;
    }
    fs::read_link(link_path)
        .map(|actual| actual == expected_target)
        .unwrap_or(false)
}

fn ensure_atomic_symlink(link_path: &Path, generated_target: &Path) -> Result<(), CoreError> {
    if is_linked_to(link_path, generated_target) {
        return Ok(());
    }

    let parent = link_path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| CoreError::Io {
        path: parent.to_path_buf(),
        source,
    })?;

    if let Ok(meta) = fs::symlink_metadata(link_path)
        && !meta.file_type().is_symlink()
    {
        let backup_path = build_backup_path(link_path);
        fs::rename(link_path, &backup_path).map_err(|source| CoreError::Io {
            path: link_path.to_path_buf(),
            source,
        })?;
    }

    let tmp_link = build_temp_symlink_path(parent, link_path);
    let _ = fs::remove_file(&tmp_link);
    symlink(generated_target, &tmp_link).map_err(|source| CoreError::Io {
        path: tmp_link.clone(),
        source,
    })?;

    if let Err(source) = fs::rename(&tmp_link, link_path) {
        let _ = fs::remove_file(&tmp_link);
        return Err(CoreError::Io {
            path: link_path.to_path_buf(),
            source,
        });
    }

    Ok(())
}

fn build_backup_path(original: &Path) -> PathBuf {
    let mut os = original.as_os_str().to_os_string();
    os.push(".aether.bak");
    PathBuf::from(os)
}

fn build_temp_symlink_path(parent: &Path, target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("aether");
    let pid = std::process::id();
    let seq = SYMLINK_SEQ.fetch_add(1, Ordering::Relaxed);
    parent.join(format!(".{name}.link.{pid}.{seq}"))
}
