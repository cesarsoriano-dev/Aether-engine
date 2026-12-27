use std::path::{Path, PathBuf};

use aether_protocol::{
    AudioAppStream, AudioDevice, AudioDeviceKind, AudioMixerState, IpcEvent, IpcEventPayload,
    MAX_IPC_FRAME_BYTES, encode_ndjson,
};
use serde_json::Value;
use thiserror::Error;

pub const MAX_AUDIO_VOLUME_PERCENT: u8 = 150;
pub const BAR_MAX_VOLUME_PERCENT: u8 = 100;
pub const BAR_VOLUME_STEP_PERCENT: i8 = 5;
pub const MAX_AUDIO_DEVICES: usize = 16;
pub const MAX_AUDIO_STREAMS: usize = 24;
pub const SAFE_AUDIO_IPC_BYTES: usize = MAX_IPC_FRAME_BYTES - 4096;
pub const RNNOISE_SOURCE_NAME: &str = "effect_output.rnnoise";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeIconBucket {
    Muted,
    Low,
    Medium,
    High,
}

#[must_use]
pub const fn classify_volume_bucket(volume_percent: u8, muted: bool) -> VolumeIconBucket {
    if muted || volume_percent == 0 {
        VolumeIconBucket::Muted
    } else if volume_percent <= 33 {
        VolumeIconBucket::Low
    } else if volume_percent <= 66 {
        VolumeIconBucket::Medium
    } else {
        VolumeIconBucket::High
    }
}

#[must_use]
pub const fn clamp_bar_volume_percent(percent: u8) -> u8 {
    if percent > BAR_MAX_VOLUME_PERCENT {
        BAR_MAX_VOLUME_PERCENT
    } else {
        percent
    }
}

#[must_use]
pub const fn apply_volume_step(current: u8, delta: i8) -> u8 {
    let next = (current as i16) + (delta as i16);
    if next <= 0 {
        0
    } else if next >= BAR_MAX_VOLUME_PERCENT as i16 {
        BAR_MAX_VOLUME_PERCENT
    } else {
        next as u8
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickAudioCommand {
    SetPercent(u8),
    StepPercent(i8),
    ToggleMute,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CoalescedQuickAudioBatch {
    pub set_percent: Option<u8>,
    pub step_percent: i16,
    pub toggle_mute: bool,
}

impl CoalescedQuickAudioBatch {
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.set_percent.is_none() && self.step_percent == 0 && !self.toggle_mute
    }

    pub fn push(&mut self, cmd: QuickAudioCommand) {
        match cmd {
            QuickAudioCommand::SetPercent(pct) => {
                self.set_percent = Some(clamp_bar_volume_percent(pct));
                self.step_percent = 0;
            }
            QuickAudioCommand::StepPercent(delta) => {
                if let Some(current_target) = self.set_percent {
                    self.set_percent = Some(apply_volume_step(current_target, delta));
                } else {
                    self.step_percent = self
                        .step_percent
                        .saturating_add(i16::from(delta))
                        .clamp(-100, 100);
                }
            }
            QuickAudioCommand::ToggleMute => {
                self.toggle_mute = !self.toggle_mute;
            }
        }
    }

    pub fn take(&mut self) -> Option<Self> {
        if self.is_empty() {
            return None;
        }
        let batch = *self;
        *self = Self::default();
        Some(batch)
    }
}

#[must_use]
pub fn parse_pactl_default_volume(output: &str) -> Option<u8> {
    let mut total: u64 = 0;
    let mut count: u64 = 0;
    for token in output.split_whitespace() {
        if let Some(raw) = token.strip_suffix('%')
            && !raw.is_empty()
            && raw.bytes().all(|b| b.is_ascii_digit())
            && let Ok(val) = raw.parse::<u64>()
        {
            total = total.saturating_add(val);
            count = count.saturating_add(1);
        }
    }
    if count == 0 {
        return None;
    }
    let avg = total / count;
    Some(clamp_volume_percent(
        u8::try_from(avg.min(u64::from(u8::MAX))).unwrap_or(100),
    ))
}

#[must_use]
pub fn parse_pactl_default_mute(output: &str) -> Option<bool> {
    let lower = output.to_ascii_lowercase();
    if lower.contains("yes") {
        Some(true)
    } else if lower.contains("no") {
        Some(false)
    } else {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AudioMixerError {
    #[error("audio service unavailable: {0}")]
    Unavailable(String),
    #[error("invalid audio input: {0}")]
    InvalidInput(String),
    #[error("audio command timed out: {0}")]
    Timeout(String),
    #[error("audio command failed: {0}")]
    CommandFailed(String),
}

#[must_use]
pub fn clamp_volume_percent(percent: u8) -> u8 {
    percent.min(MAX_AUDIO_VOLUME_PERCENT)
}

pub fn validate_audio_node_name(raw: &str) -> Result<String, AudioMixerError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return Err(AudioMixerError::InvalidInput(
            "audio node name must be between 1 and 256 bytes".to_owned(),
        ));
    }
    if trimmed.starts_with('-') || trimmed.chars().any(char::is_control) {
        return Err(AudioMixerError::InvalidInput(
            "audio node name contains invalid characters".to_owned(),
        ));
    }
    Ok(trimmed.to_owned())
}

fn parse_volume_obj_percent(value: Option<&Value>) -> u8 {
    let Some(Value::Object(channels)) = value else {
        return 0;
    };
    let mut total: u64 = 0;
    let mut count: u64 = 0;
    for ch in channels.values() {
        let Some(pct_str) = ch.get("value_percent").and_then(Value::as_str) else {
            continue;
        };
        let cleaned = pct_str.trim().trim_end_matches('%').trim();
        if let Ok(parsed) = cleaned.parse::<u64>() {
            total = total.saturating_add(parsed);
            count = count.saturating_add(1);
        }
    }
    if count == 0 {
        return 0;
    }
    let avg = total / count;
    clamp_volume_percent(u8::try_from(avg.min(u64::from(u8::MAX))).unwrap_or(100))
}

fn truncate_chars(raw: &str, max_chars: usize) -> String {
    raw.chars().take(max_chars).collect()
}

#[must_use]
pub fn parse_pactl_devices_json(
    json: &str,
    kind: AudioDeviceKind,
    default_name: Option<&str>,
) -> Vec<AudioDevice> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let default_trimmed = default_name.map(str::trim).filter(|s| !s.is_empty());
    let mut devices = Vec::new();
    for item in items {
        let Some(name) = item.get("name").and_then(Value::as_str).map(str::trim) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        if matches!(kind, AudioDeviceKind::Source) && name.ends_with(".monitor") {
            continue;
        }
        let Some(id) = item
            .get("index")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
        else {
            continue;
        };
        let description = item
            .get("description")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(name);
        let muted = item.get("mute").and_then(Value::as_bool).unwrap_or(false);
        let volume_percent = parse_volume_obj_percent(item.get("volume"));
        let active_port = item
            .get("active_port")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "null")
            .map(ToOwned::to_owned);
        let is_default = default_trimmed == Some(name);
        devices.push(AudioDevice {
            id,
            name: truncate_chars(name, 160),
            description: truncate_chars(description, 96),
            kind,
            volume_percent,
            muted,
            is_default,
            active_port,
        });
    }
    devices.sort_by(|a, b| {
        b.is_default
            .cmp(&a.is_default)
            .then_with(|| {
                a.description
                    .to_ascii_lowercase()
                    .cmp(&b.description.to_ascii_lowercase())
            })
            .then_with(|| a.id.cmp(&b.id))
    });
    devices.truncate(MAX_AUDIO_DEVICES);
    devices
}

#[must_use]
pub fn parse_pactl_sink_inputs_json(json: &str) -> Vec<AudioAppStream> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let mut streams = Vec::new();
    for item in items {
        let Some(id) = item
            .get("index")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
        else {
            continue;
        };
        let sink_id = item
            .get("sink")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or(0);
        let props = item.get("properties").and_then(Value::as_object);
        let app_name = props
            .and_then(|p| p.get("application.name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                props
                    .and_then(|p| p.get("node.name"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or("Application");
        let media_name = props
            .and_then(|p| p.get("media.name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != app_name)
            .map(|s| truncate_chars(s, 72));
        let icon_name = props
            .and_then(|p| p.get("application.icon_name"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| truncate_chars(s, 64));
        let binary = props
            .and_then(|p| p.get("application.process.binary"))
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| truncate_chars(s, 64));
        let muted = item.get("mute").and_then(Value::as_bool).unwrap_or(false);
        let volume_percent = parse_volume_obj_percent(item.get("volume"));
        streams.push(AudioAppStream {
            id,
            app_name: truncate_chars(app_name, 64),
            media_name,
            icon_name,
            binary,
            sink_id,
            volume_percent,
            muted,
        });
    }
    streams.sort_by(|a, b| {
        a.app_name
            .to_ascii_lowercase()
            .cmp(&b.app_name.to_ascii_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    streams.truncate(MAX_AUDIO_STREAMS);
    streams
}

#[must_use]
pub fn find_rnnoise_ladspa_plugin(search_dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in search_dirs {
        let candidate = dir.join("librnnoise_ladspa.so");
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[must_use]
pub fn default_ladspa_search_dirs(ladspa_path_env: Option<&str>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(raw) = ladspa_path_env {
        for part in raw.split(':') {
            let trimmed = part.trim();
            if !trimmed.is_empty() {
                dirs.push(PathBuf::from(trimmed));
            }
        }
    }
    dirs.push(PathBuf::from("/usr/lib/ladspa"));
    dirs.push(PathBuf::from("/usr/lib64/ladspa"));
    dirs.push(PathBuf::from("/usr/local/lib/ladspa"));
    dirs
}

#[must_use]
pub fn render_rnnoise_filter_chain_conf(plugin_path: &Path) -> String {
    let escaped = plugin_path.to_string_lossy().replace('"', "\\\"");
    format!(
        "context.modules = [\n\
    {{ name = libpipewire-module-protocol-native }}\n\
    {{ name = libpipewire-module-client-node }}\n\
    {{ name = libpipewire-module-adapter }}\n\
    {{ name = libpipewire-module-filter-chain\n\
        args = {{\n\
            node.description = \"Aether Noise Canceling Mic\"\n\
            media.name = \"Aether Noise Canceling Mic\"\n\
            filter.graph = {{\n\
                nodes = [\n\
                    {{\n\
                        type = ladspa\n\
                        name = rnnoise\n\
                        plugin = \"{escaped}\"\n\
                        label = noise_suppressor_stereo\n\
                        control = {{\n\
                            \"VAD Threshold (%)\" 50.0\n\
                        }}\n\
                    }}\n\
                ]\n\
            }}\n\
            audio.position = [ FL FR ]\n\
            capture.props = {{\n\
                node.name = \"effect_input.rnnoise\"\n\
                node.passive = true\n\
            }}\n\
            playback.props = {{\n\
                node.name = \"{RNNOISE_SOURCE_NAME}\"\n\
                media.class = Audio/Source\n\
            }}\n\
        }}\n\
    }}\n\
]\n"
    )
}

#[must_use]
pub fn is_relevant_pactl_subscribe_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("on sink")
        || lower.contains("on source")
        || lower.contains("on sink-input")
        || lower.contains("on server")
}

pub fn truncate_audio_mixer_for_ipc(state: &mut AudioMixerState) {
    state.sinks.truncate(MAX_AUDIO_DEVICES);
    state.sources.truncate(MAX_AUDIO_DEVICES);
    state.streams.truncate(MAX_AUDIO_STREAMS);
    while !state.streams.is_empty() || state.sinks.len() > 1 || state.sources.len() > 1 {
        let probe = IpcEvent::new(
            0,
            IpcEventPayload::AudioMixerStateUpdated {
                state: state.clone(),
            },
        );
        if encode_ndjson(&probe).is_ok_and(|frame| frame.len() <= SAFE_AUDIO_IPC_BYTES) {
            return;
        }
        if state.streams.pop().is_none() {
            if state.sources.len() > 1 {
                let _ = state.sources.pop();
            } else if state.sinks.len() > 1 {
                let _ = state.sinks.pop();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn parses_sinks_and_excludes_monitor_sources() {
        let sinks_json = r#"[
            {"index":62,"name":"alsa_output.hdmi","description":"HDMI Out","mute":false,"volume":{"fl":{"value_percent":"80%"},"fr":{"value_percent":"90%"}},"active_port":"hdmi"},
            {"index":60,"name":"alsa_output.analog","description":"Speakers","mute":true,"volume":{"fl":{"value_percent":"180%"}},"active_port":null}
        ]"#;
        let sinks = parse_pactl_devices_json(
            sinks_json,
            AudioDeviceKind::Sink,
            Some("alsa_output.analog"),
        );
        assert_eq!(sinks.len(), 2);
        assert!(sinks[0].is_default);
        assert_eq!(sinks[0].volume_percent, 150);
        assert!(sinks[0].muted);
        assert_eq!(sinks[1].volume_percent, 85);

        let sources_json = r#"[
            {"index":62,"name":"alsa_output.analog.monitor","description":"Monitor","mute":false,"volume":{"fl":{"value_percent":"100%"}}},
            {"index":63,"name":"alsa_input.analog","description":"Mic","mute":false,"volume":{"fl":{"value_percent":"72%"}}}
        ]"#;
        let sources = parse_pactl_devices_json(
            sources_json,
            AudioDeviceKind::Source,
            Some("alsa_input.analog"),
        );
        assert_eq!(sources.len(), 1);
        assert_eq!(sources[0].name, "alsa_input.analog");
        assert_eq!(sources[0].volume_percent, 72);
    }

    #[test]
    fn parses_sink_inputs_with_app_and_media_metadata() {
        let json = r#"[
            {
                "index": 1303,
                "sink": 62,
                "mute": false,
                "volume": {"front-left":{"value_percent":"64%"},"front-right":{"value_percent":"66%"}},
                "properties": {
                    "application.name": "Firefox",
                    "media.name": "YouTube Music",
                    "application.process.binary": "firefox"
                }
            }
        ]"#;
        let streams = parse_pactl_sink_inputs_json(json);
        assert_eq!(streams.len(), 1);
        assert_eq!(streams[0].app_name, "Firefox");
        assert_eq!(streams[0].media_name.as_deref(), Some("YouTube Music"));
        assert_eq!(streams[0].binary.as_deref(), Some("firefox"));
        assert_eq!(streams[0].volume_percent, 65);
    }

    #[test]
    fn validates_audio_node_name_and_filters_subscribe_lines() {
        assert!(validate_audio_node_name("alsa_output.pci-0000").is_ok());
        assert!(validate_audio_node_name("-bad").is_err());
        assert!(validate_audio_node_name("bad\nname").is_err());
        assert!(is_relevant_pactl_subscribe_line(
            "Event 'change' on sink-input #1303"
        ));
        assert!(!is_relevant_pactl_subscribe_line(
            "Event 'change' on client #42"
        ));
    }

    #[test]
    fn detects_rnnoise_ladspa_plugin_in_tempdir() -> Result<(), std::io::Error> {
        let dir = tempdir()?;
        let missing = find_rnnoise_ladspa_plugin(&[dir.path().to_path_buf()]);
        assert!(missing.is_none());
        let plugin = dir.path().join("librnnoise_ladspa.so");
        fs::write(&plugin, b"fake")?;
        let found = find_rnnoise_ladspa_plugin(&[dir.path().to_path_buf()]);
        assert_eq!(found.as_deref(), Some(plugin.as_path()));
        let conf = render_rnnoise_filter_chain_conf(&plugin);
        assert!(conf.contains("effect_output.rnnoise") && conf.contains("librnnoise_ladspa.so"));
        Ok(())
    }

    #[test]
    fn truncates_oversized_audio_mixer_state_below_64_kib() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut state = AudioMixerState {
            available: true,
            sinks: (0..20)
                .map(|i| AudioDevice {
                    id: i,
                    name: format!("sink-{i}-{}", "x".repeat(120)),
                    description: format!("Sink {i}"),
                    kind: AudioDeviceKind::Sink,
                    volume_percent: 100,
                    muted: false,
                    is_default: i == 0,
                    active_port: None,
                })
                .collect(),
            streams: (0..40)
                .map(|i| AudioAppStream {
                    id: i,
                    app_name: format!("App-{i}-{}", "y".repeat(60)),
                    media_name: Some("z".repeat(72)),
                    icon_name: None,
                    binary: None,
                    sink_id: 0,
                    volume_percent: 80,
                    muted: false,
                })
                .collect(),
            ..AudioMixerState::default()
        };
        truncate_audio_mixer_for_ipc(&mut state);
        let frame = encode_ndjson(&IpcEvent::new(
            1,
            IpcEventPayload::AudioMixerStateUpdated { state },
        ))?;
        assert!(frame.len() <= MAX_IPC_FRAME_BYTES);
        Ok(())
    }

    #[test]
    fn volume_buckets_and_step_clamping_cover_all_boundaries() {
        assert_eq!(classify_volume_bucket(0, false), VolumeIconBucket::Muted);
        assert_eq!(classify_volume_bucket(50, true), VolumeIconBucket::Muted);
        assert_eq!(classify_volume_bucket(1, false), VolumeIconBucket::Low);
        assert_eq!(classify_volume_bucket(33, false), VolumeIconBucket::Low);
        assert_eq!(classify_volume_bucket(34, false), VolumeIconBucket::Medium);
        assert_eq!(classify_volume_bucket(66, false), VolumeIconBucket::Medium);
        assert_eq!(classify_volume_bucket(67, false), VolumeIconBucket::High);
        assert_eq!(classify_volume_bucket(100, false), VolumeIconBucket::High);
        assert_eq!(classify_volume_bucket(130, false), VolumeIconBucket::High);

        assert_eq!(clamp_bar_volume_percent(0), 0);
        assert_eq!(clamp_bar_volume_percent(100), 100);
        assert_eq!(clamp_bar_volume_percent(150), 100);

        assert_eq!(apply_volume_step(2, -5), 0);
        assert_eq!(apply_volume_step(50, 5), 55);
        assert_eq!(apply_volume_step(98, 5), 100);
        assert_eq!(apply_volume_step(100, -5), 95);
    }

    #[test]
    fn coalesced_quick_audio_batch_merges_scroll_bursts_and_toggles() {
        let mut batch = CoalescedQuickAudioBatch::default();
        assert!(batch.is_empty());
        batch.push(QuickAudioCommand::StepPercent(5));
        batch.push(QuickAudioCommand::StepPercent(5));
        batch.push(QuickAudioCommand::StepPercent(5));
        batch.push(QuickAudioCommand::StepPercent(-5));
        assert_eq!(batch.step_percent, 10);
        assert!(batch.set_percent.is_none());

        batch.push(QuickAudioCommand::SetPercent(120));
        assert_eq!(batch.set_percent, Some(100));
        assert_eq!(batch.step_percent, 0);

        batch.push(QuickAudioCommand::StepPercent(-5));
        assert_eq!(batch.set_percent, Some(95));

        batch.push(QuickAudioCommand::ToggleMute);
        assert!(batch.toggle_mute);
        batch.push(QuickAudioCommand::ToggleMute);
        assert!(!batch.toggle_mute);
        batch.push(QuickAudioCommand::ToggleMute);
        assert!(batch.toggle_mute);

        let taken = batch.take();
        assert_eq!(
            taken,
            Some(CoalescedQuickAudioBatch {
                set_percent: Some(95),
                step_percent: 0,
                toggle_mute: true,
            })
        );
        assert!(batch.is_empty());
        assert!(batch.take().is_none());
    }

    #[test]
    fn parses_pactl_default_volume_and_mute_outputs_and_serde_defaults()
    -> Result<(), serde_json::Error> {
        let vol_out = "Volume: front-left: 42598 /  65% / -11.24 dB,   front-right: 42598 /  65% / -11.24 dB\n";
        assert_eq!(parse_pactl_default_volume(vol_out), Some(65));
        assert_eq!(parse_pactl_default_volume("invalid"), None);
        assert_eq!(parse_pactl_default_mute("Mute: yes\n"), Some(true));
        assert_eq!(parse_pactl_default_mute("Mute: no\n"), Some(false));
        assert_eq!(parse_pactl_default_mute(""), None);

        let cmd_set: aether_protocol::IpcCommand =
            serde_json::from_str(r#"{"type":"set_default_audio_volume"}"#)?;
        assert!(matches!(
            cmd_set,
            aether_protocol::IpcCommand::SetDefaultAudioVolume { percent: 0 }
        ));
        let cmd_step: aether_protocol::IpcCommand =
            serde_json::from_str(r#"{"type":"step_default_audio_volume"}"#)?;
        assert!(matches!(
            cmd_step,
            aether_protocol::IpcCommand::StepDefaultAudioVolume { delta_percent: 0 }
        ));
        let cmd_toggle: aether_protocol::IpcCommand =
            serde_json::from_str(r#"{"type":"toggle_default_audio_mute"}"#)?;
        assert!(matches!(
            cmd_toggle,
            aether_protocol::IpcCommand::ToggleDefaultAudioMute
        ));
        Ok(())
    }
}
