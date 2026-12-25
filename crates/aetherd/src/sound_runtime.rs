use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use aether_core::{
    AcousticProfile, AcousticProfileConfig, SoundPlaybackDecision, XdgPaths,
    ensure_cached_sound_file_for_profile, evaluate_sound_playback, resolve_acoustic_profile,
};
use aether_protocol::{GameModeState, NotificationMode, SoundEffectsMode, SystemSoundEvent};
use tracing::debug;

pub const VOLUME_TICK_DEBOUNCE: Duration = Duration::from_millis(60);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SoundPlayerBackend {
    PwPlay(PathBuf),
    Paplay(PathBuf),
}

#[derive(Debug, Default)]
pub struct SoundRuntime {
    last_volume_tick: Option<Instant>,
}

#[derive(Debug, Clone, Copy)]
pub struct SoundPlayRequest<'a> {
    pub xdg: &'a XdgPaths,
    pub event: SystemSoundEvent,
    pub theme_id: &'a str,
    pub profile_config: AcousticProfileConfig,
    pub sound_mode: SoundEffectsMode,
    pub notification_mode: NotificationMode,
    pub game_mode: GameModeState,
}

impl SoundRuntime {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last_volume_tick: None,
        }
    }

    pub fn play_if_allowed(
        &mut self,
        xdg: &XdgPaths,
        event: SystemSoundEvent,
        sound_mode: SoundEffectsMode,
        notification_mode: NotificationMode,
        game_mode: GameModeState,
    ) {
        self.play_for_theme_if_allowed(&SoundPlayRequest {
            xdg,
            event,
            theme_id: "evergreen",
            profile_config: AcousticProfileConfig {
                manual_override: Some(AcousticProfile::CrystalBell),
            },
            sound_mode,
            notification_mode,
            game_mode,
        });
    }

    pub fn play_for_theme_if_allowed(&mut self, req: &SoundPlayRequest<'_>) {
        if matches!(
            evaluate_sound_playback(req.sound_mode, req.notification_mode, req.game_mode),
            SoundPlaybackDecision::Suppressed
        ) {
            return;
        }

        if matches!(req.event, SystemSoundEvent::VolumeTick)
            && !self.allow_volume_tick(Instant::now())
        {
            return;
        }

        let profile = resolve_acoustic_profile(req.theme_id, req.profile_config);
        let Ok(wav_path) = ensure_cached_sound_file_for_profile(req.xdg, req.event, profile) else {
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
