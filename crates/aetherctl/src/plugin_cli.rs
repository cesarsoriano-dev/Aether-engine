use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use aether_core::{MAX_WASM_PLUGIN_ID_LEN, PluginManifest, load_verified_wasm_plugin};

use crate::cli::PluginCommand;
use crate::client::CliError;

const PLUGIN_MANIFEST_FILENAME: &str = "plugin.json";

pub fn execute_plugin_command(action: PluginCommand) -> Result<(), CliError> {
    match action {
        PluginCommand::List { json } => run_list(json),
        PluginCommand::Validate { dir, json } => run_validate(&dir, json),
        PluginCommand::Inspect { id, json } => run_inspect(&id, json),
        PluginCommand::Smoke { dir, json } => run_smoke(&dir, json),
    }
}

fn resolve_plugins_dir() -> PathBuf {
    let config_home = if let Ok(xdg) = env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        PathBuf::from(xdg)
    } else {
        env::var("HOME").map_or_else(
            |_| PathBuf::from(".config"),
            |home| PathBuf::from(home).join(".config"),
        )
    };
    config_home.join("aether").join("plugins")
}

fn is_safe_plugin_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_WASM_PLUGIN_ID_LEN
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
        && !id.contains("..")
}

fn validate_plugin_dir(plugin_dir: &Path) -> Result<PluginManifest, CliError> {
    let dir_meta =
        fs::symlink_metadata(plugin_dir).map_err(|source| aether_core::CoreError::Io {
            path: plugin_dir.to_path_buf(),
            source,
        })?;
    if dir_meta.file_type().is_symlink() || !dir_meta.file_type().is_dir() {
        return Err(aether_core::CoreError::UnsafeThemeArchive(
            "plugin directory must be a regular non-symlink directory".to_owned(),
        )
        .into());
    }
    let manifest_path = plugin_dir.join(PLUGIN_MANIFEST_FILENAME);
    let meta =
        fs::symlink_metadata(&manifest_path).map_err(|source| aether_core::CoreError::Io {
            path: manifest_path.clone(),
            source,
        })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(aether_core::CoreError::UnsafeThemeArchive(
            "plugin.json must be a regular non-symlink file".to_owned(),
        )
        .into());
    }
    let raw = fs::read_to_string(&manifest_path).map_err(|source| aether_core::CoreError::Io {
        path: manifest_path,
        source,
    })?;
    let manifest = serde_json::from_str::<PluginManifest>(&raw)
        .map_err(aether_protocol::ProtocolError::from)?;
    let _verified = load_verified_wasm_plugin(plugin_dir, &manifest)?;
    Ok(manifest)
}

fn run_list(json_out: bool) -> Result<(), CliError> {
    let plugins_dir = resolve_plugins_dir();
    let mut items = Vec::new();
    if let Ok(entries) = fs::read_dir(&plugins_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if let Ok(meta) = fs::symlink_metadata(&path)
                && !meta.file_type().is_symlink()
                && meta.file_type().is_dir()
            {
                let item = match validate_plugin_dir(&path) {
                    Ok(m) => serde_json::json!({
                        "id": m.id,
                        "version": m.version,
                        "entry_wasm": m.entry_wasm,
                        "valid": true,
                        "path": path.display().to_string(),
                    }),
                    Err(err) => serde_json::json!({
                        "id": path.file_name().and_then(|n| n.to_str()).unwrap_or("unknown"),
                        "valid": false,
                        "error": err.to_string(),
                        "path": path.display().to_string(),
                    }),
                };
                items.push(item);
            }
        }
    }

    if json_out {
        let payload = serde_json::json!({
            "plugins_dir": plugins_dir.display().to_string(),
            "plugins": items,
        });
        let rendered =
            serde_json::to_string_pretty(&payload).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
    } else if items.is_empty() {
        println!("No plugins found in {}", plugins_dir.display());
    } else {
        for item in items {
            let id = item
                .get("id")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("?");
            let valid = item
                .get("valid")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            println!("{id} ({})", if valid { "valid" } else { "invalid" });
        }
    }
    Ok(())
}

fn run_validate(dir: &Path, json_out: bool) -> Result<(), CliError> {
    let manifest = validate_plugin_dir(dir)?;
    if json_out {
        let payload = serde_json::json!({
            "valid": true,
            "id": manifest.id,
            "version": manifest.version,
            "entry_wasm": manifest.entry_wasm,
            "max_memory_mib": manifest.max_memory_mib,
            "fuel_budget": manifest.fuel_budget,
            "timeout_ms": manifest.timeout_ms,
        });
        let rendered =
            serde_json::to_string_pretty(&payload).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
    } else {
        println!("Plugin '{}' v{} is valid", manifest.id, manifest.version);
    }
    Ok(())
}

fn run_inspect(id: &str, json_out: bool) -> Result<(), CliError> {
    if !is_safe_plugin_id(id) {
        return Err(aether_core::CoreError::UnsafeThemeArchive(format!(
            "invalid plugin id '{id}'"
        ))
        .into());
    }
    let dir = resolve_plugins_dir().join(id);
    run_validate(&dir, json_out)
}

fn run_smoke(dir: &Path, json_out: bool) -> Result<(), CliError> {
    let manifest = validate_plugin_dir(dir)?;
    let message = "runtime feature 'wasm-plugins' is disabled in this build";
    if json_out {
        let payload = serde_json::json!({
            "ok": false,
            "id": manifest.id,
            "feature_disabled": "wasm-plugins",
            "error": message,
        });
        let rendered =
            serde_json::to_string_pretty(&payload).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
    } else {
        println!("Validated '{}' ({message})", manifest.id);
    }
    Ok(())
}
