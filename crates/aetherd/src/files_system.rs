use std::env;
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, UNIX_EPOCH};

use aether_core::{
    FilesError, archive_extension, detect_archive_format, format_permissions_rwx,
    next_collision_safe_path, parse_7z_slt_output, parse_df_bytes_output, parse_gio_content_type,
    parse_lsblk_json, parse_octal_permissions, parse_tar_list_output, parse_unzip_l_output,
    should_wrap_extraction_in_subdir, validate_archive_listing, validate_device_or_uuid,
    validate_single_entry_name,
};
use aether_protocol::{
    FileArchiveCapabilities, FileArchiveFormat, FilePropertiesPayload, FileVolumeInfo,
    MountDeviceEntry,
};
use tokio::process::Command;

const SYS_TIMEOUT: Duration = Duration::from_secs(5);
const ARCHIVE_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_PROP_WALK_ENTRIES: u32 = 50_000;

fn tool_exists(bin: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path_var).any(|dir| dir.join(bin).is_file())
}

#[must_use]
pub fn detect_archive_capabilities() -> FileArchiveCapabilities {
    FileArchiveCapabilities {
        zip: tool_exists("zip"),
        unzip: tool_exists("unzip"),
        tar: tool_exists("tar"),
        gzip: tool_exists("gzip"),
        xz: tool_exists("xz"),
        zstd: tool_exists("zstd"),
        seven_z: tool_exists("7z"),
    }
}

async fn run_cmd_stdout(
    program: &str,
    args: &[String],
    cwd: Option<&Path>,
    timeout: Duration,
) -> Result<String, FilesError> {
    let mut cmd = Command::new(program);
    cmd.env("LC_ALL", "C")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(dir) = cwd {
        cmd.current_dir(dir);
    }
    let out = tokio::time::timeout(timeout, cmd.output())
        .await
        .map_err(|_| FilesError::InvalidPath(format!("{program} timed out")))?
        .map_err(|source| FilesError::Io {
            path: program.to_owned(),
            source,
        })?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_owned();
        let msg = if stderr.is_empty() {
            format!("{program} exited with {}", out.status)
        } else {
            stderr
        };
        return Err(FilesError::InvalidPath(msg));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub async fn create_archive_command(
    sources: &[PathBuf],
    dest_dir: &Path,
    raw_name: &str,
    format: FileArchiveFormat,
) -> Result<PathBuf, FilesError> {
    let caps = detect_archive_capabilities();
    let missing = match format {
        FileArchiveFormat::Zip if !caps.zip => Some("zip"),
        FileArchiveFormat::TarGz if !(caps.tar && caps.gzip) => Some("tar/gzip"),
        FileArchiveFormat::TarXz if !(caps.tar && caps.xz) => Some("tar/xz"),
        FileArchiveFormat::TarZst if !(caps.tar && caps.zstd) => Some("tar/zstd"),
        FileArchiveFormat::SevenZ if !caps.seven_z => Some("7z"),
        _ => None,
    };
    if let Some(bin) = missing {
        return Err(FilesError::InvalidPath(format!("missing tool: {bin}")));
    }
    let clean_name = validate_single_entry_name(raw_name)?;
    let ext = archive_extension(format);
    let file_name = if clean_name.to_ascii_lowercase().ends_with(ext) {
        clean_name.to_owned()
    } else {
        format!("{clean_name}{ext}")
    };
    let out_path = next_collision_safe_path(dest_dir, &file_name, false, false);
    let base_dir = sources.first().and_then(|p| p.parent()).unwrap_or(dest_dir);
    let rel_names: Vec<String> = sources
        .iter()
        .filter_map(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(ToOwned::to_owned)
        })
        .collect();
    if rel_names.is_empty() {
        return Err(FilesError::NotFound("no archive inputs".to_owned()));
    }
    let out_str = out_path.display().to_string();
    let (program, mut args) = match format {
        FileArchiveFormat::Zip => ("zip", vec!["-r".to_owned(), out_str]),
        FileArchiveFormat::TarGz => ("tar", vec!["-czf".to_owned(), out_str]),
        FileArchiveFormat::TarXz => ("tar", vec!["-cJf".to_owned(), out_str]),
        FileArchiveFormat::TarZst => ("tar", vec!["--zstd".to_owned(), "-cf".to_owned(), out_str]),
        FileArchiveFormat::SevenZ => ("7z", vec!["a".to_owned(), out_str]),
    };
    args.extend(rel_names);
    let _ = run_cmd_stdout(program, &args, Some(base_dir), ARCHIVE_TIMEOUT).await?;
    Ok(out_path)
}

async fn list_archive_entries(
    format: FileArchiveFormat,
    archive_str: &str,
) -> Result<Vec<String>, FilesError> {
    let listing_raw = match format {
        FileArchiveFormat::Zip => {
            run_cmd_stdout(
                "unzip",
                &["-Z1".to_owned(), archive_str.to_owned()],
                None,
                SYS_TIMEOUT,
            )
            .await?
        }
        FileArchiveFormat::TarGz => {
            run_cmd_stdout(
                "tar",
                &["-tzf".to_owned(), archive_str.to_owned()],
                None,
                SYS_TIMEOUT,
            )
            .await?
        }
        FileArchiveFormat::TarXz => {
            run_cmd_stdout(
                "tar",
                &["-tJf".to_owned(), archive_str.to_owned()],
                None,
                SYS_TIMEOUT,
            )
            .await?
        }
        FileArchiveFormat::TarZst => {
            run_cmd_stdout(
                "tar",
                &[
                    "--zstd".to_owned(),
                    "-tf".to_owned(),
                    archive_str.to_owned(),
                ],
                None,
                SYS_TIMEOUT,
            )
            .await?
        }
        FileArchiveFormat::SevenZ => {
            run_cmd_stdout(
                "7z",
                &["l".to_owned(), "-slt".to_owned(), archive_str.to_owned()],
                None,
                SYS_TIMEOUT,
            )
            .await?
        }
    };
    Ok(match format {
        FileArchiveFormat::Zip => parse_unzip_l_output(&listing_raw),
        FileArchiveFormat::SevenZ => parse_7z_slt_output(&listing_raw),
        _ => parse_tar_list_output(&listing_raw),
    })
}

pub async fn extract_archive_command(
    archive_path: &Path,
    dest_dir: &Path,
) -> Result<PathBuf, FilesError> {
    let format = detect_archive_format(archive_path)
        .ok_or_else(|| FilesError::InvalidPath("unsupported archive format".to_owned()))?;
    let caps = detect_archive_capabilities();
    let missing = match format {
        FileArchiveFormat::Zip if !caps.unzip => Some("unzip"),
        FileArchiveFormat::TarGz if !(caps.tar && caps.gzip) => Some("tar/gzip"),
        FileArchiveFormat::TarXz if !(caps.tar && caps.xz) => Some("tar/xz"),
        FileArchiveFormat::TarZst if !(caps.tar && caps.zstd) => Some("tar/zstd"),
        FileArchiveFormat::SevenZ if !caps.seven_z => Some("7z"),
        _ => None,
    };
    if let Some(bin) = missing {
        return Err(FilesError::InvalidPath(format!("missing tool: {bin}")));
    }

    let archive_str = archive_path.display().to_string();
    let entries = list_archive_entries(format, &archive_str).await?;
    validate_archive_listing(&entries)?;

    let extract_root = if should_wrap_extraction_in_subdir(&entries) {
        let stem_name = archive_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("extracted")
            .trim_end_matches(archive_extension(format));
        let target = next_collision_safe_path(dest_dir, stem_name, true, false);
        fs::create_dir_all(&target).map_err(|source| FilesError::Io {
            path: target.display().to_string(),
            source,
        })?;
        target
    } else {
        dest_dir.to_path_buf()
    };

    let target_str = extract_root.display().to_string();
    let (program, args) = match format {
        FileArchiveFormat::Zip => (
            "unzip",
            vec!["-n".to_owned(), archive_str, "-d".to_owned(), target_str],
        ),
        FileArchiveFormat::TarGz => (
            "tar",
            vec!["-xzf".to_owned(), archive_str, "-C".to_owned(), target_str],
        ),
        FileArchiveFormat::TarXz => (
            "tar",
            vec!["-xJf".to_owned(), archive_str, "-C".to_owned(), target_str],
        ),
        FileArchiveFormat::TarZst => (
            "tar",
            vec![
                "--zstd".to_owned(),
                "-xf".to_owned(),
                archive_str,
                "-C".to_owned(),
                target_str,
            ],
        ),
        FileArchiveFormat::SevenZ => (
            "7z",
            vec![
                "x".to_owned(),
                "-y".to_owned(),
                archive_str,
                format!("-o{target_str}"),
            ],
        ),
    };
    let _ = run_cmd_stdout(program, &args, None, ARCHIVE_TIMEOUT).await?;
    Ok(extract_root)
}

fn lookup_id_name(passwd_file: &str, target_id: u32) -> String {
    if let Ok(content) = fs::read_to_string(passwd_file) {
        for line in content.lines() {
            let mut cols = line.split(':');
            let Some(name) = cols.next() else {
                continue;
            };
            let _ = cols.next();
            if cols.next().and_then(|s| s.parse::<u32>().ok()) == Some(target_id) {
                return name.to_owned();
            }
        }
    }
    target_id.to_string()
}

fn bounded_dir_stats(root: &Path) -> (u64, u32, bool) {
    let mut stack = vec![root.to_path_buf()];
    let mut size: u64 = 0;
    let mut count: u32 = 0;
    let mut truncated = false;
    while let Some(dir) = stack.pop() {
        let Ok(iter) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in iter.flatten() {
            if count >= MAX_PROP_WALK_ENTRIES {
                truncated = true;
                return (size, count, truncated);
            }
            count = count.saturating_add(1);
            let p = entry.path();
            if let Ok(meta) = fs::symlink_metadata(&p) {
                if meta.is_dir() && !meta.file_type().is_symlink() {
                    stack.push(p);
                } else {
                    size = size.saturating_add(meta.len());
                }
            }
        }
    }
    (size, count, truncated)
}

async fn query_volume_info(path: &Path) -> Option<FileVolumeInfo> {
    let out = run_cmd_stdout(
        "df",
        &[
            "-B1".to_owned(),
            "--output=size,avail,target".to_owned(),
            path.display().to_string(),
        ],
        None,
        SYS_TIMEOUT,
    )
    .await
    .ok()?;
    parse_df_bytes_output(&out)
}

pub async fn collect_file_properties(path: &Path) -> Result<FilePropertiesPayload, FilesError> {
    let meta = fs::symlink_metadata(path).map_err(|source| FilesError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let is_symlink = meta.file_type().is_symlink();
    let is_dir = meta.is_dir() && !is_symlink;
    let symlink_target = if is_symlink {
        fs::read_link(path).ok().map(|p| p.display().to_string())
    } else {
        None
    };
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("/")
        .to_owned();
    let uid = meta.uid();
    let gid = meta.gid();
    let mode = meta.permissions().mode() & 0o777;
    let modified_unix = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());
    let accessed_unix = meta
        .accessed()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs());

    let p_clone = path.to_path_buf();
    let (size_bytes, item_count, size_recursive_truncated, owner, group) =
        tokio::task::spawn_blocking(move || {
            let (sz, cnt, trunc) = if is_dir {
                bounded_dir_stats(&p_clone)
            } else {
                (meta.len(), 1, false)
            };
            let own = lookup_id_name("/etc/passwd", uid);
            let grp = lookup_id_name("/etc/group", gid);
            (sz, cnt, trunc, own, grp)
        })
        .await
        .map_err(|_| FilesError::InvalidPath("properties task failed".to_owned()))?;

    let mime_type = run_cmd_stdout(
        "gio",
        &[
            "info".to_owned(),
            "-a".to_owned(),
            "standard::content-type".to_owned(),
            path.display().to_string(),
        ],
        None,
        SYS_TIMEOUT,
    )
    .await
    .ok()
    .and_then(|out| parse_gio_content_type(&out))
    .unwrap_or_else(|| {
        if is_dir {
            "inode/directory".to_owned()
        } else {
            "application/octet-stream".to_owned()
        }
    });
    let volume = query_volume_info(path).await;

    Ok(FilePropertiesPayload {
        path: path.display().to_string(),
        name,
        mime_type,
        is_dir,
        is_symlink,
        symlink_target,
        size_bytes,
        size_recursive_truncated,
        item_count,
        modified_unix,
        accessed_unix,
        owner,
        group,
        permissions_octal: format!("{mode:04o}"),
        permissions_rwx: format_permissions_rwx(mode),
        volume,
    })
}

pub fn apply_file_permissions(path: &Path, mode_octal: &str) -> Result<(), FilesError> {
    let mode = parse_octal_permissions(mode_octal)?;
    let perms = fs::Permissions::from_mode(mode);
    fs::set_permissions(path, perms).map_err(|source| FilesError::Io {
        path: path.display().to_string(),
        source,
    })
}

pub async fn list_mount_devices() -> (Vec<MountDeviceEntry>, bool) {
    let udisks_available = tool_exists("udisksctl");
    let raw = run_cmd_stdout(
        "lsblk",
        &[
            "-J".to_owned(),
            "-b".to_owned(),
            "-o".to_owned(),
            "NAME,LABEL,UUID,FSTYPE,SIZE,MOUNTPOINT,RM,HOTPLUG,TYPE".to_owned(),
        ],
        None,
        SYS_TIMEOUT,
    )
    .await
    .unwrap_or_default();
    let mut mounts = parse_lsblk_json(&raw);
    for dev in &mut mounts {
        if let Some(mp) = dev.mount_point.as_deref()
            && let Some(vol) = query_volume_info(Path::new(mp)).await
        {
            dev.total_bytes = Some(vol.total_bytes);
            dev.avail_bytes = Some(vol.avail_bytes);
        }
    }
    (mounts, udisks_available)
}

pub async fn mount_device(device_or_uuid: &str) -> Result<(), FilesError> {
    if !tool_exists("udisksctl") {
        return Err(FilesError::InvalidPath(
            "missing tool: udisksctl".to_owned(),
        ));
    }
    let valid = validate_device_or_uuid(device_or_uuid)?;
    let args = if valid.starts_with("/dev/") {
        vec!["mount".to_owned(), "-b".to_owned(), valid.to_owned()]
    } else {
        vec!["mount".to_owned(), "--uuid".to_owned(), valid.to_owned()]
    };
    let _ = run_cmd_stdout("udisksctl", &args, None, SYS_TIMEOUT).await?;
    Ok(())
}

pub async fn unmount_device(target: &str) -> Result<(), FilesError> {
    if !tool_exists("udisksctl") {
        return Err(FilesError::InvalidPath(
            "missing tool: udisksctl".to_owned(),
        ));
    }
    let valid = validate_device_or_uuid(target)?;
    let _ = run_cmd_stdout(
        "udisksctl",
        &["unmount".to_owned(), "-b".to_owned(), valid.to_owned()],
        None,
        SYS_TIMEOUT,
    )
    .await?;
    Ok(())
}
