use std::env;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use aether_protocol::{
    AppIntegrationEntry, AppIntegrationTarget, IntegrationPresence, IntegrationTier,
};

use crate::error::CoreError;
use crate::layer3_adapters::{
    FIREFOX_STYLESHEET_HINT, OBSIDIAN_SNIPPET_HINT, STARSHIP_OPT_IN_HINT,
    home_dir_from_config_home, resolve_mozilla_userchrome_target, resolve_obsidian_snippet_target,
};
use crate::storage::XdgPaths;

static SYMLINK_SEQ: AtomicU64 = AtomicU64::new(0);

pub trait AppAdapter: Send + Sync {
    fn target(&self) -> AppIntegrationTarget;

    fn tier(&self) -> IntegrationTier {
        self.target().tier()
    }

    fn inspect(&self, config_home: &Path, xdg: &XdgPaths, path_env: &str) -> AppIntegrationEntry;

    fn sync(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError>;

    fn rollback(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError>;
}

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
            opt_in_only: false,
            hint: None,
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

    fn rollback(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError> {
        Ok(self.inspect(config_home, xdg, path_env))
    }
}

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
            opt_in_only: false,
            hint: None,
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

    fn rollback(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError> {
        Ok(self.inspect(config_home, xdg, path_env))
    }
}

#[derive(Debug, Clone, Copy)]
enum DetectionPolicy {
    AlwaysActive,
    ProbeEnvironment {
        binaries: &'static [&'static str],
        config_dir: &'static str,
    },
}

struct SymlinkAppAdapter {
    target: AppIntegrationTarget,
    config_rel: &'static str,
    generated_rel: &'static str,
    policy: DetectionPolicy,
    hint: Option<&'static str>,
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
            opt_in_only: self.target.is_opt_in_only(),
            hint: self.hint.map(str::to_owned),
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

    fn rollback(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError> {
        let config_path = config_home.join(self.config_rel);
        let generated_path = xdg.state_generated_dir().join(self.generated_rel);

        let _ = rollback_atomic_symlink(&config_path, &generated_path)?;
        Ok(self.inspect(config_home, xdg, path_env))
    }
}

enum DynamicPathKind {
    Firefox { is_zen: bool },
    Obsidian,
}

struct DynamicLayer3Adapter {
    target: AppIntegrationTarget,
    generated_rel: &'static str,
    kind: DynamicPathKind,
    hint: &'static str,
}

impl DynamicLayer3Adapter {
    fn resolve_target_path(&self, config_home: &Path) -> Option<PathBuf> {
        match self.kind {
            DynamicPathKind::Firefox { is_zen } => {
                let home = home_dir_from_config_home(config_home);
                resolve_mozilla_userchrome_target(config_home, home.as_deref(), is_zen)
            }
            DynamicPathKind::Obsidian => resolve_obsidian_snippet_target(config_home),
        }
    }

    fn build_entry(
        &self,
        config_path: Option<&Path>,
        generated_path: &Path,
        presence: IntegrationPresence,
    ) -> AppIntegrationEntry {
        AppIntegrationEntry {
            target: self.target,
            tier: self.tier(),
            presence,
            config_path: config_path
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default(),
            generated_path: generated_path.to_string_lossy().into_owned(),
            opt_in_only: self.target.is_opt_in_only(),
            hint: Some(self.hint.to_owned()),
        }
    }
}

impl AppAdapter for DynamicLayer3Adapter {
    fn target(&self) -> AppIntegrationTarget {
        self.target
    }

    fn inspect(&self, config_home: &Path, xdg: &XdgPaths, _path_env: &str) -> AppIntegrationEntry {
        let generated_path = xdg.state_generated_dir().join(self.generated_rel);
        let Some(target_path) = self.resolve_target_path(config_home) else {
            return self.build_entry(None, &generated_path, IntegrationPresence::NotInstalled);
        };
        let presence = if is_linked_to(&target_path, &generated_path) {
            IntegrationPresence::InstalledAndLinked
        } else {
            IntegrationPresence::InstalledPending
        };
        self.build_entry(Some(&target_path), &generated_path, presence)
    }

    fn sync(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        _path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError> {
        let generated_path = xdg.state_generated_dir().join(self.generated_rel);
        let Some(target_path) = self.resolve_target_path(config_home) else {
            return Ok(self.build_entry(None, &generated_path, IntegrationPresence::NotInstalled));
        };
        ensure_atomic_symlink(&target_path, &generated_path)?;
        Ok(self.build_entry(
            Some(&target_path),
            &generated_path,
            IntegrationPresence::InstalledAndLinked,
        ))
    }

    fn rollback(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError> {
        let generated_path = xdg.state_generated_dir().join(self.generated_rel);
        if let Some(target_path) = self.resolve_target_path(config_home) {
            let _ = rollback_atomic_symlink(&target_path, &generated_path)?;
        }
        Ok(self.inspect(config_home, xdg, path_env))
    }
}

fn default_adapters() -> Vec<Box<dyn AppAdapter>> {
    let mut adapters = system_standard_adapters();
    adapters.extend(detected_app_adapters());
    adapters.extend(layer3_app_adapters());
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
            hint: Some("@import url(\"gtk.css\"); (isolated: generated/apps/gtk-theme.css)"),
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Gtk4,
            config_rel: "gtk-4.0/gtk.css",
            generated_rel: "gtk-theme.css",
            policy: DetectionPolicy::AlwaysActive,
            hint: Some("@import url(\"gtk.css\"); (isolated: generated/apps/gtk-theme.css)"),
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Qt5ct,
            config_rel: "qt5ct/colors/aether.conf",
            generated_rel: "qtct.conf",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["qt5ct"],
                config_dir: "qt5ct",
            },
            hint: Some(
                "color_scheme_path=~/.config/qt5ct/colors/aether.conf (Kvantum: apps/aether.kvconfig)",
            ),
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Qt6ct,
            config_rel: "qt6ct/colors/aether.conf",
            generated_rel: "qtct.conf",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["qt6ct"],
                config_dir: "qt6ct",
            },
            hint: Some(
                "color_scheme_path=~/.config/qt6ct/colors/aether.conf (Kvantum: apps/aether.kvconfig)",
            ),
        }),
    ]
}

fn probe_symlink(
    target: AppIntegrationTarget,
    config_rel: &'static str,
    generated_rel: &'static str,
    binaries: &'static [&'static str],
    config_dir: &'static str,
    hint: Option<&'static str>,
) -> Box<dyn AppAdapter> {
    Box::new(SymlinkAppAdapter {
        target,
        config_rel,
        generated_rel,
        policy: DetectionPolicy::ProbeEnvironment {
            binaries,
            config_dir,
        },
        hint,
    })
}

struct KonsoleColorSchemeAdapter;

impl KonsoleColorSchemeAdapter {
    fn resolve_paths(config_home: &Path, xdg: &XdgPaths) -> (PathBuf, PathBuf) {
        let data_dir = home_dir_from_config_home(config_home)
            .map(|h| h.join(".local/share/konsole"))
            .unwrap_or_else(|| config_home.join("konsole"));
        (
            data_dir.join("Aether.colorscheme"),
            xdg.state_generated_dir()
                .join("editors/konsole.colorscheme"),
        )
    }

    fn is_installed(config_home: &Path, path_env: &str) -> bool {
        let konsole_dir = home_dir_from_config_home(config_home)
            .map(|h| h.join(".local/share/konsole"))
            .unwrap_or_else(|| config_home.join("konsole"));
        konsole_dir.exists() || binary_exists_in_path("konsole", path_env)
    }
}

impl AppAdapter for KonsoleColorSchemeAdapter {
    fn target(&self) -> AppIntegrationTarget {
        AppIntegrationTarget::Konsole
    }

    fn inspect(&self, config_home: &Path, xdg: &XdgPaths, path_env: &str) -> AppIntegrationEntry {
        let (config_path, generated_path) = Self::resolve_paths(config_home, xdg);
        let presence = if !Self::is_installed(config_home, path_env) {
            IntegrationPresence::NotInstalled
        } else if is_linked_to(&config_path, &generated_path) {
            IntegrationPresence::InstalledAndLinked
        } else {
            IntegrationPresence::InstalledPending
        };
        AppIntegrationEntry {
            target: self.target(),
            tier: self.tier(),
            presence,
            config_path: config_path.to_string_lossy().into_owned(),
            generated_path: generated_path.to_string_lossy().into_owned(),
            opt_in_only: false,
            hint: Some("Select 'Aether' color scheme in Konsole Profile Appearance".to_owned()),
        }
    }

    fn sync(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError> {
        let (config_path, generated_path) = Self::resolve_paths(config_home, xdg);
        if !Self::is_installed(config_home, path_env) {
            return Ok(self.inspect(config_home, xdg, path_env));
        }
        ensure_atomic_symlink(&config_path, &generated_path)?;
        Ok(self.inspect(config_home, xdg, path_env))
    }

    fn rollback(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError> {
        let (config_path, generated_path) = Self::resolve_paths(config_home, xdg);
        let _ = rollback_atomic_symlink(&config_path, &generated_path)?;
        Ok(self.inspect(config_home, xdg, path_env))
    }
}

const GHOSTTY_BLOCK_BEGIN: &str = "# >>> aether-ghostty >>>";
const GHOSTTY_BLOCK_END: &str = "# <<< aether-ghostty <<<";

struct GhosttyAppAdapter;

impl GhosttyAppAdapter {
    fn is_installed(config_home: &Path, path_env: &str) -> bool {
        config_home.join("ghostty").exists() || binary_exists_in_path("ghostty", path_env)
    }

    fn theme_link_path(config_home: &Path) -> PathBuf {
        config_home.join("ghostty/themes/aether")
    }

    fn config_file_path(config_home: &Path) -> PathBuf {
        let dir = config_home.join("ghostty");
        let modern = dir.join("config.ghostty");
        let legacy = dir.join("config");
        if modern.exists() || !legacy.exists() {
            modern
        } else {
            legacy
        }
    }

    fn render_managed_block(xdg: &XdgPaths) -> String {
        let window_conf = xdg.state_generated_dir().join("ghostty-window.conf");
        format!(
            "{GHOSTTY_BLOCK_BEGIN}\ntheme = aether\nconfig-file = ?{}\n{GHOSTTY_BLOCK_END}\n",
            window_conf.to_string_lossy()
        )
    }

    fn has_managed_block(config_path: &Path) -> bool {
        fs::read_to_string(config_path)
            .ok()
            .is_some_and(|raw| find_ghostty_block_span(&raw).is_some())
    }
}

fn find_ghostty_block_span(content: &str) -> Option<(usize, usize)> {
    let start = content.find(GHOSTTY_BLOCK_BEGIN)?;
    let rest = &content[start..];
    let end_rel = rest.find(GHOSTTY_BLOCK_END)?;
    let mut end = start + end_rel + GHOSTTY_BLOCK_END.len();
    if content.as_bytes().get(end) == Some(&b'\r') {
        end += 1;
    }
    if content.as_bytes().get(end) == Some(&b'\n') {
        end += 1;
    }
    Some((start, end))
}

fn upsert_ghostty_block(existing: &str, block: &str) -> String {
    if let Some((start, end)) = find_ghostty_block_span(existing) {
        let mut out = String::with_capacity(existing.len() + block.len());
        out.push_str(&existing[..start]);
        out.push_str(block);
        out.push_str(&existing[end..]);
        return out;
    }
    if existing.is_empty() {
        return block.to_owned();
    }
    if let Some(insert_pos) = find_first_user_window_override(existing) {
        let mut out = String::with_capacity(existing.len() + block.len() + 2);
        out.push_str(&existing[..insert_pos]);
        if !existing[..insert_pos].is_empty() && !existing[..insert_pos].ends_with('\n') {
            out.push('\n');
        }
        out.push_str(block);
        out.push('\n');
        out.push_str(&existing[insert_pos..]);
        return out;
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

fn find_first_user_window_override(content: &str) -> Option<usize> {
    let mut offset = 0usize;
    for line in content.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if !trimmed.starts_with('#')
            && (trimmed.starts_with("window-decoration")
                || trimmed.starts_with("background-opacity"))
        {
            return Some(offset);
        }
        offset += line.len();
    }
    None
}

fn remove_ghostty_block(existing: &str) -> String {
    let Some((start, end)) = find_ghostty_block_span(existing) else {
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
    format!(
        "{}\n\n{}",
        before.trim_end_matches('\n'),
        after.trim_start_matches('\n')
    )
}

impl AppAdapter for GhosttyAppAdapter {
    fn target(&self) -> AppIntegrationTarget {
        AppIntegrationTarget::Ghostty
    }

    fn inspect(&self, config_home: &Path, xdg: &XdgPaths, path_env: &str) -> AppIntegrationEntry {
        let link_path = Self::theme_link_path(config_home);
        let generated_path = xdg.state_generated_dir().join("ghostty.conf");
        let config_path = Self::config_file_path(config_home);

        let presence = if !Self::is_installed(config_home, path_env) {
            IntegrationPresence::NotInstalled
        } else if is_linked_to(&link_path, &generated_path) && Self::has_managed_block(&config_path)
        {
            IntegrationPresence::InstalledAndLinked
        } else {
            IntegrationPresence::InstalledPending
        };

        AppIntegrationEntry {
            target: self.target(),
            tier: self.tier(),
            presence,
            config_path: config_path.to_string_lossy().into_owned(),
            generated_path: generated_path.to_string_lossy().into_owned(),
            opt_in_only: false,
            hint: Some("theme = aether (isolated: generated/apps/ghostty.conf)".to_owned()),
        }
    }

    fn sync(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError> {
        if !Self::is_installed(config_home, path_env) {
            return Ok(self.inspect(config_home, xdg, path_env));
        }

        let link_path = Self::theme_link_path(config_home);
        let generated_path = xdg.state_generated_dir().join("ghostty.conf");
        ensure_atomic_symlink(&link_path, &generated_path)?;

        let config_path = Self::config_file_path(config_home);
        let existing = if config_path.is_file() {
            let content = fs::read_to_string(&config_path).map_err(|source| CoreError::Io {
                path: config_path.clone(),
                source,
            })?;
            let backup_path = build_backup_path(&config_path);
            if !backup_path.exists() {
                crate::storage::write_atomic(&backup_path, content.as_bytes())?;
            }
            content
        } else {
            String::new()
        };

        let block = Self::render_managed_block(xdg);
        let updated = upsert_ghostty_block(&existing, &block);
        if updated != existing || !config_path.exists() {
            crate::storage::write_atomic(&config_path, updated.as_bytes())?;
        }

        Ok(self.inspect(config_home, xdg, path_env))
    }

    fn rollback(
        &self,
        config_home: &Path,
        xdg: &XdgPaths,
        path_env: &str,
    ) -> Result<AppIntegrationEntry, CoreError> {
        let link_path = Self::theme_link_path(config_home);
        let generated_path = xdg.state_generated_dir().join("ghostty.conf");
        let _ = rollback_atomic_symlink(&link_path, &generated_path)?;

        let config_path = Self::config_file_path(config_home);
        if config_path.is_file() {
            let existing = fs::read_to_string(&config_path).map_err(|source| CoreError::Io {
                path: config_path.clone(),
                source,
            })?;
            if find_ghostty_block_span(&existing).is_some() {
                let updated = remove_ghostty_block(&existing);
                crate::storage::write_atomic(&config_path, updated.as_bytes())?;
            }
        }

        Ok(self.inspect(config_home, xdg, path_env))
    }
}

fn detected_app_adapters() -> Vec<Box<dyn AppAdapter>> {
    vec![
        Box::new(GhosttyAppAdapter),
        probe_symlink(
            AppIntegrationTarget::Kitty,
            "kitty/themes/aether.conf",
            "editors/kitty.conf",
            &["kitty"],
            "kitty",
            Some("include themes/aether.conf"),
        ),
        probe_symlink(
            AppIntegrationTarget::Alacritty,
            "alacritty/themes/aether.toml",
            "editors/alacritty.toml",
            &["alacritty"],
            "alacritty",
            Some("general.import = [\"~/.config/alacritty/themes/aether.toml\"]"),
        ),
        probe_symlink(
            AppIntegrationTarget::Foot,
            "foot/themes/aether.ini",
            "editors/foot.ini",
            &["foot"],
            "foot",
            None,
        ),
        probe_symlink(
            AppIntegrationTarget::Wezterm,
            "wezterm/colors/aether.lua",
            "editors/wezterm.lua",
            &["wezterm"],
            "wezterm",
            None,
        ),
        Box::new(KonsoleColorSchemeAdapter),
        probe_symlink(
            AppIntegrationTarget::Neovim,
            "nvim/colors/aether.lua",
            "editors/neovim.lua",
            &["nvim"],
            "nvim",
            Some("vim.cmd.colorscheme('aether')"),
        ),
        probe_symlink(
            AppIntegrationTarget::Zed,
            "zed/themes/aether.json",
            "editors/zed.json",
            &["zed", "zeditor"],
            "zed",
            None,
        ),
        probe_symlink(
            AppIntegrationTarget::Helix,
            "helix/themes/aether.toml",
            "editors/helix.toml",
            &["hx", "helix"],
            "helix",
            None,
        ),
        probe_symlink(
            AppIntegrationTarget::Vscode,
            "Code/User/aether-theme.json",
            "editors/vscode.json",
            &["code", "codium", "code-oss"],
            "Code",
            None,
        ),
        probe_symlink(
            AppIntegrationTarget::Btop,
            "btop/themes/aether.theme",
            "editors/btop.theme",
            &["btop"],
            "btop",
            Some("color_theme = \"~/.config/btop/themes/aether.theme\""),
        ),
    ]
}

fn layer3_app_adapters() -> Vec<Box<dyn AppAdapter>> {
    vec![
        Box::new(DynamicLayer3Adapter {
            target: AppIntegrationTarget::Firefox,
            generated_rel: "layer3/firefox-userChrome.css",
            kind: DynamicPathKind::Firefox { is_zen: false },
            hint: FIREFOX_STYLESHEET_HINT,
        }),
        Box::new(DynamicLayer3Adapter {
            target: AppIntegrationTarget::Zen,
            generated_rel: "layer3/firefox-userChrome.css",
            kind: DynamicPathKind::Firefox { is_zen: true },
            hint: FIREFOX_STYLESHEET_HINT,
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Spicetify,
            config_rel: "spicetify/Themes/Aether/color.ini",
            generated_rel: "layer3/spicetify-color.ini",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["spicetify"],
                config_dir: "spicetify",
            },
            hint: None,
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Vesktop,
            config_rel: "vesktop/themes/aether.theme.css",
            generated_rel: "layer3/vesktop-aether.theme.css",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["vesktop"],
                config_dir: "vesktop",
            },
            hint: None,
        }),
        Box::new(DynamicLayer3Adapter {
            target: AppIntegrationTarget::Obsidian,
            generated_rel: "layer3/obsidian-aether.css",
            kind: DynamicPathKind::Obsidian,
            hint: OBSIDIAN_SNIPPET_HINT,
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Zellij,
            config_rel: "zellij/themes/aether.kdl",
            generated_rel: "layer3/zellij-aether.kdl",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["zellij"],
                config_dir: "zellij",
            },
            hint: None,
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Tmux,
            config_rel: "tmux/aether.conf",
            generated_rel: "layer3/tmux-aether.conf",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["tmux"],
                config_dir: "tmux",
            },
            hint: None,
        }),
        Box::new(SymlinkAppAdapter {
            target: AppIntegrationTarget::Starship,
            config_rel: "starship.toml",
            generated_rel: "layer3/starship-aether.toml",
            policy: DetectionPolicy::ProbeEnvironment {
                binaries: &["starship"],
                config_dir: "starship.toml",
            },
            hint: Some(STARSHIP_OPT_IN_HINT),
        }),
    ]
}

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

pub fn sync_app_integrations_in(
    config_home: &Path,
    xdg: &XdgPaths,
    path_env: &str,
) -> Result<Vec<AppIntegrationEntry>, CoreError> {
    let _ = crate::rollback::create_state_snapshot(xdg, "pre-app-sync");
    let adapters = default_adapters();
    let mut entries = Vec::with_capacity(adapters.len());
    for adapter in &adapters {
        if adapter.target().is_opt_in_only() {
            entries.push(adapter.inspect(config_home, xdg, path_env));
        } else {
            entries.push(adapter.sync(config_home, xdg, path_env)?);
        }
    }
    Ok(entries)
}

pub fn sync_app_integration_target_in(
    config_home: &Path,
    xdg: &XdgPaths,
    path_env: &str,
    target: AppIntegrationTarget,
) -> Result<Vec<AppIntegrationEntry>, CoreError> {
    let _ = crate::rollback::create_state_snapshot(xdg, "pre-app-sync");
    let adapters = default_adapters();
    let mut entries = Vec::with_capacity(adapters.len());
    for adapter in &adapters {
        if adapter.target() == target {
            entries.push(adapter.sync(config_home, xdg, path_env)?);
        } else {
            entries.push(adapter.inspect(config_home, xdg, path_env));
        }
    }
    Ok(entries)
}

pub fn rollback_app_integration_target_in(
    config_home: &Path,
    xdg: &XdgPaths,
    path_env: &str,
    target: AppIntegrationTarget,
) -> Result<Vec<AppIntegrationEntry>, CoreError> {
    let adapters = default_adapters();
    let mut entries = Vec::with_capacity(adapters.len());
    for adapter in &adapters {
        if adapter.target() == target {
            entries.push(adapter.rollback(config_home, xdg, path_env)?);
        } else {
            entries.push(adapter.inspect(config_home, xdg, path_env));
        }
    }
    Ok(entries)
}

pub fn rollback_all_app_integrations_in(
    config_home: &Path,
    xdg: &XdgPaths,
    path_env: &str,
) -> Result<Vec<AppIntegrationEntry>, CoreError> {
    let adapters = default_adapters();
    let mut entries = Vec::with_capacity(adapters.len());
    for adapter in &adapters {
        entries.push(adapter.rollback(config_home, xdg, path_env)?);
    }
    Ok(entries)
}

pub fn prune_dangling_aether_symlinks_in(
    config_home: &Path,
    xdg: &XdgPaths,
) -> Result<usize, CoreError> {
    let generated_root = xdg.state_generated_dir();
    let mut pruned = 0usize;
    for entry in inspect_app_integrations_in(config_home, xdg, "") {
        if entry.config_path.is_empty() {
            continue;
        }
        let link_path = PathBuf::from(&entry.config_path);
        let Ok(meta) = fs::symlink_metadata(&link_path) else {
            continue;
        };
        if !meta.file_type().is_symlink() {
            continue;
        }
        let Ok(target) = fs::read_link(&link_path) else {
            continue;
        };
        if target.starts_with(generated_root) && !target.exists() {
            let _ = rollback_atomic_symlink(&link_path, &target)?;
            pruned = pruned.saturating_add(1);
        }
    }
    Ok(pruned)
}

#[must_use]
pub fn inspect_app_integrations(config_home: &Path, xdg: &XdgPaths) -> Vec<AppIntegrationEntry> {
    let path_env = env::var("PATH").unwrap_or_default();
    inspect_app_integrations_in(config_home, xdg, &path_env)
}

pub fn sync_app_integrations(
    config_home: &Path,
    xdg: &XdgPaths,
) -> Result<Vec<AppIntegrationEntry>, CoreError> {
    let path_env = env::var("PATH").unwrap_or_default();
    sync_app_integrations_in(config_home, xdg, &path_env)
}

pub fn sync_app_integration_target(
    config_home: &Path,
    xdg: &XdgPaths,
    target: AppIntegrationTarget,
) -> Result<Vec<AppIntegrationEntry>, CoreError> {
    let path_env = env::var("PATH").unwrap_or_default();
    sync_app_integration_target_in(config_home, xdg, &path_env, target)
}

pub fn rollback_app_integration_target(
    config_home: &Path,
    xdg: &XdgPaths,
    target: AppIntegrationTarget,
) -> Result<Vec<AppIntegrationEntry>, CoreError> {
    let path_env = env::var("PATH").unwrap_or_default();
    rollback_app_integration_target_in(config_home, xdg, &path_env, target)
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

pub fn ensure_atomic_symlink(link_path: &Path, generated_target: &Path) -> Result<(), CoreError> {
    if is_linked_to(link_path, generated_target) {
        return Ok(());
    }

    let parent = link_path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|source| CoreError::Io {
        path: parent.to_path_buf(),
        source,
    })?;

    if fs::symlink_metadata(link_path).is_ok() {
        let backup_path = build_backup_path(link_path);
        if fs::symlink_metadata(&backup_path).is_err() {
            fs::rename(link_path, &backup_path).map_err(|source| CoreError::Io {
                path: link_path.to_path_buf(),
                source,
            })?;
        }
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

pub fn rollback_atomic_symlink(
    link_path: &Path,
    expected_target: &Path,
) -> Result<bool, CoreError> {
    if !is_linked_to(link_path, expected_target) {
        return Ok(false);
    }

    fs::remove_file(link_path).map_err(|source| CoreError::Io {
        path: link_path.to_path_buf(),
        source,
    })?;

    let backup_path = build_backup_path(link_path);
    if fs::symlink_metadata(&backup_path).is_ok() {
        fs::rename(&backup_path, link_path).map_err(|source| CoreError::Io {
            path: backup_path,
            source,
        })?;
    }

    Ok(true)
}

#[must_use]
pub fn build_backup_path(original: &Path) -> PathBuf {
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

#[cfg(test)]
mod terminal_integration_tests {
    use tempfile::tempdir;

    use super::*;
    use crate::color::{OklchColor, derive_palette_with_overrides};
    use crate::templates::{TemplateContext, render_all_templates, write_rendered_templates};

    #[test]
    fn syncs_all_terminal_integrations_including_konsole_without_hyde_paths()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let home = dir.path().join("home");
        let config_home = home.join(".config");
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));

        for sub in ["ghostty", "kitty", "alacritty", "foot", "wezterm"] {
            fs::create_dir_all(config_home.join(sub))?;
        }
        fs::create_dir_all(home.join(".local/share/konsole"))?;

        let theme_id = aether_protocol::ThemeId::new("evergreen")?;
        let palette = derive_palette_with_overrides(
            OklchColor::new(0.58, 0.13, 150.0),
            aether_protocol::ThemeMode::Dark,
            None,
        )?;
        let ctx =
            TemplateContext::from_palette(&theme_id, aether_protocol::ThemeMode::Dark, &palette);
        let rendered = render_all_templates(&ctx)?;
        assert!(rendered.konsole_colorscheme.contains("[Background]"));
        assert!(
            rendered
                .konsole_colorscheme
                .contains("Description=Aether Engine (evergreen)")
        );
        assert!(!rendered.kitty_conf.to_ascii_lowercase().contains("hyde"));
        assert!(!rendered.ghostty_conf.to_ascii_lowercase().contains("hyde"));
        write_rendered_templates(&xdg, &rendered)?;

        let synced = sync_app_integrations_in(&config_home, &xdg, "")?;
        let expected_targets = [
            AppIntegrationTarget::Ghostty,
            AppIntegrationTarget::Kitty,
            AppIntegrationTarget::Alacritty,
            AppIntegrationTarget::Foot,
            AppIntegrationTarget::Wezterm,
            AppIntegrationTarget::Konsole,
        ];
        for target in expected_targets {
            let entry = synced.iter().find(|e| e.target == target);
            assert!(entry.is_some(), "missing entry for {target:?}");
            if let Some(item) = entry {
                assert_eq!(item.presence, IntegrationPresence::InstalledAndLinked);
                assert!(!item.config_path.to_ascii_lowercase().contains("hyde"));
            }
        }

        let ghostty_cfg = config_home.join("ghostty/config.ghostty");
        let ghostty_raw = fs::read_to_string(&ghostty_cfg)?;
        assert!(ghostty_raw.contains("theme = aether"));
        assert!(ghostty_raw.contains("ghostty-window.conf"));

        let rolled_ghostty = rollback_app_integration_target_in(
            &config_home,
            &xdg,
            "",
            AppIntegrationTarget::Ghostty,
        )?;
        assert!(matches!(
            rolled_ghostty.iter().find(|e| e.target == AppIntegrationTarget::Ghostty),
            Some(entry) if entry.presence == IntegrationPresence::InstalledPending
        ));
        assert!(!fs::read_to_string(&ghostty_cfg)?.contains(GHOSTTY_BLOCK_BEGIN));

        let rolled = rollback_app_integration_target_in(
            &config_home,
            &xdg,
            "",
            AppIntegrationTarget::Konsole,
        )?;
        let konsole_after = rolled
            .iter()
            .find(|e| e.target == AppIntegrationTarget::Konsole);
        assert!(matches!(
            konsole_after,
            Some(entry) if entry.presence == IntegrationPresence::InstalledPending
        ));
        Ok(())
    }

    fn assert_isolated_app_exports(
        xdg: &XdgPaths,
        theme_slug: &str,
        mode: aether_protocol::ThemeMode,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let theme_id = aether_protocol::ThemeId::new(theme_slug)?;
        let seed = if matches!(mode, aether_protocol::ThemeMode::Light) {
            OklchColor::new(0.42, 0.04, 80.0)
        } else {
            OklchColor::new(0.62, 0.13, 150.0)
        };
        let palette = derive_palette_with_overrides(seed, mode, None)?;
        let ctx = TemplateContext::from_palette(&theme_id, mode, &palette);
        let rendered = render_all_templates(&ctx)?;
        write_rendered_templates(xdg, &rendered)?;

        let apps_dir = xdg.state_generated_dir().join("apps");
        let checks = [
            ("kitty.conf", "background "),
            ("ghostty.conf", "background = "),
            ("alacritty.toml", "[colors.primary]"),
            ("neovim.lua", "vim.api.nvim_set_hl"),
            ("btop.theme", "theme[main_bg]"),
            ("starship.toml", "[palettes.aether]"),
            ("gtk-theme.css", "@define-color"),
            ("qtct.conf", "[ColorScheme]"),
            ("aether.kvconfig", "[GeneralColors]"),
        ];
        for (file, token) in checks {
            let content = fs::read_to_string(apps_dir.join(file))?;
            assert!(content.contains(token), "{file} missing token '{token}'");
        }
        Ok(())
    }

    #[test]
    fn renders_all_eight_app_exports_dark_and_light_and_reverts_cleanly_without_dangling_symlinks()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let home = dir.path().join("home");
        let config_home = home.join(".config");
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));

        for sub in [
            "kitty",
            "ghostty",
            "alacritty",
            "nvim",
            "btop",
            "qt5ct",
            "qt6ct",
        ] {
            fs::create_dir_all(config_home.join(sub))?;
        }
        fs::write(config_home.join("kitty/kitty.conf"), "font_size 11\n")?;
        fs::write(
            config_home.join("alacritty/alacritty.toml"),
            "live_config_reload = true\n",
        )?;
        fs::write(config_home.join("nvim/init.lua"), "vim.opt.number = true\n")?;
        fs::write(config_home.join("starship.toml"), "add_newline = false\n")?;

        assert_isolated_app_exports(&xdg, "e-ink-paper", aether_protocol::ThemeMode::Light)?;
        assert_isolated_app_exports(&xdg, "evergreen", aether_protocol::ThemeMode::Dark)?;

        let status = inspect_app_integrations_in(&config_home, &xdg, "");
        for target in [
            AppIntegrationTarget::Kitty,
            AppIntegrationTarget::Ghostty,
            AppIntegrationTarget::Alacritty,
            AppIntegrationTarget::Neovim,
            AppIntegrationTarget::Btop,
            AppIntegrationTarget::Starship,
            AppIntegrationTarget::Gtk3,
            AppIntegrationTarget::Gtk4,
            AppIntegrationTarget::Qt5ct,
            AppIntegrationTarget::Qt6ct,
        ] {
            let entry = status
                .iter()
                .find(|e| e.target == target)
                .ok_or("missing audited target in status")?;
            assert!(!entry.generated_path.is_empty());
            assert!(entry.hint.is_some());
        }

        let _ = sync_app_integrations_in(&config_home, &xdg, "")?;
        assert!(crate::rollback::find_latest_snapshot(&xdg)?.is_some());
        assert_eq!(
            fs::read_to_string(config_home.join("kitty/kitty.conf"))?,
            "font_size 11\n"
        );
        assert_eq!(
            fs::read_to_string(config_home.join("alacritty/alacritty.toml"))?,
            "live_config_reload = true\n"
        );
        assert_eq!(
            fs::read_to_string(config_home.join("nvim/init.lua"))?,
            "vim.opt.number = true\n"
        );
        assert_eq!(
            fs::read_to_string(config_home.join("starship.toml"))?,
            "add_newline = false\n"
        );

        let _ = rollback_all_app_integrations_in(&config_home, &xdg, "")?;
        let pruned = prune_dangling_aether_symlinks_in(&config_home, &xdg)?;
        assert_eq!(pruned, 0);
        for rel in [
            "kitty/themes/aether.conf",
            "alacritty/themes/aether.toml",
            "nvim/colors/aether.lua",
            "btop/themes/aether.theme",
            "gtk-3.0/gtk.css",
            "gtk-4.0/gtk.css",
            "qt5ct/colors/aether.conf",
            "qt6ct/colors/aether.conf",
        ] {
            assert!(fs::symlink_metadata(config_home.join(rel)).is_err());
        }
        Ok(())
    }

    #[test]
    fn gtk_css_renders_semantic_libadwaita_tokens_dark_and_light()
    -> Result<(), Box<dyn std::error::Error>> {
        use aether_protocol::ThemeMode;
        for (id, mode, seed_rgb) in [
            ("obsidian-eden", ThemeMode::Dark, (92_u8, 141, 246)),
            ("e-ink-paper", ThemeMode::Light, (60_u8, 74, 82)),
        ] {
            let palette = derive_palette_with_overrides(
                crate::color::RgbColor::new(seed_rgb.0, seed_rgb.1, seed_rgb.2).to_oklch(),
                mode,
                None,
            )?;
            let ctx =
                TemplateContext::from_palette(&aether_protocol::ThemeId::new(id)?, mode, &palette);
            let rendered = render_all_templates(&ctx)?;
            for token in [
                "@define-color window_bg_color ",
                "@define-color window_fg_color ",
                "@define-color view_bg_color ",
                "@define-color card_bg_color ",
                "@define-color headerbar_bg_color ",
                "@define-color accent_bg_color ",
                "@define-color accent_fg_color ",
                "@define-color popover_bg_color ",
                "@define-color destructive_bg_color ",
            ] {
                assert!(rendered.gtk_theme_css.contains(token), "missing {token}");
            }
        }
        Ok(())
    }

    #[test]
    fn qt6ct_renders_complete_active_disabled_inactive_color_arrays()
    -> Result<(), Box<dyn std::error::Error>> {
        use aether_protocol::ThemeMode;
        let palette = derive_palette_with_overrides(
            crate::color::RgbColor::new(82, 130, 110).to_oklch(),
            ThemeMode::Dark,
            None,
        )?;
        let ctx = TemplateContext::from_palette(
            &aether_protocol::ThemeId::new("evergreen")?,
            ThemeMode::Dark,
            &palette,
        );
        let rendered = render_all_templates(&ctx)?;
        assert!(rendered.qtct_conf.contains("[ColorScheme]"));
        for prefix in ["active_colors=", "disabled_colors=", "inactive_colors="] {
            let line = rendered
                .qtct_conf
                .lines()
                .find(|l| l.starts_with(prefix))
                .ok_or("missing qtct color row")?;
            let colors: Vec<&str> = line
                .trim_start_matches(prefix)
                .split(',')
                .map(str::trim)
                .collect();
            assert_eq!(colors.len(), 21);
            assert!(colors.iter().all(|c| c.starts_with('#') && c.len() == 7));
        }
        Ok(())
    }

    #[test]
    fn kvantum_renders_general_and_semantic_color_keys() -> Result<(), Box<dyn std::error::Error>> {
        use aether_protocol::ThemeMode;
        let palette = derive_palette_with_overrides(
            crate::color::RgbColor::new(220, 214, 200).to_oklch(),
            ThemeMode::Light,
            None,
        )?;
        let ctx = TemplateContext::from_palette(
            &aether_protocol::ThemeId::new("e-ink-paper")?,
            ThemeMode::Light,
            &palette,
        );
        let rendered = render_all_templates(&ctx)?;
        for key in [
            "[%General]",
            "window.color=",
            "base.color=",
            "text.color=",
            "highlight.color=",
            "link.color=",
        ] {
            assert!(rendered.kvantum_kvconfig.contains(key), "missing {key}");
        }
        Ok(())
    }

    #[test]
    fn sync_backs_up_existing_gtk_and_qt_files_and_rollback_restores_them()
    -> Result<(), Box<dyn std::error::Error>> {
        use aether_protocol::ThemeMode;
        let tmp = tempdir()?;
        let cfg = tmp.path().join("config");
        let xdg = XdgPaths::from_roots(tmp.path().join("state"), tmp.path().join("cache"));
        let palette = derive_palette_with_overrides(
            crate::color::RgbColor::new(60, 120, 96).to_oklch(),
            ThemeMode::Dark,
            None,
        )?;
        let ctx = TemplateContext::from_palette(
            &aether_protocol::ThemeId::new("evergreen")?,
            ThemeMode::Dark,
            &palette,
        );
        write_rendered_templates(&xdg, &render_all_templates(&ctx)?)?;

        let gtk3 = cfg.join("gtk-3.0/gtk.css");
        let gtk4 = cfg.join("gtk-4.0/gtk.css");
        let qt6 = cfg.join("qt6ct/colors/aether.conf");
        for (p, body) in [
            (&gtk3, "@define-color user_bg #111111;\n"),
            (&gtk4, "@define-color user_bg #222222;\n"),
            (&qt6, "[ColorScheme]\nactive_colors=#000000\n"),
        ] {
            if let Some(parent) = p.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(p, body)?;
        }

        for target in [
            AppIntegrationTarget::Gtk3,
            AppIntegrationTarget::Gtk4,
            AppIntegrationTarget::Qt6ct,
        ] {
            let _ = sync_app_integration_target_in(&cfg, &xdg, "", target)?;
        }
        assert!(fs::symlink_metadata(&gtk3)?.file_type().is_symlink());
        assert!(build_backup_path(&gtk3).is_file());
        assert!(fs::symlink_metadata(&gtk4)?.file_type().is_symlink());
        assert!(fs::symlink_metadata(&qt6)?.file_type().is_symlink());

        for target in [
            AppIntegrationTarget::Gtk3,
            AppIntegrationTarget::Gtk4,
            AppIntegrationTarget::Qt6ct,
        ] {
            let _ = rollback_app_integration_target_in(&cfg, &xdg, "", target)?;
        }
        assert_eq!(
            fs::read_to_string(&gtk3)?,
            "@define-color user_bg #111111;\n"
        );
        assert_eq!(
            fs::read_to_string(&gtk4)?,
            "@define-color user_bg #222222;\n"
        );
        assert_eq!(
            fs::read_to_string(&qt6)?,
            "[ColorScheme]\nactive_colors=#000000\n"
        );
        assert!(!build_backup_path(&gtk3).exists());
        Ok(())
    }

    #[test]
    fn rollback_and_prune_leave_zero_dangling_symlinks() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempdir()?;
        let cfg = tmp.path().join("config");
        let xdg = XdgPaths::from_roots(tmp.path().join("state"), tmp.path().join("cache"));
        let gen_gtk4 = xdg.state_generated_dir().join("gtk-theme.css");
        if let Some(parent) = gen_gtk4.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&gen_gtk4, "@define-color window_bg_color #101010;\n")?;

        let gtk4_link = cfg.join("gtk-4.0/gtk.css");
        ensure_atomic_symlink(&gtk4_link, &gen_gtk4)?;
        assert!(fs::symlink_metadata(&gtk4_link)?.file_type().is_symlink());

        fs::remove_file(&gen_gtk4)?;
        let pruned = prune_dangling_aether_symlinks_in(&cfg, &xdg)?;
        assert_eq!(pruned, 1);
        assert!(fs::symlink_metadata(&gtk4_link).is_err());
        Ok(())
    }
}
