use std::fmt::Write as FmtWrite;

use serde_json::{Value, json};

use crate::bench_report::ReproducibleBenchReport;
use crate::client::CliError;

pub const COMPARE_SCHEMA_VERSION: u32 = 1;
const PROVENANCE_DISCLAIMER: &str = "Aether Engine rows are measured locally on this host; GNOME, KDE Plasma, and Waybar rows are static reference baselines for order-of-magnitude context only.";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricProvenance {
    MeasuredLocal,
    ReferenceBaseline,
}

impl MetricProvenance {
    #[must_use]
    pub const fn as_label(self) -> &'static str {
        match self {
            Self::MeasuredLocal => "measured_local",
            Self::ReferenceBaseline => "reference_baseline",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DesktopBenchmarkRow {
    pub desktop: String,
    pub provenance: MetricProvenance,
    pub rss_mib: Option<f64>,
    pub idle_wakeups_per_sec: f64,
    pub ipc_p99_ms: Option<f64>,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DesktopComparisonDelta {
    pub baseline_desktop: String,
    pub ram_ratio_vs_baseline: Option<f64>,
    pub ram_savings_percent: Option<f64>,
    pub wakeups_delta_vs_baseline: f64,
    pub ipc_ratio_vs_baseline: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComparativeBenchmarkReport {
    pub schema_version: u32,
    pub offline_mode: bool,
    pub provenance_disclaimer: String,
    pub aether_local: DesktopBenchmarkRow,
    pub reference_baselines: Vec<DesktopBenchmarkRow>,
    pub deltas: Vec<DesktopComparisonDelta>,
}

#[must_use]
pub fn safe_ratio(numerator: Option<f64>, denominator: Option<f64>) -> Option<f64> {
    let num = numerator?;
    let den = denominator?;
    if !num.is_finite() || !den.is_finite() || den <= 0.0 || num < 0.0 {
        return None;
    }
    Some(round3(num / den))
}

#[must_use]
pub fn safe_savings_percent(aether: Option<f64>, baseline: Option<f64>) -> Option<f64> {
    let ratio = safe_ratio(aether, baseline)?;
    Some(round2((1.0 - ratio) * 100.0))
}

#[must_use]
pub fn default_reference_baselines() -> Vec<DesktopBenchmarkRow> {
    vec![
        DesktopBenchmarkRow {
            desktop: "GNOME Shell".to_owned(),
            provenance: MetricProvenance::ReferenceBaseline,
            rss_mib: Some(420.0),
            idle_wakeups_per_sec: 12.0,
            ipc_p99_ms: Some(18.0),
            notes: "Published reference baseline (Wayland desktop shell + Mutter)".to_owned(),
        },
        DesktopBenchmarkRow {
            desktop: "KDE Plasma".to_owned(),
            provenance: MetricProvenance::ReferenceBaseline,
            rss_mib: Some(360.0),
            idle_wakeups_per_sec: 10.0,
            ipc_p99_ms: Some(15.0),
            notes: "Published reference baseline (plasmashell + KWin Wayland)".to_owned(),
        },
        DesktopBenchmarkRow {
            desktop: "Waybar".to_owned(),
            provenance: MetricProvenance::ReferenceBaseline,
            rss_mib: Some(38.0),
            idle_wakeups_per_sec: 2.0,
            ipc_p99_ms: Some(12.0),
            notes: "Published reference baseline (bar process only, excludes shell/lockscreen)"
                .to_owned(),
        },
    ]
}

#[must_use]
pub fn build_comparative_benchmark_report(
    report: &ReproducibleBenchReport,
) -> ComparativeBenchmarkReport {
    let total_rss_mib = match (
        report.process_rss.aetherd.as_ref(),
        report.process_rss.quickshell.as_ref(),
    ) {
        (Some(d), Some(q)) => Some(round2(d.vm_rss_mib + q.vm_rss_mib)),
        (Some(d), None) => Some(round2(d.vm_rss_mib)),
        (None, Some(q)) => Some(round2(q.vm_rss_mib)),
        (None, None) => None,
    };

    let notes = if report.offline_mode {
        "Local offline CI run (Zero-Idle static audit measured; live RSS/IPC unavailable)"
            .to_owned()
    } else {
        "Local host measurement (aetherd + quickshell live samples)".to_owned()
    };

    let aether_local = DesktopBenchmarkRow {
        desktop: "Aether Engine".to_owned(),
        provenance: MetricProvenance::MeasuredLocal,
        rss_mib: total_rss_mib,
        idle_wakeups_per_sec: report.zero_idle_audit.estimated_idle_wakeups_per_sec,
        ipc_p99_ms: report.ipc_hot_path.p99_ms,
        notes,
    };

    let reference_baselines = default_reference_baselines();
    let deltas = reference_baselines
        .iter()
        .map(|base| DesktopComparisonDelta {
            baseline_desktop: base.desktop.clone(),
            ram_ratio_vs_baseline: safe_ratio(aether_local.rss_mib, base.rss_mib),
            ram_savings_percent: safe_savings_percent(aether_local.rss_mib, base.rss_mib),
            wakeups_delta_vs_baseline: round2(
                aether_local.idle_wakeups_per_sec - base.idle_wakeups_per_sec,
            ),
            ipc_ratio_vs_baseline: safe_ratio(aether_local.ipc_p99_ms, base.ipc_p99_ms),
        })
        .collect();

    ComparativeBenchmarkReport {
        schema_version: COMPARE_SCHEMA_VERSION,
        offline_mode: report.offline_mode,
        provenance_disclaimer: PROVENANCE_DISCLAIMER.to_owned(),
        aether_local,
        reference_baselines,
        deltas,
    }
}

pub fn render_comparative_json(report: &ComparativeBenchmarkReport) -> Result<String, CliError> {
    let payload = json!({
        "schema_version": report.schema_version,
        "offline_mode": report.offline_mode,
        "provenance_disclaimer": report.provenance_disclaimer,
        "aether_local": row_to_json(&report.aether_local),
        "reference_baselines": report
            .reference_baselines
            .iter()
            .map(row_to_json)
            .collect::<Vec<_>>(),
        "deltas": report
            .deltas
            .iter()
            .map(|d| {
                json!({
                    "baseline_desktop": d.baseline_desktop,
                    "ram_ratio_vs_baseline": d.ram_ratio_vs_baseline,
                    "ram_savings_percent": d.ram_savings_percent,
                    "wakeups_delta_vs_baseline": d.wakeups_delta_vs_baseline,
                    "ipc_ratio_vs_baseline": d.ipc_ratio_vs_baseline,
                })
            })
            .collect::<Vec<_>>(),
    });
    serde_json::to_string_pretty(&payload)
        .map_err(|err| CliError::Protocol(aether_protocol::ProtocolError::from(err)))
}

fn row_to_json(row: &DesktopBenchmarkRow) -> Value {
    json!({
        "desktop": row.desktop,
        "provenance": row.provenance.as_label(),
        "rss_mib": row.rss_mib,
        "idle_wakeups_per_sec": row.idle_wakeups_per_sec,
        "ipc_p99_ms": row.ipc_p99_ms,
        "notes": row.notes,
    })
}

#[must_use]
pub fn render_comparative_markdown(report: &ComparativeBenchmarkReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# Aether Engine Comparative Benchmark");
    let _ = writeln!(out);
    let _ = writeln!(out, "> {}", report.provenance_disclaimer);
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "| Desktop | Provenance | RSS (MiB) | Idle Wakeups/s | IPC p99 (ms) | Notes |"
    );
    let _ = writeln!(out, "| --- | --- | ---: | ---: | ---: | --- |");
    write_md_row(&mut out, &report.aether_local);
    for row in &report.reference_baselines {
        write_md_row(&mut out, row);
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "## Ratios vs. Reference Baselines");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "| Baseline | RAM Ratio | RAM Savings | Wakeups Delta/s | IPC p99 Ratio |"
    );
    let _ = writeln!(out, "| --- | ---: | ---: | ---: | ---: |");
    for delta in &report.deltas {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {:+.2} | {} |",
            delta.baseline_desktop,
            fmt_opt(delta.ram_ratio_vs_baseline, "x"),
            fmt_opt(delta.ram_savings_percent, "%"),
            delta.wakeups_delta_vs_baseline,
            fmt_opt(delta.ipc_ratio_vs_baseline, "x"),
        );
    }
    out
}

fn write_md_row(out: &mut String, row: &DesktopBenchmarkRow) {
    let _ = writeln!(
        out,
        "| {} | `{}` | {} | {:.2} | {} | {} |",
        row.desktop,
        row.provenance.as_label(),
        fmt_opt(row.rss_mib, ""),
        row.idle_wakeups_per_sec,
        fmt_opt(row.ipc_p99_ms, ""),
        row.notes,
    );
}

fn fmt_opt(val: Option<f64>, suffix: &str) -> String {
    match val {
        Some(v) => format!("{v:.2}{suffix}"),
        None => "n/a".to_owned(),
    }
}

fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

fn round3(val: f64) -> f64 {
    (val * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use crate::bench_report::{
        IpcLatencyReport, LockscreenFailoverReport, MediaBenchReport, ProcessMemorySample,
        ProcessRssReport, ZeroIdleAuditReport,
    };

    use super::*;

    fn sample_bench_report(offline: bool) -> ReproducibleBenchReport {
        ReproducibleBenchReport {
            schema_version: 1,
            offline_mode: offline,
            ipc_hot_path: IpcLatencyReport {
                status: if offline { "unavailable" } else { "ok" }.to_owned(),
                iterations: 25,
                p50_ms: (!offline).then_some(1.1),
                p95_ms: (!offline).then_some(2.2),
                p99_ms: (!offline).then_some(3.0),
                avg_ms: (!offline).then_some(1.4),
                budget_p99_ms: 15.0,
                within_budget: (!offline).then_some(true),
            },
            media_pipeline: MediaBenchReport {
                hot_cache_hit_ms: 0.01,
                hot_budget_ms: 15.0,
                hot_within_budget: true,
                cold_4k_decode_oklch_ms: 12.0,
                cold_budget_ms: 80.0,
                cold_within_budget: true,
            },
            process_rss: ProcessRssReport {
                aetherd: (!offline).then_some(ProcessMemorySample {
                    pid: 100,
                    vm_rss_mib: 6.0,
                    rss_anon_mib: 1.5,
                }),
                quickshell: (!offline).then_some(ProcessMemorySample {
                    pid: 101,
                    vm_rss_mib: 120.0,
                    rss_anon_mib: 90.0,
                }),
            },
            lockscreen_failover: LockscreenFailoverReport {
                simulated_failover_ms: 0.03,
                budget_ms: 500.0,
                within_budget: true,
            },
            zero_idle_audit: ZeroIdleAuditReport {
                shell_dir: "shell".to_owned(),
                scanned_files: 105,
                frame_animation_count: 0,
                frame_animation_files: Vec::new(),
                timer_count: 19,
                unconditional_running_timer_count: 0,
                unconditional_running_timer_files: Vec::new(),
                unconditional_infinite_animation_count: 0,
                unconditional_infinite_animation_files: Vec::new(),
                estimated_idle_wakeups_per_sec: 0.0,
                aot_compiler_available: true,
                aot_compiler_path: None,
                timer_files: Vec::new(),
                within_budget: true,
            },
            all_budgets_passed: true,
        }
    }

    #[test]
    fn ratios_and_savings_handle_zero_and_non_finite_safely() {
        assert_eq!(safe_ratio(Some(10.0), Some(0.0)), None);
        assert_eq!(safe_ratio(Some(10.0), Some(-5.0)), None);
        assert_eq!(safe_ratio(Some(f64::NAN), Some(10.0)), None);
        assert_eq!(safe_ratio(Some(126.0), Some(420.0)), Some(0.3));
        assert_eq!(safe_savings_percent(Some(126.0), Some(420.0)), Some(70.0));
    }

    #[test]
    fn tags_provenance_and_renders_json_and_markdown() -> Result<(), CliError> {
        let compared = build_comparative_benchmark_report(&sample_bench_report(false));
        assert_eq!(
            compared.aether_local.provenance,
            MetricProvenance::MeasuredLocal
        );
        assert!(
            compared
                .reference_baselines
                .iter()
                .all(|r| r.provenance == MetricProvenance::ReferenceBaseline)
        );
        assert_eq!(compared.aether_local.rss_mib, Some(126.0));
        assert_eq!(compared.deltas.len(), 3);

        let json = render_comparative_json(&compared)?;
        assert!(json.contains("\"measured_local\""));
        assert!(json.contains("\"reference_baseline\""));

        let md = render_comparative_markdown(&compared);
        assert!(md.contains("| Aether Engine | `measured_local` |"));
        assert!(md.contains("| GNOME Shell | `reference_baseline` |"));
        assert!(md.contains("| KDE Plasma | `reference_baseline` |"));
        assert!(md.contains("| Waybar | `reference_baseline` |"));
        Ok(())
    }

    #[test]
    fn offline_mode_marks_missing_live_metrics_cleanly() {
        let compared = build_comparative_benchmark_report(&sample_bench_report(true));
        assert_eq!(compared.aether_local.rss_mib, None);
        assert_eq!(compared.aether_local.ipc_p99_ms, None);
        let md = render_comparative_markdown(&compared);
        assert!(md.contains("n/a"));
    }
}
