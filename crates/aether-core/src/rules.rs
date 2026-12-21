use aether_protocol::HexColor;

use crate::error::CoreError;

pub const GUARD_AMBER_HEX: &str = "#f59e0b";

pub const GUARD_RED_HEX: &str = "#ef4444";

const GAME_CLASS_PREFIXES: &[&str] = &["steam_app_", "gamescope", "wine", "lutris", "heroic"];
const STEAM_ENVIRON_PREFIX: &[u8] = b"SteamAppId=";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameModeSignal {
    Active,
    Inactive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowGameClass {
    StandardApp,
    SurgicalGame,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualGuardSeverity {
    Normal,
    StagingOrSudo,
    ProductionOrRoot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Osc133Marker {
    PromptStart,
    CommandStart,
    CommandFinished { exit_code: i32 },
}

#[must_use]
pub fn classify_window_game(
    window_class: &str,
    proc_environ: Option<&[u8]>,
    gamemode: GameModeSignal,
) -> WindowGameClass {
    let class_lower = window_class.to_ascii_lowercase();
    let matches_class = GAME_CLASS_PREFIXES
        .iter()
        .any(|prefix| class_lower.starts_with(prefix));
    let matches_steam_env = proc_environ.is_some_and(has_steam_app_id);

    if matches_class || matches_steam_env || matches!(gamemode, GameModeSignal::Active) {
        WindowGameClass::SurgicalGame
    } else {
        WindowGameClass::StandardApp
    }
}

#[must_use]
pub fn has_steam_app_id(environ_bytes: &[u8]) -> bool {
    environ_bytes.split(|&byte| byte == 0).any(|entry| {
        entry
            .strip_prefix(STEAM_ENVIRON_PREFIX)
            .is_some_and(|val| !val.is_empty() && val != b"0")
    })
}

#[must_use]
pub fn evaluate_visual_guard(window_title: &str) -> VisualGuardSeverity {
    let lower = window_title.to_ascii_lowercase();
    if is_production_or_root(&lower) {
        return VisualGuardSeverity::ProductionOrRoot;
    }
    if is_staging_or_sudo(&lower) {
        return VisualGuardSeverity::StagingOrSudo;
    }
    VisualGuardSeverity::Normal
}

pub fn visual_guard_border_color(
    severity: VisualGuardSeverity,
) -> Result<Option<HexColor>, CoreError> {
    match severity {
        VisualGuardSeverity::Normal => Ok(None),
        VisualGuardSeverity::StagingOrSudo => Ok(Some(HexColor::new(GUARD_AMBER_HEX)?)),
        VisualGuardSeverity::ProductionOrRoot => Ok(Some(HexColor::new(GUARD_RED_HEX)?)),
    }
}

#[must_use]
pub fn parse_osc133_marker(payload: &str) -> Option<Osc133Marker> {
    let body = payload.strip_prefix("133;")?;
    match body {
        "A" => Some(Osc133Marker::PromptStart),
        "C" => Some(Osc133Marker::CommandStart),
        _ => {
            let code_str = body.strip_prefix("D;")?;
            let exit_code = code_str.trim().parse::<i32>().ok()?;
            Some(Osc133Marker::CommandFinished { exit_code })
        }
    }
}

fn is_production_or_root(lower: &str) -> bool {
    lower.contains("root@")
        || lower.contains("[root]")
        || lower.contains("prod.")
        || lower.contains("production")
        || (lower.contains("ssh") && lower.contains("prod"))
}

fn is_staging_or_sudo(lower: &str) -> bool {
    lower.contains("sudo")
        || lower.contains("staging")
        || lower.contains("preprod")
        || lower.contains("stg.")
}
