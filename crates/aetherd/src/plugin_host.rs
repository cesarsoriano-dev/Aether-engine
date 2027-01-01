use std::fs;
use std::path::{Path, PathBuf};
#[cfg(feature = "wasm-plugins")]
use std::time::Duration;

use aether_core::{
    MAX_WASM_PLUGIN_ID_LEN, PluginManifest, VerifiedWasmPlugin, load_verified_wasm_plugin,
};
#[cfg(feature = "wasm-plugins")]
use aether_core::{
    MAX_WASM_TIMEOUT_MS, WasmPluginPermission, WasmSandboxRuntime, WasmTickOutput,
    WasmiSandboxRuntime,
};
#[cfg(feature = "wasm-plugins")]
use aether_protocol::{
    AETHER_IPC_SDK_VERSION, DeclarativeWidgetPayload, WidgetElement, WidgetId, encode_widget_ndjson,
};
use thiserror::Error;

pub const PLUGIN_MANIFEST_FILENAME: &str = "plugin.json";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSummary {
    pub id: String,
    pub version: String,
    pub entry_wasm: String,
    pub permissions: Vec<String>,
    pub valid: bool,
    pub path: PathBuf,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginSmokeResult {
    pub plugin_id: String,
    pub label: String,
    pub fuel_consumed: u64,
    pub widget_ndjson: String,
}

#[derive(Debug, Error)]
pub enum PluginHostError {
    #[error("runtime feature '{0}' is disabled in this build")]
    FeatureDisabled(&'static str),
    #[error("plugin '{0}' not found")]
    NotFound(String),
    #[error("invalid plugin manifest: {0}")]
    InvalidManifest(String),
    #[error("plugin execution failed: {0}")]
    ExecutionFailed(String),
    #[error("invalid emitted widget payload: {0}")]
    InvalidWidgetPayload(String),
    #[error("plugin I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[must_use]
pub fn default_plugins_dir(config_home: &Path) -> PathBuf {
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

fn load_manifest_non_symlink(plugin_dir: &Path) -> Result<PluginManifest, PluginHostError> {
    let dir_meta = fs::symlink_metadata(plugin_dir).map_err(|source| PluginHostError::Io {
        path: plugin_dir.to_path_buf(),
        source,
    })?;
    if dir_meta.file_type().is_symlink() || !dir_meta.file_type().is_dir() {
        return Err(PluginHostError::InvalidManifest(
            "plugin directory must be a regular non-symlink directory".to_owned(),
        ));
    }
    let manifest_path = plugin_dir.join(PLUGIN_MANIFEST_FILENAME);
    let meta = fs::symlink_metadata(&manifest_path).map_err(|source| PluginHostError::Io {
        path: manifest_path.clone(),
        source,
    })?;
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err(PluginHostError::InvalidManifest(
            "plugin.json must be a regular non-symlink file".to_owned(),
        ));
    }
    let raw = fs::read_to_string(&manifest_path).map_err(|source| PluginHostError::Io {
        path: manifest_path,
        source,
    })?;
    serde_json::from_str::<PluginManifest>(&raw)
        .map_err(|err| PluginHostError::InvalidManifest(err.to_string()))
}

pub fn validate_plugin_dir(plugin_dir: &Path) -> Result<VerifiedWasmPlugin, PluginHostError> {
    let manifest = load_manifest_non_symlink(plugin_dir)?;
    load_verified_wasm_plugin(plugin_dir, &manifest)
        .map_err(|err| PluginHostError::InvalidManifest(err.to_string()))
}

fn summarize_dir(plugin_dir: &Path) -> Option<PluginSummary> {
    let dir_meta = fs::symlink_metadata(plugin_dir).ok()?;
    if dir_meta.file_type().is_symlink() || !dir_meta.file_type().is_dir() {
        return None;
    }
    match validate_plugin_dir(plugin_dir) {
        Ok(verified) => {
            let permissions = verified
                .manifest
                .permissions
                .iter()
                .map(|p| format!("{p:?}"))
                .collect();
            Some(PluginSummary {
                id: verified.manifest.id,
                version: verified.manifest.version,
                entry_wasm: verified.manifest.entry_wasm,
                permissions,
                valid: true,
                path: plugin_dir.to_path_buf(),
                error: None,
            })
        }
        Err(err) => {
            let fallback_id = plugin_dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("unknown")
                .to_owned();
            Some(PluginSummary {
                id: fallback_id,
                version: String::new(),
                entry_wasm: String::new(),
                permissions: Vec::new(),
                valid: false,
                path: plugin_dir.to_path_buf(),
                error: Some(err.to_string()),
            })
        }
    }
}

#[must_use]
pub fn discover_plugins_in(plugins_dir: &Path) -> Vec<PluginSummary> {
    let Ok(entries) = fs::read_dir(plugins_dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        if let Some(summary) = summarize_dir(&entry.path()) {
            out.push(summary);
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

pub fn inspect_plugin_in(plugins_dir: &Path, id: &str) -> Result<PluginSummary, PluginHostError> {
    if !is_safe_plugin_id(id) {
        return Err(PluginHostError::InvalidManifest(format!(
            "invalid plugin id '{id}'"
        )));
    }
    let dir = plugins_dir.join(id);
    if !dir.exists() {
        return Err(PluginHostError::NotFound(id.to_owned()));
    }
    summarize_dir(&dir).ok_or_else(|| PluginHostError::NotFound(id.to_owned()))
}

#[cfg(feature = "wasm-plugins")]
fn build_widget_ndjson(output: &WasmTickOutput) -> Result<String, PluginHostError> {
    let widget_id = WidgetId::new(output.plugin_id.as_str())
        .map_err(|err| PluginHostError::InvalidWidgetPayload(err.to_string()))?;
    let payload = DeclarativeWidgetPayload {
        sdk_version: AETHER_IPC_SDK_VERSION,
        id: widget_id,
        title: output.plugin_id.clone(),
        elements: vec![WidgetElement::Metric {
            label: "tick".to_owned(),
            value: output.label.clone(),
            unit: None,
            accent: None,
        }],
        tooltip: None,
    };
    encode_widget_ndjson(&payload)
        .map_err(|err| PluginHostError::InvalidWidgetPayload(err.to_string()))
}

#[cfg(feature = "wasm-plugins")]
pub async fn execute_plugin_smoke_in(
    plugin_dir: &Path,
) -> Result<PluginSmokeResult, PluginHostError> {
    let verified = validate_plugin_dir(plugin_dir)?;
    let required = verified
        .manifest
        .permissions
        .first()
        .copied()
        .unwrap_or(WasmPluginPermission::None);
    let timeout_ms = verified.manifest.timeout_ms.min(MAX_WASM_TIMEOUT_MS);

    let join = tokio::task::spawn_blocking(move || {
        WasmiSandboxRuntime::new().execute_widget_tick(&verified, required)
    });
    let output = tokio::time::timeout(Duration::from_millis(timeout_ms), join)
        .await
        .map_err(|_| PluginHostError::ExecutionFailed(format!("timed out after {timeout_ms} ms")))?
        .map_err(|err| PluginHostError::ExecutionFailed(err.to_string()))?
        .map_err(|err| PluginHostError::ExecutionFailed(err.to_string()))?;

    let widget_ndjson = build_widget_ndjson(&output)?;
    Ok(PluginSmokeResult {
        plugin_id: output.plugin_id,
        label: output.label,
        fuel_consumed: output.fuel_consumed,
        widget_ndjson,
    })
}

#[cfg(not(feature = "wasm-plugins"))]
pub async fn execute_plugin_smoke_in(
    plugin_dir: &Path,
) -> Result<PluginSmokeResult, PluginHostError> {
    let _verified = validate_plugin_dir(plugin_dir)?;
    Err(PluginHostError::FeatureDisabled("wasm-plugins"))
}
