use aether_core::{
    ChameleonModeRequest, ChameleonRequest, ThemeVariant, WallpaperThemeRequest,
    derive_chameleon_theme_id, generate_chameleon_theme, generate_theme_from_wallpaper,
    humanize_theme_name, install_verified_theme_package, pack_audited_theme_directory,
    resolve_config_home, theme_audit_limits,
};
use aether_protocol::{
    IpcCommand, IpcRequest, MonitorName, PaletteHarmony, PanelTransitionPreset, SafeRelativePath,
    SoundEffectsMode, SurfaceGrainPreset, SystemSoundEvent, ThemeId, WallpaperTransition,
};

use crate::cli::{
    ChameleonHarmonyArg, ChameleonModeArg, PanelTransitionArg, SoundCommand, SoundEventArg,
    SoundModeArg, SurfaceGrainArg, ThemeCommand, ThemeVariantArg, WallpaperCommand,
};
use crate::client::{CliError, send_ipc_request};
use crate::downloader_http::{
    DownloadRequest, download_and_verify_theme_archive, is_remote_http_url,
};
use crate::print_json;
use crate::theme_selector_tui::{ThemeSelectOptions, run_theme_select};
use crate::themes_cli::{
    InstallConfirmation, ThemeInstallOptions, ThemeVerifyOptions, run_theme_audit, run_theme_build,
    run_theme_install, run_theme_keygen, run_theme_new, run_theme_sign, run_theme_verify,
};

pub(crate) async fn execute_sound_command(
    socket_path: &std::path::Path,
    action: SoundCommand,
) -> Result<(), CliError> {
    let request = match action {
        SoundCommand::Play { event } => {
            let mapped = match event {
                SoundEventArg::Startup => SystemSoundEvent::SessionStartup,
                SoundEventArg::Shutdown => SystemSoundEvent::SessionShutdown,
                SoundEventArg::Lock => SystemSoundEvent::SessionLock,
                SoundEventArg::Volume => SystemSoundEvent::VolumeTick,
                SoundEventArg::Theme => SystemSoundEvent::ThemeChanged,
                SoundEventArg::Overlay => SystemSoundEvent::OverlayOpen,
            };
            IpcRequest::new(IpcCommand::PlaySystemSound { event: mapped })
        }
        SoundCommand::Mode { mode } => {
            let mapped = match mode {
                SoundModeArg::On => SoundEffectsMode::Enabled,
                SoundModeArg::Off => SoundEffectsMode::Muted,
            };
            IpcRequest::new(IpcCommand::SetSoundEffectsMode { mode: mapped })
        }
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

pub(crate) async fn execute_theme_command(
    socket_path: &std::path::Path,
    action: ThemeCommand,
) -> Result<(), CliError> {
    match action {
        ThemeCommand::Apply { theme_id } => {
            let request = IpcRequest::new(IpcCommand::ApplyTheme {
                theme_id: ThemeId::new(theme_id)?,
            });
            let reply = send_ipc_request(socket_path, &request).await?;
            print_json(&reply)?;
        }
        ThemeCommand::Remove { theme_id, json } => {
            crate::store_cli::execute_theme_remove_command(socket_path, theme_id, json).await?;
        }
        ThemeCommand::Prune {
            max_total_mib,
            keep_recent,
            older_than_days,
            no_keep_favorites,
            include_cache,
            dry_run,
            apply,
            json,
        } => {
            let opts = crate::store_cli::ThemePruneCliOptions {
                max_total_mib,
                keep_recent,
                older_than_days,
                no_keep_favorites,
                include_cache,
                dry_run,
                apply,
                json,
            };
            crate::store_cli::execute_theme_prune_command(socket_path, opts).await?;
        }
        ThemeCommand::Quality { action } => {
            crate::store_cli::execute_theme_quality_command(socket_path, action).await?;
        }
        ThemeCommand::Glass { action } => {
            crate::store_cli::execute_theme_glass_command(socket_path, action).await?;
        }
        ThemeCommand::New { theme_id, output } => {
            run_theme_new(&theme_id, &output)?;
        }
        ThemeCommand::Build {
            theme_dir,
            output,
            sign_key,
        } => {
            run_theme_build(&theme_dir, output.as_deref(), sign_key.as_deref())?;
        }
        ThemeCommand::Keygen {
            secret_out,
            public_out,
        } => {
            run_theme_keygen(&secret_out, &public_out)?;
        }
        ThemeCommand::Sign { file, key, output } => {
            run_theme_sign(&file, key.as_deref(), output.as_deref())?;
        }
        ThemeCommand::Verify {
            file,
            signature,
            pubkey,
            pubkey_file,
            sha256,
        } => {
            let options = ThemeVerifyOptions {
                file: &file,
                signature_path: signature.as_deref(),
                pubkey_inline: pubkey.as_deref(),
                pubkey_file: pubkey_file.as_deref(),
                expected_sha256: sha256.as_deref(),
            };
            run_theme_verify(&options)?;
        }
        ThemeCommand::Audit { theme_dir } => {
            run_theme_audit(&theme_dir)?;
        }
        action @ ThemeCommand::Select { .. } => execute_theme_select_command(action).await?,
        action @ ThemeCommand::Chameleon { .. } => {
            execute_theme_chameleon_command(socket_path, action).await?;
        }
        action @ ThemeCommand::FromWallpaper { .. } => {
            execute_theme_from_wallpaper_command(socket_path, action).await?;
        }
        action @ ThemeCommand::Pack { .. } => {
            execute_theme_pack_command(action)?;
        }
        other => execute_theme_distribution_command(other).await?,
    }
    Ok(())
}

async fn execute_theme_select_command(action: ThemeCommand) -> Result<(), CliError> {
    if let ThemeCommand::Select {
        registry,
        target_dir,
        pack,
        themes,
        list_packs,
        json,
        dry_run,
        pubkey,
        pubkey_file,
        allow_unsigned,
        concurrency,
        chunk_size_kib,
    } = action
    {
        run_theme_select(&ThemeSelectOptions {
            registry_path: registry,
            target_dir,
            pack,
            themes,
            list_packs,
            json_output: json,
            dry_run,
            pubkey_inline: pubkey,
            pubkey_file,
            allow_unsigned,
            concurrency,
            chunk_size_kib,
        })
        .await?;
    }
    Ok(())
}

async fn execute_theme_chameleon_command(
    socket_path: &std::path::Path,
    action: ThemeCommand,
) -> Result<(), CliError> {
    if let ThemeCommand::Chameleon {
        image,
        id,
        name,
        mode,
        harmony,
        output,
        dry_run,
        apply,
        json,
    } = action
    {
        let theme_id = match id {
            Some(raw) => aether_core::slugify_theme_id(&raw)?,
            None => match name.as_deref() {
                Some(raw_name) => aether_core::slugify_theme_id(raw_name)?,
                None => derive_chameleon_theme_id(&image)?,
            },
        };
        let display_name = name.unwrap_or_else(|| humanize_theme_name(&theme_id));
        let mode_req = match mode {
            ChameleonModeArg::Auto => ChameleonModeRequest::Auto,
            ChameleonModeArg::Dark => ChameleonModeRequest::Dark,
            ChameleonModeArg::Light => ChameleonModeRequest::Light,
        };
        let harmony_req = match harmony {
            ChameleonHarmonyArg::Monochrome => PaletteHarmony::Monochrome,
            ChameleonHarmonyArg::Analogous => PaletteHarmony::Analogous,
            ChameleonHarmonyArg::Complementary => PaletteHarmony::Complementary,
            ChameleonHarmonyArg::Triadic => PaletteHarmony::Triadic,
        };
        let result = generate_chameleon_theme(&ChameleonRequest {
            image_path: image,
            theme_id: theme_id.clone(),
            name: display_name,
            mode: mode_req,
            harmony: harmony_req,
            output_themes_dir: output,
            dry_run,
        })?;

        if json {
            let rendered = serde_json::to_string_pretty(&result)
                .map_err(aether_protocol::ProtocolError::from)?;
            println!("{rendered}");
        } else {
            println!(
                "chameleon '{}' ({:?}, seed={}, primary={}, apca={:.1}/{:.1}, wrote={}, {:.2} ms)",
                result.theme_id,
                result.mode,
                result.seed_hex,
                result.palette.material.primary.as_str(),
                result.apca.base_text_lc,
                result.apca.min_syntax_lc,
                result.wrote_files,
                result.elapsed_ms
            );
        }

        if apply && !dry_run {
            let request = IpcRequest::new(IpcCommand::ApplyTheme { theme_id });
            let reply = send_ipc_request(socket_path, &request).await?;
            print_json(&reply)?;
        }
    }
    Ok(())
}

async fn execute_theme_from_wallpaper_command(
    socket_path: &std::path::Path,
    action: ThemeCommand,
) -> Result<(), CliError> {
    if let ThemeCommand::FromWallpaper {
        image,
        id,
        name,
        mode,
        variant,
        mascot,
        panel_transition,
        surface_grain,
        apply,
        json,
    } = action
    {
        let theme_id = match id {
            Some(raw) => aether_core::slugify_theme_id(&raw)?,
            None => match name.as_deref() {
                Some(raw_name) => aether_core::slugify_theme_id(raw_name)?,
                None => derive_chameleon_theme_id(&image)?,
            },
        };
        let display_name = name.unwrap_or_else(|| humanize_theme_name(&theme_id));
        let mode_req = match mode {
            ChameleonModeArg::Auto => ChameleonModeRequest::Auto,
            ChameleonModeArg::Dark => ChameleonModeRequest::Dark,
            ChameleonModeArg::Light => ChameleonModeRequest::Light,
        };
        let variant_req = match variant {
            ThemeVariantArg::Balanced => ThemeVariant::Balanced,
            ThemeVariantArg::Vibrant => ThemeVariant::Vibrant,
            ThemeVariantArg::Soft => ThemeVariant::Soft,
        };
        let mascot_theme = match mascot {
            Some(raw) => Some(ThemeId::new(raw)?),
            None => None,
        };
        let panel_req = panel_transition.and_then(|p| match p {
            PanelTransitionArg::Auto | PanelTransitionArg::None => None,
            PanelTransitionArg::PixelDissolve => Some(PanelTransitionPreset::PixelDissolve),
            PanelTransitionArg::InkWipe => Some(PanelTransitionPreset::InkWipe),
            PanelTransitionArg::OrigamiFold => Some(PanelTransitionPreset::OrigamiFold),
            PanelTransitionArg::HoloScan => Some(PanelTransitionPreset::HoloScan),
        });
        let grain_req = surface_grain.and_then(|g| match g {
            SurfaceGrainArg::Auto => None,
            SurfaceGrainArg::None => Some(SurfaceGrainPreset::None),
            SurfaceGrainArg::BayerDither => Some(SurfaceGrainPreset::BayerDither),
            SurfaceGrainArg::PaperFiber => Some(SurfaceGrainPreset::PaperFiber),
            SurfaceGrainArg::FilmSubtle => Some(SurfaceGrainPreset::FilmSubtle),
        });
        let output_root = resolve_config_home()?
            .join("aether")
            .join("themes")
            .join("generated");
        let result = generate_theme_from_wallpaper(&WallpaperThemeRequest {
            image_path: image,
            theme_id: theme_id.clone(),
            name: display_name,
            mode: mode_req,
            variant: variant_req,
            mascot_theme,
            panel_transition: panel_req,
            surface_grain: grain_req,
            output_root,
        })?;
        if json {
            let rendered = serde_json::to_string_pretty(&result)
                .map_err(aether_protocol::ProtocolError::from)?;
            println!("{rendered}");
        } else {
            println!(
                "generated '{}' at {} ({:?}, variant={:?}, apca={:.1})",
                result.theme_id,
                result.theme_dir.display(),
                result.mode,
                result.selected_variant,
                result.apca_lc
            );
        }
        if apply {
            let request = IpcRequest::new(IpcCommand::ApplyTheme { theme_id });
            let reply = send_ipc_request(socket_path, &request).await?;
            print_json(&reply)?;
        }
    }
    Ok(())
}

fn execute_theme_pack_command(action: ThemeCommand) -> Result<(), CliError> {
    if let ThemeCommand::Pack {
        theme_dir,
        out,
        audit_only,
        json,
    } = action
    {
        if audit_only {
            let audit = aether_core::audit_theme_directory_quota(&theme_dir)?;
            if json {
                let rendered = serde_json::to_string_pretty(&audit)
                    .map_err(aether_protocol::ProtocolError::from)?;
                println!("{rendered}");
            } else {
                println!(
                    "audit {} (files={}/{}, bytes={}/{}, symlinks={}, schema_valid={}, violations={})",
                    if audit.is_valid() { "PASS" } else { "FAIL" },
                    audit.file_count,
                    audit.max_files,
                    audit.total_bytes,
                    audit.max_bytes,
                    audit.symlink_count,
                    audit.schema_valid,
                    audit.violations.len()
                );
            }
            if !audit.is_valid() {
                return Err(
                    aether_core::CoreError::ThemeAuditFailed(audit.violations.join("; ")).into(),
                );
            }
            return Ok(());
        }
        let report = pack_audited_theme_directory(&theme_dir, &out)?;
        if json {
            let rendered = serde_json::to_string_pretty(&report)
                .map_err(aether_protocol::ProtocolError::from)?;
            println!("{rendered}");
        } else {
            println!(
                "packed '{}' -> {} (files={}, unpacked={}B, sha256={})",
                report.theme_id,
                report.archive_path.display(),
                report.file_count,
                report.unpacked_bytes,
                report.sha256_hex
            );
        }
    }
    Ok(())
}

async fn execute_theme_distribution_command(action: ThemeCommand) -> Result<(), CliError> {
    match action {
        ThemeCommand::Install {
            source,
            sha256,
            target_dir,
            confirm_install,
            signature,
            pubkey,
            pubkey_file,
            allow_unsigned,
        } => {
            if is_remote_http_url(&source) {
                let stage_dir = target_dir.join(".aether-downloads");
                let dest = stage_dir.join("remote-install.aether.tar.zst");
                let (max_bytes, _) = theme_audit_limits("");
                let mut req = DownloadRequest::with_defaults(source, dest, max_bytes);
                req.expected_sha256 = (!sha256.trim().is_empty()).then_some(sha256);
                req.signature_path = signature;
                req.pubkey_inline = pubkey;
                req.pubkey_file = pubkey_file;
                req.allow_unsigned = allow_unsigned;
                return execute_remote_theme_install(&req, &target_dir).await;
            }
            let confirmation = if confirm_install {
                InstallConfirmation::Preconfirmed
            } else {
                InstallConfirmation::PromptUser
            };
            run_theme_install(&ThemeInstallOptions {
                source: &source,
                expected_sha256: &sha256,
                target_themes_dir: &target_dir,
                confirmation,
                signature_path: signature.as_deref(),
                pubkey_inline: pubkey.as_deref(),
                pubkey_file: pubkey_file.as_deref(),
                allow_unsigned,
            })?;
        }
        ThemeCommand::Fetch {
            url,
            out,
            theme_id,
            blake3,
            sha256,
            signature_url,
            signature,
            pubkey,
            pubkey_file,
            allow_unsigned,
            concurrency,
            chunk_size_kib,
            install_dir,
        } => {
            let (max_bytes, _) = theme_audit_limits(theme_id.as_deref().unwrap_or(""));
            let req = DownloadRequest {
                url,
                dest_path: out,
                max_bytes,
                chunk_size: chunk_size_kib.saturating_mul(1024),
                concurrency,
                max_retries: aether_core::DEFAULT_DOWNLOAD_RETRIES,
                expected_blake3: blake3,
                expected_sha256: sha256,
                signature_url,
                signature_path: signature,
                pubkey_inline: pubkey,
                pubkey_file,
                allow_unsigned,
            };
            execute_theme_fetch(&req, install_dir.as_deref()).await?;
        }
        other => execute_theme_maintenance_command(other)?,
    }
    Ok(())
}

fn execute_theme_maintenance_command(action: ThemeCommand) -> Result<(), CliError> {
    match action {
        ThemeCommand::Dedup {
            theme_dir,
            out,
            dry_run,
            json,
        } => {
            crate::dedup_cli::execute_theme_dedup_command(
                crate::dedup_cli::ThemeDedupCliOptions {
                    theme_dir,
                    output_dir: out,
                    dry_run,
                    json,
                },
            )?;
        }
        ThemeCommand::Update {
            theme_dir,
            from,
            index,
            dry_run,
            apply,
            json,
        } => {
            let mode = if apply && !dry_run {
                aether_core::ThemeDeltaMode::Apply
            } else {
                aether_core::ThemeDeltaMode::DryRun
            };
            crate::delta_cli::execute_theme_update_command(
                crate::delta_cli::ThemeUpdateCliOptions {
                    theme_dir,
                    source_dir: from,
                    index_path: index,
                    mode,
                    json,
                },
            )?;
        }
        _ => {}
    }
    Ok(())
}

async fn execute_remote_theme_install(
    req: &DownloadRequest,
    target_dir: &std::path::Path,
) -> Result<(), CliError> {
    let outcome = download_and_verify_theme_archive(req).await?;
    install_verified_theme_package(target_dir, &outcome.package)?;
    println!(
        "installed remote verified theme '{}' into {} (blake3={})",
        outcome.package.manifest.id,
        target_dir.display(),
        outcome.blake3_hex
    );
    Ok(())
}

async fn execute_theme_fetch(
    req: &DownloadRequest,
    install_dir: Option<&std::path::Path>,
) -> Result<(), CliError> {
    let outcome = download_and_verify_theme_archive(req).await?;
    if let Some(target_dir) = install_dir {
        install_verified_theme_package(target_dir, &outcome.package)?;
    }
    let report = serde_json::json!({
        "theme_id": outcome.package.manifest.id.as_str(),
        "dest_path": outcome.dest_path.display().to_string(),
        "bytes_len": outcome.bytes_len,
        "chunks_total": outcome.chunks_total,
        "chunks_reused": outcome.chunks_reused,
        "used_range": outcome.used_range,
        "blake3": outcome.blake3_hex,
        "sha256": outcome.sha256_hex,
        "installed": install_dir.is_some(),
    });
    let rendered =
        serde_json::to_string_pretty(&report).map_err(aether_protocol::ProtocolError::from)?;
    println!("{rendered}");
    Ok(())
}

pub(crate) async fn execute_wallpaper_command(
    socket_path: &std::path::Path,
    action: WallpaperCommand,
) -> Result<(), CliError> {
    let request = match action {
        WallpaperCommand::Set { monitor, path } => IpcRequest::new(IpcCommand::SetWallpaper {
            monitor: MonitorName::new(monitor)?,
            path: SafeRelativePath::new(path)?,
        }),
        WallpaperCommand::Next { monitor } => IpcRequest::new(IpcCommand::NextWallpaper {
            monitor: monitor.map(MonitorName::new).transpose()?,
        }),
        WallpaperCommand::Transition { mode } => {
            IpcRequest::new(IpcCommand::SetWallpaperTransition {
                transition: mode.parse::<WallpaperTransition>()?,
            })
        }
    };
    let reply = send_ipc_request(socket_path, &request).await?;
    print_json(&reply)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use crate::cli::{
        Cli, Command, SoundCommand, SoundEventArg, SoundModeArg, ThemeCommand, WallpaperCommand,
    };

    #[test]
    fn parses_theme_apply_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "theme", "apply", "evergreen"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Apply { .. }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_wallpaper_set_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "wallpaper", "set", "DP-1", "lluvia.jpg"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Wallpaper {
                    action: WallpaperCommand::Set { .. }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_wallpaper_next_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "wallpaper", "next", "--monitor", "DP-1"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Wallpaper {
                    action: WallpaperCommand::Next { monitor: Some(_) }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_wallpaper_transition_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "wallpaper", "transition", "eclipse_iris"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Wallpaper {
                    action: WallpaperCommand::Transition { .. }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_sound_play_startup_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "sound", "play", "startup"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Sound {
                    action: SoundCommand::Play {
                        event: SoundEventArg::Startup
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_sound_mode_off_subcommand() {
        let parsed = Cli::try_parse_from(["aetherctl", "sound", "mode", "off"]);
        assert!(matches!(
            parsed,
            Ok(Cli {
                command: Command::Sound {
                    action: SoundCommand::Mode {
                        mode: SoundModeArg::Off
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_theme_security_and_audit_subcommands() {
        let keygen = Cli::try_parse_from([
            "aetherctl",
            "theme",
            "keygen",
            "--secret-out",
            "/tmp/test.key",
            "--public-out",
            "/tmp/test.pub",
        ]);
        assert!(matches!(
            keygen,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Keygen { .. }
                },
                ..
            })
        ));

        let sign = Cli::try_parse_from([
            "aetherctl",
            "theme",
            "sign",
            "themes/registry.json",
            "--key",
            "/tmp/test.key",
        ]);
        assert!(matches!(
            sign,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Sign { .. }
                },
                ..
            })
        ));

        let verify = Cli::try_parse_from([
            "aetherctl",
            "theme",
            "verify",
            "themes/registry.json",
            "--pubkey-file",
            "/tmp/test.pub",
        ]);
        assert!(matches!(
            verify,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Verify { .. }
                },
                ..
            })
        ));

        let audit = Cli::try_parse_from(["aetherctl", "theme", "audit", "themes/evergreen"]);
        assert!(matches!(
            audit,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Audit { .. }
                },
                ..
            })
        ));

        let install_unsigned = Cli::try_parse_from([
            "aetherctl",
            "theme",
            "install",
            "evergreen.aether.tar.zst",
            "--sha256",
            "0000000000000000000000000000000000000000000000000000000000000000",
            "--allow-unsigned",
        ]);
        assert!(matches!(
            install_unsigned,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Install {
                        allow_unsigned: true,
                        ..
                    }
                },
                ..
            })
        ));
    }

    #[test]
    fn parses_theme_fetch_and_select_subcommands() {
        let fetch_cmd = Cli::try_parse_from([
            "aetherctl",
            "theme",
            "fetch",
            "https://example.invalid/evergreen.aether.tar.zst",
            "--out",
            "/tmp/evergreen.aether.tar.zst",
            "--concurrency",
            "4",
        ]);
        assert!(matches!(
            fetch_cmd,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Fetch { concurrency: 4, .. }
                },
                ..
            })
        ));

        let select_cmd = Cli::try_parse_from([
            "aetherctl",
            "theme",
            "select",
            "--pack",
            "essentials",
            "--dry-run",
            "--json",
        ]);
        assert!(matches!(
            select_cmd,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Select {
                        dry_run: true,
                        json: true,
                        ..
                    }
                },
                ..
            })
        ));

        let chameleon_cmd = Cli::try_parse_from([
            "aetherctl",
            "theme",
            "chameleon",
            "wallpaper.png",
            "--mode",
            "dark",
            "--harmony",
            "triadic",
            "--dry-run",
            "--json",
        ]);
        assert!(matches!(
            chameleon_cmd,
            Ok(Cli {
                command: Command::Theme {
                    action: ThemeCommand::Chameleon {
                        dry_run: true,
                        json: true,
                        ..
                    }
                },
                ..
            })
        ));

        let doctor_fix_cmd =
            Cli::try_parse_from(["aetherctl", "doctor", "--fix", "--dry-run", "--json"]);
        assert!(matches!(
            doctor_fix_cmd,
            Ok(Cli {
                command: Command::Doctor {
                    fix: true,
                    dry_run: true,
                    yes: false,
                    scan_conflicts: false,
                    json: true,
                },
                ..
            })
        ));
    }
}
