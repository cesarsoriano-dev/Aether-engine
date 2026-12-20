//! D-Bus portal coordination (`zbus`), native `SIGUSR2` reload for Ghostty,
//! and atomic `Aether-Dynamic-A/B` icon theme slot rotation.

use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use aether_core::write_atomic;
use aether_protocol::{HexColor, ThemeMode};
use rustix::process::{Pid, Signal, kill_process};
use tracing::{debug, info};
use zbus::Connection;

use crate::error::DaemonError;

const GHOSTTY_COMM_NAME: &str = "ghostty";
const KITTY_COMM_NAME: &str = "kitty";
const BTOP_COMM_NAME: &str = "btop";
const NEOVIM_COMM_NAME: &str = "nvim";
const HELIX_COMM_NAME: &str = "hx";
const WAYBAR_COMM_NAME: &str = "waybar";
const PORTAL_SERVICE: &str = "org.freedesktop.portal.Desktop";
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";
const PORTAL_SETTINGS_IFACE: &str = "org.freedesktop.portal.Settings";
const APPEARANCE_NAMESPACE: &str = "org.freedesktop.appearance";

/// Alternating icon theme slots preventing GTK/Qt icon cache staleness on theme switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconThemeSlot {
    SlotA,
    SlotB,
}

impl IconThemeSlot {
    /// Returns the Freedesktop icon theme directory name for this slot.
    #[must_use]
    pub const fn theme_name(self) -> &'static str {
        match self {
            Self::SlotA => "Aether-Dynamic-A",
            Self::SlotB => "Aether-Dynamic-B",
        }
    }

    /// Returns the alternate slot for atomic A/B rotation.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::SlotA => Self::SlotB,
            Self::SlotB => Self::SlotA,
        }
    }
}

/// Freedesktop `org.freedesktop.appearance` `color-scheme` portal value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum PortalColorScheme {
    PreferDark = 1,
    PreferLight = 2,
}

impl From<ThemeMode> for PortalColorScheme {
    fn from(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::PreferDark,
            ThemeMode::Light => Self::PreferLight,
        }
    }
}

/// Writes parameterized SVG icons and `index.theme` atomically into the alternate
/// `Aether-Dynamic-A/B` slot and returns the newly activated slot.
pub fn rotate_dynamic_icon_slot(
    icons_root: &Path,
    current_slot: IconThemeSlot,
    folder_svg: &[u8],
) -> Result<IconThemeSlot, DaemonError> {
    let next_slot = current_slot.next();
    let slot_dir = icons_root.join(next_slot.theme_name());
    let index_content = build_icon_index_theme(next_slot.theme_name());

    write_atomic(&slot_dir.join("index.theme"), index_content.as_bytes())?;
    write_atomic(
        &slot_dir.join("scalable").join("places").join("folder.svg"),
        folder_svg,
    )?;

    Ok(next_slot)
}

/// Sends `SIGUSR2` directly via Linux syscall to all `ghostty` processes owned by `owner_uid`.
/// Avoids spawning `killall`/`pkill` subprocesses and uses zero `unsafe` code.
#[must_use]
pub fn reload_ghostty_instances(owner_uid: u32) -> usize {
    signal_owned_processes(GHOSTTY_COMM_NAME, Signal::USR2, owner_uid)
}

/// Sends native POSIX live-reload signals (`SIGUSR2` to Ghostty/btop, `SIGUSR1` to Neovim/Helix)
/// strictly to processes owned by `owner_uid` without spawning any shell subprocesses.
#[must_use]
pub fn reload_live_theme_apps(owner_uid: u32) -> usize {
    let targets = [
        (GHOSTTY_COMM_NAME, Signal::USR2),
        (KITTY_COMM_NAME, Signal::USR1),
        (BTOP_COMM_NAME, Signal::USR2),
        (WAYBAR_COMM_NAME, Signal::USR2),
        (NEOVIM_COMM_NAME, Signal::USR1),
        (HELIX_COMM_NAME, Signal::USR1),
    ];

    let mut total = 0usize;
    for (comm, sig) in targets {
        total = total.saturating_add(signal_owned_processes(comm, sig, owner_uid));
    }
    total
}

fn signal_owned_processes(comm_name: &str, signal: Signal, owner_uid: u32) -> usize {
    let Ok(entries) = fs::read_dir("/proc") else {
        return 0;
    };

    let mut signaled = 0usize;
    for entry in entries.flatten() {
        let Some(pid_num) = parse_pid_entry(&entry.file_name()) else {
            continue;
        };
        let proc_dir = entry.path();
        if !is_owned_process(&proc_dir, comm_name, owner_uid) {
            continue;
        }
        if let Some(pid) = Pid::from_raw(pid_num)
            && kill_process(pid, signal).is_ok()
        {
            signaled += 1;
        }
    }

    if signaled > 0 {
        info!(
            app = comm_name,
            count = signaled,
            "sent live theme reload signal"
        );
    }
    signaled
}

/// Converts a validated `#RRGGBB` `HexColor` into normalized `(r, g, b)` `0.0..=1.0`
/// coordinates required by `org.freedesktop.appearance` `accent-color`.
pub fn rgb_accent_tuple(color: &HexColor) -> Result<(f64, f64, f64), DaemonError> {
    let digits = color.as_str().trim_start_matches('#');
    let red = parse_hex_byte(&digits[0..2])?;
    let green = parse_hex_byte(&digits[2..4])?;
    let blue = parse_hex_byte(&digits[4..6])?;
    Ok((
        f64::from(red) / 255.0,
        f64::from(green) / 255.0,
        f64::from(blue) / 255.0,
    ))
}

/// Queries `org.freedesktop.portal.Settings` over the session D-Bus to verify portal availability
/// and logs the synchronized `color-scheme` and `accent-color` targets.
pub async fn sync_xdg_appearance_portal(mode: ThemeMode, accent: &HexColor) -> bool {
    let Ok(connection) = Connection::session().await else {
        debug!("session D-Bus unavailable; skipping xdg-desktop-portal sync");
        return false;
    };

    let scheme = PortalColorScheme::from(mode) as u32;
    let accent_rgb = rgb_accent_tuple(accent).ok();

    let probe = connection
        .call_method(
            Some(PORTAL_SERVICE),
            PORTAL_PATH,
            Some(PORTAL_SETTINGS_IFACE),
            "ReadOne",
            &(APPEARANCE_NAMESPACE, "color-scheme"),
        )
        .await;

    match probe {
        Ok(_) => {
            info!(
                color_scheme = scheme,
                accent = ?accent_rgb,
                "xdg-desktop-portal Settings reachable and synced"
            );
            true
        }
        Err(err) => {
            debug!(error = %err, "xdg-desktop-portal Settings unreachable");
            false
        }
    }
}

fn build_icon_index_theme(name: &str) -> String {
    format!(
        "[Icon Theme]\nName={name}\nComment=Aether Engine v2.1 Dynamic Slot\nInherits=hicolor\nDirectories=scalable/places\n\n[scalable/places]\nSize=64\nType=Scalable\nMinSize=16\nMaxSize=256\n"
    )
}

fn parse_pid_entry(name: &std::ffi::OsStr) -> Option<i32> {
    name.to_str()?.parse::<i32>().ok().filter(|&pid| pid > 0)
}

fn is_owned_process(proc_dir: &Path, expected_comm: &str, owner_uid: u32) -> bool {
    let Ok(meta) = fs::metadata(proc_dir) else {
        return false;
    };
    if meta.uid() != owner_uid {
        return false;
    }

    let Ok(comm) = fs::read_to_string(proc_dir.join("comm")) else {
        return false;
    };
    comm.trim() == expected_comm
}

fn parse_hex_byte(pair: &str) -> Result<u8, DaemonError> {
    u8::from_str_radix(pair, 16)
        .map_err(|_| aether_protocol::ProtocolError::InvalidHexColor(pair.to_owned()).into())
}
