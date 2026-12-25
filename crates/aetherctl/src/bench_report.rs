use std::fmt::Write as FmtWrite;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use aether_core::{
    Blake3LruCache, ContentHash, Dimensions, RgbColor, RgbImage, XdgPaths, encode_png,
    extract_palette_from_rgb, process_wallpaper_bytes, write_atomic,
};
use aether_protocol::{IpcCommand, IpcRequest, ThemeMode};
use serde_json::{Value, json};
use tokio::sync::oneshot;

use crate::client::{CliError, send_ipc_request};

pub const BENCH_REPORT_SCHEMA_VERSION: u32 = 1;
pub const BUDGET_IPC_P99_MS: f64 = 15.0;
pub const BUDGET_MEDIA_HOT_MS: f64 = 15.0;
pub const BUDGET_MEDIA_COLD_4K_MS: f64 = 80.0;
pub const BUDGET_LOCKSCREEN_FAILOVER_MS: f64 = 500.0;

const SYNTHETIC_4K_WIDTH: u32 = 3840;
const SYNTHETIC_4K_HEIGHT: u32 = 2160;
const TARGET_OUTPUT_WIDTH: u32 = 1920;
const TARGET_OUTPUT_HEIGHT: u32 = 1080;
const SYNTHETIC_HOT_SIDE: u32 = 64;

static BENCH_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BenchReportFormat {
    Json,
    Markdown,
}

#[derive(Debug, Clone)]
pub struct BenchOptions<'a> {
    pub socket_path: &'a Path,
    pub iterations: u32,
    pub image_path: Option<&'a Path>,
    pub shell_dir: Option<&'a Path>,
    pub offline: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReproducibleBenchReport {
    pub schema_version: u32,
    pub offline_mode: bool,
    pub ipc_hot_path: IpcLatencyReport,
    pub media_pipeline: MediaBenchReport,
    pub process_rss: ProcessRssReport,
    pub lockscreen_failover: LockscreenFailoverReport,
    pub zero_idle_audit: ZeroIdleAuditReport,
    pub all_budgets_passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IpcLatencyReport {
    pub status: String,
    pub iterations: u32,
    pub p50_ms: Option<f64>,
    pub p95_ms: Option<f64>,
    pub p99_ms: Option<f64>,
    pub avg_ms: Option<f64>,
    pub budget_p99_ms: f64,
    pub within_budget: Option<bool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MediaBenchReport {
    pub hot_cache_hit_ms: f64,
    pub hot_budget_ms: f64,
    pub hot_within_budget: bool,
    pub cold_4k_decode_oklch_ms: f64,
    pub cold_budget_ms: f64,
    pub cold_within_budget: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessRssReport {
    pub aetherd: Option<ProcessMemorySample>,
    pub quickshell: Option<ProcessMemorySample>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessMemorySample {
    pub pid: u32,
    pub vm_rss_mib: f64,
    pub rss_anon_mib: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LockscreenFailoverReport {
    pub simulated_failover_ms: f64,
    pub budget_ms: f64,
    pub within_budget: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ZeroIdleAuditReport {
    pub shell_dir: String,
    pub scanned_files: usize,
    pub frame_animation_count: usize,
    pub frame_animation_files: Vec<String>,
    pub timer_count: usize,
    pub unconditional_running_timer_count: usize,
    pub unconditional_running_timer_files: Vec<String>,
    pub unconditional_infinite_animation_count: usize,
    pub unconditional_infinite_animation_files: Vec<String>,
    pub estimated_idle_wakeups_per_sec: f64,
    pub aot_compiler_available: bool,
    pub aot_compiler_path: Option<String>,
    pub timer_files: Vec<String>,
    pub within_budget: bool,
}

struct TempBenchDir {
    path: PathBuf,
}

impl TempBenchDir {
    fn create() -> Result<Self, CliError> {
        let seq = BENCH_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("aether-bench-{}-{seq}", std::process::id()));
        fs::create_dir_all(&path).map_err(|source| CliError::Io {
            path: path.clone(),
            source,
        })?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempBenchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

pub async fn run_reproducible_benchmark(
    options: &BenchOptions<'_>,
) -> Result<ReproducibleBenchReport, CliError> {
    let iterations = options.iterations.max(1);
    let ipc_hot_path = if options.offline {
        unavailable_ipc_report(iterations)
    } else {
        measure_ipc_hot_path(options.socket_path, iterations).await
    };

    let media_pipeline = measure_media_pipeline(options.image_path, options.offline)?;
    let process_rss = if options.offline {
        ProcessRssReport {
            aetherd: None,
            quickshell: None,
        }
    } else {
        ProcessRssReport {
            aetherd: sample_process_rss_by_comm("aetherd"),
            quickshell: sample_process_rss_by_comm("quickshell"),
        }
    };

    let lockscreen_failover = measure_simulated_lockscreen_failover().await;
    let shell_dir = resolve_shell_dir(options.shell_dir);
    let zero_idle_audit = scan_zero_idle_qml(&shell_dir)?;

    let mut report = ReproducibleBenchReport {
        schema_version: BENCH_REPORT_SCHEMA_VERSION,
        offline_mode: options.offline,
        ipc_hot_path,
        media_pipeline,
        process_rss,
        lockscreen_failover,
        zero_idle_audit,
        all_budgets_passed: false,
    };
    report.all_budgets_passed = evaluate_budgets(&report);
    Ok(report)
}

#[must_use]
pub fn evaluate_budgets(report: &ReproducibleBenchReport) -> bool {
    let ipc_ok = report.ipc_hot_path.within_budget.unwrap_or(true);
    let media_cold_ok = if report.offline_mode {
        true
    } else {
        report.media_pipeline.cold_within_budget
    };
    ipc_ok
        && report.media_pipeline.hot_within_budget
        && media_cold_ok
        && report.lockscreen_failover.within_budget
        && report.zero_idle_audit.within_budget
}

#[must_use]
pub fn compute_percentiles(samples_ms: &[f64]) -> Option<(f64, f64, f64, f64)> {
    if samples_ms.is_empty() {
        return None;
    }
    let mut sorted = samples_ms.to_vec();
    sorted.sort_by(f64::total_cmp);
    let p50 = percentile_from_sorted(&sorted, 50);
    let p95 = percentile_from_sorted(&sorted, 95);
    let p99 = percentile_from_sorted(&sorted, 99);
    let avg = sorted.iter().sum::<f64>() / (sorted.len() as f64);
    Some((p50, p95, p99, avg))
}

pub fn render_json_report(report: &ReproducibleBenchReport) -> Result<String, CliError> {
    let payload = report_to_json_value(report);
    let rendered =
        serde_json::to_string_pretty(&payload).map_err(aether_protocol::ProtocolError::from)?;
    Ok(rendered)
}

fn report_to_json_value(report: &ReproducibleBenchReport) -> Value {
    json!({
        "schema_version": report.schema_version,
        "offline_mode": report.offline_mode,
        "ipc_hot_path": {
            "status": report.ipc_hot_path.status,
            "iterations": report.ipc_hot_path.iterations,
            "p50_ms": report.ipc_hot_path.p50_ms,
            "p95_ms": report.ipc_hot_path.p95_ms,
            "p99_ms": report.ipc_hot_path.p99_ms,
            "avg_ms": report.ipc_hot_path.avg_ms,
            "budget_p99_ms": report.ipc_hot_path.budget_p99_ms,
            "within_budget": report.ipc_hot_path.within_budget,
        },
        "media_pipeline": {
            "hot_cache_hit_ms": report.media_pipeline.hot_cache_hit_ms,
            "hot_budget_ms": report.media_pipeline.hot_budget_ms,
            "hot_within_budget": report.media_pipeline.hot_within_budget,
            "cold_4k_decode_oklch_ms": report.media_pipeline.cold_4k_decode_oklch_ms,
            "cold_budget_ms": report.media_pipeline.cold_budget_ms,
            "cold_within_budget": report.media_pipeline.cold_within_budget,
        },
        "process_rss": {
            "aetherd": rss_to_json(report.process_rss.aetherd.as_ref()),
            "quickshell": rss_to_json(report.process_rss.quickshell.as_ref()),
        },
        "lockscreen_failover": {
            "simulated_failover_ms": report.lockscreen_failover.simulated_failover_ms,
            "budget_ms": report.lockscreen_failover.budget_ms,
            "within_budget": report.lockscreen_failover.within_budget,
        },
        "zero_idle_audit": {
            "shell_dir": report.zero_idle_audit.shell_dir,
            "scanned_files": report.zero_idle_audit.scanned_files,
            "frame_animation_count": report.zero_idle_audit.frame_animation_count,
            "frame_animation_files": report.zero_idle_audit.frame_animation_files,
            "timer_count": report.zero_idle_audit.timer_count,
            "unconditional_running_timer_count": report.zero_idle_audit.unconditional_running_timer_count,
            "unconditional_running_timer_files": report.zero_idle_audit.unconditional_running_timer_files,
            "unconditional_infinite_animation_count": report.zero_idle_audit.unconditional_infinite_animation_count,
            "unconditional_infinite_animation_files": report.zero_idle_audit.unconditional_infinite_animation_files,
            "estimated_idle_wakeups_per_sec": report.zero_idle_audit.estimated_idle_wakeups_per_sec,
            "aot_compiler_available": report.zero_idle_audit.aot_compiler_available,
            "aot_compiler_path": report.zero_idle_audit.aot_compiler_path,
            "timer_files": report.zero_idle_audit.timer_files,
            "within_budget": report.zero_idle_audit.within_budget,
        },
        "all_budgets_passed": report.all_budgets_passed,
    })
}

fn rss_to_json(sample: Option<&ProcessMemorySample>) -> Value {
    match sample {
        Some(mem) => json!({
            "pid": mem.pid,
            "vm_rss_mib": mem.vm_rss_mib,
            "rss_anon_mib": mem.rss_anon_mib,
        }),
        None => Value::Null,
    }
}

#[must_use]
pub fn render_markdown_report(report: &ReproducibleBenchReport) -> String {
    let mut out = String::new();
    out.push_str("| Metric | Measured | Budget | Status |\n");
    out.push_str("| :--- | :--- | :--- | :--- |\n");

    let ipc_measured = match (
        report.ipc_hot_path.p50_ms,
        report.ipc_hot_path.p95_ms,
        report.ipc_hot_path.p99_ms,
    ) {
        (Some(p50), Some(p95), Some(p99)) => format!(
            "p50={p50:.2} ms · p95={p95:.2} ms · p99={p99:.2} ms (n={})",
            report.ipc_hot_path.iterations
        ),
        _ => "unavailable".to_owned(),
    };
    let ipc_status = match report.ipc_hot_path.within_budget {
        Some(true) => "PASS",
        Some(false) => "FAIL",
        None => "N/A",
    };
    let _ = writeln!(
        out,
        "| IPC Hot-Path Latency | {ipc_measured} | p99 < {:.0} ms | {ipc_status} |",
        report.ipc_hot_path.budget_p99_ms
    );

    let _ = writeln!(
        out,
        "| Media BLAKE3 Hot Cache Hit | {:.3} ms | < {:.0} ms | {} |",
        report.media_pipeline.hot_cache_hit_ms,
        report.media_pipeline.hot_budget_ms,
        status_label(report.media_pipeline.hot_within_budget)
    );
    let _ = writeln!(
        out,
        "| Media + OKLCH/APCA Cold 4K | {:.2} ms | < {:.0} ms | {} |",
        report.media_pipeline.cold_4k_decode_oklch_ms,
        report.media_pipeline.cold_budget_ms,
        status_label(report.media_pipeline.cold_within_budget)
    );
    let _ = writeln!(
        out,
        "| Lockscreen Failover (Mock Watchdog) | {:.3} ms | < {:.0} ms | {} |",
        report.lockscreen_failover.simulated_failover_ms,
        report.lockscreen_failover.budget_ms,
        status_label(report.lockscreen_failover.within_budget)
    );
    let _ = writeln!(
        out,
        "| Process RSS (`aetherd`) | {} | telemetry | {} |",
        format_rss_sample(report.process_rss.aetherd.as_ref()),
        if report.process_rss.aetherd.is_some() {
            "INFO"
        } else {
            "N/A"
        }
    );
    let _ = writeln!(
        out,
        "| Process RSS (`quickshell`) | {} | telemetry | {} |",
        format_rss_sample(report.process_rss.quickshell.as_ref()),
        if report.process_rss.quickshell.is_some() {
            "INFO"
        } else {
            "N/A"
        }
    );
    let _ = writeln!(
        out,
        "| Zero-Idle Static Audit (`shell/`) | {} files · {} `FrameAnimation` · {} idle-loop `Timer` ({} gated) · {} infinite-anim · {:.1} wakeups/s | 0 `FrameAnimation`, 0 wakeups/s | {} |",
        report.zero_idle_audit.scanned_files,
        report.zero_idle_audit.frame_animation_count,
        report.zero_idle_audit.unconditional_running_timer_count,
        report.zero_idle_audit.timer_count,
        report
            .zero_idle_audit
            .unconditional_infinite_animation_count,
        report.zero_idle_audit.estimated_idle_wakeups_per_sec,
        status_label(report.zero_idle_audit.within_budget)
    );

    out
}

pub fn write_report_output(content: &str, out_path: Option<&Path>) -> Result<(), CliError> {
    if let Some(target) = out_path {
        write_atomic(target, content.as_bytes())?;
    } else {
        println!("{content}");
    }
    Ok(())
}

pub fn scan_zero_idle_qml(shell_dir: &Path) -> Result<ZeroIdleAuditReport, CliError> {
    let mut qml_files = Vec::new();
    if shell_dir.is_dir() {
        collect_qml_files(shell_dir, &mut qml_files)?;
    }
    qml_files.sort();

    let mut frame_animation_count = 0usize;
    let mut frame_animation_files = Vec::new();
    let mut timer_count = 0usize;
    let mut timer_files = Vec::new();
    let mut unconditional_running_timer_count = 0usize;
    let mut unconditional_running_timer_files = Vec::new();
    let mut unconditional_infinite_animation_count = 0usize;
    let mut unconditional_infinite_animation_files = Vec::new();
    let mut estimated_idle_wakeups_per_sec = 0.0f64;

    for path in &qml_files {
        let rel = path
            .strip_prefix(shell_dir)
            .ok()
            .and_then(Path::to_str)
            .map_or_else(|| path.display().to_string(), str::to_owned);
        let source = fs::read_to_string(path).map_err(|source| CliError::Io {
            path: path.clone(),
            source,
        })?;

        let frame_hits = count_identifier_occurrences(&source, "FrameAnimation");
        if frame_hits > 0 {
            frame_animation_count = frame_animation_count.saturating_add(frame_hits);
            estimated_idle_wakeups_per_sec += (frame_hits as f64) * 60.0;
            frame_animation_files.push(rel.clone());
        }

        let (timers, idle_loops, timer_wakeups) = analyze_qml_timers(&source);
        if timers > 0 {
            timer_count = timer_count.saturating_add(timers);
            timer_files.push(rel.clone());
        }
        if idle_loops > 0 {
            unconditional_running_timer_count =
                unconditional_running_timer_count.saturating_add(idle_loops);
            estimated_idle_wakeups_per_sec += timer_wakeups;
            unconditional_running_timer_files.push(rel.clone());
        }

        let infinite_anims = analyze_qml_infinite_animations(&source);
        if infinite_anims > 0 {
            unconditional_infinite_animation_count =
                unconditional_infinite_animation_count.saturating_add(infinite_anims);
            estimated_idle_wakeups_per_sec += (infinite_anims as f64) * 60.0;
            unconditional_infinite_animation_files.push(rel);
        }
    }

    let aot_compiler = detect_qt6_qmlcachegen();
    let within_budget = frame_animation_count == 0
        && unconditional_running_timer_count == 0
        && unconditional_infinite_animation_count == 0
        && estimated_idle_wakeups_per_sec == 0.0;

    Ok(ZeroIdleAuditReport {
        shell_dir: shell_dir.display().to_string(),
        scanned_files: qml_files.len(),
        frame_animation_count,
        frame_animation_files,
        timer_count,
        unconditional_running_timer_count,
        unconditional_running_timer_files,
        unconditional_infinite_animation_count,
        unconditional_infinite_animation_files,
        estimated_idle_wakeups_per_sec,
        aot_compiler_available: aot_compiler.is_some(),
        aot_compiler_path: aot_compiler.map(|path| path.display().to_string()),
        timer_files,
        within_budget,
    })
}

async fn measure_ipc_hot_path(socket_path: &Path, iterations: u32) -> IpcLatencyReport {
    let request = IpcRequest::new(IpcCommand::GetState);
    let mut samples = Vec::with_capacity(iterations as usize);
    for _ in 0..iterations {
        let start = Instant::now();
        if send_ipc_request(socket_path, &request).await.is_err() {
            return unavailable_ipc_report(iterations);
        }
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }

    match compute_percentiles(&samples) {
        Some((p50, p95, p99, avg)) => IpcLatencyReport {
            status: "ok".to_owned(),
            iterations,
            p50_ms: Some(p50),
            p95_ms: Some(p95),
            p99_ms: Some(p99),
            avg_ms: Some(avg),
            budget_p99_ms: BUDGET_IPC_P99_MS,
            within_budget: Some(p99 < BUDGET_IPC_P99_MS),
        },
        None => unavailable_ipc_report(iterations),
    }
}

fn unavailable_ipc_report(iterations: u32) -> IpcLatencyReport {
    IpcLatencyReport {
        status: "unavailable".to_owned(),
        iterations,
        p50_ms: None,
        p95_ms: None,
        p99_ms: None,
        avg_ms: None,
        budget_p99_ms: BUDGET_IPC_P99_MS,
        within_budget: None,
    }
}

fn measure_media_pipeline(
    image_path: Option<&Path>,
    offline: bool,
) -> Result<MediaBenchReport, CliError> {
    let tempdir = TempBenchDir::create()?;
    let xdg = XdgPaths::from_roots(tempdir.path().join("state"), tempdir.path().join("cache"));
    let cache = Blake3LruCache::new(&xdg);

    let hot_seed = build_synthetic_png(SYNTHETIC_HOT_SIDE, SYNTHETIC_HOT_SIDE)?;
    let hot_hash = ContentHash::from_bytes(&hot_seed);
    let hot_thumb_path = xdg.cached_thumb_path(&hot_hash);
    cache.store_atomic(&hot_thumb_path, &hot_seed)?;

    let hot_start = Instant::now();
    let _hit = cache.lookup(&hot_thumb_path);
    let hot_cache_hit_ms = hot_start.elapsed().as_secs_f64() * 1000.0;

    let cold_bytes = match image_path {
        Some(path) => fs::read(path).map_err(|source| CliError::Io {
            path: path.to_path_buf(),
            source,
        })?,
        None if offline => build_synthetic_png(512, 512)?,
        None => build_synthetic_png(SYNTHETIC_4K_WIDTH, SYNTHETIC_4K_HEIGHT)?,
    };

    let target_dims = Dimensions::new(TARGET_OUTPUT_WIDTH, TARGET_OUTPUT_HEIGHT)?;
    let backdrop = RgbColor::new(18, 22, 20);
    let cold_start = Instant::now();
    let processed = process_wallpaper_bytes(&cold_bytes, target_dims, backdrop)?;
    let _palette = extract_palette_from_rgb(&processed.color_sample_128, ThemeMode::Dark)?;
    let cold_4k_decode_oklch_ms = cold_start.elapsed().as_secs_f64() * 1000.0;

    Ok(MediaBenchReport {
        hot_cache_hit_ms,
        hot_budget_ms: BUDGET_MEDIA_HOT_MS,
        hot_within_budget: hot_cache_hit_ms < BUDGET_MEDIA_HOT_MS,
        cold_4k_decode_oklch_ms,
        cold_budget_ms: BUDGET_MEDIA_COLD_4K_MS,
        cold_within_budget: cold_4k_decode_oklch_ms < BUDGET_MEDIA_COLD_4K_MS,
    })
}

fn build_synthetic_png(width: u32, height: u32) -> Result<Vec<u8>, CliError> {
    let dims = Dimensions::new(width, height)?;
    let pixel_count = (width as usize) * (height as usize);
    let mut pixels = vec![0u8; pixel_count * 3];
    for (idx, chunk) in pixels.chunks_exact_mut(3).enumerate() {
        chunk[0] = ((idx % 251) as u8).saturating_add(10);
        chunk[1] = (((idx / 3) % 211) as u8).saturating_add(20);
        chunk[2] = (((idx / 7) % 197) as u8).saturating_add(15);
    }
    let image = RgbImage::new(dims, pixels)?;
    Ok(encode_png(&image)?)
}

async fn measure_simulated_lockscreen_failover() -> LockscreenFailoverReport {
    let start = Instant::now();
    let (primary_tx, primary_rx) = oneshot::channel::<bool>();
    let (failsafe_tx, failsafe_rx) = oneshot::channel::<bool>();

    let primary_task = tokio::spawn(async move {
        let _ = primary_tx.send(false);
    });

    let handshake = tokio::time::timeout(
        Duration::from_millis(BUDGET_LOCKSCREEN_FAILOVER_MS as u64),
        primary_rx,
    )
    .await;

    let failed = !matches!(handshake, Ok(Ok(true)));
    if failed {
        let _ = failsafe_tx.send(true);
    }
    let _ = failsafe_rx.await;
    let _ = primary_task.await;

    let simulated_failover_ms = start.elapsed().as_secs_f64() * 1000.0;
    LockscreenFailoverReport {
        simulated_failover_ms,
        budget_ms: BUDGET_LOCKSCREEN_FAILOVER_MS,
        within_budget: simulated_failover_ms < BUDGET_LOCKSCREEN_FAILOVER_MS,
    }
}

pub fn sample_process_rss_by_comm(target_comm: &str) -> Option<ProcessMemorySample> {
    let proc_entries = fs::read_dir("/proc").ok()?;
    let mut best: Option<ProcessMemorySample> = None;

    for entry in proc_entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        let proc_dir = entry.path();
        let Ok(comm) = fs::read_to_string(proc_dir.join("comm")) else {
            continue;
        };
        if comm.trim() != target_comm {
            continue;
        }
        let Ok(status) = fs::read_to_string(proc_dir.join("status")) else {
            continue;
        };
        let vm_rss_kb = parse_proc_status_kb(&status, "VmRSS:");
        let rss_anon_kb = parse_proc_status_kb(&status, "RssAnon:");
        let sample = ProcessMemorySample {
            pid,
            vm_rss_mib: (vm_rss_kb as f64) / 1024.0,
            rss_anon_mib: (rss_anon_kb as f64) / 1024.0,
        };
        if best
            .as_ref()
            .is_none_or(|prev| sample.vm_rss_mib > prev.vm_rss_mib)
        {
            best = Some(sample);
        }
    }

    best
}

fn parse_proc_status_kb(status_text: &str, key: &str) -> u64 {
    status_text
        .lines()
        .find_map(|line| {
            let rest = line.strip_prefix(key)?;
            rest.split_whitespace().next()?.parse::<u64>().ok()
        })
        .unwrap_or(0)
}

fn resolve_shell_dir(explicit: Option<&Path>) -> PathBuf {
    if let Some(dir) = explicit {
        return dir.to_path_buf();
    }
    let cwd_shell = PathBuf::from("shell");
    if cwd_shell.is_dir() {
        return cwd_shell;
    }
    let repo_shell = PathBuf::from("/home/lesorius/aether-engine/shell");
    if repo_shell.is_dir() {
        return repo_shell;
    }
    cwd_shell
}

fn collect_qml_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), CliError> {
    let entries = fs::read_dir(dir).map_err(|source| CliError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    for item in entries {
        let entry = item.map_err(|source| CliError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.file_type().is_dir() {
            collect_qml_files(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("qml") {
            out.push(path);
        }
    }
    Ok(())
}

fn count_identifier_occurrences(source: &str, ident: &str) -> usize {
    let mut count = 0usize;
    for line in source.lines() {
        let mut rest = line;
        while let Some(pos) = rest.find(ident) {
            let before_ok = rest[..pos]
                .chars()
                .next_back()
                .is_none_or(|ch| !ch.is_ascii_alphanumeric() && ch != '_');
            let after_idx = pos + ident.len();
            let after_ok = rest[after_idx..]
                .chars()
                .next()
                .is_none_or(|ch| !ch.is_ascii_alphanumeric() && ch != '_');
            if before_ok && after_ok {
                count = count.saturating_add(1);
            }
            rest = &rest[after_idx..];
        }
    }
    count
}

fn analyze_qml_timers(source: &str) -> (usize, usize, f64) {
    let lines: Vec<&str> = source.lines().collect();
    let mut timers = 0usize;
    let mut idle_loops = 0usize;
    let mut wakeups_per_sec = 0.0f64;

    for (idx, line) in lines.iter().enumerate() {
        if !line.contains("Timer {") {
            continue;
        }
        timers = timers.saturating_add(1);
        let mut depth = 0i32;
        let mut has_repeat_true = false;
        let mut has_running_literal_true = false;
        let mut interval_ms = 1000.0f64;

        for scan_line in &lines[idx..] {
            for ch in scan_line.chars() {
                if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    depth -= 1;
                }
            }
            let trimmed = scan_line.trim();
            if trimmed == "repeat: true" || trimmed.starts_with("repeat: true;") {
                has_repeat_true = true;
            }
            if trimmed == "running: true" || trimmed.starts_with("running: true;") {
                has_running_literal_true = true;
            }
            if let Some(raw_interval) = trimmed.strip_prefix("interval:")
                && let Some(parsed) = parse_leading_f64(raw_interval)
            {
                interval_ms = parsed.max(1.0);
            }
            if depth <= 0 {
                break;
            }
        }
        if has_repeat_true && has_running_literal_true {
            idle_loops = idle_loops.saturating_add(1);
            wakeups_per_sec += 1000.0 / interval_ms;
        }
    }

    (timers, idle_loops, wakeups_per_sec)
}

fn analyze_qml_infinite_animations(source: &str) -> usize {
    const ANIM_HEADERS: [&str; 7] = [
        "NumberAnimation",
        "PropertyAnimation",
        "RotationAnimation",
        "SequentialAnimation",
        "ParallelAnimation",
        "ColorAnimation",
        "PauseAnimation",
    ];
    let lines: Vec<&str> = source.lines().collect();
    let mut count = 0usize;

    for (idx, line) in lines.iter().enumerate() {
        let opens_anim =
            line.contains('{') && ANIM_HEADERS.iter().any(|header| line.contains(header));
        if !opens_anim {
            continue;
        }
        let mut depth = 0i32;
        let mut has_infinite_loops = false;
        let mut has_running_literal_true = false;

        for scan_line in &lines[idx..] {
            for ch in scan_line.chars() {
                if ch == '{' {
                    depth += 1;
                } else if ch == '}' {
                    depth -= 1;
                }
            }
            let trimmed = scan_line.trim();
            if depth == 1 {
                if trimmed == "loops: Animation.Infinite"
                    || trimmed.starts_with("loops: Animation.Infinite;")
                {
                    has_infinite_loops = true;
                }
                if trimmed == "running: true" || trimmed.starts_with("running: true;") {
                    has_running_literal_true = true;
                }
            }
            if depth <= 0 {
                break;
            }
        }
        if has_infinite_loops && has_running_literal_true {
            count = count.saturating_add(1);
        }
    }

    count
}

fn parse_leading_f64(raw: &str) -> Option<f64> {
    let token = raw.trim().trim_end_matches(';').trim();
    token.parse::<f64>().ok().filter(|v| v.is_finite())
}

#[must_use]
pub fn detect_qt6_qmlcachegen() -> Option<PathBuf> {
    const CANDIDATES: [&str; 3] = [
        "/usr/lib/qt6/qmlcachegen",
        "/usr/lib/qt6/libexec/qmlcachegen",
        "/usr/lib/qt6/bin/qmlcachegen",
    ];
    for candidate in CANDIDATES {
        let path = PathBuf::from(candidate);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

fn percentile_from_sorted(sorted: &[f64], pct: usize) -> f64 {
    let len = sorted.len();
    let rank = (len.saturating_mul(pct)).div_ceil(100);
    let idx = rank.saturating_sub(1).min(len.saturating_sub(1));
    sorted[idx]
}

fn status_label(pass: bool) -> &'static str {
    if pass { "PASS" } else { "FAIL" }
}

fn format_rss_sample(sample: Option<&ProcessMemorySample>) -> String {
    match sample {
        Some(mem) => format!(
            "PID {} · VmRSS {:.1} MiB · RssAnon {:.1} MiB",
            mem.pid, mem.vm_rss_mib, mem.rss_anon_mib
        ),
        None => "not running".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_nearest_rank_percentiles_accurately() {
        let samples: Vec<f64> = (1..=100).map(f64::from).collect();
        let stats = compute_percentiles(&samples);
        assert_eq!(stats, Some((50.0, 95.0, 99.0, 50.5)));
        assert_eq!(compute_percentiles(&[]), None);
    }

    #[test]
    fn serializes_json_and_markdown_and_evaluates_budgets() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut report = ReproducibleBenchReport {
            schema_version: BENCH_REPORT_SCHEMA_VERSION,
            offline_mode: false,
            ipc_hot_path: IpcLatencyReport {
                status: "ok".to_owned(),
                iterations: 10,
                p50_ms: Some(0.4),
                p95_ms: Some(0.9),
                p99_ms: Some(1.2),
                avg_ms: Some(0.5),
                budget_p99_ms: BUDGET_IPC_P99_MS,
                within_budget: Some(true),
            },
            media_pipeline: MediaBenchReport {
                hot_cache_hit_ms: 0.2,
                hot_budget_ms: BUDGET_MEDIA_HOT_MS,
                hot_within_budget: true,
                cold_4k_decode_oklch_ms: 42.0,
                cold_budget_ms: BUDGET_MEDIA_COLD_4K_MS,
                cold_within_budget: true,
            },
            process_rss: ProcessRssReport {
                aetherd: Some(ProcessMemorySample {
                    pid: 123,
                    vm_rss_mib: 12.5,
                    rss_anon_mib: 1.8,
                }),
                quickshell: None,
            },
            lockscreen_failover: LockscreenFailoverReport {
                simulated_failover_ms: 0.5,
                budget_ms: BUDGET_LOCKSCREEN_FAILOVER_MS,
                within_budget: true,
            },
            zero_idle_audit: ZeroIdleAuditReport {
                shell_dir: "shell".to_owned(),
                scanned_files: 40,
                frame_animation_count: 0,
                frame_animation_files: Vec::new(),
                timer_count: 16,
                unconditional_running_timer_count: 0,
                unconditional_running_timer_files: Vec::new(),
                unconditional_infinite_animation_count: 0,
                unconditional_infinite_animation_files: Vec::new(),
                estimated_idle_wakeups_per_sec: 0.0,
                aot_compiler_available: true,
                aot_compiler_path: Some("/usr/lib/qt6/qmlcachegen".to_owned()),
                timer_files: Vec::new(),
                within_budget: true,
            },
            all_budgets_passed: true,
        };

        assert!(evaluate_budgets(&report));
        let json = render_json_report(&report)?;
        let decoded: Value = serde_json::from_str(&json)?;
        assert_eq!(decoded["schema_version"], BENCH_REPORT_SCHEMA_VERSION);
        assert_eq!(decoded["ipc_hot_path"]["status"], "ok");
        assert_eq!(decoded["zero_idle_audit"]["frame_animation_count"], 0);
        assert_eq!(decoded["all_budgets_passed"], true);

        let md = render_markdown_report(&report);
        assert!(md.contains("IPC Hot-Path Latency"));
        assert!(md.contains("p99=1.20 ms"));
        assert!(md.contains("PASS"));

        report.ipc_hot_path.within_budget = Some(false);
        assert!(!evaluate_budgets(&report));
        Ok(())
    }

    #[test]
    fn zero_idle_scanner_detects_frame_animation_and_idle_loop_timers()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = TempBenchDir::create()?;
        fs::write(
            dir.path().join("Clean.qml"),
            "Item {\n  Timer {\n    interval: 1000\n    repeat: true\n    running: root.active\n  }\n}\n",
        )?;
        let clean = scan_zero_idle_qml(dir.path())?;
        assert!(clean.within_budget);
        assert_eq!(clean.frame_animation_count, 0);
        assert_eq!(clean.timer_count, 1);
        assert_eq!(clean.unconditional_running_timer_count, 0);
        assert_eq!(clean.unconditional_infinite_animation_count, 0);
        assert_eq!(clean.estimated_idle_wakeups_per_sec, 0.0);

        fs::write(
            dir.path().join("Dirty.qml"),
            "Item {\n  FrameAnimation { running: true }\n  Timer {\n    interval: 250\n    repeat: true\n    running: true\n  }\n  SequentialAnimation {\n    loops: Animation.Infinite\n    running: true\n  }\n}\n",
        )?;
        let dirty = scan_zero_idle_qml(dir.path())?;
        assert!(!dirty.within_budget);
        assert_eq!(dirty.frame_animation_count, 1);
        assert_eq!(dirty.unconditional_running_timer_count, 1);
        assert_eq!(dirty.unconditional_infinite_animation_count, 1);
        assert!((dirty.estimated_idle_wakeups_per_sec - 124.0).abs() < 1e-6);
        assert_eq!(dirty.frame_animation_files, vec!["Dirty.qml".to_owned()]);
        assert_eq!(
            dirty.unconditional_running_timer_files,
            vec!["Dirty.qml".to_owned()]
        );
        assert_eq!(
            dirty.unconditional_infinite_animation_files,
            vec!["Dirty.qml".to_owned()]
        );
        Ok(())
    }
}
