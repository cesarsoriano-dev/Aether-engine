use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use aether_core::{
    CoreError, DiskEstimate, RegistryThemeEntry, ThemePackSpec, ThemeRegistry, build_theme_packs,
    detect_installed_theme_ids, estimate_selection_disk_usage, format_bytes_human,
    install_verified_theme_package, load_theme_registry, resolve_pack_theme_ids,
    theme_audit_limits,
};

use crate::client::CliError;
use crate::downloader_http::{DownloadRequest, download_and_verify_theme_archive};

pub struct ThemeSelectOptions {
    pub registry_path: PathBuf,
    pub target_dir: PathBuf,
    pub pack: Option<String>,
    pub themes: Vec<String>,
    pub list_packs: bool,
    pub json_output: bool,
    pub dry_run: bool,
    pub pubkey_inline: Option<String>,
    pub pubkey_file: Option<PathBuf>,
    pub allow_unsigned: bool,
    pub concurrency: usize,
    pub chunk_size_kib: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TuiSession {
    selected: BTreeSet<String>,
    mode_filter: String,
    search: String,
}

impl TuiSession {
    fn new() -> Self {
        Self {
            selected: BTreeSet::new(),
            mode_filter: "all".to_owned(),
            search: String::new(),
        }
    }

    fn filtered_entries<'a>(&self, registry: &'a ThemeRegistry) -> Vec<&'a RegistryThemeEntry> {
        let q = self.search.trim().to_ascii_lowercase();
        registry
            .themes
            .iter()
            .filter(|entry| {
                if self.mode_filter != "all" && !entry.mode.eq_ignore_ascii_case(&self.mode_filter)
                {
                    return false;
                }
                if !q.is_empty()
                    && !entry.id.to_ascii_lowercase().contains(&q)
                    && !entry.name.to_ascii_lowercase().contains(&q)
                {
                    return false;
                }
                true
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TuiAction {
    Continue,
    Install,
    Quit,
}

pub async fn run_theme_select(options: &ThemeSelectOptions) -> Result<(), CliError> {
    let registry = load_theme_registry(&options.registry_path)?;
    let installed = detect_installed_theme_ids(&options.target_dir);
    let packs = build_theme_packs(&registry);

    if options.list_packs {
        return print_packs(&registry, &packs, &installed, options.json_output);
    }

    let selected_ids = if options.pack.is_some() || !options.themes.is_empty() {
        resolve_explicit_selection(&registry, options.pack.as_deref(), &options.themes)?
    } else {
        run_interactive_tui(&registry, &packs, &installed)?
    };

    if selected_ids.is_empty() {
        println!("no themes selected");
        return Ok(());
    }

    let estimate = estimate_selection_disk_usage(&registry, &selected_ids, &installed);
    let pending_ids: Vec<String> = selected_ids
        .iter()
        .filter(|id| !installed.contains(*id))
        .cloned()
        .collect();

    if options.json_output {
        let installed_selected: Vec<String> = selected_ids
            .iter()
            .filter(|id| installed.contains(*id))
            .cloned()
            .collect();
        let report = serde_json::json!({
            "selected_ids": selected_ids,
            "installed_ids": installed_selected,
            "pending_ids": pending_ids,
            "estimate": estimate,
            "dry_run": options.dry_run,
        });
        let rendered =
            serde_json::to_string_pretty(&report).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
    } else {
        print_selection_summary(&estimate, options.dry_run);
    }

    if options.dry_run || pending_ids.is_empty() {
        return Ok(());
    }

    install_selected_themes(&registry, &pending_ids, options).await
}

fn print_packs(
    registry: &ThemeRegistry,
    packs: &[ThemePackSpec],
    installed: &BTreeSet<String>,
    json_output: bool,
) -> Result<(), CliError> {
    if json_output {
        let rows: Vec<serde_json::Value> = packs
            .iter()
            .map(|pack| {
                let est = estimate_selection_disk_usage(registry, &pack.theme_ids, installed);
                serde_json::json!({
                    "id": pack.id,
                    "label": pack.label,
                    "description": pack.description,
                    "theme_count": pack.theme_ids.len(),
                    "estimate": est,
                })
            })
            .collect();
        let rendered =
            serde_json::to_string_pretty(&rows).map_err(aether_protocol::ProtocolError::from)?;
        println!("{rendered}");
        return Ok(());
    }

    println!("Available Aether Theme Packs:");
    for pack in packs {
        let est = estimate_selection_disk_usage(registry, &pack.theme_ids, installed);
        println!(
            "  {:<15} {:<24} pending={:<2} download={} unpacked={}",
            pack.id,
            pack.label,
            est.pending_install_count,
            format_bytes_human(est.download_bytes),
            format_bytes_human(est.estimated_unpacked_bytes)
        );
    }
    Ok(())
}

fn resolve_explicit_selection(
    registry: &ThemeRegistry,
    pack: Option<&str>,
    themes: &[String],
) -> Result<Vec<String>, CliError> {
    let known: BTreeSet<&str> = registry.themes.iter().map(|t| t.id.as_str()).collect();
    let mut chosen = BTreeSet::new();

    if let Some(pack_id) = pack {
        for id in resolve_pack_theme_ids(registry, pack_id)? {
            chosen.insert(id);
        }
    }
    for raw in themes {
        for piece in raw.split(',') {
            let trimmed = piece.trim();
            if trimmed.is_empty() {
                continue;
            }
            if !known.contains(trimmed) {
                return Err(CoreError::CatalogError(format!(
                    "theme '{trimmed}' not found in registry.json"
                ))
                .into());
            }
            chosen.insert(trimmed.to_owned());
        }
    }
    Ok(chosen.into_iter().collect())
}

fn run_interactive_tui(
    registry: &ThemeRegistry,
    packs: &[ThemePackSpec],
    installed: &BTreeSet<String>,
) -> Result<Vec<String>, CliError> {
    let mut session = TuiSession::new();
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    loop {
        render_tui_frame(&mut stdout, registry, packs, installed, &session)?;
        let mut line = String::new();
        let read = stdin.read_line(&mut line).map_err(|source| CliError::Io {
            path: PathBuf::from("stdin"),
            source,
        })?;
        if read == 0 {
            return Ok(Vec::new());
        }
        match apply_tui_command(&mut session, registry, packs, &line) {
            TuiAction::Continue => {}
            TuiAction::Install => return Ok(session.selected.into_iter().collect()),
            TuiAction::Quit => return Ok(Vec::new()),
        }
    }
}

fn render_tui_frame(
    out: &mut dyn Write,
    registry: &ThemeRegistry,
    packs: &[ThemePackSpec],
    installed: &BTreeSet<String>,
    session: &TuiSession,
) -> Result<(), CliError> {
    let selected_vec: Vec<String> = session.selected.iter().cloned().collect();
    let est = estimate_selection_disk_usage(registry, &selected_vec, installed);
    let visible = session.filtered_entries(registry);

    writeln!(
        out,
        "\n=== Aether Engine Selective Theme Installer ({} catalog) ===",
        registry.themes.len()
    )
    .map_err(stdout_err)?;
    writeln!(
        out,
        "Packs: {}",
        packs
            .iter()
            .enumerate()
            .map(|(i, p)| format!("p{}={}", i + 1, p.id))
            .collect::<Vec<_>>()
            .join("  ")
    )
    .map_err(stdout_err)?;

    for (idx, entry) in visible.iter().take(20).enumerate() {
        let mark = if session.selected.contains(&entry.id) {
            "x"
        } else {
            " "
        };
        let status = if installed.contains(&entry.id) {
            "installed"
        } else {
            "remote"
        };
        writeln!(
            out,
            "  [{mark}] {:>2}. {:<20} ({:<5}) [{:<9}] ~{}",
            idx + 1,
            entry.id,
            entry.mode,
            status,
            format_bytes_human(entry.estimated_download_bytes())
        )
        .map_err(stdout_err)?;
    }
    if visible.len() > 20 {
        writeln!(
            out,
            "  ... +{} more (use /<text> or dark|light|all to filter)",
            visible.len() - 20
        )
        .map_err(stdout_err)?;
    }

    writeln!(
        out,
        "Live Disk Estimate: selected={} | installed={} | pending={} | download={} | unpacked={}",
        est.selected_count,
        est.already_installed_count,
        est.pending_install_count,
        format_bytes_human(est.download_bytes),
        format_bytes_human(est.estimated_unpacked_bytes)
    )
    .map_err(stdout_err)?;
    write!(
        out,
        "Command [<num>|<id>|p1..p6|/<search>|dark|light|all|clear|i=install|q=quit]: "
    )
    .map_err(stdout_err)?;
    out.flush().map_err(stdout_err)?;
    Ok(())
}

fn apply_tui_command(
    session: &mut TuiSession,
    registry: &ThemeRegistry,
    packs: &[ThemePackSpec],
    raw: &str,
) -> TuiAction {
    let cmd = raw.trim();
    if cmd.is_empty() {
        return TuiAction::Continue;
    }
    match cmd {
        "q" | "quit" => return TuiAction::Quit,
        "i" | "install" => return TuiAction::Install,
        "clear" => {
            session.selected.clear();
            return TuiAction::Continue;
        }
        "dark" | "light" | "all" => {
            session.mode_filter = cmd.to_owned();
            return TuiAction::Continue;
        }
        _ => {}
    }

    if let Some(query) = cmd.strip_prefix('/') {
        session.search = query.trim().to_owned();
        return TuiAction::Continue;
    }

    if let Some(pack_num) = cmd.strip_prefix('p').and_then(|s| s.parse::<usize>().ok())
        && pack_num >= 1
        && let Some(pack) = packs.get(pack_num - 1)
    {
        for id in &pack.theme_ids {
            session.selected.insert(id.clone());
        }
        return TuiAction::Continue;
    }

    if let Ok(index) = cmd.parse::<usize>()
        && index >= 1
    {
        let visible = session.filtered_entries(registry);
        if let Some(entry) = visible.get(index - 1) {
            toggle_selection(&mut session.selected, &entry.id);
        }
        return TuiAction::Continue;
    }

    if registry.themes.iter().any(|entry| entry.id == cmd) {
        toggle_selection(&mut session.selected, cmd);
    }
    TuiAction::Continue
}

fn toggle_selection(selected: &mut BTreeSet<String>, id: &str) {
    if !selected.remove(id) {
        selected.insert(id.to_owned());
    }
}

fn print_selection_summary(est: &DiskEstimate, dry_run: bool) {
    let mode = if dry_run { "dry-run" } else { "apply" };
    println!(
        "theme select [{mode}]: selected={}, installed={}, pending={}, download={}, unpacked={}",
        est.selected_count,
        est.already_installed_count,
        est.pending_install_count,
        format_bytes_human(est.download_bytes),
        format_bytes_human(est.estimated_unpacked_bytes)
    );
}

async fn install_selected_themes(
    registry: &ThemeRegistry,
    pending_ids: &[String],
    options: &ThemeSelectOptions,
) -> Result<(), CliError> {
    let cache_dir = options.target_dir.join(".aether-downloads");
    std::fs::create_dir_all(&cache_dir).map_err(|source| CliError::Io {
        path: cache_dir.clone(),
        source,
    })?;

    for id in pending_ids {
        let Some(entry) = registry.themes.iter().find(|t| &t.id == id) else {
            continue;
        };
        let Some(url) = entry.download_url.as_deref() else {
            return Err(CoreError::CatalogError(format!(
                "theme '{id}' has no download_url in registry.json (run sync-drive-themes.sh --release-base-url or install local bundle)"
            ))
            .into());
        };
        let (max_bytes, _) = theme_audit_limits(id);
        let dest = cache_dir.join(format!("{id}.aether.tar.zst"));
        let mut req = DownloadRequest::with_defaults(url.to_owned(), dest, max_bytes);
        req.chunk_size = options.chunk_size_kib.saturating_mul(1024);
        req.concurrency = options.concurrency;
        req.expected_blake3 = entry.bundle_blake3.clone();
        req.expected_sha256 = entry.bundle_sha256.clone();
        req.signature_url = entry.signature_url.clone();
        req.pubkey_inline = options.pubkey_inline.clone();
        req.pubkey_file = options.pubkey_file.clone();
        req.allow_unsigned = options.allow_unsigned;

        let outcome = download_and_verify_theme_archive(&req).await?;
        install_verified_theme_package(&options.target_dir, &outcome.package)?;
        println!(
            "installed '{id}' ({}, chunks={}/{}, range={}, blake3={})",
            format_bytes_human(outcome.bytes_len),
            outcome.chunks_total.saturating_sub(outcome.chunks_reused),
            outcome.chunks_total,
            outcome.used_range,
            &outcome.blake3_hex[..16.min(outcome.blake3_hex.len())]
        );
    }

    let _ = remove_dir_if_empty(&cache_dir);
    Ok(())
}

fn remove_dir_if_empty(path: &Path) -> io::Result<()> {
    if fs_is_empty(path)? {
        std::fs::remove_dir(path)?;
    }
    Ok(())
}

fn fs_is_empty(path: &Path) -> io::Result<bool> {
    Ok(std::fs::read_dir(path)?.next().is_none())
}

fn stdout_err(source: io::Error) -> CliError {
    CliError::Io {
        path: PathBuf::from("stdout"),
        source,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::PathBuf;

    use aether_core::{build_theme_packs, load_theme_registry};

    use super::{TuiAction, TuiSession, apply_tui_command, resolve_explicit_selection};

    fn repo_registry_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("themes")
            .join("registry.json")
    }

    #[test]
    fn tui_commands_toggle_packs_filters_and_individual_themes()
    -> Result<(), Box<dyn std::error::Error>> {
        let registry = load_theme_registry(&repo_registry_path())?;
        assert!(registry.themes.len() >= 50);
        let unique_ids: BTreeSet<&str> = registry.themes.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(unique_ids.len(), registry.themes.len());
        let packs = build_theme_packs(&registry);
        let mut session = TuiSession::new();

        assert_eq!(
            apply_tui_command(&mut session, &registry, &packs, "p1"),
            TuiAction::Continue
        );
        assert_eq!(session.selected.len(), 5);

        assert_eq!(
            apply_tui_command(&mut session, &registry, &packs, "evergreen"),
            TuiAction::Continue
        );
        assert_eq!(session.selected.len(), 4);

        assert_eq!(
            apply_tui_command(&mut session, &registry, &packs, "/prism"),
            TuiAction::Continue
        );
        let filtered = session.filtered_entries(&registry);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, "prog-prism");

        assert_eq!(
            apply_tui_command(&mut session, &registry, &packs, "1"),
            TuiAction::Continue
        );
        assert!(session.selected.contains("prog-prism"));
        assert_eq!(
            apply_tui_command(&mut session, &registry, &packs, "i"),
            TuiAction::Install
        );
        Ok(())
    }

    #[test]
    fn explicit_pack_and_theme_selection_merges_and_deduplicates()
    -> Result<(), Box<dyn std::error::Error>> {
        let registry = load_theme_registry(&repo_registry_path())?;
        let merged = resolve_explicit_selection(
            &registry,
            Some("pixel-art"),
            &["evergreen,gameboy-sage".to_owned()],
        )?;
        assert_eq!(merged.len(), 7);
        assert!(merged.contains(&"evergreen".to_owned()));
        assert!(merged.contains(&"gameboy-sage".to_owned()));
        Ok(())
    }
}
