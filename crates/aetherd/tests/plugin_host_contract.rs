#![forbid(unsafe_code)]

use std::fs;
use std::path::Path;

use aether_core::WASM_MAGIC_HEADER;
use aetherd::plugin_host::{
    default_plugins_dir, discover_plugins_in, execute_plugin_smoke_in, inspect_plugin_in,
    validate_plugin_dir,
};
use tempfile::tempdir;

fn minimal_tick_wasm_bytes() -> Vec<u8> {
    let mut out = WASM_MAGIC_HEADER.to_vec();
    out.extend_from_slice(&[0x01, 0x05, 0x01, 0x60, 0x00, 0x01, 0x7f]);
    out.extend_from_slice(&[0x03, 0x02, 0x01, 0x00]);
    out.extend_from_slice(&[
        0x07, 0x0f, 0x01, 0x0b, b'a', b'e', b't', b'h', b'e', b'r', b'_', b't', b'i', b'c', b'k',
        0x00, 0x00,
    ]);
    out.extend_from_slice(&[0x0a, 0x06, 0x01, 0x04, 0x00, 0x41, 0x2a, 0x0b]);
    out
}

fn seed_plugin_fixture(plugins_dir: &Path, id: &str) -> Result<(), Box<dyn std::error::Error>> {
    let plugin_dir = plugins_dir.join(id);
    fs::create_dir_all(plugin_dir.join("bin"))?;
    let manifest = serde_json::json!({
        "id": id,
        "version": "1.0.0",
        "entry_wasm": "bin/widget.wasm",
        "max_memory_mib": 16,
        "fuel_budget": 500000,
        "timeout_ms": 200,
        "permissions": ["read_system_metrics", "emit_widget_metric"]
    });
    fs::write(
        plugin_dir.join("plugin.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    fs::write(
        plugin_dir.join("bin/widget.wasm"),
        minimal_tick_wasm_bytes(),
    )?;
    Ok(())
}

#[test]
fn discovers_validates_and_rejects_symlinks_and_traversal() -> Result<(), Box<dyn std::error::Error>>
{
    let tmp = tempdir()?;
    let plugins_dir = default_plugins_dir(tmp.path());
    seed_plugin_fixture(&plugins_dir, "cpu-widget")?;

    #[cfg(unix)]
    {
        let outside = tmp.path().join("outside-plugin");
        fs::create_dir_all(&outside)?;
        std::os::unix::fs::symlink(&outside, plugins_dir.join("sym-plugin"))?;
    }

    let list = discover_plugins_in(&plugins_dir);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, "cpu-widget");
    assert!(list[0].valid);

    let inspected = inspect_plugin_in(&plugins_dir, "cpu-widget")?;
    assert!(inspected.valid);
    assert!(inspect_plugin_in(&plugins_dir, "../escape").is_err());

    let verified = validate_plugin_dir(&plugins_dir.join("cpu-widget"))?;
    assert_eq!(verified.manifest.id, "cpu-widget");
    Ok(())
}

#[cfg(not(feature = "wasm-plugins"))]
#[tokio::test]
async fn smoke_returns_feature_disabled_in_default_build() -> Result<(), Box<dyn std::error::Error>>
{
    let tmp = tempdir()?;
    let plugins_dir = default_plugins_dir(tmp.path());
    seed_plugin_fixture(&plugins_dir, "cpu-widget")?;
    let err = execute_plugin_smoke_in(&plugins_dir.join("cpu-widget"))
        .await
        .err()
        .ok_or("expected FeatureDisabled error")?;
    assert!(err.to_string().contains("wasm-plugins"));
    Ok(())
}

#[cfg(feature = "wasm-plugins")]
#[tokio::test]
async fn smoke_executes_fixture_and_emits_validated_widget_ndjson()
-> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let plugins_dir = default_plugins_dir(tmp.path());
    seed_plugin_fixture(&plugins_dir, "cpu-widget")?;
    let result = execute_plugin_smoke_in(&plugins_dir.join("cpu-widget")).await?;
    assert_eq!(result.plugin_id, "cpu-widget");
    assert_eq!(result.label, "tick:42");
    assert!(result.fuel_consumed > 0);
    assert!(result.widget_ndjson.len() <= 64 * 1024);
    assert!(result.widget_ndjson.contains("\"sdk_version\":1"));
    assert!(result.widget_ndjson.contains("tick:42"));
    Ok(())
}
