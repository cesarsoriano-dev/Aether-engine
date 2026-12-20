//! Pure event-driven contextual rules: Surgical Game Mode detection, SSH/root Visual Guard,
//! and Ghostty OSC 133 shell integration marker parser (zero polling).

use aether_protocol::HexColor;

use crate::error::CoreError;

/// Amber warning border for staging SSH sessions or `sudo` shells.
pub const GUARD_AMBER_HEX: &str = "#f59e0b";

/// Crimson critical border for production SSH sessions or `root` shells.
pub const GUARD_RED_HEX: &str = "#ef4444";

const GAME_CLASS_PREFIXES: &[&str] = &["steam_app_", "gamescope", "wine", "lutris", "heroic"];
const STEAM_ENVIRON_PREFIX: &[u8] = b"SteamAppId=";

/// External GameMode D-Bus state reported by `com.feralinteractive.GameMode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameModeSignal {
    Active,
    Inactive,
}

/// Multi-signal classification result evaluated strictly on window creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowGameClass {
    StandardApp,
    SurgicalGame,
}

/// Visual guard severity detected from Ghostty title or Zsh/Bash/Fish shell hooks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VisualGuardSeverity {
    Normal,
    StagingOrSudo,
    ProductionOrRoot,
}

/// Parsed Ghostty OSC 133 shell integration marker (`\x1b]133;...\x07`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Osc133Marker {
    PromptStart,
    CommandStart,
    CommandFinished { exit_code: i32 },
}

/// Evaluates whether a newly created window qualifies for Surgical Game Mode
/// using window class, optional `/proc/<pid>/environ` bytes, and D-Bus GameMode state.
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

/// Inspects raw NUL-delimited `/proc/<pid>/environ` bytes for a non-empty `SteamAppId=` entry.
#[must_use]
pub fn has_steam_app_id(environ_bytes: &[u8]) -> bool {
    environ_bytes.split(|&byte| byte == 0).any(|entry| {
        entry
            .strip_prefix(STEAM_ENVIRON_PREFIX)
            .is_some_and(|val| !val.is_empty() && val != b"0")
    })
}

/// Evaluates a terminal window title or shell hook label for SSH production or root/sudo elevation.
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

/// Maps `VisualGuardSeverity` to the surgical window border color (`None` when normal).
pub fn visual_guard_border_color(
    severity: VisualGuardSeverity,
) -> Result<Option<HexColor>, CoreError> {
    match severity {
        VisualGuardSeverity::Normal => Ok(None),
        VisualGuardSeverity::StagingOrSudo => Ok(Some(HexColor::new(GUARD_AMBER_HEX)?)),
        VisualGuardSeverity::ProductionOrRoot => Ok(Some(HexColor::new(GUARD_RED_HEX)?)),
    }
}

/// Parses a Ghostty OSC 133 payload (e.g., `"133;A"`, `"133;C"`, `"133;D;0"`).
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
