use std::path::Path;

use aether_protocol::{IpcCommand, IpcEventPayload, IpcRequest, OverlayVisibility};
use clap::Subcommand;

use crate::client::{CliError, send_ipc_request};
use crate::print_json;

#[derive(Debug, Clone, Subcommand)]
pub enum StoreCommand {
    Toggle,
    Open,
    Close,
    List {
        #[arg(long, default_value_t = 0)]
        page: u32,
        #[arg(long, default_value_t = 24)]
        page_size: u32,
        #[arg(long)]
        mode: Option<String>,
        #[arg(long)]
        installed: Option<String>,
        #[arg(long)]
        source: Option<String>,
        #[arg(long)]
        query: Option<String>,
        #[arg(long)]
        json: bool,
    },
}

pub(crate) async fn execute_store_command(
    socket_path: &Path,
    action: StoreCommand,
) -> Result<(), CliError> {
    let cmd = match &action {
        StoreCommand::Toggle => IpcCommand::ToggleStore,
        StoreCommand::Open => IpcCommand::SetStoreOverlay {
            state: OverlayVisibility::Visible,
        },
        StoreCommand::Close => IpcCommand::SetStoreOverlay {
            state: OverlayVisibility::Hidden,
        },
        StoreCommand::List {
            page,
            page_size,
            mode,
            installed,
            source,
            query,
            ..
        } => IpcCommand::GetStoreCatalog {
            page: *page,
            page_size: *page_size,
            filter_mode: mode.clone(),
            filter_installed: installed.clone(),
            filter_source: source.clone(),
            query: query.clone(),
        },
    };
    let request = IpcRequest::new(cmd);
    let event = send_ipc_request(socket_path, &request).await?;
    match action {
        StoreCommand::List { json: true, .. } => {
            print_json(&event)?;
        }
        StoreCommand::List { json: false, .. } => {
            if let IpcEventPayload::StoreCatalogReady {
                items,
                total_matching,
                total_catalog,
                installed_count,
                ..
            } = event.payload
            {
                println!("store={installed_count}/{total_catalog} matching={total_matching}");
                for item in items {
                    let flag = if item.is_active {
                        "active"
                    } else if item.installed {
                        "installed"
                    } else {
                        "available"
                    };
                    println!("{}  {}  {}  {}", item.id, item.mode, item.source, flag);
                }
            }
        }
        _ => {
            print_json(&event)?;
        }
    }
    Ok(())
}

pub(crate) async fn execute_theme_remove_command(
    socket_path: &Path,
    theme_id: String,
    json: bool,
) -> Result<(), CliError> {
    let request = IpcRequest::new(IpcCommand::RemoveInstalledTheme { theme_id });
    let event = send_ipc_request(socket_path, &request).await?;
    let mut failed = false;
    if let IpcEventPayload::StoreActionCompleted { ref outcome } = event.payload {
        failed = !outcome.ok;
        if json {
            print_json(&event)?;
        } else {
            println!("[{}] {}", outcome.code, outcome.message);
        }
    } else {
        print_json(&event)?;
    }
    if failed {
        return Err(CliError::Localized(String::from("theme removal refused")));
    }
    Ok(())
}
