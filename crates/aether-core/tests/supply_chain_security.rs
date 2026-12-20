//! Security tests verifying malicious community theme packages (Zip-Slip, symlinks,
//! Zip-Bomb, bad SHA-256) are blocked BEFORE touching disk, plus rollback recovery.

use std::fs;
use std::io::Cursor;

use aether_core::{
    CoreError, XdgPaths, build_verified_theme_bundle, create_state_snapshot,
    install_verified_theme_package, parse_aether_install_uri, restore_state_snapshot, sha256_hex,
    verify_and_unpack_theme_archive, verify_and_unpack_with_limits, write_atomic,
};
use aether_protocol::ThemeManifest;
use tempfile::tempdir;

const VALID_MANIFEST_JSON: &str = r#"{
    "schema_version": 2,
    "id": "evergreen",
    "name": "Evergreen",
    "author": "Aether Community",
    "version": "1.0.0",
    "mode": "dark",
    "color_strategy": "oklch_apca",
    "default_wallpaper": "lluvia.jpg",
    "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
    "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 },
    "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }
}"#;

fn compress_tar(tar_bytes: Vec<u8>) -> Result<Vec<u8>, CoreError> {
    zstd::stream::encode_all(Cursor::new(tar_bytes), 3)
        .map_err(|err| CoreError::EncodeFailed(err.to_string()))
}

#[test]
fn parses_valid_aether_install_uri() -> Result<(), CoreError> {
    let id = parse_aether_install_uri("aether://install/evergreen")?;
    assert_eq!(id.as_str(), "evergreen");
    Ok(())
}

#[test]
fn rejects_malicious_aether_uri_with_traversal() {
    let result = parse_aether_install_uri("aether://install/../evil");
    assert!(matches!(result, Err(CoreError::InvalidAetherUri(_))));
}

#[test]
fn blocks_checksum_mismatch_before_decompression() -> Result<(), CoreError> {
    let manifest = ThemeManifest::from_json_str(VALID_MANIFEST_JSON)?;
    let bundle = build_verified_theme_bundle(&manifest, &[])?;
    let wrong_digest = "0".repeat(64);
    let result = verify_and_unpack_theme_archive(&bundle.archive_bytes, &wrong_digest);
    assert!(matches!(result, Err(CoreError::ChecksumMismatch { .. })));
    Ok(())
}

#[test]
fn blocks_zip_slip_path_traversal_archive() -> Result<(), CoreError> {
    let mut tar_buf = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_buf);
        let mut header = tar::Header::new_gnu();
        let data = b"pwned";
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        let path_bytes = b"../escape.txt";
        if let Some(gnu) = header.as_gnu_mut() {
            gnu.name[..path_bytes.len()].copy_from_slice(path_bytes);
        }
        header.set_cksum();
        builder
            .append(&header, &data[..])
            .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
        builder
            .finish()
            .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
    }

    let zst = compress_tar(tar_buf)?;
    let digest = sha256_hex(&zst);
    let result = verify_and_unpack_theme_archive(&zst, &digest);
    assert!(matches!(result, Err(CoreError::UnsafeThemeArchive(_))));
    Ok(())
}

#[test]
fn blocks_symlink_entry_in_archive() -> Result<(), CoreError> {
    let mut tar_buf = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_buf);
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(tar::EntryType::Symlink);
        header.set_size(0);
        header.set_mode(0o777);
        header.set_cksum();
        builder
            .append_link(&mut header, "evil_link", "/etc/passwd")
            .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
        builder
            .finish()
            .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
    }

    let zst = compress_tar(tar_buf)?;
    let digest = sha256_hex(&zst);
    let result = verify_and_unpack_theme_archive(&zst, &digest);
    assert!(matches!(result, Err(CoreError::UnsafeThemeArchive(_))));
    Ok(())
}

#[test]
fn blocks_zip_bomb_exceeding_uncompressed_quota() -> Result<(), CoreError> {
    let mut tar_buf = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut tar_buf);
        let payload = vec![0u8; 64 * 1024];
        let mut header = tar::Header::new_gnu();
        header.set_size(payload.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "huge.bin", &payload[..])
            .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
        builder
            .finish()
            .map_err(|err| CoreError::EncodeFailed(err.to_string()))?;
    }

    let zst = compress_tar(tar_buf)?;
    let digest = sha256_hex(&zst);
    let result = verify_and_unpack_with_limits(&zst, &digest, 4096, 50);
    assert!(matches!(result, Err(CoreError::UnsafeThemeArchive(_))));
    Ok(())
}

#[test]
fn installs_valid_verified_theme_package_atomically() -> Result<(), CoreError> {
    let dir = tempdir().map_err(|source| CoreError::Io {
        path: std::path::PathBuf::from("tempdir"),
        source,
    })?;
    let manifest = ThemeManifest::from_json_str(VALID_MANIFEST_JSON)?;
    let bundle = build_verified_theme_bundle(&manifest, &[])?;
    let package = verify_and_unpack_theme_archive(&bundle.archive_bytes, &bundle.sha256_hex)?;
    install_verified_theme_package(dir.path(), &package)?;

    let installed_manifest = dir.path().join("evergreen").join("manifest.json");
    assert!(installed_manifest.exists());
    Ok(())
}

#[test]
fn rollback_snapshot_restores_previous_generated_state() -> Result<(), CoreError> {
    let dir = tempdir().map_err(|source| CoreError::Io {
        path: std::path::PathBuf::from("tempdir"),
        source,
    })?;
    let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
    let state_file = xdg.active_state_path();
    write_atomic(&state_file, br#"{"state_revision":10}"#)?;

    let snap = create_state_snapshot(&xdg, "2026-12-03-before-upgrade")?;
    write_atomic(&state_file, br#"{"state_revision":11}"#)?;

    restore_state_snapshot(&xdg, &snap)?;
    let restored = fs::read_to_string(&state_file).map_err(|source| CoreError::Io {
        path: state_file,
        source,
    })?;
    assert_eq!(restored, r#"{"state_revision":10}"#);
    Ok(())
}
