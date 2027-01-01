#![forbid(unsafe_code)]

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use aether_protocol::ThemeManifest;
use serde_json::Value;

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempWorkspace {
    root: PathBuf,
}

impl TempWorkspace {
    fn new(label: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let seq = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("aether-p082-{label}-{}-{seq}", std::process::id()));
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

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = if (crc & 1) != 0 { 0xEDB8_8320 } else { 0 };
            crc = (crc >> 1) ^ mask;
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in bytes {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    (b << 16) | a
}

fn push_png_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    let len = u32::try_from(data.len()).unwrap_or(0);
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let mut crc_input = Vec::with_capacity(4 + data.len());
    crc_input.extend_from_slice(chunk_type);
    crc_input.extend_from_slice(data);
    out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
}

fn write_tiny_png(path: &Path, r: u8, g: u8, b: u8) -> Result<(), Box<dyn std::error::Error>> {
    let side: u32 = 4;
    let mut row = Vec::with_capacity(1 + (side as usize) * 3);
    row.push(0);
    for _ in 0..side {
        row.extend_from_slice(&[r, g, b]);
    }
    let mut raw = Vec::with_capacity((side as usize) * row.len());
    for _ in 0..side {
        raw.extend_from_slice(&row);
    }
    let raw_len = u16::try_from(raw.len()).unwrap_or(0);
    let mut zlib = Vec::with_capacity(raw.len() + 11);
    zlib.extend_from_slice(&[0x78, 0x01, 0x01]);
    zlib.extend_from_slice(&raw_len.to_le_bytes());
    zlib.extend_from_slice(&(!raw_len).to_le_bytes());
    zlib.extend_from_slice(&raw);
    zlib.extend_from_slice(&adler32(&raw).to_be_bytes());

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&side.to_be_bytes());
    ihdr.extend_from_slice(&side.to_be_bytes());
    ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);

    let mut png = Vec::with_capacity(zlib.len() + 64);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);
    push_png_chunk(&mut png, b"IHDR", &ihdr);
    push_png_chunk(&mut png, b"IDAT", &zlib);
    push_png_chunk(&mut png, b"IEND", &[]);
    fs::write(path, png)?;
    Ok(())
}

fn aetherctl_bin() -> &'static str {
    env!("CARGO_BIN_EXE_aetherctl")
}

#[test]
fn creates_valid_schema_v2_theme_under_xdg_generated_dir() -> Result<(), Box<dyn std::error::Error>>
{
    let ws = TempWorkspace::new("schema-v2")?;
    let xdg_cfg = ws.path().join("cfg");
    let img = ws.path().join("forest.png");
    write_tiny_png(&img, 42, 108, 74)?;

    let out = Command::new(aetherctl_bin())
        .env("XDG_CONFIG_HOME", &xdg_cfg)
        .args([
            "theme",
            "from-wallpaper",
            &img.to_string_lossy(),
            "--name",
            "Bosque Neón",
            "--mode",
            "dark",
            "--variant",
            "vibrant",
            "--mascot",
            "evergreen",
            "--panel-transition",
            "ink-wipe",
            "--surface-grain",
            "paper-fiber",
            "--json",
        ])
        .output()?;
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let theme_dir = xdg_cfg.join("aether/themes/generated/bosque-neon");
    assert!(theme_dir.join("manifest.json").is_file());
    assert!(theme_dir.join("wallpapers/cover.png").is_file());
    assert!(theme_dir.join("palette_m3.json").is_file());

    let raw_manifest = fs::read_to_string(theme_dir.join("manifest.json"))?;
    let manifest: ThemeManifest = serde_json::from_str(&raw_manifest)?;
    manifest.validate()?;
    assert_eq!(manifest.schema_version, 2);
    assert_eq!(manifest.id.as_str(), "bosque-neon");
    assert_eq!(manifest.name, "Bosque Neón");
    assert!(manifest.default_pet.is_some());
    Ok(())
}

#[test]
fn guarantees_apca_75_in_light_and_dark_modes() -> Result<(), Box<dyn std::error::Error>> {
    let ws = TempWorkspace::new("apca")?;
    let xdg_cfg = ws.path().join("cfg");
    let dark_img = ws.path().join("night.png");
    let light_img = ws.path().join("paper.png");
    write_tiny_png(&dark_img, 18, 22, 34)?;
    write_tiny_png(&light_img, 240, 236, 228)?;

    for (img, id, mode) in [
        (dark_img, "night-test", "dark"),
        (light_img, "paper-test", "light"),
    ] {
        let out = Command::new(aetherctl_bin())
            .env("XDG_CONFIG_HOME", &xdg_cfg)
            .args([
                "theme",
                "from-wallpaper",
                &img.to_string_lossy(),
                "--id",
                id,
                "--mode",
                mode,
                "--json",
            ])
            .output()?;
        assert!(
            out.status.success(),
            "stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let json: Value = serde_json::from_slice(&out.stdout)?;
        let apca = json["apca_lc"].as_f64().unwrap_or(0.0);
        assert!(apca >= 75.0, "expected APCA >= 75 for {mode}, got {apca}");
    }
    Ok(())
}

#[test]
fn emits_expected_json_contract_fields() -> Result<(), Box<dyn std::error::Error>> {
    let ws = TempWorkspace::new("json")?;
    let xdg_cfg = ws.path().join("cfg");
    let img = ws.path().join("ocean.png");
    write_tiny_png(&img, 30, 88, 128)?;

    let out = Command::new(aetherctl_bin())
        .env("XDG_CONFIG_HOME", &xdg_cfg)
        .args(["theme", "from-wallpaper", &img.to_string_lossy(), "--json"])
        .output()?;
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let json: Value = serde_json::from_slice(&out.stdout)?;
    assert_eq!(json["theme_id"].as_str(), Some("chameleon-ocean"));
    assert!(json["theme_dir"].as_str().is_some());
    assert!(json["mode"].as_str().is_some());
    assert!(json["selected_variant"].as_str().is_some());
    assert_eq!(json["candidates"].as_array().map(Vec::len), Some(3));
    assert!(json["apca_lc"].as_f64().is_some());
    assert!(json["manifest"].is_object());
    Ok(())
}

#[test]
fn rejects_symlinks_and_non_image_extensions_fail_closed() -> Result<(), Box<dyn std::error::Error>>
{
    let ws = TempWorkspace::new("reject")?;
    let xdg_cfg = ws.path().join("cfg");
    let real_img = ws.path().join("real.png");
    write_tiny_png(&real_img, 40, 80, 60)?;
    let link_img = ws.path().join("link.png");
    symlink(&real_img, &link_img)?;

    let sym_out = Command::new(aetherctl_bin())
        .env("XDG_CONFIG_HOME", &xdg_cfg)
        .args(["theme", "from-wallpaper", &link_img.to_string_lossy()])
        .output()?;
    assert!(!sym_out.status.success(), "symlink input must be rejected");
    assert!(!xdg_cfg.exists());

    let bad_ext = ws.path().join("notes.txt");
    fs::write(&bad_ext, b"not an image")?;
    let ext_out = Command::new(aetherctl_bin())
        .env("XDG_CONFIG_HOME", &xdg_cfg)
        .args(["theme", "from-wallpaper", &bad_ext.to_string_lossy()])
        .output()?;
    assert!(
        !ext_out.status.success(),
        "non-image extension must be rejected"
    );
    assert!(!xdg_cfg.exists());
    Ok(())
}

#[test]
fn never_mutates_official_repo_themes_registry() -> Result<(), Box<dyn std::error::Error>> {
    let ws = TempWorkspace::new("isolation")?;
    let xdg_cfg = ws.path().join("cfg");
    let img = ws.path().join("sunrise.png");
    write_tiny_png(&img, 190, 96, 52)?;

    let registry_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/registry.json");
    let before = fs::read(&registry_path)?;

    let out = Command::new(aetherctl_bin())
        .env("XDG_CONFIG_HOME", &xdg_cfg)
        .args([
            "theme",
            "from-wallpaper",
            &img.to_string_lossy(),
            "--id",
            "sunrise-custom",
        ])
        .output()?;
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );

    let after = fs::read(&registry_path)?;
    assert_eq!(
        before, after,
        "official themes/registry.json must remain untouched"
    );
    assert!(
        xdg_cfg
            .join("aether/themes/generated/sunrise-custom/manifest.json")
            .is_file()
    );
    Ok(())
}
