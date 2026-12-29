use std::sync::atomic::Ordering;

use aether_core::NetBtError;
use aether_protocol::{ExternalManagerKind, IpcEvent, IpcEventPayload, VpnTunnelKind};
use tokio::sync::watch;
use zeroize::Zeroizing;

use crate::net_bt_runtime::{
    BT_SCAN_HARD_TIMEOUT, BT_SCAN_REFRESH_INTERVAL, connect_wifi_network, disconnect_wifi_target,
    query_bluetooth_state, query_network_state, run_bluetooth_device_action, set_bluetooth_power,
    set_wifi_power, spawn_bluetooth_scan_process, spawn_external_manager,
    stop_bluetooth_scan_command,
};
use crate::net_bt_v2_runtime::{
    generate_wifi_qr_data_uri, query_upower_peripheral_batteries, set_tailscale_active,
    toggle_vpn_profile,
};

use super::ServerContext;

fn cancel_active_bt_scan(ctx: &ServerContext) -> bool {
    let mut slot = ctx
        .bt_scan_cancel
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(sender) = slot.take() {
        let _ = sender.send(true);
        ctx.bt_scanning.store(false, Ordering::SeqCst);
        return true;
    }
    ctx.bt_scanning.swap(false, Ordering::SeqCst)
}

async fn broadcast_bt_state(ctx: &ServerContext) {
    let scanning = ctx.bt_scanning.load(Ordering::SeqCst);
    let state = query_bluetooth_state(scanning).await;
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::BluetoothStateUpdated { state });
}

fn cancel_active_net_scan(ctx: &ServerContext) -> bool {
    let mut slot = ctx
        .net_scan_cancel
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(sender) = slot.take() {
        let _ = sender.send(true);
        ctx.net_scanning.store(false, Ordering::SeqCst);
        return true;
    }
    ctx.net_scanning.swap(false, Ordering::SeqCst)
}

async fn broadcast_net_state(ctx: &ServerContext, rescan: bool) {
    let mut state = query_network_state(rescan).await;
    state.scanning = ctx.net_scanning.load(Ordering::SeqCst);
    ctx.state
        .lock()
        .await
        .broadcast_ephemeral(IpcEventPayload::NetworkStateUpdated { state });
}

pub(super) async fn handle_get_bluetooth_state(ctx: &ServerContext) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        broadcast_bt_state(&task_ctx).await;
    });
    None
}

pub(super) async fn handle_toggle_bluetooth_power(
    ctx: &ServerContext,
    powered: bool,
) -> Option<IpcEvent> {
    if !powered {
        let _ = cancel_active_bt_scan(ctx);
    }
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        if !powered {
            stop_bluetooth_scan_command().await;
        }
        let outcome = set_bluetooth_power(powered).await;
        let scanning = task_ctx.bt_scanning.load(Ordering::SeqCst);
        let mut state = query_bluetooth_state(scanning).await;
        if let Err(err) = outcome {
            state.error = Some(err.to_string());
        }
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::BluetoothStateUpdated { state });
    });
    None
}

pub(super) async fn handle_bluetooth_scan(ctx: &ServerContext, enable: bool) -> Option<IpcEvent> {
    let _ = cancel_active_bt_scan(ctx);
    if !enable {
        let task_ctx = ctx.clone();
        tokio::spawn(async move {
            stop_bluetooth_scan_command().await;
            broadcast_bt_state(&task_ctx).await;
        });
        return None;
    }

    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    {
        let mut slot = ctx
            .bt_scan_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some(cancel_tx);
    }
    ctx.bt_scanning.store(true, Ordering::SeqCst);

    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let mut child = match spawn_bluetooth_scan_process() {
            Ok(child) => child,
            Err(err) => {
                task_ctx.bt_scanning.store(false, Ordering::SeqCst);
                let mut state = query_bluetooth_state(false).await;
                state.error = Some(err.to_string());
                task_ctx
                    .state
                    .lock()
                    .await
                    .broadcast_ephemeral(IpcEventPayload::BluetoothStateUpdated { state });
                return;
            }
        };

        broadcast_bt_state(&task_ctx).await;
        let deadline = tokio::time::sleep(BT_SCAN_HARD_TIMEOUT);
        tokio::pin!(deadline);
        let mut ticker = tokio::time::interval(BT_SCAN_REFRESH_INTERVAL);
        ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let _ = ticker.tick().await;

        loop {
            tokio::select! {
                changed = cancel_rx.changed() => {
                    if changed.is_err() || *cancel_rx.borrow() {
                        break;
                    }
                }
                () = &mut deadline => {
                    break;
                }
                _ = child.wait() => {
                    break;
                }
                _ = ticker.tick() => {
                    broadcast_bt_state(&task_ctx).await;
                }
            }
        }

        let _ = child.kill().await;
        stop_bluetooth_scan_command().await;
        {
            let mut slot = task_ctx
                .bt_scan_cancel
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *slot = None;
        }
        task_ctx.bt_scanning.store(false, Ordering::SeqCst);
        broadcast_bt_state(&task_ctx).await;
    });
    None
}

pub(super) async fn handle_bluetooth_device_action(
    ctx: &ServerContext,
    mac: String,
    action: &'static str,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let result = run_bluetooth_device_action(&mac, action).await;
        let (ok, error) = match result {
            Ok(()) => (true, None),
            Err(err) => (false, Some(err.to_string())),
        };
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::BluetoothActionResult {
                mac,
                action: action.to_owned(),
                ok,
                error,
            });
        broadcast_bt_state(&task_ctx).await;
    });
    None
}

pub(super) async fn handle_get_network_state(
    ctx: &ServerContext,
    rescan: bool,
) -> Option<IpcEvent> {
    if !rescan {
        let task_ctx = ctx.clone();
        tokio::spawn(async move {
            broadcast_net_state(&task_ctx, false).await;
        });
        return None;
    }

    let _ = cancel_active_net_scan(ctx);
    let (cancel_tx, mut cancel_rx) = watch::channel(false);
    {
        let mut slot = ctx
            .net_scan_cancel
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *slot = Some(cancel_tx);
    }
    ctx.net_scanning.store(true, Ordering::SeqCst);

    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let mut cached = query_network_state(false).await;
        let can_scan = cached.available && cached.wifi_enabled;
        cached.scanning = can_scan && task_ctx.net_scanning.load(Ordering::SeqCst);
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::NetworkStateUpdated { state: cached });

        if !can_scan {
            let _ = cancel_active_net_scan(&task_ctx);
            return;
        }

        let scan_fut = query_network_state(true);
        tokio::pin!(scan_fut);
        let outcome = tokio::select! {
            changed = cancel_rx.changed() => {
                let _ = changed;
                None
            }
            fresh = &mut scan_fut => Some(fresh),
        };

        {
            let mut slot = task_ctx
                .net_scan_cancel
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            *slot = None;
        }
        task_ctx.net_scanning.store(false, Ordering::SeqCst);

        if let Some(mut fresh) = outcome {
            fresh.scanning = false;
            task_ctx
                .state
                .lock()
                .await
                .broadcast_ephemeral(IpcEventPayload::NetworkStateUpdated { state: fresh });
        }
    });
    None
}

pub(super) async fn handle_cancel_network_scan(ctx: &ServerContext) -> Option<IpcEvent> {
    if cancel_active_net_scan(ctx) {
        let task_ctx = ctx.clone();
        tokio::spawn(async move {
            broadcast_net_state(&task_ctx, false).await;
        });
    }
    None
}

pub(super) async fn handle_toggle_wifi_power(
    ctx: &ServerContext,
    enabled: bool,
) -> Option<IpcEvent> {
    let _ = cancel_active_net_scan(ctx);
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let outcome = set_wifi_power(enabled).await;
        if enabled {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
        }
        let mut state = query_network_state(false).await;
        state.scanning = false;
        if let Err(err) = outcome {
            state.error = Some(err.to_string());
        }
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::NetworkStateUpdated { state });
    });
    None
}

pub(super) async fn handle_wifi_connect(
    ctx: &ServerContext,
    ssid: String,
    password: Option<Zeroizing<String>>,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let result = connect_wifi_network(&ssid, password).await;
        let (ok, auth_failed, error) = match result {
            Ok(()) => (true, false, None),
            Err(NetBtError::AuthFailed(msg)) => (false, true, Some(msg)),
            Err(err) => (false, false, Some(err.to_string())),
        };
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::WifiActionResult {
                ssid,
                ok,
                auth_failed,
                error,
            });
        broadcast_net_state(&task_ctx, false).await;
    });
    None
}

pub(super) async fn handle_wifi_disconnect(
    ctx: &ServerContext,
    iface_or_ssid: String,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let result = disconnect_wifi_target(&iface_or_ssid).await;
        let (ok, error) = match result {
            Ok(()) => (true, None),
            Err(err) => (false, Some(err.to_string())),
        };
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::WifiActionResult {
                ssid: iface_or_ssid,
                ok,
                auth_failed: false,
                error,
            });
        broadcast_net_state(&task_ctx, false).await;
    });
    None
}

pub(super) async fn handle_get_wifi_qr(ctx: &ServerContext, ssid: String) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let (ok, svg_data_uri, error) = match generate_wifi_qr_data_uri(&ssid).await {
            Ok(uri) => (true, Some(uri), None),
            Err(err) => (false, None, Some(err.to_string())),
        };
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::WifiQrGenerated {
                ssid,
                ok,
                svg_data_uri,
                error,
            });
    });
    None
}

pub(super) async fn handle_toggle_vpn_profile(
    ctx: &ServerContext,
    id: String,
    enable: bool,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let (ok, error) = match toggle_vpn_profile(&id, enable).await {
            Ok(()) => (true, None),
            Err(err) => (false, Some(err.to_string())),
        };
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::VpnActionResult {
                id,
                kind: VpnTunnelKind::WireGuard,
                ok,
                error,
            });
        broadcast_net_state(&task_ctx, false).await;
    });
    None
}

pub(super) async fn handle_set_tailscale_active(
    ctx: &ServerContext,
    enable: bool,
) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let (ok, error) = match set_tailscale_active(enable).await {
            Ok(()) => (true, None),
            Err(err) => (false, Some(err.to_string())),
        };
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::VpnActionResult {
                id: "tailscale".to_owned(),
                kind: VpnTunnelKind::Tailscale,
                ok,
                error,
            });
        broadcast_net_state(&task_ctx, false).await;
    });
    None
}

pub(super) async fn handle_toggle_vpn(ctx: &ServerContext, raw_target: String) -> Option<IpcEvent> {
    let rev = ctx.state.lock().await.state_revision();
    let target = match aether_core::validate_vpn_toggle_target(&raw_target) {
        Ok(valid) => valid,
        Err(err) => {
            return Some(IpcEvent::new(
                rev,
                IpcEventPayload::VpnActionResult {
                    id: raw_target.chars().take(64).collect(),
                    kind: VpnTunnelKind::WireGuard,
                    ok: false,
                    error: Some(err.to_string()),
                },
            ));
        }
    };
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        if target.eq_ignore_ascii_case("tailscale") {
            let current = crate::net_bt_v2_runtime::query_tailscale_state().await;
            let (ok, error) = if !current.available {
                (false, Some("Tailscale is not available".to_owned()))
            } else {
                match set_tailscale_active(!current.active).await {
                    Ok(()) => (true, None),
                    Err(err) => (false, Some(err.to_string())),
                }
            };
            task_ctx
                .state
                .lock()
                .await
                .broadcast_ephemeral(IpcEventPayload::VpnActionResult {
                    id: "tailscale".to_owned(),
                    kind: VpnTunnelKind::Tailscale,
                    ok,
                    error,
                });
        } else {
            let profiles = crate::net_bt_v2_runtime::query_vpn_profiles().await;
            let matched = profiles.iter().find(|p| p.id == target);
            let (ok, error) = match matched {
                Some(profile) => match toggle_vpn_profile(&profile.id, !profile.active).await {
                    Ok(()) => (true, None),
                    Err(err) => (false, Some(err.to_string())),
                },
                None => (false, Some(format!("VPN profile '{target}' not found"))),
            };
            task_ctx
                .state
                .lock()
                .await
                .broadcast_ephemeral(IpcEventPayload::VpnActionResult {
                    id: target,
                    kind: VpnTunnelKind::WireGuard,
                    ok,
                    error,
                });
        }
        broadcast_net_state(&task_ctx, false).await;
    });
    None
}

pub(super) async fn handle_get_peripheral_batteries(ctx: &ServerContext) -> Option<IpcEvent> {
    let task_ctx = ctx.clone();
    tokio::spawn(async move {
        let peripherals = query_upower_peripheral_batteries().await;
        task_ctx
            .state
            .lock()
            .await
            .broadcast_ephemeral(IpcEventPayload::PeripheralBatteriesUpdated { peripherals });
    });
    None
}

pub(super) async fn handle_open_external_manager(
    ctx: &ServerContext,
    manager: ExternalManagerKind,
) -> Option<IpcEvent> {
    if let Err(err) = spawn_external_manager(manager) {
        let rev = ctx.state.lock().await.state_revision();
        return Some(super::error_event(
            rev,
            "external_manager_unavailable",
            err.to_string(),
        ));
    }
    None
}
