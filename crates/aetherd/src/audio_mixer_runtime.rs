use std::env;
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use aether_core::{
    AudioMixerError, RNNOISE_SOURCE_NAME, clamp_bar_volume_percent, clamp_volume_percent,
    default_ladspa_search_dirs, find_rnnoise_ladspa_plugin, parse_pactl_default_mute,
    parse_pactl_default_volume, parse_pactl_devices_json, parse_pactl_sink_inputs_json,
    render_rnnoise_filter_chain_conf, truncate_audio_mixer_for_ipc, validate_audio_node_name,
    write_atomic,
};
use aether_protocol::{AudioDeviceKind, AudioMixerState, RnnoiseState};
use tokio::process::Command;

const AUDIO_CMD_TIMEOUT: Duration = Duration::from_secs(4);
pub const AUDIO_SUBSCRIBE_DEBOUNCE: Duration = Duration::from_millis(120);

async fn run_pactl_capture(args: &[&str]) -> Result<(bool, String, String), AudioMixerError> {
    let mut cmd = Command::new("pactl");
    cmd.args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let output = tokio::time::timeout(AUDIO_CMD_TIMEOUT, cmd.output())
        .await
        .map_err(|_| AudioMixerError::Timeout("pactl timed out".to_owned()))?
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                AudioMixerError::Unavailable("pactl is not installed".to_owned())
            } else {
                AudioMixerError::CommandFailed(format!("pactl failed: {err}"))
            }
        })?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

fn check_pactl_error(
    ok: bool,
    stdout: &str,
    stderr: &str,
    fallback: &str,
) -> Result<(), AudioMixerError> {
    if ok {
        return Ok(());
    }
    let msg = if stderr.trim().is_empty() {
        stdout.trim()
    } else {
        stderr.trim()
    };
    Err(AudioMixerError::CommandFailed(if msg.is_empty() {
        fallback.to_owned()
    } else {
        msg.chars().take(200).collect()
    }))
}

#[must_use]
pub fn detect_rnnoise_state(rnnoise_running: bool, source_present: bool) -> RnnoiseState {
    let ladspa_env = env::var("LADSPA_PATH").ok();
    let dirs = default_ladspa_search_dirs(ladspa_env.as_deref());
    if find_rnnoise_ladspa_plugin(&dirs).is_none() {
        return RnnoiseState {
            available: false,
            active: false,
            source_name: None,
            reason: Some("noise-suppression-for-voice (librnnoise_ladspa.so)".to_owned()),
        };
    }
    let active = rnnoise_running || source_present;
    RnnoiseState {
        available: true,
        active,
        source_name: active.then(|| RNNOISE_SOURCE_NAME.to_owned()),
        reason: None,
    }
}

pub async fn query_audio_mixer_state(rnnoise_running: bool) -> AudioMixerState {
    let default_sink = run_pactl_capture(&["get-default-sink"])
        .await
        .ok()
        .filter(|(ok, _, _)| *ok)
        .map(|(_, out, _)| out.trim().to_owned());
    let default_source = run_pactl_capture(&["get-default-source"])
        .await
        .ok()
        .filter(|(ok, _, _)| *ok)
        .map(|(_, out, _)| out.trim().to_owned());

    let sinks_res = run_pactl_capture(&["-f", "json", "list", "sinks"]).await;
    let sinks_json = match sinks_res {
        Ok((true, out, _)) => out,
        Ok((false, out, err)) => {
            return AudioMixerState {
                available: false,
                rnnoise: detect_rnnoise_state(rnnoise_running, false),
                error: Some(if err.trim().is_empty() { out } else { err }),
                ..AudioMixerState::default()
            };
        }
        Err(err) => {
            return AudioMixerState {
                available: false,
                rnnoise: detect_rnnoise_state(rnnoise_running, false),
                error: Some(err.to_string()),
                ..AudioMixerState::default()
            };
        }
    };

    let sources_json = run_pactl_capture(&["-f", "json", "list", "sources"])
        .await
        .ok()
        .filter(|(ok, _, _)| *ok)
        .map(|(_, out, _)| out)
        .unwrap_or_default();
    let streams_json = run_pactl_capture(&["-f", "json", "list", "sink-inputs"])
        .await
        .ok()
        .filter(|(ok, _, _)| *ok)
        .map(|(_, out, _)| out)
        .unwrap_or_default();

    let sinks =
        parse_pactl_devices_json(&sinks_json, AudioDeviceKind::Sink, default_sink.as_deref());
    let sources = parse_pactl_devices_json(
        &sources_json,
        AudioDeviceKind::Source,
        default_source.as_deref(),
    );
    let streams = parse_pactl_sink_inputs_json(&streams_json);
    let rnnoise_source_present = sources.iter().any(|s| s.name == RNNOISE_SOURCE_NAME);

    let mut state = AudioMixerState {
        available: true,
        sinks,
        sources,
        streams,
        rnnoise: detect_rnnoise_state(rnnoise_running, rnnoise_source_present),
        error: None,
    };
    truncate_audio_mixer_for_ipc(&mut state);
    state
}

pub async fn set_audio_device_volume(
    kind: AudioDeviceKind,
    id: u32,
    percent: u8,
) -> Result<(), AudioMixerError> {
    let verb = match kind {
        AudioDeviceKind::Sink => "set-sink-volume",
        AudioDeviceKind::Source => "set-source-volume",
    };
    let id_str = id.to_string();
    let pct_str = format!("{}%", clamp_volume_percent(percent));
    let (ok, stdout, stderr) = run_pactl_capture(&[verb, &id_str, &pct_str]).await?;
    check_pactl_error(ok, &stdout, &stderr, "failed to set device volume")
}

pub async fn set_audio_device_mute(
    kind: AudioDeviceKind,
    id: u32,
    muted: bool,
) -> Result<(), AudioMixerError> {
    let verb = match kind {
        AudioDeviceKind::Sink => "set-sink-mute",
        AudioDeviceKind::Source => "set-source-mute",
    };
    let id_str = id.to_string();
    let flag = if muted { "1" } else { "0" };
    let (ok, stdout, stderr) = run_pactl_capture(&[verb, &id_str, flag]).await?;
    check_pactl_error(ok, &stdout, &stderr, "failed to toggle device mute")
}

pub async fn set_default_audio_device(
    kind: AudioDeviceKind,
    raw_name: &str,
) -> Result<(), AudioMixerError> {
    let name = validate_audio_node_name(raw_name)?;
    let verb = match kind {
        AudioDeviceKind::Sink => "set-default-sink",
        AudioDeviceKind::Source => "set-default-source",
    };
    let (ok, stdout, stderr) = run_pactl_capture(&[verb, &name]).await?;
    check_pactl_error(ok, &stdout, &stderr, "failed to set default audio device")
}

pub async fn set_stream_volume(id: u32, percent: u8) -> Result<(), AudioMixerError> {
    let id_str = id.to_string();
    let pct_str = format!("{}%", clamp_volume_percent(percent));
    let (ok, stdout, stderr) =
        run_pactl_capture(&["set-sink-input-volume", &id_str, &pct_str]).await?;
    check_pactl_error(ok, &stdout, &stderr, "failed to set stream volume")
}

pub async fn set_stream_mute(id: u32, muted: bool) -> Result<(), AudioMixerError> {
    let id_str = id.to_string();
    let flag = if muted { "1" } else { "0" };
    let (ok, stdout, stderr) = run_pactl_capture(&["set-sink-input-mute", &id_str, flag]).await?;
    check_pactl_error(ok, &stdout, &stderr, "failed to toggle stream mute")
}

pub async fn move_stream_to_sink(
    stream_id: u32,
    raw_sink_name: &str,
) -> Result<(), AudioMixerError> {
    let sink_name = validate_audio_node_name(raw_sink_name)?;
    let id_str = stream_id.to_string();
    let (ok, stdout, stderr) = run_pactl_capture(&["move-sink-input", &id_str, &sink_name]).await?;
    check_pactl_error(ok, &stdout, &stderr, "failed to move stream to sink")
}

async fn run_wpctl_capture(args: &[&str]) -> Result<(bool, String, String), AudioMixerError> {
    let mut cmd = Command::new("wpctl");
    cmd.args(args)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let output = tokio::time::timeout(AUDIO_CMD_TIMEOUT, cmd.output())
        .await
        .map_err(|_| AudioMixerError::Timeout("wpctl timed out".to_owned()))?
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                AudioMixerError::Unavailable("wpctl is not installed".to_owned())
            } else {
                AudioMixerError::CommandFailed(format!("wpctl failed: {err}"))
            }
        })?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    ))
}

fn parse_wpctl_volume_mute(output: &str) -> Option<(u8, bool)> {
    let muted = output.contains("[MUTED]");
    let val = output
        .split_whitespace()
        .nth(1)
        .and_then(|tok| tok.parse::<f32>().ok())?;
    let pct = (val * 100.0).round().clamp(0.0, 150.0) as u8;
    Some((pct, muted))
}

pub async fn query_default_sink_volume_mute() -> Result<(u8, bool), AudioMixerError> {
    match run_pactl_capture(&["get-sink-volume", "@DEFAULT_SINK@"]).await {
        Ok((vol_ok, vol_out, vol_err)) => {
            check_pactl_error(vol_ok, &vol_out, &vol_err, "failed to read default volume")?;
            let (mute_ok, mute_out, mute_err) =
                run_pactl_capture(&["get-sink-mute", "@DEFAULT_SINK@"]).await?;
            check_pactl_error(mute_ok, &mute_out, &mute_err, "failed to read default mute")?;
            let vol = parse_pactl_default_volume(&vol_out).unwrap_or(0);
            let muted = parse_pactl_default_mute(&mute_out).unwrap_or(false);
            Ok((vol, muted))
        }
        Err(AudioMixerError::Unavailable(_)) => {
            let (ok, out, err) = run_wpctl_capture(&["get-volume", "@DEFAULT_AUDIO_SINK@"]).await?;
            check_pactl_error(ok, &out, &err, "failed to read default volume")?;
            Ok(parse_wpctl_volume_mute(&out).unwrap_or((0, false)))
        }
        Err(err) => Err(err),
    }
}

pub async fn set_default_sink_volume_percent(percent: u8) -> Result<(), AudioMixerError> {
    let clamped = clamp_bar_volume_percent(percent);
    let pct_str = format!("{clamped}%");
    match run_pactl_capture(&["set-sink-volume", "@DEFAULT_SINK@", &pct_str]).await {
        Ok((ok, stdout, stderr)) => {
            check_pactl_error(ok, &stdout, &stderr, "failed to set default volume")
        }
        Err(AudioMixerError::Unavailable(_)) => {
            let (ok, stdout, stderr) =
                run_wpctl_capture(&["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", &pct_str])
                    .await?;
            check_pactl_error(ok, &stdout, &stderr, "failed to set default volume")
        }
        Err(err) => Err(err),
    }
}

pub async fn toggle_default_sink_mute() -> Result<(), AudioMixerError> {
    match run_pactl_capture(&["set-sink-mute", "@DEFAULT_SINK@", "toggle"]).await {
        Ok((ok, stdout, stderr)) => {
            check_pactl_error(ok, &stdout, &stderr, "failed to toggle default mute")
        }
        Err(AudioMixerError::Unavailable(_)) => {
            let (ok, stdout, stderr) =
                run_wpctl_capture(&["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]).await?;
            check_pactl_error(ok, &stdout, &stderr, "failed to toggle default mute")
        }
        Err(err) => Err(err),
    }
}

pub fn spawn_pactl_subscribe() -> Result<tokio::process::Child, AudioMixerError> {
    Command::new("pactl")
        .arg("subscribe")
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                AudioMixerError::Unavailable("pactl is not installed".to_owned())
            } else {
                AudioMixerError::CommandFailed(format!("failed to start pactl subscribe: {err}"))
            }
        })
}

pub fn spawn_rnnoise_filter_chain() -> Result<tokio::process::Child, AudioMixerError> {
    let ladspa_env = env::var("LADSPA_PATH").ok();
    let dirs = default_ladspa_search_dirs(ladspa_env.as_deref());
    let Some(plugin_path) = find_rnnoise_ladspa_plugin(&dirs) else {
        return Err(AudioMixerError::Unavailable(
            "noise-suppression-for-voice (librnnoise_ladspa.so) is not installed".to_owned(),
        ));
    };
    let runtime_dir = env::var("XDG_RUNTIME_DIR")
        .ok()
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| AudioMixerError::Unavailable("XDG_RUNTIME_DIR is not set".to_owned()))?;
    let conf_path = runtime_dir.join("aether").join("rnnoise-filter-chain.conf");
    let rendered = render_rnnoise_filter_chain_conf(&plugin_path);
    write_atomic(&conf_path, rendered.as_bytes()).map_err(|err| {
        AudioMixerError::CommandFailed(format!("failed to write RNNoise config: {err}"))
    })?;
    Command::new("pipewire")
        .args(["-c", &conf_path.to_string_lossy()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                AudioMixerError::Unavailable("pipewire is not installed".to_owned())
            } else {
                AudioMixerError::CommandFailed(format!(
                    "failed to start RNNoise filter-chain: {err}"
                ))
            }
        })
}
