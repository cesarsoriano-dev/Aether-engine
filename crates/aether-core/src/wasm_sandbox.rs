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

#[cfg(feature = "wasm-plugins")]
struct WasmiHostState {
    limits: wasmi::StoreLimits,
}

#[cfg(feature = "wasm-plugins")]
#[derive(Debug, Default, Clone, Copy)]
pub struct WasmiSandboxRuntime;

#[cfg(feature = "wasm-plugins")]
impl WasmiSandboxRuntime {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

#[cfg(feature = "wasm-plugins")]
impl WasmSandboxRuntime for WasmiSandboxRuntime {
    fn execute_widget_tick(
        &self,
        plugin: &VerifiedWasmPlugin,
        required_permission: WasmPluginPermission,
    ) -> Result<WasmTickOutput, CoreError> {
        validate_plugin_manifest(&plugin.manifest)?;
        enforce_plugin_permission(&plugin.manifest, required_permission)?;
        if (plugin.wasm_bytes.len() as u64) > MAX_WASM_BINARY_BYTES {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "WASM binary exceeds maximum {MAX_WASM_BINARY_BYTES} bytes"
            )));
        }
        validate_wasm_magic_header(&plugin.wasm_bytes)?;

        let mut config = wasmi::Config::default();
        config.consume_fuel(true);
        let engine = wasmi::Engine::new(&config);
        let module = wasmi::Module::new(&engine, &plugin.wasm_bytes)
            .map_err(|err| CoreError::UnsafeThemeArchive(format!("invalid WASM module: {err}")))?;

        let mem_limit = (plugin.manifest.max_memory_mib as usize).saturating_mul(1024 * 1024);
        let limits = wasmi::StoreLimitsBuilder::new()
            .memory_size(mem_limit)
            .instances(1)
            .tables(2)
            .memories(1)
            .build();
        let mut store = wasmi::Store::new(&engine, WasmiHostState { limits });
        store.limiter(|state| &mut state.limits);
        store
            .set_fuel(plugin.manifest.fuel_budget)
            .map_err(|err| CoreError::UnsafeThemeArchive(format!("fuel setup failed: {err}")))?;

        let linker = <wasmi::Linker<WasmiHostState>>::new(&engine);
        let started = std::time::Instant::now();
        let instance = linker
            .instantiate(&mut store, &module)
            .map_err(|err| {
                CoreError::UnsafeThemeArchive(format!("WASM instantiation failed: {err}"))
            })?
            .start(&mut store)
            .map_err(|err| CoreError::UnsafeThemeArchive(format!("WASM start failed: {err}")))?;
        let tick_fn = instance
            .get_typed_func::<(), i32>(&store, "aether_tick")
            .map_err(|err| {
                CoreError::UnsafeThemeArchive(format!("missing exported aether_tick: {err}"))
            })?;
        let value = tick_fn.call(&mut store, ()).map_err(|err| {
            CoreError::UnsafeThemeArchive(format!("WASM execution trapped: {err}"))
        })?;
        let elapsed_ms = started.elapsed().as_millis() as u64;
        if elapsed_ms > plugin.manifest.timeout_ms {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "WASM plugin exceeded timeout {} ms (elapsed {} ms)",
                plugin.manifest.timeout_ms, elapsed_ms
            )));
        }
        let remaining_fuel = store.get_fuel().unwrap_or(0);
        let fuel_consumed = plugin.manifest.fuel_budget.saturating_sub(remaining_fuel);
        Ok(WasmTickOutput {
            plugin_id: plugin.manifest.id.clone(),
            label: format!("tick:{value}"),
            fuel_consumed,
        })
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

    #[cfg(feature = "wasm-plugins")]
    fn minimal_tick_wasm_bytes() -> Vec<u8> {
        let mut out = WASM_MAGIC_HEADER.to_vec();
        out.extend_from_slice(&[0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7f]);
        out.extend_from_slice(&[0x03, 0x02, 0x01, 0x00]);
        out.extend_from_slice(&[
            0x07, 0x0f, 0x01, 0x0b, b'a', b'e', b't', b'h', b'e', b'r', b'_', b't', b'i', b'c',
            b'k', 0x00, 0x00,
        ]);
        out.extend_from_slice(&[0x0a, 0x06, 0x01, 0x04, 0x00, 0x41, 0x2a, 0x0b]);
        out
    }

    #[cfg(feature = "wasm-plugins")]
    fn infinite_loop_wasm_bytes() -> Vec<u8> {
        let mut out = WASM_MAGIC_HEADER.to_vec();
        out.extend_from_slice(&[0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7f]);
        out.extend_from_slice(&[0x03, 0x02, 0x01, 0x00]);
        out.extend_from_slice(&[
            0x07, 0x0f, 0x01, 0x0b, b'a', b'e', b't', b'h', b'e', b'r', b'_', b't', b'i', b'c',
            b'k', 0x00, 0x00,
        ]);
        out.extend_from_slice(&[
            0x0a, 0x0b, 0x01, 0x09, 0x00, 0x03, 0x40, 0x0c, 0x00, 0x0b, 0x41, 0x00, 0x0b,
        ]);
        out
    }

    #[cfg(feature = "wasm-plugins")]
    #[test]
    fn wasmi_executes_valid_module_and_rejects_fuel_exhaustion_and_undeclared_perms()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let plugin_dir = tmp.path().join("wasmi-widget");
        fs::create_dir_all(plugin_dir.join("bin"))?;
        fs::write(
            plugin_dir.join("bin/widget.wasm"),
            minimal_tick_wasm_bytes(),
        )?;

        let manifest = valid_manifest();
        let plugin = load_verified_wasm_plugin(&plugin_dir, &manifest)?;
        let runtime = WasmiSandboxRuntime::new();

        let output =
            runtime.execute_widget_tick(&plugin, WasmPluginPermission::ReadSystemMetrics)?;
        assert_eq!(output.plugin_id, "cpu-spark");
        assert_eq!(output.label, "tick:42");
        assert!(output.fuel_consumed > 0);
        assert!(output.fuel_consumed <= manifest.fuel_budget);

        let perm_err = runtime
            .execute_widget_tick(&plugin, WasmPluginPermission::ReadActiveTheme)
            .err()
            .map(|e| e.to_string());
        assert!(
            perm_err
                .as_deref()
                .is_some_and(|m| m.contains("lacks required permission"))
        );

        let loop_dir = tmp.path().join("wasmi-loop");
        fs::create_dir_all(loop_dir.join("bin"))?;
        fs::write(loop_dir.join("bin/widget.wasm"), infinite_loop_wasm_bytes())?;
        let mut tight_manifest = valid_manifest();
        tight_manifest.fuel_budget = 2_000;
        let loop_plugin = load_verified_wasm_plugin(&loop_dir, &tight_manifest)?;
        let fuel_err = runtime
            .execute_widget_tick(&loop_plugin, WasmPluginPermission::ReadSystemMetrics)
            .err()
            .map(|e| e.to_string());
        assert!(fuel_err.as_deref().is_some_and(|m| m.contains("trapped")));
        Ok(())
    }
}
