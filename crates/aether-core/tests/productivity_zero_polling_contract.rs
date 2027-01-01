#![forbid(unsafe_code)]

use std::fs;
use std::os::unix::fs::symlink;

use aether_core::{
    MAX_MARKDOWN_NOTES_BYTES, MarkdownNotesError, ProcStatSample, VpnPlanError,
    append_markdown_task_checked, filter_common_dev_ports, parse_dev_tcp_ports,
    parse_markdown_task_items, parse_nmcli_vpn_connections, parse_tailscale_vpn_summary,
    plan_vpn_toggle_command, rank_top_culprits, read_markdown_notes_bounded,
    toggle_markdown_checkbox, validate_markdown_note_path, validate_signal_target_outcome,
};
use aether_protocol::{
    DevPowerSnapshot, ProcessSignalOutcome, QuickNotesMarkdownState, TopProcessesSnapshot,
    VpnBackendKind,
};

#[test]
fn process_inspector_denies_all_session_compositors_and_foreign_uid() {
    let protected_names = [
        "Hyprland",
        "niri",
        "sway",
        "river",
        "labwc",
        "mangowc",
        "i3",
        "bspwm",
        "openbox",
        "qtile",
        "awesome",
        "aetherd",
        "quickshell",
        "systemd",
    ];
    for name in protected_names {
        assert_eq!(
            validate_signal_target_outcome(4000, 1000, 1000, &[], name),
            Err(ProcessSignalOutcome::DeniedProtected),
            "expected protected denial for {name}"
        );
    }
    assert_eq!(
        validate_signal_target_outcome(0, 1000, 1000, &[], "app"),
        Err(ProcessSignalOutcome::InvalidPid)
    );
    assert_eq!(
        validate_signal_target_outcome(1, 1000, 1000, &[], "init"),
        Err(ProcessSignalOutcome::InvalidPid)
    );
    assert_eq!(
        validate_signal_target_outcome(4001, 0, 1000, &[], "root-job"),
        Err(ProcessSignalOutcome::DeniedForeignUid)
    );
    assert_eq!(
        validate_signal_target_outcome(4002, 1000, 1000, &[4002], "worker"),
        Err(ProcessSignalOutcome::DeniedProtected)
    );
    assert_eq!(
        validate_signal_target_outcome(4003, 1000, 1000, &[], "firefox"),
        Ok(())
    );

    let t0 = [ProcStatSample {
        pid: 4003,
        comm: "firefox".to_owned(),
        state: 'S',
        ppid: 1,
        utime_ticks: 10,
        stime_ticks: 5,
        start_ticks: 100,
        rss_pages: 1024,
    }];
    let t1 = [ProcStatSample {
        pid: 4003,
        comm: "firefox".to_owned(),
        state: 'R',
        ppid: 1,
        utime_ticks: 60,
        stime_ticks: 5,
        start_ticks: 100,
        rss_pages: 4096,
    }];
    let snap = rank_top_culprits(&t0, &t1, 100, 4096, 3);
    assert_eq!(snap.top_cpu[0].pid, 4003);
    assert!((snap.top_cpu[0].cpu_percent - 50.0).abs() < 0.01);
}

#[test]
fn dev_control_decodes_ipv4_ipv6_dedups_and_rejects_flag_injection() {
    let v4 = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
   0: 0100007F:0BB8 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 101 1 0 100 0 0 10 0\n\
   1: 0100007F:0BB8 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 102 1 0 100 0 0 10 0\n";
    let v6 = "  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n\
   0: 00000000000000000000000000000000:1435 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 202 1 0 100 0 0 10 0\n";

    let mut entries: Vec<_> = parse_dev_tcp_ports(v4, false)
        .into_iter()
        .chain(parse_dev_tcp_ports(v6, true))
        .map(|(entry, _)| entry)
        .collect();
    let filtered = filter_common_dev_ports(&entries, &[]);
    let ports: Vec<u16> = filtered.iter().map(|p| p.port).collect();
    assert_eq!(ports, vec![3000, 5173]);

    entries.clear();
    let nmcli = parse_nmcli_vpn_connections("Lab\\:WG:uuid-1:wireguard:activated\n");
    assert_eq!(nmcli.len(), 1);
    assert_eq!(nmcli[0].name, "Lab:WG");

    let ts = parse_tailscale_vpn_summary(r#"{"BackendState":"Running","Self":{"HostName":"box"}}"#);
    assert!(ts.is_some_and(|s| s.active && s.backend == VpnBackendKind::Tailscale));

    assert_eq!(
        plan_vpn_toggle_command(VpnBackendKind::NetworkManager, "--help", true),
        Err(VpnPlanError::LeadingDash)
    );
    assert_eq!(
        plan_vpn_toggle_command(VpnBackendKind::NetworkManager, "wg0;whoami", false),
        Err(VpnPlanError::InvalidCharacters)
    );
}

#[test]
fn markdown_notes_round_trip_preserves_frontmatter_links_fences_and_crlf()
-> Result<(), Box<dyn std::error::Error>> {
    let doc = "---\r\ntags: [obsidian]\r\n---\r\n\r\n# Inbox\r\n- [ ] Read [[Design Doc]]\r\n```md\r\n- [ ] Ignored fenced task\r\n```\r\n";
    let initial = parse_markdown_task_items(doc);
    assert_eq!(initial.len(), 1);
    assert_eq!(initial[0].text, "Read [[Design Doc]]");

    let toggled = toggle_markdown_checkbox(doc, 5).ok_or("failed to toggle task")?;
    assert!(toggled.contains(
        "---\r\ntags: [obsidian]\r\n---\r\n\r\n# Inbox\r\n- [x] Read [[Design Doc]]\r\n"
    ));
    assert!(toggled.contains("```md\r\n- [ ] Ignored fenced task\r\n```\r\n"));

    let appended = append_markdown_task_checked(&toggled, "Review\nPR")?;
    let after = parse_markdown_task_items(&appended);
    assert_eq!(after.len(), 2);
    assert!(after[0].checked);
    assert!(!after[1].checked);
    assert_eq!(after[1].text, "ReviewPR");
    assert!(appended.ends_with("\r\n"));

    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("vault");
    fs::create_dir_all(&root)?;
    let real = root.join("daily.md");
    fs::write(&real, &appended)?;
    let link = root.join("alias.md");
    symlink(&real, &link)?;
    assert!(matches!(
        validate_markdown_note_path(&link, &root),
        Err(MarkdownNotesError::SymlinkRejected(_))
    ));

    let big = root.join("huge.md");
    fs::write(&big, vec![b'a'; MAX_MARKDOWN_NOTES_BYTES + 1])?;
    assert!(matches!(
        read_markdown_notes_bounded(&big, &[root]),
        Err(MarkdownNotesError::FileTooLarge(_))
    ));
    Ok(())
}

#[test]
fn legacy_ipc_snapshots_deserialize_with_serde_defaults() -> Result<(), Box<dyn std::error::Error>>
{
    let top: TopProcessesSnapshot = serde_json::from_str("{}")?;
    assert!(top.top_cpu.is_empty());
    assert!(top.top_mem.is_empty());
    assert_eq!(top.sample_window_ms, 0);

    let dev: DevPowerSnapshot = serde_json::from_str("{}")?;
    assert!(dev.power_profile.is_empty());
    assert!(dev.vpn_connections.is_empty());
    assert!(dev.active_dev_ports.is_empty());

    let notes: QuickNotesMarkdownState = serde_json::from_str("{}")?;
    assert!(notes.external_path.is_none());
    assert!(!notes.synced);
    assert!(notes.tasks.is_empty());
    Ok(())
}
