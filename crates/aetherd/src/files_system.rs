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
    parse_unzip_zl_uncompressed_bytes, safe_archive_member_arg, should_wrap_extraction_in_subdir,
    validate_7z_slt_safety, validate_archive_listing, validate_archive_safety_stats,
    validate_device_or_uuid, validate_single_entry_name, validate_tar_verbose_links_and_size,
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
                .map(safe_archive_member_arg)
        })
        .collect();
    if rel_names.is_empty() {
        return Err(FilesError::NotFound("no archive inputs".to_owned()));
    }
    let out_str = out_path.display().to_string();
    let (program, mut args) = match format {
        FileArchiveFormat::Zip => ("zip", vec!["-r".to_owned(), out_str, "--".to_owned()]),
        FileArchiveFormat::TarGz => (
            "tar",
            vec![
                "--force-local".to_owned(),
                "-czf".to_owned(),
                out_str,
                "--".to_owned(),
            ],
        ),
        FileArchiveFormat::TarXz => (
            "tar",
            vec![
                "--force-local".to_owned(),
                "-cJf".to_owned(),
                out_str,
                "--".to_owned(),
            ],
        ),
        FileArchiveFormat::TarZst => (
            "tar",
            vec![
                "--force-local".to_owned(),
                "--zstd".to_owned(),
                "-cf".to_owned(),
                out_str,
                "--".to_owned(),
            ],
        ),
        FileArchiveFormat::SevenZ => ("7z", vec!["a".to_owned(), out_str, "--".to_owned()]),
    };
    args.extend(rel_names);
    let _ = run_cmd_stdout(program, &args, Some(base_dir), ARCHIVE_TIMEOUT).await?;
    Ok(out_path)
}

async fn list_archive_entries_and_safety(
    format: FileArchiveFormat,
    archive_path: &Path,
) -> Result<(Vec<String>, u64), FilesError> {
    let archive_str = archive_path.display().to_string();
    let compressed_bytes = fs::metadata(archive_path).map(|m| m.len()).unwrap_or(0);
    let (entries, uncompressed_bytes) = match format {
        FileArchiveFormat::Zip => {
            let names_raw = run_cmd_stdout(
                "unzip",
                &["-Z1".to_owned(), "--".to_owned(), archive_str.clone()],
                None,
                SYS_TIMEOUT,
            )
            .await?;
            let entries = parse_unzip_l_output(&names_raw);
            let details_raw = run_cmd_stdout(
                "unzip",
                &[
                    "-Z".to_owned(),
                    "-l".to_owned(),
                    "--".to_owned(),
                    archive_str,
                ],
                None,
                SYS_TIMEOUT,
            )
            .await
            .unwrap_or_default();
            let uncompressed = parse_unzip_zl_uncompressed_bytes(&details_raw);
            (entries, uncompressed)
        }
        FileArchiveFormat::TarGz | FileArchiveFormat::TarXz | FileArchiveFormat::TarZst => {
            let flag = match format {
                FileArchiveFormat::TarGz => vec!["--force-local".to_owned(), "-tzf".to_owned()],
                FileArchiveFormat::TarXz => vec!["--force-local".to_owned(), "-tJf".to_owned()],
                _ => vec![
                    "--force-local".to_owned(),
                    "--zstd".to_owned(),
                    "-tf".to_owned(),
                ],
            };
            let mut list_args = flag;
            list_args.push(archive_str.clone());
            let listing_raw = run_cmd_stdout("tar", &list_args, None, SYS_TIMEOUT).await?;
            let entries = parse_tar_list_output(&listing_raw);

            let mut verb_args = match format {
                FileArchiveFormat::TarGz => vec!["--force-local".to_owned(), "-tvzf".to_owned()],
                FileArchiveFormat::TarXz => vec!["--force-local".to_owned(), "-tvJf".to_owned()],
                _ => vec![
                    "--force-local".to_owned(),
                    "--zstd".to_owned(),
                    "-tvf".to_owned(),
                ],
            };
            verb_args.push(archive_str);
            let verb_raw = run_cmd_stdout("tar", &verb_args, None, SYS_TIMEOUT).await?;
            let uncompressed = validate_tar_verbose_links_and_size(&verb_raw)?;
            (entries, uncompressed)
        }
        FileArchiveFormat::SevenZ => {
            let listing_raw = run_cmd_stdout(
                "7z",
                &[
                    "l".to_owned(),
                    "-slt".to_owned(),
                    "--".to_owned(),
                    archive_str,
                ],
                None,
                SYS_TIMEOUT,
            )
            .await?;
            let entries = parse_7z_slt_output(&listing_raw);
            let uncompressed = validate_7z_slt_safety(&listing_raw)?;
            (entries, uncompressed)
        }
    };
    validate_archive_listing(&entries)?;
    validate_archive_safety_stats(entries.len(), uncompressed_bytes, compressed_bytes)?;
    Ok((entries, uncompressed_bytes))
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
    let (entries, _uncompressed) = list_archive_entries_and_safety(format, archive_path).await?;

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
            vec![
                "-n".to_owned(),
                "--".to_owned(),
                archive_str,
                "-d".to_owned(),
                target_str,
            ],
        ),
        FileArchiveFormat::TarGz => (
            "tar",
            vec![
                "--force-local".to_owned(),
                "--no-same-owner".to_owned(),
                "--no-same-permissions".to_owned(),
                "-xzf".to_owned(),
                archive_str,
                "-C".to_owned(),
                target_str,
            ],
        ),
        FileArchiveFormat::TarXz => (
            "tar",
            vec![
                "--force-local".to_owned(),
                "--no-same-owner".to_owned(),
                "--no-same-permissions".to_owned(),
                "-xJf".to_owned(),
                archive_str,
                "-C".to_owned(),
                target_str,
            ],
        ),
        FileArchiveFormat::TarZst => (
            "tar",
            vec![
                "--force-local".to_owned(),
                "--no-same-owner".to_owned(),
                "--no-same-permissions".to_owned(),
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
                format!("-o{target_str}"),
                "--".to_owned(),
                archive_str,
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

pub async fn query_volume_info(path: &Path) -> Option<FileVolumeInfo> {
    let out = run_cmd_stdout(
        "df",
        &[
            "-B1".to_owned(),
            "--output=size,avail,target".to_owned(),
            "--".to_owned(),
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
    let (symlink_target, symlink_broken) = if is_symlink {
        let target = fs::read_link(path).ok().map(|p| p.display().to_string());
        let broken = !path.exists();
        (target, broken)
    } else {
        (None, false)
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
            "--".to_owned(),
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
        symlink_broken,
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

pub fn apply_file_permissions_recursive(
    path: &Path,
    mode_octal: &str,
    recursive: bool,
) -> Result<(), FilesError> {
    let mode = parse_octal_permissions(mode_octal)?;
    let meta = fs::symlink_metadata(path).map_err(|source| FilesError::Io {
        path: path.display().to_string(),
        source,
    })?;
    if meta.file_type().is_symlink() {
        return Err(FilesError::InvalidPath(
            "cannot chmod symlink directly".to_owned(),
        ));
    }
    let perms = fs::Permissions::from_mode(mode);
    fs::set_permissions(path, perms).map_err(|source| FilesError::Io {
        path: path.display().to_string(),
        source,
    })?;
    if !recursive || !meta.is_dir() {
        return Ok(());
    }
    let mut stack = vec![path.to_path_buf()];
    let mut count: u32 = 0;
    while let Some(dir) = stack.pop() {
        let Ok(iter) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in iter.flatten() {
            if count >= MAX_PROP_WALK_ENTRIES {
                return Ok(());
            }
            let p = entry.path();
            let Ok(child_meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if child_meta.file_type().is_symlink() {
                continue;
            }
            count = count.saturating_add(1);
            let _ = fs::set_permissions(&p, fs::Permissions::from_mode(mode));
            if child_meta.is_dir() {
                stack.push(p);
            }
        }
    }
    Ok(())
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

pub async fn eject_device(target: &str) -> Result<(), FilesError> {
    if !tool_exists("udisksctl") {
        return Err(FilesError::InvalidPath(
            "missing tool: udisksctl".to_owned(),
        ));
    }
    let valid = validate_device_or_uuid(target)?;
    let pk_raw = run_cmd_stdout(
        "lsblk",
        &[
            "-no".to_owned(),
            "PKNAME,RM,HOTPLUG".to_owned(),
            valid.to_owned(),
        ],
        None,
        SYS_TIMEOUT,
    )
    .await
    .unwrap_or_default();
    let line = pk_raw.lines().next().unwrap_or("").trim();
    let parts: Vec<&str> = line.split_whitespace().collect();
    let (parent_name, removable_flag) = match parts.as_slice() {
        [pk, rm, hp] => (Some(*pk), *rm == "1" || *hp == "1"),
        [rm, hp] => (None, *rm == "1" || *hp == "1"),
        _ => (None, false),
    };
    if !removable_flag {
        return Err(FilesError::InvalidPath(
            "refusing to eject non-removable internal disk".to_owned(),
        ));
    }
    let parent_dev = match parent_name {
        Some(pk) if !pk.is_empty() => format!("/dev/{pk}"),
        _ => valid.to_owned(),
    };
    let parts_raw = run_cmd_stdout(
        "lsblk",
        &[
            "-lno".to_owned(),
            "PATH,MOUNTPOINT".to_owned(),
            parent_dev.clone(),
        ],
        None,
        SYS_TIMEOUT,
    )
    .await
    .unwrap_or_default();
    for pline in parts_raw.lines() {
        let mut cols = pline.split_whitespace();
        let Some(dev_path) = cols.next() else {
            continue;
        };
        if cols.next().is_some() {
            let _ = run_cmd_stdout(
                "udisksctl",
                &["unmount".to_owned(), "-b".to_owned(), dev_path.to_owned()],
                None,
                SYS_TIMEOUT,
            )
            .await?;
        }
    }
    let _ = run_cmd_stdout(
        "udisksctl",
        &["power-off".to_owned(), "-b".to_owned(), parent_dev],
        None,
        SYS_TIMEOUT,
    )
    .await?;
    Ok(())
}
