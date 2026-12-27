use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use aether_core::{
    OklchColor, RgbColor, ShellHookPaths, TemplateContext, XdgPaths, derive_palette_with_overrides,
    generated_prompt_fallback_path, generated_starship_config_path, inspect_prompt_hooks,
    install_prompt_hook, prompt_mode_label, render_all_templates, resolve_prompt_profile,
    uninstall_prompt_hook, write_rendered_templates,
};
use aether_protocol::{
    ActiveState, IpcCommand, IpcEventPayload, IpcRequest, ShellHookTarget, ThemeId, ThemeManifest,
    ThemeMode,
};
use clap::Subcommand;

use crate::cli::FetchShellArg;
use crate::client::{CliError, send_ipc_request};

#[derive(Debug, Subcommand)]
pub enum PromptCommand {
    #[command(about = "Show themed prompt status, Starship detection, and shell hook state.")]
    Status {
        #[arg(long, help = "Emit machine-readable JSON output.")]
        json: bool,
    },
    #[command(about = "Regenerate starship.toml and fallback shell prompts for the active theme.")]
    Sync {
        #[arg(long, help = "Emit machine-readable JSON output.")]
        json: bool,
    },
    #[command(about = "Manage automatic multi-shell prompt hooks (zsh, bash, fish).")]
    Hook {
        #[command(subcommand)]
        action: PromptHookCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum PromptHookCommand {
    #[command(about = "Install the Aether prompt hook atomically with .aether.bak backup.")]
    Install {
        #[arg(long, value_enum, default_value_t = FetchShellArg::Auto, help = "Target shell (auto, zsh, bash, fish, all).")]
        shell: FetchShellArg,
        #[arg(long, help = "Emit machine-readable JSON output.")]
        json: bool,
    },
    #[command(about = "Remove the Aether prompt hook atomically preserving user lines.")]
    Uninstall {
        #[arg(long, value_enum, default_value_t = FetchShellArg::Auto, help = "Target shell (auto, zsh, bash, fish, all).")]
        shell: FetchShellArg,
        #[arg(long, help = "Emit machine-readable JSON output.")]
        json: bool,
    },
}

struct PromptStatusReport {
    active_theme: String,
    mode: String,
    icon: String,
    short_name: String,
    style: String,
    starship_installed: bool,
    starship_path: Option<String>,
    engine_mode: &'static str,
    starship_config_path: String,
    starship_config_exists: bool,
    fallback_zsh_path: String,
    fallback_bash_path: String,
    fallback_fish_path: String,
    hooks: aether_protocol::TerminalFetchHookStatusPayload,
}

fn to_shell_hook_target(shell: FetchShellArg) -> ShellHookTarget {
    match shell {
        FetchShellArg::Auto => ShellHookTarget::Auto,
        FetchShellArg::Zsh => ShellHookTarget::Zsh,
        FetchShellArg::Bash => ShellHookTarget::Bash,
        FetchShellArg::Fish => ShellHookTarget::Fish,
        FetchShellArg::All => ShellHookTarget::All,
    }
}

fn print_json_value(value: &serde_json::Value) -> Result<(), CliError> {
    let encoded =
        serde_json::to_string_pretty(value).map_err(aether_protocol::ProtocolError::from)?;
    println!("{encoded}");
    Ok(())
}

pub async fn execute_prompt_command(
    socket_path: &Path,
    action: PromptCommand,
) -> Result<(), CliError> {
    match action {
        PromptCommand::Status { json } => run_prompt_status(socket_path, json).await,
        PromptCommand::Sync { json } => run_prompt_sync(socket_path, json).await,
        PromptCommand::Hook { action } => run_prompt_hook(action),
    }
}

async fn run_prompt_status(socket_path: &Path, json: bool) -> Result<(), CliError> {
    let xdg = XdgPaths::from_env()?;
    let paths = ShellHookPaths::from_env()?;
    let (theme_id, mode, _accent) = resolve_active_theme_identity(socket_path, &xdg).await?;
    let profile = resolve_prompt_profile(theme_id.as_str());
    let starship_path = find_binary_in_path("starship");
    let starship_installed = starship_path.is_some();
    let starship_cfg = generated_starship_config_path(&xdg);
    let hooks = inspect_prompt_hooks(&paths);

    let report = PromptStatusReport {
        active_theme: theme_id.as_str().to_owned(),
        mode: prompt_mode_label(mode).to_owned(),
        icon: profile.icon,
        short_name: profile.short_name,
        style: profile.style.as_str().to_owned(),
        starship_installed,
        starship_path: starship_path.map(|p| p.to_string_lossy().into_owned()),
        engine_mode: if starship_installed {
            "starship"
        } else {
            "native_fallback"
        },
        starship_config_path: starship_cfg.to_string_lossy().into_owned(),
        starship_config_exists: starship_cfg.is_file(),
        fallback_zsh_path: generated_prompt_fallback_path(&xdg, aether_core::ManagedShell::Zsh)
            .to_string_lossy()
            .into_owned(),
        fallback_bash_path: generated_prompt_fallback_path(&xdg, aether_core::ManagedShell::Bash)
            .to_string_lossy()
            .into_owned(),
        fallback_fish_path: generated_prompt_fallback_path(&xdg, aether_core::ManagedShell::Fish)
            .to_string_lossy()
            .into_owned(),
        hooks,
    };

    if json {
        let payload = serde_json::json!({
            "active_theme": report.active_theme,
            "mode": report.mode,
            "icon": report.icon,
            "short_name": report.short_name,
            "style": report.style,
            "starship_installed": report.starship_installed,
            "starship_path": report.starship_path,
            "engine_mode": report.engine_mode,
            "starship_config_path": report.starship_config_path,
            "starship_config_exists": report.starship_config_exists,
            "fallback_zsh_path": report.fallback_zsh_path,
            "fallback_bash_path": report.fallback_bash_path,
            "fallback_fish_path": report.fallback_fish_path,
            "hooks": report.hooks,
        });
        print_json_value(&payload)?;
    } else {
        println!(
            "theme={} ({}) icon={} label={} style={} engine={}",
            report.active_theme,
            report.mode,
            report.icon,
            report.short_name,
            report.style,
            report.engine_mode
        );
        if let Some(ref bin) = report.starship_path {
            println!("starship: installed ({bin})");
        } else {
            println!(
                "starship: not installed (using native fallback; optional: sudo pacman -S starship)"
            );
        }
        println!("starship_config: {}", report.starship_config_path);
        for entry in &report.hooks.shells {
            let state = if entry.installed {
                "installed"
            } else {
                "not_installed"
            };
            println!("  {}: {} ({})", entry.shell, state, entry.rc_path);
        }
    }
    Ok(())
}

async fn run_prompt_sync(socket_path: &Path, json: bool) -> Result<(), CliError> {
    let xdg = XdgPaths::from_env()?;
    let (theme_id, mode, accent_hex) = resolve_active_theme_identity(socket_path, &xdg).await?;
    let manifest = load_theme_manifest_for_id(theme_id.as_str());
    let effective_mode = manifest.as_ref().map_or(mode, |m| m.mode);
    let overrides = manifest.as_ref().and_then(|m| m.palette_overrides.as_ref());
    let seed = hex_to_oklch(&accent_hex).unwrap_or(OklchColor::new(0.58, 0.13, 150.0));
    let palette = derive_palette_with_overrides(seed, effective_mode, overrides)?;
    let ctx = TemplateContext::from_palette(&theme_id, effective_mode, &palette);
    let rendered = render_all_templates(&ctx)?;
    write_rendered_templates(&xdg, &rendered)?;
    run_prompt_status(socket_path, json).await
}

fn run_prompt_hook(action: PromptHookCommand) -> Result<(), CliError> {
    let paths = ShellHookPaths::from_env()?;
    match action {
        PromptHookCommand::Install { shell, json } => {
            let target = to_shell_hook_target(shell);
            let status = install_prompt_hook(&paths, target)?;
            if json {
                let val =
                    serde_json::to_value(&status).map_err(aether_protocol::ProtocolError::from)?;
                print_json_value(&val)?;
            } else {
                println!(
                    "prompt hook installed (active_shell={}, active_installed={})",
                    status.active_shell, status.active_installed
                );
            }
            Ok(())
        }
        PromptHookCommand::Uninstall { shell, json } => {
            let target = to_shell_hook_target(shell);
            let status = uninstall_prompt_hook(&paths, target)?;
            if json {
                let val =
                    serde_json::to_value(&status).map_err(aether_protocol::ProtocolError::from)?;
                print_json_value(&val)?;
            } else {
                println!(
                    "prompt hook uninstalled (active_shell={}, active_installed={})",
                    status.active_shell, status.active_installed
                );
            }
            Ok(())
        }
    }
}

async fn resolve_active_theme_identity(
    socket_path: &Path,
    xdg: &XdgPaths,
) -> Result<(ThemeId, ThemeMode, String), CliError> {
    if let Ok(reply) = send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await
        && let IpcEventPayload::FullStateSnapshot { state } = reply.payload
    {
        return Ok((
            state.active_theme,
            state.mode,
            state.accent_color.as_str().to_owned(),
        ));
    }

    if let Ok(raw) = fs::read_to_string(xdg.active_state_path())
        && let Ok(state) = serde_json::from_str::<ActiveState>(&raw)
    {
        return Ok((
            state.active_theme,
            state.mode,
            state.accent_color.as_str().to_owned(),
        ));
    }

    let fallback_id = ThemeId::new("evergreen")?;
    Ok((fallback_id, ThemeMode::Dark, "#22c55e".to_owned()))
}

fn load_theme_manifest_for_id(theme_id: &str) -> Option<ThemeManifest> {
    let mut dirs = Vec::new();
    if let Ok(env_dir) = env::var("AETHER_THEMES_DIR")
        && !env_dir.trim().is_empty()
    {
        dirs.push(PathBuf::from(env_dir));
    }
    if let Ok(cwd) = env::current_dir() {
        dirs.push(cwd.join("themes"));
    }
    if let Ok(xdg_cfg) = env::var("XDG_CONFIG_HOME")
        && !xdg_cfg.trim().is_empty()
    {
        dirs.push(PathBuf::from(xdg_cfg).join("aether/themes"));
    }
    if let Ok(home) = env::var("HOME")
        && !home.trim().is_empty()
    {
        let h = PathBuf::from(home);
        dirs.push(h.join(".config/aether/themes"));
        dirs.push(h.join(".local/share/aether/themes"));
        dirs.push(h.join("aether-engine/themes"));
    }

    for root in dirs {
        let candidate = root.join(theme_id).join("manifest.json");
        if let Ok(raw) = fs::read_to_string(&candidate)
            && let Ok(parsed) = ThemeManifest::from_json_str(&raw)
        {
            return Some(parsed);
        }
    }
    None
}

fn find_binary_in_path(binary: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(binary);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn hex_to_oklch(hex: &str) -> Option<OklchColor> {
    let digits = hex.trim().trim_start_matches('#');
    if digits.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&digits[0..2], 16).ok()?;
    let g = u8::from_str_radix(&digits[2..4], 16).ok()?;
    let b = u8::from_str_radix(&digits[4..6], 16).ok()?;
    Some(RgbColor::new(r, g, b).to_oklch())
}
