use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use aether_core::write_atomic;

use crate::client::CliError;

#[derive(Debug, Default, Clone)]
pub struct DualCursorBuildReport {
    pub hyprcursor_built: bool,
    pub xcursor_built: bool,
    pub warnings: Vec<String>,
}

pub fn compile_dual_theme_cursors(
    theme_dir: &Path,
    theme_id: &str,
) -> Result<DualCursorBuildReport, CliError> {
    let cursor_dir = theme_dir.join("cursor");
    if !cursor_dir.is_dir() {
        return Ok(DualCursorBuildReport::default());
    }

    let mut report = DualCursorBuildReport::default();
    compile_hyprcursor_target(&cursor_dir, &mut report)?;
    compile_xcursor_target(&cursor_dir, theme_id, &mut report)?;
    Ok(report)
}

fn compile_hyprcursor_target(
    cursor_dir: &Path,
    report: &mut DualCursorBuildReport,
) -> Result<(), CliError> {
    let hypr_out_dir = cursor_dir.join("hyprcursors");
    let src_dir = cursor_dir.join("src");
    let has_compiled_hlc = has_files_with_extension(&hypr_out_dir, "hlc");

    if !src_dir.join("manifest.hl").is_file() {
        report.hyprcursor_built = has_compiled_hlc;
        return Ok(());
    }

    if !binary_in_path("hyprcursor-util") {
        report.warnings.push(
            "hyprcursor-util not found in PATH; skipping Hyprcursor .hlc compilation".to_owned(),
        );
        report.hyprcursor_built = has_compiled_hlc;
        return Ok(());
    }

    let tmp_out = unique_temp_dir("aether-hlc-build")?;
    let status_res = Command::new("hyprcursor-util")
        .args(["--create"])
        .arg(&src_dir)
        .args(["--output"])
        .arg(&tmp_out)
        .status();

    let copy_res = match status_res {
        Ok(status) if status.success() => copy_compiled_hlc(&tmp_out, cursor_dir),
        Ok(status) => Err(CliError::Io {
            path: src_dir.clone(),
            source: io::Error::other(format!("hyprcursor-util exited with status {status}")),
        }),
        Err(source) => Err(CliError::Io {
            path: PathBuf::from("hyprcursor-util"),
            source,
        }),
    };

    let _ = fs::remove_dir_all(&tmp_out);
    copy_res?;
    report.hyprcursor_built = has_files_with_extension(&hypr_out_dir, "hlc");
    Ok(())
}

fn copy_compiled_hlc(build_root: &Path, cursor_dir: &Path) -> Result<(), CliError> {
    let entries = fs::read_dir(build_root).map_err(|source| CliError::Io {
        path: build_root.to_path_buf(),
        source,
    })?;
    let dest_hypr = cursor_dir.join("hyprcursors");
    fs::create_dir_all(&dest_hypr).map_err(|source| CliError::Io {
        path: dest_hypr.clone(),
        source,
    })?;

    for entry in entries.flatten() {
        let candidate = entry.path();
        if !candidate.is_dir() {
            continue;
        }
        let manifest_src = candidate.join("manifest.hl");
        if manifest_src.is_file() {
            let bytes = fs::read(&manifest_src).map_err(|source| CliError::Io {
                path: manifest_src,
                source,
            })?;
            write_atomic(&cursor_dir.join("manifest.hl"), &bytes)?;
        }
        let produced_hypr = candidate.join("hyprcursors");
        if !produced_hypr.is_dir() {
            continue;
        }
        for file_entry in fs::read_dir(&produced_hypr)
            .map_err(|source| CliError::Io {
                path: produced_hypr.clone(),
                source,
            })?
            .flatten()
        {
            let src_file = file_entry.path();
            if src_file.extension().and_then(|e| e.to_str()) != Some("hlc") {
                continue;
            }
            if let Some(name) = src_file.file_name().map(std::ffi::OsStr::to_os_string) {
                let bytes = fs::read(&src_file).map_err(|source| CliError::Io {
                    path: src_file,
                    source,
                })?;
                write_atomic(&dest_hypr.join(name), &bytes)?;
            }
        }
    }
    Ok(())
}

fn compile_xcursor_target(
    cursor_dir: &Path,
    theme_id: &str,
    report: &mut DualCursorBuildReport,
) -> Result<(), CliError> {
    let xcur_out_dir = cursor_dir.join("cursors");
    if has_any_regular_file(&xcur_out_dir) {
        ensure_index_theme(cursor_dir, theme_id)?;
        report.xcursor_built = true;
        return Ok(());
    }

    let svg_sources = collect_svg_sources(cursor_dir);
    if svg_sources.is_empty() {
        return Ok(());
    }

    if !binary_in_path("xcursorgen") {
        report.warnings.push(
            "xcursorgen not found in PATH; skipping static XCursor compilation (aetherd runtime fallback remains active)".to_owned(),
        );
        return Ok(());
    }

    let rasterizer = if binary_in_path("rsvg-convert") {
        Some("rsvg-convert")
    } else if binary_in_path("magick") {
        Some("magick")
    } else {
        None
    };

    let Some(raster_tool) = rasterizer else {
        report.warnings.push(
            "neither rsvg-convert nor magick found in PATH; skipping static XCursor rasterization"
                .to_owned(),
        );
        return Ok(());
    };

    fs::create_dir_all(&xcur_out_dir).map_err(|source| CliError::Io {
        path: xcur_out_dir.clone(),
        source,
    })?;
    let tmp_dir = unique_temp_dir("aether-xcur-build")?;
    let build_res = build_xcursor_shapes(&svg_sources, &tmp_dir, &xcur_out_dir, raster_tool);
    let _ = fs::remove_dir_all(&tmp_dir);
    build_res?;

    ensure_index_theme(cursor_dir, theme_id)?;
    report.xcursor_built = has_any_regular_file(&xcur_out_dir);
    Ok(())
}

fn build_xcursor_shapes(
    svg_sources: &[PathBuf],
    tmp_dir: &Path,
    xcur_out_dir: &Path,
    raster_tool: &str,
) -> Result<(), CliError> {
    for svg_path in svg_sources {
        let Some(stem) = svg_path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let png_path = tmp_dir.join(format!("{stem}_24.png"));
        let status = if raster_tool == "rsvg-convert" {
            Command::new("rsvg-convert")
                .args(["-w", "24", "-h", "24", "-o"])
                .arg(&png_path)
                .arg(svg_path)
                .status()
        } else {
            Command::new("magick")
                .args(["-background", "none"])
                .arg(svg_path)
                .args(["-resize", "24x24"])
                .arg(&png_path)
                .status()
        }
        .map_err(|source| CliError::Io {
            path: PathBuf::from(raster_tool),
            source,
        })?;
        if !status.success() {
            return Err(CliError::Io {
                path: svg_path.clone(),
                source: io::Error::other(format!("{raster_tool} failed with status {status}")),
            });
        }

        let cfg_path = tmp_dir.join(format!("{stem}.cfg"));
        let cfg_body = format!("24 2 2 {}\n", png_path.display());
        write_atomic(&cfg_path, cfg_body.as_bytes())?;

        let out_cursor = xcur_out_dir.join(stem);
        let xgen_status = Command::new("xcursorgen")
            .arg(&cfg_path)
            .arg(&out_cursor)
            .status()
            .map_err(|source| CliError::Io {
                path: PathBuf::from("xcursorgen"),
                source,
            })?;
        if !xgen_status.success() {
            return Err(CliError::Io {
                path: out_cursor,
                source: io::Error::other(format!("xcursorgen failed with status {xgen_status}")),
            });
        }
    }
    Ok(())
}

fn ensure_index_theme(cursor_dir: &Path, theme_id: &str) -> Result<(), CliError> {
    let index_path = cursor_dir.join("index.theme");
    if index_path.is_file() {
        return Ok(());
    }
    let body = format!(
        "[Icon Theme]\nName={theme_id}\nComment=Aether Engine dual-compiled cursor theme\n"
    );
    write_atomic(&index_path, body.as_bytes())?;
    Ok(())
}

fn collect_svg_sources(cursor_dir: &Path) -> Vec<PathBuf> {
    let mut svgs = Vec::new();
    let candidates = [cursor_dir.to_path_buf(), cursor_dir.join("xcursor-src")];
    for dir in candidates {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
            {
                svgs.push(path);
            }
        }
    }
    svgs.sort();
    svgs
}

fn has_files_with_extension(dir: &Path, ext: &str) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        path.is_file() && path.extension().and_then(|e| e.to_str()) == Some(ext)
    })
}

fn has_any_regular_file(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| entry.path().is_file())
}

fn binary_in_path(name: &str) -> bool {
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_var).any(|dir| dir.join(name).is_file())
}

fn unique_temp_dir(prefix: &str) -> Result<PathBuf, CliError> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("{prefix}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).map_err(|source| CliError::Io {
        path: dir.clone(),
        source,
    })?;
    Ok(dir)
}
