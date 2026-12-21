//! Volume/brightness OSD command execution and `wpctl`/`brightnessctl` output parsers.

use aether_protocol::{IpcCommand, IpcRequest, OsdKind};

use crate::cli::OsdCommand;
use crate::client::{CliError, send_ipc_request};
use crate::print_json;

fn format_wpctl_step(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('+') {
        return format!("{rest}+");
    }
    if let Some(rest) = trimmed.strip_prefix('-') {
        return format!("{rest}-");
    }
    trimmed.to_owned()
}

fn format_brightnessctl_step(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix('-') {
        return format!("{rest}-");
    }
    trimmed.to_owned()
}

fn parse_wpctl_volume(output: &str) -> (u8, bool) {
    let muted = output.contains("[MUTED]");
    let val = output
        .split_whitespace()
        .nth(1)
        .and_then(|tok| tok.parse::<f32>().ok())
        .unwrap_or(0.0);
    let pct = (val * 100.0).round().clamp(0.0, 100.0) as u8;
    (pct, muted)
}

fn parse_brightnessctl_m(output: &str) -> u8 {
    output
        .lines()
        .next()
        .and_then(|line| line.split(',').nth(3))
        .and_then(|field| field.trim_end_matches('%').parse::<u8>().ok())
        .unwrap_or(0)
        .min(100)
}

pub(crate) async fn execute_osd_command(
    socket_path: &std::path::Path,
    action: OsdCommand,
) -> Result<(), CliError> {
    let (kind, value, muted) = match action {
        OsdCommand::Volume { value } => {
            if value.eq_ignore_ascii_case("toggle") {
                let _ = tokio::process::Command::new("wpctl")
                    .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
                    .status()
                    .await;
            } else {
                let arg = format_wpctl_step(&value);
                let _ = tokio::process::Command::new("wpctl")
                    .args(["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", &arg])
                    .status()
                    .await;
            }
            let out = tokio::process::Command::new("wpctl")
                .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
                .output()
                .await
                .ok();
            let text = out
                .as_ref()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            let (pct, is_muted) = parse_wpctl_volume(&text);
            (OsdKind::Volume, pct, is_muted)
        }
        OsdCommand::Brightness { value } => {
            let arg = format_brightnessctl_step(&value);
            let _ = tokio::process::Command::new("brightnessctl")
                .args(["set", &arg])
                .stdout(std::process::Stdio::null())
                .status()
                .await;
            let out = tokio::process::Command::new("brightnessctl")
                .args(["-m"])
                .output()
                .await
                .ok();
            let text = out
                .as_ref()
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            (OsdKind::Brightness, parse_brightnessctl_m(&text), false)
        }
    };

    let reply = send_ipc_request(
        socket_path,
        &IpcRequest::new(IpcCommand::TriggerOsd { kind, value, muted }),
    )
    .await?;
    print_json(&reply)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::{Cli, Command};
    use clap::Parser;
    #[test]
    fn parses_osd_volume_and_parsers() {
        let parsed = Cli::try_parse_from(["aetherctl", "osd", "volume", "+5%"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Osd {
                    action: OsdCommand::Volume { ref value }
                },
                ..
            }) if value == "+5%"
        ));
        assert_eq!(parse_wpctl_volume("Volume: 0.65\n"), (65, false));
        assert_eq!(parse_wpctl_volume("Volume: 0.40 [MUTED]\n"), (40, true));
        assert_eq!(
            parse_brightnessctl_m("amdgpu_bl1,backlight,128,50%,255\n"),
            50
        );
    }
}
