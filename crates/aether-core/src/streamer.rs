use std::net::{Ipv4Addr, Ipv6Addr};

use aether_protocol::{
    DevHudPayload, NotificationMode, StreamerModeBaseline, StreamerPrivacyConfig,
};

pub const MASKED_IPV4: &str = "•••.•••.•••.•••";
pub const MASKED_IPV6: &str = "••••::••••";
pub const MASKED_SSH: &str = "[hidden-ssh]";
pub const MASKED_KEY: &str = "[hidden-key]";
pub const MASKED_SECRET: &str = "[hidden-secret]";
pub const MASKED_REPO: &str = "private-repo";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamerTransition {
    pub next_active: bool,
    pub next_notification_mode: NotificationMode,
    pub save_baseline: Option<StreamerModeBaseline>,
    pub clear_baseline: bool,
    pub dismiss_clipboard: bool,
}

#[must_use]
pub fn resolve_streamer_transition(
    currently_active: bool,
    target_active: bool,
    current_notification_mode: NotificationMode,
    existing_baseline: Option<StreamerModeBaseline>,
    privacy: StreamerPrivacyConfig,
) -> StreamerTransition {
    if target_active {
        if currently_active {
            let next_mode = if privacy.silence_notifications {
                NotificationMode::DoNotDisturb
            } else {
                existing_baseline
                    .map_or(current_notification_mode, |b| b.previous_notification_mode)
            };
            return StreamerTransition {
                next_active: true,
                next_notification_mode: next_mode,
                save_baseline: None,
                clear_baseline: false,
                dismiss_clipboard: privacy.hide_clipboard,
            };
        }
        let baseline = StreamerModeBaseline {
            previous_notification_mode: current_notification_mode,
        };
        let next_mode = if privacy.silence_notifications {
            NotificationMode::DoNotDisturb
        } else {
            current_notification_mode
        };
        StreamerTransition {
            next_active: true,
            next_notification_mode: next_mode,
            save_baseline: Some(baseline),
            clear_baseline: false,
            dismiss_clipboard: privacy.hide_clipboard,
        }
    } else {
        let restore_mode = if currently_active {
            existing_baseline.map_or(NotificationMode::Normal, |b| b.previous_notification_mode)
        } else {
            current_notification_mode
        };
        StreamerTransition {
            next_active: false,
            next_notification_mode: restore_mode,
            save_baseline: None,
            clear_baseline: currently_active || existing_baseline.is_some(),
            dismiss_clipboard: false,
        }
    }
}

fn split_token_edges(token: &str) -> (&str, &str, &str) {
    let lead_end = token
        .find(|c: char| !matches!(c, '(' | '{' | '"' | '\'' | '<' | ',' | ';'))
        .unwrap_or(token.len());
    let rest = &token[lead_end..];
    let trail_start = rest
        .rfind(|c: char| {
            !matches!(
                c,
                ')' | '}' | '"' | '\'' | '>' | ',' | ';' | '.' | '!' | '?'
            )
        })
        .map_or(0, |idx| {
            idx + rest[idx..].chars().next().map_or(1, char::len_utf8)
        });
    (
        &token[..lead_end],
        &rest[..trail_start],
        &rest[trail_start..],
    )
}

fn try_mask_ipv4_core(core: &str) -> Option<String> {
    if core.starts_with('v') || core.starts_with('V') {
        return None;
    }
    let (addr_part, suffix) = if let Some((a, cidr)) = core.split_once('/') {
        if !cidr.is_empty() && cidr.chars().all(|c| c.is_ascii_digit()) {
            (a, format!("/{cidr}"))
        } else {
            (core, String::new())
        }
    } else if let Some((a, port)) = core.rsplit_once(':') {
        if !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()) {
            (a, format!(":{port}"))
        } else {
            (core, String::new())
        }
    } else {
        (core, String::new())
    };
    addr_part.parse::<Ipv4Addr>().ok()?;
    Some(format!("{MASKED_IPV4}{suffix}"))
}

fn try_mask_ipv6_core(core: &str) -> Option<String> {
    if core.starts_with('[')
        && let Some((inner, rest)) = core[1..].split_once(']')
    {
        let (addr_only, _zone) = inner.split_once('%').unwrap_or((inner, ""));
        addr_only.parse::<Ipv6Addr>().ok()?;
        return Some(format!("[{MASKED_IPV6}]{rest}"));
    }
    if !core.contains(':') || core.contains("::") && core.chars().any(char::is_alphabetic) {
        let (addr_only, _zone) = core.split_once('%').unwrap_or((core, ""));
        let (addr_no_cidr, cidr_suffix) = if let Some((a, cidr)) = addr_only.split_once('/') {
            if !cidr.is_empty() && cidr.chars().all(|c| c.is_ascii_digit()) {
                (a, format!("/{cidr}"))
            } else {
                (addr_only, String::new())
            }
        } else {
            (addr_only, String::new())
        };
        if addr_no_cidr.parse::<Ipv6Addr>().ok().is_some() {
            return Some(format!("{MASKED_IPV6}{cidr_suffix}"));
        }
        return None;
    }
    let (addr_only, _zone) = core.split_once('%').unwrap_or((core, ""));
    let (addr_no_cidr, cidr_suffix) = if let Some((a, cidr)) = addr_only.split_once('/') {
        if !cidr.is_empty() && cidr.chars().all(|c| c.is_ascii_digit()) {
            (a, format!("/{cidr}"))
        } else {
            (addr_only, String::new())
        }
    } else {
        (addr_only, String::new())
    };
    addr_no_cidr.parse::<Ipv6Addr>().ok()?;
    Some(format!("{MASKED_IPV6}{cidr_suffix}"))
}

fn mask_single_ip_token(token: &str) -> String {
    let (lead, core, trail) = split_token_edges(token);
    if let Some(masked) = try_mask_ipv4_core(core) {
        return format!("{lead}{masked}{trail}");
    }
    if let Some(masked) = try_mask_ipv6_core(core) {
        return format!("{lead}{masked}{trail}");
    }
    token.to_owned()
}

#[must_use]
pub fn redact_ip_addresses(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut current = String::new();
    for ch in input.chars() {
        if ch.is_whitespace() {
            if !current.is_empty() {
                out.push_str(&mask_single_ip_token(&current));
                current.clear();
            }
            out.push(ch);
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        out.push_str(&mask_single_ip_token(&current));
    }
    out
}

fn is_sensitive_env_key(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    upper.contains("TOKEN")
        || upper.contains("PASSWORD")
        || upper.contains("PASSWD")
        || upper.contains("API_KEY")
        || upper.contains("SECRET")
}

fn is_private_key_token(token: &str) -> bool {
    let lower = token.to_ascii_lowercase();
    lower.contains("id_rsa")
        || lower.contains("id_ed25519")
        || lower.contains("id_ecdsa")
        || lower.ends_with(".pem")
}

#[must_use]
pub fn redact_ssh_docker_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_was_ssh = false;
    let mut prev_was_env_flag = false;

    let parts: Vec<&str> = input.split(' ').collect();
    for (idx, raw) in parts.iter().enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        let (lead, core, trail) = split_token_edges(raw);
        let lower = core.to_ascii_lowercase();
        let replaced = if prev_was_ssh && core.contains('@') {
            prev_was_ssh = false;
            Some(MASKED_SSH.to_owned())
        } else if is_private_key_token(core) {
            Some(MASKED_KEY.to_owned())
        } else if let Some((k, _v)) = core.split_once('=')
            && (prev_was_env_flag || is_sensitive_env_key(k))
        {
            prev_was_env_flag = false;
            Some(format!("{k}={MASKED_SECRET}"))
        } else {
            prev_was_env_flag = core == "-e" || core == "--env";
            if lower == "ssh" {
                prev_was_ssh = true;
            } else if !core.starts_with('-') {
                prev_was_ssh = false;
            }
            None
        };
        if let Some(masked) = replaced {
            out.push_str(lead);
            out.push_str(&masked);
            out.push_str(trail);
        } else {
            out.push_str(&mask_single_ip_token(raw));
        }
    }
    out
}

#[must_use]
pub fn redact_dev_hud_payload(
    payload: &DevHudPayload,
    privacy: StreamerPrivacyConfig,
) -> DevHudPayload {
    let mut next = payload.clone();
    if privacy.mask_ips {
        for port in &mut next.listening_ports {
            port.bind_addr = redact_ip_addresses(&port.bind_addr);
        }
    }
    if privacy.guard_ssh_docker {
        for runtime in &mut next.containers {
            runtime.running_count = 0;
        }
        if let Some(ref mut git) = next.git {
            git.repo_name = MASKED_REPO.to_owned();
            git.branch = "[hidden]".to_owned();
        }
    }
    next
}

#[cfg(test)]
mod tests {
    use aether_protocol::{DevHudContainerRuntime, DevHudGitStatus, DevHudPortEntry};

    use super::*;

    #[test]
    fn redacts_ipv4_and_ipv6_while_preserving_versions_and_timestamps() {
        assert_eq!(
            redact_ip_addresses("IP 192.0.2.42 and 198.51.100.7:8080 and 203.0.113.0/24"),
            format!("IP {MASKED_IPV4} and {MASKED_IPV4}:8080 and {MASKED_IPV4}/24")
        );
        assert_eq!(
            redact_ip_addresses("v6 2001:db8::7 fe80::1%wlan0 [2001:db8::1]:443"),
            format!("v6 {MASKED_IPV6} {MASKED_IPV6} [{MASKED_IPV6}]:443")
        );
        assert_eq!(redact_ip_addresses("v1.2.3.4"), "v1.2.3.4");
        assert_eq!(redact_ip_addresses("Hyprland 0.57.2"), "Hyprland 0.57.2");
        assert_eq!(redact_ip_addresses("time 18:35:00"), "time 18:35:00");
        assert_eq!(
            redact_ip_addresses("aether::core::streamer"),
            "aether::core::streamer"
        );
    }

    #[test]
    fn redacts_ssh_keys_and_docker_env_secrets() {
        assert_eq!(
            redact_ssh_docker_text("ssh alice@192.0.2.10 -i ~/.ssh/id_ed25519"),
            format!("ssh {MASKED_SSH} -i {MASKED_KEY}")
        );
        assert_eq!(
            redact_ssh_docker_text("docker run -e API_KEY=supersecret nginx"),
            format!("docker run -e API_KEY={MASKED_SECRET} nginx")
        );
        assert_eq!(
            redact_ssh_docker_text("TOKEN=abc123 ordinary note stays visible"),
            format!("TOKEN={MASKED_SECRET} ordinary note stays visible")
        );
    }

    #[test]
    fn restores_exact_dnd_baseline_on_exit() {
        let privacy = StreamerPrivacyConfig::default();

        let enter_from_normal =
            resolve_streamer_transition(false, true, NotificationMode::Normal, None, privacy);
        assert!(enter_from_normal.next_active);
        assert_eq!(
            enter_from_normal.next_notification_mode,
            NotificationMode::DoNotDisturb
        );
        assert!(enter_from_normal.dismiss_clipboard);
        let exit_to_normal = resolve_streamer_transition(
            true,
            false,
            enter_from_normal.next_notification_mode,
            enter_from_normal.save_baseline,
            privacy,
        );
        assert!(!exit_to_normal.next_active);
        assert_eq!(
            exit_to_normal.next_notification_mode,
            NotificationMode::Normal
        );
        assert!(exit_to_normal.clear_baseline);

        let enter_from_dnd =
            resolve_streamer_transition(false, true, NotificationMode::DoNotDisturb, None, privacy);
        let exit_to_dnd = resolve_streamer_transition(
            true,
            false,
            enter_from_dnd.next_notification_mode,
            enter_from_dnd.save_baseline,
            privacy,
        );
        assert_eq!(
            exit_to_dnd.next_notification_mode,
            NotificationMode::DoNotDisturb
        );
    }

    #[test]
    fn redacts_dev_hud_projection_without_mutating_source() {
        let src = DevHudPayload {
            listening_ports: vec![DevHudPortEntry {
                bind_addr: "192.0.2.5".to_owned(),
                port: 8080,
            }],
            containers: vec![DevHudContainerRuntime {
                runtime: "docker".to_owned(),
                available: true,
                running_count: 4,
            }],
            git: Some(DevHudGitStatus {
                repo_name: "secret-client".to_owned(),
                branch: "feat/internal".to_owned(),
                dirty_count: 2,
            }),
        };
        let redacted = redact_dev_hud_payload(&src, StreamerPrivacyConfig::default());
        assert_eq!(redacted.listening_ports[0].bind_addr, MASKED_IPV4);
        assert_eq!(redacted.containers[0].running_count, 0);
        assert_eq!(
            redacted.git.as_ref().map(|g| g.repo_name.as_str()),
            Some(MASKED_REPO)
        );
        assert_eq!(src.listening_ports[0].bind_addr, "192.0.2.5");
        assert_eq!(src.containers[0].running_count, 4);
    }
}
