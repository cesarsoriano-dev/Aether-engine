use std::path::Path;

use aether_core::{
    WorkspaceProfile, XdgPaths, delete_workspace_profile, load_or_seed_vault,
    save_workspace_profile, switch_workspace_profile, validate_profile_id, vault_store_path,
};
use aether_protocol::{IpcCommand, IpcRequest, PerformanceProfile, ThemeId};
use clap::Subcommand;

use crate::client::{CliError, send_ipc_request};
use crate::print_json;

#[derive(Debug, Subcommand)]
pub enum ProfileCommand {
    Eco,
    Balanced,
    Performance,
    List {
        #[arg(long)]
        json: bool,
    },
    Save {
        name: String,
        #[arg(long)]
        label: Option<String>,
        #[arg(long, default_value = "evergreen")]
        theme: String,
        #[arg(long, default_value = "balanced")]
        power: String,
        #[arg(long)]
        widgets: Vec<String>,
        #[arg(long)]
        apps: Vec<String>,
        #[arg(long, default_value = "tiling")]
        layout: String,
        #[arg(long)]
        json: bool,
    },
    Switch {
        name: String,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
    Delete {
        name: String,
        #[arg(long)]
        json: bool,
    },
}

pub(crate) async fn execute_profile_subcommand(
    socket_path: &Path,
    action: ProfileCommand,
) -> Result<(), CliError> {
    match action {
        ProfileCommand::Eco => set_power_profile(socket_path, PerformanceProfile::PowerSaver).await,
        ProfileCommand::Balanced => {
            set_power_profile(socket_path, PerformanceProfile::Balanced).await
        }
        ProfileCommand::Performance => {
            set_power_profile(socket_path, PerformanceProfile::Performance).await
        }
        ProfileCommand::List { json } => run_vault_list(json),
        ProfileCommand::Save {
            name,
            label,
            theme,
            power,
            widgets,
            apps,
            layout,
            json,
        } => {
            let id = validate_profile_id(&name)?;
            let profile = WorkspaceProfile {
                name: label.unwrap_or_else(|| id.clone()),
                id,
                theme_id: theme,
                performance_profile: parse_power_profile(&power),
                widgets,
                apps,
                layout,
                builtin: false,
                launcher_style: None,
            };
            run_vault_save(profile, json)
        }
        ProfileCommand::Switch {
            name,
            dry_run,
            json,
        } => run_vault_switch(socket_path, &name, dry_run, json).await,
        ProfileCommand::Delete { name, json } => run_vault_delete(&name, json),
    }
}

async fn set_power_profile(
    socket_path: &Path,
    profile: PerformanceProfile,
) -> Result<(), CliError> {
    let request = IpcRequest::new(IpcCommand::SetPerformanceProfile { profile });
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

fn parse_power_profile(raw: &str) -> PerformanceProfile {
    match raw.trim().to_ascii_lowercase().as_str() {
        "eco" | "power-saver" | "power_saver" => PerformanceProfile::PowerSaver,
        "performance" | "perf" => PerformanceProfile::Performance,
        _ => PerformanceProfile::Balanced,
    }
}

fn run_vault_list(json: bool) -> Result<(), CliError> {
    let xdg = XdgPaths::from_env()?;
    let store = load_or_seed_vault(&vault_store_path(&xdg))?;
    if json {
        let rendered =
            serde_json::to_string_pretty(&store).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
        return Ok(());
    }
    for profile in &store.profiles {
        let marker = if store.active_profile_id.as_deref() == Some(profile.id.as_str()) {
            "*"
        } else {
            " "
        };
        println!(
            "{marker} {:<16} {:<16} theme={:<18} layout={}",
            profile.id, profile.name, profile.theme_id, profile.layout
        );
    }
    Ok(())
}

fn run_vault_save(profile: WorkspaceProfile, json: bool) -> Result<(), CliError> {
    let xdg = XdgPaths::from_env()?;
    let saved_id = profile.id.clone();
    let store = save_workspace_profile(&vault_store_path(&xdg), profile)?;
    if json {
        let rendered =
            serde_json::to_string_pretty(&store).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
    } else {
        println!("saved workspace profile '{saved_id}'");
    }
    Ok(())
}

async fn run_vault_switch(
    socket_path: &Path,
    name: &str,
    dry_run: bool,
    json: bool,
) -> Result<(), CliError> {
    let xdg = XdgPaths::from_env()?;
    let path = vault_store_path(&xdg);
    let profile = if dry_run {
        let id = validate_profile_id(name)?;
        let store = load_or_seed_vault(&path)?;
        store
            .profiles
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| aether_core::CoreError::Io {
                path: path.clone(),
                source: std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    format!("workspace profile '{id}' not found"),
                ),
            })?
    } else {
        switch_workspace_profile(&path, name)?
    };

    let mut applied_live = false;
    if !dry_run {
        if let Ok(theme_id) = ThemeId::new(&profile.theme_id) {
            let _ = send_ipc_request(
                socket_path,
                &IpcRequest::new(IpcCommand::ApplyTheme { theme_id }),
            )
            .await;
        }
        if send_ipc_request(
            socket_path,
            &IpcRequest::new(IpcCommand::SetPerformanceProfile {
                profile: profile.performance_profile,
            }),
        )
        .await
        .is_ok()
        {
            applied_live = true;
        }
    }

    if json {
        let payload = serde_json::json!({
            "profile": profile,
            "dry_run": dry_run,
            "applied_live": applied_live,
        });
        let rendered =
            serde_json::to_string_pretty(&payload).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
    } else {
        println!(
            "profile '{}' -> theme={} layout={} live={applied_live}",
            profile.id, profile.theme_id, profile.layout
        );
    }
    Ok(())
}

fn run_vault_delete(name: &str, json: bool) -> Result<(), CliError> {
    let xdg = XdgPaths::from_env()?;
    let store = delete_workspace_profile(&vault_store_path(&xdg), name)?;
    if json {
        let rendered =
            serde_json::to_string_pretty(&store).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
    } else {
        println!("deleted workspace profile '{name}'");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::cli::{Cli, Command};

    use super::ProfileCommand;

    #[test]
    fn parses_profile_vault_subcommands_and_legacy_power_profiles() {
        let eco = Cli::try_parse_from(["aetherctl", "profile", "eco"]);
        assert!(matches!(
            eco,
            Ok(Cli {
                command: Command::Profile {
                    action: ProfileCommand::Eco
                },
                ..
            })
        ));

        let list = Cli::try_parse_from(["aetherctl", "profile", "list", "--json"]);
        assert!(matches!(
            list,
            Ok(Cli {
                command: Command::Profile {
                    action: ProfileCommand::List { json: true }
                },
                ..
            })
        ));

        let save = Cli::try_parse_from([
            "aetherctl",
            "profile",
            "save",
            "work",
            "--theme",
            "kernel-dev",
        ]);
        assert!(matches!(
            save,
            Ok(Cli {
                command: Command::Profile {
                    action: ProfileCommand::Save { .. }
                },
                ..
            })
        ));

        let switch =
            Cli::try_parse_from(["aetherctl", "profile", "switch", "rust-dev", "--dry-run"]);
        assert!(matches!(
            switch,
            Ok(Cli {
                command: Command::Profile {
                    action: ProfileCommand::Switch { dry_run: true, .. }
                },
                ..
            })
        ));

        let del = Cli::try_parse_from(["aetherctl", "profile", "delete", "work"]);
        assert!(matches!(
            del,
            Ok(Cli {
                command: Command::Profile {
                    action: ProfileCommand::Delete { .. }
                },
                ..
            })
        ));
    }
}
