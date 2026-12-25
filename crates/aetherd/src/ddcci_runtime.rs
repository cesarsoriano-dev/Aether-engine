use std::process::Stdio;
use std::time::Duration;

use aether_core::{parse_ddcutil_brightness, parse_ddcutil_detect_brief, validate_ddc_brightness};
use aether_protocol::DdcBrightnessState;
use tokio::process::Command;
use tokio::time::timeout;

const DDC_DETECT_TIMEOUT: Duration = Duration::from_secs(5);
const DDC_VCP_TIMEOUT: Duration = Duration::from_secs(3);

async fn run_ddcutil(args: &[String], limit: Duration) -> Result<String, String> {
    let mut cmd = Command::new("ddcutil");
    cmd.args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let output = timeout(limit, cmd.output())
        .await
        .map_err(|_| "ddcutil_timeout".to_owned())?
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "ddcutil_not_found".to_owned()
            } else {
                e.to_string()
            }
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();
        return Err(if stderr.is_empty() {
            "ddcutil_failed".to_owned()
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub(crate) async fn detect_ddc_displays() -> DdcBrightnessState {
    let args = vec!["detect".to_owned(), "--brief".to_owned()];
    let raw = match run_ddcutil(&args, DDC_DETECT_TIMEOUT).await {
        Ok(out) => out,
        Err(err) if err == "ddcutil_not_found" => {
            return DdcBrightnessState {
                available: false,
                displays: Vec::new(),
                error: Some(err),
            };
        }
        Err(err) => {
            return DdcBrightnessState {
                available: true,
                displays: Vec::new(),
                error: Some(err),
            };
        }
    };

    let mut displays = parse_ddcutil_detect_brief(&raw);
    for display in &mut displays {
        let get_args = vec![
            "--display".to_owned(),
            display.display_index.to_string(),
            "getvcp".to_owned(),
            "10".to_owned(),
            "--terse".to_owned(),
        ];
        if let Ok(vcp_out) = run_ddcutil(&get_args, DDC_VCP_TIMEOUT).await {
            display.brightness = parse_ddcutil_brightness(&vcp_out);
        }
    }
    DdcBrightnessState {
        available: true,
        displays,
        error: None,
    }
}

pub(crate) async fn set_ddc_brightness(display_index: u16, percent: u8) -> Result<u8, String> {
    if display_index == 0 {
        return Err("invalid_display_index".to_owned());
    }
    let validated = validate_ddc_brightness(percent).map_err(str::to_owned)?;
    let args = vec![
        "--display".to_owned(),
        display_index.to_string(),
        "setvcp".to_owned(),
        "10".to_owned(),
        validated.to_string(),
    ];
    let _ = run_ddcutil(&args, DDC_VCP_TIMEOUT).await?;
    Ok(validated)
}
