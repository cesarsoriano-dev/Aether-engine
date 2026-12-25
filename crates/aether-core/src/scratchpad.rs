use std::collections::BTreeMap;

use aether_protocol::PipPlacement;

pub const MAX_SCRATCHPAD_SLUG_LEN: usize = 32;
pub const MAX_PIP_SAVED_WINDOWS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkareaRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BarInsets {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PipGeometryParams {
    pub placement: PipPlacement,
    pub aspect_ratio: f32,
    pub width_fraction: f32,
    pub margin_px: i32,
    pub min_width_px: i32,
    pub max_width_px: i32,
}

impl Default for PipGeometryParams {
    fn default() -> Self {
        Self {
            placement: PipPlacement::BottomRight,
            aspect_ratio: 16.0 / 9.0,
            width_fraction: 0.28,
            margin_px: 18,
            min_width_px: 280,
            max_width_px: 640,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedPipWindowState {
    pub address: String,
    pub window_class: Option<String>,
    pub workspace: String,
    pub floating: bool,
    pub pinned: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScratchpadLaunchSpec {
    pub program: String,
    pub args: Vec<String>,
}

#[must_use]
pub fn validate_scratchpad_slug(raw: &str) -> Option<String> {
    let normalized = raw.trim().to_ascii_lowercase();
    if normalized.is_empty() || normalized.len() > MAX_SCRATCHPAD_SLUG_LEN {
        return None;
    }
    if normalized.starts_with('-') || normalized.ends_with('-') {
        return None;
    }
    if !normalized
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return None;
    }
    Some(normalized)
}

#[must_use]
pub fn parse_pip_placement(raw: &str) -> Option<PipPlacement> {
    match raw.trim().to_ascii_lowercase().replace('-', "_").as_str() {
        "bottom_right" | "br" => Some(PipPlacement::BottomRight),
        "top_right" | "tr" => Some(PipPlacement::TopRight),
        "bottom_left" | "bl" => Some(PipPlacement::BottomLeft),
        "top_left" | "tl" => Some(PipPlacement::TopLeft),
        _ => None,
    }
}

#[must_use]
pub fn compute_pip_geometry(
    workarea: WorkareaRect,
    insets: BarInsets,
    params: PipGeometryParams,
) -> WorkareaRect {
    let safe_left = workarea.x.saturating_add(insets.left.max(0));
    let safe_top = workarea.y.saturating_add(insets.top.max(0));
    let avail_w = (workarea
        .width
        .saturating_sub(insets.left.max(0))
        .saturating_sub(insets.right.max(0)))
    .max(1);
    let avail_h = (workarea
        .height
        .saturating_sub(insets.top.max(0))
        .saturating_sub(insets.bottom.max(0)))
    .max(1);

    let margin = params.margin_px.max(0);
    let usable_w = (avail_w.saturating_sub(margin.saturating_mul(2))).max(1);
    let usable_h = (avail_h.saturating_sub(margin.saturating_mul(2))).max(1);

    let aspect = if params.aspect_ratio.is_finite() && params.aspect_ratio > 0.25 {
        params.aspect_ratio.clamp(0.4, 3.5)
    } else {
        16.0 / 9.0
    };
    let frac = if params.width_fraction.is_finite() {
        params.width_fraction.clamp(0.12, 0.75)
    } else {
        0.28
    };

    let desired_w = (avail_w as f32 * frac).round() as i32;
    let clamped_min = params.min_width_px.max(1).min(usable_w);
    let clamped_max = params.max_width_px.max(clamped_min).min(usable_w);
    let mut w = desired_w.clamp(clamped_min, clamped_max);
    let mut h = ((w as f32) / aspect).round().max(1.0) as i32;

    if h > usable_h {
        h = usable_h;
        w = (((h as f32) * aspect).round() as i32).clamp(1, usable_w);
    }

    let left_x = safe_left.saturating_add(margin);
    let right_x = safe_left
        .saturating_add(avail_w)
        .saturating_sub(margin)
        .saturating_sub(w)
        .max(safe_left);
    let top_y = safe_top.saturating_add(margin);
    let bottom_y = safe_top
        .saturating_add(avail_h)
        .saturating_sub(margin)
        .saturating_sub(h)
        .max(safe_top);

    let (x, y) = match params.placement {
        PipPlacement::TopLeft => (left_x, top_y),
        PipPlacement::TopRight => (right_x, top_y),
        PipPlacement::BottomLeft => (left_x, bottom_y),
        PipPlacement::BottomRight => (right_x, bottom_y),
    };

    WorkareaRect {
        x,
        y,
        width: w,
        height: h,
    }
}

#[must_use]
pub fn build_scratchpad_launch_spec(
    slug: &str,
    terminal_bin: Option<&str>,
) -> Option<ScratchpadLaunchSpec> {
    let clean = validate_scratchpad_slug(slug)?;
    let term = terminal_bin
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.contains(' ') && !s.contains(';'))
        .unwrap_or("kitty");
    let class_tag = format!("aether-scratchpad-{clean}");
    match clean.as_str() {
        "terminal" | "notes" => Some(ScratchpadLaunchSpec {
            program: term.to_owned(),
            args: vec!["--class".to_owned(), class_tag],
        }),
        "files" => Some(ScratchpadLaunchSpec {
            program: "aetherctl".to_owned(),
            args: vec!["files".to_owned(), "toggle".to_owned()],
        }),
        "music" => Some(ScratchpadLaunchSpec {
            program: term.to_owned(),
            args: vec!["--class".to_owned(), class_tag],
        }),
        _ => Some(ScratchpadLaunchSpec {
            program: term.to_owned(),
            args: vec!["--class".to_owned(), class_tag],
        }),
    }
}

#[derive(Debug, Clone, Default)]
pub struct PipRestoreStore {
    active_address: Option<String>,
    placement: PipPlacement,
    saved: BTreeMap<String, SavedPipWindowState>,
}

impl PipRestoreStore {
    #[must_use]
    pub const fn placement(&self) -> PipPlacement {
        self.placement
    }

    pub fn set_placement(&mut self, placement: PipPlacement) {
        self.placement = placement;
    }

    #[must_use]
    pub fn active_address(&self) -> Option<&str> {
        self.active_address.as_deref()
    }

    #[must_use]
    pub fn active_state(&self) -> Option<&SavedPipWindowState> {
        self.active_address
            .as_deref()
            .and_then(|addr| self.saved.get(addr))
    }

    pub fn record_enter(&mut self, snapshot: SavedPipWindowState) {
        let addr = snapshot.address.clone();
        if self.saved.len() >= MAX_PIP_SAVED_WINDOWS
            && !self.saved.contains_key(&addr)
            && let Some(first_key) = self.saved.keys().next().cloned()
        {
            self.saved.remove(&first_key);
        }
        self.saved.insert(addr.clone(), snapshot);
        self.active_address = Some(addr);
    }

    pub fn take_restore(&mut self, address: &str) -> Option<SavedPipWindowState> {
        if self.active_address.as_deref() == Some(address) {
            self.active_address = None;
        }
        self.saved.remove(address)
    }

    pub fn prune_vanished(&mut self, live_addresses: &[String]) {
        self.saved
            .retain(|addr, _| live_addresses.iter().any(|live| live == addr));
        if let Some(ref active) = self.active_address
            && !live_addresses.iter().any(|live| live == active)
        {
            self.active_address = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_scratchpad_slugs_strictly() {
        assert_eq!(
            validate_scratchpad_slug("Terminal"),
            Some("terminal".to_owned())
        );
        assert_eq!(
            validate_scratchpad_slug("dev_logs-1"),
            Some("dev_logs-1".to_owned())
        );
        assert!(validate_scratchpad_slug("").is_none());
        assert!(validate_scratchpad_slug("../etc").is_none());
        assert!(validate_scratchpad_slug("a; rm -rf /").is_none());
        assert!(validate_scratchpad_slug("bad name").is_none());
        assert!(validate_scratchpad_slug("-dash").is_none());
        assert!(validate_scratchpad_slug(&"a".repeat(33)).is_none());
    }

    #[test]
    fn computes_all_four_corners_respecting_bar_insets() {
        let mon = WorkareaRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let insets = BarInsets {
            left: 16,
            top: 40,
            right: 12,
            bottom: 96,
        };
        let br = compute_pip_geometry(
            mon,
            insets,
            PipGeometryParams {
                placement: PipPlacement::BottomRight,
                ..PipGeometryParams::default()
            },
        );
        let tr = compute_pip_geometry(
            mon,
            insets,
            PipGeometryParams {
                placement: PipPlacement::TopRight,
                ..PipGeometryParams::default()
            },
        );
        let bl = compute_pip_geometry(
            mon,
            insets,
            PipGeometryParams {
                placement: PipPlacement::BottomLeft,
                ..PipGeometryParams::default()
            },
        );
        let tl = compute_pip_geometry(
            mon,
            insets,
            PipGeometryParams {
                placement: PipPlacement::TopLeft,
                ..PipGeometryParams::default()
            },
        );
        assert!(tl.y >= insets.top + 18 && tl.x >= insets.left + 18);
        assert!(tr.y == tl.y && tr.x > tl.x);
        assert!(bl.x == tl.x && bl.y > tl.y);
        assert!(br.x == tr.x && br.y == bl.y);
        assert!(br.y + br.height <= mon.height - insets.bottom - 18);
        assert!(br.x + br.width <= mon.width - insets.right - 18);
    }

    #[test]
    fn clamps_small_screens_and_odd_aspect_ratios() {
        let small = WorkareaRect {
            x: 0,
            y: 0,
            width: 320,
            height: 240,
        };
        let insets = BarInsets {
            left: 0,
            top: 40,
            right: 0,
            bottom: 40,
        };
        let rect = compute_pip_geometry(
            small,
            insets,
            PipGeometryParams {
                placement: PipPlacement::BottomRight,
                aspect_ratio: 0.5,
                width_fraction: 0.9,
                margin_px: 10,
                min_width_px: 280,
                max_width_px: 640,
            },
        );
        assert!(rect.width > 0 && rect.height > 0);
        assert!(rect.x >= 0 && rect.y >= 40);
        assert!(rect.x + rect.width <= 320);
        assert!(rect.y + rect.height <= 200);
    }

    #[test]
    fn tracks_pip_enter_move_exit_and_prunes_vanished() {
        let mut store = PipRestoreStore::default();
        store.record_enter(SavedPipWindowState {
            address: "0xabc".to_owned(),
            window_class: Some("firefox".to_owned()),
            workspace: "2".to_owned(),
            floating: false,
            pinned: false,
            x: 10,
            y: 50,
            width: 1900,
            height: 924,
        });
        assert_eq!(store.active_address(), Some("0xabc"));
        store.set_placement(PipPlacement::TopLeft);
        assert_eq!(store.placement(), PipPlacement::TopLeft);
        store.prune_vanished(&["0xabc".to_owned()]);
        let restored = store.take_restore("0xabc");
        assert!(restored.is_some());
        assert_eq!(restored.map(|s| s.workspace), Some("2".to_owned()));
        assert!(store.active_address().is_none());

        store.record_enter(SavedPipWindowState {
            address: "0xdead".to_owned(),
            window_class: None,
            workspace: "1".to_owned(),
            floating: false,
            pinned: false,
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        });
        store.prune_vanished(&["0xother".to_owned()]);
        assert!(store.active_address().is_none());
    }
}
