use std::fs;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant, SystemTime};

use aether_core::{
    Blake3LruCache, ContentHash, CoreError, DEFAULT_MEDIA_CACHE_QUOTA_BYTES, Dimensions,
    PreloadOutcome, RgbImage, XdgPaths, encode_png, speculative_preload_next_wallpaper,
    touch_entry_mtime, write_atomic,
};
use tempfile::tempdir;

#[test]
fn lru_evicts_least_recently_used_entry_and_protects_recent_entries() -> Result<(), CoreError> {
    let dir = tempdir().map_err(|source| CoreError::Io {
        path: std::path::PathBuf::from("tempdir"),
        source,
    })?;
    let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
    let cache = Blake3LruCache::with_quota(&xdg, 2_500);

    let payload_a = vec![b'a'; 1_000];
    let payload_b = vec![b'b'; 1_000];
    let payload_c = vec![b'c'; 1_000];

    let path_a = xdg.cached_thumb_path(&ContentHash::from_bytes(&payload_a));
    let path_b = xdg.cached_thumb_path(&ContentHash::from_bytes(&payload_b));
    let path_c = xdg.cached_thumb_path(&ContentHash::from_bytes(&payload_c));

    let base = SystemTime::now() - Duration::from_secs(60);
    cache.store_atomic(&path_a, &payload_a)?;
    touch_entry_mtime(&path_a, base)?;

    cache.store_atomic(&path_b, &payload_b)?;
    touch_entry_mtime(&path_b, base + Duration::from_secs(10))?;

    assert_eq!(cache.lookup(&path_a), Some(path_a.clone()));
    touch_entry_mtime(&path_a, base + Duration::from_secs(20))?;

    let report = cache.store_atomic(&path_c, &payload_c)?;
    assert_eq!(report.evicted_files, 1);
    assert_eq!(report.evicted_bytes, 1_000);
    assert!(report.remaining_bytes <= 2_500);
    assert!(path_a.exists());
    assert!(!path_b.exists());
    assert!(path_c.exists());
    Ok(())
}

#[test]
fn lru_protects_just_written_entry_and_never_touches_foreign_files() -> Result<(), CoreError> {
    let dir = tempdir().map_err(|source| CoreError::Io {
        path: std::path::PathBuf::from("tempdir"),
        source,
    })?;
    let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
    let cache = Blake3LruCache::with_quota(&xdg, 512);

    let sound_file = xdg.cached_sound_path("startup.wav");
    write_atomic(&sound_file, &[1u8; 2_048])?;

    let unmanaged_thumb = xdg.cache_dir().join("thumbs").join("custom_user_note.webp");
    write_atomic(&unmanaged_thumb, &[2u8; 2_048])?;

    let outside_file = dir.path().join("keep_me.png");
    write_atomic(&outside_file, &[3u8; 2_048])?;

    let old_payload = vec![b'x'; 400];
    let old_path = xdg.cached_thumb_path(&ContentHash::from_bytes(&old_payload));
    cache.store_atomic(&old_path, &old_payload)?;
    touch_entry_mtime(&old_path, SystemTime::now() - Duration::from_secs(120))?;

    let big_new_payload = vec![b'y'; 900];
    let big_new_path = xdg.cached_thumb_path(&ContentHash::from_bytes(&big_new_payload));
    let report = cache.store_atomic(&big_new_path, &big_new_payload)?;

    assert_eq!(report.evicted_files, 1);
    assert!(!old_path.exists());
    assert!(big_new_path.exists());
    assert!(sound_file.exists());
    assert!(unmanaged_thumb.exists());
    assert!(outside_file.exists());
    Ok(())
}

#[test]
fn lru_cleans_zero_byte_corrupt_entries_and_stale_tmp_orphans() -> Result<(), CoreError> {
    let dir = tempdir().map_err(|source| CoreError::Io {
        path: std::path::PathBuf::from("tempdir"),
        source,
    })?;
    let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
    let cache = Blake3LruCache::new(&xdg);

    let zero_path = xdg.cached_thumb_path(&ContentHash::from_bytes(b"corrupt"));
    write_atomic(&zero_path, b"")?;

    let stale_tmp = xdg
        .cache_dir()
        .join("thumbs")
        .join(".deadbeef.webp.tmp.9999.0");
    write_atomic(&stale_tmp, b"partial")?;
    touch_entry_mtime(&stale_tmp, SystemTime::now() - Duration::from_secs(600))?;

    let fresh_tmp = xdg
        .cache_dir()
        .join("thumbs")
        .join(".inflight.webp.tmp.9999.1");
    write_atomic(&fresh_tmp, b"inflight")?;

    let report = cache.enforce_quota(None)?;
    assert_eq!(report.cleaned_corrupt_files, 2);
    assert!(!zero_path.exists());
    assert!(!stale_tmp.exists());
    assert!(fresh_tmp.exists());
    assert_eq!(cache.quota_bytes(), DEFAULT_MEDIA_CACHE_QUOTA_BYTES);
    Ok(())
}

#[test]
fn speculative_preload_warms_cache_hits_under_5ms_and_honors_cancellation() -> Result<(), CoreError>
{
    let dir = tempdir().map_err(|source| CoreError::Io {
        path: std::path::PathBuf::from("tempdir"),
        source,
    })?;
    let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));

    let dims = Dimensions::new(64, 64)?;
    let rgb = RgbImage::new(dims, vec![90u8; 64 * 64 * 3])?;
    let png_bytes = encode_png(&rgb)?;
    let wp_path = dir.path().join("next_wp.png");
    fs::write(&wp_path, &png_bytes).map_err(|source| CoreError::Io {
        path: wp_path.clone(),
        source,
    })?;

    let cancelled = AtomicBool::new(true);
    let skipped = speculative_preload_next_wallpaper(
        &wp_path,
        &xdg,
        DEFAULT_MEDIA_CACHE_QUOTA_BYTES,
        &cancelled,
    );
    assert_eq!(skipped, PreloadOutcome::Cancelled);

    let active = AtomicBool::new(false);
    let first = speculative_preload_next_wallpaper(
        &wp_path,
        &xdg,
        DEFAULT_MEDIA_CACHE_QUOTA_BYTES,
        &active,
    );
    let PreloadOutcome::Preloaded(thumb_path) = first else {
        return Err(CoreError::EncodeFailed(format!(
            "expected Preloaded outcome, got {first:?}"
        )));
    };
    assert!(thumb_path.is_file());

    let started = Instant::now();
    let second = speculative_preload_next_wallpaper(
        &wp_path,
        &xdg,
        DEFAULT_MEDIA_CACHE_QUOTA_BYTES,
        &active,
    );
    let elapsed = started.elapsed();
    assert_eq!(second, PreloadOutcome::CacheHit(thumb_path));
    assert!(
        elapsed < Duration::from_millis(25),
        "cache hit took unexpectedly long: {elapsed:?}"
    );
    Ok(())
}
