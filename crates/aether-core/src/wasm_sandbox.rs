use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use aether_protocol::SafeRelativePath;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;

pub const WASM_MAGIC_HEADER: [u8; 8] = *b"\0asm\x01\0\0\0";
pub const MAX_WASM_BINARY_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_WASM_MEMORY_MIB: u32 = 32;
pub const MAX_WASM_FUEL_BUDGET: u64 = 10_000_000;
pub const MAX_WASM_TIMEOUT_MS: u64 = 500;
pub const MAX_WASM_PLUGIN_ID_LEN: usize = 64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WasmPluginPermission {
    #[default]
    None,
    ReadSystemMetrics,
    ReadClock,
    ReadActiveTheme,
    EmitWidgetMetric,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PluginManifest {
    pub id: String,
    pub version: String,
    pub entry_wasm: String,
    pub max_memory_mib: u32,
    pub fuel_budget: u64,
    pub timeout_ms: u64,
    pub permissions: Vec<WasmPluginPermission>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedWasmPlugin {
    pub manifest: PluginManifest,
    pub entry_path: PathBuf,
    pub wasm_bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WasmTickOutput {
    pub plugin_id: String,
    pub label: String,
    pub fuel_consumed: u64,
}

pub trait WasmSandboxRuntime: Send + Sync {
    fn execute_widget_tick(
        &self,
        plugin: &VerifiedWasmPlugin,
        required_permission: WasmPluginPermission,
    ) -> Result<WasmTickOutput, CoreError>;
}

pub fn validate_plugin_manifest(manifest: &PluginManifest) -> Result<(), CoreError> {
    validate_plugin_id(&manifest.id)?;
    if manifest.version.trim().is_empty() || manifest.version.len() > 32 {
        return Err(CoreError::ThemeAuditFailed(
            "WASM plugin manifest version is empty or oversized".to_owned(),
        ));
    }
    let safe_entry = SafeRelativePath::new(&manifest.entry_wasm)
        .map_err(|err| CoreError::UnsafeThemeArchive(format!("unsafe entry_wasm path: {err}")))?;
    if !safe_entry.as_str().ends_with(".wasm") {
        return Err(CoreError::UnsafeThemeArchive(
            "WASM plugin entry must have .wasm extension".to_owned(),
        ));
    }
    if manifest.max_memory_mib == 0 || manifest.max_memory_mib > MAX_WASM_MEMORY_MIB {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "WASM plugin memory cap {} MiB outside 1..={MAX_WASM_MEMORY_MIB}",
            manifest.max_memory_mib
        )));
    }
    if manifest.fuel_budget == 0 || manifest.fuel_budget > MAX_WASM_FUEL_BUDGET {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "WASM plugin fuel budget {} outside 1..={MAX_WASM_FUEL_BUDGET}",
            manifest.fuel_budget
        )));
    }
    if manifest.timeout_ms == 0 || manifest.timeout_ms > MAX_WASM_TIMEOUT_MS {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "WASM plugin timeout {} ms outside 1..={MAX_WASM_TIMEOUT_MS}",
            manifest.timeout_ms
        )));
    }

    let unique: BTreeSet<WasmPluginPermission> = manifest.permissions.iter().copied().collect();
    if unique.contains(&WasmPluginPermission::None) && unique.len() > 1 {
        return Err(CoreError::UnsafeThemeArchive(
            "WASM plugin cannot combine 'none' with other permissions".to_owned(),
        ));
    }
    Ok(())
}

pub fn enforce_plugin_permission(
    manifest: &PluginManifest,
    required: WasmPluginPermission,
) -> Result<(), CoreError> {
    if matches!(required, WasmPluginPermission::None) {
        return Ok(());
    }
    if manifest.permissions.contains(&required)
        && !manifest.permissions.contains(&WasmPluginPermission::None)
    {
        Ok(())
    } else {
        Err(CoreError::UnsafeThemeArchive(format!(
            "WASM plugin '{}' lacks required permission '{required:?}'",
            manifest.id
        )))
    }
}

pub fn validate_wasm_magic_header(bytes: &[u8]) -> Result<(), CoreError> {
    if bytes.len() < WASM_MAGIC_HEADER.len() || bytes[..8] != WASM_MAGIC_HEADER {
        return Err(CoreError::UnsafeThemeArchive(
            "invalid WebAssembly magic header".to_owned(),
        ));
    }
    Ok(())
}

pub fn load_verified_wasm_plugin(
    plugin_dir: &Path,
    manifest: &PluginManifest,
) -> Result<VerifiedWasmPlugin, CoreError> {
    validate_plugin_manifest(manifest)?;
    let root_meta = fs::symlink_metadata(plugin_dir).map_err(|source| CoreError::Io {
        path: plugin_dir.to_path_buf(),
        source,
    })?;
    if root_meta.file_type().is_symlink() || !root_meta.file_type().is_dir() {
        return Err(CoreError::UnsafeThemeArchive(
            "WASM plugin directory must be a regular non-symlink directory".to_owned(),
        ));
    }

    let safe_entry = SafeRelativePath::new(&manifest.entry_wasm)
        .map_err(|err| CoreError::UnsafeThemeArchive(err.to_string()))?;
    let mut cursor = plugin_dir.to_path_buf();
    for segment in safe_entry.as_str().split('/') {
        cursor.push(segment);
        let meta = fs::symlink_metadata(&cursor).map_err(|source| CoreError::Io {
            path: cursor.clone(),
            source,
        })?;
        if meta.file_type().is_symlink() {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "disallowed symlink in WASM plugin path: {}",
                cursor.display()
            )));
        }
    }

    let entry_meta = fs::symlink_metadata(&cursor).map_err(|source| CoreError::Io {
        path: cursor.clone(),
        source,
    })?;
    if !entry_meta.file_type().is_file() {
        return Err(CoreError::UnsafeThemeArchive(
            "WASM plugin entry must be a regular file".to_owned(),
        ));
    }
    if entry_meta.len() > MAX_WASM_BINARY_BYTES {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "WASM binary size {} exceeds maximum {MAX_WASM_BINARY_BYTES} bytes",
            entry_meta.len()
        )));
    }

    let wasm_bytes = fs::read(&cursor).map_err(|source| CoreError::Io {
        path: cursor.clone(),
        source,
    })?;
    if (wasm_bytes.len() as u64) > MAX_WASM_BINARY_BYTES {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "WASM binary exceeds maximum {MAX_WASM_BINARY_BYTES} bytes"
        )));
    }
    validate_wasm_magic_header(&wasm_bytes)?;

    Ok(VerifiedWasmPlugin {
        manifest: manifest.clone(),
        entry_path: cursor,
        wasm_bytes,
    })
}

fn validate_plugin_id(id: &str) -> Result<(), CoreError> {
    let valid_len = (1..=MAX_WASM_PLUGIN_ID_LEN).contains(&id.len());
    let valid_chars = id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
    let valid_edges = id.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
        && id.bytes().last().is_some_and(|b| b.is_ascii_alphanumeric());
    if valid_len && valid_chars && valid_edges {
        Ok(())
    } else {
        Err(CoreError::UnsafeThemeArchive(format!(
            "invalid WASM plugin id '{id}'"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockWasmRuntime;

    impl WasmSandboxRuntime for MockWasmRuntime {
        fn execute_widget_tick(
            &self,
            plugin: &VerifiedWasmPlugin,
            required_permission: WasmPluginPermission,
        ) -> Result<WasmTickOutput, CoreError> {
            enforce_plugin_permission(&plugin.manifest, required_permission)?;
            Ok(WasmTickOutput {
                plugin_id: plugin.manifest.id.clone(),
                label: "CPU 4%".to_owned(),
                fuel_consumed: 1200,
            })
        }
    }

    fn valid_manifest() -> PluginManifest {
        PluginManifest {
            id: "cpu-spark".to_owned(),
            version: "1.0.0".to_owned(),
            entry_wasm: "bin/widget.wasm".to_owned(),
            max_memory_mib: 16,
            fuel_budget: 500_000,
            timeout_ms: 100,
            permissions: vec![
                WasmPluginPermission::ReadSystemMetrics,
                WasmPluginPermission::EmitWidgetMetric,
            ],
        }
    }

    #[test]
    fn loads_valid_manifest_with_wasm_magic_and_executes_mock_runtime()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let plugin_dir = tmp.path().join("cpu-spark");
        fs::create_dir_all(plugin_dir.join("bin"))?;
        let mut payload = WASM_MAGIC_HEADER.to_vec();
        payload.extend_from_slice(&[0x00, 0x01, 0x02]);
        fs::write(plugin_dir.join("bin/widget.wasm"), payload)?;

        let plugin = load_verified_wasm_plugin(&plugin_dir, &valid_manifest())?;
        let runtime = MockWasmRuntime;
        let out = runtime.execute_widget_tick(&plugin, WasmPluginPermission::ReadSystemMetrics)?;
        assert_eq!(out.plugin_id, "cpu-spark");
        assert!(out.fuel_consumed <= plugin.manifest.fuel_budget);
        Ok(())
    }

    #[test]
    fn rejects_invalid_wasm_magic_and_excessive_resource_caps()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let plugin_dir = tmp.path().join("bad-magic");
        fs::create_dir_all(plugin_dir.join("bin"))?;
        fs::write(plugin_dir.join("bin/widget.wasm"), b"NOT_WASM_PAYLOAD")?;

        let magic_err = load_verified_wasm_plugin(&plugin_dir, &valid_manifest())
            .err()
            .map(|e| e.to_string());
        assert!(magic_err.as_deref().is_some_and(|m| m.contains("magic")));

        let mut high_mem = valid_manifest();
        high_mem.max_memory_mib = MAX_WASM_MEMORY_MIB + 1;
        assert!(validate_plugin_manifest(&high_mem).is_err());

        let mut high_fuel = valid_manifest();
        high_fuel.fuel_budget = MAX_WASM_FUEL_BUDGET + 1;
        assert!(validate_plugin_manifest(&high_fuel).is_err());
        Ok(())
    }

    #[test]
    fn denies_undeclared_permissions() {
        let manifest = valid_manifest();
        let err = enforce_plugin_permission(&manifest, WasmPluginPermission::ReadClock)
            .err()
            .map(|e| e.to_string());
        assert!(
            err.as_deref()
                .is_some_and(|m| m.contains("lacks required permission"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinks_and_path_traversal_in_entry() -> Result<(), Box<dyn std::error::Error>> {
        let mut trav = valid_manifest();
        trav.entry_wasm = "../escape.wasm".to_owned();
        assert!(validate_plugin_manifest(&trav).is_err());

        let tmp = tempfile::tempdir()?;
        let outside = tmp.path().join("outside.wasm");
        fs::write(&outside, WASM_MAGIC_HEADER)?;
        let plugin_dir = tmp.path().join("sym-plugin");
        fs::create_dir_all(plugin_dir.join("bin"))?;
        std::os::unix::fs::symlink(&outside, plugin_dir.join("bin/widget.wasm"))?;

        let err = load_verified_wasm_plugin(&plugin_dir, &valid_manifest())
            .err()
            .map(|e| e.to_string());
        assert!(err.as_deref().is_some_and(|m| m.contains("symlink")));
        Ok(())
    }
}
