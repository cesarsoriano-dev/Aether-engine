//! Native Screenshot Studio CLI dispatch (`aetherctl screenshot full | region`).
//! Zero external `slurp` or `satty` dependencies — triggers `aetherd`'s frozen capture + QML studio.

use std::path::Path;

use aether_protocol::{IpcCommand, IpcRequest, ScreenshotCaptureMode};

use crate::client::{CliError, send_ipc_request};

/// Explicit screenshot capture target (zero bare `bool` flags).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenshotMode {
    Full,
    Region,
}

impl ScreenshotMode {
    /// Converts CLI target into the protocol [`ScreenshotCaptureMode`].
    #[must_use]
    pub const fn into_capture_mode(self) -> ScreenshotCaptureMode {
        match self {
            Self::Full => ScreenshotCaptureMode::FullScreenPreview,
            Self::Region => ScreenshotCaptureMode::RegionEditor,
        }
    }
}

/// Sends `StartScreenshotSession` to `aetherd` and prints the NDJSON event response.
pub async fn run_screenshot(socket_path: &Path, mode: ScreenshotMode) -> Result<(), CliError> {
    let request = IpcRequest::new(IpcCommand::StartScreenshotSession {
        mode: mode.into_capture_mode(),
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
}
