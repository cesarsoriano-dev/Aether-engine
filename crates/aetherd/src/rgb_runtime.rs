use std::env;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use aether_core::{
    DEFAULT_LEDS_SYSFS_ROOT, OPENRGB_TIMEOUT_SECS, RgbSyncReport, apply_sysfs_rgb_color_in,
    build_openrgb_cli_args, parse_accent_hex_rgb,
};
use tokio::process::Command;
use tokio::time::timeout;
use tracing::debug;

fn binary_in_path(binary: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path_var).any(|dir| dir.join(binary).is_file())
}

pub async fn dispatch_theme_rgb_sync(accent_hex: &str) -> RgbSyncReport {
    let Some((r, g, b, hex_clean)) = parse_accent_hex_rgb(accent_hex) else {
        return RgbSyncReport {
            hex: String::new(),
            r: 0,
            g: 0,
            b: 0,
            sysfs_updated: 0,
            openrgb_invoked: false,
            openrgb_succeeded: false,
            degraded_reason: Some("invalid_accent_hex".to_owned()),
        };
    };

    let sysfs_updated =
        apply_sysfs_rgb_color_in(Path::new(DEFAULT_LEDS_SYSFS_ROOT), r, g, b, &hex_clean);

    if !binary_in_path("openrgb") {
        let degraded_reason = if sysfs_updated == 0 {
            Some("no_rgb_hardware_or_openrgb".to_owned())
        } else {
            None
        };
        return RgbSyncReport {
            hex: hex_clean,
            r,
            g,
            b,
            sysfs_updated,
            openrgb_invoked: false,
            openrgb_succeeded: false,
            degraded_reason,
        };
    }

    let args = build_openrgb_cli_args(&hex_clean);
    let mut cmd = Command::new("openrgb");
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);

    let (openrgb_succeeded, degraded_reason) = match cmd.spawn() {
        Ok(mut child) => {
            match timeout(Duration::from_secs(OPENRGB_TIMEOUT_SECS), child.wait()).await {
                Ok(Ok(status)) if status.success() => (true, None),
                Ok(Ok(_)) => (false, Some("openrgb_nonzero_exit".to_owned())),
                Ok(Err(_)) => (false, Some("openrgb_wait_failed".to_owned())),
                Err(_) => (false, Some("openrgb_timeout".to_owned())),
            }
        }
        Err(_) => (false, Some("openrgb_spawn_failed".to_owned())),
    };

    debug!(
        hex = %hex_clean,
        sysfs_updated,
        openrgb_succeeded,
        "dispatched event-driven hardware RGB sync"
    );

    RgbSyncReport {
        hex: hex_clean,
        r,
        g,
        b,
        sysfs_updated,
        openrgb_invoked: true,
        openrgb_succeeded,
        degraded_reason,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn degrades_cleanly_on_invalid_hex_without_panicking() {
        let report = dispatch_theme_rgb_sync("not-a-color").await;
        assert_eq!(report.sysfs_updated, 0);
        assert!(!report.openrgb_invoked);
        assert_eq!(
            report.degraded_reason.as_deref(),
            Some("invalid_accent_hex")
        );
    }
}
