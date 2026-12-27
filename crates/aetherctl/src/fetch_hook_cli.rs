use std::path::{Path, PathBuf};

use aether_core::{
    FetchProtocolOverride, ShellHookPaths, inspect_shell_hooks, install_shell_hook,
    uninstall_shell_hook,
};
use aether_protocol::ShellHookTarget;

use crate::cli::{FetchHookCommand, FetchProtocolArg, FetchShellArg, FetchSubcommand};
use crate::client::CliError;
use crate::fetch::{FetchConfig, resolve_active_fetch_asset, run_fetch};

pub struct FetchCliArgs {
    pub action: Option<FetchSubcommand>,
    pub asset: Option<PathBuf>,
    pub loops: u32,
    pub columns: u32,
    pub rows: u32,
    pub static_frame: bool,
    pub protocol: FetchProtocolArg,
    pub no_fastfetch: bool,
}

pub async fn execute_fetch_cli(socket_path: &Path, args: FetchCliArgs) -> Result<(), CliError> {
    if let Some(FetchSubcommand::Hook { action }) = args.action {
        return execute_fetch_hook_command(action);
    }
    let asset_path = match args.asset {
        Some(explicit) => explicit,
        None => resolve_active_fetch_asset(socket_path).await?,
    };
    let protocol_override = match args.protocol {
        FetchProtocolArg::Auto => FetchProtocolOverride::Auto,
        FetchProtocolArg::KittyAnim => FetchProtocolOverride::KittyAnim,
        FetchProtocolArg::KittyStatic => FetchProtocolOverride::KittyStatic,
        FetchProtocolArg::Sixel => FetchProtocolOverride::Sixel,
        FetchProtocolArg::Halfblock => FetchProtocolOverride::HalfBlock,
        FetchProtocolArg::None => FetchProtocolOverride::None,
    };
    let config = FetchConfig {
        asset_path,
        loops: args.loops,
        columns: args.columns,
        rows: args.rows,
        static_frame: args.static_frame,
        protocol_override,
        no_fastfetch: args.no_fastfetch,
    };
    run_fetch(&config).await
}

pub fn execute_fetch_hook_command(action: FetchHookCommand) -> Result<(), CliError> {
    let paths = ShellHookPaths::from_env()?;
    match action {
        FetchHookCommand::Status { json } => {
            let status = inspect_shell_hooks(&paths);
            if json {
                let text = serde_json::to_string_pretty(&status)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{text}");
            } else {
                println!(
                    "Active shell: {} ({})",
                    status.active_shell,
                    if status.active_installed {
                        "installed"
                    } else {
                        "not installed"
                    }
                );
                for entry in &status.shells {
                    let state = if entry.installed {
                        "installed"
                    } else if entry.file_exists {
                        "not installed"
                    } else {
                        "rc missing"
                    };
                    println!("  {:<4} {:<14} {}", entry.shell, state, entry.rc_path);
                }
            }
            Ok(())
        }
        FetchHookCommand::Install { shell } => {
            let target = map_shell_arg(shell);
            let status = install_shell_hook(&paths, target)?;
            let text = serde_json::to_string_pretty(&status)
                .map_err(aether_protocol::ProtocolError::from)?;
            println!("{text}");
            Ok(())
        }
        FetchHookCommand::Uninstall { shell } => {
            let target = map_shell_arg(shell);
            let status = uninstall_shell_hook(&paths, target)?;
            let text = serde_json::to_string_pretty(&status)
                .map_err(aether_protocol::ProtocolError::from)?;
            println!("{text}");
            Ok(())
        }
    }
}

#[must_use]
pub const fn map_shell_arg(arg: FetchShellArg) -> ShellHookTarget {
    match arg {
        FetchShellArg::Auto => ShellHookTarget::Auto,
        FetchShellArg::Zsh => ShellHookTarget::Zsh,
        FetchShellArg::Bash => ShellHookTarget::Bash,
        FetchShellArg::Fish => ShellHookTarget::Fish,
        FetchShellArg::All => ShellHookTarget::All,
    }
}
