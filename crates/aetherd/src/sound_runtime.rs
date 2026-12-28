use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use aether_core::{
    AcousticProfile, AcousticProfileConfig, SoundPlaybackDecision, XdgPaths,
    ensure_cached_sound_file_for_profile, ensure_cached_zen_ambient_file, evaluate_sound_playback,
    resolve_acoustic_profile,
};
use aether_protocol::{
    GameModeState, NotificationMode, SoundEffectsMode, SystemSoundEvent, ZenAmbientSound,
};
use tokio::sync::watch;
use tokio::task::JoinHandle;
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
    zen_ambient_sound: ZenAmbientSound,
    zen_ambient_volume: u8,
    zen_ambient_cancel: Option<watch::Sender<bool>>,
    zen_ambient_task: Option<JoinHandle<()>>,
}

impl Drop for SoundRuntime {
    fn drop(&mut self) {
        self.stop_zen_ambient();
    }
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

#[derive(Debug, Clone, Copy)]
pub struct ZenAmbientRequest<'a> {
    pub xdg: &'a XdgPaths,
    pub sound: ZenAmbientSound,
    pub volume_percent: u8,
    pub sound_mode: SoundEffectsMode,
    pub notification_mode: NotificationMode,
    pub game_mode: GameModeState,
    pub live_playback: bool,
}

impl SoundRuntime {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last_volume_tick: None,
            zen_ambient_sound: ZenAmbientSound::Off,
            zen_ambient_volume: 55,
            zen_ambient_cancel: None,
            zen_ambient_task: None,
        }
    }

    #[must_use]
    pub fn zen_ambient_state(&self) -> (ZenAmbientSound, bool, u8) {
        (
            self.zen_ambient_sound,
            self.zen_ambient_task.is_some(),
            self.zen_ambient_volume,
        )
    }

    pub fn stop_zen_ambient(&mut self) {
        if let Some(tx) = self.zen_ambient_cancel.take() {
            let _ = tx.send(true);
        }
        if let Some(handle) = self.zen_ambient_task.take() {
            handle.abort();
        }
        self.zen_ambient_sound = ZenAmbientSound::Off;
    }

    pub fn set_zen_ambient(&mut self, req: &ZenAmbientRequest<'_>) -> bool {
        let clamped_vol = req.volume_percent.min(100);
        self.stop_zen_ambient();
        self.zen_ambient_volume = clamped_vol;

        if matches!(req.sound, ZenAmbientSound::Off)
            || clamped_vol == 0
            || matches!(
                evaluate_sound_playback(req.sound_mode, req.notification_mode, req.game_mode),
                SoundPlaybackDecision::Suppressed
            )
        {
            return false;
        }

        self.zen_ambient_sound = req.sound;
        let Ok(Some(wav_path)) = ensure_cached_zen_ambient_file(req.xdg, req.sound, clamped_vol)
        else {
            self.zen_ambient_sound = ZenAmbientSound::Off;
            return false;
        };

        if !req.live_playback {
            return true;
        }

        let path_env = env::var("PATH").ok();
        let Some(player) = detect_sound_player(path_env.as_deref()) else {
            debug!("neither pw-play nor paplay found in PATH; skipping zen ambient playback");
            return false;
        };

        let binary = match player {
            SoundPlayerBackend::PwPlay(path) | SoundPlayerBackend::Paplay(path) => path,
        };
        let (cancel_tx, mut cancel_rx) = watch::channel(false);
        let handle = tokio::spawn(async move {
            loop {
                if *cancel_rx.borrow() {
                    break;
                }
                let mut cmd = tokio::process::Command::new(&binary);
                cmd.arg(&wav_path)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .kill_on_drop(true);
                let Ok(mut child) = cmd.spawn() else {
                    break;
                };
                tokio::select! {
                    status = child.wait() => {
                        if !matches!(status, Ok(st) if st.success()) {
                            break;
                        }
                    }
                    changed = cancel_rx.changed() => {
                        let _ = child.kill().await;
                        if changed.is_err() || *cancel_rx.borrow() {
                            break;
                        }
                    }
                }
            }
        });
        self.zen_ambient_cancel = Some(cancel_tx);
        self.zen_ambient_task = Some(handle);
        true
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
        SoundPlayerBackend::PwPlay(path) | SoundPlayerBackend::Paplay(path) => path.clone(),
    };
    let wav = wav_path.to_path_buf();

    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        handle.spawn(async move {
            let mut cmd = tokio::process::Command::new(&binary);
            cmd.arg(&wav)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            if let Ok(mut child) = cmd.spawn() {
                let _ = child.wait().await;
            }
        });
        return;
    }

    if let Ok(mut child) = Command::new(&binary)
        .arg(&wav)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        let _ = std::thread::Builder::new()
            .name("aether-sound-reaper".to_string())
            .spawn(move || {
                let _ = child.wait();
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zen_ambient_stays_idle_when_off_or_suppressed_and_caches_when_active()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let xdg = XdgPaths::from_roots(tmp.path().join("state"), tmp.path().join("cache"));
        let mut rt = SoundRuntime::new();

        assert_eq!(rt.zen_ambient_state(), (ZenAmbientSound::Off, false, 55));

        let active_off = rt.set_zen_ambient(&ZenAmbientRequest {
            xdg: &xdg,
            sound: ZenAmbientSound::Off,
            volume_percent: 60,
            sound_mode: SoundEffectsMode::Enabled,
            notification_mode: NotificationMode::Normal,
            game_mode: GameModeState::Inactive,
            live_playback: false,
        });
        assert!(!active_off);
        assert_eq!(rt.zen_ambient_state(), (ZenAmbientSound::Off, false, 60));

        let suppressed = rt.set_zen_ambient(&ZenAmbientRequest {
            xdg: &xdg,
            sound: ZenAmbientSound::BrownNoise,
            volume_percent: 60,
            sound_mode: SoundEffectsMode::Muted,
            notification_mode: NotificationMode::Normal,
            game_mode: GameModeState::Inactive,
            live_playback: false,
        });
        assert!(!suppressed);

        let enabled = rt.set_zen_ambient(&ZenAmbientRequest {
            xdg: &xdg,
            sound: ZenAmbientSound::SoftRain,
            volume_percent: 65,
            sound_mode: SoundEffectsMode::Enabled,
            notification_mode: NotificationMode::Normal,
            game_mode: GameModeState::Inactive,
            live_playback: false,
        });
        assert!(enabled);
        assert_eq!(
            rt.zen_ambient_state(),
            (ZenAmbientSound::SoftRain, false, 65)
        );
        assert!(xdg.cached_sound_path("v65_zen_soft_rain.wav").is_file());

        rt.stop_zen_ambient();
        assert_eq!(rt.zen_ambient_state(), (ZenAmbientSound::Off, false, 65));
        Ok(())
    }
}
