use std::env;
use std::process::{Command, Stdio};

use aether_core::{
    TabletBackendKind, XdgPaths, build_tablet_apply_plan, load_or_seed_tablet_profiles,
    select_tablet_backend, tablet_profiles_store_path, write_tablet_profile_atomic,
};
use clap::Subcommand;

use crate::client::CliError;

#[derive(Debug, Subcommand)]
pub enum TabletCommand {
    List {
        #[arg(long)]
        json: bool,
    },
    Apply {
        app: String,
        #[arg(long)]
        device: Option<String>,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
}

fn binary_exists(bin: &str) -> bool {
    let Some(path_var) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&path_var).any(|dir| dir.join(bin).is_file())
}

pub(crate) fn execute_tablet_command(action: TabletCommand) -> Result<(), CliError> {
    let xdg = XdgPaths::from_env()?;
    let store_path = tablet_profiles_store_path(&xdg);
    let profiles = load_or_seed_tablet_profiles(&store_path)?;

    match action {
        TabletCommand::List { json } => {
            if json {
                let rendered = serde_json::to_string_pretty(&profiles)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{rendered}");
                return Ok(());
            }
            for profile in &profiles {
                println!(
                    "{:<12} {:<12} area={}% bindings={}",
                    profile.app_id,
                    profile.label,
                    profile.active_area_percent,
                    profile.bindings.len()
                );
            }
            Ok(())
        }
        TabletCommand::Apply {
            app,
            device,
            dry_run,
            json,
        } => {
            let target_id = app.trim().to_ascii_lowercase();
            let Some(profile) = profiles.iter().find(|p| p.app_id == target_id) else {
                return Err(aether_core::CoreError::CatalogError(format!(
                    "tablet profile '{app}' not found"
                ))
                .into());
            };
            let backend = select_tablet_backend(binary_exists("otd"), binary_exists("xsetwacom"));
            let plan = build_tablet_apply_plan(&xdg, profile, backend, device.as_deref())?;
            let mut applied_commands = 0usize;
            if !dry_run {
                write_tablet_profile_atomic(&plan.profile_json_path, profile)?;
                if backend != TabletBackendKind::ProfileJsonOnly {
                    for argv in &plan.commands {
                        if let Some((program, args)) = argv.split_first()
                            && Command::new(program)
                                .args(args)
                                .stdin(Stdio::null())
                                .stdout(Stdio::null())
                                .stderr(Stdio::null())
                                .status()
                                .is_ok_and(|s| s.success())
                        {
                            applied_commands += 1;
                        }
                    }
                }
            }
            if json {
                let payload = serde_json::json!({
                    "plan": plan,
                    "dry_run": dry_run,
                    "applied_commands": applied_commands,
                });
                let rendered = serde_json::to_string_pretty(&payload)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{rendered}");
            } else {
                println!(
                    "tablet profile '{}' backend={:?} dry_run={dry_run} applied={applied_commands}",
                    plan.app_id, plan.backend
                );
            }
            Ok(())
        }
    }
}
