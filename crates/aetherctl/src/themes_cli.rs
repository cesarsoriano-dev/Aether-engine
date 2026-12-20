//! Creator workflow and safe community install commands:
//! `theme new`, `theme build` (GLSL -> QSB + `.aether.tar.zst`), `theme install`,
//! `showcase`, and `restore`.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use aether_core::{
    ThemeBundleEntry, XdgPaths, build_verified_theme_bundle, find_latest_snapshot,
    install_verified_theme_package, parse_aether_install_uri, restore_state_snapshot,
    verify_and_unpack_theme_archive, write_atomic, write_verified_theme_bundle,
};
use aether_protocol::{
    ColorStrategy, EffectsConfig, GeometryConfig, IpcCommand, IpcRequest, MANIFEST_SCHEMA_VERSION,
    PhysicsConfig, SafeRelativePath, ThemeId, ThemeManifest, ThemeMode,
};

use crate::client::{CliError, send_ipc_request};

/// Scaffolds a clean declarative v2 theme directory ready for customization.
pub fn run_theme_new(theme_id: &str, output_root: &Path) -> Result<(), CliError> {
    let id = ThemeId::new(theme_id)?;
    let theme_dir = output_root.join(id.as_str());

    let manifest = ThemeManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        id: id.clone(),
        name: format!("Aether {}", id.as_str()),
        author: "Theme Author".to_owned(),
        version: "1.0.0".to_owned(),
        mode: ThemeMode::Dark,
        color_strategy: ColorStrategy::OklchApca,
        default_wallpaper: SafeRelativePath::new("wallpapers/default.png")?,
        palette_overrides: None,
        geometry: GeometryConfig {
            rounding: 16,
            border_size: 2,
            gaps_in: 6,
            gaps_out: 12,
        },
        physics: PhysicsConfig {
            bezier: [0.05, 0.9, 0.1, 1.05],
            duration_ms: 350,
        },
        effects: EffectsConfig {
            blur_enabled: true,
            blur_size: 8,
            blur_passes: 3,
            wallpaper_transition: None,
            screen_shader: None,
        },
        fetch: None,
        default_pet: None,
        default_cursor: None,
        widgets: None,
    };

    for subdir in ["wallpapers", "shaders", "fetch", "icons", "pets"] {
        let dir = theme_dir.join(subdir);
        fs::create_dir_all(&dir).map_err(|source| CliError::Io { path: dir, source })?;
    }

    let rendered =
        serde_json::to_vec_pretty(&manifest).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic(&theme_dir.join("manifest.json"), &rendered)?;
    println!("scaffolded theme v2 at {}", theme_dir.display());
    Ok(())
}

/// Validates `manifest.json`, compiles auditable `.frag` shaders via Qt `qsb`,
/// and exports a verified `.aether.tar.zst` + `.sha256` bundle.
pub fn run_theme_build(theme_dir: &Path, output_path: Option<&Path>) -> Result<(), CliError> {
    let manifest_path = theme_dir.join("manifest.json");
    let raw_manifest = fs::read_to_string(&manifest_path).map_err(|source| CliError::Io {
        path: manifest_path,
        source,
    })?;
    let manifest = ThemeManifest::from_json_str(&raw_manifest)?;

    compile_theme_shaders(theme_dir)?;
    let extra_entries = collect_bundle_entries(theme_dir, theme_dir)?;
    let bundle = build_verified_theme_bundle(&manifest, &extra_entries)?;

    let archive_path = match output_path {
        Some(explicit) => explicit.to_path_buf(),
        None => theme_dir.join(format!("{}.aether.tar.zst", manifest.id.as_str())),
    };
    write_verified_theme_bundle(&archive_path, &bundle)?;
    println!(
        "built {} (sha256={})",
        archive_path.display(),
        bundle.sha256_hex
    );
    Ok(())
}

/// Explicit confirmation mode mitigating CSRF on `aether://` installs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallConfirmation {
    PromptUser,
    Preconfirmed,
}

/// Installs a verified `.aether.tar.zst` bundle after explicit user confirmation
/// and full supply-chain verification (SHA-256, Zip-Slip, Zip-Bomb, symlinks).
pub fn run_theme_install(
    source: &str,
    expected_sha256: &str,
    target_themes_dir: &Path,
    confirmation: InstallConfirmation,
) -> Result<(), CliError> {
    if source.starts_with("aether://") {
        let parsed_id = parse_aether_install_uri(source)?;
        println!(
            "parsed URI aether://install/{} (provide downloaded archive path to install offline)",
            parsed_id
        );
        return Ok(());
    }

    let requires_prompt = matches!(confirmation, InstallConfirmation::PromptUser);
    if requires_prompt && !prompt_explicit_confirmation(source, expected_sha256)? {
        println!("installation cancelled by user");
        return Ok(());
    }

    let archive_path = Path::new(source);
    let archive_bytes = fs::read(archive_path).map_err(|source_err| CliError::Io {
        path: archive_path.to_path_buf(),
        source: source_err,
    })?;

    let package = verify_and_unpack_theme_archive(&archive_bytes, expected_sha256)?;
    install_verified_theme_package(target_themes_dir, &package)?;
    println!(
        "installed verified theme '{}' into {}",
        package.manifest.id,
        target_themes_dir.display()
    );
    Ok(())
}

/// Prints a clean community showcase summary of the active theme and environment.
pub async fn run_showcase(socket_path: &Path) -> Result<(), CliError> {
    let reply = send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState))
        .await
        .ok();
    println!("=== Aether Engine v2.1 Showcase ===");
    match reply {
        Some(event) => {
            let rendered = serde_json::to_string_pretty(&event)
                .map_err(aether_protocol::ProtocolError::from)?;
            println!("{rendered}");
        }
        None => {
            println!("status: aetherd offline (start aetherd for live state showcase)");
        }
    }
    Ok(())
}

/// Restores `$XDG_STATE_HOME/aether/generated/` atomically from a rollback snapshot.
pub fn run_restore(snapshot_override: Option<&Path>) -> Result<(), CliError> {
    let xdg = XdgPaths::from_env()?;
    let target_snapshot = match snapshot_override {
        Some(explicit) => explicit.to_path_buf(),
        None => find_latest_snapshot(&xdg)?.ok_or_else(|| CliError::Io {
            path: xdg.state_generated_dir().to_path_buf(),
            source: io::Error::new(io::ErrorKind::NotFound, "no rollback snapshots available"),
        })?,
    };

    let restored_count = restore_state_snapshot(&xdg, &target_snapshot)?;
    println!(
        "restored {restored_count} files atomically from {}",
        target_snapshot.display()
    );
    Ok(())
}

fn compile_theme_shaders(theme_dir: &Path) -> Result<(), CliError> {
    let shaders_dir = theme_dir.join("shaders");
    if !shaders_dir.exists() {
        return Ok(());
    }

    let qsb_bin = resolve_qsb_binary();
    let entries = fs::read_dir(&shaders_dir).map_err(|source| CliError::Io {
        path: shaders_dir.clone(),
        source,
    })?;

    for item in entries {
        let entry = item.map_err(|source| CliError::Io {
            path: shaders_dir.clone(),
            source,
        })?;
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("frag") {
            continue;
        }
        let qsb_out = path.with_extension("qsb");
        let status = Command::new(&qsb_bin)
            .args(["--qt6", "-o"])
            .arg(&qsb_out)
            .arg(&path)
            .status()
            .map_err(|source| CliError::Io {
                path: PathBuf::from(&qsb_bin),
                source,
            })?;
        if !status.success() {
            return Err(CliError::Io {
                path,
                source: io::Error::other(format!("qsb failed with status {status}")),
            });
        }
    }

    Ok(())
}

fn resolve_qsb_binary() -> String {
    if Path::new("/usr/lib/qt6/bin/qsb").exists() {
        "/usr/lib/qt6/bin/qsb".to_owned()
    } else {
        "qsb".to_owned()
    }
}

fn collect_bundle_entries(root: &Path, current: &Path) -> Result<Vec<ThemeBundleEntry>, CliError> {
    let mut entries = Vec::new();
    let dir_iter = fs::read_dir(current).map_err(|source| CliError::Io {
        path: current.to_path_buf(),
        source,
    })?;

    for item in dir_iter {
        let entry = item.map_err(|source| CliError::Io {
            path: current.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(|source| CliError::Io {
            path: path.clone(),
            source,
        })?;

        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            entries.extend(collect_bundle_entries(root, &path)?);
            continue;
        }
        if !file_type.is_file() {
            continue;
        }

        let rel = path
            .strip_prefix(root)
            .ok()
            .and_then(|p| p.to_str())
            .unwrap_or_default();
        if rel == "manifest.json" || rel.ends_with(".aether.tar.zst") || rel.ends_with(".sha256") {
            continue;
        }

        let bytes = fs::read(&path).map_err(|source| CliError::Io {
            path: path.clone(),
            source,
        })?;
        entries.push(ThemeBundleEntry {
            relative_path: rel.to_owned(),
            bytes,
        });
    }

    Ok(entries)
}

fn prompt_explicit_confirmation(source: &str, sha256: &str) -> Result<bool, CliError> {
    print!("Confirm install of '{source}' (sha256={sha256})? [y/N]: ");
    io::stdout().flush().map_err(|err| CliError::Io {
        path: PathBuf::from("stdout"),
        source: err,
    })?;

    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(|err| CliError::Io {
            path: PathBuf::from("stdin"),
            source: err,
        })?;
    Ok(matches!(
        line.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}
