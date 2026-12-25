use std::f64::consts::TAU;
use std::path::PathBuf;

use aether_protocol::{GameModeState, NotificationMode, SoundEffectsMode, SystemSoundEvent};
use serde::{Deserialize, Serialize};

pub const SAMPLE_RATE_HZ: u32 = 44_100;
const CHANNELS: u16 = 1;
const BITS_PER_SAMPLE: u16 = 16;
const WAV_HEADER_BYTES: usize = 44;
const PEAK_CEILING: f64 = 0.92;

use crate::error::CoreError;
use crate::storage::{XdgPaths, write_atomic};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundPlaybackDecision {
    Play,
    Suppressed,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcousticProfile {
    #[default]
    CrystalBell,
    Chiptune8Bit,
    ZenWood,
    AnalogTube,
    SoftClick,
}

impl AcousticProfile {
    pub const ALL: [Self; 5] = [
        Self::CrystalBell,
        Self::Chiptune8Bit,
        Self::ZenWood,
        Self::AnalogTube,
        Self::SoftClick,
    ];

    #[must_use]
    pub const fn slug(self) -> &'static str {
        match self {
            Self::CrystalBell => "crystal_bell",
            Self::Chiptune8Bit => "chiptune_8bit",
            Self::ZenWood => "zen_wood",
            Self::AnalogTube => "analog_tube",
            Self::SoftClick => "soft_click",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AcousticProfileConfig {
    #[serde(default)]
    pub manual_override: Option<AcousticProfile>,
}

#[must_use]
pub fn acoustic_profile_for_theme(theme_id: &str) -> AcousticProfile {
    let lower = theme_id.trim().to_ascii_lowercase();
    if [
        "pixel",
        "cyber-bit",
        "gameboy",
        "crt",
        "synthwave",
        "arcade",
        "dmg",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
    {
        return AcousticProfile::Chiptune8Bit;
    }
    if [
        "evergreen",
        "sakura",
        "kintsugi",
        "ukiyo",
        "matcha",
        "e-ink",
        "washi",
        "solarpunk",
        "cottage",
        "sunflower",
        "terracotta",
        "inti",
        "biolum",
        "paleo",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
    {
        return AcousticProfile::ZenWood;
    }
    if [
        "espresso",
        "analog",
        "velvet",
        "obsidian",
        "sparta",
        "chrono",
        "halftone",
        "acid",
        "prog-prism",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
    {
        return AcousticProfile::AnalogTube;
    }
    if ["kernel", "swiss", "nord", "cad", "cathedral", "stained"]
        .iter()
        .any(|kw| lower.contains(kw))
    {
        return AcousticProfile::SoftClick;
    }
    AcousticProfile::CrystalBell
}

#[must_use]
pub fn resolve_acoustic_profile(theme_id: &str, config: AcousticProfileConfig) -> AcousticProfile {
    config
        .manual_override
        .unwrap_or_else(|| acoustic_profile_for_theme(theme_id))
}

#[must_use]
pub const fn evaluate_sound_playback(
    sound_mode: SoundEffectsMode,
    notification_mode: NotificationMode,
    game_mode: GameModeState,
) -> SoundPlaybackDecision {
    if matches!(sound_mode, SoundEffectsMode::Muted)
        || matches!(notification_mode, NotificationMode::DoNotDisturb)
        || matches!(game_mode, GameModeState::Active)
    {
        return SoundPlaybackDecision::Suppressed;
    }
    SoundPlaybackDecision::Play
}

pub fn ensure_cached_sound_file(
    xdg: &XdgPaths,
    event: SystemSoundEvent,
) -> Result<PathBuf, CoreError> {
    ensure_cached_sound_file_for_profile(xdg, event, AcousticProfile::CrystalBell)
}

pub fn ensure_cached_sound_file_for_profile(
    xdg: &XdgPaths,
    event: SystemSoundEvent,
    profile: AcousticProfile,
) -> Result<PathBuf, CoreError> {
    let filename = match profile {
        AcousticProfile::CrystalBell => event.cache_filename().to_owned(),
        other => format!("{}_{}", other.slug(), event.cache_filename()),
    };
    let target = xdg.cached_sound_path(&filename);
    if target.is_file() {
        return Ok(target);
    }
    let wav_bytes = synthesize_wav_bytes_for_profile(event, profile);
    write_atomic(&target, &wav_bytes)?;
    Ok(target)
}

#[must_use]
pub fn synthesize_wav_bytes(event: SystemSoundEvent) -> Vec<u8> {
    synthesize_wav_bytes_for_profile(event, AcousticProfile::CrystalBell)
}

#[must_use]
pub fn synthesize_wav_bytes_for_profile(
    event: SystemSoundEvent,
    profile: AcousticProfile,
) -> Vec<u8> {
    let samples = synthesize_pcm_samples_for_profile(event, profile);
    encode_pcm_f64_to_wav(&samples)
}

#[must_use]
pub fn synthesize_pcm_samples_for_profile(
    event: SystemSoundEvent,
    profile: AcousticProfile,
) -> Vec<f64> {
    let spec = sound_spec_for(event);
    let sample_count = (usize::from(spec.duration_ms) * SAMPLE_RATE_HZ as usize) / 1000;
    let mut samples = Vec::with_capacity(sample_count);

    for idx in 0..sample_count {
        let time_s = idx as f64 / f64::from(SAMPLE_RATE_HZ);
        let progress = idx as f64 / (sample_count.max(1) as f64);
        samples.push(render_profile_sample(&spec, profile, time_s, progress));
    }

    normalize_samples_safely(&mut samples, PEAK_CEILING);
    samples
}

#[must_use]
pub fn encode_pcm_f64_to_wav(samples: &[f64]) -> Vec<u8> {
    let data_bytes = samples.len().saturating_mul(2);
    let mut buffer = Vec::with_capacity(WAV_HEADER_BYTES.saturating_add(data_bytes));
    write_wav_header(&mut buffer, u32::try_from(data_bytes).unwrap_or(u32::MAX));
    for &sample in samples {
        let clamped = if sample.is_finite() {
            sample.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let quantized = (clamped * f64::from(i16::MAX)).round() as i16;
        buffer.extend_from_slice(&quantized.to_le_bytes());
    }
    buffer
}

pub fn normalize_samples_safely(samples: &mut [f64], ceiling: f64) {
    let safe_ceiling = ceiling.clamp(0.05, 0.99);
    let mut peak = 0.0f64;
    for sample in samples.iter_mut() {
        if !sample.is_finite() {
            *sample = 0.0;
        }
        let abs = sample.abs();
        if abs > peak {
            peak = abs;
        }
    }
    if peak > safe_ceiling && peak > f64::EPSILON {
        let scale = safe_ceiling / peak;
        for sample in samples.iter_mut() {
            *sample *= scale;
        }
    }
}

struct ToneSpec {
    duration_ms: u16,
    base_hz: f64,
    end_hz: f64,
    harmonic_ratio: f64,
    decay_rate: f64,
    gain: f64,
}

const fn sound_spec_for(event: SystemSoundEvent) -> ToneSpec {
    match event {
        SystemSoundEvent::VolumeTick => ToneSpec {
            duration_ms: 40,
            base_hz: 880.0,
            end_hz: 960.0,
            harmonic_ratio: 1.5,
            decay_rate: 7.5,
            gain: 0.24,
        },
        SystemSoundEvent::OverlayOpen => ToneSpec {
            duration_ms: 75,
            base_hz: 523.25,
            end_hz: 783.99,
            harmonic_ratio: 2.0,
            decay_rate: 6.0,
            gain: 0.22,
        },
        SystemSoundEvent::ThemeChanged => ToneSpec {
            duration_ms: 140,
            base_hz: 440.0,
            end_hz: 659.25,
            harmonic_ratio: 1.259_921,
            decay_rate: 4.5,
            gain: 0.26,
        },
        SystemSoundEvent::SessionLock => ToneSpec {
            duration_ms: 115,
            base_hz: 659.25,
            end_hz: 440.0,
            harmonic_ratio: 1.5,
            decay_rate: 5.5,
            gain: 0.25,
        },
        SystemSoundEvent::SessionStartup => ToneSpec {
            duration_ms: 220,
            base_hz: 392.0,
            end_hz: 783.99,
            harmonic_ratio: 1.5,
            decay_rate: 3.6,
            gain: 0.28,
        },
        SystemSoundEvent::SessionShutdown => ToneSpec {
            duration_ms: 200,
            base_hz: 587.33,
            end_hz: 329.63,
            harmonic_ratio: 1.5,
            decay_rate: 4.2,
            gain: 0.26,
        },
    }
}

fn render_profile_sample(
    spec: &ToneSpec,
    profile: AcousticProfile,
    time_s: f64,
    progress: f64,
) -> f64 {
    let attack = (time_s / 0.004).min(1.0);
    let tail_fade = ((1.0 - progress) * 18.0).min(1.0);
    let instant_hz = spec.base_hz + (spec.end_hz - spec.base_hz) * progress;

    let raw = match profile {
        AcousticProfile::CrystalBell => {
            let decay = (-spec.decay_rate * progress).exp();
            let fundamental = (TAU * instant_hz * time_s).sin();
            let overtone = (TAU * instant_hz * spec.harmonic_ratio * time_s).sin() * 0.35;
            let shimmer =
                (TAU * instant_hz * 2.756 * time_s).sin() * 0.14 * (-8.0 * progress).exp();
            (fundamental + overtone + shimmer) * spec.gain * attack * decay * tail_fade
        }
        AcousticProfile::Chiptune8Bit => {
            let step_idx = (progress * 4.0).floor().clamp(0.0, 3.0);
            let stepped_hz = spec.base_hz + (spec.end_hz - spec.base_hz) * (step_idx / 3.0);
            let sq = (TAU * stepped_hz * time_s).sin()
                + (TAU * stepped_hz * 3.0 * time_s).sin() / 3.0
                + (TAU * stepped_hz * 5.0 * time_s).sin() / 5.0;
            let quantized = (sq * 8.0).round() / 8.0;
            let decay = (-(spec.decay_rate * 0.85) * progress).exp();
            quantized * (spec.gain * 0.85) * attack * decay * tail_fade
        }
        AcousticProfile::ZenWood => {
            let wood_hz = instant_hz * 0.68;
            let body = (TAU * wood_hz * time_s).sin();
            let hollow = (TAU * wood_hz * 2.81 * time_s).sin() * 0.32 * (-11.0 * progress).exp();
            let knock = (TAU * wood_hz * 4.2 * time_s).sin() * 0.18 * (-24.0 * progress).exp();
            let decay = (-(spec.decay_rate * 1.45) * progress).exp();
            (body + hollow + knock) * (spec.gain * 1.1) * attack * decay * tail_fade
        }
        AcousticProfile::AnalogTube => {
            let warm_hz = instant_hz * 0.85;
            let fundamental = (TAU * warm_hz * time_s).sin();
            let second = (TAU * warm_hz * 2.0 * time_s).sin() * 0.28;
            let third = (TAU * warm_hz * 3.0 * time_s).sin() * 0.10;
            let driven = ((fundamental + second + third) * 1.45).tanh();
            let decay = (-(spec.decay_rate * 0.9) * progress).exp();
            driven * (spec.gain * 0.95) * attack * decay * tail_fade
        }
        AcousticProfile::SoftClick => {
            let click_attack = (time_s / 0.001_5).min(1.0);
            let click_decay = (-(spec.decay_rate * 2.6) * progress).exp();
            let snap = (TAU * (instant_hz * 1.35) * time_s).sin() * 0.72;
            let body = (TAU * (instant_hz * 0.55) * time_s).sin() * 0.48;
            (snap + body) * (spec.gain * 1.05) * click_attack * click_decay * tail_fade
        }
    };

    raw.clamp(-1.0, 1.0)
}

fn write_wav_header(buf: &mut Vec<u8>, data_bytes: u32) {
    let riff_size = data_bytes.saturating_add(36);
    let byte_rate = SAMPLE_RATE_HZ
        .saturating_mul(u32::from(CHANNELS))
        .saturating_mul(u32::from(BITS_PER_SAMPLE / 8));
    let block_align = CHANNELS.saturating_mul(BITS_PER_SAMPLE / 8);

    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&CHANNELS.to_le_bytes());
    buf.extend_from_slice(&SAMPLE_RATE_HZ.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
}

#[cfg(test)]
mod acoustic_profile_tests {
    use super::*;

    #[test]
    fn all_profiles_generate_valid_non_clipping_wav_with_clean_envelopes() {
        let events = [
            SystemSoundEvent::VolumeTick,
            SystemSoundEvent::OverlayOpen,
            SystemSoundEvent::ThemeChanged,
            SystemSoundEvent::SessionLock,
            SystemSoundEvent::SessionStartup,
            SystemSoundEvent::SessionShutdown,
        ];

        for profile in AcousticProfile::ALL {
            for event in events {
                let samples = synthesize_pcm_samples_for_profile(event, profile);
                assert!(!samples.is_empty());

                let mut peak = 0.0f64;
                let mut sum_sq = 0.0f64;
                for &s in &samples {
                    assert!(s.is_finite());
                    assert!((-1.0..=1.0).contains(&s));
                    peak = peak.max(s.abs());
                    sum_sq += s * s;
                }
                let rms = (sum_sq / (samples.len() as f64)).sqrt();
                assert!(peak <= PEAK_CEILING + 1e-6);
                assert!(rms > 0.004, "profile={profile:?} event={event:?} rms={rms}");
                if let (Some(&first), Some(&last)) = (samples.first(), samples.last()) {
                    assert!(first.abs() < 0.05);
                    assert!(last.abs() < 0.05);
                }

                let wav = synthesize_wav_bytes_for_profile(event, profile);
                assert_eq!(&wav[0..4], b"RIFF");
                assert_eq!(&wav[8..12], b"WAVE");
                assert_eq!(wav.len(), WAV_HEADER_BYTES + samples.len() * 2);
            }
        }
    }

    #[test]
    fn distinct_profiles_produce_distinct_waveforms() {
        let crystal = synthesize_wav_bytes_for_profile(
            SystemSoundEvent::ThemeChanged,
            AcousticProfile::CrystalBell,
        );
        let chiptune = synthesize_wav_bytes_for_profile(
            SystemSoundEvent::ThemeChanged,
            AcousticProfile::Chiptune8Bit,
        );
        let zen = synthesize_wav_bytes_for_profile(
            SystemSoundEvent::ThemeChanged,
            AcousticProfile::ZenWood,
        );
        let tube = synthesize_wav_bytes_for_profile(
            SystemSoundEvent::ThemeChanged,
            AcousticProfile::AnalogTube,
        );
        let click = synthesize_wav_bytes_for_profile(
            SystemSoundEvent::ThemeChanged,
            AcousticProfile::SoftClick,
        );

        let all = [&crystal, &chiptune, &zen, &tube, &click];
        for i in 0..all.len() {
            for j in (i + 1)..all.len() {
                assert_ne!(all[i], all[j]);
            }
        }
    }

    #[test]
    fn theme_family_mapping_and_manual_override_behave_deterministically()
    -> Result<(), serde_json::Error> {
        assert_eq!(
            acoustic_profile_for_theme("pixel-arcade"),
            AcousticProfile::Chiptune8Bit
        );
        assert_eq!(
            acoustic_profile_for_theme("crt-phosphor"),
            AcousticProfile::Chiptune8Bit
        );
        assert_eq!(
            acoustic_profile_for_theme("kintsugi-lacquer"),
            AcousticProfile::ZenWood
        );
        assert_eq!(
            acoustic_profile_for_theme("espresso-craft"),
            AcousticProfile::AnalogTube
        );
        assert_eq!(
            acoustic_profile_for_theme("kernel-dev"),
            AcousticProfile::SoftClick
        );
        assert_eq!(
            acoustic_profile_for_theme("glacial"),
            AcousticProfile::CrystalBell
        );

        let empty_cfg: AcousticProfileConfig = serde_json::from_str("{}")?;
        assert_eq!(empty_cfg.manual_override, None);
        assert_eq!(
            resolve_acoustic_profile("pixel-arcade", empty_cfg),
            AcousticProfile::Chiptune8Bit
        );

        let overridden = AcousticProfileConfig {
            manual_override: Some(AcousticProfile::ZenWood),
        };
        assert_eq!(
            resolve_acoustic_profile("pixel-arcade", overridden),
            AcousticProfile::ZenWood
        );
        Ok(())
    }
}
