use std::fs;
use std::io::Cursor;
use std::os::unix::fs::symlink;

use aether_core::{
    CoreError, Ed25519SecretSeed, MAX_ARCHIVE_FILE_COUNT, MAX_ARCHIVE_UNCOMPRESSED_BYTES,
    PROG_PRISM_MAX_FILE_COUNT, PROG_PRISM_MAX_UNCOMPRESSED_BYTES, SignaturePolicy,
    ThemeBundleEntry, XdgPaths, audit_theme_directory, build_verified_theme_bundle,
    create_state_snapshot, install_verified_theme_package, parse_aether_install_uri,
    resolve_trusted_public_key, restore_state_snapshot, sha256_hex, sign_file_detached,
    theme_audit_limits, verify_and_unpack_signed_theme_archive, verify_and_unpack_theme_archive,
    verify_and_unpack_with_limits, verify_signed_registry_bytes, write_atomic,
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

#[test]
fn verifies_ed25519_signed_theme_archive_in_hex_and_base64() -> Result<(), CoreError> {
    let seed = Ed25519SecretSeed::generate_from_os_random()?;
    let pubkey = seed.public_key();
    let manifest = ThemeManifest::from_json_str(VALID_MANIFEST_JSON)?;
    let bundle = build_verified_theme_bundle(&manifest, &[])?;
    let sig = seed.sign_bytes(&bundle.archive_bytes);

    let unpacked_hex = verify_and_unpack_signed_theme_archive(
        &bundle.archive_bytes,
        &bundle.sha256_hex,
        SignaturePolicy::RequireValid {
            public_key: &pubkey,
            signature_text: &sig.to_hex(),
        },
    )?;
    assert_eq!(unpacked_hex.manifest.id.as_str(), "evergreen");

    let unpacked_b64 = verify_and_unpack_signed_theme_archive(
        &bundle.archive_bytes,
        &bundle.sha256_hex,
        SignaturePolicy::RequireValid {
            public_key: &pubkey,
            signature_text: &sig.to_base64(),
        },
    )?;
    assert_eq!(unpacked_b64.manifest.id.as_str(), "evergreen");
    Ok(())
}

#[test]
fn verifies_ed25519_signed_registry_and_rejects_one_byte_tamper() -> Result<(), CoreError> {
    let seed = Ed25519SecretSeed::generate_from_os_random()?;
    let pubkey = seed.public_key();
    let mut registry = br#"{"schema_version":2,"themes":[{"id":"evergreen"}]}"#.to_vec();
    let sig = seed.sign_bytes(&registry);

    verify_signed_registry_bytes(&registry, &sig.to_sig_file_text(), &pubkey)?;

    registry[0] ^= 0x01;
    let tampered = verify_signed_registry_bytes(&registry, &sig.to_sig_file_text(), &pubkey);
    assert!(matches!(
        tampered,
        Err(CoreError::SignatureVerificationFailed(_))
    ));
    Ok(())
}

#[test]
fn rejects_one_byte_tampered_archive_before_decompression() -> Result<(), CoreError> {
    let seed = Ed25519SecretSeed::generate_from_os_random()?;
    let pubkey = seed.public_key();
    let manifest = ThemeManifest::from_json_str(VALID_MANIFEST_JSON)?;
    let bundle = build_verified_theme_bundle(&manifest, &[])?;
    let sig = seed.sign_bytes(&bundle.archive_bytes);

    let mut tampered = bundle.archive_bytes.clone();
    let last_idx = tampered.len().saturating_sub(1);
    tampered[last_idx] ^= 0x01;
    let recomputed_sha = sha256_hex(&tampered);

    let result = verify_and_unpack_signed_theme_archive(
        &tampered,
        &recomputed_sha,
        SignaturePolicy::RequireValid {
            public_key: &pubkey,
            signature_text: &sig.to_hex(),
        },
    );
    assert!(matches!(
        result,
        Err(CoreError::SignatureVerificationFailed(_))
    ));
    Ok(())
}

#[test]
fn rejects_signature_from_untrusted_key_and_malformed_signatures() -> Result<(), CoreError> {
    let trusted_seed = Ed25519SecretSeed::generate_from_os_random()?;
    let rogue_seed = Ed25519SecretSeed::generate_from_os_random()?;
    let trusted_pub = trusted_seed.public_key();

    let manifest = ThemeManifest::from_json_str(VALID_MANIFEST_JSON)?;
    let bundle = build_verified_theme_bundle(&manifest, &[])?;
    let rogue_sig = rogue_seed.sign_bytes(&bundle.archive_bytes);

    let wrong_key = verify_and_unpack_signed_theme_archive(
        &bundle.archive_bytes,
        &bundle.sha256_hex,
        SignaturePolicy::RequireValid {
            public_key: &trusted_pub,
            signature_text: &rogue_sig.to_hex(),
        },
    );
    assert!(matches!(
        wrong_key,
        Err(CoreError::SignatureVerificationFailed(_))
    ));

    let empty_sig = verify_and_unpack_signed_theme_archive(
        &bundle.archive_bytes,
        &bundle.sha256_hex,
        SignaturePolicy::RequireValid {
            public_key: &trusted_pub,
            signature_text: "   \n",
        },
    );
    assert!(matches!(empty_sig, Err(CoreError::MissingSignature(_))));

    let truncated_sig = verify_and_unpack_signed_theme_archive(
        &bundle.archive_bytes,
        &bundle.sha256_hex,
        SignaturePolicy::RequireValid {
            public_key: &trusted_pub,
            signature_text: "deadbeef",
        },
    );
    assert!(matches!(
        truncated_sig,
        Err(CoreError::InvalidSignatureFormat(_))
    ));
    Ok(())
}

#[test]
fn fails_closed_when_no_trusted_public_key_is_configured() {
    if std::env::var(aether_core::DEV_PUBLIC_KEY_ENV).is_err() {
        let resolved = resolve_trusted_public_key(None);
        assert!(matches!(
            resolved,
            Err(CoreError::NoTrustedPublicKeyConfigured)
        ));
    }
}

#[test]
fn signs_file_detached_with_ephemeral_0600_key_and_redacted_debug() -> Result<(), CoreError> {
    let dir = tempdir().map_err(|source| CoreError::Io {
        path: std::path::PathBuf::from("tempdir"),
        source,
    })?;
    let seed = Ed25519SecretSeed::generate_from_os_random()?;
    assert!(format!("{seed:?}").contains("REDACTED"));

    let key_path = dir.path().join("ephemeral.key");
    seed.write_secret_file_0600(&key_path)?;
    let reloaded = Ed25519SecretSeed::read_from_file(&key_path)?;
    assert_eq!(seed.public_key(), reloaded.public_key());

    let registry_path = dir.path().join("registry.json");
    let sig_path = dir.path().join("registry.json.sig");
    write_atomic(&registry_path, br#"{"themes":[]}"#)?;
    sign_file_detached(&registry_path, &sig_path, &reloaded)?;

    let registry_bytes = fs::read(&registry_path).map_err(|source| CoreError::Io {
        path: registry_path,
        source,
    })?;
    let sig_text = fs::read_to_string(&sig_path).map_err(|source| CoreError::Io {
        path: sig_path,
        source,
    })?;
    verify_signed_registry_bytes(&registry_bytes, &sig_text, &reloaded.public_key())?;
    Ok(())
}

#[test]
fn audit_theme_directory_enforces_apca_symlinks_and_file_quotas() -> Result<(), CoreError> {
    let dir = tempdir().map_err(|source| CoreError::Io {
        path: std::path::PathBuf::from("tempdir"),
        source,
    })?;
    let theme_dir = dir.path().join("evergreen");
    write_atomic(
        &theme_dir.join("manifest.json"),
        VALID_MANIFEST_JSON.as_bytes(),
    )?;
    write_atomic(&theme_dir.join("wallpapers/lluvia.jpg"), b"cover")?;

    let report = audit_theme_directory(&theme_dir)?;
    assert_eq!(report.theme_id, "evergreen");
    assert!(report.passes_apca);
    assert_eq!(report.file_count, 2);

    let evil_link = theme_dir.join("evil-link");
    symlink("/etc/hosts", &evil_link).map_err(|source| CoreError::Io {
        path: evil_link.clone(),
        source,
    })?;
    let symlink_audit = audit_theme_directory(&theme_dir);
    assert!(matches!(symlink_audit, Err(CoreError::ThemeAuditFailed(_))));
    let _ = fs::remove_file(&evil_link);

    for idx in 0..55 {
        write_atomic(
            &theme_dir.join(format!("wallpapers/extra_{idx:02}.txt")),
            b"x",
        )?;
    }
    let quota_audit = audit_theme_directory(&theme_dir);
    assert!(matches!(quota_audit, Err(CoreError::ThemeAuditFailed(_))));
    Ok(())
}

#[test]
fn scopes_prog_prism_quota_exception_without_relaxing_other_themes() -> Result<(), CoreError> {
    assert_eq!(
        theme_audit_limits("prog-prism"),
        (PROG_PRISM_MAX_UNCOMPRESSED_BYTES, PROG_PRISM_MAX_FILE_COUNT)
    );
    assert_eq!(
        theme_audit_limits("evergreen"),
        (MAX_ARCHIVE_UNCOMPRESSED_BYTES, MAX_ARCHIVE_FILE_COUNT)
    );
    assert_eq!(MAX_ARCHIVE_FILE_COUNT, 50);
    assert_eq!(MAX_ARCHIVE_UNCOMPRESSED_BYTES, 50 * 1024 * 1024);

    let tmp = tempdir().map_err(|source| CoreError::Io {
        path: std::path::PathBuf::from("tempdir"),
        source,
    })?;
    let prog_dir = tmp.path().join("prog-prism");
    let prog_manifest = VALID_MANIFEST_JSON
        .replace(r#""id": "evergreen""#, r#""id": "prog-prism""#)
        .replace(r#""name": "Evergreen""#, r#""name": "Prog Prism""#);
    write_atomic(&prog_dir.join("manifest.json"), prog_manifest.as_bytes())?;
    for idx in 0..51 {
        write_atomic(
            &prog_dir.join(format!("wallpapers/wp_{idx:02}.webp")),
            b"img",
        )?;
    }

    let report = audit_theme_directory(&prog_dir)?;
    assert_eq!(report.theme_id, "prog-prism");
    assert_eq!(report.file_count, 52);

    let extra_entries: Vec<ThemeBundleEntry> = (0..50)
        .map(|idx| ThemeBundleEntry {
            relative_path: format!("wallpapers/wp_{idx:02}.webp"),
            bytes: b"img".to_vec(),
        })
        .collect();
    let prog_parsed = ThemeManifest::from_json_str(&prog_manifest)?;
    let prog_bundle = build_verified_theme_bundle(&prog_parsed, &extra_entries)?;
    let prog_unpacked =
        verify_and_unpack_theme_archive(&prog_bundle.archive_bytes, &prog_bundle.sha256_hex)?;
    assert_eq!(prog_unpacked.manifest.id.as_str(), "prog-prism");
    assert_eq!(prog_unpacked.files.len(), 51);

    let evergreen_parsed = ThemeManifest::from_json_str(VALID_MANIFEST_JSON)?;
    let evergreen_build = build_verified_theme_bundle(&evergreen_parsed, &extra_entries);
    assert!(matches!(
        evergreen_build,
        Err(CoreError::UnsafeThemeArchive(_))
    ));
    Ok(())
}
