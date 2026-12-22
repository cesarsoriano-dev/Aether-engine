use std::path::Path;

use aether_protocol::{IpcCommand, IpcRequest, MAX_SCREENSHOT_DELAY_SECS, ScreenshotCaptureMode};

use crate::client::{CliError, send_ipc_request};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenshotMode {
    Full,
    Region,
    Window,
    Last,
}

impl ScreenshotMode {
    #[must_use]
    pub const fn into_capture_mode(self) -> ScreenshotCaptureMode {
        match self {
            Self::Full => ScreenshotCaptureMode::FullScreenPreview,
            Self::Region => ScreenshotCaptureMode::RegionEditor,
            Self::Window => ScreenshotCaptureMode::ActiveWindow,
            Self::Last => ScreenshotCaptureMode::LastRegion,
        }
    }

    #[must_use]
    pub fn parse_token(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "full" | "screen" | "full_screen_preview" => Self::Full,
            "window" | "active_window" => Self::Window,
            "last" | "last_region" => Self::Last,
            _ => Self::Region,
        }
    }
}

pub async fn run_open_screenshot_bar(
    socket_path: &Path,
    mode: ScreenshotMode,
    delay_secs: u8,
) -> Result<(), CliError> {
    let request = IpcRequest::new(IpcCommand::OpenScreenshotBar {
        mode: mode.into_capture_mode(),
        delay_secs: delay_secs.min(MAX_SCREENSHOT_DELAY_SECS),
    });
    let reply = send_ipc_request(socket_path, &request).await?;
    let pretty =
        serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
    println!("{pretty}");
    Ok(())
}

pub async fn run_cancel_screenshot(socket_path: &Path) -> Result<(), CliError> {
    let request = IpcRequest::new(IpcCommand::CancelScreenshot { session_id: 0 });
    let reply = send_ipc_request(socket_path, &request).await?;
    let pretty =
        serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
    println!("{pretty}");
    Ok(())
}

pub fn run_check_screenshot_tools() {
    let path_var = std::env::var("PATH").unwrap_or_default();
    let has = |bin: &str| {
        std::env::split_paths(&path_var).any(|dir| {
            let p = dir.join(bin);
            p.is_file()
        })
    };
    let editors: Vec<&str> = ["satty", "swappy", "flameshot"]
        .into_iter()
        .filter(|b| has(b))
        .collect();
    let report = serde_json::json!({
        "grim": has("grim"),
        "slurp": has("slurp"),
        "wl_copy": has("wl-copy"),
        "wl_paste": has("wl-paste"),
        "satty": has("satty"),
        "swappy": has("swappy"),
        "flameshot": has("flameshot"),
        "tesseract": has("tesseract"),
        "gdbus": has("gdbus"),
        "hyprctl": has("hyprctl"),
        "niri": has("niri"),
        "preferred_editor": editors.first().copied(),
        "external_editors": editors,
    });
    if let Ok(pretty) = serde_json::to_string_pretty(&report) {
        println!("{pretty}");
    }
}

pub async fn run_screenshot(
    socket_path: &Path,
    mode: ScreenshotMode,
    delay_secs: u8,
) -> Result<(), CliError> {
    let request = IpcRequest::new(IpcCommand::StartScreenshotSession {
        mode: mode.into_capture_mode(),
        delay_secs: delay_secs.min(MAX_SCREENSHOT_DELAY_SECS),
    });
    let reply = send_ipc_request(socket_path, &request).await?;
    let pretty =
        serde_json::to_string_pretty(&reply).map_err(aether_protocol::ProtocolError::from)?;
    println!("{pretty}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_region_cli_mode_to_region_editor() {
        assert_eq!(
            ScreenshotMode::Region.into_capture_mode(),
            ScreenshotCaptureMode::RegionEditor
        );
    }

    #[test]
    fn maps_full_cli_mode_to_fullscreen_preview() {
        assert_eq!(
            ScreenshotMode::Full.into_capture_mode(),
            ScreenshotCaptureMode::FullScreenPreview
        );
    }

    #[test]
    fn maps_window_and_last_cli_modes() {
        assert_eq!(
            ScreenshotMode::Window.into_capture_mode(),
            ScreenshotCaptureMode::ActiveWindow
        );
        assert_eq!(
            ScreenshotMode::Last.into_capture_mode(),
            ScreenshotCaptureMode::LastRegion
        );
    }

    #[test]
    fn parses_screenshot_bar_mode_tokens() {
        assert_eq!(ScreenshotMode::parse_token("full"), ScreenshotMode::Full);
        assert_eq!(
            ScreenshotMode::parse_token("window"),
            ScreenshotMode::Window
        );
        assert_eq!(ScreenshotMode::parse_token("last"), ScreenshotMode::Last);
        assert_eq!(
            ScreenshotMode::parse_token("region"),
            ScreenshotMode::Region
        );
    }
}
