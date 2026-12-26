use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

pub const DEFAULT_BASE_COOLDOWN_SECS: u64 = 30;
pub const DEFAULT_MAX_COOLDOWN_SECS: u64 = 900;
pub const DEFAULT_MAX_BACKOFF_EXPONENT: u32 = 6;
pub const MAX_MIRROR_URL_LEN: usize = 512;
pub const MAX_MIRROR_ID_LEN: usize = 64;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MirrorKind {
    GitHubReleases,
    CloudflareR2,
    #[default]
    Community,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MirrorUrlPolicy {
    #[default]
    ProductionHttpsOnly,
    AllowLoopbackHttpForTests,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MirrorEndpoint {
    pub id: String,
    pub kind: MirrorKind,
    pub base_url: String,
    pub priority: u16,
    pub enabled: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MirrorHealth {
    pub consecutive_failures: u32,
    pub cooldown_until_unix: Option<u64>,
    pub last_error: Option<String>,
    pub total_successes: u64,
    pub total_failures: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MirrorBackoffPolicy {
    pub base_cooldown_secs: u64,
    pub max_cooldown_secs: u64,
    pub max_exponent: u32,
}

impl Default for MirrorBackoffPolicy {
    fn default() -> Self {
        Self {
            base_cooldown_secs: DEFAULT_BASE_COOLDOWN_SECS,
            max_cooldown_secs: DEFAULT_MAX_COOLDOWN_SECS,
            max_exponent: DEFAULT_MAX_BACKOFF_EXPONENT,
        }
    }
}

impl MirrorBackoffPolicy {
    #[must_use]
    pub fn cooldown_for_failures(self, consecutive_failures: u32) -> u64 {
        if consecutive_failures == 0 || self.base_cooldown_secs == 0 || self.max_cooldown_secs == 0
        {
            return 0;
        }
        let exp = consecutive_failures
            .saturating_sub(1)
            .min(self.max_exponent);
        let factor = 1u64.checked_shl(exp).unwrap_or(u64::MAX);
        self.base_cooldown_secs
            .saturating_mul(factor)
            .min(self.max_cooldown_secs)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MirrorPool {
    pub endpoints: Vec<MirrorEndpoint>,
    pub health: BTreeMap<String, MirrorHealth>,
    pub backoff: MirrorBackoffPolicy,
}

impl MirrorPool {
    pub fn new(
        endpoints: Vec<MirrorEndpoint>,
        policy: MirrorUrlPolicy,
        backoff: MirrorBackoffPolicy,
    ) -> Result<Self, CoreError> {
        let mut seen = BTreeMap::new();
        for endpoint in &endpoints {
            validate_mirror_id(&endpoint.id)?;
            validate_mirror_url(&endpoint.base_url, policy)?;
            if seen.insert(endpoint.id.clone(), ()).is_some() {
                return Err(CoreError::DownloadFailed(format!(
                    "duplicate mirror id '{}'",
                    endpoint.id
                )));
            }
        }
        let mut sorted = endpoints;
        sorted.sort_by(|a, b| {
            a.priority
                .cmp(&b.priority)
                .then_with(|| a.kind.cmp(&b.kind))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(Self {
            endpoints: sorted,
            health: BTreeMap::new(),
            backoff,
        })
    }

    #[must_use]
    pub fn plan_failover_order(&self, now_unix: u64) -> Vec<&MirrorEndpoint> {
        self.endpoints
            .iter()
            .filter(|ep| ep.enabled && !self.is_in_cooldown(&ep.id, now_unix))
            .collect()
    }

    pub fn select_next_mirror(&self, now_unix: u64) -> Result<&MirrorEndpoint, CoreError> {
        self.plan_failover_order(now_unix)
            .into_iter()
            .next()
            .ok_or_else(|| {
                CoreError::DownloadFailed("all mirrors are unavailable or in cooldown".to_owned())
            })
    }

    pub fn resolve_asset_url(
        &self,
        mirror_id: &str,
        relative_path: &str,
    ) -> Result<String, CoreError> {
        let ep = self
            .endpoints
            .iter()
            .find(|item| item.id == mirror_id)
            .ok_or_else(|| CoreError::DownloadFailed(format!("unknown mirror id '{mirror_id}'")))?;
        let trimmed = relative_path.trim_start_matches('/');
        if trimmed.is_empty()
            || trimmed.contains("..")
            || trimmed.contains('\\')
            || trimmed
                .bytes()
                .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
        {
            return Err(CoreError::DownloadFailed(format!(
                "invalid mirror asset path '{relative_path}'"
            )));
        }
        let base = ep.base_url.trim_end_matches('/');
        Ok(format!("{base}/{trimmed}"))
    }

    pub fn record_success(&mut self, mirror_id: &str) -> Result<(), CoreError> {
        self.ensure_known_mirror(mirror_id)?;
        let entry = self.health.entry(mirror_id.to_owned()).or_default();
        entry.consecutive_failures = 0;
        entry.cooldown_until_unix = None;
        entry.last_error = None;
        entry.total_successes = entry.total_successes.saturating_add(1);
        Ok(())
    }

    pub fn record_failure(
        &mut self,
        mirror_id: &str,
        now_unix: u64,
        detail: &str,
    ) -> Result<u64, CoreError> {
        self.ensure_known_mirror(mirror_id)?;
        let entry = self.health.entry(mirror_id.to_owned()).or_default();
        entry.consecutive_failures = entry.consecutive_failures.saturating_add(1);
        entry.total_failures = entry.total_failures.saturating_add(1);
        entry.last_error = Some(truncate_detail(detail));
        let cooldown = self
            .backoff
            .cooldown_for_failures(entry.consecutive_failures);
        entry.cooldown_until_unix = if cooldown > 0 {
            Some(now_unix.saturating_add(cooldown))
        } else {
            None
        };
        Ok(cooldown)
    }

    #[must_use]
    pub fn is_in_cooldown(&self, mirror_id: &str, now_unix: u64) -> bool {
        self.health
            .get(mirror_id)
            .and_then(|h| h.cooldown_until_unix)
            .is_some_and(|until| now_unix < until)
    }

    fn ensure_known_mirror(&self, mirror_id: &str) -> Result<(), CoreError> {
        if self.endpoints.iter().any(|ep| ep.id == mirror_id) {
            Ok(())
        } else {
            Err(CoreError::DownloadFailed(format!(
                "unknown mirror id '{mirror_id}'"
            )))
        }
    }
}

pub fn validate_mirror_id(id: &str) -> Result<(), CoreError> {
    let valid_len = (1..=MAX_MIRROR_ID_LEN).contains(&id.len());
    let valid_chars = id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
    let valid_edges = id.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
        && id.bytes().last().is_some_and(|b| b.is_ascii_alphanumeric());
    if valid_len && valid_chars && valid_edges {
        Ok(())
    } else {
        Err(CoreError::DownloadFailed(format!(
            "invalid mirror id '{id}'"
        )))
    }
}

pub fn validate_mirror_url(raw_url: &str, policy: MirrorUrlPolicy) -> Result<(), CoreError> {
    if raw_url.is_empty() || raw_url.len() > MAX_MIRROR_URL_LEN {
        return Err(CoreError::DownloadFailed(
            "mirror URL is empty or exceeds maximum length".to_owned(),
        ));
    }
    if raw_url
        .bytes()
        .any(|b| b.is_ascii_control() || b.is_ascii_whitespace())
    {
        return Err(CoreError::DownloadFailed(
            "mirror URL must not contain whitespace or control characters".to_owned(),
        ));
    }
    if raw_url.contains('#') || raw_url.contains('?') {
        return Err(CoreError::DownloadFailed(
            "mirror base URL must not contain query or fragment components".to_owned(),
        ));
    }

    let (is_https, remainder) = if let Some(rest) = raw_url.strip_prefix("https://") {
        (true, rest)
    } else if let Some(rest) = raw_url.strip_prefix("http://") {
        (false, rest)
    } else {
        return Err(CoreError::DownloadFailed(format!(
            "mirror URL must use https:// scheme: '{raw_url}'"
        )));
    };

    let authority = remainder.split('/').next().unwrap_or_default();
    if authority.is_empty() {
        return Err(CoreError::DownloadFailed(
            "mirror URL is missing host authority".to_owned(),
        ));
    }
    if authority.contains('@') {
        return Err(CoreError::DownloadFailed(
            "mirror URL must not embed credentials".to_owned(),
        ));
    }

    let host = extract_host(authority)?;
    if !is_https {
        let loopback_allowed =
            matches!(policy, MirrorUrlPolicy::AllowLoopbackHttpForTests) && is_loopback_host(host);
        if !loopback_allowed {
            return Err(CoreError::DownloadFailed(format!(
                "insecure http:// mirror URL rejected: '{raw_url}'"
            )));
        }
    }

    Ok(())
}

fn extract_host(authority: &str) -> Result<&str, CoreError> {
    if let Some(after_open) = authority.strip_prefix('[') {
        let Some((ipv6, rest)) = after_open.split_once(']') else {
            return Err(CoreError::DownloadFailed(
                "malformed IPv6 host in mirror URL".to_owned(),
            ));
        };
        if ipv6.is_empty() {
            return Err(CoreError::DownloadFailed(
                "empty IPv6 host in mirror URL".to_owned(),
            ));
        }
        if !rest.is_empty() {
            let port = rest.strip_prefix(':').ok_or_else(|| {
                CoreError::DownloadFailed("malformed port after IPv6 host".to_owned())
            })?;
            validate_port(port)?;
        }
        return Ok(ipv6);
    }

    if let Some((host, port)) = authority.rsplit_once(':') {
        if host.is_empty() || host.contains(':') {
            return Err(CoreError::DownloadFailed(
                "malformed host or port in mirror URL".to_owned(),
            ));
        }
        validate_port(port)?;
        return Ok(host);
    }

    if !is_valid_hostname(authority) {
        return Err(CoreError::DownloadFailed(format!(
            "invalid mirror host '{authority}'"
        )));
    }
    Ok(authority)
}

fn validate_port(raw_port: &str) -> Result<(), CoreError> {
    let parsed: u16 = raw_port
        .parse()
        .map_err(|_| CoreError::DownloadFailed(format!("invalid port '{raw_port}'")))?;
    if parsed == 0 {
        return Err(CoreError::DownloadFailed(
            "mirror URL port must be non-zero".to_owned(),
        ));
    }
    Ok(())
}

fn is_valid_hostname(host: &str) -> bool {
    !host.is_empty()
        && !host.starts_with('.')
        && !host.ends_with('.')
        && !host.contains("..")
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
}

fn is_loopback_host(host: &str) -> bool {
    host == "127.0.0.1" || host == "::1" || host.eq_ignore_ascii_case("localhost")
}

fn truncate_detail(detail: &str) -> String {
    let mut out = String::new();
    for ch in detail.chars().take(160) {
        if !ch.is_control() {
            out.push(ch);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_endpoints() -> Vec<MirrorEndpoint> {
        vec![
            MirrorEndpoint {
                id: "community-eu".to_owned(),
                kind: MirrorKind::Community,
                base_url: "https://mirror.example.org/aether".to_owned(),
                priority: 30,
                enabled: true,
            },
            MirrorEndpoint {
                id: "github-primary".to_owned(),
                kind: MirrorKind::GitHubReleases,
                base_url: "https://github.com/org/repo/releases/download/v1".to_owned(),
                priority: 10,
                enabled: true,
            },
            MirrorEndpoint {
                id: "cloudflare-r2".to_owned(),
                kind: MirrorKind::CloudflareR2,
                base_url: "https://cdn.aether.example/themes".to_owned(),
                priority: 20,
                enabled: true,
            },
        ]
    }

    #[test]
    fn primary_healthy_mirror_is_selected_first() -> Result<(), CoreError> {
        let pool = MirrorPool::new(
            sample_endpoints(),
            MirrorUrlPolicy::ProductionHttpsOnly,
            MirrorBackoffPolicy::default(),
        )?;
        let selected = pool.select_next_mirror(1_000)?;
        assert_eq!(selected.id, "github-primary");
        let url = pool.resolve_asset_url(&selected.id, "evergreen.aether.tar.zst")?;
        assert_eq!(
            url,
            "https://github.com/org/repo/releases/download/v1/evergreen.aether.tar.zst"
        );
        Ok(())
    }

    #[test]
    fn fails_over_to_secondary_and_tertiary_then_recovers_after_cooldown() -> Result<(), CoreError>
    {
        let mut pool = MirrorPool::new(
            sample_endpoints(),
            MirrorUrlPolicy::ProductionHttpsOnly,
            MirrorBackoffPolicy {
                base_cooldown_secs: 30,
                max_cooldown_secs: 120,
                max_exponent: 4,
            },
        )?;

        let c1 = pool.record_failure("github-primary", 100, "HTTP 503")?;
        assert_eq!(c1, 30);
        assert_eq!(pool.select_next_mirror(110)?.id, "cloudflare-r2");

        let c2 = pool.record_failure("cloudflare-r2", 110, "timeout")?;
        assert_eq!(c2, 30);
        assert_eq!(pool.select_next_mirror(115)?.id, "community-eu");

        assert_eq!(pool.select_next_mirror(130)?.id, "github-primary");
        pool.record_success("github-primary")?;
        let c_reset = pool.record_failure("github-primary", 200, "transient")?;
        assert_eq!(c_reset, 30);
        let c_second = pool.record_failure("github-primary", 201, "transient-2")?;
        assert_eq!(c_second, 60);
        Ok(())
    }

    #[test]
    fn returns_error_when_all_mirrors_are_down() -> Result<(), CoreError> {
        let mut pool = MirrorPool::new(
            sample_endpoints(),
            MirrorUrlPolicy::ProductionHttpsOnly,
            MirrorBackoffPolicy::default(),
        )?;
        pool.record_failure("github-primary", 500, "502")?;
        pool.record_failure("cloudflare-r2", 500, "503")?;
        pool.record_failure("community-eu", 500, "504")?;
        let err = pool.select_next_mirror(505).err().map(|e| e.to_string());
        assert!(err.as_deref().is_some_and(|m| m.contains("all mirrors")));
        Ok(())
    }

    #[test]
    fn rejects_insecure_credentialed_and_malformed_urls() {
        let missing_host = ["https://", "/missing-host"].concat();
        let bad_urls = [
            "http://github.com/org/repo",
            "http://127.0.0.1:8080/themes",
            "https://user:pass@cdn.example.com/themes",
            "ftp://cdn.example.com/themes",
            "https://cdn.example.com/themes?token=abc",
            "https://cdn.example.com/themes#frag",
            missing_host.as_str(),
            "https://bad host/themes",
        ];
        for url in bad_urls {
            assert!(
                validate_mirror_url(url, MirrorUrlPolicy::ProductionHttpsOnly).is_err(),
                "expected rejection for {url}"
            );
        }
        assert!(
            validate_mirror_url(
                "http://127.0.0.1:8080/themes",
                MirrorUrlPolicy::AllowLoopbackHttpForTests
            )
            .is_ok()
        );
        assert!(
            validate_mirror_url(
                "http://[::1]:9000/themes",
                MirrorUrlPolicy::AllowLoopbackHttpForTests
            )
            .is_ok()
        );
        assert!(
            validate_mirror_url(
                "http://example.com/themes",
                MirrorUrlPolicy::AllowLoopbackHttpForTests
            )
            .is_err()
        );
    }
}
