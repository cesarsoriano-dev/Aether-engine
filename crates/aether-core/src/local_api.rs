use std::fmt;
use std::net::{IpAddr, SocketAddr};

use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

pub const DEFAULT_LOCAL_API_BIND: &str = "127.0.0.1";
pub const DEFAULT_LOCAL_API_PORT: u16 = 39_481;
pub const DEFAULT_LOCAL_API_MAX_BODY_BYTES: usize = 16 * 1024;
pub const MAX_LOCAL_API_BODY_BYTES: usize = 64 * 1024;
pub const DEFAULT_LOCAL_API_RATE_LIMIT_PER_MIN: u32 = 60;
pub const MIN_BEARER_TOKEN_LEN: usize = 32;
pub const MAX_BEARER_TOKEN_LEN: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LocalApiConfig {
    pub enabled: bool,
    pub bind_addr: String,
    pub port: u16,
    pub max_body_bytes: usize,
    pub max_requests_per_minute: u32,
}

impl Default for LocalApiConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            bind_addr: DEFAULT_LOCAL_API_BIND.to_owned(),
            port: DEFAULT_LOCAL_API_PORT,
            max_body_bytes: DEFAULT_LOCAL_API_MAX_BODY_BYTES,
            max_requests_per_minute: DEFAULT_LOCAL_API_RATE_LIMIT_PER_MIN,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalApiMethod {
    Get,
    Post,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalApiRoute {
    Status,
    Theme,
    WebSocket,
}

impl LocalApiRoute {
    #[must_use]
    pub const fn as_path(self) -> &'static str {
        match self {
            Self::Status => "/v1/status",
            Self::Theme => "/v1/theme",
            Self::WebSocket => "/v1/ws",
        }
    }

    #[must_use]
    pub fn parse_allowlisted(path: &str) -> Option<Self> {
        match path {
            "/v1/status" => Some(Self::Status),
            "/v1/theme" => Some(Self::Theme),
            "/v1/ws" => Some(Self::WebSocket),
            _ => None,
        }
    }

    #[must_use]
    pub const fn allows_method(self, method: LocalApiMethod) -> bool {
        match self {
            Self::Status | Self::WebSocket => matches!(method, LocalApiMethod::Get),
            Self::Theme => matches!(method, LocalApiMethod::Get | LocalApiMethod::Post),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LocalApiError {
    #[error("local API is disabled")]
    Disabled,
    #[error("non-loopback bind address rejected: '{0}'")]
    NonLoopbackBind(String),
    #[error("invalid bind port: {0}")]
    InvalidPort(u16),
    #[error("invalid bearer token: {0}")]
    InvalidToken(String),
    #[error("unauthorized bearer token")]
    Unauthorized,
    #[error("route not allowed: '{0}'")]
    RouteNotAllowed(String),
    #[error("method not allowed for route '{0}'")]
    MethodNotAllowed(&'static str),
    #[error("request body {actual} exceeds maximum {max} bytes")]
    PayloadTooLarge { actual: usize, max: usize },
    #[error("local API rate limit exceeded")]
    RateLimited,
}

#[derive(Clone)]
pub struct LocalApiBearerToken {
    secret: Zeroizing<String>,
}

impl fmt::Debug for LocalApiBearerToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LocalApiBearerToken([REDACTED])")
    }
}

impl LocalApiBearerToken {
    pub fn new(raw: String) -> Result<Self, LocalApiError> {
        let secret = Zeroizing::new(raw);
        let len = secret.len();
        if !(MIN_BEARER_TOKEN_LEN..=MAX_BEARER_TOKEN_LEN).contains(&len) {
            return Err(LocalApiError::InvalidToken(format!(
                "length {len} outside {MIN_BEARER_TOKEN_LEN}..={MAX_BEARER_TOKEN_LEN}"
            )));
        }
        let valid_chars = secret
            .bytes()
            .all(|b| b.is_ascii_graphic() && !b.is_ascii_whitespace());
        if !valid_chars {
            return Err(LocalApiError::InvalidToken(
                "token must contain printable non-whitespace ASCII".to_owned(),
            ));
        }
        Ok(Self { secret })
    }

    #[must_use]
    pub fn matches_constant_time(&self, candidate: &str) -> bool {
        constant_time_eq_bytes(self.secret.as_bytes(), candidate.as_bytes())
    }
}

#[must_use]
pub fn constant_time_eq_bytes(lhs: &[u8], rhs: &[u8]) -> bool {
    let max_len = lhs.len().max(rhs.len());
    let mut diff = lhs.len() ^ rhs.len();
    for idx in 0..max_len {
        let a = lhs.get(idx).copied().unwrap_or(0);
        let b = rhs.get(idx).copied().unwrap_or(0);
        diff |= usize::from(a ^ b);
    }
    diff == 0
}

pub fn validate_local_api_bind(bind_addr: &str, port: u16) -> Result<SocketAddr, LocalApiError> {
    if port == 0 {
        return Err(LocalApiError::InvalidPort(port));
    }
    let ip: IpAddr = bind_addr
        .trim()
        .parse()
        .map_err(|_| LocalApiError::NonLoopbackBind(bind_addr.to_owned()))?;
    if !ip.is_loopback() {
        return Err(LocalApiError::NonLoopbackBind(bind_addr.to_owned()));
    }
    Ok(SocketAddr::new(ip, port))
}

pub fn validate_local_api_config(config: &LocalApiConfig) -> Result<SocketAddr, LocalApiError> {
    if config.max_body_bytes == 0 || config.max_body_bytes > MAX_LOCAL_API_BODY_BYTES {
        return Err(LocalApiError::PayloadTooLarge {
            actual: config.max_body_bytes,
            max: MAX_LOCAL_API_BODY_BYTES,
        });
    }
    validate_local_api_bind(&config.bind_addr, config.port)
}

pub fn verify_bearer_header(
    expected: &LocalApiBearerToken,
    authorization_header: Option<&str>,
) -> Result<(), LocalApiError> {
    let raw = authorization_header.ok_or(LocalApiError::Unauthorized)?;
    let candidate = raw
        .strip_prefix("Bearer ")
        .ok_or(LocalApiError::Unauthorized)?;
    if expected.matches_constant_time(candidate) {
        Ok(())
    } else {
        Err(LocalApiError::Unauthorized)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalApiRateLimiter {
    window_minute: u64,
    count_in_window: u32,
}

impl LocalApiRateLimiter {
    pub fn check_and_record(
        &mut self,
        now_unix_secs: u64,
        max_per_minute: u32,
    ) -> Result<(), LocalApiError> {
        let minute = now_unix_secs / 60;
        if minute != self.window_minute {
            self.window_minute = minute;
            self.count_in_window = 0;
        }
        if max_per_minute == 0 || self.count_in_window >= max_per_minute {
            return Err(LocalApiError::RateLimited);
        }
        self.count_in_window = self.count_in_window.saturating_add(1);
        Ok(())
    }
}

pub struct LocalApiRequestMeta<'a> {
    pub method: LocalApiMethod,
    pub path: &'a str,
    pub authorization_header: Option<&'a str>,
    pub body_bytes: usize,
    pub now_unix_secs: u64,
}

pub fn authorize_local_api_request(
    config: &LocalApiConfig,
    token: &LocalApiBearerToken,
    limiter: &mut LocalApiRateLimiter,
    req: &LocalApiRequestMeta<'_>,
) -> Result<LocalApiRoute, LocalApiError> {
    if !config.enabled {
        return Err(LocalApiError::Disabled);
    }
    validate_local_api_config(config)?;
    verify_bearer_header(token, req.authorization_header)?;
    limiter.check_and_record(req.now_unix_secs, config.max_requests_per_minute)?;
    if req.body_bytes > config.max_body_bytes {
        return Err(LocalApiError::PayloadTooLarge {
            actual: req.body_bytes,
            max: config.max_body_bytes,
        });
    }
    let route = LocalApiRoute::parse_allowlisted(req.path)
        .ok_or_else(|| LocalApiError::RouteNotAllowed(req.path.to_owned()))?;
    if !route.allows_method(req.method) {
        return Err(LocalApiError::MethodNotAllowed(route.as_path()));
    }
    Ok(route)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_token_str() -> String {
        "aether_tok_0123456789abcdef0123456789".to_owned()
    }

    #[test]
    fn defaults_to_disabled_on_loopback() -> Result<(), LocalApiError> {
        let cfg = LocalApiConfig::default();
        assert!(!cfg.enabled);
        let addr = validate_local_api_config(&cfg)?;
        assert!(addr.ip().is_loopback());
        let deserialized: LocalApiConfig = serde_json::from_str("{}").unwrap_or_default();
        assert!(!deserialized.enabled);
        Ok(())
    }

    #[test]
    fn rejects_non_loopback_bind_addresses_and_accepts_v4_v6_loopback() {
        assert!(validate_local_api_bind("127.0.0.1", 8080).is_ok());
        assert!(validate_local_api_bind("::1", 8080).is_ok());
        assert!(matches!(
            validate_local_api_bind("0.0.0.0", 8080),
            Err(LocalApiError::NonLoopbackBind(_))
        ));
        assert!(matches!(
            validate_local_api_bind("::", 8080),
            Err(LocalApiError::NonLoopbackBind(_))
        ));
        assert!(matches!(
            validate_local_api_bind("192.168.1.50", 8080),
            Err(LocalApiError::NonLoopbackBind(_))
        ));
    }

    #[test]
    fn validates_token_strength_and_constant_time_comparison() -> Result<(), LocalApiError> {
        assert!(matches!(
            LocalApiBearerToken::new(String::new()),
            Err(LocalApiError::InvalidToken(_))
        ));
        assert!(matches!(
            LocalApiBearerToken::new("short-token".to_owned()),
            Err(LocalApiError::InvalidToken(_))
        ));

        let token = LocalApiBearerToken::new(sample_token_str())?;
        assert!(format!("{token:?}").contains("REDACTED"));
        assert!(
            verify_bearer_header(&token, Some(&format!("Bearer {}", sample_token_str()))).is_ok()
        );
        assert_eq!(
            verify_bearer_header(&token, Some("Bearer wrong_token_0123456789abcdef0123456")),
            Err(LocalApiError::Unauthorized)
        );
        Ok(())
    }

    #[test]
    fn enforces_route_allowlist_method_size_and_rate_limits() -> Result<(), LocalApiError> {
        let mut cfg = LocalApiConfig {
            enabled: true,
            max_requests_per_minute: 2,
            ..LocalApiConfig::default()
        };
        let token = LocalApiBearerToken::new(sample_token_str())?;
        let auth = format!("Bearer {}", sample_token_str());
        let mut limiter = LocalApiRateLimiter::default();

        let status = authorize_local_api_request(
            &cfg,
            &token,
            &mut limiter,
            &LocalApiRequestMeta {
                method: LocalApiMethod::Get,
                path: "/v1/status",
                authorization_header: Some(&auth),
                body_bytes: 0,
                now_unix_secs: 600,
            },
        )?;
        assert_eq!(status, LocalApiRoute::Status);

        let denied = authorize_local_api_request(
            &cfg,
            &token,
            &mut limiter,
            &LocalApiRequestMeta {
                method: LocalApiMethod::Post,
                path: "/v1/exec",
                authorization_header: Some(&auth),
                body_bytes: 0,
                now_unix_secs: 601,
            },
        );
        assert!(matches!(denied, Err(LocalApiError::RouteNotAllowed(_))));

        let rate_limited = authorize_local_api_request(
            &cfg,
            &token,
            &mut limiter,
            &LocalApiRequestMeta {
                method: LocalApiMethod::Get,
                path: "/v1/ws",
                authorization_header: Some(&auth),
                body_bytes: 0,
                now_unix_secs: 602,
            },
        );
        assert_eq!(rate_limited, Err(LocalApiError::RateLimited));

        cfg.enabled = false;
        let disabled = authorize_local_api_request(
            &cfg,
            &token,
            &mut limiter,
            &LocalApiRequestMeta {
                method: LocalApiMethod::Get,
                path: "/v1/status",
                authorization_header: Some(&auth),
                body_bytes: 0,
                now_unix_secs: 660,
            },
        );
        assert_eq!(disabled, Err(LocalApiError::Disabled));
        Ok(())
    }
}
