#![forbid(unsafe_code)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use aether_core::{audit_theme_directory_quota, sha256_hex};
use serde_json::Value;

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempWorkspace {
    root: PathBuf,
}

impl TempWorkspace {
    fn new(label: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("aether-p083-{label}-{}-{seq}", std::process::id()));
        if root.exists() {
            fs::remove_dir_all(&root)?;
        }
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    fn path(&self) -> &Path {
        &self.root
    }
}

impl Drop for TempWorkspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn write_valid_theme(dir: &Path, id: &str) -> Result<(), Box<dyn std::error::Error>> {
    fs::create_dir_all(dir.join("wallpapers"))?;
    fs::write(dir.join("wallpapers/main.png"), b"tiny-fixture")?;
    let manifest = serde_json::json!({
        "schema_version": 2,
        "id": id,
        "name": "Pack Test",
        "author": "Tester",
        "version": "1.0.0",
        "mode": "dark",
        "color_strategy": "oklch_apca",
        "default_wallpaper": "wallpapers/main.png",
        "geometry": { "rounding": 12, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
        "physics": { "bezier": [0.22, 1.0, 0.36, 1.0], "duration_ms": 200 },
        "effects": { "blur_enabled": true, "blur_size": 6, "blur_passes": 2 }
    });
    fs::write(
        dir.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    Ok(())
}

fn aetherctl_bin() -> &'static str {
    env!("CARGO_BIN_EXE_aetherctl")
}

#[test]
fn packs_valid_theme_and_writes_verifiable_sha256_sidecar() -> Result<(), Box<dyn std::error::Error>>
{
    let ws = TempWorkspace::new("valid-pack")?;
    let theme_dir = ws.path().join("pack-demo");
    let out_dir = ws.path().join("out");
    write_valid_theme(&theme_dir, "pack-demo")?;

    let out = Command::new(aetherctl_bin())
        .args([
            "theme",
            "pack",
            &theme_dir.to_string_lossy(),
            "--out",
            &out_dir.to_string_lossy(),
            "--json",
        ])
        .output()?;
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let archive = out_dir.join("pack-demo.aether.tar.zst");
    let sidecar = out_dir.join("pack-demo.aether.tar.zst.sha256");
    assert!(archive.is_file());
    assert!(sidecar.is_file());

    let actual_hex = sha256_hex(&fs::read(&archive)?);
    let sidecar_text = fs::read_to_string(&sidecar)?;
    assert_eq!(
        sidecar_text,
        format!("{actual_hex}  pack-demo.aether.tar.zst\n")
    );
    Ok(())
}

#[test]
fn rejects_symlink_inside_theme_directory() -> Result<(), Box<dyn std::error::Error>> {
    let ws = TempWorkspace::new("symlink")?;
    let theme_dir = ws.path().join("sym-demo");
    let out_dir = ws.path().join("out");
    write_valid_theme(&theme_dir, "sym-demo")?;
    symlink(
        theme_dir.join("manifest.json"),
        theme_dir.join("escape.json"),
    )?;

    let audit = audit_theme_directory_quota(&theme_dir)?;
    assert_eq!(audit.symlink_count, 1);
    assert!(!audit.is_valid());

    let out = Command::new(aetherctl_bin())
        .args([
            "theme",
            "pack",
            &theme_dir.to_string_lossy(),
            "--out",
            &out_dir.to_string_lossy(),
        ])
        .output()?;
    assert!(!out.status.success());
    assert!(!out_dir.join("sym-demo.aether.tar.zst").exists());
    Ok(())
}

#[test]
fn rejects_theme_exceeding_fifty_file_quota() -> Result<(), Box<dyn std::error::Error>> {
    let ws = TempWorkspace::new("file-limit")?;
    let theme_dir = ws.path().join("many-files");
    let out_dir = ws.path().join("out");
    write_valid_theme(&theme_dir, "many-files")?;
    fs::create_dir_all(theme_dir.join("extra"))?;
    for idx in 0..50 {
        fs::write(theme_dir.join(format!("extra/f{idx}.txt")), b"x")?;
    }

    let audit = audit_theme_directory_quota(&theme_dir)?;
    assert!(audit.file_count > audit.max_files);
    assert!(!audit.is_valid());

    let out = Command::new(aetherctl_bin())
        .args([
            "theme",
            "pack",
            &theme_dir.to_string_lossy(),
            "--out",
            &out_dir.to_string_lossy(),
        ])
        .output()?;
    assert!(!out.status.success());
    Ok(())
}

#[test]
fn reports_over_50mib_quota_violation_via_sparse_file() -> Result<(), Box<dyn std::error::Error>> {
    let ws = TempWorkspace::new("size-limit")?;
    let theme_dir = ws.path().join("huge-demo");
    write_valid_theme(&theme_dir, "huge-demo")?;
    let big = fs::File::create(theme_dir.join("wallpapers/big.bin"))?;
    big.set_len(51 * 1024 * 1024)?;

    let audit = audit_theme_directory_quota(&theme_dir)?;
    assert!(audit.schema_valid);
    assert!(audit.total_bytes > audit.max_bytes);
    assert!(!audit.is_valid());
    assert!(audit.violations.iter().any(|v| v.contains("exceeds limit")));
    Ok(())
}

#[test]
fn audit_only_json_inspects_without_creating_archives() -> Result<(), Box<dyn std::error::Error>> {
    let ws = TempWorkspace::new("audit-only")?;
    let theme_dir = ws.path().join("audit-demo");
    let out_dir = ws.path().join("out");
    write_valid_theme(&theme_dir, "audit-demo")?;

    let out = Command::new(aetherctl_bin())
        .args([
            "theme",
            "pack",
            &theme_dir.to_string_lossy(),
            "--out",
            &out_dir.to_string_lossy(),
            "--audit-only",
            "--json",
        ])
        .output()?;
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!out_dir.exists());

    let json: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(json["schema_valid"].as_bool(), Some(true));
    assert_eq!(json["symlink_count"].as_u64(), Some(0));
    assert_eq!(json["violations"].as_array().map(Vec::len), Some(0));
    assert_eq!(json["max_files"].as_u64(), Some(50));
    assert_eq!(json["max_bytes"].as_u64(), Some(50 * 1024 * 1024));
    Ok(())
}
