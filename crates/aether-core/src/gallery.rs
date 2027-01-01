use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};

use aether_protocol::{
    PaletteHarmony, SafeRelativePath, ThemeId, ThemeManifest, ThemeSummary, WallpaperKind,
    WallpaperVariant,
};

use crate::color::{OklchColor, RgbColor, derive_palette_with_overrides};
use crate::error::CoreError;
use crate::media::{
    ContentHash, THUMBNAIL_MAX_SIDE, encode_thumbnail_webp, resize_rgb_simd, select_decoder,
};
use crate::media_cache::Blake3LruCache;
use crate::storage::{XdgPaths, write_atomic};

const SUPPORTED_WALLPAPER_EXTENSIONS: &[&str] =
    &["jpg", "jpeg", "png", "webp", "gif", "webm", "mp4"];
const WALLPAPER_SUBDIRS: &[&str] = &["wallpapers", "animated"];
const SERIAL_DEVICE_PREFIXES: &[&str] = &["ttyACM", "ttyUSB"];
const DEFAULT_THUMB_BACKDROP: RgbColor = RgbColor::new(18, 22, 20);

pub fn discover_installed_themes(
    themes_root: &Path,
    xdg: &XdgPaths,
) -> Result<Vec<ThemeSummary>, CoreError> {
    if !themes_root.exists() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(themes_root).map_err(|source| CoreError::Io {
        path: themes_root.to_path_buf(),
        source,
    })?;

    let mut themes = Vec::new();
    let mut seen_ids = std::collections::BTreeSet::new();
    for item in entries {
        let entry = item.map_err(|source| CoreError::Io {
            path: themes_root.to_path_buf(),
            source,
        })?;
        if entry.file_name() == "generated" {
            continue;
        }
        if let Some(summary) = inspect_theme_directory(&entry, xdg)
            && seen_ids.insert(summary.id.as_str().to_owned())
        {
            themes.push(summary);
        }
    }

    let generated_root = themes_root.join("generated");
    if generated_root.is_dir()
        && let Ok(gen_entries) = fs::read_dir(&generated_root)
    {
        for entry in gen_entries.flatten() {
            if let Some(summary) = inspect_theme_directory(&entry, xdg)
                && seen_ids.insert(summary.id.as_str().to_owned())
            {
                themes.push(summary);
            }
        }
    }

    themes.sort_by(|left, right| left.id.as_str().cmp(right.id.as_str()));
    Ok(themes)
}

pub fn discover_theme_wallpapers(
    themes_root: &Path,
    theme_id: &ThemeId,
    xdg: &XdgPaths,
) -> Result<Vec<WallpaperVariant>, CoreError> {
    let theme_dir = themes_root.join(theme_id.as_str());
    let mut variants = Vec::new();

    for subdir in WALLPAPER_SUBDIRS {
        let dir_path = theme_dir.join(subdir);
        if !dir_path.exists() {
            continue;
        }

        let entries = fs::read_dir(&dir_path).map_err(|source| CoreError::Io {
            path: dir_path.clone(),
            source,
        })?;

        for item in entries {
            let entry = item.map_err(|source| CoreError::Io {
                path: dir_path.clone(),
                source,
            })?;
            if let Some(variant) = inspect_wallpaper_entry(&entry, subdir, xdg)? {
                variants.push(variant);
            }
        }
    }

    variants.sort_by(|left, right| {
        let left_rank = usize::from(!left.path.as_str().starts_with("wallpapers/"));
        let right_rank = usize::from(!right.path.as_str().starts_with("wallpapers/"));
        (left_rank, left.path.as_str()).cmp(&(right_rank, right.path.as_str()))
    });
    Ok(variants)
}

pub fn precompute_missing_thumbnails(
    themes_root: &Path,
    theme_id: &ThemeId,
    xdg: &XdgPaths,
) -> Result<usize, CoreError> {
    let theme_dir = themes_root.join(theme_id.as_str());
    let mut generated = 0usize;

    for subdir in WALLPAPER_SUBDIRS {
        let dir_path = theme_dir.join(subdir);
        if !dir_path.exists() {
            continue;
        }

        let entries = fs::read_dir(&dir_path).map_err(|source| CoreError::Io {
            path: dir_path.clone(),
            source,
        })?;

        for item in entries {
            let entry = item.map_err(|source| CoreError::Io {
                path: dir_path.clone(),
                source,
            })?;
            if precompute_single_thumbnail(&entry, xdg) {
                generated += 1;
            }
        }
    }

    if generated > 0 {
        let _ = Blake3LruCache::new(xdg).enforce_quota(None);
    }

    Ok(generated)
}

pub fn precompute_missing_default_theme_thumbnails(
    themes_root: &Path,
    xdg: &XdgPaths,
) -> Result<usize, CoreError> {
    if !themes_root.exists() {
        return Ok(0);
    }

    let entries = fs::read_dir(themes_root).map_err(|source| CoreError::Io {
        path: themes_root.to_path_buf(),
        source,
    })?;

    let mut generated = 0usize;
    for item in entries {
        let entry = item.map_err(|source| CoreError::Io {
            path: themes_root.to_path_buf(),
            source,
        })?;
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() || file_type.is_symlink() {
            continue;
        }
        let theme_dir = entry.path();
        let Ok(manifest_raw) = fs::read_to_string(theme_dir.join("manifest.json")) else {
            continue;
        };
        let Ok(manifest) = ThemeManifest::from_json_str(&manifest_raw) else {
            continue;
        };
        let default_wp_path = theme_dir.join(manifest.default_wallpaper.as_str());
        if precompute_thumbnail_for_file(&default_wp_path, xdg) {
            generated += 1;
        }
    }

    if generated > 0 {
        let _ = Blake3LruCache::new(xdg).enforce_quota(None);
    }

    Ok(generated)
}

#[must_use]
pub fn select_next_wallpaper_variant<'a>(
    variants: &'a [WallpaperVariant],
    current: Option<&SafeRelativePath>,
) -> Option<&'a WallpaperVariant> {
    if variants.is_empty() {
        return None;
    }

    let Some(active_path) = current else {
        return variants.first();
    };

    let next_index = variants
        .iter()
        .position(|variant| variant.path == *active_path)
        .map_or(0, |index| (index + 1) % variants.len());
    variants.get(next_index)
}

#[must_use]
pub fn classify_wallpaper_extension(path: &str) -> WallpaperKind {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".webm") || lower.ends_with(".mp4") {
        WallpaperKind::Video
    } else if lower.ends_with(".webp") {
        WallpaperKind::AnimatedWebp
    } else if lower.ends_with(".gif") {
        WallpaperKind::AnimatedGif
    } else {
        WallpaperKind::Static
    }
}

#[must_use]
pub fn classify_wallpaper_file(path: &Path) -> WallpaperKind {
    let ext_guess = classify_wallpaper_extension(path.to_str().unwrap_or_default());
    let Ok(mut file) = fs::File::open(path) else {
        return ext_guess;
    };
    let mut header = [0u8; 64];
    let Ok(read_len) = file.read(&mut header) else {
        return ext_guess;
    };
    let slice = &header[..read_len];
    if slice.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) || (slice.len() >= 8 && &slice[4..8] == b"ftyp")
    {
        return WallpaperKind::Video;
    }
    if slice.len() >= 12 && &slice[0..4] == b"RIFF" && &slice[8..12] == b"WEBP" {
        let has_anim = slice.windows(4).any(|chunk| chunk == b"ANIM");
        return if has_anim {
            WallpaperKind::AnimatedWebp
        } else {
            WallpaperKind::Static
        };
    }
    if slice.starts_with(b"GIF87a") || slice.starts_with(b"GIF89a") {
        return WallpaperKind::AnimatedGif;
    }
    ext_guess
}

#[must_use]
pub fn detect_serial_ports_in(dev_dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dev_dir) else {
        return Vec::new();
    };

    let mut ports = Vec::new();
    for entry in entries.flatten() {
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let is_serial = SERIAL_DEVICE_PREFIXES
            .iter()
            .any(|prefix| name.starts_with(prefix));
        if is_serial {
            ports.push(format!("/dev/{name}"));
        }
    }

    ports.sort();
    ports
}

fn inspect_theme_directory(entry: &fs::DirEntry, xdg: &XdgPaths) -> Option<ThemeSummary> {
    let file_type = entry.file_type().ok()?;
    if !file_type.is_dir() || file_type.is_symlink() {
        return None;
    }

    let theme_dir = entry.path();
    let manifest_raw = fs::read_to_string(theme_dir.join("manifest.json")).ok()?;
    let manifest = ThemeManifest::from_json_str(&manifest_raw).ok()?;
    let default_wp_path = theme_dir.join(manifest.default_wallpaper.as_str());
    let default_wallpaper_thumb = resolve_cached_thumb_path(&default_wp_path, xdg);
    let harmony = manifest
        .palette_overrides
        .as_ref()
        .map_or(PaletteHarmony::Analogous, |ov| ov.harmony);
    let derived = derive_palette_with_overrides(
        OklchColor::new(0.58, 0.13, 150.0),
        manifest.mode,
        manifest.palette_overrides.as_ref(),
    )
    .ok();

    let rendering_style = manifest.effective_rendering_style();

    Some(ThemeSummary {
        id: manifest.id,
        name: manifest.name,
        author: manifest.author,
        mode: manifest.mode,
        rendering_style,
        default_wallpaper_thumb,
        primary_color: derived.as_ref().map(|p| p.material.primary.clone()),
        secondary_color: derived.as_ref().map(|p| p.material.secondary.clone()),
        tertiary_color: derived.as_ref().map(|p| p.material.tertiary.clone()),
        harmony,
    })
}

fn precompute_single_thumbnail(entry: &fs::DirEntry, xdg: &XdgPaths) -> bool {
    let Ok(file_type) = entry.file_type() else {
        return false;
    };
    if !file_type.is_file() || file_type.is_symlink() {
        return false;
    }

    let Some(file_name) = entry.file_name().to_str().map(str::to_owned) else {
        return false;
    };
    if file_name.starts_with('.') || !has_supported_wallpaper_ext(&file_name) {
        return false;
    }

    precompute_thumbnail_for_file(&entry.path(), xdg)
}

fn precompute_thumbnail_for_file(path: &Path, xdg: &XdgPaths) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    if !meta.file_type().is_file() || meta.file_type().is_symlink() {
        return false;
    }
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    if file_name.starts_with('.') || !has_supported_wallpaper_ext(file_name) {
        return false;
    }

    let Ok(hash) = ContentHash::from_file(path) else {
        return false;
    };
    let thumb_path = xdg.cached_thumb_path(&hash);
    if fs::symlink_metadata(&thumb_path).is_ok_and(|m| m.file_type().is_file() && m.len() > 0) {
        return false;
    }

    let Some(webp_bytes) = render_wallpaper_thumbnail_webp(path) else {
        return false;
    };
    write_atomic(&thumb_path, &webp_bytes).is_ok()
}

pub(crate) fn render_wallpaper_thumbnail_webp(path: &Path) -> Option<Vec<u8>> {
    let source_image_bytes = if classify_wallpaper_file(path) == WallpaperKind::Video {
        extract_video_first_frame_png(path)?
    } else {
        fs::read(path).ok()?
    };

    let decoder = select_decoder(&source_image_bytes).ok()?;
    let decoded = decoder
        .decode_rgb(&source_image_bytes, DEFAULT_THUMB_BACKDROP)
        .ok()?;
    let target_dims = decoded.dimensions().fit_within(THUMBNAIL_MAX_SIDE).ok()?;
    let resized = resize_rgb_simd(&decoded, target_dims).ok()?;
    encode_thumbnail_webp(&resized).ok()
}

fn extract_video_first_frame_png(video_path: &Path) -> Option<Vec<u8>> {
    let output = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-i",
            video_path.to_str()?,
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "-",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() || output.stdout.is_empty() {
        return None;
    }
    Some(output.stdout)
}

fn inspect_wallpaper_entry(
    entry: &fs::DirEntry,
    subdir: &str,
    xdg: &XdgPaths,
) -> Result<Option<WallpaperVariant>, CoreError> {
    let path = entry.path();
    let file_type = entry.file_type().map_err(|source| CoreError::Io {
        path: path.clone(),
        source,
    })?;
    if !file_type.is_file() || file_type.is_symlink() {
        return Ok(None);
    }

    let Some(file_name) = entry.file_name().to_str().map(str::to_owned) else {
        return Ok(None);
    };
    if file_name.starts_with('.') || !has_supported_wallpaper_ext(&file_name) {
        return Ok(None);
    }

    let rel_str = format!("{subdir}/{file_name}");
    let safe_path = SafeRelativePath::new(rel_str)?;
    let kind = classify_wallpaper_file(&path);
    let thumbnail_path = resolve_cached_thumb_path(&path, xdg);
    let resolved_path = Some(
        fs::canonicalize(&path)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned(),
    );

    Ok(Some(WallpaperVariant {
        path: safe_path,
        kind,
        thumbnail_path,
        resolved_path,
    }))
}

fn has_supported_wallpaper_ext(file_name: &str) -> bool {
    let Some((_, ext)) = file_name.rsplit_once('.') else {
        return false;
    };
    let lower_ext = ext.to_ascii_lowercase();
    SUPPORTED_WALLPAPER_EXTENSIONS.contains(&lower_ext.as_str())
}

fn resolve_cached_thumb_path(wallpaper_file: &Path, xdg: &XdgPaths) -> Option<String> {
    let hash = ContentHash::from_file(wallpaper_file).ok()?;
    let thumb = xdg.cached_thumb_path(&hash);
    let meta = fs::symlink_metadata(&thumb).ok()?;
    if meta.file_type().is_file() && !meta.file_type().is_symlink() && meta.len() > 0 {
        return Some(thumb.display().to_string());
    }
    None
}
