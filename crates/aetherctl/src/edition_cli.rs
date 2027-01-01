use std::path::Path;

use aether_core::{
    EditionEnvSnapshot, all_edition_profiles, profile_for_edition, resolve_edition_from_env,
};
use aether_protocol::{
    ActiveState, EditionId, EditionProfile, IpcCommand, IpcEventPayload, IpcRequest,
};
use clap::Subcommand;
use serde_json::json;

use crate::client::{CliError, send_ipc_request};

#[derive(Debug, Clone, Subcommand)]
pub enum EditionCommand {
    Status {
        #[arg(long)]
        json: bool,
    },
    List {
        #[arg(long)]
        json: bool,
    },
}

pub async fn execute_edition_command(
    socket_path: &Path,
    action: EditionCommand,
) -> Result<(), CliError> {
    let live_state = fetch_live_state(socket_path).await;
    let active_edition = resolve_active_edition(live_state.as_ref());
    let active_profile = active_edition.and_then(|id| {
        live_state
            .as_ref()
            .and_then(|s| s.edition_profile.clone())
            .or_else(|| Some(profile_for_edition(id)))
    });
    match action {
        EditionCommand::Status { json } => print_status(
            active_edition,
            active_profile.as_ref(),
            live_state.is_some(),
            json,
        ),
        EditionCommand::List { json } => print_list(active_edition, json),
    }
}

#[must_use]
pub fn resolve_active_edition(live_state: Option<&ActiveState>) -> Option<EditionId> {
    live_state
        .and_then(|state| state.active_edition)
        .or_else(|| resolve_edition_from_env(&EditionEnvSnapshot::from_process_env()))
}

#[must_use]
pub fn edition_summary_fields(edition: Option<EditionId>) -> (Option<String>, Option<String>) {
    let id = edition.map(|e| e.slug().to_owned());
    let tier = edition.map(|e| tier_label(e.tier()).to_owned());
    (id, tier)
}

async fn fetch_live_state(socket_path: &Path) -> Option<ActiveState> {
    match send_ipc_request(socket_path, &IpcRequest::new(IpcCommand::GetState)).await {
        Ok(reply) => match reply.payload {
            IpcEventPayload::FullStateSnapshot { state } => Some(*state),
            _ => None,
        },
        Err(_) => None,
    }
}

#[must_use]
pub fn generated_bridge_path_for(edition: EditionId) -> Option<&'static str> {
    match edition {
        EditionId::Niri => Some("niri_aether.kdl"),
        EditionId::Sway | EditionId::SwayFx => Some("sway/aether-theme.conf"),
        EditionId::Labwc => Some("labwc/themerc-override"),
        EditionId::Mangowc => Some("mangowc/aether-theme.conf"),
        EditionId::River => Some("river/aether-theme.sh"),
        EditionId::I3 => Some("i3/aether-theme.conf"),
        EditionId::Bspwm => Some("bspwm/aether-theme.sh"),
        EditionId::Openbox => Some("openbox/Aether/openbox-3/themerc"),
        EditionId::Qtile => Some("qtile/aether_palette.py"),
        EditionId::Awesome => Some("awesome/aether_theme.lua"),
        EditionId::Hyprland => None,
    }
}

fn print_status(
    active_edition: Option<EditionId>,
    profile: Option<&EditionProfile>,
    daemon_online: bool,
    json_out: bool,
) -> Result<(), CliError> {
    if json_out {
        let (slug, tier) = edition_summary_fields(active_edition);
        let bridge_path = active_edition.and_then(generated_bridge_path_for);
        let requires_wayland_shell = profile.map(|p| p.capabilities.layer_shell);
        let payload = json!({
            "daemon_online": daemon_online,
            "active_edition": slug,
            "edition_tier": tier,
            "generated_bridge_path": bridge_path,
            "requires_wayland_shell": requires_wayland_shell,
            "edition_profile": profile,
        });
        let rendered =
            serde_json::to_string_pretty(&payload).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
        return Ok(());
    }
    match profile {
        Some(p) => {
            println!("Active Edition: {} ({})", p.slug, tier_label(p.tier));
            println!(
                "  bar={:?}  workspace={:?}  dock={:?}  motion={:?}  surface={:?}",
                p.bar, p.workspace, p.dock, p.motion, p.surface
            );
            println!(
                "  layer_shell={}  blur={}  hyprcursor={}  native_ipc_theme={}  external_bar_preserved={}",
                p.capabilities.layer_shell,
                p.capabilities.blur,
                p.capabilities.hyprcursor,
                p.capabilities.native_ipc_theme,
                p.capabilities.external_bar_preserved
            );
        }
        None => {
            println!("Active Edition: none detected");
        }
    }
    Ok(())
}

fn print_list(active_edition: Option<EditionId>, json_out: bool) -> Result<(), CliError> {
    let profiles = all_edition_profiles();
    if json_out {
        let (slug, tier) = edition_summary_fields(active_edition);
        let payload = json!({
            "active_edition": slug,
            "edition_tier": tier,
            "editions": profiles,
        });
        let rendered =
            serde_json::to_string_pretty(&payload).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
        return Ok(());
    }
    println!("{:<2} {:<16} {:<22} Philosophy", "A", "Slug", "Tier");
    println!("{:<2} {:<16} {:<22} ----------", "-", "----", "----");
    for profile in profiles {
        let marker = if Some(profile.id) == active_edition {
            "*"
        } else {
            " "
        };
        println!(
            "{marker:<2} {:<16} {:<22} bar={:?} ws={:?} dock={:?} motion={:?}",
            profile.slug,
            tier_label(profile.tier),
            profile.bar,
            profile.workspace,
            profile.dock,
            profile.motion
        );
    }
    Ok(())
}

const fn tier_label(tier: aether_protocol::EditionTier) -> &'static str {
    match tier {
        aether_protocol::EditionTier::Tier1FullWayland => "tier1_full_wayland",
        aether_protocol::EditionTier::Tier2WlrootsWayland => "tier2_wlroots_wayland",
        aether_protocol::EditionTier::Tier3ThemeBridge => "tier3_theme_bridge",
    }
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::cli::{Cli, Command};

    use super::{EditionCommand, edition_summary_fields};
    use aether_protocol::EditionId;

    #[test]
    fn parses_edition_status_and_list_subcommands() {
        let status = Cli::try_parse_from(["aetherctl", "edition", "status", "--json"]);
        assert!(matches!(
            status,
            Ok(Cli {
                command: Command::Edition {
                    action: EditionCommand::Status { json: true },
                },
                ..
            })
        ));
        let list = Cli::try_parse_from(["aetherctl", "edition", "list"]);
        assert!(matches!(
            list,
            Ok(Cli {
                command: Command::Edition {
                    action: EditionCommand::List { json: false },
                },
                ..
            })
        ));
        let (slug, tier) = edition_summary_fields(Some(EditionId::Hyprland));
        assert_eq!(slug.as_deref(), Some("aether-hy"));
        assert_eq!(tier.as_deref(), Some("tier1_full_wayland"));
    }

    #[test]
    fn tier3_editions_report_isolated_bridge_paths_and_tier() {
        let cases = [
            (EditionId::I3, "aether-i3", "i3/aether-theme.conf"),
            (EditionId::Bspwm, "aether-bspwm", "bspwm/aether-theme.sh"),
            (
                EditionId::Openbox,
                "aether-openbox",
                "openbox/Aether/openbox-3/themerc",
            ),
            (EditionId::Qtile, "aether-qtile", "qtile/aether_palette.py"),
            (
                EditionId::Awesome,
                "aether-awesome",
                "awesome/aether_theme.lua",
            ),
        ];
        for (id, expected_slug, expected_path) in cases {
            let (slug, tier) = edition_summary_fields(Some(id));
            assert_eq!(slug.as_deref(), Some(expected_slug));
            assert_eq!(tier.as_deref(), Some("tier3_theme_bridge"));
            assert_eq!(super::generated_bridge_path_for(id), Some(expected_path));
            let profile = aether_core::profile_for_edition(id);
            assert!(!profile.capabilities.layer_shell);
        }
    }
}
