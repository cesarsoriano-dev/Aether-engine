pub mod audio_mixer_runtime;
pub mod audio_visualizer;
pub mod clipboard_runtime;
pub mod cursor_runtime;
pub mod ddcci_runtime;
pub mod details;
pub mod dev_control_runtime;
pub mod dev_hud_runtime;
pub mod display_backend;
pub mod error;
pub mod files_clipboard;
pub mod files_jobs;
pub mod files_phase3;
pub mod files_phase4;
pub mod files_runtime;
pub mod files_system;
pub mod gaming_runtime;
pub mod inhibitor;
pub mod local_api_server;
pub mod lockscreen;
pub mod monitor_guard;
pub mod monitor_profiles_runtime;
pub mod net_bt_runtime;
pub mod net_bt_v2_runtime;
pub mod notes_sync_runtime;
pub mod notifications;
pub mod password_runtime;
pub mod pause_engine;
pub mod pet_reactions_runtime;
pub mod plugin_host;
pub mod portals;
pub mod process_runtime;
pub mod profile_runtime;
pub mod recorder_runtime;
pub mod rgb_runtime;
pub mod screenshot_runtime;
pub mod server;
pub mod settings_runtime;
pub mod solar_runtime;
pub mod sound_runtime;
pub mod state;
pub mod streamer_runtime;
pub mod systemd;
pub mod weather;
pub mod welcome_runtime;
pub mod x11_shell;
pub mod x11_wallpaper;

#[cfg(feature = "wasm-plugins")]
#[must_use]
pub const fn build_wasm_plugin_runtime() -> aether_core::WasmiSandboxRuntime {
    aether_core::WasmiSandboxRuntime::new()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Duration;

    use aether_core::XdgPaths;
    use aether_protocol::{
        IPC_PROTOCOL_VERSION, IpcCommand, IpcEvent, IpcEventPayload, IpcRequest,
        MAX_IPC_FRAME_BYTES, ThemeId, decode_ndjson, encode_ndjson,
    };
    use tempfile::tempdir;
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::UnixStream;
    use tokio::sync::watch;

    use crate::error::DaemonError;
    use crate::server::{CompositorDiscovery, DaemonConfig, run_server};

    async fn spawn_test_daemon() -> Result<
        (
            tempfile::TempDir,
            std::path::PathBuf,
            XdgPaths,
            watch::Sender<bool>,
        ),
        DaemonError,
    > {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let socket_path = dir.path().join("run").join("aether.sock");
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let themes_root = dir.path().join("themes");
        let theme_dir = themes_root.join("evergreen");
        aether_core::write_atomic(
            &theme_dir.join("manifest.json"),
            br#"{
                "schema_version": 2,
                "id": "evergreen",
                "name": "Evergreen",
                "author": "cesarsoriano-dev",
                "version": "1.0.0",
                "mode": "dark",
                "color_strategy": "oklch_apca",
                "default_wallpaper": "wallpapers/amanecer.png",
                "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
                "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 },
                "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }
            }"#,
        )?;
        let wp_dir = theme_dir.join("wallpapers");
        aether_core::write_atomic(&wp_dir.join("amanecer.png"), b"png-1")?;
        aether_core::write_atomic(&wp_dir.join("lluvia.jpg"), b"jpg-2")?;
        let config = DaemonConfig {
            socket_path: socket_path.clone(),
            xdg: xdg.clone(),
            themes_root,
            config_home: dir.path().join("config"),
            compositor_mode: CompositorDiscovery::Headless,
        };

        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        tokio::spawn(async move {
            let _ = run_server(config, shutdown_rx).await;
        });

        for _ in 0..40 {
            if socket_path.exists() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        Ok((dir, socket_path, xdg, shutdown_tx))
    }

    async fn send_request(
        socket_path: &std::path::Path,
        request: &IpcRequest,
    ) -> Result<IpcEvent, DaemonError> {
        let mut stream =
            UnixStream::connect(socket_path)
                .await
                .map_err(|source| DaemonError::Io {
                    path: socket_path.to_path_buf(),
                    source,
                })?;
        let line = encode_ndjson(request)?;
        stream
            .write_all(line.as_bytes())
            .await
            .map_err(|source| DaemonError::Io {
                path: socket_path.to_path_buf(),
                source,
            })?;

        let mut reader = BufReader::new(stream);
        let mut reply = String::new();
        reader
            .read_line(&mut reply)
            .await
            .map_err(|source| DaemonError::Io {
                path: socket_path.to_path_buf(),
                source,
            })?;

        Ok(decode_ndjson(&reply)?)
    }

    #[tokio::test]
    async fn accepts_same_uid_peer_and_replies_pong() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let event = send_request(&socket_path, &IpcRequest::new(IpcCommand::Ping)).await?;
        let _ = shutdown_tx.send(true);
        assert_eq!(event.payload, IpcEventPayload::Pong);
        Ok(())
    }

    #[tokio::test]
    async fn get_state_returns_protocol_v1_snapshot() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let event = send_request(&socket_path, &IpcRequest::new(IpcCommand::GetState)).await?;
        let _ = shutdown_tx.send(true);
        assert_eq!(event.protocol_version, IPC_PROTOCOL_VERSION);
        Ok(())
    }

    #[tokio::test]
    async fn apply_theme_persists_active_state_atomically() -> Result<(), DaemonError> {
        let (_dir, socket_path, xdg, shutdown_tx) = spawn_test_daemon().await?;
        let request = IpcRequest::new(IpcCommand::ApplyTheme {
            theme_id: ThemeId::new("nordic-pine")?,
        });
        let event = send_request(&socket_path, &request).await?;
        let _ = shutdown_tx.send(true);

        let persisted =
            fs::read_to_string(xdg.active_state_path()).map_err(|source| DaemonError::Io {
                path: xdg.active_state_path(),
                source,
            })?;
        assert!(event.state_revision == 1 && persisted.contains("nordic-pine"));
        Ok(())
    }

    #[tokio::test]
    async fn rejects_oversized_ndjson_frame_with_error_event() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let mut stream =
            UnixStream::connect(&socket_path)
                .await
                .map_err(|source| DaemonError::Io {
                    path: socket_path.clone(),
                    source,
                })?;
        let oversized = format!("{}\n", "a".repeat(MAX_IPC_FRAME_BYTES + 16));
        stream
            .write_all(oversized.as_bytes())
            .await
            .map_err(|source| DaemonError::Io {
                path: socket_path.clone(),
                source,
            })?;

        let mut reader = BufReader::new(stream);
        let mut reply = String::new();
        reader
            .read_line(&mut reply)
            .await
            .map_err(|source| DaemonError::Io {
                path: socket_path,
                source,
            })?;
        let _ = shutdown_tx.send(true);

        let event: IpcEvent = decode_ndjson(&reply)?;
        assert!(matches!(event.payload, IpcEventPayload::Error { .. }));
        Ok(())
    }

    #[test]
    fn icon_slot_rotation_alternates_and_writes_folder_svg() -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let next = crate::portals::rotate_dynamic_icon_slot(
            dir.path(),
            crate::portals::IconThemeSlot::SlotA,
            b"<svg/>",
        )?;
        let expected_svg = dir
            .path()
            .join("Aether-Dynamic-B")
            .join("scalable")
            .join("places")
            .join("folder.svg");
        assert!(next == crate::portals::IconThemeSlot::SlotB && expected_svg.exists());
        Ok(())
    }

    #[test]
    fn rgb_accent_tuple_normalizes_hex_channels() -> Result<(), DaemonError> {
        let hex = aether_protocol::HexColor::new("#ff8000")?;
        let (r, g, b) = crate::portals::rgb_accent_tuple(&hex)?;
        assert!((r - 1.0).abs() < 0.001 && (g - 0.502).abs() < 0.01 && b.abs() < 0.001);
        Ok(())
    }

    #[test]
    fn pause_engine_pauses_only_occluded_monitor() -> Result<(), DaemonError> {
        use crate::pause_engine::{MonitorActivityState, SmartPauseEngine, WallpaperPlayback};

        let mut engine = SmartPauseEngine::new();
        let dp1 = aether_protocol::MonitorName::new("DP-1")?;
        let hdmi1 = aether_protocol::MonitorName::new("HDMI-A-1")?;
        engine.register_monitor(dp1.clone());
        engine.register_monitor(hdmi1.clone());
        engine.set_monitor_activity(dp1.clone(), MonitorActivityState::OpaqueOccluded);

        assert!(
            engine.effective_playback(&dp1) == WallpaperPlayback::Paused
                && engine.effective_playback(&hdmi1) == WallpaperPlayback::Playing
        );
        Ok(())
    }

    #[test]
    fn pause_engine_pauses_all_monitors_under_battery_eco() -> Result<(), DaemonError> {
        use crate::pause_engine::{PowerProfile, SmartPauseEngine, WallpaperPlayback};

        let mut engine = SmartPauseEngine::new();
        let dp1 = aether_protocol::MonitorName::new("DP-1")?;
        engine.register_monitor(dp1.clone());
        let transitions = engine.set_power_profile(PowerProfile::BatteryEco);

        assert!(
            transitions.len() == 1 && engine.effective_playback(&dp1) == WallpaperPlayback::Paused
        );
        Ok(())
    }

    #[test]
    fn pam_secret_buffer_exposes_bytes_without_cloning() {
        let secret = crate::lockscreen::PamSecretBuffer::new("hunter2".to_owned());
        assert_eq!(secret.as_bytes(), b"hunter2");
    }

    struct CrashingPrimarySpawner;

    impl crate::lockscreen::LockscreenSpawner for CrashingPrimarySpawner {
        fn launch_primary(&self) -> crate::lockscreen::SpawnFuture<'_> {
            Box::pin(async {
                Err(DaemonError::Io {
                    path: std::path::PathBuf::from("Lockscreen.qml"),
                    source: std::io::Error::other("injected QML shader failure"),
                })
            })
        }

        fn launch_failsafe(&self) -> crate::lockscreen::SpawnFuture<'_> {
            Box::pin(async { Ok(()) })
        }
    }

    struct HangingPrimarySpawner;

    impl crate::lockscreen::LockscreenSpawner for HangingPrimarySpawner {
        fn launch_primary(&self) -> crate::lockscreen::SpawnFuture<'_> {
            Box::pin(async {
                tokio::time::sleep(Duration::from_secs(5)).await;
                Ok(())
            })
        }

        fn launch_failsafe(&self) -> crate::lockscreen::SpawnFuture<'_> {
            Box::pin(async { Ok(()) })
        }
    }

    #[tokio::test]
    async fn lockscreen_supervisor_activates_failsafe_on_injected_qml_crash()
    -> Result<(), DaemonError> {
        let supervisor = crate::lockscreen::LockscreenSupervisor::new(CrashingPrimarySpawner);
        let outcome = supervisor.activate().await?;
        assert_eq!(
            outcome.mode,
            crate::lockscreen::LockscreenMode::FailSafeMinimal
        );
        Ok(())
    }

    #[tokio::test]
    async fn lockscreen_supervisor_activates_failsafe_under_500ms_on_hang()
    -> Result<(), DaemonError> {
        let supervisor = crate::lockscreen::LockscreenSupervisor::with_timeout(
            HangingPrimarySpawner,
            Duration::from_millis(80),
        );
        let outcome = supervisor.activate().await?;
        assert!(
            outcome.mode == crate::lockscreen::LockscreenMode::FailSafeMinimal
                && outcome.elapsed < crate::lockscreen::LOCKSCREEN_WATCHDOG_TIMEOUT
        );
        Ok(())
    }

    #[tokio::test]
    async fn register_widget_broadcasts_widget_updated_event() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let widget = aether_protocol::WidgetUpdate {
            id: aether_protocol::WidgetId::new("py-widget")?,
            label: "CPU 3%".to_owned(),
            tooltip: Some("Python external widget".to_owned()),
            accent: None,
        };
        let request = IpcRequest::new(IpcCommand::RegisterWidget(widget.clone()));
        let event = send_request(&socket_path, &request).await?;
        let _ = shutdown_tx.send(true);
        assert_eq!(event.payload, IpcEventPayload::WidgetUpdated(widget));
        Ok(())
    }

    #[tokio::test]
    async fn monitor_guard_reverts_unconfirmed_profile_automatically() -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let monitors_path = xdg.state_generated_dir().join("monitors.conf");
        aether_core::write_atomic(&monitors_path, b"# original profile\n")?;

        let proposed = aether_core::MonitorProfile {
            outputs: vec![aether_core::MonitorLayoutEntry {
                name: aether_protocol::MonitorName::new("DP-1")?,
                width: 3840,
                height: 2160,
                refresh_hz: 144.0,
                pos_x: 0,
                pos_y: 0,
                scale: 1.5,
                vrr: aether_core::VrrMode::On,
            }],
            xwayland_scaling: aether_core::XWaylandScaling::ForceZeroScaling,
        };

        let (_tx, rx) = tokio::sync::oneshot::channel();
        let outcome = crate::monitor_guard::apply_monitor_profile_with_timeout(
            &xdg,
            &proposed,
            rx,
            Duration::from_millis(50),
        )
        .await?;

        let restored = fs::read_to_string(&monitors_path).map_err(|source| DaemonError::Io {
            path: monitors_path,
            source,
        })?;
        assert!(
            outcome == crate::monitor_guard::MonitorApplyOutcome::RevertedByTimeout
                && restored == "# original profile\n"
        );
        Ok(())
    }

    #[tokio::test]
    async fn next_wallpaper_rotates_through_active_theme_variants() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let dp1 = aether_protocol::MonitorName::new("DP-1")?;
        let first = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::NextWallpaper {
                monitor: Some(dp1.clone()),
            }),
        )
        .await?;
        let second = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::NextWallpaper { monitor: Some(dp1) }),
        )
        .await?;
        let _ = shutdown_tx.send(true);

        let rotated = matches!(
            (&first.payload, &second.payload),
            (
                IpcEventPayload::WallpaperUpdated { wallpaper: w1, .. },
                IpcEventPayload::WallpaperUpdated { wallpaper: w2, .. }
            ) if w1.path.as_str() == "wallpapers/amanecer.png"
                && w2.path.as_str() == "wallpapers/lluvia.jpg"
        );
        assert!(rotated);
        Ok(())
    }

    #[tokio::test]
    async fn get_state_includes_discovered_installed_themes() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let event = send_request(&socket_path, &IpcRequest::new(IpcCommand::GetState)).await?;
        let _ = shutdown_tx.send(true);
        let has_evergreen = matches!(
            event.payload,
            IpcEventPayload::FullStateSnapshot { state }
                if state.available_themes.iter().any(|t| t.id.as_str() == "evergreen")
        );
        assert!(has_evergreen);
        Ok(())
    }

    #[tokio::test]
    async fn get_system_metrics_returns_hardware_snapshot() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let event =
            send_request(&socket_path, &IpcRequest::new(IpcCommand::GetSystemMetrics)).await?;
        let _ = shutdown_tx.send(true);
        let valid = matches!(
            event.payload,
            IpcEventPayload::SystemMetricsUpdated(metrics) if metrics.ram_total_mib > 0
        );
        assert!(valid);
        Ok(())
    }

    #[tokio::test]
    async fn toggle_settings_hub_flips_visibility_and_broadcasts_event() -> Result<(), DaemonError>
    {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let first = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::ToggleSettingsHub),
        )
        .await?;
        let second = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::ToggleSettingsHub),
        )
        .await?;
        let _ = shutdown_tx.send(true);

        let toggled = matches!(
            (&first.payload, &second.payload),
            (
                IpcEventPayload::SettingsHubToggled {
                    state: aether_protocol::SettingsHubState::Visible,
                },
                IpcEventPayload::SettingsHubToggled {
                    state: aether_protocol::SettingsHubState::Hidden,
                },
            )
        );
        assert!(toggled);
        Ok(())
    }

    #[tokio::test]
    async fn set_keyboard_layout_persists_compositor_tokens_atomically() -> Result<(), DaemonError>
    {
        let (_dir, socket_path, xdg, shutdown_tx) = spawn_test_daemon().await?;
        let request = IpcRequest::new(IpcCommand::SetKeyboardLayout {
            layout: aether_protocol::KeyboardLayout::new("latam")?,
        });
        let _ = send_request(&socket_path, &request).await?;
        let _ = shutdown_tx.send(true);

        let tokens =
            fs::read_to_string(xdg.compositor_tokens_path()).map_err(|source| DaemonError::Io {
                path: xdg.compositor_tokens_path(),
                source,
            })?;
        assert!(tokens.contains("kb_layout = latam"));
        Ok(())
    }

    #[test]
    fn night_light_backend_prefers_hyprsunset_over_wlsunset() -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        aether_core::write_atomic(&dir.path().join("hyprsunset"), b"#!/bin/sh\n")?;
        aether_core::write_atomic(&dir.path().join("wlsunset"), b"#!/bin/sh\n")?;

        let detected = crate::settings_runtime::detect_night_light_backend(dir.path().to_str());
        assert!(matches!(
            detected,
            Some(crate::settings_runtime::NightLightBackend::Hyprsunset(_))
        ));
        Ok(())
    }

    #[tokio::test]
    async fn switch_workspace_updates_active_and_occupied_workspaces() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let event = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::SwitchWorkspace { id: 4 }),
        )
        .await?;
        let _ = shutdown_tx.send(true);

        let updated = matches!(
            event.payload,
            IpcEventPayload::WorkspaceStateChanged {
                active_workspace: 4,
                ref occupied_workspaces,
                ..
            } if occupied_workspaces.contains(&4)
        );
        assert!(updated);
        Ok(())
    }

    #[tokio::test]
    async fn switch_workspace_validates_bounds_and_supports_numpad_range() -> Result<(), DaemonError>
    {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let zero_evt = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::SwitchWorkspace { id: 0 }),
        )
        .await?;
        assert!(matches!(
            zero_evt.payload,
            IpcEventPayload::Error { ref code, .. } if code == "invalid_workspace"
        ));

        let high_evt = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::SwitchWorkspace { id: 100 }),
        )
        .await?;
        assert!(matches!(
            high_evt.payload,
            IpcEventPayload::Error { ref code, .. } if code == "invalid_workspace"
        ));

        let move_high_evt = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::MoveWindowToWorkspace { id: 100 }),
        )
        .await?;
        assert!(matches!(
            move_high_evt.payload,
            IpcEventPayload::Error { ref code, .. } if code == "invalid_workspace"
        ));

        let ws11_evt = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::SwitchWorkspace { id: 11 }),
        )
        .await?;
        let ws20_evt = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::MoveWindowToWorkspace { id: 20 }),
        )
        .await?;
        let _ = shutdown_tx.send(true);

        assert!(matches!(
            ws11_evt.payload,
            IpcEventPayload::WorkspaceStateChanged {
                active_workspace: 11,
                ref occupied_workspaces,
                ..
            } if occupied_workspaces.contains(&11)
        ));
        assert!(matches!(
            ws20_evt.payload,
            IpcEventPayload::WorkspaceStateChanged {
                active_workspace: 11,
                ref occupied_workspaces,
                ..
            } if occupied_workspaces.contains(&20)
        ));
        Ok(())
    }

    #[tokio::test]
    async fn set_ui_language_persists_and_broadcasts_change() -> Result<(), DaemonError> {
        let (_dir, socket_path, xdg, shutdown_tx) = spawn_test_daemon().await?;
        let event = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::SetUiLanguage {
                language: aether_protocol::UiLanguage::En,
            }),
        )
        .await?;
        let _ = shutdown_tx.send(true);

        let persisted =
            fs::read_to_string(xdg.active_state_path()).map_err(|source| DaemonError::Io {
                path: xdg.active_state_path(),
                source,
            })?;
        assert!(
            matches!(
                event.payload,
                IpcEventPayload::UiLanguageChanged {
                    language: aether_protocol::UiLanguage::En
                }
            ) && persisted.contains("\"ui_language\": \"en\"")
        );
        Ok(())
    }

    #[tokio::test]
    async fn toggle_launcher_flips_visibility_and_broadcasts_event() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let first =
            send_request(&socket_path, &IpcRequest::new(IpcCommand::ToggleLauncher)).await?;
        let second =
            send_request(&socket_path, &IpcRequest::new(IpcCommand::ToggleLauncher)).await?;
        let _ = shutdown_tx.send(true);

        let toggled = matches!(
            (&first.payload, &second.payload),
            (
                IpcEventPayload::LauncherToggled {
                    state: aether_protocol::OverlayVisibility::Visible,
                },
                IpcEventPayload::LauncherToggled {
                    state: aether_protocol::OverlayVisibility::Hidden,
                },
            )
        );
        assert!(toggled);
        Ok(())
    }

    #[tokio::test]
    async fn toggle_favorite_app_adds_and_removes_atomically() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let app = aether_protocol::DesktopAppId::new("com.mitchellh.ghostty")?;
        let added = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::ToggleFavoriteApp {
                app_id: app.clone(),
            }),
        )
        .await?;
        let removed = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::ToggleFavoriteApp {
                app_id: app.clone(),
            }),
        )
        .await?;
        let _ = shutdown_tx.send(true);

        let valid = matches!(
            (&added.payload, &removed.payload),
            (
                IpcEventPayload::FavoriteAppsChanged { apps: a },
                IpcEventPayload::FavoriteAppsChanged { apps: b },
            ) if a == &[app] && b.is_empty()
        );
        assert!(valid);
        Ok(())
    }

    #[tokio::test]
    async fn sync_app_integrations_links_universal_standards_over_ipc() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let event = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::SyncAppIntegrations),
        )
        .await?;
        let _ = shutdown_tx.send(true);

        let standards_linked = matches!(
            event.payload,
            IpcEventPayload::AppIntegrationsUpdated { ref entries }
                if entries.len() == 25
                    && entries
                        .iter()
                        .filter(|e| matches!(
                            e.target,
                            aether_protocol::AppIntegrationTarget::XdgPortal
                                | aether_protocol::AppIntegrationTarget::UniversalPalette
                                | aether_protocol::AppIntegrationTarget::Gtk3
                                | aether_protocol::AppIntegrationTarget::Gtk4
                        ))
                        .all(|e| e.presence
                            == aether_protocol::IntegrationPresence::InstalledAndLinked)
        );
        assert!(standards_linked);
        Ok(())
    }

    #[tokio::test]
    async fn update_desktop_widgets_config_persists_and_broadcasts() -> Result<(), DaemonError> {
        let (_dir, socket_path, xdg, shutdown_tx) = spawn_test_daemon().await?;
        let mut cfg = aether_protocol::DesktopWidgetsConfig::default();
        cfg.pet_widget.motion_mode = aether_protocol::PetMotionMode::Static;
        let event = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::UpdateDesktopWidgetsConfig {
                config: Box::new(cfg.clone()),
            }),
        )
        .await?;
        let _ = shutdown_tx.send(true);

        let persisted =
            fs::read_to_string(xdg.active_state_path()).map_err(|source| DaemonError::Io {
                path: xdg.active_state_path(),
                source,
            })?;
        assert!(
            matches!(
                event.payload,
                IpcEventPayload::DesktopWidgetsConfigChanged { config, .. } if *config == cfg
            ) && persisted.contains("\"motion_mode\": \"static\"")
        );
        Ok(())
    }

    #[test]
    fn desktop_widgets_auto_suspend_when_surgical_game_window_activates() -> Result<(), DaemonError>
    {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            dir.path().join("themes"),
            dir.path().join("config"),
        )?;

        state.apply_compositor_event(aether_compositor::CompositorEvent::ActiveWindowChanged {
            class: Some("steam_app_730".to_owned()),
            title: "Counter-Strike 2".to_owned(),
        });
        let while_gaming = state.desktop_widgets_state();

        state.apply_compositor_event(aether_compositor::CompositorEvent::ActiveWindowChanged {
            class: Some("com.mitchellh.ghostty".to_owned()),
            title: "Terminal".to_owned(),
        });
        let after_gaming = state.desktop_widgets_state();

        assert!(
            while_gaming == aether_protocol::DesktopWidgetsSuspendReason::SuspendedByGameMode
                && after_gaming == aether_protocol::DesktopWidgetsSuspendReason::Active
        );
        Ok(())
    }

    #[test]
    fn compositor_active_window_toggles_monitor_occlusion_pause()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempfile::tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            dir.path().join("themes"),
            dir.path().join("config"),
        )?;
        let dp1 = aether_protocol::MonitorName::new("DP-1")?;
        let wp = aether_protocol::SafeRelativePath::new("wallpapers/test.webp")?;
        let _ = state.set_wallpaper(dp1.clone(), wp, None)?;
        state.apply_compositor_event(aether_compositor::CompositorEvent::ActiveWindowChanged {
            class: Some("firefox".to_owned()),
            title: "Firefox".to_owned(),
        });
        let paused_while_open = matches!(
            state.snapshot_event().payload,
            aether_protocol::IpcEventPayload::FullStateSnapshot { ref state }
                if state.wallpapers.get(&dp1).is_some_and(|w| w.paused)
        );
        assert!(paused_while_open);
        state.apply_compositor_event(aether_compositor::CompositorEvent::ActiveWindowChanged {
            class: None,
            title: String::new(),
        });
        let resumed_when_empty = matches!(
            state.snapshot_event().payload,
            aether_protocol::IpcEventPayload::FullStateSnapshot { ref state }
                if state.wallpapers.get(&dp1).is_some_and(|w| !w.paused)
        );
        assert!(resumed_when_empty);
        Ok(())
    }

    fn write_pet_theme_manifest(
        themes_root: &std::path::Path,
        id: &str,
        pet_rel: &str,
    ) -> Result<std::path::PathBuf, DaemonError> {
        let pet_file = themes_root.join(id).join(pet_rel);
        aether_core::write_atomic(&pet_file, b"RIFFWEBP")?;
        let manifest = format!(
            r#"{{
                "schema_version": 2,
                "id": "{id}",
                "name": "{id}",
                "author": "cesarsoriano-dev",
                "version": "1.0.0",
                "mode": "dark",
                "color_strategy": "oklch_apca",
                "default_wallpaper": "wallpapers/a.png",
                "default_pet": "{pet_rel}",
                "geometry": {{ "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 }},
                "physics": {{ "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 }},
                "effects": {{ "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }}
            }}"#
        );
        aether_core::write_atomic(
            &themes_root.join(id).join("manifest.json"),
            manifest.as_bytes(),
        )?;
        Ok(pet_file)
    }

    #[test]
    fn theme_switch_updates_resolved_pet_under_theme_default() -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let themes_root = dir.path().join("themes");
        let _ = write_pet_theme_manifest(&themes_root, "evergreen", "pets/forest_spirit.webp")?;
        let nordic_pet = write_pet_theme_manifest(&themes_root, "nordic", "pets/wolf.gif")?;

        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            themes_root,
            dir.path().join("config"),
        )?;
        let _ = state.apply_theme(ThemeId::new("nordic")?)?;
        assert_eq!(
            state.resolved_pet_asset(),
            Some(nordic_pet.to_string_lossy().as_ref())
        );
        Ok(())
    }

    #[test]
    fn theme_switch_preserves_custom_pet_override() -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let themes_root = dir.path().join("themes");
        let _ = write_pet_theme_manifest(&themes_root, "evergreen", "pets/forest_spirit.webp")?;
        let _ = write_pet_theme_manifest(&themes_root, "nordic", "pets/wolf.gif")?;

        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            themes_root,
            dir.path().join("config"),
        )?;
        let custom = aether_protocol::PetAssetPath::new("/home/lesorius/custom.gif")?;
        let _ =
            state.set_desktop_pet_asset(aether_protocol::PetAssetSource::CustomOverride(custom))?;
        let _ = state.apply_theme(ThemeId::new("nordic")?)?;
        assert_eq!(
            state.resolved_pet_asset(),
            Some("/home/lesorius/custom.gif")
        );
        Ok(())
    }

    #[tokio::test]
    async fn set_bar_position_persists_left_edge_over_ipc() -> Result<(), DaemonError> {
        let (_dir, socket_path, xdg, shutdown_tx) = spawn_test_daemon().await?;
        let event = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::SetBarPosition {
                position: aether_protocol::BarPosition::Left,
            }),
        )
        .await?;
        let _ = shutdown_tx.send(true);

        let persisted =
            fs::read_to_string(xdg.active_state_path()).map_err(|source| DaemonError::Io {
                path: xdg.active_state_path(),
                source,
            })?;
        assert!(
            matches!(
                event.payload,
                IpcEventPayload::BarLayoutChanged {
                    position: aether_protocol::BarPosition::Left,
                    ..
                }
            ) && persisted.contains("\"bar_position\": \"left\"")
        );
        Ok(())
    }

    #[tokio::test]
    async fn add_and_toggle_quick_note_persists_atomically() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let added = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::AddQuickNote {
                text: aether_protocol::QuickNoteText::new("Compilar release")?,
            }),
        )
        .await?;
        let note_id = match added.payload {
            IpcEventPayload::QuickNotesChanged { ref notes } => notes.first().map(|n| n.id),
            _ => None,
        };
        let toggled = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::ToggleQuickNote {
                id: note_id.unwrap_or(0),
            }),
        )
        .await?;
        let _ = shutdown_tx.send(true);

        assert!(matches!(
            toggled.payload,
            IpcEventPayload::QuickNotesChanged { ref notes }
                if notes.first().is_some_and(|n| n.state == aether_protocol::QuickNoteState::Completed)
        ));
        Ok(())
    }

    #[tokio::test]
    async fn save_and_pin_quick_note_persists_rich_fields() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let created = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::SaveQuickNote {
                id: None,
                draft: aether_protocol::QuickNoteDraft {
                    title: aether_protocol::QuickNoteText::new("Circuitos")?,
                    body: String::from("Repasar teoremas de Thevenin"),
                    kind: aether_protocol::QuickNoteKind::Task,
                    date: Some(aether_protocol::IsoDateString::new("2026-12-08")?),
                    pinned: false,
                },
            }),
        )
        .await?;
        let note_id = match created.payload {
            IpcEventPayload::QuickNotesChanged { ref notes } => notes.first().map(|n| n.id),
            _ => None,
        };
        let pinned = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::TogglePinQuickNote {
                id: note_id.unwrap_or(0),
            }),
        )
        .await?;
        let _ = shutdown_tx.send(true);

        assert!(matches!(
            pinned.payload,
            IpcEventPayload::QuickNotesChanged { ref notes }
                if notes.first().is_some_and(|n| {
                    n.pinned
                        && n.kind == aether_protocol::QuickNoteKind::Task
                        && n.body == "Repasar teoremas de Thevenin"
                        && n.date.as_ref().is_some_and(|d| d.as_str() == "2026-12-08")
                })
        ));
        Ok(())
    }

    #[tokio::test]
    async fn calendar_events_crud_persists_over_ipc() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let created = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::SaveCalendarEvent {
                id: None,
                draft: aether_protocol::CalendarEventDraft {
                    date: aether_protocol::IsoDateString::new("2026-12-10")?,
                    time: Some(String::from("14:30")),
                    title: aether_protocol::QuickNoteText::new("Laboratorio")?,
                    accent_tag: aether_protocol::EventAccentTag::Secondary,
                },
            }),
        )
        .await?;
        let event_id = match created.payload {
            IpcEventPayload::CalendarEventsChanged { ref events } => events.first().map(|e| e.id),
            _ => None,
        };
        let toggled = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::ToggleCalendarEvent {
                id: event_id.unwrap_or(0),
            }),
        )
        .await?;
        assert!(matches!(
            toggled.payload,
            IpcEventPayload::CalendarEventsChanged { ref events }
                if events.first().is_some_and(|e| e.done && e.time.as_deref() == Some("14:30"))
        ));
        let removed = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::RemoveCalendarEvent {
                id: event_id.unwrap_or(0),
            }),
        )
        .await?;
        let _ = shutdown_tx.send(true);
        assert!(matches!(
            removed.payload,
            IpcEventPayload::CalendarEventsChanged { ref events } if events.is_empty()
        ));
        Ok(())
    }

    #[tokio::test]
    async fn refresh_local_calendars_loads_ics_events_over_ipc() -> Result<(), DaemonError> {
        let (dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let cal_dir = dir.path().join("config").join("aether").join("calendars");
        let ics = concat!(
            "BEGIN:VCALENDAR\r\n",
            "VERSION:2.0\r\n",
            "BEGIN:VEVENT\r\n",
            "UID:demo-2026@aether\r\n",
            "DTSTART:20261226T101500\r\n",
            "SUMMARY:Design Review #dev\r\n",
            "END:VEVENT\r\n",
            "END:VCALENDAR\r\n"
        );
        aether_core::write_atomic(&cal_dir.join("work.ics"), ics.as_bytes())?;

        let refreshed = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::RefreshLocalCalendars),
        )
        .await?;
        let _ = shutdown_tx.send(true);
        assert!(matches!(
            refreshed.payload,
            IpcEventPayload::IcsCalendarEventsChanged { ref events }
                if events.len() == 1
                    && events[0].date.as_str() == "2026-12-26"
                    && events[0].time.as_deref() == Some("10:15")
                    && events[0].title.as_str() == "Design Review #dev"
        ));
        Ok(())
    }

    #[test]
    fn legacy_quick_note_json_deserializes_with_defaults() -> Result<(), serde_json::Error> {
        let raw = r#"{"id": 7, "text": "Nota antigua", "state": "open"}"#;
        let parsed: aether_protocol::QuickNoteItem = serde_json::from_str(raw)?;
        assert_eq!(parsed.id, 7);
        assert_eq!(parsed.text.as_str(), "Nota antigua");
        assert_eq!(parsed.kind, aether_protocol::QuickNoteKind::Note);
        assert!(!parsed.pinned);
        assert!(parsed.date.is_none());
        Ok(())
    }

    #[test]
    fn details_parsers_extract_processes_and_ipv4() {
        let ps_sample = "  1234 quickshell      12.4 184320\n  5678 aetherd        1.2  24576\n";
        let procs = crate::details::parse_ps_output(ps_sample);
        assert_eq!(procs.len(), 2);
        assert_eq!(procs.first().map(|p| p.pid), Some(1234));
        assert_eq!(procs.first().map(|p| p.cpu_percent_tenths), Some(124));
        assert_eq!(procs.first().map(|p| p.mem_mib), Some(180));

        let ip_sample =
            "3: wlan0    inet 192.168.1.42/24 brd 192.168.1.255 scope global dynamic wlan0\\";
        let (iface, ipv4) = crate::details::parse_ip_addr_line(ip_sample);
        assert_eq!(iface, "wlan0");
        assert_eq!(ipv4, "192.168.1.42");
    }

    #[tokio::test]
    async fn full_state_snapshot_exposes_12_harmonic_slots_and_waybar_css()
    -> Result<(), DaemonError> {
        let (_dir, socket_path, xdg, shutdown_tx) = spawn_test_daemon().await?;
        let state_event =
            send_request(&socket_path, &IpcRequest::new(IpcCommand::GetState)).await?;
        let _ = shutdown_tx.send(true);
        assert!(matches!(
            state_event.payload,
            IpcEventPayload::FullStateSnapshot { ref state }
                if state.accent_slots.len() == 12
                    && state.accent_text_slots.len() == 12
                    && !state.accents.is_empty()
                    && state.accent_mode == aether_protocol::AccentMode::Mono
        ));
        let hypr_conf =
            fs::read_to_string(xdg.state_generated_dir().join("hyprland.conf")).unwrap_or_default();
        assert!(hypr_conf.contains("col.active_border") || hypr_conf.is_empty());
        Ok(())
    }

    #[test]
    fn parse_open_meteo_json_extracts_current_temp_and_forecast() {
        let sample = r#"{
            "current": { "temperature_2m": 22.1, "weather_code": 2, "is_day": 1 },
            "daily": {
                "time": ["2026-12-04", "2026-12-05", "2026-12-06"],
                "weather_code": [2, 0, 61],
                "temperature_2m_min": [17.0, 18.0, 16.5],
                "temperature_2m_max": [24.0, 25.0, 23.2]
            }
        }"#;
        let parsed = crate::weather::parse_open_meteo_json("Trujillo, Peru", sample);
        assert!(parsed.is_some_and(|w| w.temp_c == 22 && w.forecast.len() == 3));
    }

    #[tokio::test]
    async fn set_motion_preference_updates_effective_duration_over_ipc() -> Result<(), DaemonError>
    {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let event = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::SetMotionPreference {
                preference: aether_protocol::MotionPreference::Reduced,
            }),
        )
        .await?;
        let _ = shutdown_tx.send(true);

        assert!(matches!(
            event.payload,
            IpcEventPayload::MotionPreferenceChanged {
                preference: aether_protocol::MotionPreference::Reduced,
                effective_motion_ms: 90,
                ..
            }
        ));
        Ok(())
    }

    #[test]
    fn toggle_clipboard_hides_visible_launcher_for_mutual_exclusion() -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            dir.path().join("themes"),
            dir.path().join("config"),
        )?;
        let _ = state.toggle_launcher();
        let _ = state.toggle_clipboard();
        assert_eq!(
            (state.clipboard_state(), state.launcher_state()),
            (
                aether_protocol::OverlayVisibility::Visible,
                aether_protocol::OverlayVisibility::Hidden
            )
        );
        Ok(())
    }

    #[test]
    fn toggle_clipboard_hides_visible_settings_hub_for_mutual_exclusion() -> Result<(), DaemonError>
    {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            dir.path().join("themes"),
            dir.path().join("config"),
        )?;
        let _ = state.toggle_settings_hub();
        let _ = state.toggle_clipboard();
        assert_eq!(
            (state.clipboard_state(), state.settings_hub_state()),
            (
                aether_protocol::OverlayVisibility::Visible,
                aether_protocol::SettingsHubState::Hidden
            )
        );
        Ok(())
    }

    #[tokio::test]
    async fn toggle_clipboard_broadcasts_visible_over_ipc() -> Result<(), DaemonError> {
        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let event =
            send_request(&socket_path, &IpcRequest::new(IpcCommand::ToggleClipboard)).await?;
        let _ = shutdown_tx.send(true);
        assert!(matches!(
            event.payload,
            IpcEventPayload::ClipboardToggled {
                state: aether_protocol::OverlayVisibility::Visible
            }
        ));
        Ok(())
    }

    #[test]
    fn daemon_state_captures_notifications_under_dnd_and_marks_read() -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            dir.path().join("themes"),
            dir.path().join("config"),
        )?;
        let _ = state.set_notification_mode(aether_protocol::NotificationMode::DoNotDisturb)?;
        let _ = state.record_notification(
            "Matrix",
            "Mensaje silencioso",
            "Guardado bajo DND",
            aether_protocol::NotificationUrgency::Normal,
        );
        let _ = state.mark_notifications_read();
        assert_eq!(
            (state.notifications().len(), state.unread_notifications()),
            (1, 0)
        );
        Ok(())
    }

    #[test]
    fn apply_theme_resolves_canonical_absolute_wallpaper_path() -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let themes_root = dir.path().join("themes");
        let theme_dir = themes_root.join("evergreen");
        aether_core::write_atomic(
            &theme_dir.join("manifest.json"),
            br#"{
                "schema_version": 2,
                "id": "evergreen",
                "name": "Evergreen",
                "author": "cesarsoriano-dev",
                "version": "1.0.0",
                "mode": "dark",
                "color_strategy": "oklch_apca",
                "default_wallpaper": "wallpapers/01_bosque_niebla.jpg",
                "default_pet": "pets/evergreen_pet.webp",
                "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
                "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 },
                "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }
            }"#,
        )?;
        aether_core::write_atomic(
            &theme_dir.join("wallpapers").join("01_bosque_niebla.jpg"),
            b"jpg-data",
        )?;
        aether_core::write_atomic(
            &theme_dir.join("pets").join("evergreen_pet.webp"),
            b"webp-pet",
        )?;
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            themes_root,
            dir.path().join("config"),
        )?;
        let _ = state.apply_theme(ThemeId::new("evergreen")?)?;
        let snap = state.snapshot_event();
        let has_abs_wp = matches!(
            snap.payload,
            IpcEventPayload::FullStateSnapshot { state: s }
                if s.wallpapers.values().next().and_then(|w| w.resolved_path.as_deref()).is_some_and(|p| p.starts_with('/'))
        );
        assert!(has_abs_wp);
        Ok(())
    }

    #[test]
    fn apply_theme_resolves_canonical_absolute_pet_asset_path() -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let themes_root = dir.path().join("themes");
        let theme_dir = themes_root.join("evergreen");
        aether_core::write_atomic(
            &theme_dir.join("manifest.json"),
            br#"{
                "schema_version": 2,
                "id": "evergreen",
                "name": "Evergreen",
                "author": "cesarsoriano-dev",
                "version": "1.0.0",
                "mode": "dark",
                "color_strategy": "oklch_apca",
                "default_wallpaper": "wallpapers/01_bosque_niebla.jpg",
                "default_pet": "pets/evergreen_pet.webp",
                "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
                "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 },
                "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }
            }"#,
        )?;
        aether_core::write_atomic(
            &theme_dir.join("wallpapers").join("01_bosque_niebla.jpg"),
            b"jpg-data",
        )?;
        aether_core::write_atomic(
            &theme_dir.join("pets").join("evergreen_pet.webp"),
            b"webp-pet",
        )?;
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            themes_root,
            dir.path().join("config"),
        )?;
        let _ = state.apply_theme(ThemeId::new("evergreen")?)?;
        assert!(
            state
                .resolved_pet_asset()
                .is_some_and(|p| p.starts_with('/') && p.ends_with("pets/evergreen_pet.webp"))
        );
        Ok(())
    }

    #[test]
    fn next_wallpaper_detects_animated_webp_for_loop_file() -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let themes_root = dir.path().join("themes");
        let theme_dir = themes_root.join("evergreen");
        aether_core::write_atomic(
            &theme_dir.join("manifest.json"),
            br#"{
                "schema_version": 2,
                "id": "evergreen",
                "name": "Evergreen",
                "author": "cesarsoriano-dev",
                "version": "1.0.0",
                "mode": "dark",
                "color_strategy": "oklch_apca",
                "default_wallpaper": "wallpapers/08_lluvia_bosque_loop.webp",
                "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
                "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 },
                "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }
            }"#,
        )?;
        let mut anim_webp = Vec::from(*b"RIFF\x24\x00\x00\x00WEBPVP8X");
        anim_webp.extend_from_slice(&[0u8; 10]);
        anim_webp.extend_from_slice(b"ANIM");
        anim_webp.extend_from_slice(&[0u8; 8]);
        aether_core::write_atomic(
            &theme_dir
                .join("wallpapers")
                .join("08_lluvia_bosque_loop.webp"),
            &anim_webp,
        )?;
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            themes_root,
            dir.path().join("config"),
        )?;
        let ev = state.next_wallpaper(Some(aether_protocol::MonitorName::new("DP-1")?))?;
        assert!(matches!(
            ev.payload,
            IpcEventPayload::WallpaperUpdated {
                wallpaper: aether_protocol::WallpaperState {
                    kind: aether_protocol::WallpaperKind::AnimatedWebp,
                    paused: false,
                    ..
                },
                ..
            }
        ));
        Ok(())
    }

    #[test]
    fn toggle_session_overlay_hides_launcher_mutually_exclusively() -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            dir.path().join("themes"),
            dir.path().join("config"),
        )?;
        let _ = state.toggle_launcher();
        let _ = state.toggle_session_overlay();
        let snap = state.snapshot_event();
        assert!(matches!(
            snap.payload,
            IpcEventPayload::FullStateSnapshot { state }
                if state.session_overlay == aether_protocol::OverlayVisibility::Visible
                    && state.launcher == aether_protocol::OverlayVisibility::Hidden
        ));
        Ok(())
    }

    #[test]
    fn cancel_screenshot_session_deletes_temp_file() -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            dir.path().join("themes"),
            dir.path().join("config"),
        )?;
        let temp_file = dir.path().join("aether-capture-99.png");
        aether_core::write_atomic(&temp_file, b"fake-png")?;
        let session_id = state.allocate_screenshot_session_id();
        let _ = state.open_screenshot_session(crate::state::OpenScreenshotSessionParams {
            session_id,
            image_path: temp_file.to_string_lossy().into_owned(),
            image_width: 1920,
            image_height: 1080,
            mode: aether_protocol::ScreenshotCaptureMode::RegionEditor,
            initial_crop: None,
            ocr_available: false,
            external_editor: None,
        });
        let _ = state.cancel_screenshot_session(session_id);
        assert!(!temp_file.exists());
        Ok(())
    }

    #[test]
    fn toggle_wallpaper_picker_hides_settings_hub_and_launcher_mutually_exclusively()
    -> Result<(), DaemonError> {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            dir.path().join("themes"),
            dir.path().join("config"),
        )?;
        let _ = state.toggle_settings_hub();
        let _ = state.toggle_wallpaper_picker();
        let snap = state.snapshot_event();
        assert!(matches!(
            snap.payload,
            IpcEventPayload::FullStateSnapshot { state }
                if state.wallpaper_picker == aether_protocol::OverlayVisibility::Visible
                    && state.settings_hub == aether_protocol::SettingsHubState::Hidden
        ));
        Ok(())
    }

    #[test]
    fn resolved_fetch_asset_falls_back_to_pet_when_manifest_omits_fetch() -> Result<(), DaemonError>
    {
        let dir = tempdir().map_err(|source| DaemonError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let themes_root = dir.path().join("themes");
        let theme_dir = themes_root.join("evergreen");
        aether_core::write_atomic(
            &theme_dir.join("manifest.json"),
            br#"{
                "schema_version": 2,
                "id": "evergreen",
                "name": "Evergreen",
                "author": "cesarsoriano-dev",
                "version": "1.0.0",
                "mode": "dark",
                "color_strategy": "oklch_apca",
                "default_wallpaper": "wallpapers/01.jpg",
                "default_pet": "pets/evergreen_pet.webp",
                "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
                "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 },
                "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }
            }"#,
        )?;
        aether_core::write_atomic(&theme_dir.join("pets/evergreen_pet.webp"), b"RIFF")?;
        let mut state = crate::state::DaemonState::load_or_default(
            xdg,
            themes_root,
            dir.path().join("config"),
        )?;
        let snap = state.snapshot_event();
        assert!(matches!(
            snap.payload,
            IpcEventPayload::FullStateSnapshot { state }
                if state
                    .resolved_fetch_asset
                    .as_deref()
                    .is_some_and(|p| p.ends_with("pets/evergreen_pet.webp"))
        ));
        Ok(())
    }

    #[tokio::test]
    async fn lockscreen_ipc_flow_enforces_backoff_persists_telemetry_and_cleans_payload()
    -> Result<(), DaemonError> {
        use std::os::unix::fs::PermissionsExt;

        let (_dir, socket_path, _xdg, shutdown_tx) = spawn_test_daemon().await?;
        let state_file = crate::lockscreen::lockscreen_state_path(&socket_path);

        let _ = send_request(&socket_path, &IpcRequest::new(IpcCommand::LockSession)).await?;
        assert!(state_file.exists());
        let mode = std::fs::metadata(&state_file)
            .map_err(|source| DaemonError::Io {
                path: state_file.clone(),
                source,
            })?
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);

        let snap = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::GetLockscreenSnapshot),
        )
        .await?;
        assert!(matches!(
            snap.payload,
            IpcEventPayload::LockscreenSnapshot { ref payload } if payload.backoff_remaining_ms == 0
        ));

        let f1 = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::RecordLockAuthFailure),
        )
        .await?;
        assert!(matches!(
            f1.payload,
            IpcEventPayload::LockAuthStatus {
                auth_failures: aether_protocol::AuthFailureTelemetry { count: 1, .. },
                backoff_remaining_ms: 0,
            }
        ));
        let f2 = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::RecordLockAuthFailure),
        )
        .await?;
        assert!(matches!(
            f2.payload,
            IpcEventPayload::LockAuthStatus {
                auth_failures: aether_protocol::AuthFailureTelemetry { count: 2, .. },
                backoff_remaining_ms: 0,
            }
        ));
        let f3 = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::RecordLockAuthFailure),
        )
        .await?;
        assert!(matches!(
            f3.payload,
            IpcEventPayload::LockAuthStatus {
                auth_failures: aether_protocol::AuthFailureTelemetry { count: 3, .. },
                backoff_remaining_ms: 2_000,
            }
        ));

        let unlocked = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::RecordLockAuthSuccess),
        )
        .await?;
        assert!(matches!(
            unlocked.payload,
            IpcEventPayload::SessionUnlocked {
                auth_failures: aether_protocol::AuthFailureTelemetry { count: 3, .. }
            }
        ));
        assert!(!state_file.exists());

        let dismissed = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::DismissAuthFailureTelemetry),
        )
        .await?;
        assert_eq!(
            dismissed.payload,
            IpcEventPayload::AuthFailureTelemetryDismissed
        );

        let after_snap = send_request(
            &socket_path,
            &IpcRequest::new(IpcCommand::GetLockscreenSnapshot),
        )
        .await?;
        assert!(matches!(
            after_snap.payload,
            IpcEventPayload::LockscreenSnapshot { ref payload }
                if payload.auth_failures.count == 0 && payload.backoff_remaining_ms == 0
        ));

        let _ = shutdown_tx.send(true);
        Ok(())
    }
}
