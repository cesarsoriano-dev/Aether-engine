//! One-shot Zero-Idle sound playback runtime (`pw-play` / `paplay`) with 60 ms volume debounce.

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use aether_core::{
    SoundPlaybackDecision, XdgPaths, ensure_cached_sound_file, evaluate_sound_playback,
};
use aether_protocol::{GameModeState, NotificationMode, SoundEffectsMode, SystemSoundEvent};
use tracing::debug;

/// Minimum interval between consecutive `VolumeTick` audio cues while dragging a slider.
pub const VOLUME_TICK_DEBOUNCE: Duration = Duration::from_millis(60);

/// Detected one-shot CLI audio player available in `$PATH`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundPlayerBackend {
    PwPlay(PathBuf),
    Paplay(PathBuf),
}

/// Stateful rate-limited sound dispatcher keeping zero open audio streams in idle.
#[derive(Debug, Default)]
pub struct SoundRuntime {
    last_volume_tick: Option<Instant>,
}

impl SoundRuntime {
    /// Creates a fresh idle `SoundRuntime`.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last_volume_tick: None,
        }
    }

    /// Plays `event` non-blockingly when permitted by mute/DND/Game-Mode policy and debounce rules.
    pub fn play_if_allowed(
        &mut self,
        xdg: &XdgPaths,
        event: SystemSoundEvent,
        sound_mode: SoundEffectsMode,
        notification_mode: NotificationMode,
        game_mode: GameModeState,
    ) {
        if matches!(
            evaluate_sound_playback(sound_mode, notification_mode, game_mode),
            SoundPlaybackDecision::Suppressed
        ) {
            return;
        }

        if matches!(event, SystemSoundEvent::VolumeTick) && !self.allow_volume_tick(Instant::now())
        {
            return;
        }

        let Ok(wav_path) = ensure_cached_sound_file(xdg, event) else {
            return;
        };

        let path_env = env::var("PATH").ok();
        let Some(player) = detect_sound_player(path_env.as_deref()) else {
            debug!("neither pw-play nor paplay found in PATH; skipping sound playback");
            return;
        };

        spawn_one_shot_player(&player, &wav_path);
    }

    fn allow_volume_tick(&mut self, now: Instant) -> bool {
        if let Some(prev) = self.last_volume_tick
            && now.duration_since(prev) < VOLUME_TICK_DEBOUNCE
        {
            return false;
        }
        self.last_volume_tick = Some(now);
        true
    }
}

/// Detects `pw-play` (preferred PipeWire player) or `paplay` fallback in `PATH`.
#[must_use]
pub fn detect_sound_player(path_env: Option<&str>) -> Option<SoundPlayerBackend> {
    let path_str = path_env?;
    if let Some(bin) = find_executable(path_str, "pw-play") {
        return Some(SoundPlayerBackend::PwPlay(bin));
    }
    if let Some(bin) = find_executable(path_str, "paplay") {
        return Some(SoundPlayerBackend::Paplay(bin));
    }
    None
}

fn find_executable(path_str: &str, name: &str) -> Option<PathBuf> {
    env::split_paths(path_str)
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

fn spawn_one_shot_player(player: &SoundPlayerBackend, wav_path: &Path) {
    let binary = match player {
        SoundPlayerBackend::PwPlay(path) | SoundPlayerBackend::Paplay(path) => path,
    };

    let _ = Command::new(binary)
        .arg(wav_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
}
