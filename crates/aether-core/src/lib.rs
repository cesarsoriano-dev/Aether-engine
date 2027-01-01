pub mod app_integrations;
pub mod asset_quality;
pub mod atmosphere;
pub mod audio_gate;
pub mod audio_mixer;
pub mod boot_hydration;
pub mod calendar_math;
pub mod chameleon;
pub mod cli_i18n;
pub mod clock_silhouette;
pub mod color;
pub mod conflict_scanner;
pub mod ddcci;
pub mod demo;
pub mod desktop_widgets;
pub mod dev_control;
pub mod dev_hud;
pub mod downloader;
pub mod editions;
pub mod error;
pub mod fetch_config;
pub mod files;
pub mod files_ops;
pub mod files_phase2;
pub mod files_phase3;
pub mod files_phase4;
pub mod fonts;
pub mod gallery;
pub mod gaming;
pub mod glass;
pub mod icon_forge;
pub mod launcher_state;
pub mod layer3_adapters;
pub mod layer3_templates;
pub mod local_api;
pub mod mangohud;
pub mod markdown_notes;
pub mod media;
pub mod media_cache;
pub mod migrate;
pub mod mirror_pool;
pub mod monitor_profiles;
pub mod monitors;
pub mod motion_curves;
pub mod multi_user;
pub mod net_bt;
pub mod net_bt_v2;
pub mod notes_ics;
pub mod notifications_v2;
pub mod offline_bundle;
pub mod panel_transition;
pub mod password_policy;
pub mod pet_reactions;
pub mod pet_xp;
pub mod portal_gen;
pub mod power;
pub mod process_inspector;
pub mod profile_avatar;
pub mod prompt_hook;
pub mod prompt_theme;
pub mod prune;
pub mod recorder;
pub mod regional;
pub mod rgb_sync;
pub mod rollback;
pub mod rules;
pub mod sandbox_themes;
pub mod scratchpad;
pub mod screenshot_editor;
pub mod share_rice;
pub mod shell_hook;
pub mod signing;
pub mod solar;
pub mod sound;
pub mod storage;
pub mod store;
pub mod streamer;
pub mod studio;
pub mod supply_chain;
pub mod surface_grain;
pub mod sync;
pub mod tablet_profiles;
pub mod telemetry;
pub mod templates;
pub mod terminal_detect;
pub mod theme_catalog;
pub mod theme_dedup;
pub mod theme_delta;
pub mod translator;
pub mod trusted_registries;
pub mod vault;
pub mod wasm_sandbox;
#[cfg(feature = "wasm-plugins")]
pub mod wasmi_runtime;
pub mod welcome;
pub mod x11_bridges;

pub use app_integrations::{
    AppAdapter, build_backup_path, ensure_atomic_symlink, inspect_app_integrations,
    inspect_app_integrations_in, prune_dangling_aether_symlinks_in, resolve_config_home,
    rollback_all_app_integrations_in, rollback_app_integration_target,
    rollback_app_integration_target_in, rollback_atomic_symlink, sync_app_integration_target,
    sync_app_integration_target_in, sync_app_integrations, sync_app_integrations_in,
};
pub use asset_quality::{
    AssetQualitySpec, AssetVariantCandidate, LITE_TARGET_THEME_MIB, ULTRA_TARGET_THEME_MIB,
    asset_quality_spec, estimate_profile_footprint_bytes, estimate_profile_footprint_mib,
    parse_asset_quality_profile, select_asset_for_profile,
};
pub use atmosphere::{
    AtmosphereBundle, resolve_atmosphere, resolve_clock_silhouette_for_mode,
    resolve_panel_transition, resolve_surface_grain_clamped,
};
pub use audio_gate::{
    AudioGateDirective, AudioGateInput, AudioReactivityGate, AudioReactivityState,
    DEFAULT_SILENCE_GRACE_MS, MAX_AUDIO_SPECTRUM_FPS, MIN_AUDIO_BROADCAST_INTERVAL_MS,
    compute_audio_energy_milli, compute_normalized_energy,
};
pub use audio_mixer::{
    AudioMixerError, BAR_MAX_VOLUME_PERCENT, BAR_VOLUME_STEP_PERCENT, CoalescedQuickAudioBatch,
    MAX_AUDIO_DEVICES, MAX_AUDIO_STREAMS, MAX_AUDIO_VOLUME_PERCENT, QuickAudioCommand,
    RNNOISE_SOURCE_NAME, SAFE_AUDIO_IPC_BYTES, VolumeIconBucket, apply_volume_step,
    clamp_bar_volume_percent, clamp_volume_percent, classify_volume_bucket,
    default_ladspa_search_dirs, find_rnnoise_ladspa_plugin, is_relevant_pactl_subscribe_line,
    parse_pactl_default_mute, parse_pactl_default_volume, parse_pactl_devices_json,
    parse_pactl_sink_inputs_json, render_rnnoise_filter_chain_conf, truncate_audio_mixer_for_ipc,
    validate_audio_node_name,
};
pub use boot_hydration::{
    BootCompositorKind, BootCursorAction, BootDisplayBackend, BootEnvAssignment,
    BootHydrationInput, BootHydrationPlan, DEFAULT_FALLBACK_CURSOR_THEME,
    MAX_CURSOR_THEME_TOKEN_LEN, build_boot_cursor_actions, build_boot_env_vars,
    format_default_index_theme, is_valid_cursor_theme_token, plan_boot_hydration,
    sanitize_cursor_theme_token,
};
pub use calendar_math::{
    AgendaEntry, AgendaEntrySource, CALENDAR_MAX_YEAR, CALENDAR_MIN_YEAR, CalendarGridCell,
    CalendarWeekStart, ICS_EVENT_ID_BASE, MAX_ICS_IPC_EVENTS, build_month_grid,
    clamp_calendar_year, days_in_month, decade_bounds, extract_hashtags, filter_agenda_entries,
    index_agenda_by_date, is_leap_year, iso_weekday, load_local_ics_calendar_items,
    normalize_iso_date, parse_iso_date, shift_year_month,
};
pub use chameleon::{
    ChameleonApcaMetrics, ChameleonModeRequest, ChameleonRequest, ChameleonResult,
    derive_chameleon_theme_id, generate_chameleon_theme, humanize_theme_name,
};
pub use cli_i18n::{
    ALL_CLI_MESSAGES, ALL_UI_LANGUAGES, CliMessage, cli_text, current_env_cli_language,
    format_profile_not_found, format_unknown_app_target, resolve_cli_language,
};
pub use clock_silhouette::resolve_clock_silhouette;
pub use color::{
    ApcaContrast, COLOR_SAMPLE_SIDE, ColorVisionProfile, FONT_SCALE_DEFAULT_PERCENT,
    FONT_SCALE_MAX_PERCENT, FONT_SCALE_MIN_PERCENT, HarmonicAccentSlots, MIN_APCA_BASE_TEXT,
    MIN_APCA_HIGH_CONTRAST, MIN_APCA_SYNTAX_TOKEN, MIN_MULTI_ACCENTS, MaterialTokens,
    MprisAlbumArtPalette, MprisDynamicPaletteConfig, OklchColor, RgbColor, SyntaxPalette,
    ThemePalette, VisualAccessibilityProfile, apply_visual_accessibility,
    build_harmonic_accent_slots, build_studio_multi_accent_slots, clamp_font_scale_percent,
    daltonize_color, derive_mpris_album_art_palette_from_seed, derive_palette_from_seed,
    derive_palette_with_overrides, ensure_apca_contrast, extract_mpris_album_art_palette,
    extract_palette_from_rgb, interpolate_oklch, interpolate_rgb_oklch, quantize_dominant_oklch,
    should_apply_mpris_dynamic_palette, simulate_color_vision, validate_multi_accent_palette,
};
pub use conflict_scanner::{
    ConflictItem, ConflictReport, ConflictScanInput, ConflictSeverity, QUARANTINE_SUBDIR,
    QuarantineMove, QuarantinePlan, RESTORE_SCRIPT_FILENAME, collect_conflict_scan_input,
    render_restore_script, sanitize_quarantine_timestamp, scan_conflicts,
};
pub use ddcci::{
    DDC_BRIGHTNESS_MAX, DDC_BRIGHTNESS_MIN, parse_ddcutil_brightness, parse_ddcutil_detect_brief,
    parse_ddcutil_getvcp_human, parse_ddcutil_getvcp_terse, validate_ddc_brightness,
};
pub use demo::{
    DEMO_DEFAULT_INTERVAL_MS, DEMO_DEFAULT_STEPS, DEMO_MAX_INTERVAL_MS, DEMO_MAX_JSON_BYTES,
    DEMO_MAX_STEPS, DEMO_MIN_INTERVAL_MS, DEMO_MIN_STEPS, DemoAction, DemoPlan, DemoPlanRequest,
    DemoRestorePlan, DemoStep, build_demo_plan, parse_theme_list_arg,
};
pub use desktop_widgets::{
    MAX_PET_ASSET_BYTES, PatrolLaneBounds, PetPatrolEngine, PetPatrolLane, PetPatrolState,
    apply_widget_layout_preset, build_widget_layout_preset, compute_safe_pet_patrol_lane,
    ensure_all_widget_placements, evaluate_audio_visualizer_state, evaluate_widgets_runtime_state,
    resolve_effective_pet_asset, resolve_effective_widget_appearance, set_widget_visibility,
    sync_placements_from_toggles, sync_toggles_from_placements, upsert_widget_placement,
    validate_pet_asset_file,
};
pub use dev_control::{
    DEV_CONTROL_DEFAULT_PORTS, MAX_VPN_TARGET_LEN, VpnPlanError, filter_common_dev_ports,
    parse_dev_tcp_ports, parse_nmcli_vpn_connections, parse_tailscale_vpn_summary,
    plan_vpn_toggle_command, sanitize_vpn_target,
};
pub use dev_hud::{
    ContainerSocketInfo, DEFAULT_DEV_PORTS, DevHudSnapshot, ListeningPort, MAX_DEV_HUD_PORTS,
    SAFE_DEV_HUD_IPC_BYTES, collect_dev_hud_snapshot, collect_local_dev_ports,
    detect_container_sockets, filter_dev_ports, parse_container_ps_count,
    parse_git_status_porcelain_branch, parse_proc_net_tcp, truncate_dev_hud_for_ipc,
    validate_repo_dir,
};
pub use downloader::{
    ChunkPlan, ChunkProgressRecord, ChunkSpec, DEFAULT_CHUNK_SIZE_BYTES,
    DEFAULT_DOWNLOAD_CONCURRENCY, DEFAULT_DOWNLOAD_RETRIES, DownloadResumeState,
    DownloadedArchiveVerification, MAX_DOWNLOAD_CONCURRENCY, MIN_CHUNK_SIZE_BYTES,
    VerifiedDownloadedArchive, blake3_bytes_hex, blake3_file_hex,
    finalize_and_verify_downloaded_archive, meta_file_path, part_file_path, preallocate_part_file,
    retry_backoff_ms, verify_blake3_digest, write_chunk_at,
};
pub use editions::{
    EditionEnvSnapshot, all_edition_profiles, profile_for_edition, resolve_active_edition_profile,
    resolve_edition_bar_style, resolve_edition_blur_enabled, resolve_edition_dock_mode,
    resolve_edition_from_env,
};
pub use error::CoreError;
pub use fetch_config::{
    FetchRendererMode, FetchUserConfig, parse_fetch_user_toml, unquote_toml_str,
};
pub use files::{
    BatchOperationOutcome, BatchOperationRequest, FILES_THUMB_CACHE_QUOTA_BYTES,
    FILES_THUMB_MAX_SIDE, FilesError, ListDirOptions, MAX_FILES_DIR_ENTRIES,
    MAX_FILES_THUMB_SOURCE_BYTES, MAX_QUICKLOOK_TEXT_BYTES, MAX_TRASH_ENTRIES,
    SAFE_FILES_IPC_BYTES, build_quicklook_payload, count_trash_entries, create_directory,
    create_empty_file, current_unix_secs, default_new_file_name, delete_trash_entry, empty_trash,
    execute_batch_operation, format_paths_for_clipboard, format_trashinfo, format_unix_iso8601_utc,
    is_image_extension, is_relevant_gio_monitor_line, is_symlink_unsupported_err, list_directory,
    list_trash_entries, mime_for_path_extension, move_to_trash, natural_cmp, parse_trashinfo,
    percent_decode_trash_path, percent_encode_trash_path, rename_entry, resolve_default_dir,
    resolve_trash_root, restore_trash_entry, truncate_files_snapshot_for_ipc,
    truncate_trash_entries_for_ipc, validate_fs_path, validate_single_entry_name,
};
pub use files_ops::{
    DEFAULT_FILES_PAGE_LIMIT, MAX_FILES_PAGE_LIMIT, apply_filter_and_paginate, copy_entry_to,
    delete_permanent_path, format_file_uri, format_gnome_copied_files, format_text_uri_list,
    is_protected_delete_path_with_mounts, move_entry_to, next_collision_safe_path,
    parse_desktop_entry_meta, parse_gio_content_type, parse_gio_mime_desktop_ids,
    parse_gnome_copied_files, parse_proc_mounts, parse_uri_list, paste_timestamped_filename,
    read_system_mounts, split_stem_and_ext,
};
pub use files_phase2::{
    FileUndoAction, FileUndoStack, MAX_FILE_UNDO_STACK, MAX_FILES_ARCHIVE_COMPRESSION_RATIO,
    MAX_FILES_ARCHIVE_ENTRIES, MAX_FILES_ARCHIVE_UNCOMPRESSED_BYTES, archive_extension,
    detect_archive_format, format_permissions_rwx, parse_7z_slt_output, parse_df_bytes_output,
    parse_lsblk_json, parse_octal_permissions, parse_tar_list_output, parse_unzip_l_output,
    parse_unzip_zl_uncompressed_bytes, parse_xdg_user_dirs, resolve_xdg_user_dirs,
    safe_archive_member_arg, should_wrap_extraction_in_subdir, validate_7z_slt_safety,
    validate_archive_entry_path, validate_archive_link_target, validate_archive_listing,
    validate_archive_safety_stats, validate_device_or_uuid, validate_tar_verbose_links_and_size,
};
pub use files_phase3::{
    BatchRenameSpec, FileSearchFilter, MAX_FILES_SEARCH_DEPTH, MAX_FILES_SEARCH_RESULTS,
    MAX_FILES_WATCHERS, MAX_SEARCH_CONTENT_BYTES, SAFE_SEARCH_IPC_BYTES, TERMINAL_FALLBACK_ORDER,
    build_batch_rename_preview, classify_quicklook_kind, dedupe_watch_paths,
    detect_quicklook_language, execute_batch_rename_pairs, is_audio_extension, is_video_extension,
    literal_replace, matches_search_metadata, normalize_search_extensions, paginate_search_results,
    parse_ffprobe_json, parse_rg_json_line, resolve_terminal_candidate, search_files_walk,
    truncate_search_results_for_ipc,
};
pub use files_phase4::{
    DUP_PARTIAL_HASH_BYTES, FileEquivalentOp, FileTerminalHistory, MAX_DUPLICATE_SCAN_FILES,
    MAX_SIMULATION_COLLISIONS, MAX_SIMULATION_NODES, MAX_TERMINAL_HISTORY, SAFE_FILES_P4_IPC_BYTES,
    compute_blake3_hex, find_duplicates_blake3, format_equivalent_command,
    parse_git_status_for_dir, shell_quote_posix, simulate_transfer_plan,
    truncate_git_status_for_ipc,
};
pub use fonts::{
    CURATED_FONTS, CuratedFontSpec, FontCatalogStatusEntry, FontCategory, FontInstallError,
    InstalledFontEntry, find_curated_font, install_verified_font_file, is_nerd_font_family,
    match_curated_fonts, parse_fc_list_output, resolve_user_fonts_dir,
};
pub use gallery::{
    classify_wallpaper_extension, classify_wallpaper_file, detect_serial_ports_in,
    discover_installed_themes, discover_theme_wallpapers,
    precompute_missing_default_theme_thumbnails, precompute_missing_thumbnails,
    select_next_wallpaper_variant,
};
pub use gaming::{
    GamingTransitionAction, MAX_PROC_ENVIRON_READ_BYTES, SAFE_GAMING_IPC_BYTES,
    delete_gaming_profile, load_gaming_profiles, parse_steam_app_id_from_class,
    parse_steam_app_id_from_environ, read_steam_app_id_for_pid, resolve_game_profile_transition,
    resolve_steam_app_id, truncate_gaming_profiles_for_ipc, upsert_gaming_profile,
    validate_gaming_profile,
};
pub use glass::{
    GlassCapabilityInputs, glass_surface_alpha, is_software_renderer_hint,
    parse_glass_mode_override, resolve_glass_mode,
};
pub use icon_forge::{
    ICON_FORGE_CATALOG, ICON_FORGE_MIN_COUNT, IconCategory, IconForgeReport, IconSpec,
    default_icon_forge_output_dir, forge_theme_icons, render_index_theme, validate_svg_hygiene,
    xml_escape,
};
pub use launcher_state::{
    LAUNCHER_USAGE_FILENAME, LAUNCHER_USAGE_SCHEMA_VERSION, LauncherUsageStore,
    MAX_LAUNCHER_USAGE_ENTRIES, RecordOutcome, default_block_config, default_size_for,
    normalize_launcher_modular_config, sanitize_desktop_id,
};
pub use layer3_adapters::{
    FIREFOX_STYLESHEET_HINT, MAX_OBSIDIAN_JSON_BYTES, MAX_PROFILES_INI_BYTES,
    OBSIDIAN_SNIPPET_HINT, STARSHIP_OPT_IN_HINT, parse_firefox_profiles_ini,
    parse_obsidian_vault_path, resolve_mozilla_userchrome_target, resolve_obsidian_snippet_target,
};
pub use layer3_templates::Layer3RenderedTemplates;
pub use local_api::{
    DEFAULT_LOCAL_API_BIND, DEFAULT_LOCAL_API_MAX_BODY_BYTES, DEFAULT_LOCAL_API_PORT,
    DEFAULT_LOCAL_API_RATE_LIMIT_PER_MIN, LocalApiBearerToken, LocalApiConfig, LocalApiError,
    LocalApiMethod, LocalApiRateLimiter, LocalApiRequestMeta, LocalApiRoute, MAX_BEARER_TOKEN_LEN,
    MAX_LOCAL_API_BODY_BYTES, MIN_BEARER_TOKEN_LEN, authorize_local_api_request,
    constant_time_eq_bytes, validate_local_api_bind, validate_local_api_config,
    verify_bearer_header,
};
pub use mangohud::{
    DisplayHdrVrrState, GAMING_HDR_VRR_STATE_FILENAME, GamingTelemetryConfig,
    MANGOHUD_GENERATED_FILENAME, MangoHudOklchPalette, derive_mangohud_oklch_palette,
    detect_gamescope_session, gaming_hdr_vrr_state_path, load_hdr_vrr_states, mangohud_env_vars,
    mangohud_generated_path, render_mangohud_config, save_hdr_vrr_states_atomic,
    upsert_hdr_vrr_state, write_mangohud_config_atomic,
};
pub use markdown_notes::{
    MAX_MARKDOWN_NOTES_BYTES, MAX_MARKDOWN_TASK_TEXT_LEN, MarkdownNotesError, append_markdown_task,
    append_markdown_task_checked, blake3_markdown_hash, default_allowed_notes_roots,
    detect_line_ending, parse_markdown_task_items, parse_markdown_tasks,
    read_markdown_notes_bounded, sanitize_markdown_task_text, toggle_markdown_checkbox,
    validate_markdown_note_path, validate_markdown_notes_path, write_markdown_notes_atomic,
};
pub use media::{
    ContentHash, Dimensions, GifFirstFrameDecoder, ImageDecoder, JpegImageDecoder,
    MAX_IMAGE_DIMENSION, PngImageDecoder, ProcessedMedia, RgbImage, THUMBNAIL_MAX_SIDE,
    WebpImageDecoder, encode_png, encode_thumbnail_webp, process_wallpaper_bytes, resize_rgb_simd,
    select_decoder,
};
pub use media_cache::{
    Blake3LruCache, CacheEvictionReport, DEFAULT_MEDIA_CACHE_QUOTA_BYTES, PreloadOutcome,
    speculative_preload_next_wallpaper, touch_entry_mtime,
};
pub use migrate::{
    MIGRATE_MAX_INPUT_BYTES, MigrateGeometrySummary, MigrateReport, MigrateSource, MigratedEntry,
    MigratedEntryKind, UnmappedLine, detect_default_migrate_input, detect_migrate_source_from_path,
    execute_dotfile_migration, is_path_inside_git_checkout, parse_config_text,
    parse_migrate_source, resolve_migrate_dry_run,
};
pub use mirror_pool::{
    DEFAULT_BASE_COOLDOWN_SECS, DEFAULT_MAX_BACKOFF_EXPONENT, DEFAULT_MAX_COOLDOWN_SECS,
    MAX_MIRROR_ID_LEN, MAX_MIRROR_URL_LEN, MirrorBackoffPolicy, MirrorEndpoint, MirrorHealth,
    MirrorKind, MirrorPool, MirrorUrlPolicy, validate_mirror_id, validate_mirror_url,
};
pub use monitor_profiles::{
    SAFE_MONITOR_PROFILES_IPC_BYTES, build_extend_outputs, build_mirror_outputs,
    build_monitor_fingerprint, compute_topology_key, delete_monitor_profile, load_monitor_profiles,
    match_edid_profile, sanitize_profile_label, truncate_monitor_profiles_for_ipc,
    upsert_monitor_profile, validate_anti_blackout,
};
pub use monitors::{
    MONITOR_CONFIRM_TIMEOUT, MonitorLayoutEntry, MonitorProfile, MonitorTransactionSnapshot,
    VrrMode, XWaylandScaling, apply_monitor_profile_atomic, render_hyprland_monitors_conf,
    render_niri_outputs_kdl,
};
pub use motion_curves::{
    BEZIER_BISECTION_ITERATIONS, BEZIER_NEWTON_ITERATIONS, BEZIER_X_MAX, BEZIER_X_MIN,
    BEZIER_Y_MAX, BEZIER_Y_MIN, CubicBezierCurve, SPRING_DAMPING_MAX, SPRING_DAMPING_MIN,
    SPRING_MASS_MAX, SPRING_MASS_MIN, SPRING_STIFFNESS_MAX, SPRING_STIFFNESS_MIN,
    STUDIO_DURATION_MAX_MS, STUDIO_DURATION_MIN_MS, STUDIO_MOTION_FILENAME, SpringDampingRegime,
    SpringParams, StudioMotionConfig, classify_spring_regime, evaluate_cubic_bezier,
    evaluate_spring_analytical, load_studio_motion_config, save_studio_motion_config_atomic,
    studio_motion_from_payload, studio_motion_state_path, studio_motion_to_payload,
    validate_cubic_bezier, validate_spring_params, validate_studio_motion,
};
pub use multi_user::{
    EphemeralGuestSession, GUEST_SESSION_DIR_PREFIX, MAX_GUEST_SESSION_ID_LEN, PeerAccessDecision,
    PeerCredential, ScopedUserPaths, cleanup_guest_session, create_guest_session,
    evaluate_peer_access, validate_guest_session_id,
};
pub use net_bt::{
    BluetoothAdapterSummary, BluetoothDevice, BluetoothDeviceDetails, BluetoothDeviceEntry,
    BluetoothDeviceKind, BluetoothState, ExternalManagerKind, MAX_BLUETOOTH_DEVICES,
    MAX_WIFI_NETWORKS, NetBtError, NetworkState, NmcliDeviceSummary, WifiNetwork,
    parse_bluetoothctl_devices, parse_bluetoothctl_info, parse_bluetoothctl_show,
    parse_nmcli_general_and_device, parse_nmcli_saved_wifi_connections, parse_nmcli_wifi_list,
    sort_and_truncate_bluetooth_state, split_nmcli_terse_fields, truncate_network_state_for_ipc,
    validate_iface_or_ssid, validate_mac_address, validate_ssid,
};
pub use net_bt_v2::{
    MAX_PERIPHERAL_BATTERIES, MAX_VPN_PROFILES, encode_svg_data_uri, escape_wifi_qr_field,
    format_wifi_qr_payload, merge_upower_batteries_into_bt, normalize_wifi_qr_security,
    parse_nmcli_vpn_profiles, parse_tailscale_status_json, upower_device_type_name,
    validate_vpn_profile_id, validate_vpn_toggle_target,
};
pub use notes_ics::{
    IcsCalendarEvent, MAX_ICS_EVENTS, MAX_ICS_FILE_BYTES, MAX_ICS_FILES, MAX_ICS_SCAN_DEPTH,
    QUICK_NOTES_MARKDOWN_FILENAME, ics_events_to_calendar_items, load_local_ics_events,
    parse_ics_dtstart, parse_ics_events, parse_quick_notes_markdown, quick_notes_markdown_path,
    serialize_quick_notes_markdown, sync_quick_notes_markdown_atomic, unescape_ics_text,
    unfold_ics_lines,
};
pub use notifications_v2::{
    MAX_RULE_APP_CHARS, MAX_RULE_KEYWORD_CHARS, MAX_SNOOZE_MINUTES, NotificationGroup,
    SAFE_NOTIFICATION_RULES_IPC_BYTES, clamp_snooze_minutes, evaluate_notification_disposition,
    group_notifications_by_app, rule_matches, sanitize_rule_app_filter, sanitize_rule_keyword,
    truncate_notification_rules_for_ipc,
};
pub use offline_bundle::{
    BUNDLE_MANIFEST_FILENAME, BUNDLE_SETTINGS_ARCHIVE_PATH, BundleExportReport,
    BundleExportRequest, BundleImportMode, BundleImportReport, BundleImportRequest,
    MAX_BUNDLE_ENTRIES, MAX_BUNDLE_UNCOMPRESSED_BYTES, MAX_SETTINGS_SNAPSHOT_BYTES,
    OFFLINE_BUNDLE_SCHEMA_VERSION, OfflineBundleEntry, OfflineBundleManifest,
    export_offline_bundle, import_offline_bundle_bytes, import_offline_bundle_from_path,
};
pub use panel_transition::resolve_panel_transition_preset;
pub use password_policy::{
    MAX_PASSWORD_LEN, MIN_PASSWORD_LEN, PasswordPolicyRejection, PasswordPolicyReport,
    PasswordStrength, RECOMMENDED_PASSWORD_LEN, constant_time_eq, constant_time_eq_str,
    evaluate_password_strength, validate_password_change,
};
pub use pet_reactions::{
    BUILD_SUCCESS_COOLDOWN_MS, BUILD_SUCCESS_DURATION_MS, MUSIC_BOUNCE_COOLDOWN_MS,
    MUSIC_BOUNCE_DURATION_MS, POKE_COOLDOWN_MS, POKE_DURATION_MS, PetReactionEngine,
    PetReactionTransition, SSH_ALERT_COOLDOWN_MS, SSH_ALERT_DURATION_MS, pet_reaction_cooldown_ms,
    pet_reaction_duration_ms, pet_reaction_index, pet_reaction_priority,
    reaction_for_audio_playback_transition, reaction_for_build_status, reaction_for_window_title,
};
pub use pet_xp::{
    FocusSessionOutcome, PET_XP_FILENAME, PET_XP_MAX_CREDITED_SESSIONS, PET_XP_MAX_LEVEL,
    PET_XP_MAX_SESSION_MINUTES, PetXpState, build_pet_xp_status_payload, compute_pet_xp_progress,
    credit_focus_session, derive_level_from_xp, load_pet_xp_state, pet_xp_state_path,
    save_pet_xp_state_atomic, set_pet_xp_enabled, total_xp_for_level,
};
pub use portal_gen::{
    PORTAL_CATALOG_FILENAME, PORTAL_FAMILIES, PORTAL_INDEX_FILENAME, PortalBuildOptions,
    PortalBuildReport, PortalThemeEntry, PortalThemesCatalog,
    build_theme_portal_from_registry_path, build_theme_portal_from_registry_path_with_assets,
    build_theme_portal_from_registry_with_options, build_theme_portal_site,
    build_theme_portal_site_with_assets, build_theme_portal_with_options, classify_theme_family,
    escape_html, render_theme_portal_html, render_theme_portal_html_with_assets, sanitize_css_hex,
    validate_assets_prefix,
};
pub use power::{
    BATTERY_THRESHOLD_MAX_PERCENT, BATTERY_THRESHOLD_MIN_PERCENT,
    BATTERY_THRESHOLD_RECOMMENDED_PERCENT, BatteryChargeControlState, DEFAULT_ACPI_PLATFORM_ROOT,
    DEFAULT_PLATFORM_PROFILE_PATH, DEFAULT_POWER_SUPPLY_ROOT, PowerControlError, TdpProfile,
    apply_tdp_profile_in, discover_battery_threshold_node, probe_power_control_state_in,
    validate_battery_threshold, validate_sysfs_power_node, write_battery_threshold_in,
};
pub use process_inspector::{
    DEFAULT_PROC_PAGE_SIZE_KIB, DEFAULT_PROC_USER_HZ, MAX_PROCESS_COMM_LEN,
    PROTECTED_PROCESS_NAMES, ProcStatSample, ProcStatmSample, ProcessSignalRejection,
    ProcessSnapshotInput, TopProcessesRanking, compute_cpu_percent_tenths,
    is_protected_process_name, normalize_top_limit, parse_proc_stat, parse_proc_statm,
    parse_proc_statm_rss_pages, parse_proc_status_uid, parse_proc_uptime_secs, rank_top_culprits,
    rank_top_culprits_with_window, rank_top_processes, sanitize_proc_comm, validate_signal_target,
    validate_signal_target_outcome,
};
pub use profile_avatar::{
    AVATAR_ANIMATED_MAX_SIDE, AVATAR_DIR_MODE, AVATAR_FILE_MODE, AVATAR_OUTPUT_SIZE,
    AVATAR_THUMB_SIZE, AvatarCropSpec, AvatarFormat, AvatarProcessError, DOT_FACE_MODE,
    MAX_AVATAR_ANIMATION_FRAMES, MAX_AVATAR_DIMENSION, MAX_AVATAR_FILE_BYTES, ManagedAvatarPaths,
    ProcessedStaticAvatar, ValidatedAvatarSource, clear_managed_avatar_files,
    compute_square_crop_rect, decode_avatar_first_frame_rgba, detect_avatar_magic,
    inspect_avatar_bytes, process_static_avatar, resolve_imagemagick_binary,
    resolve_imagemagick_binary_in, resolve_profile_data_dir, sync_dot_face_atomic,
    validate_and_read_avatar_file, webp_has_animation_chunk, write_profile_outputs_atomic,
};
pub use prompt_hook::{
    PROMPT_HOOK_BEGIN_MARKER, PROMPT_HOOK_END_MARKER, has_prompt_hook_block, inspect_prompt_hooks,
    install_prompt_hook, remove_prompt_hook_block, render_prompt_hook_block, uninstall_prompt_hook,
    upsert_prompt_hook_block,
};
pub use prompt_theme::{
    CURATED_PROMPT_PROFILES, PromptStyleFamily, ResolvedPromptProfile, ThemePromptProfile,
    generated_prompt_fallback_path, generated_starship_config_path, prompt_mode_label,
    render_fallback_prompt_script, render_starship_prompt_toml, resolve_prompt_profile,
    write_prompt_artifacts,
};
pub use prune::{
    PRUNE_IPC_MAX_BYTES, ThemePruneCandidate, compute_theme_prune_plan, execute_theme_prune,
    extract_theme_thumb_owner, is_blake3_cache_filename, is_git_repo_themes_dir,
    is_stale_temp_filename, scan_and_prune_cache, scan_theme_prune_candidates,
    truncate_prune_report_for_ipc,
};
pub use recorder::{
    DEFAULT_VAAPI_RENDER_NODE, GpuEncoderKind, LIVE_WALLPAPER_MAX_BYTES,
    RECORDER_DEFAULT_DURATION_SECS, RECORDER_MAX_DURATION_SECS, RECORDER_MIN_DURATION_SECS,
    RecorderBackend, RecorderLaunchPlan, build_live_wallpaper_webp_args,
    build_recorder_launch_plan, clamp_recording_duration, normalize_recording_target,
    select_gpu_encoder, select_recorder_backend, validate_capture_geometry,
    validate_live_wallpaper_size,
};
pub use regional::{
    EffectiveRegionalFormat, celsius_to_fahrenheit, default_regional_for_language,
    format_temperature, reorder_weekday_labels, resolve_regional_format,
};
pub use rgb_sync::{
    DEFAULT_LEDS_SYSFS_ROOT, OPENRGB_TIMEOUT_SECS, RgbSyncReport, RgbSyncTarget, RgbTargetKind,
    apply_sysfs_rgb_color_in, build_openrgb_cli_args, discover_sysfs_rgb_backlights_in,
    parse_accent_hex_rgb,
};
pub use rollback::{create_state_snapshot, find_latest_snapshot, restore_state_snapshot};
pub use rules::{
    GUARD_AMBER_HEX, GUARD_RED_HEX, GameModeSignal, Osc133Marker, VisualGuardSeverity,
    WindowGameClass, classify_window_game, evaluate_visual_guard, has_steam_app_id,
    parse_osc133_marker, visual_guard_border_color,
};
pub use sandbox_themes::{
    FLATPAK_MANAGED_ENV_KEYS, FLATPAK_REQUIRED_FS_GRANTS, FlatpakOverrideStatus,
    SandboxThemeReport, SandboxThemeValues, SandboxTools, SnapThemeStatus, apply_sandbox_themes,
    default_flatpak_override_path, inspect_sandbox_themes, is_broad_forbidden_flatpak_grant,
    merge_flatpak_override_text, remove_aether_flatpak_overrides, rollback_sandbox_themes,
    snap_theme_guidance_commands, validate_sandbox_env_value,
};
pub use scratchpad::{
    BarInsets, MAX_PIP_SAVED_WINDOWS, MAX_SCRATCHPAD_SLUG_LEN, PipGeometryParams, PipRestoreStore,
    SavedPipWindowState, ScratchpadLaunchSpec, WorkareaRect, build_scratchpad_launch_spec,
    compute_pip_geometry, parse_pip_placement, validate_scratchpad_slug,
};
pub use screenshot_editor::{
    decode_png_rgba, encode_png_rgba, read_png_dimensions, render_annotated_crop,
};
pub use share_rice::{
    DecodedRiceShare, MAX_SHARE_RICE_BLUR_SIZE, MAX_SHARE_RICE_FIELDS, MAX_SHARE_RICE_RADIUS_PX,
    MAX_SHARE_RICE_URI_BYTES, RiceShareProfile, SHARE_RICE_SCHEME_HOST, SHARE_RICE_V1_PREFIX,
    SHARE_RICE_VERSION, decode_share_rice_uri, encode_share_rice_uri,
    render_share_rice_block_preview,
};
pub use shell_hook::{
    HOOK_BEGIN_MARKER, HOOK_END_MARKER, ManagedShell, ShellHookPaths, has_hook_block,
    inspect_shell_hooks, install_shell_hook, remove_hook_block, render_shell_hook_block,
    uninstall_shell_hook, upsert_hook_block,
};
pub use signing::{
    DEV_PUBLIC_KEY_ENV, Ed25519DetachedSignature, Ed25519SecretSeed,
    OFFICIAL_ED25519_PUBLIC_KEY_HEX, SIGNING_KEY_ENV, SignaturePolicy, TrustedPublicKey,
    resolve_trusted_public_key, sign_file_detached, verify_detached_signature,
    verify_signed_registry_bytes,
};
pub use solar::{
    DAY_PHASE_TWILIGHT_HALF_WINDOW_SECS, DayPhaseEvaluation, DayPhaseTransition,
    SOLAR_OFFSET_MAX_MINUTES, SOLAR_OFFSET_MIN_MINUTES, SOLAR_ZENITH_OFFICIAL_DEG,
    SolarCoordinates, SolarDayTimes, SolarEvaluation, SolarScheduleConfig, SolarTransition,
    compute_solar_day_times, duration_until_next_day_phase, duration_until_next_transition,
    evaluate_day_phase, evaluate_solar_schedule, select_dynamic_wallpaper_for_phase,
};
pub use sound::{
    AcousticProfile, AcousticProfileConfig, SAMPLE_RATE_HZ, SoundPlaybackDecision,
    ZEN_AMBIENT_DEFAULT_DURATION_MS, ZEN_AMBIENT_DEFAULT_SEED, ZEN_AMBIENT_FADE_MS,
    acoustic_profile_for_theme, encode_pcm_f64_to_wav, ensure_cached_sound_file,
    ensure_cached_sound_file_for_profile, ensure_cached_zen_ambient_file, evaluate_sound_playback,
    normalize_samples_safely, resolve_acoustic_profile, synthesize_pcm_samples_for_profile,
    synthesize_wav_bytes, synthesize_wav_bytes_for_profile, synthesize_zen_ambient_samples,
    synthesize_zen_ambient_wav,
};
pub use storage::{XdgPaths, write_atomic, write_atomic_with_mode};
pub use store::{
    STORE_DEFAULT_PAGE_SIZE, STORE_MAX_PAGE_SIZE, StoreDeleteError, StorePage, StoreQuery,
    build_store_catalog, classify_store_source, delete_installed_theme_safe,
    filter_and_paginate_store, measure_theme_dir_bytes, resolve_store_registry_path,
    resolve_theme_thumbnail_path, safe_resolve_theme_dir, validate_store_theme_id,
};
pub use streamer::{
    MASKED_IPV4, MASKED_IPV6, MASKED_KEY, MASKED_REPO, MASKED_SECRET, MASKED_SSH,
    StreamerTransition, redact_dev_hud_payload, redact_ip_addresses, redact_ssh_docker_text,
    resolve_streamer_transition,
};
pub use studio::{
    AutoFixApcaResult, COMPOSITOR_GEOMETRY_MIN_INTERVAL, ExportedThemeBundle,
    ExtractedPaletteCandidate, GeneratedManifestV2Input, GeometryThrottleGate,
    MAX_WALLPAPER_INPUT_BYTES, PACK_MAX_FILE_COUNT, PACK_MAX_UNCOMPRESSED_BYTES, PackThemeReport,
    StudioApcaReport, ThemeBundleEntry, ThemeVariant, ThrottleDecision, WallpaperPaletteCandidate,
    WallpaperThemeRequest, WallpaperThemeResult, audit_studio_draft_quota, auto_fix_apca_contrast,
    auto_fix_studio_apca, build_generated_manifest_v2, build_verified_theme_bundle,
    enforce_apca_foreground_contrast, evaluate_studio_apca, export_studio_draft_package,
    extract_wallpaper_candidates, extract_wallpaper_palettes, generate_theme_from_wallpaper,
    normalize_studio_theme_id, pack_audited_theme_directory, save_studio_draft_theme, sha256_hex,
    slugify_theme_id, studio_apca_tenths, studio_extract_candidates_from_path,
    studio_variant_to_theme_variant, theme_variant_to_studio_variant, write_verified_theme_bundle,
};
pub use supply_chain::{
    MAX_ARCHIVE_FILE_COUNT, MAX_ARCHIVE_UNCOMPRESSED_BYTES, PROG_PRISM_MAX_FILE_COUNT,
    PROG_PRISM_MAX_UNCOMPRESSED_BYTES, ThemeAuditReport, ThemeQuotaAudit, VerifiedArchiveFile,
    VerifiedThemePackage, audit_theme_directory, audit_theme_directory_quota,
    install_verified_theme_package, parse_aether_install_uri, theme_audit_limits,
    verify_and_unpack_signed_theme_archive, verify_and_unpack_signed_with_limits,
    verify_and_unpack_theme_archive, verify_and_unpack_with_limits, verify_sha256_digest,
};
pub use surface_grain::{
    MAX_SURFACE_GRAIN_OPACITY, MAX_SURFACE_GRAIN_OPACITY_MILLI, MIN_SURFACE_GRAIN_OPACITY,
    clamp_surface_grain_opacity, resolve_surface_grain, surface_grain_opacity_milli,
};
pub use sync::{
    DEFAULT_SYNC_ALLOWLIST, SYNC_DEFAULT_BRANCH, SYNC_ENCRYPTED_BUNDLE_NAME, SYNC_MAX_FILE_COUNT,
    SYNC_MAX_SINGLE_FILE_BYTES, SYNC_MAX_TOTAL_BYTES, StagedDotfile, SyncConfig, SyncReport,
    SyncToolAvailability, SyncTools, collect_allowlisted_dotfiles, default_sync_config_path,
    execute_sync_pull, execute_sync_push, init_sync_config, inspect_sync_status,
    is_blocked_secret_path, load_sync_config, validate_age_recipient, validate_sync_branch,
    validate_sync_repo_url,
};
pub use tablet_profiles::{
    ShortcutCollision, TABLET_PROFILES_FILENAME, TabletAppProfile, TabletApplyPlan,
    TabletBackendKind, TabletButtonBinding, build_tablet_apply_plan, default_tablet_app_profiles,
    detect_shortcut_collisions, load_or_seed_tablet_profiles, normalize_tablet_shortcut,
    resolve_tablet_profile_for_window, select_tablet_backend, tablet_profiles_store_path,
    validate_tablet_profile, write_tablet_profile_atomic,
};
pub use telemetry::{
    CpuCounters, MemoryUsage, NetCounters, ProcSnapshotEntry, SignalValidationError,
    SystemMetricsCollector, collect_proc_entries_from_dir, compute_cpu_percent,
    compute_disk_percent, compute_net_kib_per_sec, is_nvidia_gpu_awake, parse_proc_diskstats,
    parse_proc_meminfo, parse_proc_net_dev, parse_proc_stat_cpu, parse_proc_stat_entry,
    parse_proc_status_uid_and_rss_kib, parse_smartctl_json, read_hwmon_temperature_c,
    select_top_processes_by_cpu, select_top_processes_by_ram, unavailable_nvme_smart,
    validate_sigterm_target,
};
pub use templates::{
    RenderedTemplates, TemplateContext, render_all_templates, write_rendered_templates,
};
pub use terminal_detect::{
    FetchProtocol, FetchProtocolOverride, TerminalEnv, TerminalKind, resolve_fetch_protocol,
};
pub use theme_catalog::{
    DEFAULT_ESTIMATED_THEME_BYTES, DiskEstimate, RegistryThemeEntry, ThemePackSpec, ThemeRegistry,
    build_theme_packs, detect_installed_theme_ids, estimate_selection_disk_usage,
    format_bytes_human, load_theme_registry, parse_theme_registry_str, resolve_pack_theme_ids,
};
pub use theme_dedup::{
    CompressionCodecRecommendation, DEDUP_MANIFEST_FILENAME, DedupApplyReport, DuplicateAssetGroup,
    MAX_ESTIMATED_SAVINGS_BPS, ThemeAssetDigest, ThemeDedupPlan, analyze_theme_dedup,
    apply_dedup_plan_to_output,
};
pub use theme_delta::{
    THEME_INDEX_FILENAME, THEME_INDEX_SCHEMA_VERSION, ThemeDeltaApplyReport, ThemeDeltaMode,
    ThemeDeltaPlan, ThemeFileDigest, ThemeFileIndex, apply_theme_delta_from_local_source,
    build_local_theme_index, compute_theme_delta, load_theme_file_index,
};
pub use translator::{
    TECH_DICTIONARY, TechTermEntry, TranslationMatch, lookup_technical_translations,
    parse_translate_query,
};
pub use trusted_registries::{
    MAX_REGISTRY_INDEX_BYTES, MAX_TRUSTED_REGISTRIES, MAX_TRUSTED_REGISTRIES_CONFIG_BYTES,
    OFFICIAL_REGISTRY_ID, RegistryTrustState, TRUSTED_REGISTRIES_SCHEMA_VERSION,
    TrustedRegistriesConfig, TrustedRegistryEntry, VerifiedCommunityRegistry,
    load_or_single_official_compat, load_trusted_registries_config,
    save_trusted_registries_config_atomic, validate_trusted_registries_config,
    verify_registry_index_for_id,
};
pub use vault::{
    MAX_PROFILE_ID_LEN, VAULT_FILENAME, VAULT_SCHEMA_VERSION, WorkspaceProfile,
    WorkspaceVaultStore, default_workspace_presets, delete_workspace_profile, load_or_seed_vault,
    persist_vault, save_workspace_profile, switch_workspace_profile, validate_profile_id,
    vault_store_path,
};
pub use wasm_sandbox::{
    MAX_WASM_BINARY_BYTES, MAX_WASM_FUEL_BUDGET, MAX_WASM_MEMORY_MIB, MAX_WASM_PLUGIN_ID_LEN,
    MAX_WASM_TIMEOUT_MS, PluginManifest, VerifiedWasmPlugin, WASM_MAGIC_HEADER,
    WasmPluginPermission, WasmSandboxRuntime, WasmTickOutput, enforce_plugin_permission,
    load_verified_wasm_plugin, validate_plugin_manifest, validate_wasm_magic_header,
};
#[cfg(feature = "wasm-plugins")]
pub use wasmi_runtime::WasmiSandboxRuntime;
pub use welcome::{
    FileManagerLaunchPlan, SAFE_WELCOME_IPC_BYTES, WelcomeProfileTargets,
    compute_theme_install_plan, detect_installed_terminals,
    parse_desktop_file_for_directory_handler, resolve_preferred_file_manager_target,
    resolve_welcome_launch_mode, resolve_welcome_profile_preset, scan_installed_file_managers,
    truncate_welcome_capabilities_for_ipc, validate_preferred_terminal,
};
pub use x11_bridges::{
    ROFI_OPT_IN_HINT, ROFI_RASI_FILENAME, X11PaletteInput, XRESOURCES_FILENAME,
    XRESOURCES_OPT_IN_HINT, render_rofi_theme_rasi, render_xresources, sanitize_x11_hex,
    sanitize_xcursor_name, write_rofi_theme_atomic, write_xresources_atomic,
};

#[cfg(test)]
mod tests {
    use std::fs;

    use aether_protocol::{HexColor, ThemeMode};
    use proptest::prelude::*;
    use tempfile::tempdir;

    use super::*;

    fn hex_to_rgb(hex: &HexColor) -> Result<RgbColor, CoreError> {
        let digits = hex.as_str().trim_start_matches('#');
        let red = u8::from_str_radix(&digits[0..2], 16).map_err(|err| CoreError::CorruptImage {
            format: "hex",
            detail: err.to_string(),
        })?;
        let green =
            u8::from_str_radix(&digits[2..4], 16).map_err(|err| CoreError::CorruptImage {
                format: "hex",
                detail: err.to_string(),
            })?;
        let blue =
            u8::from_str_radix(&digits[4..6], 16).map_err(|err| CoreError::CorruptImage {
                format: "hex",
                detail: err.to_string(),
            })?;
        Ok(RgbColor::new(red, green, blue))
    }

    fn build_sample_png() -> Result<Vec<u8>, CoreError> {
        let dims = Dimensions::new(16, 12)?;
        let mut pixels = Vec::with_capacity(16 * 12 * 3);
        for _ in 0..(16 * 12) {
            pixels.extend_from_slice(&[42, 138, 92]);
        }
        let image = RgbImage::new(dims, pixels)?;
        encode_png(&image)
    }

    #[test]
    fn apca_black_on_white_meets_base_text_threshold() {
        let contrast =
            ApcaContrast::calculate(RgbColor::new(0, 0, 0), RgbColor::new(255, 255, 255));
        assert!(contrast.meets_base_text_threshold());
    }

    #[test]
    fn apca_identical_colors_produce_zero_contrast() {
        let gray = RgbColor::new(128, 128, 128);
        let contrast = ApcaContrast::calculate(gray, gray);
        assert_eq!(contrast.abs_lc(), 0.0);
    }

    #[test]
    fn rejects_zero_dimensions() {
        let result = Dimensions::new(0, 1080);
        assert!(matches!(result, Err(CoreError::InvalidDimensions { .. })));
    }

    #[test]
    fn rejects_unrecognized_image_signature() {
        let result = select_decoder(b"not-a-valid-image-header");
        assert!(matches!(result, Err(CoreError::UnsupportedMediaFormat)));
    }

    #[test]
    fn rejects_corrupt_jpeg_payload() {
        let corrupt_jpeg = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x02, 0xDE, 0xAD];
        let target = Dimensions::new(64, 64);
        assert!(target.is_ok());
        if let Ok(dims) = target {
            let result = process_wallpaper_bytes(&corrupt_jpeg, dims, RgbColor::new(0, 0, 0));
            assert!(matches!(
                result,
                Err(CoreError::CorruptImage { format: "jpeg", .. })
            ));
        }
    }

    #[test]
    fn rejects_corrupt_png_payload() {
        let corrupt_png = b"\x89PNG\r\n\x1a\ncorrupt-payload";
        let target = Dimensions::new(64, 64);
        assert!(target.is_ok());
        if let Ok(dims) = target {
            let result = process_wallpaper_bytes(corrupt_png, dims, RgbColor::new(0, 0, 0));
            assert!(matches!(
                result,
                Err(CoreError::CorruptImage { format: "png", .. })
            ));
        }
    }

    #[test]
    fn process_wallpaper_produces_requested_monitor_dimensions() -> Result<(), CoreError> {
        let png_bytes = build_sample_png()?;
        let target = Dimensions::new(32, 24)?;
        let processed = process_wallpaper_bytes(&png_bytes, target, RgbColor::new(0, 0, 0))?;
        assert_eq!(processed.resized_wallpaper.dimensions(), target);
        Ok(())
    }

    #[test]
    fn process_wallpaper_generates_valid_webp_thumbnail() -> Result<(), CoreError> {
        let png_bytes = build_sample_png()?;
        let target = Dimensions::new(32, 24)?;
        let processed = process_wallpaper_bytes(&png_bytes, target, RgbColor::new(0, 0, 0))?;
        assert!(processed.thumbnail_webp.starts_with(b"RIFF"));
        Ok(())
    }

    #[test]
    fn write_atomic_persists_exact_content_without_leftover_temp_files() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let target = dir.path().join("state").join("active_state.json");
        write_atomic(&target, br#"{"state_revision":1}"#)?;

        let content = fs::read_to_string(&target).map_err(|source| CoreError::Io {
            path: target.clone(),
            source,
        })?;
        assert_eq!(content, r#"{"state_revision":1}"#);
        Ok(())
    }

    #[test]
    fn xdg_paths_builds_blake3_addressed_cache_path() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let paths = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let hash = ContentHash::from_bytes(b"evergreen");
        let dims = Dimensions::new(1920, 1080)?;
        let expected_name = format!("{}_1920x1080.png", hash.as_str());
        assert_eq!(
            paths
                .cached_wallpaper_path(&hash, dims)
                .file_name()
                .and_then(|n| n.to_str()),
            Some(expected_name.as_str())
        );
        Ok(())
    }

    #[test]
    fn classifies_steam_window_class_as_surgical_game() {
        let kind = classify_window_game("steam_app_730", None, GameModeSignal::Inactive);
        assert_eq!(kind, WindowGameClass::SurgicalGame);
    }

    #[test]
    fn detects_steam_app_id_inside_proc_environ() {
        let env = b"HOME=/home/user\0SteamAppId=1091500\0USER=user\0";
        let kind = classify_window_game("unknown_game", Some(env), GameModeSignal::Inactive);
        assert_eq!(kind, WindowGameClass::SurgicalGame);
    }

    #[test]
    fn visual_guard_flags_root_ssh_as_red() -> Result<(), CoreError> {
        let severity = evaluate_visual_guard("ghostty - ssh root@prod.example.com");
        let color = visual_guard_border_color(severity)?;
        assert_eq!(color.as_ref().map(HexColor::as_str), Some(GUARD_RED_HEX));
        Ok(())
    }

    #[test]
    fn visual_guard_flags_sudo_as_amber() -> Result<(), CoreError> {
        let severity = evaluate_visual_guard("sudo pacman -Syu");
        let color = visual_guard_border_color(severity)?;
        assert_eq!(color.as_ref().map(HexColor::as_str), Some(GUARD_AMBER_HEX));
        Ok(())
    }

    #[test]
    fn parses_osc133_finished_exit_code() {
        assert_eq!(
            parse_osc133_marker("133;D;127"),
            Some(Osc133Marker::CommandFinished { exit_code: 127 })
        );
    }

    #[test]
    fn parses_listening_ipv4_port_from_proc_net_tcp() {
        let sample = "\
  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00:00000000  1000        0 424242\n\
   1: 0100007F:1F91 0100007F:9999 01 00000000:00000000 00:00000000 00:00000000  1000        0 999999\n";
        let ports = parse_proc_net_tcp(sample);
        assert_eq!(
            ports,
            vec![ListeningPort {
                bind_addr: "127.0.0.1".to_owned(),
                port: 8080,
                inode: 424_242,
            }]
        );
    }

    #[test]
    fn hyprland_monitors_conf_enables_xwayland_zero_scaling() -> Result<(), CoreError> {
        let profile = MonitorProfile {
            outputs: vec![MonitorLayoutEntry {
                name: aether_protocol::MonitorName::new("DP-1")?,
                width: 2560,
                height: 1440,
                refresh_hz: 144.0,
                pos_x: 0,
                pos_y: 0,
                scale: 1.25,
                vrr: VrrMode::FullscreenOnly,
            }],
            xwayland_scaling: XWaylandScaling::ForceZeroScaling,
        };
        let rendered = render_hyprland_monitors_conf(&profile);
        assert!(rendered.contains("force_zero_scaling = true"));
        Ok(())
    }

    #[test]
    fn geometry_throttle_gate_coalesces_within_30hz_window() {
        let mut gate = GeometryThrottleGate::default();
        let t0 = std::time::Instant::now();
        let first = gate.evaluate(t0);
        let second = gate.evaluate(t0 + std::time::Duration::from_millis(10));
        let third = gate.evaluate(t0 + COMPOSITOR_GEOMETRY_MIN_INTERVAL);
        assert!(
            first == ThrottleDecision::Dispatch
                && second == ThrottleDecision::Coalesce
                && third == ThrottleDecision::Dispatch
        );
    }

    #[test]
    fn studio_apca_preview_passes_all_thresholds() -> Result<(), CoreError> {
        let report = evaluate_studio_apca(OklchColor::new(0.55, 0.14, 145.0), ThemeMode::Dark)?;
        assert!(report.passes_all_thresholds);
        Ok(())
    }

    #[test]
    fn verified_theme_bundle_exports_zstd_archive_with_sha256() -> Result<(), CoreError> {
        let manifest = aether_protocol::ThemeManifest::from_json_str(
            r#"{
                "schema_version": 2,
                "id": "evergreen",
                "name": "Evergreen",
                "author": "cesarsoriano-dev",
                "version": "1.0.0",
                "mode": "dark",
                "color_strategy": "oklch_apca",
                "default_wallpaper": "lluvia.jpg",
                "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
                "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 },
                "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }
            }"#,
        )?;
        let bundle = build_verified_theme_bundle(&manifest, &[])?;
        assert!(bundle.sha256_hex.len() == 64 && !bundle.archive_bytes.is_empty());
        Ok(())
    }

    #[test]
    fn discover_theme_wallpapers_lists_supported_images_sorted() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let themes_root = dir.path().join("themes");
        let wp_dir = themes_root.join("evergreen").join("wallpapers");
        write_atomic(&wp_dir.join("lluvia.jpg"), b"jpg-bytes")?;
        write_atomic(&wp_dir.join("amanecer.png"), b"png-bytes")?;
        write_atomic(&wp_dir.join("notes.txt"), b"ignored")?;

        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let variants = discover_theme_wallpapers(
            &themes_root,
            &aether_protocol::ThemeId::new("evergreen")?,
            &xdg,
        )?;
        let paths: Vec<&str> = variants.iter().map(|v| v.path.as_str()).collect();
        assert_eq!(
            paths,
            vec!["wallpapers/amanecer.png", "wallpapers/lluvia.jpg"]
        );
        Ok(())
    }

    #[test]
    fn discover_theme_wallpapers_attaches_cached_blake3_thumbnail() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let themes_root = dir.path().join("themes");
        let wp_bytes = b"sample-wallpaper-bytes";
        write_atomic(
            &themes_root
                .join("evergreen")
                .join("wallpapers")
                .join("bosque.webp"),
            wp_bytes,
        )?;

        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let thumb_path = xdg.cached_thumb_path(&ContentHash::from_bytes(wp_bytes));
        write_atomic(&thumb_path, b"RIFFWEBP")?;

        let variants = discover_theme_wallpapers(
            &themes_root,
            &aether_protocol::ThemeId::new("evergreen")?,
            &xdg,
        )?;
        assert_eq!(
            variants.first().and_then(|v| v.thumbnail_path.as_deref()),
            Some(thumb_path.to_string_lossy().as_ref())
        );
        Ok(())
    }

    #[test]
    fn select_next_wallpaper_variant_wraps_circularly() -> Result<(), CoreError> {
        let first = aether_protocol::WallpaperVariant {
            path: aether_protocol::SafeRelativePath::new("wallpapers/a.png")?,
            kind: aether_protocol::WallpaperKind::Static,
            thumbnail_path: None,
            resolved_path: None,
        };
        let second = aether_protocol::WallpaperVariant {
            path: aether_protocol::SafeRelativePath::new("wallpapers/b.webp")?,
            kind: aether_protocol::WallpaperKind::AnimatedWebp,
            thumbnail_path: None,
            resolved_path: None,
        };
        let variants = [first.clone(), second.clone()];
        let next = select_next_wallpaper_variant(&variants, Some(&second.path));
        assert_eq!(next, Some(&first));
        Ok(())
    }

    #[test]
    fn detect_serial_ports_finds_arduino_tty_devices() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        write_atomic(&dir.path().join("ttyACM0"), b"")?;
        write_atomic(&dir.path().join("ttyUSB1"), b"")?;
        write_atomic(&dir.path().join("null"), b"")?;
        assert_eq!(
            detect_serial_ports_in(dir.path()),
            vec!["/dev/ttyACM0".to_owned(), "/dev/ttyUSB1".to_owned()]
        );
        Ok(())
    }

    #[test]
    fn discover_installed_themes_returns_valid_summaries_sorted() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let themes_root = dir.path().join("themes");
        write_atomic(
            &themes_root.join("evergreen").join("manifest.json"),
            br#"{
                "schema_version": 2,
                "id": "evergreen",
                "name": "Evergreen",
                "author": "cesarsoriano-dev",
                "version": "1.0.0",
                "mode": "dark",
                "color_strategy": "oklch_apca",
                "default_wallpaper": "wallpapers/lluvia.jpg",
                "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
                "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 },
                "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }
            }"#,
        )?;
        write_atomic(
            &themes_root.join("broken").join("manifest.json"),
            b"{invalid",
        )?;

        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let summaries = discover_installed_themes(&themes_root, &xdg)?;
        assert_eq!(summaries.len(), 1);
        Ok(())
    }

    #[test]
    fn precompute_missing_thumbnails_creates_webp_and_skips_cached() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let themes_root = dir.path().join("themes");
        let png_bytes = build_sample_png()?;
        write_atomic(
            &themes_root
                .join("evergreen")
                .join("wallpapers")
                .join("sample.png"),
            &png_bytes,
        )?;

        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let theme_id = aether_protocol::ThemeId::new("evergreen")?;
        let first_run = precompute_missing_thumbnails(&themes_root, &theme_id, &xdg)?;
        let second_run = precompute_missing_thumbnails(&themes_root, &theme_id, &xdg)?;
        assert!(first_run == 1 && second_run == 0);
        Ok(())
    }

    #[test]
    fn compute_cpu_percent_calculates_delta_accurately() {
        let prev = parse_proc_stat_cpu("cpu  100 0 50 850 0 0 0 0\n");
        let curr = parse_proc_stat_cpu("cpu  130 0 70 900 0 0 0 0\n");
        let pct = match (prev, curr) {
            (Some(a), Some(b)) => compute_cpu_percent(a, b),
            _ => 0,
        };
        assert_eq!(pct, 50);
    }

    #[test]
    fn parse_proc_meminfo_computes_used_mib_from_available() {
        let sample = "MemTotal:       16777216 kB\nMemFree:         2097152 kB\nMemAvailable:   12582912 kB\n";
        let mem = parse_proc_meminfo(sample);
        assert_eq!(
            mem,
            Some(MemoryUsage {
                used_mib: 4096,
                total_mib: 16384,
                percent: 25,
            })
        );
    }

    #[test]
    fn read_hwmon_temperature_parses_k10temp_millidegrees() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let hwmon0 = dir.path().join("hwmon0");
        write_atomic(&hwmon0.join("name"), b"k10temp\n")?;
        write_atomic(&hwmon0.join("temp1_input"), b"54300\n")?;
        assert_eq!(read_hwmon_temperature_c(dir.path(), &["k10temp"]), Some(54));
        Ok(())
    }

    #[test]
    fn compute_disk_percent_calculates_used_ratio() {
        assert_eq!(compute_disk_percent(1000, 250), Some(75));
    }

    #[test]
    fn parse_proc_net_dev_ignores_loopback_and_sums_non_loopback() {
        let sample = "\
Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo: 9999999     100    0    0    0     0          0         0  9999999     100    0    0    0     0       0          0
 wlan0:  204800     200    0    0    0     0          0         0   102400     150    0    0    0     0       0          0
";
        let parsed = parse_proc_net_dev(sample);
        assert_eq!(
            parsed,
            Some(NetCounters {
                rx_bytes: 204_800,
                tx_bytes: 102_400,
                state: aether_protocol::NetworkConnectionState::Connected,
            })
        );
    }

    #[test]
    fn compute_net_kib_per_sec_returns_exact_delta_rate() {
        let prev = NetCounters {
            rx_bytes: 1024 * 100,
            tx_bytes: 1024 * 50,
            state: aether_protocol::NetworkConnectionState::Connected,
        };
        let curr = NetCounters {
            rx_bytes: 1024 * 300,
            tx_bytes: 1024 * 110,
            state: aether_protocol::NetworkConnectionState::Connected,
        };
        assert_eq!(compute_net_kib_per_sec(prev, curr, 2000), (100, 30));
    }

    #[test]
    fn safe_pet_patrol_lane_never_overlaps_centered_dock() {
        let lane = compute_safe_pet_patrol_lane(PatrolLaneBounds {
            screen_width: 1920.0,
            screen_height: 1080.0,
            pet_size: 86.0,
            safe_left: 28.0,
            safe_right: 28.0,
            safe_bottom: 92.0,
            dock_width: 420.0,
            dock_visible: aether_protocol::WidgetToggle::Enabled,
        });
        let dock_right_edge = (1920.0 * 0.5) + (420.0 * 0.5);
        assert!(lane.min_x > dock_right_edge && lane.max_x > lane.min_x);
    }

    #[test]
    fn synthesize_wav_bytes_emits_valid_riff_wave_header() {
        let wav = synthesize_wav_bytes(aether_protocol::SystemSoundEvent::VolumeTick);
        assert!(wav.len() > 44 && &wav[0..4] == b"RIFF" && &wav[8..12] == b"WAVE");
    }

    #[test]
    fn evaluate_sound_playback_suppresses_under_do_not_disturb() {
        let decision = evaluate_sound_playback(
            aether_protocol::SoundEffectsMode::Enabled,
            aether_protocol::NotificationMode::DoNotDisturb,
            aether_protocol::GameModeState::Inactive,
        );
        assert_eq!(decision, SoundPlaybackDecision::Suppressed);
    }

    #[test]
    fn evaluate_sound_playback_suppresses_when_muted() {
        let decision = evaluate_sound_playback(
            aether_protocol::SoundEffectsMode::Muted,
            aether_protocol::NotificationMode::Normal,
            aether_protocol::GameModeState::Inactive,
        );
        assert_eq!(decision, SoundPlaybackDecision::Suppressed);
    }

    #[test]
    fn sync_app_integrations_backs_up_preexisting_regular_file() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let config_home = dir.path().join("config");
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let existing_gtk = config_home.join("gtk-3.0").join("gtk.css");
        write_atomic(&existing_gtk, b"/* user custom css */")?;

        let _ = sync_app_integrations_in(&config_home, &xdg, "")?;
        let backup = config_home.join("gtk-3.0").join("gtk.css.aether.bak");
        assert!(backup.is_file());
        Ok(())
    }

    #[test]
    fn sync_app_integrations_backs_up_preexisting_foreign_symlink() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let config_home = dir.path().join("config");
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let foreign_target = dir.path().join("foreign-gtk4.css");
        write_atomic(&foreign_target, b"/* external theme */")?;
        let gtk4_dir = config_home.join("gtk-4.0");
        std::fs::create_dir_all(&gtk4_dir).map_err(|source| CoreError::Io {
            path: gtk4_dir.clone(),
            source,
        })?;
        let gtk4_css = gtk4_dir.join("gtk.css");
        std::os::unix::fs::symlink(&foreign_target, &gtk4_css).map_err(|source| CoreError::Io {
            path: gtk4_css.clone(),
            source,
        })?;

        let entries = sync_app_integrations_in(&config_home, &xdg, "")?;
        let gtk4 = entries
            .iter()
            .find(|e| e.target == aether_protocol::AppIntegrationTarget::Gtk4);
        assert_eq!(
            gtk4.map(|e| e.presence),
            Some(aether_protocol::IntegrationPresence::InstalledAndLinked)
        );
        let backup = gtk4_dir.join("gtk.css.aether.bak");
        assert!(std::fs::symlink_metadata(&backup).is_ok());
        assert_eq!(
            std::fs::read_link(&backup).ok().as_deref(),
            Some(foreign_target.as_path())
        );
        Ok(())
    }

    #[test]
    fn precompute_missing_default_theme_thumbnails_warms_inactive_themes() -> Result<(), CoreError>
    {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let themes_root = dir.path().join("themes");
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let theme_dir = themes_root.join("kernel-dev");
        let wp_path = theme_dir.join("wallpapers/01_kernel_core.png");
        let rgb = RgbImage::new(Dimensions::new(8, 8)?, vec![34; 8 * 8 * 3])?;
        let png_bytes = encode_png(&rgb)?;
        write_atomic(&wp_path, &png_bytes)?;
        let manifest = r#"{
            "schema_version": 2,
            "id": "kernel-dev",
            "name": "Kernel Dev",
            "author": "test",
            "version": "1.0.0",
            "mode": "dark",
            "color_strategy": "oklch_apca",
            "default_wallpaper": "wallpapers/01_kernel_core.png",
            "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
            "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 },
            "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }
        }"#;
        write_atomic(&theme_dir.join("manifest.json"), manifest.as_bytes())?;

        let before = discover_installed_themes(&themes_root, &xdg)?;
        assert_eq!(before.len(), 1);
        assert!(before[0].default_wallpaper_thumb.is_none());

        let generated = precompute_missing_default_theme_thumbnails(&themes_root, &xdg)?;
        assert_eq!(generated, 1);

        let second = precompute_missing_default_theme_thumbnails(&themes_root, &xdg)?;
        assert_eq!(second, 0);

        let after = discover_installed_themes(&themes_root, &xdg)?;
        assert!(after[0].default_wallpaper_thumb.is_some());
        Ok(())
    }

    #[test]
    fn sync_app_integrations_never_creates_dirs_for_uninstalled_apps() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let config_home = dir.path().join("config");
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));

        let entries = sync_app_integrations_in(&config_home, &xdg, "")?;
        let kitty_entry = entries
            .iter()
            .find(|e| e.target == aether_protocol::AppIntegrationTarget::Kitty);
        assert!(
            kitty_entry
                .is_some_and(|e| e.presence == aether_protocol::IntegrationPresence::NotInstalled)
                && !config_home.join("kitty").exists()
        );
        Ok(())
    }

    #[test]
    fn sync_app_integrations_links_detected_app_from_path_idempotently() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let config_home = dir.path().join("config");
        let fake_bin = dir.path().join("bin");
        write_atomic(&fake_bin.join("kitty"), b"#!/bin/sh\n")?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let path_env = fake_bin.to_string_lossy().into_owned();

        let _ = sync_app_integrations_in(&config_home, &xdg, &path_env)?;
        let second = sync_app_integrations_in(&config_home, &xdg, &path_env)?;
        let kitty = second
            .iter()
            .find(|e| e.target == aether_protocol::AppIntegrationTarget::Kitty);
        assert_eq!(
            kitty.map(|e| e.presence),
            Some(aether_protocol::IntegrationPresence::InstalledAndLinked)
        );
        Ok(())
    }

    #[test]
    fn pet_patrol_engine_bounces_off_right_edge_and_flips_direction() -> Result<(), CoreError> {
        let mut engine = PetPatrolEngine::new(0.95, aether_protocol::FacingDirection::Right);
        let speed = aether_protocol::PetSpeed::new(100)?;
        let state = engine.step(1.0, speed, 1000.0);
        assert!(
            state.direction == aether_protocol::FacingDirection::Left
                && (state.normalized_x - 0.95).abs() < 1e-6
        );
        Ok(())
    }

    #[test]
    fn pet_patrol_engine_bounces_off_left_edge_and_flips_direction() -> Result<(), CoreError> {
        let mut engine = PetPatrolEngine::new(0.05, aether_protocol::FacingDirection::Left);
        let speed = aether_protocol::PetSpeed::new(100)?;
        let state = engine.step(1.0, speed, 1000.0);
        assert!(
            state.direction == aether_protocol::FacingDirection::Right
                && (state.normalized_x - 0.05).abs() < 1e-6
        );
        Ok(())
    }

    #[test]
    fn desktop_widgets_auto_suspend_during_active_game_mode() {
        let cfg = aether_protocol::DesktopWidgetsConfig::default();
        let state = evaluate_widgets_runtime_state(
            &cfg,
            aether_protocol::GameModeState::Active,
            aether_protocol::PerformanceProfile::Performance,
            aether_protocol::WidgetToggle::Disabled,
        );
        assert_eq!(
            state,
            aether_protocol::DesktopWidgetsSuspendReason::SuspendedByGameMode
        );
    }

    #[test]
    fn desktop_widgets_suspend_under_power_saver_eco_mode() {
        let cfg = aether_protocol::DesktopWidgetsConfig::default();
        let state = evaluate_widgets_runtime_state(
            &cfg,
            aether_protocol::GameModeState::Inactive,
            aether_protocol::PerformanceProfile::PowerSaver,
            aether_protocol::WidgetToggle::Disabled,
        );
        assert_eq!(
            state,
            aether_protocol::DesktopWidgetsSuspendReason::SuspendedByEcoMode
        );
    }

    #[test]
    fn desktop_widgets_report_disabled_by_user_when_master_toggle_off() {
        let cfg = aether_protocol::DesktopWidgetsConfig {
            enabled: aether_protocol::WidgetToggle::Disabled,
            ..aether_protocol::DesktopWidgetsConfig::default()
        };
        let state = evaluate_widgets_runtime_state(
            &cfg,
            aether_protocol::GameModeState::Inactive,
            aether_protocol::PerformanceProfile::Balanced,
            aether_protocol::WidgetToggle::Disabled,
        );
        assert_eq!(
            state,
            aether_protocol::DesktopWidgetsSuspendReason::DisabledByUser
        );
    }

    #[test]
    fn resolve_effective_pet_uses_theme_default_when_present_on_disk() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let themes_root = dir.path().join("themes");
        let theme_id = aether_protocol::ThemeId::new("evergreen")?;
        let pet_file = themes_root
            .join("evergreen")
            .join("pets")
            .join("forest_spirit.webp");
        write_atomic(&pet_file, b"RIFFWEBP")?;

        let rel = aether_protocol::PetAssetPath::new("pets/forest_spirit.webp")?;
        let resolved = resolve_effective_pet_asset(
            &aether_protocol::PetAssetSource::ThemeDefault,
            &themes_root,
            &theme_id,
            Some(&rel),
        );
        assert_eq!(resolved, Some(pet_file.to_string_lossy().into_owned()));
        Ok(())
    }

    #[test]
    fn resolve_effective_pet_preserves_custom_override_across_themes() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let theme_id = aether_protocol::ThemeId::new("nordic-pine")?;
        let theme_pet = aether_protocol::PetAssetPath::new("pets/wolf.gif")?;
        let custom = aether_protocol::PetAssetPath::new("/home/lesorius/custom.webp")?;

        let resolved = resolve_effective_pet_asset(
            &aether_protocol::PetAssetSource::CustomOverride(custom),
            dir.path(),
            &theme_id,
            Some(&theme_pet),
        );
        assert_eq!(resolved.as_deref(), Some("/home/lesorius/custom.webp"));
        Ok(())
    }

    #[test]
    fn resolve_widget_appearance_follows_theme_profile_under_theme_default() -> Result<(), CoreError>
    {
        let cfg = aether_protocol::DesktopWidgetsConfig::default();
        let profile = aether_protocol::ThemeWidgetsProfile {
            surface_style: aether_protocol::WidgetSurfaceStyle::FrostedMinimal,
            gauge_style: aether_protocol::WidgetGaugeStyle::CompactNumeric,
            default_quote: Some(aether_protocol::ClockQuote::new("Respira profundo.")?),
            accent_glow: aether_protocol::WidgetGlowLevel::Vivid,
            visualizer_style: aether_protocol::VisualizerStyle::ThemeDefault,
        };
        let resolved = resolve_effective_widget_appearance(&cfg, Some(&profile));
        assert_eq!(
            resolved.surface_style,
            aether_protocol::WidgetSurfaceStyle::FrostedMinimal
        );
        Ok(())
    }

    #[test]
    fn resolve_widget_appearance_preserves_custom_override_across_themes() {
        let cfg = aether_protocol::DesktopWidgetsConfig {
            style_source: aether_protocol::WidgetStyleSource::CustomOverride {
                surface_style: aether_protocol::WidgetSurfaceStyle::TechnicalFrame,
                gauge_style: aether_protocol::WidgetGaugeStyle::LinearBar,
                accent_glow: aether_protocol::WidgetGlowLevel::None,
            },
            ..aether_protocol::DesktopWidgetsConfig::default()
        };
        let profile = aether_protocol::ThemeWidgetsProfile {
            surface_style: aether_protocol::WidgetSurfaceStyle::FrostedMinimal,
            gauge_style: aether_protocol::WidgetGaugeStyle::RadialArc,
            default_quote: None,
            accent_glow: aether_protocol::WidgetGlowLevel::Vivid,
            visualizer_style: aether_protocol::VisualizerStyle::ThemeDefault,
        };
        let resolved = resolve_effective_widget_appearance(&cfg, Some(&profile));
        assert_eq!(
            resolved.gauge_style,
            aether_protocol::WidgetGaugeStyle::LinearBar
        );
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1000))]

        #[test]
        fn proptest_dark_mode_palettes_always_meet_apca_thresholds(
            lightness in 0.0f64..=1.0,
            chroma in 0.0f64..=0.35,
            hue in 0.0f64..360.0,
        ) {
            let seed = OklchColor::new(lightness, chroma, hue);
            let palette = derive_palette_from_seed(seed, ThemeMode::Dark);
            prop_assert!(palette.is_ok());
            if let Ok(palette) = palette {
                let bg = hex_to_rgb(&palette.syntax.background);
                let fg = hex_to_rgb(&palette.syntax.foreground);
                let kw = hex_to_rgb(&palette.syntax.keyword);
                let fn_tok = hex_to_rgb(&palette.syntax.function);
                let str_tok = hex_to_rgb(&palette.syntax.string);
                let const_tok = hex_to_rgb(&palette.syntax.constant);
                let comment = hex_to_rgb(&palette.syntax.comment);
                let ty = hex_to_rgb(&palette.syntax.type_name);
                if let (Ok(bg), Ok(fg), Ok(kw), Ok(fn_tok), Ok(str_tok), Ok(const_tok), Ok(comment), Ok(ty)) =
                    (bg, fg, kw, fn_tok, str_tok, const_tok, comment, ty)
                {
                    let all_pass = ApcaContrast::calculate(fg, bg).meets_base_text_threshold()
                        && [kw, fn_tok, str_tok, const_tok, comment, ty]
                            .into_iter()
                            .all(|tok| ApcaContrast::calculate(tok, bg).meets_syntax_threshold());
                    prop_assert!(all_pass);
                }
            }
        }

        #[test]
        fn proptest_light_mode_palettes_always_meet_apca_thresholds(
            lightness in 0.0f64..=1.0,
            chroma in 0.0f64..=0.35,
            hue in 0.0f64..360.0,
        ) {
            let seed = OklchColor::new(lightness, chroma, hue);
            let palette = derive_palette_from_seed(seed, ThemeMode::Light);
            prop_assert!(palette.is_ok());
            if let Ok(palette) = palette {
                let bg = hex_to_rgb(&palette.syntax.background);
                let fg = hex_to_rgb(&palette.syntax.foreground);
                let kw = hex_to_rgb(&palette.syntax.keyword);
                let fn_tok = hex_to_rgb(&palette.syntax.function);
                let str_tok = hex_to_rgb(&palette.syntax.string);
                let const_tok = hex_to_rgb(&palette.syntax.constant);
                let comment = hex_to_rgb(&palette.syntax.comment);
                let ty = hex_to_rgb(&palette.syntax.type_name);
                if let (Ok(bg), Ok(fg), Ok(kw), Ok(fn_tok), Ok(str_tok), Ok(const_tok), Ok(comment), Ok(ty)) =
                    (bg, fg, kw, fn_tok, str_tok, const_tok, comment, ty)
                {
                    let all_pass = ApcaContrast::calculate(fg, bg).meets_base_text_threshold()
                        && [kw, fn_tok, str_tok, const_tok, comment, ty]
                            .into_iter()
                            .all(|tok| ApcaContrast::calculate(tok, bg).meets_syntax_threshold());
                    prop_assert!(all_pass);
                }
            }
        }
    }

    #[test]
    fn classify_wallpaper_file_detects_animated_webp_via_anim_chunk() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let webp_path = dir.path().join("08_lluvia_bosque_loop.webp");
        let mut bytes = Vec::from(*b"RIFF\x24\x00\x00\x00WEBPVP8X");
        bytes.extend_from_slice(&[0u8; 10]);
        bytes.extend_from_slice(b"ANIM");
        bytes.extend_from_slice(&[0u8; 8]);
        write_atomic(&webp_path, &bytes)?;
        assert_eq!(
            classify_wallpaper_file(&webp_path),
            aether_protocol::WallpaperKind::AnimatedWebp
        );
        Ok(())
    }

    #[test]
    fn classify_wallpaper_file_treats_static_webp_without_anim_chunk_as_static()
    -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let webp_path = dir.path().join("still.webp");
        let bytes = b"RIFF\x18\x00\x00\x00WEBPVP8 \x0c\x00\x00\x00\x00\x00\x00\x00";
        write_atomic(&webp_path, bytes)?;
        assert_eq!(
            classify_wallpaper_file(&webp_path),
            aether_protocol::WallpaperKind::Static
        );
        Ok(())
    }

    #[test]
    fn classify_wallpaper_file_detects_webm_and_mp4_as_video() -> Result<(), CoreError> {
        let dir = tempdir().map_err(|source| CoreError::Io {
            path: std::path::PathBuf::from("tempdir"),
            source,
        })?;
        let webm_path = dir.path().join("01_loop.webm");
        write_atomic(
            &webm_path,
            &[0x1a, 0x45, 0xdf, 0xa3, 0x9f, 0x42, 0x86, 0x81],
        )?;
        assert_eq!(
            classify_wallpaper_file(&webm_path),
            aether_protocol::WallpaperKind::Video
        );

        let mp4_path = dir.path().join("02_loop.mp4");
        write_atomic(&mp4_path, b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00")?;
        assert_eq!(
            classify_wallpaper_file(&mp4_path),
            aether_protocol::WallpaperKind::Video
        );
        Ok(())
    }

    #[test]
    fn hybrid_palette_derives_apca_safe_secondary_and_tertiary_for_all_harmonies()
    -> Result<(), CoreError> {
        let seed = OklchColor::new(0.62, 0.14, 290.0);
        for harmony in [
            aether_protocol::PaletteHarmony::Monochrome,
            aether_protocol::PaletteHarmony::Analogous,
            aether_protocol::PaletteHarmony::Complementary,
            aether_protocol::PaletteHarmony::Triadic,
        ] {
            let overrides = aether_protocol::PaletteOverrides {
                harmony,
                ..Default::default()
            };
            let palette = derive_palette_with_overrides(seed, ThemeMode::Dark, Some(&overrides))?;
            let surface = hex_to_rgb(&palette.material.surface)?;
            let secondary = hex_to_rgb(&palette.material.secondary)?;
            let tertiary = hex_to_rgb(&palette.material.tertiary)?;
            assert!(ApcaContrast::calculate(secondary, surface).meets_syntax_threshold());
            assert!(ApcaContrast::calculate(tertiary, surface).meets_syntax_threshold());
        }
        Ok(())
    }

    #[test]
    fn hybrid_palette_preserves_explicit_apca_safe_secondary_and_tertiary() -> Result<(), CoreError>
    {
        let overrides = aether_protocol::PaletteOverrides {
            seed: Some(HexColor::new("#a855f7")?),
            primary: Some(HexColor::new("#c084fc")?),
            secondary: Some(HexColor::new("#38bdf8")?),
            tertiary: Some(HexColor::new("#f472b6")?),
            surface: Some(HexColor::new("#0f0b18")?),
            accents: None,
            harmony: aether_protocol::PaletteHarmony::Triadic,
        };
        let palette = derive_palette_with_overrides(
            OklchColor::new(0.62, 0.14, 290.0),
            ThemeMode::Dark,
            Some(&overrides),
        )?;
        assert_eq!(palette.material.surface.as_str(), "#0f0b18");
        assert_eq!(palette.material.secondary.as_str(), "#38bdf8");
        assert_eq!(
            palette.material.accent_mode,
            aether_protocol::AccentMode::Hybrid
        );
        assert_eq!(palette.material.accent_slots.len(), 12);
        let surface = hex_to_rgb(&palette.material.surface)?;
        let tertiary = hex_to_rgb(&palette.material.tertiary)?;
        assert!(ApcaContrast::calculate(tertiary, surface).meets_syntax_threshold());
        Ok(())
    }

    #[test]
    fn mono_theme_evergreen_preserves_mono_mode_and_12_slots() -> Result<(), CoreError> {
        let overrides = aether_protocol::PaletteOverrides {
            seed: Some(HexColor::new("#34d399")?),
            primary: Some(HexColor::new("#34d399")?),
            secondary: None,
            tertiary: None,
            surface: None,
            accents: None,
            harmony: aether_protocol::PaletteHarmony::Analogous,
        };
        let palette = derive_palette_with_overrides(
            OklchColor::new(0.74, 0.14, 160.0),
            ThemeMode::Dark,
            Some(&overrides),
        )?;
        assert_eq!(
            palette.material.accent_mode,
            aether_protocol::AccentMode::Mono
        );
        assert_eq!(palette.material.accent_count, 1);
        assert_eq!(palette.material.accent_slots.len(), 12);
        assert_eq!(palette.material.accent_text_slots.len(), 12);
        Ok(())
    }

    #[test]
    fn multihybrid_five_and_twelve_accents_guarantee_apca_text_slots() -> Result<(), CoreError> {
        let five_hex = ["#ef4444", "#f59e0b", "#10b981", "#3b82f6", "#a855f7"];
        let five: Vec<HexColor> = five_hex
            .iter()
            .map(|h| HexColor::new(*h))
            .collect::<Result<_, _>>()?;
        let ov5 = aether_protocol::PaletteOverrides {
            seed: Some(HexColor::new("#ef4444")?),
            surface: Some(HexColor::new("#100d14")?),
            accents: Some(five),
            harmony: aether_protocol::PaletteHarmony::Spectrum,
            ..Default::default()
        };
        let pal5 = derive_palette_with_overrides(
            OklchColor::new(0.65, 0.16, 25.0),
            ThemeMode::Dark,
            Some(&ov5),
        )?;
        assert_eq!(
            pal5.material.accent_mode,
            aether_protocol::AccentMode::Multihybrid
        );
        assert_eq!(pal5.material.accent_count, 5);
        assert_eq!(pal5.material.accent_slots.len(), 12);
        let surf5 = hex_to_rgb(&pal5.material.surface)?;
        for txt in &pal5.material.accent_text_slots {
            assert!(ApcaContrast::calculate(hex_to_rgb(txt)?, surf5).meets_syntax_threshold());
        }

        let twelve_hex = [
            "#ef4444", "#f97316", "#f59e0b", "#eab308", "#84cc16", "#22c55e", "#10b981", "#14b8a6",
            "#06b6d4", "#3b82f6", "#6366f1", "#a855f7",
        ];
        let twelve: Vec<HexColor> = twelve_hex
            .iter()
            .map(|h| HexColor::new(*h))
            .collect::<Result<_, _>>()?;
        let ov12 = aether_protocol::PaletteOverrides {
            seed: Some(HexColor::new("#ef4444")?),
            surface: Some(HexColor::new("#f8fafc")?),
            accents: Some(twelve),
            harmony: aether_protocol::PaletteHarmony::Multihybrid,
            ..Default::default()
        };
        let pal12 = derive_palette_with_overrides(
            OklchColor::new(0.55, 0.16, 25.0),
            ThemeMode::Light,
            Some(&ov12),
        )?;
        assert_eq!(
            pal12.material.accent_mode,
            aether_protocol::AccentMode::Multihybrid
        );
        assert_eq!(pal12.material.accent_count, 12);
        assert_eq!(pal12.material.accent_slots.len(), 12);
        let surf12 = hex_to_rgb(&pal12.material.surface)?;
        for txt in &pal12.material.accent_text_slots {
            assert!(ApcaContrast::calculate(hex_to_rgb(txt)?, surf12).meets_syntax_threshold());
        }
        Ok(())
    }
}
