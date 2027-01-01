#![forbid(unsafe_code)]

use std::fs;
#[cfg(unix)]
use std::os::unix::fs::symlink;

use aether_core::boot_hydration::{DEFAULT_FALLBACK_CURSOR_THEME, sanitize_cursor_theme_token};
use aether_core::dev_control::sanitize_vpn_target;
use aether_core::markdown_notes::{read_markdown_notes_bounded, validate_markdown_note_path};
use aether_core::portal_gen::validate_assets_prefix;
use aether_core::process_inspector::validate_signal_target;
use aether_core::supply_chain::audit_theme_directory_quota;
use aether_core::wasm_sandbox::{
    PluginManifest, WASM_MAGIC_HEADER, WasmPluginPermission, load_verified_wasm_plugin,
    validate_plugin_manifest,
};
use aether_core::{LocalApiBearerToken, LocalApiConfig, validate_local_api_bind};
use tempfile::tempdir;

#[test]
fn redacts_secrets_and_enforces_loopback_only_bind() -> Result<(), Box<dyn std::error::Error>> {
    let raw_secret = "aether_super_secret_bearer_token_9876543210";
    let token = LocalApiBearerToken::new(raw_secret.to_owned())?;
    let debug_out = format!("{token:?}");
    assert!(debug_out.contains("[REDACTED]"));
    assert!(!debug_out.contains(raw_secret));

    let weak = "short_secret";
    let weak_err = LocalApiBearerToken::new(weak.to_owned())
        .err()
        .ok_or("weak token must fail")?;
    assert!(!weak_err.to_string().contains(weak));

    let cfg = LocalApiConfig::default();
    assert!(!cfg.enabled);
    assert!(validate_local_api_bind("127.0.0.1", 39_481).is_ok());
    assert!(validate_local_api_bind("::1", 39_481).is_ok());
    assert!(validate_local_api_bind("0.0.0.0", 39_481).is_err());
    assert!(validate_local_api_bind("::", 39_481).is_err());
    assert!(validate_local_api_bind("192.168.1.10", 39_481).is_err());
    Ok(())
}

#[test]
fn rejects_traversal_and_symlinks_across_core_boundaries() -> Result<(), Box<dyn std::error::Error>>
{
    let tmp = tempdir()?;

    assert!(validate_assets_prefix("../escape").is_err());
    assert!(validate_assets_prefix("assets/../../etc").is_err());
    assert!(validate_assets_prefix("javascript:alert(1)").is_err());

    let notes_root = tmp.path().join("vault");
    fs::create_dir_all(&notes_root)?;
    let valid_note = notes_root.join("tasks.md");
    fs::write(&valid_note, "- [ ] check\n")?;
    assert!(validate_markdown_note_path(&valid_note, &notes_root).is_ok());
    assert!(validate_markdown_note_path(&notes_root.join("../secret.md"), &notes_root).is_err());

    let theme_dir = tmp.path().join("theme");
    fs::create_dir_all(&theme_dir)?;
    let plugin_dir = tmp.path().join("plugin");
    fs::create_dir_all(plugin_dir.join("bin"))?;

    let traversal_manifest = PluginManifest {
        id: "safe-plugin".to_owned(),
        version: "1.0.0".to_owned(),
        entry_wasm: "../evil.wasm".to_owned(),
        max_memory_mib: 16,
        fuel_budget: 100_000,
        timeout_ms: 100,
        permissions: vec![WasmPluginPermission::None],
    };
    assert!(validate_plugin_manifest(&traversal_manifest).is_err());

    #[cfg(unix)]
    {
        let outside_md = tmp.path().join("outside.md");
        fs::write(&outside_md, "private")?;
        let sym_md = notes_root.join("link.md");
        symlink(&outside_md, &sym_md)?;
        assert!(read_markdown_notes_bounded(&sym_md, &[notes_root]).is_err());

        let outside_file = tmp.path().join("secret.txt");
        fs::write(&outside_file, "leak")?;
        symlink(&outside_file, theme_dir.join("leak.txt"))?;
        let quota = audit_theme_directory_quota(&theme_dir)?;
        assert_eq!(quota.symlink_count, 1);
        assert!(!quota.is_valid());

        let outside_wasm = tmp.path().join("outside.wasm");
        fs::write(&outside_wasm, WASM_MAGIC_HEADER)?;
        symlink(&outside_wasm, plugin_dir.join("bin/widget.wasm"))?;
        let valid_manifest = PluginManifest {
            entry_wasm: "bin/widget.wasm".to_owned(),
            ..traversal_manifest
        };
        assert!(load_verified_wasm_plugin(&plugin_dir, &valid_manifest).is_err());
    }
    Ok(())
}

#[test]
fn rejects_shell_metacharacters_in_cursor_and_vpn_targets() {
    assert_eq!(
        sanitize_cursor_theme_token("Adwaita;rm -rf /"),
        DEFAULT_FALLBACK_CURSOR_THEME
    );
    assert_eq!(
        sanitize_cursor_theme_token("$(whoami)"),
        DEFAULT_FALLBACK_CURSOR_THEME
    );
    assert_eq!(
        sanitize_cursor_theme_token("Bibata-Modern-Ice"),
        "Bibata-Modern-Ice"
    );

    assert!(sanitize_vpn_target("wg0;id").is_err());
    assert!(sanitize_vpn_target("corp$(cat /etc/passwd)").is_err());
    assert!(sanitize_vpn_target("work-vpn").is_ok());
}

#[test]
fn rejects_protected_pids_processes_and_foreign_uids() {
    assert!(validate_signal_target(0, 1000, 1000, &[], "worker").is_err());
    assert!(validate_signal_target(1, 1000, 1000, &[], "systemd").is_err());
    assert!(validate_signal_target(4242, 0, 1000, &[], "worker").is_err());
    assert!(validate_signal_target(4242, 1000, 1000, &[4242], "worker").is_err());
    assert!(validate_signal_target(5555, 1000, 1000, &[], "aetherd").is_err());
    assert!(validate_signal_target(5555, 1000, 1000, &[], "node").is_ok());
}
