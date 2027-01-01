use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::error::CoreError;
use crate::wasm_sandbox::{
    MAX_WASM_BINARY_BYTES, PluginManifest, VerifiedWasmPlugin, WasmPluginPermission,
    WasmSandboxRuntime, WasmTickOutput, enforce_plugin_permission, validate_plugin_manifest,
    validate_wasm_magic_header,
};

struct WasmiHostState {
    limits: wasmi::StoreLimits,
    emitted_metric: Option<i32>,
}

#[derive(Debug, Default, Clone, Copy)]
pub struct WasmiSandboxRuntime;

impl WasmiSandboxRuntime {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

fn required_permission_for_import(module: &str, name: &str) -> Option<WasmPluginPermission> {
    if module != "aether" {
        return None;
    }
    match name {
        "aether_emit_metric" => Some(WasmPluginPermission::EmitWidgetMetric),
        "aether_read_clock" => Some(WasmPluginPermission::ReadClock),
        "aether_read_theme_mode" => Some(WasmPluginPermission::ReadActiveTheme),
        _ => None,
    }
}

fn validate_module_imports(
    manifest: &PluginManifest,
    module: &wasmi::Module,
) -> Result<(), CoreError> {
    for import in module.imports() {
        let Some(required) = required_permission_for_import(import.module(), import.name()) else {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "WASM plugin '{}' imports disallowed host function '{}.{}'",
                manifest.id,
                import.module(),
                import.name()
            )));
        };
        enforce_plugin_permission(manifest, required)?;
    }
    Ok(())
}

fn link_allowed_host_functions(
    manifest: &PluginManifest,
    linker: &mut wasmi::Linker<WasmiHostState>,
) -> Result<(), CoreError> {
    if enforce_plugin_permission(manifest, WasmPluginPermission::EmitWidgetMetric).is_ok() {
        linker
            .func_wrap(
                "aether",
                "aether_emit_metric",
                |mut caller: wasmi::Caller<'_, WasmiHostState>, value: i32| -> i32 {
                    caller.data_mut().emitted_metric = Some(value);
                    value
                },
            )
            .map_err(|err| CoreError::UnsafeThemeArchive(format!("host link failed: {err}")))?;
    }
    if enforce_plugin_permission(manifest, WasmPluginPermission::ReadClock).is_ok() {
        linker
            .func_wrap(
                "aether",
                "aether_read_clock",
                |_caller: wasmi::Caller<'_, WasmiHostState>| -> i64 {
                    SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
                },
            )
            .map_err(|err| CoreError::UnsafeThemeArchive(format!("host link failed: {err}")))?;
    }
    if enforce_plugin_permission(manifest, WasmPluginPermission::ReadActiveTheme).is_ok() {
        linker
            .func_wrap(
                "aether",
                "aether_read_theme_mode",
                |_caller: wasmi::Caller<'_, WasmiHostState>| -> i32 { 0 },
            )
            .map_err(|err| CoreError::UnsafeThemeArchive(format!("host link failed: {err}")))?;
    }
    Ok(())
}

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
        validate_module_imports(&plugin.manifest, &module)?;

        let mem_limit = (plugin.manifest.max_memory_mib as usize).saturating_mul(1024 * 1024);
        let limits = wasmi::StoreLimitsBuilder::new()
            .memory_size(mem_limit)
            .instances(1)
            .tables(2)
            .memories(1)
            .build();
        let mut store = wasmi::Store::new(
            &engine,
            WasmiHostState {
                limits,
                emitted_metric: None,
            },
        );
        store.limiter(|state| &mut state.limits);
        store
            .set_fuel(plugin.manifest.fuel_budget)
            .map_err(|err| CoreError::UnsafeThemeArchive(format!("fuel setup failed: {err}")))?;

        let mut linker = <wasmi::Linker<WasmiHostState>>::new(&engine);
        link_allowed_host_functions(&plugin.manifest, &mut linker)?;

        let started = Instant::now();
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
        let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        if elapsed_ms > plugin.manifest.timeout_ms {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "WASM plugin exceeded timeout {} ms (elapsed {} ms)",
                plugin.manifest.timeout_ms, elapsed_ms
            )));
        }
        let remaining_fuel = store.get_fuel().unwrap_or(0);
        let fuel_consumed = plugin.manifest.fuel_budget.saturating_sub(remaining_fuel);
        let reported = store.data().emitted_metric.unwrap_or(value);
        Ok(WasmTickOutput {
            plugin_id: plugin.manifest.id.clone(),
            label: format!("tick:{reported}"),
            fuel_consumed,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::wasm_sandbox::{MAX_WASM_MEMORY_MIB, WASM_MAGIC_HEADER, load_verified_wasm_plugin};

    fn test_manifest(permissions: Vec<WasmPluginPermission>, fuel_budget: u64) -> PluginManifest {
        PluginManifest {
            id: "wasmi-widget".to_owned(),
            version: "1.0.0".to_owned(),
            entry_wasm: "bin/widget.wasm".to_owned(),
            max_memory_mib: 16,
            fuel_budget,
            timeout_ms: 100,
            permissions,
        }
    }

    fn write_plugin(
        dir: &std::path::Path,
        wasm: &[u8],
        manifest: &PluginManifest,
    ) -> Result<VerifiedWasmPlugin, Box<dyn std::error::Error>> {
        fs::create_dir_all(dir.join("bin"))?;
        fs::write(dir.join("bin/widget.wasm"), wasm)?;
        Ok(load_verified_wasm_plugin(dir, manifest)?)
    }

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

    fn excess_memory_wasm_bytes() -> Vec<u8> {
        let mut out = WASM_MAGIC_HEADER.to_vec();
        out.extend_from_slice(&[0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7f]);
        out.extend_from_slice(&[0x03, 0x02, 0x01, 0x00]);
        out.extend_from_slice(&[0x05, 0x04, 0x01, 0x00, 0x81, 0x04]);
        out.extend_from_slice(&[
            0x07, 0x0f, 0x01, 0x0b, b'a', b'e', b't', b'h', b'e', b'r', b'_', b't', b'i', b'c',
            b'k', 0x00, 0x00,
        ]);
        out.extend_from_slice(&[0x0a, 0x06, 0x01, 0x04, 0x00, 0x41, 0x01, 0x0b]);
        out
    }

    fn clock_import_wasm_bytes() -> Vec<u8> {
        let mut out = WASM_MAGIC_HEADER.to_vec();
        out.extend_from_slice(&[
            0x01, 0x09, 0x02, 0x60, 0x00, 0x01, 0x7e, 0x60, 0x00, 0x01, 0x7f,
        ]);
        let mut import_payload = vec![0x01, 0x06];
        import_payload.extend_from_slice(b"aether");
        import_payload.push(0x11);
        import_payload.extend_from_slice(b"aether_read_clock");
        import_payload.extend_from_slice(&[0x00, 0x00]);
        out.push(0x02);
        out.push(u8::try_from(import_payload.len()).unwrap_or(0));
        out.extend_from_slice(&import_payload);
        out.extend_from_slice(&[0x03, 0x02, 0x01, 0x01]);
        out.extend_from_slice(&[
            0x07, 0x0f, 0x01, 0x0b, b'a', b'e', b't', b'h', b'e', b'r', b'_', b't', b'i', b'c',
            b'k', 0x00, 0x01,
        ]);
        out.extend_from_slice(&[
            0x0a, 0x09, 0x01, 0x07, 0x00, 0x10, 0x00, 0x1a, 0x41, 0x07, 0x0b,
        ]);
        out
    }

    fn missing_export_wasm_bytes() -> Vec<u8> {
        let mut out = WASM_MAGIC_HEADER.to_vec();
        out.extend_from_slice(&[0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7f]);
        out.extend_from_slice(&[0x03, 0x02, 0x01, 0x00]);
        out.extend_from_slice(&[0x0a, 0x06, 0x01, 0x04, 0x00, 0x41, 0x01, 0x0b]);
        out
    }

    #[test]
    fn valid_minimal_wasm_executes_within_fuel_budget() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let manifest = test_manifest(vec![WasmPluginPermission::ReadSystemMetrics], 500_000);
        let plugin = write_plugin(
            &tmp.path().join("valid"),
            &minimal_tick_wasm_bytes(),
            &manifest,
        )?;
        let out = WasmiSandboxRuntime::new()
            .execute_widget_tick(&plugin, WasmPluginPermission::ReadSystemMetrics)?;
        assert_eq!(out.plugin_id, "wasmi-widget");
        assert_eq!(out.label, "tick:42");
        assert!(out.fuel_consumed > 0);
        assert!(out.fuel_consumed <= manifest.fuel_budget);
        Ok(())
    }

    #[test]
    fn infinite_loop_wasm_traps_on_fuel_exhaustion() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let manifest = test_manifest(vec![WasmPluginPermission::ReadSystemMetrics], 2_000);
        let plugin = write_plugin(
            &tmp.path().join("loop"),
            &infinite_loop_wasm_bytes(),
            &manifest,
        )?;
        let err = WasmiSandboxRuntime::new()
            .execute_widget_tick(&plugin, WasmPluginPermission::ReadSystemMetrics)
            .err()
            .ok_or("expected fuel trap")?;
        assert!(err.to_string().contains("trapped"));
        Ok(())
    }

    #[test]
    fn excess_linear_memory_fails_closed_against_32_mib_cap()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let mut manifest = test_manifest(vec![WasmPluginPermission::ReadSystemMetrics], 500_000);
        manifest.max_memory_mib = MAX_WASM_MEMORY_MIB;
        let plugin = write_plugin(
            &tmp.path().join("mem"),
            &excess_memory_wasm_bytes(),
            &manifest,
        )?;
        let err = WasmiSandboxRuntime::new()
            .execute_widget_tick(&plugin, WasmPluginPermission::ReadSystemMetrics)
            .err()
            .ok_or("expected memory limit failure")?;
        assert!(err.to_string().contains("instantiation failed"));
        Ok(())
    }

    #[test]
    fn undeclared_host_permission_import_fails_closed_and_declared_succeeds()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let denied_manifest = test_manifest(vec![WasmPluginPermission::ReadSystemMetrics], 500_000);
        let denied_plugin = write_plugin(
            &tmp.path().join("denied"),
            &clock_import_wasm_bytes(),
            &denied_manifest,
        )?;
        let err = WasmiSandboxRuntime::new()
            .execute_widget_tick(&denied_plugin, WasmPluginPermission::ReadSystemMetrics)
            .err()
            .ok_or("expected permission denial")?;
        assert!(err.to_string().contains("lacks required permission"));

        let allowed_manifest = test_manifest(vec![WasmPluginPermission::ReadClock], 500_000);
        let allowed_plugin = write_plugin(
            &tmp.path().join("allowed"),
            &clock_import_wasm_bytes(),
            &allowed_manifest,
        )?;
        let out = WasmiSandboxRuntime::new()
            .execute_widget_tick(&allowed_plugin, WasmPluginPermission::ReadClock)?;
        assert_eq!(out.label, "tick:7");
        Ok(())
    }

    #[test]
    fn missing_aether_tick_export_fails_closed() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let manifest = test_manifest(vec![WasmPluginPermission::ReadSystemMetrics], 500_000);
        let plugin = write_plugin(
            &tmp.path().join("missing"),
            &missing_export_wasm_bytes(),
            &manifest,
        )?;
        let err = WasmiSandboxRuntime::new()
            .execute_widget_tick(&plugin, WasmPluginPermission::ReadSystemMetrics)
            .err()
            .ok_or("expected missing export error")?;
        assert!(err.to_string().contains("missing exported aether_tick"));
        Ok(())
    }
}
