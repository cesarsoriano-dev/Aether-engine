use std::env;
use std::path::{Path, PathBuf};

pub const EWMH_ATOM_WINDOW_TYPE: &str = "_NET_WM_WINDOW_TYPE";
pub const EWMH_ATOM_WINDOW_TYPE_DOCK: &str = "_NET_WM_WINDOW_TYPE_DOCK";
pub const EWMH_ATOM_STRUT: &str = "_NET_WM_STRUT";
pub const EWMH_ATOM_STRUT_PARTIAL: &str = "_NET_WM_STRUT_PARTIAL";
pub const X11_SHELL_HOST_BIN: &str = "aether-x11-shell";
pub const MIN_X11_DOCK_THICKNESS: u32 = 16;
pub const MAX_X11_DOCK_THICKNESS: u32 = 160;
pub const QT_XCB_PLUGIN_CANDIDATES: &[&str] = &[
    "/usr/lib/qt6/plugins/platforms/libqxcb.so",
    "/usr/lib64/qt6/plugins/platforms/libqxcb.so",
    "/usr/lib/x86_64-linux-gnu/qt6/plugins/platforms/libqxcb.so",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum X11DockEdge {
    #[default]
    Top,
    Bottom,
    Left,
    Right,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct X11MonitorRect {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct X11DockLayoutSpec {
    pub monitor_name: String,
    pub edge: X11DockEdge,
    pub thickness_px: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct EwmhStrutPartial(pub [u32; 12]);

impl EwmhStrutPartial {
    #[must_use]
    pub const fn left(self) -> u32 {
        self.0[0]
    }

    #[must_use]
    pub const fn right(self) -> u32 {
        self.0[1]
    }

    #[must_use]
    pub const fn top(self) -> u32 {
        self.0[2]
    }

    #[must_use]
    pub const fn bottom(self) -> u32 {
        self.0[3]
    }

    #[must_use]
    pub const fn legacy_strut(self) -> [u32; 4] {
        [self.0[0], self.0[1], self.0[2], self.0[3]]
    }

    #[must_use]
    pub const fn as_raw(self) -> [u32; 12] {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EwmhDockGeometry {
    pub window_x: i32,
    pub window_y: i32,
    pub window_width: u32,
    pub window_height: u32,
    pub window_type_atom: &'static str,
    pub strut_partial: EwmhStrutPartial,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct X11HostCapabilities {
    pub display: Option<String>,
    pub qt_xcb_plugin: Option<PathBuf>,
    pub host_binary: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct X11ShellLaunchPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub geometry: EwmhDockGeometry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum X11ShellUnavailableReason {
    MissingDisplay,
    MissingQtXcbPlugin,
    MissingHostBinary,
    InvalidDockLayout(String),
}

pub fn compute_ewmh_dock_geometry(
    monitors: &[X11MonitorRect],
    spec: &X11DockLayoutSpec,
) -> Result<EwmhDockGeometry, X11ShellUnavailableReason> {
    if monitors.is_empty() {
        return Err(X11ShellUnavailableReason::InvalidDockLayout(
            "no active X11 monitors provided".to_owned(),
        ));
    }
    if !(MIN_X11_DOCK_THICKNESS..=MAX_X11_DOCK_THICKNESS).contains(&spec.thickness_px) {
        return Err(X11ShellUnavailableReason::InvalidDockLayout(format!(
            "dock thickness {} outside {MIN_X11_DOCK_THICKNESS}..={MAX_X11_DOCK_THICKNESS}",
            spec.thickness_px
        )));
    }

    let target = monitors
        .iter()
        .find(|m| m.name == spec.monitor_name)
        .ok_or_else(|| {
            X11ShellUnavailableReason::InvalidDockLayout(format!(
                "unknown monitor '{}'",
                spec.monitor_name
            ))
        })?;
    if target.width == 0 || target.height == 0 {
        return Err(X11ShellUnavailableReason::InvalidDockLayout(
            "target monitor has zero dimension".to_owned(),
        ));
    }

    let bounds = virtual_bounds(monitors)?;
    let (win_x, win_y, win_w, win_h, strut) = match spec.edge {
        X11DockEdge::Top | X11DockEdge::Bottom => {
            compute_horizontal_dock(target, bounds, spec.edge, spec.thickness_px)?
        }
        X11DockEdge::Left | X11DockEdge::Right => {
            compute_vertical_dock(target, bounds, spec.edge, spec.thickness_px)?
        }
    };

    Ok(EwmhDockGeometry {
        window_x: win_x,
        window_y: win_y,
        window_width: win_w,
        window_height: win_h,
        window_type_atom: EWMH_ATOM_WINDOW_TYPE_DOCK,
        strut_partial: EwmhStrutPartial(strut),
    })
}

fn compute_horizontal_dock(
    target: &X11MonitorRect,
    bounds: (i64, i64, i64, i64),
    edge: X11DockEdge,
    thickness_px: u32,
) -> Result<(i32, i32, u32, u32, [u32; 12]), X11ShellUnavailableReason> {
    if thickness_px >= target.height {
        return Err(X11ShellUnavailableReason::InvalidDockLayout(
            "horizontal dock thickness exceeds monitor height".to_owned(),
        ));
    }
    let (min_x, _max_x, min_y, max_y) = bounds;
    let t_x = i64::from(target.x);
    let t_y = i64::from(target.y);
    let t_w = i64::from(target.width);
    let t_h = i64::from(target.height);
    let thickness = i64::from(thickness_px);
    let start_x = to_u32(t_x - min_x)?;
    let end_x = to_u32(t_x + t_w - min_x - 1)?;
    if matches!(edge, X11DockEdge::Top) {
        let top = to_u32(t_y - min_y + thickness)?;
        Ok((
            target.x,
            target.y,
            target.width,
            thickness_px,
            [0, 0, top, 0, 0, 0, 0, 0, start_x, end_x, 0, 0],
        ))
    } else {
        let bottom = to_u32(max_y - (t_y + t_h) + thickness)?;
        let y_pos = target
            .y
            .saturating_add(i32::try_from(t_h - thickness).unwrap_or(0));
        Ok((
            target.x,
            y_pos,
            target.width,
            thickness_px,
            [0, 0, 0, bottom, 0, 0, 0, 0, 0, 0, start_x, end_x],
        ))
    }
}

fn compute_vertical_dock(
    target: &X11MonitorRect,
    bounds: (i64, i64, i64, i64),
    edge: X11DockEdge,
    thickness_px: u32,
) -> Result<(i32, i32, u32, u32, [u32; 12]), X11ShellUnavailableReason> {
    if thickness_px >= target.width {
        return Err(X11ShellUnavailableReason::InvalidDockLayout(
            "vertical dock thickness exceeds monitor width".to_owned(),
        ));
    }
    let (min_x, max_x, min_y, _max_y) = bounds;
    let t_x = i64::from(target.x);
    let t_y = i64::from(target.y);
    let t_w = i64::from(target.width);
    let t_h = i64::from(target.height);
    let thickness = i64::from(thickness_px);
    let start_y = to_u32(t_y - min_y)?;
    let end_y = to_u32(t_y + t_h - min_y - 1)?;
    if matches!(edge, X11DockEdge::Left) {
        let left = to_u32(t_x - min_x + thickness)?;
        Ok((
            target.x,
            target.y,
            thickness_px,
            target.height,
            [left, 0, 0, 0, start_y, end_y, 0, 0, 0, 0, 0, 0],
        ))
    } else {
        let right = to_u32(max_x - (t_x + t_w) + thickness)?;
        let x_pos = target
            .x
            .saturating_add(i32::try_from(t_w - thickness).unwrap_or(0));
        Ok((
            x_pos,
            target.y,
            thickness_px,
            target.height,
            [0, right, 0, 0, 0, 0, start_y, end_y, 0, 0, 0, 0],
        ))
    }
}

#[must_use]
pub fn probe_x11_shell_capabilities_from(
    display: Option<&str>,
    qt_xcb_plugin: Option<PathBuf>,
    host_binary: Option<PathBuf>,
) -> X11HostCapabilities {
    let clean_display = display
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned);
    X11HostCapabilities {
        display: clean_display,
        qt_xcb_plugin,
        host_binary,
    }
}

#[must_use]
pub fn probe_x11_shell_capabilities_env() -> X11HostCapabilities {
    let display = env::var("DISPLAY").ok();
    let qt_xcb_plugin = QT_XCB_PLUGIN_CANDIDATES
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file());
    let path_var = env::var("PATH").unwrap_or_default();
    let host_binary = env::split_paths(&path_var)
        .map(|dir| dir.join(X11_SHELL_HOST_BIN))
        .find(|p| p.is_file());
    probe_x11_shell_capabilities_from(display.as_deref(), qt_xcb_plugin, host_binary)
}

pub fn plan_x11_shell_launch(
    capabilities: &X11HostCapabilities,
    monitors: &[X11MonitorRect],
    spec: &X11DockLayoutSpec,
    shell_dir: &Path,
) -> Result<X11ShellLaunchPlan, X11ShellUnavailableReason> {
    let display = capabilities
        .display
        .as_deref()
        .ok_or(X11ShellUnavailableReason::MissingDisplay)?;
    if capabilities.qt_xcb_plugin.is_none() {
        return Err(X11ShellUnavailableReason::MissingQtXcbPlugin);
    }
    let program = capabilities
        .host_binary
        .clone()
        .ok_or(X11ShellUnavailableReason::MissingHostBinary)?;
    let geometry = compute_ewmh_dock_geometry(monitors, spec)?;

    let env_vars = vec![
        ("DISPLAY".to_owned(), display.to_owned()),
        ("QT_QPA_PLATFORM".to_owned(), "xcb".to_owned()),
        (
            "AETHER_EWMH_WINDOW_TYPE".to_owned(),
            EWMH_ATOM_WINDOW_TYPE_DOCK.to_owned(),
        ),
        (
            "AETHER_EWMH_STRUT_PARTIAL".to_owned(),
            format_strut_csv(geometry.strut_partial),
        ),
    ];
    let args = vec![
        "--shell-dir".to_owned(),
        shell_dir.to_string_lossy().into_owned(),
        "--geometry".to_owned(),
        format!(
            "{}x{}+{}+{}",
            geometry.window_width, geometry.window_height, geometry.window_x, geometry.window_y
        ),
    ];
    Ok(X11ShellLaunchPlan {
        program,
        args,
        env: env_vars,
        geometry,
    })
}

fn virtual_bounds(
    monitors: &[X11MonitorRect],
) -> Result<(i64, i64, i64, i64), X11ShellUnavailableReason> {
    let mut min_x = i64::MAX;
    let mut max_x = i64::MIN;
    let mut min_y = i64::MAX;
    let mut max_y = i64::MIN;
    for mon in monitors {
        if mon.width == 0 || mon.height == 0 {
            return Err(X11ShellUnavailableReason::InvalidDockLayout(format!(
                "monitor '{}' has zero dimension",
                mon.name
            )));
        }
        let x0 = i64::from(mon.x);
        let y0 = i64::from(mon.y);
        let x1 = x0 + i64::from(mon.width);
        let y1 = y0 + i64::from(mon.height);
        min_x = min_x.min(x0);
        max_x = max_x.max(x1);
        min_y = min_y.min(y0);
        max_y = max_y.max(y1);
    }
    Ok((min_x, max_x, min_y, max_y))
}

fn to_u32(val: i64) -> Result<u32, X11ShellUnavailableReason> {
    u32::try_from(val).map_err(|_| {
        X11ShellUnavailableReason::InvalidDockLayout(format!("strut value out of range: {val}"))
    })
}

fn format_strut_csv(strut: EwmhStrutPartial) -> String {
    strut
        .as_raw()
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn single_fhd() -> Vec<X11MonitorRect> {
        vec![X11MonitorRect {
            name: "DP-1".to_owned(),
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }]
    }

    fn dual_monitors() -> Vec<X11MonitorRect> {
        vec![
            X11MonitorRect {
                name: "DP-1".to_owned(),
                x: 0,
                y: 0,
                width: 1920,
                height: 1080,
            },
            X11MonitorRect {
                name: "HDMI-1".to_owned(),
                x: 1920,
                y: 0,
                width: 2560,
                height: 1440,
            },
        ]
    }

    #[test]
    fn computes_ewmh_strut_partial_for_all_four_edges_single_monitor()
    -> Result<(), X11ShellUnavailableReason> {
        let monitors = single_fhd();
        let top = compute_ewmh_dock_geometry(
            &monitors,
            &X11DockLayoutSpec {
                monitor_name: "DP-1".to_owned(),
                edge: X11DockEdge::Top,
                thickness_px: 38,
            },
        )?;
        assert_eq!(top.window_type_atom, EWMH_ATOM_WINDOW_TYPE_DOCK);
        assert_eq!(
            top.strut_partial.as_raw(),
            [0, 0, 38, 0, 0, 0, 0, 0, 0, 1919, 0, 0]
        );

        let bottom = compute_ewmh_dock_geometry(
            &monitors,
            &X11DockLayoutSpec {
                monitor_name: "DP-1".to_owned(),
                edge: X11DockEdge::Bottom,
                thickness_px: 44,
            },
        )?;
        assert_eq!(bottom.window_y, 1036);
        assert_eq!(
            bottom.strut_partial.as_raw(),
            [0, 0, 0, 44, 0, 0, 0, 0, 0, 0, 0, 1919]
        );

        let left = compute_ewmh_dock_geometry(
            &monitors,
            &X11DockLayoutSpec {
                monitor_name: "DP-1".to_owned(),
                edge: X11DockEdge::Left,
                thickness_px: 48,
            },
        )?;
        assert_eq!(
            left.strut_partial.as_raw(),
            [48, 0, 0, 0, 0, 1079, 0, 0, 0, 0, 0, 0]
        );

        let right = compute_ewmh_dock_geometry(
            &monitors,
            &X11DockLayoutSpec {
                monitor_name: "DP-1".to_owned(),
                edge: X11DockEdge::Right,
                thickness_px: 48,
            },
        )?;
        assert_eq!(right.window_x, 1872);
        assert_eq!(
            right.strut_partial.as_raw(),
            [0, 48, 0, 0, 0, 0, 0, 1079, 0, 0, 0, 0]
        );
        Ok(())
    }

    #[test]
    fn computes_ewmh_strut_partial_for_asymmetric_dual_monitors()
    -> Result<(), X11ShellUnavailableReason> {
        let monitors = dual_monitors();
        let bottom_left = compute_ewmh_dock_geometry(
            &monitors,
            &X11DockLayoutSpec {
                monitor_name: "DP-1".to_owned(),
                edge: X11DockEdge::Bottom,
                thickness_px: 40,
            },
        )?;
        assert_eq!(
            bottom_left.strut_partial.as_raw(),
            [0, 0, 0, 400, 0, 0, 0, 0, 0, 0, 0, 1919]
        );

        let right_edge_first = compute_ewmh_dock_geometry(
            &monitors,
            &X11DockLayoutSpec {
                monitor_name: "DP-1".to_owned(),
                edge: X11DockEdge::Right,
                thickness_px: 42,
            },
        )?;
        assert_eq!(
            right_edge_first.strut_partial.as_raw(),
            [0, 2602, 0, 0, 0, 0, 0, 1079, 0, 0, 0, 0]
        );

        let top_second = compute_ewmh_dock_geometry(
            &monitors,
            &X11DockLayoutSpec {
                monitor_name: "HDMI-1".to_owned(),
                edge: X11DockEdge::Top,
                thickness_px: 36,
            },
        )?;
        assert_eq!(
            top_second.strut_partial.as_raw(),
            [0, 0, 36, 0, 0, 0, 0, 0, 1920, 4479, 0, 0]
        );
        Ok(())
    }

    #[test]
    fn degrades_cleanly_when_display_xcb_or_host_binary_is_unavailable()
    -> Result<(), X11ShellUnavailableReason> {
        let monitors = single_fhd();
        let spec = X11DockLayoutSpec {
            monitor_name: "DP-1".to_owned(),
            edge: X11DockEdge::Top,
            thickness_px: 36,
        };
        let shell_dir = Path::new("/opt/aether/shell");

        let no_display = probe_x11_shell_capabilities_from(
            Some("  "),
            Some(PathBuf::from("/usr/lib/qt6/plugins/platforms/libqxcb.so")),
            Some(PathBuf::from("/usr/bin/aether-x11-shell")),
        );
        assert_eq!(
            plan_x11_shell_launch(&no_display, &monitors, &spec, shell_dir),
            Err(X11ShellUnavailableReason::MissingDisplay)
        );

        let no_xcb = probe_x11_shell_capabilities_from(
            Some(":0"),
            None,
            Some(PathBuf::from("/usr/bin/aether-x11-shell")),
        );
        assert_eq!(
            plan_x11_shell_launch(&no_xcb, &monitors, &spec, shell_dir),
            Err(X11ShellUnavailableReason::MissingQtXcbPlugin)
        );

        let no_bin = probe_x11_shell_capabilities_from(
            Some(":0"),
            Some(PathBuf::from("/usr/lib/qt6/plugins/platforms/libqxcb.so")),
            None,
        );
        assert_eq!(
            plan_x11_shell_launch(&no_bin, &monitors, &spec, shell_dir),
            Err(X11ShellUnavailableReason::MissingHostBinary)
        );

        let ready = probe_x11_shell_capabilities_from(
            Some(":0"),
            Some(PathBuf::from("/usr/lib/qt6/plugins/platforms/libqxcb.so")),
            Some(PathBuf::from("/usr/bin/aether-x11-shell")),
        );
        let plan = plan_x11_shell_launch(&ready, &monitors, &spec, shell_dir)?;
        assert_eq!(plan.program, PathBuf::from("/usr/bin/aether-x11-shell"));
        assert!(
            plan.env
                .iter()
                .any(|(k, v)| k == "QT_QPA_PLATFORM" && v == "xcb")
        );
        assert!(plan.args.contains(&"1920x36+0+0".to_owned()));
        Ok(())
    }
}
