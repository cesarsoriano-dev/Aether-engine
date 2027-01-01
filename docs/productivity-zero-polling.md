# Zero-Polling Daily Productivity Systems

All three daily productivity systems introduced in Lot 7 run strictly on demand or on OS filesystem events, preserving **0.0 wakeups/s** at idle (`0` `FrameAnimation`, `0` unconditional timers).

## 1. Top-3 Process Culprits

- **Bar UI:** Click the CPU/RAM telemetry pill in `Bar.qml` to open `ProcessCulpritsPopover.qml` (lazy-loaded; `0 MB / 0 FPS` when closed).
- **Zero-Idle sampling:** The daemon (`aetherd`) never polls `/proc` in the background. It runs a throttled 150 ms two-point `/proc` delta only when `get_top_processes` arrives. The popover's 2 s refresh timer binds `running: procPopup.visible`.
- **Safety policy:** `validate_signal_target_outcome` runs against fresh `/proc/[pid]/status` UID and `comm` immediately before signaling via `rustix::process::kill_process` (no `unsafe`, no shell). It unconditionally denies:
  - PID `<= 1` or out-of-range PIDs.
  - Foreign-UID processes (`target_uid != current_uid`).
  - All 14 protected session processes: `aetherd`, `quickshell`, `systemd`, `Hyprland`, `niri`, `sway`, `river`, `labwc`, `mangowc`, `i3`, `bspwm`, `openbox`, `qtile`, `awesome`.
- **2-step `SIGKILL`:** The UI disables Stop (with a shield icon) on protected entries and requires an inline `Confirm Kill?` click before sending `SIGKILL`.
- **CLI (all 3 Tiers):**
  ```bash
  aetherctl inspect top-procs
  aetherctl inspect top-procs --limit 5 --json
  ```

## 2. Dev & Power Card (Power Profiles, VPN & Local Dev Ports)

- **Control Center UI:** `ControlCenterDevPowerCard.qml` refreshes strictly on popover open (`onVisibleChanged`) or manual refresh button — zero timers.
- **Power profiles:** `Eco` / `Balanced` / `Performance` synchronized via `net.hadess.PowerProfiles` D-Bus with local fallback.
- **VPN toggle:** On-demand probes for NetworkManager (`nmcli` VPN/WireGuard) and Tailscale (`tailscale status --json`) with strict target validation (`[a-zA-Z0-9._:@/-]`, length `1..=64`, rejecting leading `-` flag injection), bounded `<= 3 s` timeout, and `kill_on_drop(true)`.
- **Local dev ports:** Direct Rust reads of `/proc/net/tcp` and `/proc/net/tcp6` (zero `ss`/`lsof`, no root) joined against current-UID `/proc/[pid]/fd` links. Clicking a port chip copies `http://127.0.0.1:<port>`.
- **CLI (all 3 Tiers):**
  ```bash
  aetherctl inspect dev-ports --json
  aetherctl vpn status --json
  aetherctl vpn up <connection-name>
  aetherctl vpn down tailscale --backend tailscale
  ```

## 3. Quick Notes Markdown Sync (Obsidian / Logseq / Neovim)

- **Link an external `.md` / `.markdown` file:** Open **Settings Hub → Widgets → Weather & Notes** and click **Browse .md** (or paste a path and click **Apply**). Clicking **Clear** unlinks and tears down the watcher cleanly.
- **Event-driven sync:** Watches the parent directory via `gio monitor` (survives atomic-rename saves from Obsidian/Neovim/Logseq) with a 180 ms debounce and **pre-write BLAKE3 hash suppression** so Aether's own toggles never trigger reload loops.
- **Non-destructive & safe:** Toggling a checkbox modifies only `[ ]` ↔ `[x]` on that exact line — YAML frontmatter, `[[WikiLinks]]`, fenced code blocks (```` ``` ```` and `~~~`), indentation, and `\r\n` vs `\n` endings stay untouched. Symlinks across any path component, `..` traversal, paths outside user roots, and files over `256 KiB` are rejected.
- **Desktop widget:** `QuickNotesDesktopWidget.qml` supports clickable checkboxes (120 ms opacity micro-fade bypassed in `eco_mode` or `CrispInstant`), inline quick-add input (`Enter`), external sync badge with filename tooltip, and Checklist ↔ Raw Markdown toggle.
- **CLI (all 3 Tiers):**
  ```bash
  aetherctl notes link ~/vault/daily.md
  aetherctl notes list --json
  aetherctl notes add "Review PR"
  aetherctl notes toggle 5
  aetherctl notes unlink
  ```
