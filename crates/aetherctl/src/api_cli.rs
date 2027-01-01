use std::env;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
#[cfg(unix)]
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use aether_core::LocalApiConfig;
use aether_protocol::{IpcCommand, IpcEventPayload, IpcRequest};

use crate::cli::ApiCommand;
use crate::client::{CliError, send_ipc_request};

const TOKEN_ENTROPY_BYTES: usize = 32;
const ALLOWLISTED_ROUTES: [&str; 3] = ["/v1/status", "/v1/theme", "/v1/ws"];

pub async fn execute_api_command(socket_path: &Path, action: ApiCommand) -> Result<(), CliError> {
    match action {
        ApiCommand::Status { json } => run_status(socket_path, json).await,
        ApiCommand::GenerateToken { save, json } => run_generate_token(save, json),
    }
}

fn resolve_config_home() -> PathBuf {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME")
        && !xdg.trim().is_empty()
    {
        return PathBuf::from(xdg);
    }
    env::var("HOME").map_or_else(
        |_| PathBuf::from(".config"),
        |home| PathBuf::from(home).join(".config"),
    )
}

fn load_local_api_config(config_home: &Path) -> LocalApiConfig {
    let path = config_home.join("aether").join("local-api.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<LocalApiConfig>(&raw).ok())
        .unwrap_or_default()
}

async fn run_status(socket_path: &Path, json_out: bool) -> Result<(), CliError> {
    let config_home = resolve_config_home();
    let config = load_local_api_config(&config_home);
    let enabled = match send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await
    {
        Ok(reply) => match reply.payload {
            IpcEventPayload::FullStateSnapshot { state } => state.local_api_enabled,
            _ => config.enabled,
        },
        Err(_) => false,
    };

    if json_out {
        let payload = serde_json::json!({
            "enabled": enabled,
            "configured": config.enabled,
            "bind_addr": config.bind_addr,
            "port": config.port,
            "routes": ALLOWLISTED_ROUTES,
            "token_present": config_home.join("aether").join("local-api.token").is_file(),
        });
        let rendered =
            serde_json::to_string_pretty(&payload).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
    } else {
        println!(
            "Local API: {} ({}:{})",
            if enabled { "enabled" } else { "disabled" },
            config.bind_addr,
            config.port
        );
        println!("Routes: {}", ALLOWLISTED_ROUTES.join(", "));
    }
    Ok(())
}

fn read_os_entropy_hex() -> Result<String, CliError> {
    let mut file = fs::File::open("/dev/urandom").map_err(|source| aether_core::CoreError::Io {
        path: PathBuf::from("/dev/urandom"),
        source,
    })?;
    let mut bytes = [0u8; TOKEN_ENTROPY_BYTES];
    file.read_exact(&mut bytes)
        .map_err(|source| aether_core::CoreError::Io {
            path: PathBuf::from("/dev/urandom"),
            source,
        })?;
    let mut hex = String::with_capacity(TOKEN_ENTROPY_BYTES * 2);
    for byte in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut hex, "{byte:02x}");
    }
    Ok(hex)
}

fn write_secret_file_0600(path: &Path, content: &str) -> Result<(), CliError> {
    let parent = path.parent().ok_or_else(|| aether_core::CoreError::Io {
        path: path.to_path_buf(),
        source: std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "local-api token path has no parent",
        ),
    })?;
    fs::create_dir_all(parent).map_err(|source| aether_core::CoreError::Io {
        path: parent.to_path_buf(),
        source,
    })?;
    let tmp_path = parent.join(".local-api.token.tmp");
    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    opts.mode(0o600);
    let mut file = opts
        .open(&tmp_path)
        .map_err(|source| aether_core::CoreError::Io {
            path: tmp_path.clone(),
            source,
        })?;
    file.write_all(content.as_bytes())
        .and_then(|()| file.write_all(b"\n"))
        .and_then(|()| file.sync_all())
        .map_err(|source| aether_core::CoreError::Io {
            path: tmp_path.clone(),
            source,
        })?;
    fs::rename(&tmp_path, path).map_err(|source| aether_core::CoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

fn run_generate_token(save: bool, json_out: bool) -> Result<(), CliError> {
    let token = read_os_entropy_hex()?;
    if save {
        let token_path = resolve_config_home().join("aether").join("local-api.token");
        write_secret_file_0600(&token_path, &token)?;
        if json_out {
            let payload = serde_json::json!({
                "saved": true,
                "path": token_path.display().to_string(),
                "mode": "0600",
            });
            let rendered = serde_json::to_string_pretty(&payload)
                .map_err(aether_protocol::ProtocolError::from)?;
            println!("{rendered}");
        } else {
            println!("Saved token to {} (mode 0600)", token_path.display());
        }
        return Ok(());
    }

    if json_out {
        let payload = serde_json::json!({
            "saved": false,
            "token": token,
        });
        let rendered =
            serde_json::to_string_pretty(&payload).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
    } else {
        println!("{token}");
    }
    Ok(())
}
