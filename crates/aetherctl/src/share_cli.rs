use aether_core::{
    CoreError, RiceShareProfile, decode_share_rice_uri, encode_share_rice_uri,
    render_share_rice_block_preview,
};
use aether_protocol::{
    BarMaterialMode, BarPosition, BarStyle, BarSurfaceMode, DockVisibilityMode, MotionPreference,
    UiLanguage,
};
use clap::Subcommand;

use crate::client::CliError;

#[derive(Debug, Subcommand)]
pub enum ShareCommand {
    Export {
        #[arg(long)]
        theme: String,
        #[arg(long, default_value = "top")]
        bar_pos: String,
        #[arg(long, default_value = "islands")]
        bar_style: String,
        #[arg(long, default_value = "theme")]
        surface_mode: String,
        #[arg(long, default_value = "theme")]
        bar_material: String,
        #[arg(long, default_value = "intellihide")]
        dock: String,
        #[arg(long, default_value = "full")]
        motion: String,
        #[arg(long, default_value = "en")]
        lang: String,
        #[arg(long)]
        radius: Option<u16>,
        #[arg(long)]
        blur: Option<u8>,
        #[arg(long)]
        accent: Option<String>,
        #[arg(long)]
        qr: bool,
        #[arg(long)]
        json: bool,
    },
    Import {
        uri: String,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        json: bool,
    },
}

pub(crate) fn execute_share_command(action: ShareCommand) -> Result<(), CliError> {
    match action {
        ShareCommand::Export {
            theme,
            bar_pos,
            bar_style,
            surface_mode,
            bar_material,
            dock,
            motion,
            lang,
            radius,
            blur,
            accent,
            qr,
            json,
        } => {
            let profile = RiceShareProfile {
                theme_id: theme,
                bar_position: bar_pos.parse::<BarPosition>()?,
                bar_style: bar_style.parse::<BarStyle>()?,
                bar_surface_mode: surface_mode.parse::<BarSurfaceMode>()?,
                bar_material_mode: bar_material.parse::<BarMaterialMode>()?,
                dock_mode: dock.parse::<DockVisibilityMode>()?,
                motion: motion.parse::<MotionPreference>()?,
                language: lang.parse::<UiLanguage>()?,
                rounding_px: radius,
                blur_size: blur,
                accent_override: accent,
            };
            let uri = encode_share_rice_uri(&profile)?;
            let preview = qr.then(|| render_share_rice_block_preview(&uri));
            if json {
                let payload = serde_json::json!({
                    "uri": uri,
                    "profile": profile,
                    "preview": preview,
                });
                let rendered = serde_json::to_string_pretty(&payload)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{rendered}");
            } else {
                println!("{uri}");
                if let Some(block) = preview {
                    println!("{block}");
                }
            }
            Ok(())
        }
        ShareCommand::Import { uri, dry_run, json } => {
            if !dry_run {
                return Err(CoreError::InvalidAetherUri(
                    "pass --dry-run to validate and preview an imported share URI safely"
                        .to_owned(),
                )
                .into());
            }
            let decoded = decode_share_rice_uri(&uri)?;
            if json {
                let rendered = serde_json::to_string_pretty(&decoded)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{rendered}");
            } else {
                println!(
                    "version={} theme={} dropped={}",
                    decoded.version,
                    decoded.profile.theme_id,
                    decoded.dropped_unsafe_fields.len()
                );
            }
            Ok(())
        }
    }
}
