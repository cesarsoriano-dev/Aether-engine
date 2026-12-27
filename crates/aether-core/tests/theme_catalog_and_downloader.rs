use std::collections::BTreeSet;
use std::path::PathBuf;

use aether_core::{
    ChunkPlan, CoreError, DEFAULT_ESTIMATED_THEME_BYTES, DownloadResumeState, MIN_CHUNK_SIZE_BYTES,
    blake3_bytes_hex, blake3_file_hex, build_theme_packs, estimate_selection_disk_usage,
    format_bytes_human, load_theme_registry, meta_file_path, part_file_path, preallocate_part_file,
    resolve_pack_theme_ids, retry_backoff_ms, verify_blake3_digest, write_chunk_at,
};
use tempfile::tempdir;

fn repo_registry_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("themes")
        .join("registry.json")
}

#[test]
fn chunk_plan_enforces_quota_and_splits_boundaries() -> Result<(), CoreError> {
    let plan = ChunkPlan::build(10_000, MIN_CHUNK_SIZE_BYTES, 50 * 1024 * 1024)?;
    assert_eq!(plan.chunks.len(), 3);
    assert_eq!(plan.chunks[0].start, 0);
    assert_eq!(plan.chunks[0].end_inclusive, 4095);
    assert_eq!(plan.chunks[1].start, 4096);
    assert_eq!(plan.chunks[1].end_inclusive, 8191);
    assert_eq!(plan.chunks[2].start, 8192);
    assert_eq!(plan.chunks[2].end_inclusive, 9999);
    assert_eq!(plan.chunks[2].range_header(), "bytes=8192-9999");

    let oversized = ChunkPlan::build(51 * 1024 * 1024, MIN_CHUNK_SIZE_BYTES, 50 * 1024 * 1024);
    assert!(matches!(oversized, Err(CoreError::UnsafeThemeArchive(_))));

    assert_eq!(retry_backoff_ms(0), 150);
    assert_eq!(retry_backoff_ms(1), 300);
    assert_eq!(retry_backoff_ms(5), 3000);
    Ok(())
}

#[test]
fn resume_state_revalidates_chunk_integrity_and_detects_corruption() -> Result<(), CoreError> {
    let dir = tempdir().map_err(|source| CoreError::Io {
        path: PathBuf::from("tempdir"),
        source,
    })?;
    let dest = dir.path().join("theme.aether.tar.zst");
    let part = part_file_path(&dest);
    let meta = meta_file_path(&dest);

    let total = 9000u64;
    let plan = ChunkPlan::build(total, MIN_CHUNK_SIZE_BYTES, 1024 * 1024)?;
    preallocate_part_file(&part, total)?;

    let chunk0 = vec![0x42u8; plan.chunks[0].len() as usize];
    write_chunk_at(&part, plan.chunks[0].start, &chunk0)?;

    let mut state = DownloadResumeState::fresh("http://example.invalid/t.zst", &plan, None);
    state.record_chunk(&plan.chunks[0], &chunk0);
    state.save_atomic(&meta)?;

    let reloaded = DownloadResumeState::load_or_init(
        &meta,
        &part,
        "http://example.invalid/t.zst",
        &plan,
        None,
    )?;
    assert_eq!(reloaded.completed.len(), 1);
    assert_eq!(reloaded.pending_chunks(&plan).len(), 2);

    write_chunk_at(&part, 0, &[0xff])?;
    let after_tamper = DownloadResumeState::load_or_init(
        &meta,
        &part,
        "http://example.invalid/t.zst",
        &plan,
        None,
    )?;
    assert_eq!(after_tamper.completed.len(), 0);
    assert_eq!(after_tamper.pending_chunks(&plan).len(), 3);

    let file_b3 = blake3_file_hex(&part)?;
    let wrong = blake3_bytes_hex(b"different");
    assert!(matches!(
        verify_blake3_digest(&file_b3, &wrong),
        Err(CoreError::Blake3Mismatch { .. })
    ));
    Ok(())
}

#[test]
fn loads_50_theme_registry_packs_and_computes_live_disk_estimate() -> Result<(), CoreError> {
    let registry = load_theme_registry(&repo_registry_path())?;
    assert!(registry.themes.len() >= 50);
    let unique_ids: BTreeSet<&str> = registry.themes.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(unique_ids.len(), registry.themes.len());

    let packs = build_theme_packs(&registry);
    assert_eq!(packs.len(), 6);

    let essentials = resolve_pack_theme_ids(&registry, "essentials")?;
    assert_eq!(essentials.len(), 5);

    let pixel_art = resolve_pack_theme_ids(&registry, "pixel-art")?;
    assert_eq!(pixel_art.len(), 6);

    let installed = BTreeSet::from(["evergreen".to_owned(), "glacial".to_owned()]);
    let estimate = estimate_selection_disk_usage(&registry, &essentials, &installed);
    assert_eq!(estimate.selected_count, 5);
    assert_eq!(estimate.already_installed_count, 2);
    assert_eq!(estimate.pending_install_count, 3);
    assert_eq!(estimate.download_bytes, 3 * DEFAULT_ESTIMATED_THEME_BYTES);
    assert_eq!(
        estimate.installed_saved_bytes,
        2 * DEFAULT_ESTIMATED_THEME_BYTES
    );
    assert_eq!(format_bytes_human(1536), "1.5 KiB");
    assert_eq!(format_bytes_human(2 * 1024 * 1024), "2.0 MiB");
    Ok(())
}
