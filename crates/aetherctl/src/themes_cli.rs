use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use aether_core::{
    CoreError, Ed25519SecretSeed, SIGNING_KEY_ENV, SignaturePolicy, ThemeBundleEntry,
    TrustedPublicKey, XdgPaths, audit_theme_directory, blake3_bytes_hex,
    build_verified_theme_bundle, find_latest_snapshot, install_verified_theme_package,
    parse_aether_install_uri, resolve_trusted_public_key, restore_state_snapshot,
    sign_file_detached, verify_and_unpack_signed_theme_archive, verify_detached_signature,
    verify_signed_registry_bytes, write_atomic, write_verified_theme_bundle,
};
use aether_protocol::{
    ColorStrategy, EffectsConfig, GeometryConfig, IpcCommand, IpcRequest, MANIFEST_SCHEMA_VERSION,
    PhysicsConfig, SafeRelativePath, ThemeId, ThemeManifest, ThemeMode,
};

use crate::client::{CliError, send_ipc_request};
use crate::cursor_build::compile_dual_theme_cursors;

pub struct ThemeInstallOptions<'a> {
    pub source: &'a str,
    pub expected_sha256: &'a str,
    pub target_themes_dir: &'a Path,
    pub confirmation: InstallConfirmation,
    pub signature_path: Option<&'a Path>,
    pub pubkey_inline: Option<&'a str>,
    pub pubkey_file: Option<&'a Path>,
    pub allow_unsigned: bool,
}

pub struct ThemeVerifyOptions<'a> {
    pub file: &'a Path,
    pub signature_path: Option<&'a Path>,
    pub pubkey_inline: Option<&'a str>,
    pub pubkey_file: Option<&'a Path>,
    pub expected_sha256: Option<&'a str>,
}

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
        rendering_style: aether_protocol::RenderingStyle::Standard,
        panel_transition: None,
        surface_grain: None,
        surface_grain_opacity: None,
        bar_material: None,
        bar_material_intensity: None,
        bar_surface: None,
        color_strategy: ColorStrategy::OklchApca,
        default_wallpaper: SafeRelativePath::new("wallpapers/default.png")?,
        dynamic_wallpapers: None,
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

    for subdir in [
        "wallpapers",
        "animated",
        "shaders",
        "fetch",
        "icons",
        "pets",
    ] {
        let dir = theme_dir.join(subdir);
        fs::create_dir_all(&dir).map_err(|source| CliError::Io { path: dir, source })?;
    }

    let rendered =
        serde_json::to_vec_pretty(&manifest).map_err(aether_protocol::ProtocolError::from)?;
    write_atomic(&theme_dir.join("manifest.json"), &rendered)?;
    println!("scaffolded theme v2 at {}", theme_dir.display());
    Ok(())
}

pub fn run_theme_build(
    theme_dir: &Path,
    output_path: Option<&Path>,
    sign_key_path: Option<&Path>,
) -> Result<(), CliError> {
    let manifest_path = theme_dir.join("manifest.json");
    let raw_manifest = fs::read_to_string(&manifest_path).map_err(|source| CliError::Io {
        path: manifest_path,
        source,
    })?;
    let manifest = ThemeManifest::from_json_str(&raw_manifest)?;

    compile_theme_shaders(theme_dir)?;
    let cursor_report = compile_dual_theme_cursors(theme_dir, manifest.id.as_str())?;
    for warning in cursor_report.warnings {
        eprintln!("warning: {warning}");
    }

    let extra_entries = collect_bundle_entries(theme_dir, theme_dir)?;
    let bundle = build_verified_theme_bundle(&manifest, &extra_entries)?;

    let archive_path = match output_path {
        Some(explicit) => explicit.to_path_buf(),
        None => theme_dir.join(format!("{}.aether.tar.zst", manifest.id.as_str())),
    };
    write_verified_theme_bundle(&archive_path, &bundle)?;
    let blake3_hex = blake3_bytes_hex(&bundle.archive_bytes);
    let blake3_path = PathBuf::from(format!("{}.blake3", archive_path.display()));
    let archive_name = archive_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("theme.aether.tar.zst");
    write_atomic(
        &blake3_path,
        format!("{blake3_hex}  {archive_name}\n").as_bytes(),
    )?;

    if let Some(seed) = resolve_optional_signing_seed(sign_key_path)? {
        let sig_path = default_sig_path(&archive_path);
        let _ = sign_file_detached(&archive_path, &sig_path, &seed)?;
        println!(
            "built {} (sha256={}, blake3={}, sig={})",
            archive_path.display(),
            bundle.sha256_hex,
            blake3_hex,
            sig_path.display()
        );
    } else {
        println!(
            "built {} (sha256={}, blake3={})",
            archive_path.display(),
            bundle.sha256_hex,
            blake3_hex
        );
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallConfirmation {
    PromptUser,
    Preconfirmed,
}

pub fn run_theme_install(options: &ThemeInstallOptions<'_>) -> Result<(), CliError> {
    if options.source.starts_with("aether://") {
        let parsed_id = parse_aether_install_uri(options.source)?;
        println!(
            "parsed URI aether://install/{} (provide downloaded archive path to install offline)",
            parsed_id
        );
        return Ok(());
    }

    let requires_prompt = matches!(options.confirmation, InstallConfirmation::PromptUser);
    if requires_prompt && !prompt_explicit_confirmation(options.source, options.expected_sha256)? {
        println!("installation cancelled by user");
        return Ok(());
    }

    let archive_path = Path::new(options.source);
    let archive_bytes = fs::read(archive_path).map_err(|source_err| CliError::Io {
        path: archive_path.to_path_buf(),
        source: source_err,
    })?;

    let package = if options.allow_unsigned {
        eprintln!("warning: --allow-unsigned enabled; skipping Ed25519 signature verification");
        verify_and_unpack_signed_theme_archive(
            &archive_bytes,
            options.expected_sha256,
            SignaturePolicy::AllowUnsignedDev,
        )?
    } else {
        let public_key = load_trusted_public_key(options.pubkey_inline, options.pubkey_file)?;
        let sig_path = match options.signature_path {
            Some(explicit) => explicit.to_path_buf(),
            None => default_sig_path(archive_path),
        };
        let sig_text = fs::read_to_string(&sig_path).map_err(|err| {
            CoreError::MissingSignature(format!("could not read '{}': {err}", sig_path.display()))
        })?;
        verify_and_unpack_signed_theme_archive(
            &archive_bytes,
            options.expected_sha256,
            SignaturePolicy::RequireValid {
                public_key: &public_key,
                signature_text: &sig_text,
            },
        )?
    };

    install_verified_theme_package(options.target_themes_dir, &package)?;
    println!(
        "installed verified theme '{}' into {}",
        package.manifest.id,
        options.target_themes_dir.display()
    );
    Ok(())
}

pub fn run_theme_keygen(secret_out: &Path, public_out: &Path) -> Result<(), CliError> {
    let seed = Ed25519SecretSeed::generate_from_os_random()?;
    seed.write_secret_file_0600(secret_out)?;
    let pubkey = seed.public_key();
    let pubkey_hex = pubkey.to_hex();
    write_atomic(public_out, format!("{pubkey_hex}\n").as_bytes())?;
    let report = serde_json::json!({
        "public_key_hex": pubkey_hex,
        "public_key_path": public_out.display().to_string(),
        "secret_key_path": secret_out.display().to_string(),
    });
    let rendered =
        serde_json::to_string_pretty(&report).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

pub fn run_theme_sign(
    file: &Path,
    key_path: Option<&Path>,
    output_path: Option<&Path>,
) -> Result<(), CliError> {
    let seed = resolve_optional_signing_seed(key_path)?.ok_or_else(|| {
        CoreError::InvalidPrivateKey(format!(
            "missing signing key: pass --key <path> or set {SIGNING_KEY_ENV}"
        ))
    })?;
    let sig_path = match output_path {
        Some(explicit) => explicit.to_path_buf(),
        None => default_sig_path(file),
    };
    let sig = sign_file_detached(file, &sig_path, &seed)?;
    let report = serde_json::json!({
        "signed_file": file.display().to_string(),
        "signature_file": sig_path.display().to_string(),
        "public_key_hex": seed.public_key().to_hex(),
        "signature_hex": sig.to_hex(),
    });
    let rendered =
        serde_json::to_string_pretty(&report).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

pub fn run_theme_verify(options: &ThemeVerifyOptions<'_>) -> Result<(), CliError> {
    let public_key = load_trusted_public_key(options.pubkey_inline, options.pubkey_file)?;
    let sig_path = match options.signature_path {
        Some(explicit) => explicit.to_path_buf(),
        None => default_sig_path(options.file),
    };
    let sig_text = fs::read_to_string(&sig_path).map_err(|err| {
        CoreError::MissingSignature(format!("could not read '{}': {err}", sig_path.display()))
    })?;
    let payload = fs::read(options.file).map_err(|source| CliError::Io {
        path: options.file.to_path_buf(),
        source,
    })?;

    let file_name = options
        .file
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();

    if file_name.ends_with(".aether.tar.zst") {
        let sha_hex = resolve_expected_sha256(options.file, options.expected_sha256)?;
        let pkg = verify_and_unpack_signed_theme_archive(
            &payload,
            &sha_hex,
            SignaturePolicy::RequireValid {
                public_key: &public_key,
                signature_text: &sig_text,
            },
        )?;
        println!(
            "verified signed theme archive '{}' ({} files, pubkey={})",
            pkg.manifest.id,
            pkg.files.len(),
            public_key.to_hex()
        );
    } else if file_name == "registry.json" {
        verify_signed_registry_bytes(&payload, &sig_text, &public_key)?;
        println!(
            "verified signed registry {} (pubkey={})",
            options.file.display(),
            public_key.to_hex()
        );
    } else {
        verify_detached_signature(&payload, &sig_text, &public_key)?;
        println!(
            "verified Ed25519 signature for {} (pubkey={})",
            options.file.display(),
            public_key.to_hex()
        );
    }
    Ok(())
}

pub fn run_theme_audit(theme_dir: &Path) -> Result<(), CliError> {
    let report = audit_theme_directory(theme_dir)?;
    let rendered =
        serde_json::to_string_pretty(&report).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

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
    let pruned_links = aether_core::resolve_config_home()
        .ok()
        .and_then(|cfg| aether_core::prune_dangling_aether_symlinks_in(&cfg, &xdg).ok())
        .unwrap_or(0);
    println!(
        "restored {restored_count} files atomically from {} (pruned {pruned_links} dangling links)",
        target_snapshot.display()
    );
    Ok(())
}

fn load_trusted_public_key(
    pubkey_inline: Option<&str>,
    pubkey_file: Option<&Path>,
) -> Result<TrustedPublicKey, CliError> {
    if let Some(inline) = pubkey_inline {
        return Ok(resolve_trusted_public_key(Some(inline))?);
    }
    if let Some(path) = pubkey_file {
        let raw = fs::read_to_string(path).map_err(|source| CliError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        return Ok(resolve_trusted_public_key(Some(&raw))?);
    }
    Ok(resolve_trusted_public_key(None)?)
}

fn resolve_optional_signing_seed(
    explicit_path: Option<&Path>,
) -> Result<Option<Ed25519SecretSeed>, CliError> {
    if let Some(path) = explicit_path {
        return Ok(Some(Ed25519SecretSeed::read_from_file(path)?));
    }
    if let Ok(env_path) = std::env::var(SIGNING_KEY_ENV)
        && !env_path.trim().is_empty()
    {
        return Ok(Some(Ed25519SecretSeed::read_from_file(Path::new(
            env_path.trim(),
        ))?));
    }
    Ok(None)
}

fn resolve_expected_sha256(
    archive_path: &Path,
    explicit_sha: Option<&str>,
) -> Result<String, CliError> {
    if let Some(sha) = explicit_sha {
        return Ok(sha.trim().to_owned());
    }
    let sha_path = PathBuf::from(format!("{}.sha256", archive_path.display()));
    let raw = fs::read_to_string(&sha_path).map_err(|source| CliError::Io {
        path: sha_path,
        source,
    })?;
    let digest = raw.split_whitespace().next().unwrap_or_default().to_owned();
    Ok(digest)
}

fn default_sig_path(file: &Path) -> PathBuf {
    PathBuf::from(format!("{}.sig", file.display()))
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
        let rel = path
            .strip_prefix(root)
            .ok()
            .and_then(|p| p.to_str())
            .unwrap_or_default();
        if rel == "cursor/src" || rel == "cursor/xcursor-src" {
            continue;
        }
        if file_type.is_dir() {
            entries.extend(collect_bundle_entries(root, &path)?);
            continue;
        }
        if !file_type.is_file() {
            continue;
        }

        if rel == "manifest.json"
            || rel.ends_with(".aether.tar.zst")
            || rel.ends_with(".sha256")
            || rel.ends_with(".sig")
        {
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

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TestTempDir {
        path: PathBuf,
    }

    impl TestTempDir {
        fn new(label: &str) -> Result<Self, io::Error> {
            let seq = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("aetherctl-{label}-{}-{seq}", std::process::id()));
            fs::create_dir_all(&path)?;
            Ok(Self { path })
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TestTempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn write_minimal_theme(root: &Path, id: &str) -> Result<PathBuf, Box<dyn std::error::Error>> {
        let theme_dir = root.join(id);
        fs::create_dir_all(theme_dir.join("wallpapers"))?;
        fs::write(
            theme_dir.join("wallpapers/01_cover.webp"),
            b"webp-placeholder",
        )?;
        let manifest = format!(
            r##"{{
  "schema_version": 2,
  "id": "{id}",
  "name": "Test Theme",
  "author": "test",
  "version": "1.0.0",
  "mode": "dark",
  "color_strategy": "oklch_apca",
  "default_wallpaper": "wallpapers/01_cover.webp",
  "palette_overrides": {{ "seed": "#34d399", "primary": "#34d399" }},
  "geometry": {{ "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 }},
  "physics": {{ "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 }},
  "effects": {{ "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }}
}}"##
        );
        fs::write(theme_dir.join("manifest.json"), manifest)?;
        Ok(theme_dir)
    }

    #[test]
    fn theme_build_signs_verifies_and_installs_end_to_end() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = TestTempDir::new("build-e2e")?;
        let theme_dir = write_minimal_theme(dir.path(), "ci-smoke")?;
        let secret_key = dir.path().join("ephemeral.key");
        let public_key = dir.path().join("ephemeral.pub");
        run_theme_keygen(&secret_key, &public_key)?;

        let archive_path = dir.path().join("ci-smoke.aether.tar.zst");
        run_theme_build(&theme_dir, Some(&archive_path), Some(&secret_key))?;
        assert!(archive_path.is_file());
        assert!(PathBuf::from(format!("{}.sha256", archive_path.display())).is_file());
        assert!(PathBuf::from(format!("{}.sig", archive_path.display())).is_file());

        let verify_opts = ThemeVerifyOptions {
            file: &archive_path,
            signature_path: None,
            pubkey_inline: None,
            pubkey_file: Some(&public_key),
            expected_sha256: None,
        };
        run_theme_verify(&verify_opts)?;

        let sha = resolve_expected_sha256(&archive_path, None)?;
        let install_dest = dir.path().join("installed");
        let install_opts = ThemeInstallOptions {
            source: archive_path.to_str().ok_or("non-utf8 archive path")?,
            expected_sha256: &sha,
            target_themes_dir: &install_dest,
            confirmation: InstallConfirmation::Preconfirmed,
            signature_path: None,
            pubkey_inline: None,
            pubkey_file: Some(&public_key),
            allow_unsigned: false,
        };
        run_theme_install(&install_opts)?;
        assert!(install_dest.join("ci-smoke/manifest.json").is_file());
        Ok(())
    }

    #[test]
    fn theme_install_fails_closed_when_unsigned_without_opt_in()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = TestTempDir::new("unsigned-reject")?;
        let theme_dir = write_minimal_theme(dir.path(), "unsigned-smoke")?;
        let archive_path = dir.path().join("unsigned-smoke.aether.tar.zst");
        run_theme_build(&theme_dir, Some(&archive_path), None)?;
        let sha = resolve_expected_sha256(&archive_path, None)?;

        let install_dest = dir.path().join("installed");
        let install_opts = ThemeInstallOptions {
            source: archive_path.to_str().ok_or("non-utf8 archive path")?,
            expected_sha256: &sha,
            target_themes_dir: &install_dest,
            confirmation: InstallConfirmation::Preconfirmed,
            signature_path: None,
            pubkey_inline: None,
            pubkey_file: None,
            allow_unsigned: false,
        };
        let blocked = run_theme_install(&install_opts);
        assert!(blocked.is_err());
        assert!(!install_dest.join("unsigned-smoke/manifest.json").exists());

        let allow_opts = ThemeInstallOptions {
            allow_unsigned: true,
            ..install_opts
        };
        run_theme_install(&allow_opts)?;
        assert!(install_dest.join("unsigned-smoke/manifest.json").is_file());
        Ok(())
    }

    #[test]
    fn theme_build_rejects_bundle_exceeding_file_quota() -> Result<(), Box<dyn std::error::Error>> {
        let dir = TestTempDir::new("quota-overflow")?;
        let theme_dir = write_minimal_theme(dir.path(), "quota-overflow")?;
        for idx in 0..55 {
            fs::write(
                theme_dir.join(format!("wallpapers/extra_{idx:02}.txt")),
                b"x",
            )?;
        }
        let archive_path = dir.path().join("quota-overflow.aether.tar.zst");
        let result = run_theme_build(&theme_dir, Some(&archive_path), None);
        assert!(result.is_err());
        assert!(!archive_path.exists());
        Ok(())
    }
}
