use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

use aether_core::cli_i18n::{CliMessage, cli_text, resolve_cli_language};
use aether_core::theme_catalog::load_theme_registry;
use aether_core::{
    GlassCapabilityInputs, StoreQuery, asset_quality_spec, build_store_catalog,
    delete_installed_theme_safe, estimate_profile_footprint_mib, execute_theme_prune,
    filter_and_paginate_store, glass_surface_alpha, is_software_renderer_hint, resolve_glass_mode,
    resolve_store_registry_path, validate_store_theme_id,
};
use aether_protocol::{
    AssetQualityProfile, AssetQualityStatusPayload, EffectiveGlassMode, GlassModeOverride,
    GlassStatusPayload, IpcEvent, IpcEventPayload, StoreActionOutcome, ThemePrunePolicy,
    UiLanguage,
};

use super::ServerContext;

fn current_lang(ui_lang: Option<UiLanguage>) -> UiLanguage {
    resolve_cli_language(
        ui_lang,
        std::env::var("LC_ALL").ok().as_deref(),
        std::env::var("LC_MESSAGES").ok().as_deref(),
        std::env::var("LANG").ok().as_deref(),
    )
}

pub(super) async fn handle_get_store_catalog(
    ctx: &ServerContext,
    page: u32,
    page_size: u32,
    filter_mode: Option<String>,
    filter_installed: Option<String>,
    filter_source: Option<String>,
    query: Option<String>,
) -> Option<IpcEvent> {
    let (themes_root, summaries, active_theme, revision) =
        ctx.state.lock().await.store_catalog_inputs();

    let active_clone = active_theme.clone();
    let result = tokio::task::spawn_blocking(move || {
        let all = build_store_catalog(&themes_root, &summaries, &active_clone, true);
        filter_and_paginate_store(
            &all,
            &StoreQuery {
                page,
                page_size,
                filter_mode: filter_mode.as_deref(),
                filter_installed: filter_installed.as_deref(),
                filter_source: filter_source.as_deref(),
                query: query.as_deref(),
            },
        )
    })
    .await
    .ok()?;

    Some(IpcEvent::new(
        revision,
        IpcEventPayload::StoreCatalogReady {
            items: result.items,
            total_matching: result.total_matching,
            total_catalog: result.total_catalog,
            installed_count: result.installed_count,
            page: result.page,
            page_size: result.page_size,
            active_theme,
        },
    ))
}

pub(super) async fn handle_remove_installed_theme(
    ctx: &ServerContext,
    theme_id: String,
) -> Option<IpcEvent> {
    let (themes_root, active_theme, ui_lang) = {
        let guard = ctx.state.lock().await;
        (
            guard.themes_root(),
            guard.active_theme_id().as_str().to_owned(),
            Some(guard.ui_language()),
        )
    };
    let lang = current_lang(ui_lang);
    let id_for_task = theme_id.clone();

    let delete_res = tokio::task::spawn_blocking(move || {
        delete_installed_theme_safe(&themes_root, &id_for_task, &active_theme)
    })
    .await;

    let (ok, code, message, revision) = match delete_res {
        Ok(Ok(_removed_path)) => {
            let rev = ctx.state.lock().await.refresh_themes_after_store_change();
            (
                true,
                "ok".to_owned(),
                format!("{}: {theme_id}", cli_text(lang, CliMessage::StoreRemoved)),
                rev,
            )
        }
        Ok(Err(err)) => {
            let rev = ctx.state.lock().await.state_revision();
            let msg_key = match err.code() {
                "active_theme_protected" => CliMessage::StoreActiveProtected,
                "git_checkout_protected" => CliMessage::PruneGitProtected,
                "invalid_theme_id" | "path_escape_blocked" => CliMessage::StoreInvalidId,
                "not_installed" => CliMessage::StoreNotInstalled,
                _ => CliMessage::StoreDeleteFailed,
            };
            (
                false,
                err.code().to_owned(),
                format!("{}: {theme_id}", cli_text(lang, msg_key)),
                rev,
            )
        }
        Err(_) => {
            let rev = ctx.state.lock().await.state_revision();
            (
                false,
                "delete_failed".to_owned(),
                format!(
                    "{}: {theme_id}",
                    cli_text(lang, CliMessage::StoreDeleteFailed)
                ),
                rev,
            )
        }
    };

    Some(store_outcome_event(
        ok, "remove", theme_id, &code, message, revision,
    ))
}

pub(super) async fn handle_install_store_theme(
    ctx: &ServerContext,
    theme_id: String,
) -> Option<IpcEvent> {
    let (themes_root, summaries, ui_lang, revision) = {
        let guard = ctx.state.lock().await;
        let (root, list, _, rev) = guard.store_catalog_inputs();
        (root, list, Some(guard.ui_language()), rev)
    };
    let lang = current_lang(ui_lang);

    if !validate_store_theme_id(&theme_id) {
        return Some(store_outcome_event(
            false,
            "install",
            theme_id.clone(),
            "invalid_theme_id",
            format!("{}: {theme_id}", cli_text(lang, CliMessage::StoreInvalidId)),
            revision,
        ));
    }

    if summaries.iter().any(|t| t.id.as_str() == theme_id) {
        return Some(store_outcome_event(
            true,
            "install",
            theme_id.clone(),
            "already_installed",
            format!(
                "{}: {theme_id}",
                cli_text(lang, CliMessage::StoreAlreadyInstalled)
            ),
            revision,
        ));
    }

    let id_for_lookup = theme_id.clone();
    let entry_opt = tokio::task::spawn_blocking(move || {
        resolve_store_registry_path(&themes_root)
            .and_then(|p| load_theme_registry(&p).ok())
            .and_then(|reg| reg.themes.into_iter().find(|t| t.id == id_for_lookup))
    })
    .await
    .ok()
    .flatten();

    let Some((download_url, signature_url, blake3_opt, sha256_opt)) = entry_opt.and_then(|entry| {
        Some((
            entry.download_url?,
            entry.signature_url?,
            entry.bundle_blake3,
            entry.bundle_sha256,
        ))
    }) else {
        return Some(store_outcome_event(
            false,
            "install",
            theme_id.clone(),
            "offline_unavailable",
            format!(
                "{}: {theme_id}",
                cli_text(lang, CliMessage::StoreOfflineUnavailable)
            ),
            revision,
        ));
    };

    let spec = RemoteBundleSpec {
        theme_id,
        download_url,
        signature_url,
        blake3: blake3_opt,
        sha256: sha256_opt,
        lang,
        revision,
    };
    fetch_and_install_remote_bundle(ctx, spec).await
}

struct RemoteBundleSpec {
    theme_id: String,
    download_url: String,
    signature_url: String,
    blake3: Option<String>,
    sha256: Option<String>,
    lang: UiLanguage,
    revision: u64,
}

async fn fetch_and_install_remote_bundle(
    ctx: &ServerContext,
    spec: RemoteBundleSpec,
) -> Option<IpcEvent> {
    let RemoteBundleSpec {
        theme_id,
        download_url,
        signature_url,
        blake3: blake3_opt,
        sha256: sha256_opt,
        lang,
        revision,
    } = spec;
    let cache_dir = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
        .map_or_else(std::env::temp_dir, |c| c.join("aether").join("store"));
    if std::fs::create_dir_all(&cache_dir).is_err() {
        return Some(store_outcome_event(
            false,
            "install",
            theme_id.clone(),
            "install_failed",
            format!(
                "{}: {theme_id}",
                cli_text(lang, CliMessage::StoreOfflineUnavailable)
            ),
            revision,
        ));
    }
    let archive_path = cache_dir.join(format!("{theme_id}.aether.tar.zst"));
    let mut cmd = tokio::process::Command::new("aetherctl");
    cmd.args([
        "theme",
        "fetch",
        &download_url,
        "--out",
        &archive_path.to_string_lossy(),
        "--theme-id",
        &theme_id,
        "--signature-url",
        &signature_url,
    ]);
    if let Some(blake3) = blake3_opt {
        cmd.args(["--blake3", &blake3]);
    }
    if let Some(sha256) = sha256_opt {
        cmd.args(["--sha256", &sha256]);
    }
    let install_status = cmd.output().await;
    let _ = std::fs::remove_file(&archive_path);

    match install_status {
        Ok(output) if output.status.success() => {
            let rev = ctx.state.lock().await.refresh_themes_after_store_change();
            Some(store_outcome_event(
                true,
                "install",
                theme_id.clone(),
                "ok",
                format!("{}: {theme_id}", cli_text(lang, CliMessage::StoreInstalled)),
                rev,
            ))
        }
        _ => Some(store_outcome_event(
            false,
            "install",
            theme_id.clone(),
            "install_failed",
            format!(
                "{}: {theme_id}",
                cli_text(lang, CliMessage::StoreOfflineUnavailable)
            ),
            revision,
        )),
    }
}

fn store_outcome_event(
    ok: bool,
    action: &str,
    theme_id: String,
    code: &str,
    message: String,
    revision: u64,
) -> IpcEvent {
    IpcEvent::new(
        revision,
        IpcEventPayload::StoreActionCompleted {
            outcome: StoreActionOutcome {
                ok,
                action: action.to_owned(),
                theme_id,
                code: code.to_owned(),
                message,
                state_revision: revision,
            },
        },
    )
}

pub(super) async fn handle_prune_themes(
    ctx: &ServerContext,
    policy: ThemePrunePolicy,
    dry_run: bool,
) -> Option<IpcEvent> {
    let (themes_root, cache_dir, active_theme, ui_lang, revision) = {
        let guard = ctx.state.lock().await;
        (
            guard.themes_root(),
            guard.store_cache_dir(),
            guard.active_theme_id().as_str().to_owned(),
            Some(guard.ui_language()),
            guard.state_revision(),
        )
    };
    let lang = current_lang(ui_lang);
    let now_unix = policy.now_unix.unwrap_or_else(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    });

    let mut report = tokio::task::spawn_blocking(move || {
        execute_theme_prune(
            &themes_root,
            Some(&cache_dir),
            &active_theme,
            &BTreeSet::new(),
            &policy,
            dry_run,
            now_unix,
        )
    })
    .await
    .ok()?;

    let final_rev = if !dry_run && report.ok && report.reclaimed_theme_bytes > 0 {
        ctx.state.lock().await.refresh_themes_after_store_change()
    } else {
        revision
    };

    let msg_key = match report.code.as_str() {
        "dry_run_ready" => CliMessage::PruneDryRunReady,
        "ok" => CliMessage::PruneCompleted,
        "active_theme_unknown" => CliMessage::PruneActiveUnknown,
        "git_checkout_protected" => CliMessage::PruneGitProtected,
        _ => CliMessage::PruneFailed,
    };
    report.message = cli_text(lang, msg_key).to_owned();

    Some(IpcEvent::new(
        final_rev,
        IpcEventPayload::ThemePruneCompleted { report },
    ))
}

fn build_quality_status(
    profile: AssetQualityProfile,
    installed_theme_count: u32,
    code: &str,
    message: String,
) -> AssetQualityStatusPayload {
    let spec = asset_quality_spec(profile);
    AssetQualityStatusPayload {
        profile,
        max_width_px: spec.max_width_px,
        max_height_px: spec.max_height_px,
        target_theme_mib: spec.target_theme_mib,
        estimated_catalog_mib: estimate_profile_footprint_mib(profile, installed_theme_count),
        installed_theme_count,
        code: code.to_owned(),
        message,
    }
}

pub(super) async fn handle_get_asset_quality_profile(ctx: &ServerContext) -> Option<IpcEvent> {
    let (profile, count, ui_lang, rev) = {
        let guard = ctx.state.lock().await;
        (
            guard.asset_quality_profile(),
            guard.installed_theme_count(),
            Some(guard.ui_language()),
            guard.state_revision(),
        )
    };
    let lang = current_lang(ui_lang);
    let status = build_quality_status(
        profile,
        count,
        "ok",
        cli_text(lang, CliMessage::QualityStatusOk).to_owned(),
    );
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::AssetQualityProfileReady { status },
    ))
}

pub(super) async fn handle_set_asset_quality_profile(
    ctx: &ServerContext,
    profile: AssetQualityProfile,
) -> Option<IpcEvent> {
    let mut guard = ctx.state.lock().await;
    let lang = current_lang(Some(guard.ui_language()));
    let count = guard.installed_theme_count();
    let rev = match guard.set_asset_quality_profile(profile) {
        Ok(r) => r,
        Err(_) => guard.state_revision(),
    };
    let status = build_quality_status(
        profile,
        count,
        "ok",
        cli_text(lang, CliMessage::QualityUpdated).to_owned(),
    );
    let ev = IpcEvent::new(rev, IpcEventPayload::AssetQualityProfileChanged { status });
    guard.broadcast(&ev);
    Some(ev)
}

fn detect_software_renderer_env() -> bool {
    for var in [
        "LIBGL_ALWAYS_SOFTWARE",
        "MESA_LOADER_DRIVER_OVERRIDE",
        "GALLIUM_DRIVER",
    ] {
        if let Ok(val) = std::env::var(var)
            && is_software_renderer_hint(&val)
        {
            return true;
        }
    }
    false
}

async fn probe_compositor_blur(ctx: &ServerContext) -> (bool, bool) {
    let Some(compositor) = ctx.compositor.as_ref() else {
        return (false, false);
    };
    compositor
        .query_blur_capability()
        .await
        .unwrap_or((false, false))
}

fn build_glass_status(
    inputs: GlassCapabilityInputs,
    effective: EffectiveGlassMode,
    code: &str,
    message: String,
) -> GlassStatusPayload {
    GlassStatusPayload {
        override_mode: inputs.user_override,
        effective_mode: effective,
        compositor_supports_blur: inputs.compositor_supports_blur,
        blur_enabled: inputs.blur_enabled,
        software_renderer: inputs.software_renderer,
        eco_mode: inputs.eco_mode,
        alpha: glass_surface_alpha(effective),
        code: code.to_owned(),
        message,
    }
}

pub(super) async fn handle_get_glass_status(ctx: &ServerContext) -> Option<IpcEvent> {
    let (compositor_supports_blur, blur_enabled) = probe_compositor_blur(ctx).await;
    let software_renderer = detect_software_renderer_env();
    let (override_mode, eco_mode, ui_lang, rev) = {
        let guard = ctx.state.lock().await;
        (
            guard.glass_mode_override(),
            guard.is_eco_mode(),
            Some(guard.ui_language()),
            guard.state_revision(),
        )
    };
    let inputs = GlassCapabilityInputs {
        compositor_supports_blur,
        blur_enabled,
        software_renderer,
        eco_mode,
        user_override: override_mode,
    };
    let effective = resolve_glass_mode(inputs);
    ctx.state.lock().await.sync_effective_glass_mode(effective);
    let lang = current_lang(ui_lang);
    let status = build_glass_status(
        inputs,
        effective,
        "ok",
        cli_text(lang, CliMessage::GlassStatusOk).to_owned(),
    );
    Some(IpcEvent::new(
        rev,
        IpcEventPayload::GlassStatusReady { status },
    ))
}

pub(super) async fn handle_set_glass_mode_override(
    ctx: &ServerContext,
    mode: GlassModeOverride,
) -> Option<IpcEvent> {
    let (compositor_supports_blur, blur_enabled) = probe_compositor_blur(ctx).await;
    let software_renderer = detect_software_renderer_env();
    let ev = {
        let mut guard = ctx.state.lock().await;
        let eco_mode = guard.is_eco_mode();
        let lang = current_lang(Some(guard.ui_language()));
        let inputs = GlassCapabilityInputs {
            compositor_supports_blur,
            blur_enabled,
            software_renderer,
            eco_mode,
            user_override: mode,
        };
        let effective = resolve_glass_mode(inputs);
        let rev = match guard.set_glass_mode(mode, effective) {
            Ok(r) => r,
            Err(_) => guard.state_revision(),
        };
        let status = build_glass_status(
            inputs,
            effective,
            "ok",
            cli_text(lang, CliMessage::GlassUpdated).to_owned(),
        );
        let ev = IpcEvent::new(rev, IpcEventPayload::GlassModeChanged { status });
        guard.broadcast(&ev);
        ev
    };
    super::sync_niri_theme_fragment(&ctx.state, ctx.compositor.as_ref()).await;
    Some(ev)
}
