//! Pure-Rust Zero-Idle PCM `.wav` synthesizer and sound playback gating policy.
//!
//! Generates soft glass/marimba harmonic tones (`35–220 ms`, 44.1 kHz 16-bit mono PCM)
//! cached once under `$XDG_CACHE_HOME/aether/sounds/`. Uses zero `unsafe` code and zero
//! audio framework dependencies.

use std::f64::consts::TAU;
use std::path::PathBuf;

use aether_protocol::{GameModeState, NotificationMode, SoundEffectsMode, SystemSoundEvent};

use crate::error::CoreError;
use crate::storage::{XdgPaths, write_atomic};

const SAMPLE_RATE_HZ: u32 = 44_100;
const CHANNELS: u16 = 1;
const BITS_PER_SAMPLE: u16 = 16;
const WAV_HEADER_BYTES: usize = 44;

/// Policy decision returned by `evaluate_sound_playback`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundPlaybackDecision {
    Play,
    Suppressed,
}

/// Evaluates whether a system sound should play given mute, Do-Not-Disturb, and Game Mode state.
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

/// Ensures the synthesized `.wav` asset for `event` exists atomically in `$XDG_CACHE_HOME/aether/sounds/`.
pub fn ensure_cached_sound_file(
    xdg: &XdgPaths,
    event: SystemSoundEvent,
) -> Result<PathBuf, CoreError> {
    let target = xdg.cached_sound_path(event.cache_filename());
    if target.is_file() {
        return Ok(target);
    }
    let wav_bytes = synthesize_wav_bytes(event);
    write_atomic(&target, &wav_bytes)?;
    Ok(target)
}

/// Synthesizes a deterministic, soft harmonic 16-bit PCM `.wav` buffer for `event`.
#[must_use]
pub fn synthesize_wav_bytes(event: SystemSoundEvent) -> Vec<u8> {
    let spec = sound_spec_for(event);
    let sample_count = (usize::from(spec.duration_ms) * SAMPLE_RATE_HZ as usize) / 1000;
    let data_bytes = sample_count.saturating_mul(2);
    let mut buffer = Vec::with_capacity(WAV_HEADER_BYTES.saturating_add(data_bytes));

    write_wav_header(&mut buffer, u32::try_from(data_bytes).unwrap_or(u32::MAX));

    for idx in 0..sample_count {
        let time_s = idx as f64 / f64::from(SAMPLE_RATE_HZ);
        let progress = idx as f64 / (sample_count.max(1) as f64);
        let sample = render_sample(&spec, time_s, progress);
        buffer.extend_from_slice(&sample.to_le_bytes());
    }

    buffer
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

fn render_sample(spec: &ToneSpec, time_s: f64, progress: f64) -> i16 {
    // Smooth 4 ms attack + exponential glass decay avoids clicks/pops.
    let attack = (time_s / 0.004).min(1.0);
    let decay = (-spec.decay_rate * progress).exp();
    let tail_fade = ((1.0 - progress) * 18.0).min(1.0);
    let envelope = attack * decay * tail_fade;

    let instant_hz = spec.base_hz + (spec.end_hz - spec.base_hz) * progress;
    let fundamental = (TAU * instant_hz * time_s).sin();
    let overtone = (TAU * instant_hz * spec.harmonic_ratio * time_s).sin() * 0.35;
    let normalized = ((fundamental + overtone) * spec.gain * envelope).clamp(-1.0, 1.0);

    (normalized * f64::from(i16::MAX)) as i16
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
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&CHANNELS.to_le_bytes());
    buf.extend_from_slice(&SAMPLE_RATE_HZ.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&block_align.to_le_bytes());
    buf.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
}
