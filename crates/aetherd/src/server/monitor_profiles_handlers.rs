use std::sync::Arc;

use aether_compositor::{CompositorBackend, MonitorTopologyEntry};
use aether_core::{
    CliMessage, build_extend_outputs, build_mirror_outputs, build_monitor_fingerprint, cli_text,
    compute_topology_key, current_env_cli_language, delete_monitor_profile,
    format_profile_not_found, load_monitor_profiles, match_edid_profile,
    truncate_monitor_profiles_for_ipc, upsert_monitor_profile, validate_anti_blackout,
};
use aether_protocol::{
    IpcEvent, IpcEventPayload, MonitorFingerprint, MonitorProfileOutputRule, MonitorProfileRule,
    MonitorProfilesStatusPayload, PresentationMode,
};
use tokio::sync::Mutex;
use tracing::{info, warn};

use crate::monitor_profiles_runtime::{monitor_profiles_path, save_monitor_profiles};
use crate::state::DaemonState;

use super::ServerContext;

fn err_event(revision: u64, code: &str, message: String) -> IpcEvent {
    IpcEvent::new(
        revision,
        IpcEventPayload::Error {
            code: code.to_owned(),
            message,
        },
    )
}

async fn current_lang(ctx: &ServerContext) -> aether_protocol::UiLanguage {
    let ui_lang = ctx.state.lock().await.ui_language();
    current_env_cli_language(Some(ui_lang))
}

fn topology_to_parts(
    entries: &[MonitorTopologyEntry],
) -> (
    Vec<MonitorFingerprint>,
    Vec<MonitorProfileOutputRule>,
    String,
) {
    let fingerprints: Vec<MonitorFingerprint> = entries
        .iter()
        .map(|entry| {
            build_monitor_fingerprint(&entry.connector, &entry.make, &entry.model, &entry.serial)
        })
        .collect();
    let outputs: Vec<MonitorProfileOutputRule> =
        entries.iter().map(|entry| entry.output.clone()).collect();
    let key = compute_topology_key(&fingerprints);
    (fingerprints, outputs, key)
}

fn detect_presentation_mode(outputs: &[MonitorProfileOutputRule]) -> PresentationMode {
    if outputs.iter().any(|out| out.mirror_of.is_some()) {
        PresentationMode::Mirror
    } else {
        PresentationMode::Extend
    }
}

pub(super) async fn hydrate_monitor_profiles(
    state: &Arc<Mutex<DaemonState>>,
    compositor: Option<&Arc<dyn CompositorBackend>>,
) {
    let path = {
        let guard = state.lock().await;
        monitor_profiles_path(&guard.xdg_paths())
    };
    let loaded = load_monitor_profiles(&path);
    let live = if let Some(backend) = compositor {
        backend.query_monitor_topology().await.unwrap_or_default()
    } else {
        Vec::new()
    };
    let (fingerprints, outputs, key) = topology_to_parts(&live);
    let matched_key = match_edid_profile(&fingerprints, &loaded).map(|p| p.topology_key.clone());
    let mode = detect_presentation_mode(&outputs);

    let mut guard = state.lock().await;
    guard.set_monitor_profiles(loaded);
    guard.set_presentation_mode_silent(mode);
    guard.set_active_monitor_profile_key(matched_key);
    if !key.is_empty() {
        guard.set_last_applied_topology_key(Some(key));
    }
    if mode == PresentationMode::Extend && !outputs.is_empty() {
        guard.set_presentation_baseline(Some(outputs));
    }
}

pub(super) async fn handle_get_monitor_profiles(ctx: &ServerContext) -> Option<IpcEvent> {
    let mirror_supported = ctx
        .compositor
        .as_ref()
        .is_some_and(|b| b.supports_presentation_mirror());
    let live = if let Some(backend) = ctx.compositor.as_ref() {
        backend.query_monitor_topology().await.unwrap_or_default()
    } else {
        Vec::new()
    };
    let (connected, outputs, topology_key) = topology_to_parts(&live);
    let mode = if live.is_empty() {
        ctx.state.lock().await.presentation_mode()
    } else {
        detect_presentation_mode(&outputs)
    };

    let guard = ctx.state.lock().await;
    let mut profiles = guard.monitor_profiles().to_vec();
    truncate_monitor_profiles_for_ipc(&mut profiles);
    let active_profile_key = if connected.is_empty() {
        guard.active_monitor_profile_key().map(str::to_owned)
    } else {
        match_edid_profile(&connected, &profiles).map(|p| p.topology_key.clone())
    };
    Some(IpcEvent::new(
        guard.state_revision(),
        IpcEventPayload::MonitorProfilesStatusReady {
            status: Box::new(MonitorProfilesStatusPayload {
                topology_key,
                connected,
                presentation_mode: mode,
                mirror_supported,
                active_profile_key,
                profiles,
            }),
        },
    ))
}

pub(super) async fn handle_upsert_monitor_profile(
    ctx: &ServerContext,
    label: String,
    presentation_mode: Option<PresentationMode>,
) -> Option<IpcEvent> {
    let Some(backend) = ctx.compositor.as_ref() else {
        let lang = current_lang(ctx).await;
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(
            rev,
            "monitor_backend_unavailable",
            cli_text(lang, CliMessage::ErrMonitorBackendUnavailable).to_owned(),
        ));
    };
    let live = match backend.query_monitor_topology().await {
        Ok(entries) => entries,
        Err(err) => {
            let rev = ctx.state.lock().await.state_revision();
            return Some(err_event(rev, "monitor_query_failed", err.to_string()));
        }
    };
    let (_fingerprints, outputs, topology_key) = topology_to_parts(&live);
    if topology_key.is_empty() || outputs.is_empty() {
        let lang = current_lang(ctx).await;
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(
            rev,
            "no_connected_monitors",
            cli_text(lang, CliMessage::ErrNoConnectedMonitors).to_owned(),
        ));
    }
    let connectors: Vec<&str> = outputs.iter().map(|o| o.connector.as_str()).collect();
    if validate_anti_blackout(&outputs, &connectors).is_err() {
        let lang = current_lang(ctx).await;
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(
            rev,
            "anti_blackout_rejected",
            cli_text(lang, CliMessage::ErrAntiBlackoutRejected).to_owned(),
        ));
    }
    let mode = presentation_mode.unwrap_or_else(|| detect_presentation_mode(&outputs));
    let rule = MonitorProfileRule {
        topology_key: topology_key.clone(),
        label,
        outputs,
        presentation_mode: mode,
    };

    let (path, rev, mut profiles) = {
        let guard = ctx.state.lock().await;
        (
            monitor_profiles_path(&guard.xdg_paths()),
            guard.state_revision(),
            guard.monitor_profiles().to_vec(),
        )
    };
    if let Err(err) = upsert_monitor_profile(&mut profiles, rule) {
        return Some(err_event(rev, "invalid_monitor_profile", err.to_string()));
    }
    if let Err(err) = save_monitor_profiles(&path, &profiles) {
        return Some(err_event(
            rev,
            "save_monitor_profile_failed",
            err.to_string(),
        ));
    }
    truncate_monitor_profiles_for_ipc(&mut profiles);
    let mut guard = ctx.state.lock().await;
    guard.set_active_monitor_profile_key(Some(topology_key.clone()));
    guard.set_last_applied_topology_key(Some(topology_key));
    let event = guard.replace_monitor_profiles_and_broadcast(profiles);
    Some(event)
}

pub(super) async fn handle_delete_monitor_profile(
    ctx: &ServerContext,
    topology_key: String,
) -> Option<IpcEvent> {
    let (path, mut profiles) = {
        let guard = ctx.state.lock().await;
        (
            monitor_profiles_path(&guard.xdg_paths()),
            guard.monitor_profiles().to_vec(),
        )
    };
    if !delete_monitor_profile(&mut profiles, &topology_key) {
        let lang = current_lang(ctx).await;
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(
            rev,
            "monitor_profile_not_found",
            format_profile_not_found(lang, &topology_key, false),
        ));
    }
    if let Err(err) = save_monitor_profiles(&path, &profiles) {
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(
            rev,
            "save_monitor_profile_failed",
            err.to_string(),
        ));
    }
    truncate_monitor_profiles_for_ipc(&mut profiles);
    let mut guard = ctx.state.lock().await;
    if guard.active_monitor_profile_key() == Some(topology_key.trim()) {
        guard.set_active_monitor_profile_key(None);
    }
    let event = guard.replace_monitor_profiles_and_broadcast(profiles);
    Some(event)
}

pub(super) async fn handle_apply_monitor_profile(
    ctx: &ServerContext,
    topology_key: String,
) -> Option<IpcEvent> {
    let Some(backend) = ctx.compositor.as_ref() else {
        let lang = current_lang(ctx).await;
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(
            rev,
            "monitor_backend_unavailable",
            cli_text(lang, CliMessage::ErrMonitorBackendUnavailable).to_owned(),
        ));
    };
    let profile = {
        let guard = ctx.state.lock().await;
        guard
            .monitor_profiles()
            .iter()
            .find(|p| p.topology_key == topology_key.trim())
            .cloned()
    };
    let Some(profile) = profile else {
        let lang = current_lang(ctx).await;
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(
            rev,
            "monitor_profile_not_found",
            format_profile_not_found(lang, &topology_key, false),
        ));
    };
    let live = match backend.query_monitor_topology().await {
        Ok(entries) => entries,
        Err(err) => {
            let rev = ctx.state.lock().await.state_revision();
            return Some(err_event(rev, "monitor_query_failed", err.to_string()));
        }
    };
    let connectors: Vec<&str> = live.iter().map(|e| e.connector.as_str()).collect();
    if let Err(err) = validate_anti_blackout(&profile.outputs, &connectors) {
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(rev, "anti_blackout_rejected", err.to_string()));
    }
    if let Err(err) = backend.apply_monitor_outputs(&profile.outputs).await {
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(rev, "monitor_apply_failed", err.to_string()));
    }
    if let Ok((vrr, tearing)) = backend.query_gaming_display_baseline().await {
        let mut guard = ctx.state.lock().await;
        if let Some(mut base) = guard.gaming_baseline().cloned() {
            base.vrr_mode = vrr;
            base.allow_tearing = tearing;
            guard.set_gaming_baseline(Some(base));
        }
    }
    let mut guard = ctx.state.lock().await;
    guard.set_active_monitor_profile_key(Some(profile.topology_key.clone()));
    guard.set_last_applied_topology_key(Some(profile.topology_key));
    if profile.presentation_mode == PresentationMode::Extend {
        guard.set_presentation_baseline(Some(profile.outputs));
    }
    let event = guard.set_presentation_mode_and_broadcast(
        profile.presentation_mode,
        backend.supports_presentation_mirror(),
    );
    Some(event)
}

pub(super) async fn handle_set_presentation_mode(
    ctx: &ServerContext,
    mode: PresentationMode,
) -> Option<IpcEvent> {
    let Some(backend) = ctx.compositor.as_ref() else {
        let lang = current_lang(ctx).await;
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(
            rev,
            "monitor_backend_unavailable",
            cli_text(lang, CliMessage::ErrMonitorBackendUnavailable).to_owned(),
        ));
    };
    if !backend.supports_presentation_mirror() {
        let lang = current_lang(ctx).await;
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(
            rev,
            "presentation_mirror_unsupported",
            format!(
                "{} ({})",
                cli_text(lang, CliMessage::ErrPresentationMirrorUnsupported),
                backend.name()
            ),
        ));
    }
    let live = match backend.query_monitor_topology().await {
        Ok(entries) => entries,
        Err(err) => {
            let rev = ctx.state.lock().await.state_revision();
            return Some(err_event(rev, "monitor_query_failed", err.to_string()));
        }
    };
    let (_fps, current_outputs, _key) = topology_to_parts(&live);
    let connectors_owned: Vec<String> = current_outputs
        .iter()
        .map(|o| o.connector.clone())
        .collect();
    let connectors: Vec<&str> = connectors_owned.iter().map(String::as_str).collect();

    let (target_outputs, save_baseline) = match mode {
        PresentationMode::Mirror => {
            let mirrored = match build_mirror_outputs(&current_outputs) {
                Ok(out) => out,
                Err(_) => {
                    let lang = current_lang(ctx).await;
                    let rev = ctx.state.lock().await.state_revision();
                    return Some(err_event(
                        rev,
                        "no_secondary_monitor",
                        cli_text(lang, CliMessage::ErrNoSecondaryMonitor).to_owned(),
                    ));
                }
            };
            let current_mode = detect_presentation_mode(&current_outputs);
            let baseline = (current_mode == PresentationMode::Extend).then_some(current_outputs);
            (mirrored, baseline)
        }
        PresentationMode::Extend => {
            let stored_baseline = ctx
                .state
                .lock()
                .await
                .presentation_baseline()
                .map(<[MonitorProfileOutputRule]>::to_vec);
            let base = stored_baseline
                .filter(|b| validate_anti_blackout(b, &connectors).is_ok())
                .unwrap_or(current_outputs);
            (build_extend_outputs(&base), Some(base))
        }
    };

    if let Err(err) = validate_anti_blackout(&target_outputs, &connectors) {
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(rev, "anti_blackout_rejected", err.to_string()));
    }
    if let Err(err) = backend.apply_monitor_outputs(&target_outputs).await {
        let rev = ctx.state.lock().await.state_revision();
        return Some(err_event(rev, "monitor_apply_failed", err.to_string()));
    }

    let mut guard = ctx.state.lock().await;
    if let Some(baseline) = save_baseline {
        guard.set_presentation_baseline(Some(baseline));
    }
    let event = guard.set_presentation_mode_and_broadcast(mode, true);
    Some(event)
}

pub(super) async fn handle_monitor_hotplug_event(
    state: &Arc<Mutex<DaemonState>>,
    compositor: &dyn CompositorBackend,
) {
    let Ok(live) = compositor.query_monitor_topology().await else {
        return;
    };
    let (fingerprints, outputs, topology_key) = topology_to_parts(&live);
    if topology_key.is_empty() {
        return;
    }
    let (already_applied, matched_profile) = {
        let guard = state.lock().await;
        let same = guard.last_applied_topology_key() == Some(topology_key.as_str());
        let matched = match_edid_profile(&fingerprints, guard.monitor_profiles()).cloned();
        (same, matched)
    };
    if already_applied {
        return;
    }
    if let Some(profile) = matched_profile {
        let connectors: Vec<&str> = outputs.iter().map(|o| o.connector.as_str()).collect();
        if validate_anti_blackout(&profile.outputs, &connectors).is_ok() {
            if let Err(err) = compositor.apply_monitor_outputs(&profile.outputs).await {
                warn!(error = %err, "failed to auto-apply EDID monitor profile");
                return;
            }
            let mut guard = state.lock().await;
            guard.set_last_applied_topology_key(Some(topology_key));
            guard.set_active_monitor_profile_key(Some(profile.topology_key));
            let _ = guard.set_presentation_mode_and_broadcast(
                profile.presentation_mode,
                compositor.supports_presentation_mirror(),
            );
            info!(label = %profile.label, "auto-applied matched EDID monitor profile");
            return;
        }
    }
    let mut guard = state.lock().await;
    guard.set_last_applied_topology_key(Some(topology_key));
    guard.set_active_monitor_profile_key(None);
}

#[cfg(test)]
mod monitor_hotplug_tests {
    use aether_core::XdgPaths;
    use aether_protocol::MonitorVrrMode;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tempfile::tempdir;

    use super::*;

    struct FakeMonitorBackend {
        entries: Vec<MonitorTopologyEntry>,
        apply_calls: AtomicUsize,
    }

    impl CompositorBackend for FakeMonitorBackend {
        fn name(&self) -> &'static str {
            "fake"
        }
        fn dispatch_batch<'a>(
            &'a self,
            _batch: &'a aether_compositor::CompositorBatch,
        ) -> aether_compositor::BackendFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }
        fn apply_surgical_rule<'a>(
            &'a self,
            _rule: &'a aether_compositor::SurgicalWindowRule,
        ) -> aether_compositor::BackendFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }
        fn set_keyboard_layout<'a>(
            &'a self,
            _layout: &'a aether_protocol::KeyboardLayout,
        ) -> aether_compositor::BackendFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }
        fn set_pointer_accel<'a>(
            &'a self,
            _profile: aether_protocol::PointerAccelProfile,
        ) -> aether_compositor::BackendFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }
        fn switch_workspace<'a>(&'a self, _id: u32) -> aether_compositor::BackendFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }
        fn move_window_to_workspace<'a>(
            &'a self,
            _id: u32,
        ) -> aether_compositor::BackendFuture<'a, ()> {
            Box::pin(async { Ok(()) })
        }
        fn query_workspace_snapshot<'a>(
            &'a self,
        ) -> aether_compositor::BackendFuture<'a, Option<aether_compositor::WorkspaceSnapshot>>
        {
            Box::pin(async { Ok(None) })
        }
        fn clone_event_listener(&self) -> Option<Box<dyn CompositorBackend>> {
            None
        }
        fn next_event<'a>(
            &'a mut self,
        ) -> aether_compositor::BackendFuture<'a, Option<aether_compositor::CompositorEvent>>
        {
            Box::pin(async { Ok(None) })
        }
        fn supports_presentation_mirror(&self) -> bool {
            true
        }
        fn query_monitor_topology<'a>(
            &'a self,
        ) -> aether_compositor::BackendFuture<'a, Vec<MonitorTopologyEntry>> {
            let out = self.entries.clone();
            Box::pin(async move { Ok(out) })
        }
        fn apply_monitor_outputs<'a>(
            &'a self,
            _outputs: &'a [MonitorProfileOutputRule],
        ) -> aether_compositor::BackendFuture<'a, ()> {
            self.apply_calls.fetch_add(1, Ordering::SeqCst);
            Box::pin(async { Ok(()) })
        }
    }

    #[tokio::test]
    async fn hotplug_deduplicates_matched_profile_application()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = tempdir()?;
        let xdg = XdgPaths::from_roots(dir.path().join("state"), dir.path().join("cache"));
        let mut daemon =
            DaemonState::load_or_default(xdg, dir.path().join("themes"), dir.path().join("cfg"))?;
        let entry = MonitorTopologyEntry {
            connector: "eDP-1".to_owned(),
            make: "BOE".to_owned(),
            model: "0x0C29".to_owned(),
            serial: "0x00000067".to_owned(),
            output: MonitorProfileOutputRule {
                connector: "eDP-1".to_owned(),
                width: 1920,
                height: 1080,
                refresh_rate_mhz: 144_000,
                scale_hundredths: 100,
                x: 0,
                y: 0,
                enabled: true,
                vrr_mode: MonitorVrrMode::Off,
                mirror_of: None,
            },
        };
        let (fps, outputs, key) = topology_to_parts(std::slice::from_ref(&entry));
        assert_eq!(fps.len(), 1);
        daemon.set_monitor_profiles(vec![MonitorProfileRule {
            topology_key: key.clone(),
            label: "Laptop".to_owned(),
            outputs,
            presentation_mode: PresentationMode::Extend,
        }]);
        let state = Arc::new(Mutex::new(daemon));
        let backend = FakeMonitorBackend {
            entries: vec![entry],
            apply_calls: AtomicUsize::new(0),
        };

        handle_monitor_hotplug_event(&state, &backend).await;
        handle_monitor_hotplug_event(&state, &backend).await;
        assert_eq!(backend.apply_calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            state.lock().await.active_monitor_profile_key(),
            Some(key.as_str())
        );
        Ok(())
    }
}
