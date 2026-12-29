use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use aether_core::{blake3_bytes_hex, write_atomic};
use aether_protocol::{ClipboardPinItem, MAX_IPC_FRAME_BYTES, UiLanguage};
use serde_json::{Value, json};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use zeroize::Zeroizing;

use crate::screenshot_runtime::{copy_text_to_clipboard, resolve_tesseract_lang};

pub const DEFAULT_SECRET_EXPIRY_SECS: u32 = 30;
pub const MIN_SECRET_EXPIRY_SECS: u32 = 5;
pub const MAX_SECRET_EXPIRY_SECS: u32 = 300;
pub const MAX_CLIPBOARD_PINS: usize = 50;
pub const MAX_PIN_TEXT_BYTES: usize = 16 * 1024;
pub const MAX_PIN_LABEL_CHARS: usize = 64;
const PINS_FILE_MODE: u32 = 0o600;
const OCR_TIMEOUT: Duration = Duration::from_secs(15);
const CMD_TIMEOUT: Duration = Duration::from_secs(6);
const MAX_CLIPHIST_IMAGE_BYTES: usize = 20 * 1024 * 1024;

#[derive(Debug, Clone)]
struct ClipboardPinsStoreFile {
    schema_version: u32,
    next_id: u64,
    pins: Vec<ClipboardPinItem>,
}

impl Default for ClipboardPinsStoreFile {
    fn default() -> Self {
        Self {
            schema_version: 1,
            next_id: 1,
            pins: Vec::new(),
        }
    }
}

#[must_use]
pub fn resolve_clipboard_pins_path(state_generated_dir: &Path) -> PathBuf {
    state_generated_dir
        .parent()
        .unwrap_or(state_generated_dir)
        .join("clipboard_pins.json")
}

#[must_use]
pub fn clamp_secret_expiry_secs(seconds: u32) -> u32 {
    if seconds == 0 {
        DEFAULT_SECRET_EXPIRY_SECS
    } else {
        seconds.clamp(MIN_SECRET_EXPIRY_SECS, MAX_SECRET_EXPIRY_SECS)
    }
}

pub fn validate_cliphist_id(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 20 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return Err("invalid cliphist entry id".to_owned());
    }
    Ok(trimmed.to_owned())
}

#[must_use]
pub fn has_password_manager_hint(mime_types_output: &str) -> bool {
    mime_types_output
        .lines()
        .map(|line| line.trim().to_ascii_lowercase())
        .any(|line| line == "x-kde-passwordmanagerhint")
}

fn load_store(path: &Path) -> ClipboardPinsStoreFile {
    let Ok(raw) = fs::read_to_string(path) else {
        return ClipboardPinsStoreFile::default();
    };
    let Ok(value) = serde_json::from_str::<Value>(&raw) else {
        return ClipboardPinsStoreFile::default();
    };
    let schema_version = value
        .get("schema_version")
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .filter(|&v| v > 0)
        .unwrap_or(1);
    let mut next_id = value
        .get("next_id")
        .and_then(Value::as_u64)
        .filter(|&v| v > 0)
        .unwrap_or(1);
    let pins = value
        .get("pins")
        .cloned()
        .and_then(|v| serde_json::from_value::<Vec<ClipboardPinItem>>(v).ok())
        .unwrap_or_default();
    let max_seen = pins.iter().map(|p| p.id).max().unwrap_or(0);
    if next_id <= max_seen {
        next_id = max_seen.saturating_add(1);
    }
    ClipboardPinsStoreFile {
        schema_version,
        next_id,
        pins,
    }
}

fn save_store(path: &Path, store: &ClipboardPinsStoreFile) -> Result<(), String> {
    let payload = json!({
        "schema_version": store.schema_version,
        "next_id": store.next_id,
        "pins": store.pins,
    });
    let encoded = serde_json::to_vec_pretty(&payload)
        .map_err(|err| format!("failed to serialize clipboard pins: {err}"))?;
    write_atomic(path, &encoded).map_err(|err| format!("failed to save clipboard pins: {err}"))?;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(PINS_FILE_MODE));
    Ok(())
}

#[must_use]
pub fn list_pins(path: &Path) -> Vec<ClipboardPinItem> {
    truncate_pins_for_ipc(load_store(path).pins)
}

pub fn add_pin(
    path: &Path,
    raw_text: &str,
    label: Option<&str>,
) -> Result<Vec<ClipboardPinItem>, String> {
    if raw_text.trim().is_empty() {
        return Err("cannot pin empty text".to_owned());
    }
    if raw_text.len() > MAX_PIN_TEXT_BYTES {
        return Err("pinned text exceeds 16 KiB limit".to_owned());
    }
    let mut store = load_store(path);
    if store.pins.iter().any(|item| item.content == raw_text) {
        return Ok(truncate_pins_for_ipc(store.pins));
    }
    let clean_label = label
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(MAX_PIN_LABEL_CHARS).collect::<String>());
    let created_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let id = store.next_id;
    store.next_id = store.next_id.saturating_add(1);
    store.pins.insert(
        0,
        ClipboardPinItem {
            id,
            content: raw_text.to_owned(),
            label: clean_label,
            created_unix,
        },
    );
    store.pins.truncate(MAX_CLIPBOARD_PINS);
    save_store(path, &store)?;
    Ok(truncate_pins_for_ipc(store.pins))
}

pub fn remove_pin(path: &Path, id: u64) -> Result<Vec<ClipboardPinItem>, String> {
    let mut store = load_store(path);
    let before = store.pins.len();
    store.pins.retain(|item| item.id != id);
    if store.pins.len() != before {
        save_store(path, &store)?;
    }
    Ok(truncate_pins_for_ipc(store.pins))
}

#[must_use]
pub fn find_pin_content(path: &Path, id: u64) -> Option<String> {
    load_store(path)
        .pins
        .into_iter()
        .find(|item| item.id == id)
        .map(|item| item.content)
}

#[must_use]
pub fn truncate_pins_for_ipc(mut pins: Vec<ClipboardPinItem>) -> Vec<ClipboardPinItem> {
    pins.truncate(MAX_CLIPBOARD_PINS);
    let budget = MAX_IPC_FRAME_BYTES.saturating_sub(2048);
    while !pins.is_empty() {
        let Ok(encoded) = serde_json::to_vec(&pins) else {
            break;
        };
        if encoded.len() <= budget {
            break;
        }
        let _ = pins.pop();
    }
    pins
}

pub async fn decode_cliphist_bytes(cliphist_id: &str) -> Result<Vec<u8>, String> {
    let safe_id = validate_cliphist_id(cliphist_id)?;
    let fut = Command::new("cliphist")
        .args(["decode", &safe_id])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    let output = tokio::time::timeout(CMD_TIMEOUT, fut)
        .await
        .map_err(|_| "cliphist decode timed out".to_owned())?
        .map_err(|err| format!("failed to run cliphist: {err}"))?;
    if !output.status.success() {
        return Err("cliphist entry not found".to_owned());
    }
    if output.stdout.len() > MAX_CLIPHIST_IMAGE_BYTES {
        return Err("cliphist entry exceeds 20 MiB limit".to_owned());
    }
    Ok(output.stdout)
}

pub async fn read_clipboard_hash() -> Option<String> {
    let kind = crate::display_backend::detect_display_backend_from_env()
        .unwrap_or(crate::display_backend::DisplayBackendKind::Wayland);
    let bytes = if kind == crate::display_backend::DisplayBackendKind::X11 {
        let backend = crate::display_backend::build_display_backend(kind);
        let plan = backend.plan_clipboard_paste("UTF8_STRING").ok()?;
        crate::display_backend::execute_command_plan(&plan, CMD_TIMEOUT)
            .await
            .ok()?
    } else {
        let fut = Command::new("wl-paste")
            .arg("--no-newline")
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output();
        let output = tokio::time::timeout(CMD_TIMEOUT, fut).await.ok()?.ok()?;
        if !output.status.success() {
            return None;
        }
        output.stdout
    };
    if bytes.is_empty() {
        return None;
    }
    let secret = Zeroizing::new(bytes);
    Some(blake3_bytes_hex(secret.as_slice()))
}

pub async fn clear_wayland_clipboard() -> bool {
    let kind = crate::display_backend::detect_display_backend_from_env()
        .unwrap_or(crate::display_backend::DisplayBackendKind::Wayland);
    if kind == crate::display_backend::DisplayBackendKind::X11 {
        let backend = crate::display_backend::build_display_backend(kind);
        let Ok(plan) = backend.plan_clipboard_copy("UTF8_STRING") else {
            return false;
        };
        return crate::display_backend::execute_command_plan_with_stdin(&plan, b"", CMD_TIMEOUT)
            .await
            .is_ok();
    }
    let fut = Command::new("wl-copy")
        .arg("--clear")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .status();
    tokio::time::timeout(CMD_TIMEOUT, fut)
        .await
        .ok()
        .and_then(Result::ok)
        .is_some_and(|status| status.success())
}

pub async fn run_cliphist_image_ocr(
    cliphist_id: &str,
    ui_lang: UiLanguage,
) -> Result<String, String> {
    let bytes = decode_cliphist_bytes(cliphist_id).await?;
    if bytes.is_empty() {
        return Err("empty clipboard image".to_owned());
    }
    let lang = resolve_tesseract_lang(ui_lang).await;
    let mut child = Command::new("tesseract")
        .args(["stdin", "stdout", "-l", &lang])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "tesseract not available".to_owned())?;

    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(&bytes).await;
        let _ = stdin.shutdown().await;
    }

    let output = tokio::time::timeout(OCR_TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| "OCR timed out".to_owned())?
        .map_err(|err| format!("OCR failed: {err}"))?;

    if !output.status.success() {
        return Err("tesseract failed to recognize image".to_owned());
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if text.is_empty() {
        return Err("no text detected in image".to_owned());
    }
    let _ = copy_text_to_clipboard(&text).await;
    let capped: String = text.chars().take(4096).collect();
    Ok(capped)
}

#[must_use]
pub fn hashes_match_for_expiry(captured_hash: Option<&str>, current_hash: Option<&str>) -> bool {
    match (captured_hash, current_hash) {
        (Some(expected), Some(actual)) => expected == actual,
        (None, _) => true,
        (Some(_), None) => false,
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    #[test]
    fn clipboard_pins_persist_atomically_and_enforce_limit()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let path = dir.path().join("clipboard_pins.json");

        let pins = add_pin(&path, "cargo nextest run", Some("Tests"))?;
        assert_eq!(pins.len(), 1);
        assert_eq!(pins[0].content, "cargo nextest run");
        assert_eq!(pins[0].label.as_deref(), Some("Tests"));

        let dedup = add_pin(&path, "cargo nextest run", None)?;
        assert_eq!(dedup.len(), 1);

        let reloaded = list_pins(&path);
        assert_eq!(reloaded.len(), 1);

        for i in 0..(MAX_CLIPBOARD_PINS + 5) {
            let _ = add_pin(&path, &format!("pin-entry-{i}"), None)?;
        }
        let capped = list_pins(&path);
        assert_eq!(capped.len(), MAX_CLIPBOARD_PINS);

        let first_id = capped[0].id;
        let after_rm = remove_pin(&path, first_id)?;
        assert_eq!(after_rm.len(), MAX_CLIPBOARD_PINS - 1);
        assert!(find_pin_content(&path, first_id).is_none());
        Ok(())
    }

    #[test]
    fn detects_password_manager_hint_mime_type() {
        assert!(has_password_manager_hint(
            "text/plain\nx-kde-passwordManagerHint\nUTF8_STRING\n"
        ));
        assert!(has_password_manager_hint("x-kde-passwordmanagerhint"));
        assert!(!has_password_manager_hint("text/plain\nimage/png\n"));
        assert!(!has_password_manager_hint(""));
    }

    #[test]
    fn validates_numeric_cliphist_id() {
        assert_eq!(validate_cliphist_id("42").as_deref(), Ok("42"));
        assert_eq!(validate_cliphist_id(" 109 ").as_deref(), Ok("109"));
        assert!(validate_cliphist_id("").is_err());
        assert!(validate_cliphist_id("42; rm -rf /").is_err());
        assert!(validate_cliphist_id("../12").is_err());
        assert!(validate_cliphist_id("abc").is_err());
    }

    #[test]
    fn secret_expiry_hash_matching_and_clamp() {
        assert_eq!(clamp_secret_expiry_secs(0), DEFAULT_SECRET_EXPIRY_SECS);
        assert_eq!(clamp_secret_expiry_secs(1), MIN_SECRET_EXPIRY_SECS);
        assert_eq!(clamp_secret_expiry_secs(999), MAX_SECRET_EXPIRY_SECS);
        assert!(hashes_match_for_expiry(Some("abc"), Some("abc")));
        assert!(!hashes_match_for_expiry(Some("abc"), Some("xyz")));
        assert!(!hashes_match_for_expiry(Some("abc"), None));
        assert!(hashes_match_for_expiry(None, Some("anything")));
    }
}
