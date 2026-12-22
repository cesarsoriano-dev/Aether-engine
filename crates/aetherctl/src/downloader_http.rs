use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aether_core::{
    ChunkPlan, ChunkSpec, CoreError, DEFAULT_CHUNK_SIZE_BYTES, DEFAULT_DOWNLOAD_CONCURRENCY,
    DEFAULT_DOWNLOAD_RETRIES, DownloadResumeState, DownloadedArchiveVerification,
    MAX_DOWNLOAD_CONCURRENCY, SignaturePolicy, TrustedPublicKey, VerifiedThemePackage,
    finalize_and_verify_downloaded_archive, meta_file_path, part_file_path, preallocate_part_file,
    resolve_trusted_public_key, retry_backoff_ms, write_chunk_at,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::process::Command;
use tokio::sync::Semaphore;

use crate::client::CliError;

const HTTP_IO_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_SIGNATURE_BYTES: u64 = 4096;
const USER_AGENT: &str = "AetherEngine/3.0";

#[derive(Debug, Clone)]
pub struct DownloadRequest {
    pub url: String,
    pub dest_path: PathBuf,
    pub max_bytes: u64,
    pub chunk_size: u64,
    pub concurrency: usize,
    pub max_retries: u32,
    pub expected_blake3: Option<String>,
    pub expected_sha256: Option<String>,
    pub signature_url: Option<String>,
    pub signature_path: Option<PathBuf>,
    pub pubkey_inline: Option<String>,
    pub pubkey_file: Option<PathBuf>,
    pub allow_unsigned: bool,
}

impl DownloadRequest {
    #[must_use]
    pub fn with_defaults(url: String, dest_path: PathBuf, max_bytes: u64) -> Self {
        Self {
            url,
            dest_path,
            max_bytes,
            chunk_size: DEFAULT_CHUNK_SIZE_BYTES,
            concurrency: DEFAULT_DOWNLOAD_CONCURRENCY,
            max_retries: DEFAULT_DOWNLOAD_RETRIES,
            expected_blake3: None,
            expected_sha256: None,
            signature_url: None,
            signature_path: None,
            pubkey_inline: None,
            pubkey_file: None,
            allow_unsigned: false,
        }
    }
}

pub struct DownloadOutcome {
    pub dest_path: PathBuf,
    pub bytes_len: u64,
    pub chunks_total: usize,
    pub chunks_reused: usize,
    pub used_range: bool,
    pub blake3_hex: String,
    pub sha256_hex: String,
    pub package: VerifiedThemePackage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RemoteProbe {
    content_length: Option<u64>,
    accepts_ranges: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedHttpUrl {
    host: String,
    port: u16,
    path_and_query: String,
}

struct HttpResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

pub fn is_remote_http_url(source: &str) -> bool {
    source.starts_with("http://") || source.starts_with("https://")
}

pub async fn download_and_verify_theme_archive(
    request: &DownloadRequest,
) -> Result<DownloadOutcome, CliError> {
    if !is_remote_http_url(&request.url) {
        return Err(CoreError::DownloadFailed(format!(
            "unsupported download URL scheme: '{}'",
            request.url
        ))
        .into());
    }

    let part_path = part_file_path(&request.dest_path);
    let meta_path = meta_file_path(&request.dest_path);

    let probe = probe_remote(&request.url).await?;
    let (chunks_total, chunks_reused, used_range) = if let Some(total_bytes) = probe.content_length
        && probe.accepts_ranges
    {
        let plan = ChunkPlan::build(total_bytes, request.chunk_size, request.max_bytes)?;
        let (reused, used_range) =
            download_chunked_resumable(request, &part_path, &meta_path, &plan).await?;
        (plan.chunks.len(), reused, used_range)
    } else {
        if let Some(total_bytes) = probe.content_length
            && total_bytes > request.max_bytes
        {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "remote archive size {total_bytes} exceeds quota of {} bytes",
                request.max_bytes
            ))
            .into());
        }
        download_single_stream(request, &part_path).await?;
        (1, 0, false)
    };

    let sig_bundle = resolve_signature_policy_inputs(request).await?;
    let policy = match &sig_bundle {
        Some((pubkey, sig_text)) => SignaturePolicy::RequireValid {
            public_key: pubkey,
            signature_text: sig_text,
        },
        None => SignaturePolicy::AllowUnsignedDev,
    };

    let verified = finalize_and_verify_downloaded_archive(&DownloadedArchiveVerification {
        part_path: &part_path,
        meta_path: &meta_path,
        final_path: &request.dest_path,
        expected_blake3: request.expected_blake3.as_deref(),
        expected_sha256: request.expected_sha256.as_deref(),
        signature_policy: policy,
    })?;

    Ok(DownloadOutcome {
        dest_path: request.dest_path.clone(),
        bytes_len: verified.bytes_len,
        chunks_total,
        chunks_reused,
        used_range,
        blake3_hex: verified.blake3_hex,
        sha256_hex: verified.sha256_hex,
        package: verified.package,
    })
}

async fn download_chunked_resumable(
    request: &DownloadRequest,
    part_path: &Path,
    meta_path: &Path,
    plan: &ChunkPlan,
) -> Result<(usize, bool), CliError> {
    let resume = DownloadResumeState::load_or_init(
        meta_path,
        part_path,
        &request.url,
        plan,
        request.expected_blake3.as_deref(),
    )?;
    let reused = resume.completed.len();
    preallocate_part_file(part_path, plan.total_bytes)?;
    let pending = resume.pending_chunks(plan);
    if pending.is_empty() {
        return Ok((reused, true));
    }

    let concurrency = request.concurrency.clamp(1, MAX_DOWNLOAD_CONCURRENCY);
    let semaphore = Arc::new(Semaphore::new(concurrency));
    let state_lock = Arc::new(Mutex::new(resume));
    let mut handles = Vec::with_capacity(pending.len());

    for spec in pending {
        let permit = semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|err| CoreError::DownloadFailed(format!("semaphore closed: {err}")))?;
        let url = request.url.clone();
        let part_buf = part_path.to_path_buf();
        let meta_buf = meta_path.to_path_buf();
        let max_bytes = request.max_bytes;
        let max_retries = request.max_retries;
        let shared_state = state_lock.clone();

        handles.push(tokio::spawn(async move {
            let _guard = permit;
            let fetched = fetch_chunk_with_retries(&url, &spec, max_bytes, max_retries).await?;
            match fetched {
                ChunkFetchResult::Partial(bytes) => {
                    write_chunk_at(&part_buf, spec.start, &bytes)?;
                    let mut guard = shared_state.lock().map_err(|_| {
                        CoreError::DownloadFailed("resume state mutex poisoned".to_owned())
                    })?;
                    guard.record_chunk(&spec, &bytes);
                    guard.save_atomic(&meta_buf)?;
                    Ok::<bool, CliError>(true)
                }
                ChunkFetchResult::FullFallback(full_bytes) => {
                    if (full_bytes.len() as u64) != plan_len_from_part(&part_buf, max_bytes)? {
                        preallocate_part_file(&part_buf, full_bytes.len() as u64)?;
                    }
                    write_chunk_at(&part_buf, 0, &full_bytes)?;
                    Ok::<bool, CliError>(false)
                }
            }
        }));
    }

    let mut used_range = true;
    for handle in handles {
        let chunk_used_range = handle
            .await
            .map_err(|err| CoreError::DownloadFailed(format!("download task panicked: {err}")))??;
        if !chunk_used_range {
            used_range = false;
        }
    }
    Ok((reused, used_range))
}

fn plan_len_from_part(part_path: &Path, max_bytes: u64) -> Result<u64, CoreError> {
    let meta = std::fs::metadata(part_path).map_err(|source| CoreError::Io {
        path: part_path.to_path_buf(),
        source,
    })?;
    if meta.len() > max_bytes {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "part file length {} exceeds quota {max_bytes}",
            meta.len()
        )));
    }
    Ok(meta.len())
}

enum ChunkFetchResult {
    Partial(Vec<u8>),
    FullFallback(Vec<u8>),
}

async fn fetch_chunk_with_retries(
    url: &str,
    spec: &ChunkSpec,
    max_bytes: u64,
    max_retries: u32,
) -> Result<ChunkFetchResult, CliError> {
    let mut last_err: Option<CliError> = None;
    let attempts = max_retries.saturating_add(1);
    for attempt in 0..attempts {
        match fetch_chunk_once(url, spec, max_bytes).await {
            Ok(result) => return Ok(result),
            Err(err) => {
                if matches!(err, CliError::Core(CoreError::UnsafeThemeArchive(_))) {
                    return Err(err);
                }
                last_err = Some(err);
                if attempt + 1 < attempts {
                    tokio::time::sleep(Duration::from_millis(retry_backoff_ms(attempt))).await;
                }
            }
        }
    }
    Err(last_err.unwrap_or_else(|| {
        CoreError::DownloadFailed(format!("chunk {} exhausted retries", spec.index)).into()
    }))
}

async fn fetch_chunk_once(
    url: &str,
    spec: &ChunkSpec,
    max_bytes: u64,
) -> Result<ChunkFetchResult, CliError> {
    if url.starts_with("http://") {
        let parsed = parse_http_url(url)?;
        let resp =
            http_request_native(&parsed, "GET", Some(&spec.range_header()), max_bytes).await?;
        if resp.status == 206 {
            let expected = spec.len() as usize;
            if resp.body.len() != expected {
                return Err(CoreError::DownloadFailed(format!(
                    "chunk {} returned {} bytes, expected {expected}",
                    spec.index,
                    resp.body.len()
                ))
                .into());
            }
            return Ok(ChunkFetchResult::Partial(resp.body));
        }
        if resp.status == 200 {
            return Ok(ChunkFetchResult::FullFallback(resp.body));
        }
        return Err(CoreError::DownloadFailed(format!(
            "unexpected HTTP status {} for chunk {}",
            resp.status, spec.index
        ))
        .into());
    }

    let bytes = curl_fetch_bytes(url, Some(spec), max_bytes).await?;
    let expected = spec.len() as usize;
    if bytes.len() == expected {
        Ok(ChunkFetchResult::Partial(bytes))
    } else if (bytes.len() as u64) <= max_bytes {
        Ok(ChunkFetchResult::FullFallback(bytes))
    } else {
        Err(CoreError::UnsafeThemeArchive(format!(
            "remote response {} exceeds quota of {max_bytes} bytes",
            bytes.len()
        ))
        .into())
    }
}

async fn download_single_stream(
    request: &DownloadRequest,
    part_path: &Path,
) -> Result<(), CliError> {
    let mut last_err: Option<CliError> = None;
    let attempts = request.max_retries.saturating_add(1);
    for attempt in 0..attempts {
        let fetched = if request.url.starts_with("http://") {
            let parsed = parse_http_url(&request.url)?;
            http_request_native(&parsed, "GET", None, request.max_bytes)
                .await
                .and_then(|resp| {
                    if resp.status == 200 {
                        Ok(resp.body)
                    } else {
                        Err(CoreError::DownloadFailed(format!(
                            "unexpected HTTP status {}",
                            resp.status
                        ))
                        .into())
                    }
                })
        } else {
            curl_fetch_bytes(&request.url, None, request.max_bytes).await
        };

        match fetched {
            Ok(bytes) => {
                preallocate_part_file(part_path, bytes.len() as u64)?;
                write_chunk_at(part_path, 0, &bytes)?;
                return Ok(());
            }
            Err(err) => {
                if matches!(err, CliError::Core(CoreError::UnsafeThemeArchive(_))) {
                    return Err(err);
                }
                last_err = Some(err);
                if attempt + 1 < attempts {
                    tokio::time::sleep(Duration::from_millis(retry_backoff_ms(attempt))).await;
                }
            }
        }
    }
    Err(last_err.unwrap_or_else(|| {
        CoreError::DownloadFailed("single-stream download exhausted retries".to_owned()).into()
    }))
}

async fn resolve_signature_policy_inputs(
    request: &DownloadRequest,
) -> Result<Option<(TrustedPublicKey, String)>, CliError> {
    if request.allow_unsigned {
        return Ok(None);
    }

    let pubkey = load_pubkey(
        request.pubkey_inline.as_deref(),
        request.pubkey_file.as_deref(),
    )?;
    let sig_text = if let Some(local_sig) = request.signature_path.as_deref() {
        std::fs::read_to_string(local_sig).map_err(|err| {
            CoreError::MissingSignature(format!("could not read '{}': {err}", local_sig.display()))
        })?
    } else {
        let sig_url = request
            .signature_url
            .clone()
            .unwrap_or_else(|| format!("{}.sig", request.url));
        let sig_bytes = fetch_small_text_asset(&sig_url, MAX_SIGNATURE_BYTES).await?;
        String::from_utf8(sig_bytes).map_err(|_| {
            CoreError::InvalidSignatureFormat("remote .sig file is not valid UTF-8".to_owned())
        })?
    };

    Ok(Some((pubkey, sig_text)))
}

fn load_pubkey(inline: Option<&str>, file: Option<&Path>) -> Result<TrustedPublicKey, CliError> {
    if let Some(raw) = inline {
        return Ok(TrustedPublicKey::parse_encoded(raw)?);
    }
    if let Some(path) = file {
        let content = std::fs::read_to_string(path).map_err(|source| CliError::Io {
            path: path.to_path_buf(),
            source,
        })?;
        return Ok(TrustedPublicKey::parse_encoded(&content)?);
    }
    Ok(resolve_trusted_public_key(None)?)
}

async fn fetch_small_text_asset(url: &str, max_bytes: u64) -> Result<Vec<u8>, CliError> {
    if url.starts_with("http://") {
        let parsed = parse_http_url(url)?;
        let resp = http_request_native(&parsed, "GET", None, max_bytes).await?;
        if resp.status == 200 {
            return Ok(resp.body);
        }
        return Err(CoreError::MissingSignature(format!(
            "HTTP {} fetching signature from '{url}'",
            resp.status
        ))
        .into());
    }
    curl_fetch_bytes(url, None, max_bytes).await
}

async fn probe_remote(url: &str) -> Result<RemoteProbe, CliError> {
    if url.starts_with("http://") {
        let parsed = parse_http_url(url)?;
        let resp = http_request_native(&parsed, "HEAD", None, 0).await?;
        if resp.status != 200 && resp.status != 206 {
            return Err(CoreError::DownloadFailed(format!(
                "HEAD request failed with HTTP {}",
                resp.status
            ))
            .into());
        }
        return Ok(parse_probe_headers(&resp.headers));
    }

    let output = Command::new("curl")
        .args([
            "-fsSIL",
            "--max-time",
            "15",
            "--user-agent",
            USER_AGENT,
            url,
        ])
        .stdin(Stdio::null())
        .output()
        .await
        .map_err(|err| CoreError::DownloadFailed(format!("failed spawning curl: {err}")))?;
    if !output.status.success() {
        return Err(CoreError::DownloadFailed(format!(
            "curl HEAD failed for '{url}': {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
        .into());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let headers = parse_raw_header_lines(&text);
    Ok(parse_probe_headers(&headers))
}

fn parse_probe_headers(headers: &[(String, String)]) -> RemoteProbe {
    let mut content_length = None;
    let mut accepts_ranges = false;
    for (name, value) in headers {
        if name.eq_ignore_ascii_case("content-length") {
            content_length = value.trim().parse::<u64>().ok();
        } else if name.eq_ignore_ascii_case("accept-ranges")
            && value.to_ascii_lowercase().contains("bytes")
        {
            accepts_ranges = true;
        }
    }
    RemoteProbe {
        content_length,
        accepts_ranges,
    }
}

fn parse_raw_header_lines(raw: &str) -> Vec<(String, String)> {
    let mut headers = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("HTTP/") {
            headers.clear();
            continue;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            headers.push((k.trim().to_owned(), v.trim().to_owned()));
        }
    }
    headers
}

fn parse_http_url(url: &str) -> Result<ParsedHttpUrl, CliError> {
    let Some(rest) = url.strip_prefix("http://") else {
        return Err(CoreError::DownloadFailed(format!("invalid http URL '{url}'")).into());
    };
    let (authority, path_and_query) = match rest.find('/') {
        Some(idx) => (&rest[..idx], rest[idx..].to_owned()),
        None => (rest, "/".to_owned()),
    };
    if authority.is_empty() {
        return Err(CoreError::DownloadFailed(format!("missing host in URL '{url}'")).into());
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.contains(']') => {
            let parsed_port = p
                .parse::<u16>()
                .map_err(|_| CoreError::DownloadFailed(format!("invalid port in URL '{url}'")))?;
            (h.to_owned(), parsed_port)
        }
        _ => (authority.to_owned(), 80u16),
    };
    Ok(ParsedHttpUrl {
        host,
        port,
        path_and_query,
    })
}

async fn http_request_native(
    parsed: &ParsedHttpUrl,
    method: &str,
    range_header: Option<&str>,
    max_body_bytes: u64,
) -> Result<HttpResponse, CliError> {
    let addr = format!("{}:{}", parsed.host, parsed.port);
    let mut stream = tokio::time::timeout(HTTP_IO_TIMEOUT, TcpStream::connect(&addr))
        .await
        .map_err(|_| CoreError::DownloadFailed(format!("connect timeout to {addr}")))?
        .map_err(|err| CoreError::DownloadFailed(format!("connect failed to {addr}: {err}")))?;

    let mut req = format!(
        "{method} {} HTTP/1.1\r\nHost: {}:{}\r\nUser-Agent: {USER_AGENT}\r\nConnection: close\r\n",
        parsed.path_and_query, parsed.host, parsed.port
    );
    if let Some(range) = range_header {
        req.push_str(&format!("Range: {range}\r\n"));
    }
    req.push_str("\r\n");

    tokio::time::timeout(HTTP_IO_TIMEOUT, stream.write_all(req.as_bytes()))
        .await
        .map_err(|_| CoreError::DownloadFailed("HTTP request write timeout".to_owned()))?
        .map_err(|err| CoreError::DownloadFailed(format!("HTTP write error: {err}")))?;

    let cap = max_body_bytes.saturating_add(64 * 1024);
    let mut raw = Vec::new();
    let mut limited = stream.take(cap.saturating_add(1));
    tokio::time::timeout(HTTP_IO_TIMEOUT, limited.read_to_end(&mut raw))
        .await
        .map_err(|_| CoreError::DownloadFailed("HTTP response read timeout".to_owned()))?
        .map_err(|err| CoreError::DownloadFailed(format!("HTTP read error: {err}")))?;

    parse_http_response(&raw, method == "HEAD", max_body_bytes)
}

fn parse_http_response(
    raw: &[u8],
    is_head: bool,
    max_body_bytes: u64,
) -> Result<HttpResponse, CliError> {
    let Some(header_end) = find_header_end(raw) else {
        return Err(CoreError::DownloadFailed("malformed HTTP response headers".to_owned()).into());
    };
    let head_text = std::str::from_utf8(&raw[..header_end])
        .map_err(|_| CoreError::DownloadFailed("non-UTF-8 HTTP headers".to_owned()))?;
    let mut lines = head_text.lines();
    let status_line = lines
        .next()
        .ok_or_else(|| CoreError::DownloadFailed("empty HTTP response".to_owned()))?;
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse::<u16>().ok())
        .ok_or_else(|| CoreError::DownloadFailed(format!("invalid status line '{status_line}'")))?;

    let mut headers = Vec::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_owned(), v.trim().to_owned()));
        }
    }

    let body = if is_head {
        Vec::new()
    } else {
        let slice = &raw[header_end + 4..];
        if (slice.len() as u64) > max_body_bytes {
            return Err(CoreError::UnsafeThemeArchive(format!(
                "response body {} exceeds quota of {max_body_bytes} bytes",
                slice.len()
            ))
            .into());
        }
        slice.to_vec()
    };

    Ok(HttpResponse {
        status,
        headers,
        body,
    })
}

fn find_header_end(raw: &[u8]) -> Option<usize> {
    raw.windows(4).position(|win| win == b"\r\n\r\n")
}

async fn curl_fetch_bytes(
    url: &str,
    spec: Option<&ChunkSpec>,
    max_bytes: u64,
) -> Result<Vec<u8>, CliError> {
    let mut cmd = Command::new("curl");
    cmd.args([
        "-fsSL",
        "--max-time",
        "30",
        "--user-agent",
        USER_AGENT,
        "--max-filesize",
        &max_bytes.to_string(),
    ]);
    if let Some(chunk) = spec {
        cmd.arg("--range")
            .arg(format!("{}-{}", chunk.start, chunk.end_inclusive));
    }
    cmd.arg(url).stdin(Stdio::null());

    let output = cmd
        .output()
        .await
        .map_err(|err| CoreError::DownloadFailed(format!("failed spawning curl: {err}")))?;
    if !output.status.success() {
        return Err(CoreError::DownloadFailed(format!(
            "curl failed for '{url}': {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
        .into());
    }
    if (output.stdout.len() as u64) > max_bytes {
        return Err(CoreError::UnsafeThemeArchive(format!(
            "downloaded payload {} exceeds quota of {max_bytes} bytes",
            output.stdout.len()
        ))
        .into());
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use aether_core::{
        Ed25519SecretSeed, MIN_CHUNK_SIZE_BYTES, ThemeBundleEntry, blake3_bytes_hex,
        build_verified_theme_bundle,
    };
    use aether_protocol::ThemeManifest;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::{DownloadRequest, download_and_verify_theme_archive};
    use crate::client::CliError;

    static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

    struct TestTempDir {
        path: PathBuf,
    }

    impl TestTempDir {
        fn new() -> Result<Self, CliError> {
            let seq = TEMP_COUNTER.fetch_add(1, Ordering::SeqCst);
            let path = std::env::temp_dir()
                .join(format!("aetherctl-dl-test-{}-{seq}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).map_err(|source| CliError::Io {
                path: path.clone(),
                source,
            })?;
            Ok(Self { path })
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TestTempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    const SAMPLE_MANIFEST: &str = r#"{
        "schema_version": 2,
        "id": "evergreen",
        "name": "Evergreen",
        "author": "Aether Community",
        "version": "1.0.0",
        "mode": "dark",
        "color_strategy": "oklch_apca",
        "default_wallpaper": "wallpapers/cover.bin",
        "geometry": { "rounding": 16, "border_size": 2, "gaps_in": 6, "gaps_out": 12 },
        "physics": { "bezier": [0.05, 0.9, 0.1, 1.05], "duration_ms": 350 },
        "effects": { "blur_enabled": true, "blur_size": 8, "blur_passes": 3 }
    }"#;

    #[derive(Clone)]
    struct MockServerConfig {
        archive: Arc<Vec<u8>>,
        signature: Arc<Vec<u8>>,
        supports_range: bool,
        corrupt_second_chunk: bool,
        fail_second_chunk_once: Arc<AtomicBool>,
        advertised_length_override: Option<u64>,
        range_requests: Arc<AtomicUsize>,
    }

    async fn spawn_mock_http_server(cfg: MockServerConfig) -> Result<String, std::io::Error> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let server_cfg = cfg.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 4096];
                    let Ok(n) = socket.read(&mut buf).await else {
                        return;
                    };
                    if n == 0 {
                        return;
                    }
                    let req = String::from_utf8_lossy(&buf[..n]);
                    let first_line = req.lines().next().unwrap_or("");
                    let mut parts = first_line.split_whitespace();
                    let method = parts.next().unwrap_or("GET");
                    let path = parts.next().unwrap_or("/");

                    if path.ends_with(".sig") {
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            server_cfg.signature.len()
                        );
                        let _ = socket.write_all(resp.as_bytes()).await;
                        if method != "HEAD" {
                            let _ = socket.write_all(&server_cfg.signature).await;
                        }
                        return;
                    }

                    let total_len = server_cfg
                        .advertised_length_override
                        .unwrap_or(server_cfg.archive.len() as u64);

                    if method == "HEAD" {
                        let range_hdr = if server_cfg.supports_range {
                            "Accept-Ranges: bytes\r\n"
                        } else {
                            ""
                        };
                        let resp = format!(
                            "HTTP/1.1 200 OK\r\nContent-Length: {total_len}\r\n{range_hdr}Connection: close\r\n\r\n"
                        );
                        let _ = socket.write_all(resp.as_bytes()).await;
                        return;
                    }

                    let range_spec = req.lines().find_map(|line| {
                        let (k, v) = line.split_once(':')?;
                        if k.eq_ignore_ascii_case("range") {
                            v.trim().strip_prefix("bytes=").map(str::to_owned)
                        } else {
                            None
                        }
                    });

                    if server_cfg.supports_range
                        && let Some(spec) = range_spec
                        && let Some((start_s, end_s)) = spec.split_once('-')
                        && let (Ok(start), Ok(end)) =
                            (start_s.parse::<usize>(), end_s.parse::<usize>())
                        && start <= end
                        && end < server_cfg.archive.len()
                    {
                        server_cfg.range_requests.fetch_add(1, Ordering::SeqCst);
                        if start > 0 && server_cfg.fail_second_chunk_once.load(Ordering::SeqCst) {
                            let _ = socket
                                .write_all(b"HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                                .await;
                            return;
                        }

                        let mut slice = server_cfg.archive[start..=end].to_vec();
                        if start > 0 && server_cfg.corrupt_second_chunk && !slice.is_empty() {
                            slice[0] ^= 0xff;
                        }
                        let resp = format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {start}-{end}/{}\r\nConnection: close\r\n\r\n",
                            slice.len(),
                            server_cfg.archive.len()
                        );
                        let _ = socket.write_all(resp.as_bytes()).await;
                        let _ = socket.write_all(&slice).await;
                        return;
                    }

                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        server_cfg.archive.len()
                    );
                    let _ = socket.write_all(resp.as_bytes()).await;
                    let _ = socket.write_all(&server_cfg.archive).await;
                });
            }
        });
        Ok(format!("http://127.0.0.1:{}", addr.port()))
    }

    type SignedBundleTuple = (Vec<u8>, String, String, Vec<u8>, String);

    fn build_large_signed_bundle() -> Result<SignedBundleTuple, CliError> {
        let manifest = ThemeManifest::from_json_str(SAMPLE_MANIFEST)?;
        let mut payload = vec![0u8; 16 * 1024];
        let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
        for byte in &mut payload {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *byte = (state & 0xff) as u8;
        }
        let bundle = build_verified_theme_bundle(
            &manifest,
            &[ThemeBundleEntry {
                relative_path: "wallpapers/cover.bin".to_owned(),
                bytes: payload,
            }],
        )?;
        let seed = Ed25519SecretSeed::generate_from_os_random()?;
        let pubkey_hex = seed.public_key().to_hex();
        let sig_bytes = seed
            .sign_bytes(&bundle.archive_bytes)
            .to_sig_file_text()
            .into_bytes();
        let b3 = blake3_bytes_hex(&bundle.archive_bytes);
        Ok((
            bundle.archive_bytes,
            bundle.sha256_hex,
            b3,
            sig_bytes,
            pubkey_hex,
        ))
    }

    #[tokio::test]
    async fn parallel_range_download_verifies_blake3_sha256_and_ed25519() -> Result<(), CliError> {
        let (archive, sha, b3, sig, pubkey) = build_large_signed_bundle()?;
        let range_requests = Arc::new(AtomicUsize::new(0));
        let base_url = spawn_mock_http_server(MockServerConfig {
            archive: Arc::new(archive.clone()),
            signature: Arc::new(sig),
            supports_range: true,
            corrupt_second_chunk: false,
            fail_second_chunk_once: Arc::new(AtomicBool::new(false)),
            advertised_length_override: None,
            range_requests: range_requests.clone(),
        })
        .await
        .map_err(|source| CliError::Io {
            path: std::path::PathBuf::from("mock-server"),
            source,
        })?;

        let tmp = TestTempDir::new()?;
        let dest = tmp.path().join("evergreen.aether.tar.zst");
        let mut req = DownloadRequest::with_defaults(
            format!("{base_url}/evergreen.aether.tar.zst"),
            dest.clone(),
            50 * 1024 * 1024,
        );
        req.chunk_size = MIN_CHUNK_SIZE_BYTES;
        req.concurrency = 3;
        req.expected_blake3 = Some(b3.clone());
        req.expected_sha256 = Some(sha.clone());
        req.pubkey_inline = Some(pubkey);

        let outcome = download_and_verify_theme_archive(&req).await?;
        assert!(outcome.used_range);
        assert!(outcome.chunks_total >= 2);
        assert_eq!(outcome.chunks_reused, 0);
        assert_eq!(outcome.blake3_hex, b3);
        assert_eq!(outcome.sha256_hex, sha);
        assert_eq!(outcome.package.manifest.id.as_str(), "evergreen");
        assert!(dest.is_file());
        assert!(range_requests.load(Ordering::SeqCst) >= 2);
        Ok(())
    }

    #[tokio::test]
    async fn resumes_partial_download_reusing_verified_chunks() -> Result<(), CliError> {
        let (archive, sha, b3, sig, pubkey) = build_large_signed_bundle()?;
        let fail_flag = Arc::new(AtomicBool::new(true));
        let range_requests = Arc::new(AtomicUsize::new(0));
        let base_url = spawn_mock_http_server(MockServerConfig {
            archive: Arc::new(archive),
            signature: Arc::new(sig),
            supports_range: true,
            corrupt_second_chunk: false,
            fail_second_chunk_once: fail_flag.clone(),
            advertised_length_override: None,
            range_requests: range_requests.clone(),
        })
        .await
        .map_err(|source| CliError::Io {
            path: std::path::PathBuf::from("mock-server"),
            source,
        })?;

        let tmp = TestTempDir::new()?;
        let dest = tmp.path().join("evergreen.aether.tar.zst");
        let mut req = DownloadRequest::with_defaults(
            format!("{base_url}/evergreen.aether.tar.zst"),
            dest.clone(),
            50 * 1024 * 1024,
        );
        req.chunk_size = MIN_CHUNK_SIZE_BYTES;
        req.concurrency = 2;
        req.max_retries = 0;
        req.expected_blake3 = Some(b3);
        req.expected_sha256 = Some(sha);
        req.pubkey_inline = Some(pubkey);

        let first = download_and_verify_theme_archive(&req).await;
        assert!(first.is_err());
        assert!(!dest.exists());

        fail_flag.store(false, Ordering::SeqCst);
        let second = download_and_verify_theme_archive(&req).await?;
        assert!(second.chunks_reused >= 1);
        assert!(dest.is_file());
        Ok(())
    }

    #[tokio::test]
    async fn rejects_corrupted_chunk_fail_closed_before_promote() -> Result<(), CliError> {
        let (archive, sha, b3, sig, pubkey) = build_large_signed_bundle()?;
        let base_url = spawn_mock_http_server(MockServerConfig {
            archive: Arc::new(archive),
            signature: Arc::new(sig),
            supports_range: true,
            corrupt_second_chunk: true,
            fail_second_chunk_once: Arc::new(AtomicBool::new(false)),
            advertised_length_override: None,
            range_requests: Arc::new(AtomicUsize::new(0)),
        })
        .await
        .map_err(|source| CliError::Io {
            path: std::path::PathBuf::from("mock-server"),
            source,
        })?;

        let tmp = TestTempDir::new()?;
        let dest = tmp.path().join("evergreen.aether.tar.zst");
        let mut req = DownloadRequest::with_defaults(
            format!("{base_url}/evergreen.aether.tar.zst"),
            dest.clone(),
            50 * 1024 * 1024,
        );
        req.chunk_size = MIN_CHUNK_SIZE_BYTES;
        req.expected_blake3 = Some(b3);
        req.expected_sha256 = Some(sha);
        req.pubkey_inline = Some(pubkey);

        let err = download_and_verify_theme_archive(&req).await;
        assert!(matches!(
            err,
            Err(CliError::Core(
                aether_core::CoreError::Blake3Mismatch { .. }
            ))
        ));
        assert!(!dest.exists());
        Ok(())
    }

    #[tokio::test]
    async fn blocks_oversized_remote_response_and_supports_200_fallback() -> Result<(), CliError> {
        let (archive, sha, b3, sig, pubkey) = build_large_signed_bundle()?;
        let oversized_url = spawn_mock_http_server(MockServerConfig {
            archive: Arc::new(archive.clone()),
            signature: Arc::new(sig.clone()),
            supports_range: true,
            corrupt_second_chunk: false,
            fail_second_chunk_once: Arc::new(AtomicBool::new(false)),
            advertised_length_override: Some(80 * 1024 * 1024),
            range_requests: Arc::new(AtomicUsize::new(0)),
        })
        .await
        .map_err(|source| CliError::Io {
            path: std::path::PathBuf::from("mock-server"),
            source,
        })?;

        let tmp = TestTempDir::new()?;
        let oversized_req = DownloadRequest::with_defaults(
            format!("{oversized_url}/evergreen.aether.tar.zst"),
            tmp.path().join("too_big.aether.tar.zst"),
            50 * 1024 * 1024,
        );
        let oversized_res = download_and_verify_theme_archive(&oversized_req).await;
        assert!(matches!(
            oversized_res,
            Err(CliError::Core(aether_core::CoreError::UnsafeThemeArchive(
                _
            )))
        ));

        let fallback_url = spawn_mock_http_server(MockServerConfig {
            archive: Arc::new(archive),
            signature: Arc::new(sig),
            supports_range: false,
            corrupt_second_chunk: false,
            fail_second_chunk_once: Arc::new(AtomicBool::new(false)),
            advertised_length_override: None,
            range_requests: Arc::new(AtomicUsize::new(0)),
        })
        .await
        .map_err(|source| CliError::Io {
            path: std::path::PathBuf::from("mock-server"),
            source,
        })?;

        let fallback_dest = tmp.path().join("fallback.aether.tar.zst");
        let mut fallback_req = DownloadRequest::with_defaults(
            format!("{fallback_url}/evergreen.aether.tar.zst"),
            fallback_dest.clone(),
            50 * 1024 * 1024,
        );
        fallback_req.expected_blake3 = Some(b3);
        fallback_req.expected_sha256 = Some(sha);
        fallback_req.pubkey_inline = Some(pubkey);

        let fallback_outcome = download_and_verify_theme_archive(&fallback_req).await?;
        assert!(!fallback_outcome.used_range);
        assert!(fallback_dest.is_file());
        Ok(())
    }
}
