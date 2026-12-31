use std::collections::BTreeSet;
use std::fs;
use std::io::Cursor as IoCursor;
use std::os::unix::fs as unix_fs;
use std::path::{Path, PathBuf};
use std::process::{Command as StdCommand, Stdio};
use std::sync::Arc;
use std::time::Duration;

use aether_compositor::CompositorBackend;
use aether_core::{
    BootCompositorKind, BootCursorAction, BootDisplayBackend, BootEnvAssignment,
    BootHydrationInput, BootHydrationPlan, plan_boot_hydration, write_atomic,
};
use aether_protocol::{CursorSize, CursorThemeName, CursorThemeSource, ThemeId};
use tokio::process::Command;
use tracing::{debug, info};

const BOOT_HYDRATION_RETRY_DELAYS_MS: [u64; 3] = [200, 500, 800];
const CURSOR_CMD_TIMEOUT: Duration = Duration::from_secs(2);

const PREFERRED_FALLBACK_CURSORS: &[&str] = &[
    "Bibata-Modern-Ice",
    "Bibata-Modern-Classic",
    "breeze_cursors",
    "capitaine-cursors",
    "Adwaita",
];

const XCURSOR_IMAGE_TYPE: u32 = 0xfffd_0002;
const XCURSOR_IMAGE_VERSION: u32 = 1;
const XCURSOR_RENDER_SIZES: &[u32] = &[24, 32, 48];

const XCURSOR_ALIASES: &[(&str, &[&str])] = &[
    (
        "left_ptr",
        &["default", "arrow", "top_left_arrow", "left-arrow"],
    ),
    ("hand2", &["pointer", "hand1", "pointing_hand", "link"]),
    ("xterm", &["text", "ibeam"]),
    (
        "fleur",
        &["move", "all-scroll", "grab", "grabbing", "size_all"],
    ),
    ("watch", &["wait", "progress", "left_ptr_watch"]),
    (
        "not-allowed",
        &["no-drop", "forbidden", "crossed_circle", "circle"],
    ),
    ("question_arrow", &["help", "whats_this"]),
    ("crosshair", &["cross", "tcross"]),
    (
        "sb_h_double_arrow",
        &["ew-resize", "col-resize", "size_hor", "h_double_arrow"],
    ),
    (
        "sb_v_double_arrow",
        &["ns-resize", "row-resize", "size_ver", "v_double_arrow"],
    ),
    (
        "bd_double_arrow",
        &[
            "nwse-resize",
            "size_fdiag",
            "top_left_corner",
            "bottom_right_corner",
        ],
    ),
    (
        "fd_double_arrow",
        &[
            "nesw-resize",
            "size_bdiag",
            "top_right_corner",
            "bottom_left_corner",
        ],
    ),
];

struct XCursorFrame {
    nominal_size: u32,
    width: u32,
    height: u32,
    xhot: u32,
    yhot: u32,
    rgba: Vec<u8>,
}

#[must_use]
pub fn discover_installed_cursor_themes() -> Vec<String> {
    let mut dirs = Vec::new();
    if let Ok(home) = std::env::var("HOME")
        && !home.is_empty()
    {
        dirs.push(PathBuf::from(&home).join(".local/share/icons"));
        dirs.push(PathBuf::from(home).join(".icons"));
    }
    dirs.push(PathBuf::from("/usr/share/icons"));

    discover_cursor_themes_in_roots(&dirs)
}

#[must_use]
pub fn discover_cursor_themes_in_roots(roots: &[PathBuf]) -> Vec<String> {
    let mut found = BTreeSet::new();
    for root in roots {
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let has_cursors = path.join("hyprcursors").is_dir() || path.join("cursors").is_dir();
            if !has_cursors {
                continue;
            }
            if let Some(name) = entry.file_name().to_str()
                && CursorThemeName::new(name).is_ok()
                && name != "default"
            {
                found.insert(name.to_owned());
            }
        }
    }
    found.into_iter().collect()
}

#[must_use]
pub fn resolve_effective_cursor_theme(
    source: &CursorThemeSource,
    theme_default: Option<&CursorThemeName>,
    bundled_theme_cursor: Option<&str>,
    installed: &[String],
) -> String {
    match source {
        CursorThemeSource::CustomTheme { name } => name.as_str().to_owned(),
        CursorThemeSource::ThemeDefault => {
            if let Some(bundled) = bundled_theme_cursor {
                return bundled.to_owned();
            }
            if let Some(manifest_cursor) = theme_default {
                return manifest_cursor.as_str().to_owned();
            }
            for candidate in PREFERRED_FALLBACK_CURSORS {
                if installed.iter().any(|item| item == candidate) {
                    return (*candidate).to_owned();
                }
            }
            installed
                .first()
                .cloned()
                .unwrap_or_else(|| "default".to_owned())
        }
    }
}

#[must_use]
pub fn parse_manifest_cursor_name(manifest_path: &Path) -> Option<String> {
    let raw = fs::read_to_string(manifest_path).ok()?;
    let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    for line in trimmed.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("name") {
            let candidate = value.trim();
            if CursorThemeName::new(candidate).is_ok() {
                return Some(candidate.to_owned());
            }
        }
    }
    None
}

#[must_use]
pub fn install_theme_cursor_into(
    theme_root: Option<&Path>,
    theme_id: &ThemeId,
    accent_hex: &str,
    icons_root: &Path,
) -> Option<String> {
    let cursor_dir = theme_root?.join("cursor");
    if !cursor_dir.is_dir() {
        return None;
    }

    fs::create_dir_all(icons_root).ok()?;

    let has_native_bundle = cursor_dir.join("manifest.hl").is_file()
        || cursor_dir.join("hyprcursors").is_dir()
        || cursor_dir.join("cursors").is_dir();

    if has_native_bundle {
        let installed_name = parse_manifest_cursor_name(&cursor_dir.join("manifest.hl"))
            .unwrap_or_else(|| theme_id.as_str().to_owned());
        let dest_root = icons_root.join(&installed_name);
        let installed = install_native_bundle(&cursor_dir, &dest_root, &installed_name);
        if installed.is_some() {
            let canonical_src =
                fs::canonicalize(&cursor_dir).unwrap_or_else(|_| cursor_dir.clone());
            let _ = ensure_cursor_alias(
                &dest_root,
                &canonical_src,
                theme_id,
                &installed_name,
                icons_root,
            );
        }
        return installed;
    }

    install_tinted_svg_cursors(&cursor_dir, theme_id, accent_hex, icons_root)
}

fn ensure_cursor_alias(
    dest_root: &Path,
    canonical_src: &Path,
    theme_id: &ThemeId,
    installed_name: &str,
    icons_root: &Path,
) -> bool {
    let alias_name = format!("aether-{}", theme_id.as_str());
    if installed_name == alias_name {
        return false;
    }
    let alias_path = icons_root.join(&alias_name);
    let target = if dest_root.is_dir() {
        dest_root
    } else {
        canonical_src
    };

    if let Ok(meta) = alias_path.symlink_metadata() {
        if !meta.file_type().is_symlink() {
            return false;
        }
        if fs::read_link(&alias_path).ok().as_deref() == Some(target) && alias_path.is_dir() {
            return false;
        }
    }

    replace_symlink(target, &alias_path).is_some()
}

pub fn sync_theme_cursor_aliases_into(themes_root: &Path, icons_root: &Path) -> usize {
    if !themes_root.is_dir() || fs::create_dir_all(icons_root).is_err() {
        return 0;
    }
    let Ok(entries) = fs::read_dir(themes_root) else {
        return 0;
    };

    let mut synced = 0usize;
    for entry in entries.flatten() {
        let theme_dir = entry.path();
        if !theme_dir.is_dir() {
            continue;
        }
        let Some(dir_name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        let Ok(theme_id) = ThemeId::new(&dir_name) else {
            continue;
        };
        let cursor_dir = theme_dir.join("cursor");
        let has_native_bundle = cursor_dir.join("manifest.hl").is_file()
            || cursor_dir.join("hyprcursors").is_dir()
            || cursor_dir.join("cursors").is_dir();
        if !has_native_bundle {
            continue;
        }

        let canonical_src = fs::canonicalize(&cursor_dir).unwrap_or_else(|_| cursor_dir.clone());
        let installed_name = parse_manifest_cursor_name(&cursor_dir.join("manifest.hl"))
            .unwrap_or_else(|| theme_id.as_str().to_owned());
        let dest_root = icons_root.join(&installed_name);

        if dest_root.symlink_metadata().is_err() {
            let _ = replace_symlink(&canonical_src, &dest_root);
        }
        if ensure_cursor_alias(
            &dest_root,
            &canonical_src,
            &theme_id,
            &installed_name,
            icons_root,
        ) {
            synced += 1;
        }
    }
    synced
}

pub fn sync_theme_cursor_aliases(themes_root: &Path) -> usize {
    let Ok(home) = std::env::var("HOME") else {
        return 0;
    };
    let icons_root = PathBuf::from(home).join(".local/share/icons");
    sync_theme_cursor_aliases_into(themes_root, &icons_root)
}

fn install_native_bundle(
    cursor_dir: &Path,
    dest_root: &Path,
    installed_name: &str,
) -> Option<String> {
    let canonical_src = fs::canonicalize(cursor_dir).unwrap_or_else(|_| cursor_dir.to_path_buf());
    if dest_root.is_symlink() {
        let _ = fs::remove_file(dest_root);
    }
    fs::create_dir_all(dest_root).ok()?;

    let manifest_src = canonical_src.join("manifest.hl");
    if manifest_src.is_file() {
        replace_symlink(&manifest_src, &dest_root.join("manifest.hl"))?;
    }

    let hypr_src = canonical_src.join("hyprcursors");
    if hypr_src.is_dir() {
        replace_symlink(&hypr_src, &dest_root.join("hyprcursors"))?;
    }

    let xcur_src = canonical_src.join("cursors");
    if xcur_src.is_dir() {
        replace_symlink(&xcur_src, &dest_root.join("cursors"))?;
        let index_src = canonical_src.join("index.theme");
        if index_src.is_file() {
            let _ = replace_symlink(&index_src, &dest_root.join("index.theme"));
        } else {
            write_xcursor_index_theme(dest_root, installed_name);
        }
    } else if hypr_src.is_dir() && !dest_root.join("cursors/left_ptr").is_file() {
        generate_xcursor_fallback_into(&canonical_src, dest_root, installed_name);
    }

    Some(installed_name.to_owned())
}

fn install_tinted_svg_cursors(
    cursor_dir: &Path,
    theme_id: &ThemeId,
    accent_hex: &str,
    icons_root: &Path,
) -> Option<String> {
    let entries = fs::read_dir(cursor_dir).ok()?;
    let mut svg_files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
        {
            svg_files.push(path);
        }
    }
    if svg_files.is_empty() {
        return None;
    }

    let installed_name = theme_id.as_str().to_owned();
    let dest_root = icons_root.join(&installed_name);
    if dest_root.is_symlink() {
        let _ = fs::remove_file(&dest_root);
    }
    let dest_svgs = dest_root.join("hyprcursors");
    fs::create_dir_all(&dest_svgs).ok()?;

    let manifest = format!(
        "name = {installed_name}\ndescription = Aether Engine tinted cursor for {}\nversion = 1.0\ncursors_directory = hyprcursors\n",
        theme_id.as_str()
    );
    let _ = fs::write(dest_root.join("manifest.hl"), manifest);

    for svg_path in svg_files {
        let Ok(raw) = fs::read_to_string(&svg_path) else {
            continue;
        };
        let tinted = raw
            .replace("{{PRIMARY}}", accent_hex)
            .replace("#PRIMARY", accent_hex);
        if let Some(file_name) = svg_path.file_name() {
            let _ = fs::write(dest_svgs.join(file_name), tinted);
        }
    }

    Some(installed_name)
}

fn replace_symlink(target: &Path, link_path: &Path) -> Option<()> {
    if let Ok(meta) = link_path.symlink_metadata() {
        if meta.file_type().is_symlink() || meta.is_file() {
            let _ = fs::remove_file(link_path);
        } else if meta.is_dir() {
            let _ = fs::remove_dir_all(link_path);
        }
    }
    unix_fs::symlink(target, link_path).ok()
}

fn write_xcursor_index_theme(dest_root: &Path, theme_name: &str) {
    let content = format!(
        "[Icon Theme]\nName={theme_name}\nComment=Aether Engine Hyprcursor + XCursor Theme\n"
    );
    let _ = fs::write(dest_root.join("index.theme"), content);
}

fn generate_xcursor_fallback_into(src_cursor_dir: &Path, dest_root: &Path, theme_name: &str) {
    let hypr_src = src_cursor_dir.join("hyprcursors");
    let Ok(entries) = fs::read_dir(&hypr_src) else {
        return;
    };
    let tmp_root =
        std::env::temp_dir().join(format!("aether-xcur-{theme_name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp_root);
    let cursors_out = dest_root.join("cursors");
    if fs::create_dir_all(&tmp_root).is_err() || fs::create_dir_all(&cursors_out).is_err() {
        return;
    }

    let mut generated = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        let is_hlc = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("hlc"));
        if !is_hlc {
            continue;
        }
        let Some(shape_name) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let shape_tmp = tmp_root.join(shape_name);
        if extract_hlc_zip(&path, &shape_tmp)
            && render_single_xcursor_shape(&shape_tmp, &cursors_out.join(shape_name))
        {
            generated += 1;
        }
    }

    if generated > 0 {
        create_xcursor_alias_symlinks(&cursors_out);
        write_xcursor_index_theme(dest_root, theme_name);
    }

    let _ = fs::remove_dir_all(&tmp_root);
}

fn extract_hlc_zip(hlc_path: &Path, out_dir: &Path) -> bool {
    if fs::create_dir_all(out_dir).is_err() {
        return false;
    }
    let unzip_ok = StdCommand::new("unzip")
        .args(["-oq"])
        .arg(hlc_path)
        .args(["-d"])
        .arg(out_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if unzip_ok {
        return true;
    }
    StdCommand::new("bsdtar")
        .args(["-xf"])
        .arg(hlc_path)
        .args(["-C"])
        .arg(out_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn render_single_xcursor_shape(shape_dir: &Path, out_file: &Path) -> bool {
    let Ok(entries) = fs::read_dir(shape_dir) else {
        return false;
    };
    let svg_path = entries.flatten().map(|e| e.path()).find(|p| {
        p.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
    });
    let Some(svg_path) = svg_path else {
        return false;
    };

    let (hx, hy) = parse_meta_hotspots(&shape_dir.join("meta.hl"));
    let mut frames = Vec::with_capacity(XCURSOR_RENDER_SIZES.len());
    for &size in XCURSOR_RENDER_SIZES {
        let Some((width, height, rgba)) = render_svg_to_rgba(&svg_path, size) else {
            return false;
        };
        let xhot = compute_hotspot(hx, width);
        let yhot = compute_hotspot(hy, height);
        frames.push(XCursorFrame {
            nominal_size: size,
            width,
            height,
            xhot,
            yhot,
            rgba,
        });
    }

    let encoded = encode_xcursor_binary(&frames);
    fs::write(out_file, encoded).is_ok()
}

fn parse_meta_hotspots(meta_path: &Path) -> (f64, f64) {
    let Ok(raw) = fs::read_to_string(meta_path) else {
        return (0.0, 0.0);
    };
    let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
    let mut hx = 0.0;
    let mut hy = 0.0;
    for line in trimmed.lines() {
        let Some((key, val)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "hotspot_x" => {
                if let Ok(parsed) = val.trim().parse::<f64>() {
                    hx = parsed;
                }
            }
            "hotspot_y" => {
                if let Ok(parsed) = val.trim().parse::<f64>() {
                    hy = parsed;
                }
            }
            _ => {}
        }
    }
    (hx, hy)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn compute_hotspot(raw: f64, dim: u32) -> u32 {
    if dim == 0 {
        return 0;
    }
    let px = if raw <= 1.0 {
        (raw * f64::from(dim)).round()
    } else {
        raw.round()
    };
    let clamped = px.clamp(0.0, f64::from(dim.saturating_sub(1)));
    clamped as u32
}

fn render_svg_to_rgba(svg_path: &Path, size: u32) -> Option<(u32, u32, Vec<u8>)> {
    let size_arg = size.to_string();
    let output = StdCommand::new("rsvg-convert")
        .args(["-w", &size_arg, "-h", &size_arg])
        .arg(svg_path)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() || output.stdout.is_empty() {
        return None;
    }
    decode_png_rgba(&output.stdout)
}

fn decode_png_rgba(png_bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(IoCursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let slice = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => slice.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in slice.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for chunk in slice.chunks_exact(2) {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in slice {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::Indexed => return None,
    };
    Some((info.width, info.height, rgba))
}

fn encode_xcursor_binary(frames: &[XCursorFrame]) -> Vec<u8> {
    let ntoc = u32::try_from(frames.len()).unwrap_or(0);
    let header_size = 16u32;
    let mut offset = header_size.saturating_add(ntoc.saturating_mul(12));
    let mut toc = Vec::with_capacity((ntoc as usize) * 12);
    let mut chunks = Vec::new();

    for frame in frames {
        toc.extend_from_slice(&XCURSOR_IMAGE_TYPE.to_le_bytes());
        toc.extend_from_slice(&frame.nominal_size.to_le_bytes());
        toc.extend_from_slice(&offset.to_le_bytes());

        let chunk_start = chunks.len();
        for val in [
            36u32,
            XCURSOR_IMAGE_TYPE,
            frame.nominal_size,
            XCURSOR_IMAGE_VERSION,
            frame.width,
            frame.height,
            frame.xhot,
            frame.yhot,
            50u32,
        ] {
            chunks.extend_from_slice(&val.to_le_bytes());
        }
        for px in frame.rgba.chunks_exact(4) {
            let a = u16::from(px[3]);
            let r = u8::try_from((u16::from(px[0]) * a) / 255).unwrap_or(0);
            let g = u8::try_from((u16::from(px[1]) * a) / 255).unwrap_or(0);
            let b = u8::try_from((u16::from(px[2]) * a) / 255).unwrap_or(0);
            chunks.extend_from_slice(&[b, g, r, px[3]]);
        }
        let chunk_len = u32::try_from(chunks.len().saturating_sub(chunk_start)).unwrap_or(0);
        offset = offset.saturating_add(chunk_len);
    }

    let mut out = Vec::with_capacity(16 + toc.len() + chunks.len());
    out.extend_from_slice(b"Xcur");
    out.extend_from_slice(&header_size.to_le_bytes());
    out.extend_from_slice(&0x0001_0000u32.to_le_bytes());
    out.extend_from_slice(&ntoc.to_le_bytes());
    out.extend_from_slice(&toc);
    out.extend_from_slice(&chunks);
    out
}

fn create_xcursor_alias_symlinks(cursors_dir: &Path) {
    for &(target, aliases) in XCURSOR_ALIASES {
        if !cursors_dir.join(target).is_file() {
            continue;
        }
        for &alias in aliases {
            let link_path = cursors_dir.join(alias);
            if link_path.symlink_metadata().is_ok_and(|m| m.is_file()) {
                continue;
            }
            let _ = replace_symlink(Path::new(target), &link_path);
        }
    }
}

#[must_use]
pub fn sync_theme_bundled_cursor(
    theme_root: Option<&Path>,
    theme_id: &ThemeId,
    accent_hex: &str,
) -> Option<String> {
    let home = std::env::var("HOME").ok()?;
    let icons_root = PathBuf::from(home).join(".local/share/icons");
    install_theme_cursor_into(theme_root, theme_id, accent_hex, &icons_root)
}

pub async fn apply_cursor_live(
    theme_name: &str,
    size: CursorSize,
    compositor: Option<&Arc<dyn CompositorBackend>>,
) {
    let size_str = size.value().to_string();
    let cursor_size = u16::try_from(size.value().min(64)).unwrap_or(24);
    if crate::display_backend::detect_display_backend_from_env()
        == Some(crate::display_backend::DisplayBackendKind::X11)
    {
        let backend = crate::display_backend::build_display_backend(
            crate::display_backend::DisplayBackendKind::X11,
        );
        let spec = crate::display_backend::CursorPointerSpec {
            theme: theme_name.to_owned(),
            size: cursor_size,
        };
        match backend.plan_cursor_apply(&spec) {
            Ok(plan) => {
                if let Err(err) = crate::display_backend::execute_command_plan(
                    &plan,
                    crate::display_backend::DISPLAY_COMMAND_TIMEOUT,
                )
                .await
                {
                    debug!(error = %err, "xsetroot cursor apply skipped");
                }
            }
            Err(err) => debug!(error = %err, "invalid X11 cursor specification"),
        }
        return;
    }

    let hypr_status = Command::new("hyprctl")
        .args(["setcursor", theme_name, &size_str])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;

    match hypr_status {
        Ok(status) if status.success() => {
            info!(
                cursor_theme = theme_name,
                cursor_size = size.value(),
                "applied live hyprcursor via hyprctl setcursor"
            );
        }
        Ok(status) => debug!(
            cursor_theme = theme_name,
            code = ?status.code(),
            "hyprctl setcursor returned non-zero status"
        ),
        Err(err) => debug!(error = %err, "hyprctl unavailable; skipped live hyprcursor"),
    }

    let _ = Command::new("gsettings")
        .args([
            "set",
            "org.gnome.desktop.interface",
            "cursor-theme",
            theme_name,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;

    let _ = Command::new("gsettings")
        .args([
            "set",
            "org.gnome.desktop.interface",
            "cursor-size",
            &size_str,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .await;

    let cursor_size = u16::try_from(size.value().min(64)).unwrap_or(24);
    if let Some(backend) = compositor
        && let Err(err) = backend.set_xcursor_theme(theme_name, cursor_size).await
    {
        debug!(error = %err, "live cursor IPC dispatch skipped");
    }
}

#[must_use]
pub const fn boot_retry_delay_ms(attempt_index: usize) -> Option<u64> {
    if attempt_index < BOOT_HYDRATION_RETRY_DELAYS_MS.len() {
        Some(BOOT_HYDRATION_RETRY_DELAYS_MS[attempt_index])
    } else {
        None
    }
}

#[must_use]
pub fn default_index_theme_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")?;
    if home.is_empty() {
        return None;
    }
    Some(
        PathBuf::from(home)
            .join(".icons")
            .join("default")
            .join("index.theme"),
    )
}

pub fn write_index_theme_if_stale(path: &Path, expected_content: &str) -> bool {
    if let Ok(existing) = fs::read_to_string(path)
        && existing == expected_content
    {
        return false;
    }
    write_atomic(path, expected_content.as_bytes()).is_ok()
}

#[must_use]
pub fn build_boot_hydration_plan(
    active_theme: ThemeId,
    cursor_theme: String,
    cursor_size: CursorSize,
    compositor_name: Option<&str>,
    display_backend_name: Option<&str>,
) -> BootHydrationPlan {
    let display_backend = match display_backend_name {
        Some("x11") => BootDisplayBackend::X11,
        _ => BootDisplayBackend::Wayland,
    };
    let compositor = match compositor_name {
        Some("hyprland") => BootCompositorKind::Hyprland,
        Some("sway") => BootCompositorKind::Sway,
        Some("niri") => BootCompositorKind::Niri,
        Some("i3") => BootCompositorKind::X11,
        _ => BootCompositorKind::Other,
    };
    plan_boot_hydration(&BootHydrationInput {
        active_theme,
        cursor_theme,
        cursor_size,
        display_backend,
        compositor,
    })
}

async fn run_command_bounded(program: &str, args: &[String], timeout: Duration) -> bool {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    matches!(
        tokio::time::timeout(timeout, cmd.status()).await,
        Ok(Ok(status)) if status.success()
    )
}

async fn sync_cursor_env_activation(env_vars: &[BootEnvAssignment]) {
    if env_vars.is_empty() {
        return;
    }
    let mut sys_args = vec!["--user".to_owned(), "set-environment".to_owned()];
    let mut dbus_args = vec!["--systemd".to_owned()];
    for assignment in env_vars {
        sys_args.push(format!("{}={}", assignment.key, assignment.value));
        dbus_args.push(format!("{}={}", assignment.key, assignment.value));
    }
    let _ = run_command_bounded("systemctl", &sys_args, CURSOR_CMD_TIMEOUT).await;
    let _ = run_command_bounded(
        "dbus-update-activation-environment",
        &dbus_args,
        CURSOR_CMD_TIMEOUT,
    )
    .await;
}

async fn sync_gsettings_cursor(theme: &str, size: u32) {
    let size_text = size.to_string();
    let theme_args = [
        "set".to_owned(),
        "org.gnome.desktop.interface".to_owned(),
        "cursor-theme".to_owned(),
        theme.to_owned(),
    ];
    let size_args = [
        "set".to_owned(),
        "org.gnome.desktop.interface".to_owned(),
        "cursor-size".to_owned(),
        size_text,
    ];
    let _ = run_command_bounded("gsettings", &theme_args, CURSOR_CMD_TIMEOUT).await;
    let _ = run_command_bounded("gsettings", &size_args, CURSOR_CMD_TIMEOUT).await;
}

async fn execute_boot_cursor_action(
    action: &BootCursorAction,
    compositor: Option<&dyn CompositorBackend>,
) -> bool {
    match action {
        BootCursorAction::HyprlandSetCursor { theme, size } => {
            let args = ["setcursor".to_owned(), theme.clone(), size.to_string()];
            let ok = run_command_bounded("hyprctl", &args, CURSOR_CMD_TIMEOUT).await;
            sync_gsettings_cursor(theme, *size).await;
            ok
        }
        BootCursorAction::SwaySeatCursor { theme, size }
        | BootCursorAction::NiriCursorConfig { theme, size } => {
            let cursor_size = u16::try_from((*size).min(64)).unwrap_or(24);
            let ok = if let Some(backend) = compositor {
                backend.set_xcursor_theme(theme, cursor_size).await.is_ok()
            } else {
                false
            };
            sync_gsettings_cursor(theme, *size).await;
            ok
        }
        BootCursorAction::X11SetRootCursor { theme, size } => {
            let cursor_size = u16::try_from((*size).min(64)).unwrap_or(24);
            let backend = crate::display_backend::build_display_backend(
                crate::display_backend::DisplayBackendKind::X11,
            );
            let spec = crate::display_backend::CursorPointerSpec {
                theme: theme.clone(),
                size: cursor_size,
            };
            match backend.plan_cursor_apply(&spec) {
                Ok(plan) => crate::display_backend::execute_command_plan(
                    &plan,
                    crate::display_backend::DISPLAY_COMMAND_TIMEOUT,
                )
                .await
                .is_ok(),
                Err(_) => false,
            }
        }
    }
}

pub async fn execute_boot_hydration_plan(
    plan: &BootHydrationPlan,
    index_theme_path: Option<&Path>,
    compositor: Option<&dyn CompositorBackend>,
) {
    if let Some(path) = index_theme_path {
        let updated = write_index_theme_if_stale(path, &plan.index_theme_content);
        if updated {
            debug!(path = %path.display(), cursor_theme = %plan.cursor_theme, "updated default index.theme at boot");
        }
    }
    sync_cursor_env_activation(&plan.env_vars).await;
    let Some(primary_action) = plan.cursor_actions.first() else {
        return;
    };
    for attempt in 0..BOOT_HYDRATION_RETRY_DELAYS_MS.len() {
        if execute_boot_cursor_action(primary_action, compositor).await {
            info!(
                cursor_theme = %plan.cursor_theme,
                cursor_size = plan.cursor_size.value(),
                attempt = attempt + 1,
                "hydrated session cursor on boot"
            );
            return;
        }
        if let Some(delay_ms) = boot_retry_delay_ms(attempt) {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
    }
    debug!(
        cursor_theme = %plan.cursor_theme,
        "boot cursor hydration exhausted bounded retries"
    );
}

pub async fn hydrate_session_cursor(
    theme_id: ThemeId,
    cursor_theme: String,
    cursor_size: CursorSize,
    compositor_name: Option<&str>,
    display_backend_name: Option<&str>,
    compositor: Option<&dyn CompositorBackend>,
) {
    let plan = build_boot_hydration_plan(
        theme_id,
        cursor_theme,
        cursor_size,
        compositor_name,
        display_backend_name,
    );
    let index_path = default_index_theme_path();
    execute_boot_hydration_plan(&plan, index_path.as_deref(), compositor).await;
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn resolves_custom_cursor_theme_over_theme_default() -> Result<(), Box<dyn std::error::Error>> {
        let custom = CursorThemeName::new("Bibata-Modern-Ice")?;
        let manifest_default = CursorThemeName::new("breeze_cursors")?;
        let resolved = resolve_effective_cursor_theme(
            &CursorThemeSource::CustomTheme { name: custom },
            Some(&manifest_default),
            None,
            &["Adwaita".to_owned()],
        );
        assert_eq!(resolved, "Bibata-Modern-Ice");
        Ok(())
    }

    #[test]
    fn installs_bundled_hyprcursor_using_manifest_name_without_prefix()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let theme_dir = dir.path().join("themes/aquascape");
        let icons_dir = dir.path().join("icons");
        fs::create_dir_all(theme_dir.join("cursor/hyprcursors"))?;
        fs::write(
            theme_dir.join("cursor/manifest.hl"),
            "\u{feff}name = Aquascape-Cursor\ncursors_directory = hyprcursors\n",
        )?;

        let theme_id = ThemeId::new("aquascape")?;
        let installed =
            install_theme_cursor_into(Some(&theme_dir), &theme_id, "#38bdf8", &icons_dir);
        assert_eq!(installed.as_deref(), Some("Aquascape-Cursor"));
        assert!(icons_dir.join("Aquascape-Cursor/manifest.hl").is_symlink());
        assert!(icons_dir.join("Aquascape-Cursor/hyprcursors").is_symlink());
        assert!(icons_dir.join("aether-aquascape").is_symlink());
        Ok(())
    }

    #[test]
    fn sync_theme_cursor_aliases_recovers_missing_aliases_and_skips_invalid_entries()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let themes_root = dir.path().join("themes");
        let icons_root = dir.path().join("icons");

        fs::create_dir_all(themes_root.join("INVALID NAME/cursor/hyprcursors"))?;
        fs::create_dir_all(themes_root.join("kernel-dev/cursor/hyprcursors"))?;
        fs::write(
            themes_root.join("kernel-dev/cursor/manifest.hl"),
            "name = kernel-dev
cursors_directory = hyprcursors
",
        )?;
        fs::create_dir_all(themes_root.join("lilac-dream/cursor/hyprcursors"))?;
        fs::write(
            themes_root.join("lilac-dream/cursor/manifest.hl"),
            "name = lilac-dream
cursors_directory = hyprcursors
",
        )?;
        fs::create_dir_all(icons_root.join("lilac-dream/cursors"))?;

        let first = sync_theme_cursor_aliases_into(&themes_root, &icons_root);
        assert_eq!(first, 2);
        assert!(icons_root.join("kernel-dev").is_symlink());
        assert!(icons_root.join("aether-kernel-dev").is_symlink());
        assert!(icons_root.join("aether-lilac-dream").is_symlink());

        let discovered = discover_cursor_themes_in_roots(std::slice::from_ref(&icons_root));
        assert!(discovered.contains(&"kernel-dev".to_owned()));
        assert!(discovered.contains(&"aether-kernel-dev".to_owned()));
        assert!(discovered.contains(&"lilac-dream".to_owned()));
        assert!(discovered.contains(&"aether-lilac-dream".to_owned()));

        let second = sync_theme_cursor_aliases_into(&themes_root, &icons_root);
        assert_eq!(second, 0);
        Ok(())
    }

    #[test]
    fn encodes_valid_xcursor_binary_header_and_aliases() -> Result<(), Box<dyn std::error::Error>> {
        let frame = XCursorFrame {
            nominal_size: 24,
            width: 2,
            height: 2,
            xhot: 0,
            yhot: 0,
            rgba: vec![255; 16],
        };
        let bytes = encode_xcursor_binary(&[frame]);
        assert_eq!(&bytes[0..4], b"Xcur");
        assert_eq!(bytes.len(), 16 + 12 + 36 + 16);

        let dir = tempdir()?;
        let cursors_dir = dir.path().join("cursors");
        fs::create_dir_all(&cursors_dir)?;
        fs::write(cursors_dir.join("left_ptr"), &bytes)?;
        create_xcursor_alias_symlinks(&cursors_dir);
        assert!(cursors_dir.join("default").is_symlink());
        Ok(())
    }

    #[test]
    fn falls_back_to_manifest_default_cursor_when_no_bundled_dir()
    -> Result<(), Box<dyn std::error::Error>> {
        let manifest_default = CursorThemeName::new("evergreen")?;
        let resolved = resolve_effective_cursor_theme(
            &CursorThemeSource::ThemeDefault,
            Some(&manifest_default),
            None,
            &["Adwaita".to_owned()],
        );
        assert_eq!(resolved, "evergreen");
        Ok(())
    }

    #[test]
    fn discovers_directories_with_hyprcursors_or_cursors() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = tempdir()?;
        fs::create_dir_all(dir.path().join("Bibata-Modern-Ice/hyprcursors"))?;
        fs::create_dir_all(dir.path().join("Adwaita/cursors"))?;
        fs::create_dir_all(dir.path().join("NotACursorTheme/scalable"))?;

        let found = discover_cursor_themes_in_roots(&[dir.path().to_path_buf()]);
        assert_eq!(
            found,
            vec!["Adwaita".to_owned(), "Bibata-Modern-Ice".to_owned()]
        );
        Ok(())
    }

    #[test]
    fn boot_hydration_retry_schedule_is_bounded_within_1500ms() {
        let mut total_ms = 0u64;
        let mut count = 0usize;
        while let Some(delay) = boot_retry_delay_ms(count) {
            total_ms = total_ms.saturating_add(delay);
            count += 1;
        }
        assert_eq!(count, 3);
        assert!(total_ms <= 1_500);
        assert_eq!(boot_retry_delay_ms(3), None);
    }

    #[test]
    fn write_index_theme_if_stale_skips_when_unchanged_and_updates_when_stale()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let index_path = dir.path().join(".icons/default/index.theme");
        let expected = "[Icon Theme]\nInherits=Bibata-Modern-Ice\n";

        assert!(write_index_theme_if_stale(&index_path, expected));
        assert_eq!(fs::read_to_string(&index_path)?, expected);
        assert!(!write_index_theme_if_stale(&index_path, expected));

        let next = "[Icon Theme]\nInherits=Adwaita\n";
        assert!(write_index_theme_if_stale(&index_path, next));
        assert_eq!(fs::read_to_string(&index_path)?, next);
        Ok(())
    }
}
