use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use aether_core::{
    AVATAR_ANIMATED_MAX_SIDE, AvatarCropSpec, AvatarFormat, ManagedAvatarPaths,
    clear_managed_avatar_files, compute_square_crop_rect, detect_avatar_magic,
    inspect_avatar_bytes, process_static_avatar, resolve_imagemagick_binary, sync_dot_face_atomic,
    validate_and_read_avatar_file, write_profile_outputs_atomic,
};
use tokio::process::Command;
use tokio::time::timeout;

pub const IMAGEMAGICK_TIMEOUT: Duration = Duration::from_secs(15);
pub const CHAGE_TIMEOUT: Duration = Duration::from_secs(2);
const ACCOUNTS_DBUS_TIMEOUT: Duration = Duration::from_millis(1_500);

const CHAGE_CANDIDATES: [&str; 3] = ["/run/wrappers/bin/chage", "/usr/bin/chage", "/bin/chage"];

#[must_use]
pub fn resolve_current_username() -> String {
    env::var("USER")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "linux".to_owned())
}

#[must_use]
pub fn resolve_os_display_name(username: &str) -> String {
    if let Ok(content) = fs::read_to_string("/etc/passwd")
        && let Some(name) = parse_gecos_display_name(&content, username)
    {
        return name;
    }
    username.to_owned()
}

#[must_use]
pub fn parse_gecos_display_name(etc_passwd: &str, username: &str) -> Option<String> {
    for line in etc_passwd.lines() {
        let mut fields = line.split(':');
        let user = fields.next()?;
        if user != username {
            continue;
        }
        let _pw = fields.next();
        let _uid = fields.next();
        let _gid = fields.next();
        let gecos = fields.next().unwrap_or("");
        let first = gecos.split(',').next().unwrap_or("").trim();
        let cleaned = aether_protocol::UserProfileSettings::sanitize_display_name(first);
        if !cleaned.is_empty() {
            return Some(cleaned);
        }
        return None;
    }
    None
}

#[must_use]
pub fn resolve_home_dir() -> Option<PathBuf> {
    env::var("HOME")
        .ok()
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

pub async fn process_and_install_avatar(
    source_path: PathBuf,
    crop: AvatarCropSpec,
    profile_dir: PathBuf,
    home_dir: Option<PathBuf>,
    sync_dot_face: bool,
) -> Result<ManagedAvatarPaths, String> {
    let clean_crop = crop.validated().map_err(|err| err.to_string())?;
    let source_for_blocking = source_path.clone();
    let (validated, static_out) = tokio::task::spawn_blocking(move || {
        let raw_bytes = validate_and_read_avatar_file(&source_for_blocking)?;
        let validated = inspect_avatar_bytes(raw_bytes)?;
        let processed = process_static_avatar(&validated, &clean_crop)?;
        Ok::<_, aether_core::AvatarProcessError>((validated, processed))
    })
    .await
    .map_err(|err| format!("avatar task join error: {err}"))?
    .map_err(|err| err.to_string())?;

    let (main_bytes, main_ext) = if validated.is_animated {
        let crop_rect = compute_square_crop_rect(validated.width, validated.height, &clean_crop);
        match transcode_animated_avatar(
            &source_path,
            &profile_dir,
            crop_rect,
            clean_crop.pixel_art_mode,
        )
        .await
        {
            Some(transcoded) => (transcoded, "webp"),
            None => (validated.bytes, validated.format.extension()),
        }
    } else {
        (static_out.avatar_webp, "webp")
    };

    let profile_dir_write = profile_dir.clone();
    let home_for_face = home_dir.clone();
    let static_png_for_sync = static_out.avatar_static_png.clone();
    let is_animated = validated.is_animated;
    let paths = tokio::task::spawn_blocking(move || {
        let paths = write_profile_outputs_atomic(
            &profile_dir_write,
            &static_out.avatar_static_png,
            &static_out.avatar_thumb_webp,
            &main_bytes,
            main_ext,
            is_animated,
        )?;
        if sync_dot_face && let Some(home) = home_for_face.as_deref() {
            let _ = sync_dot_face_atomic(&profile_dir_write, home, &static_png_for_sync);
        }
        Ok::<_, aether_core::AvatarProcessError>(paths)
    })
    .await
    .map_err(|err| format!("avatar write join error: {err}"))?
    .map_err(|err| err.to_string())?;

    if sync_dot_face {
        best_effort_accounts_service_set_icon(&paths.avatar_static_path).await;
    }

    Ok(paths)
}

pub async fn sync_dot_face_preference(
    profile_dir: PathBuf,
    home_dir: Option<PathBuf>,
    avatar_static_path: Option<String>,
    enabled: bool,
) {
    let static_path_for_dbus = avatar_static_path.as_deref().map(PathBuf::from);
    let _ = tokio::task::spawn_blocking(move || {
        let Some(home) = home_dir.as_deref() else {
            return;
        };
        if enabled {
            if let Some(static_path) = avatar_static_path.as_deref()
                && let Ok(bytes) = fs::read(static_path)
            {
                let _ = sync_dot_face_atomic(&profile_dir, home, &bytes);
            }
        } else {
            let marker = profile_dir.join(".face.managed.blake3");
            if let Ok(expected) = fs::read_to_string(&marker) {
                let face = home.join(".face");
                if let Ok(meta) = fs::symlink_metadata(&face)
                    && meta.file_type().is_file()
                    && let Ok(bytes) = fs::read(&face)
                    && aether_core::ContentHash::from_bytes(&bytes).as_str() == expected.trim()
                {
                    let _ = fs::remove_file(&face);
                }
                let _ = fs::remove_file(&marker);
            }
        }
    })
    .await;

    if enabled && let Some(icon_path) = static_path_for_dbus {
        best_effort_accounts_service_set_icon(&icon_path).await;
    }
}

pub async fn clear_avatar_files(
    profile_dir: PathBuf,
    home_dir: Option<PathBuf>,
) -> Result<(), String> {
    tokio::task::spawn_blocking(move || {
        clear_managed_avatar_files(&profile_dir, home_dir.as_deref())
    })
    .await
    .map_err(|err| format!("clear avatar join error: {err}"))?
    .map_err(|err| err.to_string())
}

#[must_use]
pub fn resolve_chage_binary_with(
    fixed_candidates: &[PathBuf],
    path_dirs: &[PathBuf],
) -> Option<PathBuf> {
    for candidate in fixed_candidates {
        if is_executable_file(candidate) {
            return Some(candidate.clone());
        }
    }
    for dir in path_dirs {
        let candidate = dir.join("chage");
        if is_executable_file(&candidate) {
            return Some(candidate);
        }
    }
    None
}

#[must_use]
pub fn resolve_chage_binary() -> Option<PathBuf> {
    let fixed: Vec<PathBuf> = CHAGE_CANDIDATES.iter().map(PathBuf::from).collect();
    let path_dirs: Vec<PathBuf> = env::var("PATH")
        .ok()
        .map(|v| env::split_paths(&v).collect())
        .unwrap_or_default();
    resolve_chage_binary_with(&fixed, &path_dirs)
}

#[must_use]
pub fn parse_chage_last_password_change(stdout: &str) -> Option<String> {
    for line in stdout.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("Last password change") {
            let trimmed = value.trim();
            if trimmed.is_empty()
                || trimmed.eq_ignore_ascii_case("never")
                || trimmed.to_ascii_lowercase().contains("must be changed")
            {
                return None;
            }
            return Some(trimmed.to_owned());
        }
    }
    None
}

pub async fn query_last_password_changed_display(username: &str) -> Option<String> {
    let bin = resolve_chage_binary()?;
    let mut cmd = Command::new(bin);
    cmd.arg("-l")
        .arg(username)
        .env("LC_ALL", "C")
        .env("LANG", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let output = timeout(CHAGE_TIMEOUT, cmd.output()).await.ok()?.ok()?;
    if !output.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_chage_last_password_change(&stdout)
}

async fn transcode_animated_avatar(
    source_path: &Path,
    profile_dir: &Path,
    crop_rect: (u32, u32, u32),
    pixel_art_mode: bool,
) -> Option<Vec<u8>> {
    let (_, binary) = resolve_imagemagick_binary()?;
    let _ = fs::create_dir_all(profile_dir);
    let tmp_out = profile_dir.join(format!(".avatar_anim.tmp.{}.webp", std::process::id()));
    let (crop_x, crop_y, crop_side) = crop_rect;
    let crop_arg = format!("{crop_side}x{crop_side}+{crop_x}+{crop_y}");
    let resize_arg = format!("{AVATAR_ANIMATED_MAX_SIDE}x{AVATAR_ANIMATED_MAX_SIDE}>");

    let mut cmd = Command::new(binary);
    cmd.arg(source_path)
        .arg("-coalesce")
        .arg("-crop")
        .arg(&crop_arg)
        .arg("+repage");
    if pixel_art_mode {
        cmd.arg("-filter").arg("Point");
    }
    cmd.arg("-resize")
        .arg(&resize_arg)
        .arg("-strip")
        .arg("-loop")
        .arg("0")
        .arg("-define")
        .arg("webp:lossless=false")
        .arg("-quality")
        .arg("82")
        .arg(&tmp_out)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);

    let status = timeout(IMAGEMAGICK_TIMEOUT, cmd.status())
        .await
        .ok()?
        .ok()?;
    let bytes = if status.success() {
        fs::read(&tmp_out).ok()
    } else {
        None
    };
    let _ = fs::remove_file(&tmp_out);
    let data = bytes?;
    if detect_avatar_magic(&data) == Some(AvatarFormat::Webp)
        && data.len() as u64 <= aether_core::MAX_AVATAR_FILE_BYTES
    {
        Some(data)
    } else {
        None
    }
}

async fn best_effort_accounts_service_set_icon(icon_path: &Path) {
    let icon_str = icon_path.to_string_lossy().into_owned();
    let uid = rustix::process::getuid().as_raw();
    let user_obj_path = format!("/org/freedesktop/Accounts/User{uid}");
    let _ = timeout(ACCOUNTS_DBUS_TIMEOUT, async move {
        let conn = zbus::Connection::system().await.ok()?;
        let proxy = zbus::Proxy::new(
            &conn,
            "org.freedesktop.Accounts",
            user_obj_path.as_str(),
            "org.freedesktop.Accounts.User",
        )
        .await
        .ok()?;
        let _: () = proxy.call("SetIconFile", &(icon_str.as_str())).await.ok()?;
        Some(())
    })
    .await;
}

fn is_executable_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|meta| meta.is_file() && (meta.permissions().mode() & 0o111) != 0)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chage_output_and_handles_never() {
        let normal =
            "Last password change\t\t\t\t\t: Nov 14, 2026\nPassword expires\t\t\t\t\t: never\n";
        assert_eq!(
            parse_chage_last_password_change(normal),
            Some("Nov 14, 2026".to_owned())
        );
        let never = "Last password change\t\t\t\t\t: never\n";
        assert_eq!(parse_chage_last_password_change(never), None);
    }

    #[test]
    fn parses_gecos_display_name_from_etc_passwd_snippet() {
        let sample = "root:x:0:0:root:/root:/bin/bash\nalice:x:1000:1000:Alice Rivera,Room 1,,:/home/alice:/bin/zsh\n";
        assert_eq!(
            parse_gecos_display_name(sample, "alice"),
            Some("Alice Rivera".to_owned())
        );
        assert_eq!(parse_gecos_display_name(sample, "bob"), None);
    }
}
