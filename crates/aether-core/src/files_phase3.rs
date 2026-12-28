use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use aether_protocol::{
    FileBatchRenameEntry, FileBatchRenamePreviewPayload, FileSearchMatch, FileSearchResultsPayload,
    IpcEvent, IpcEventPayload, QuickLookKind, QuickLookMediaMeta, encode_ndjson,
};
use serde::Deserialize;

use crate::files::{FilesError, is_image_extension, validate_single_entry_name};
use crate::files_ops::split_stem_and_ext;

pub const MAX_FILES_WATCHERS: usize = 8;
pub const MAX_FILES_SEARCH_RESULTS: usize = 500;
pub const MAX_FILES_SEARCH_DEPTH: usize = 12;
pub const SAFE_SEARCH_IPC_BYTES: usize = 58_000;
pub const MAX_SEARCH_CONTENT_BYTES: u64 = 2 * 1024 * 1024;
const MAX_SNIPPET_CHARS: usize = 180;
const BINARY_PROBE_BYTES: usize = 2048;

pub const TERMINAL_FALLBACK_ORDER: &[&str] = &[
    "kitty",
    "alacritty",
    "foot",
    "wezterm",
    "ghostty",
    "konsole",
    "gnome-terminal",
];

#[derive(Debug, Clone, Default)]
pub struct FileSearchFilter {
    pub request_id: u64,
    pub query: String,
    pub content_mode: bool,
    pub extensions: Vec<String>,
    pub min_bytes: Option<u64>,
    pub max_bytes: Option<u64>,
    pub modified_after_epoch: Option<u64>,
    pub include_hidden: bool,
    pub offset: usize,
    pub limit: usize,
}

#[derive(Debug, Clone, Default)]
pub struct BatchRenameSpec {
    pub find: String,
    pub replace: String,
    pub prefix: String,
    pub suffix: String,
    pub start_index: u32,
    pub pad_width: u32,
    pub case_sensitive: bool,
}

#[must_use]
pub fn dedupe_watch_paths(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in paths {
        if out.len() >= MAX_FILES_WATCHERS {
            break;
        }
        let key = fs::canonicalize(raw).unwrap_or_else(|_| raw.clone());
        if seen.insert(key) {
            out.push(raw.clone());
        }
    }
    out
}

#[must_use]
pub fn normalize_search_extensions(raw: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for item in raw {
        let cleaned = item.trim().trim_start_matches('.').to_ascii_lowercase();
        if !cleaned.is_empty() && !out.contains(&cleaned) {
            out.push(cleaned);
        }
    }
    out
}

#[must_use]
pub fn matches_search_metadata(
    meta: &fs::Metadata,
    ext_lower: &str,
    is_hidden: bool,
    filter: &FileSearchFilter,
    norm_exts: &[String],
) -> bool {
    if is_hidden && !filter.include_hidden {
        return false;
    }
    if !norm_exts.is_empty() && (meta.is_dir() || !norm_exts.iter().any(|e| e == ext_lower)) {
        return false;
    }
    let size = if meta.is_dir() { 0 } else { meta.len() };
    if let Some(min_b) = filter.min_bytes
        && size < min_b
    {
        return false;
    }
    if let Some(max_b) = filter.max_bytes
        && size > max_b
    {
        return false;
    }
    if let Some(after) = filter.modified_after_epoch {
        let mtime = meta_modified_unix(meta);
        if mtime < after {
            return false;
        }
    }
    true
}

fn meta_modified_unix(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

fn trim_snippet(raw: &str) -> String {
    let trimmed = raw.trim().replace(['\r', '\n', '\t'], " ");
    if trimmed.chars().count() <= MAX_SNIPPET_CHARS {
        trimmed
    } else {
        let mut s: String = trimmed.chars().take(MAX_SNIPPET_CHARS).collect();
        s.push('…');
        s
    }
}

fn file_ext_lower(path: &Path) -> String {
    path.extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

fn make_search_match(
    root: &Path,
    path: &Path,
    meta: &fs::Metadata,
    line_number: Option<u32>,
    snippet: Option<String>,
) -> FileSearchMatch {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default()
        .to_owned();
    let rel_path = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned();
    let is_dir = meta.is_dir();
    FileSearchMatch {
        path: path.display().to_string(),
        name,
        rel_path,
        is_dir,
        size_bytes: if is_dir { 0 } else { meta.len() },
        modified_unix: meta_modified_unix(meta),
        line_number,
        snippet,
    }
}

fn find_first_content_hit(path: &Path, query_lower: &str) -> Option<(u32, String)> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_SEARCH_CONTENT_BYTES {
        return None;
    }
    let mut probe_file = File::open(path).ok()?;
    let mut probe = vec![0u8; BINARY_PROBE_BYTES.min(usize::try_from(meta.len()).unwrap_or(0))];
    let n = probe_file.read(&mut probe).ok()?;
    if probe[..n].contains(&0) {
        return None;
    }
    let file = File::open(path).ok()?;
    let reader = BufReader::new(file);
    for (idx, line_res) in reader.lines().enumerate() {
        let Ok(line) = line_res else {
            break;
        };
        if line.to_lowercase().contains(query_lower) {
            let line_no = u32::try_from(idx.saturating_add(1)).unwrap_or(u32::MAX);
            return Some((line_no, trim_snippet(&line)));
        }
    }
    None
}

struct WalkSearchCtx<'a> {
    root: &'a Path,
    filter: &'a FileSearchFilter,
    norm_exts: &'a [String],
    query_lower: String,
    cancel_flag: &'a AtomicBool,
    collected: Vec<FileSearchMatch>,
    hit_limit: bool,
    cancelled: bool,
}

impl WalkSearchCtx<'_> {
    fn visit_dir(&mut self, dir: &Path, depth: usize) {
        if self.cancelled || self.hit_limit || depth > MAX_FILES_SEARCH_DEPTH {
            return;
        }
        if self.cancel_flag.load(Ordering::SeqCst) {
            self.cancelled = true;
            return;
        }
        let Ok(read_dir) = fs::read_dir(dir) else {
            return;
        };
        for item in read_dir.flatten() {
            if self.cancel_flag.load(Ordering::SeqCst) {
                self.cancelled = true;
                return;
            }
            if self.collected.len() >= MAX_FILES_SEARCH_RESULTS {
                self.hit_limit = true;
                return;
            }
            let name = item.file_name().to_string_lossy().into_owned();
            let is_hidden = name.starts_with('.');
            if is_hidden && !self.filter.include_hidden {
                continue;
            }
            let path = item.path();
            let Ok(meta) = fs::symlink_metadata(&path) else {
                continue;
            };
            let is_dir = meta.is_dir() && !meta.file_type().is_symlink();
            let ext = if is_dir {
                String::new()
            } else {
                file_ext_lower(&path)
            };
            self.consider_entry(&path, &name, &ext, &meta, is_hidden, is_dir);
            if is_dir {
                self.visit_dir(&path, depth.saturating_add(1));
            }
        }
    }

    fn consider_entry(
        &mut self,
        path: &Path,
        name: &str,
        ext: &str,
        meta: &fs::Metadata,
        is_hidden: bool,
        is_dir: bool,
    ) {
        if !matches_search_metadata(meta, ext, is_hidden, self.filter, self.norm_exts) {
            return;
        }
        if self.filter.content_mode && !self.query_lower.is_empty() {
            if is_dir {
                return;
            }
            if let Some((line_no, snippet)) = find_first_content_hit(path, &self.query_lower) {
                self.collected.push(make_search_match(
                    self.root,
                    path,
                    meta,
                    Some(line_no),
                    Some(snippet),
                ));
            }
        } else if self.query_lower.is_empty() || name.to_lowercase().contains(&self.query_lower) {
            self.collected
                .push(make_search_match(self.root, path, meta, None, None));
        }
    }
}

pub fn search_files_walk(
    root: &Path,
    filter: &FileSearchFilter,
    cancel_flag: &AtomicBool,
) -> FileSearchResultsPayload {
    let norm_exts = normalize_search_extensions(&filter.extensions);
    let mut ctx = WalkSearchCtx {
        root,
        filter,
        norm_exts: &norm_exts,
        query_lower: filter.query.trim().to_lowercase(),
        cancel_flag,
        collected: Vec::new(),
        hit_limit: false,
        cancelled: false,
    };
    ctx.visit_dir(root, 0);
    paginate_search_results(
        root,
        filter,
        ctx.collected,
        ctx.hit_limit,
        ctx.cancelled,
        false,
        None,
    )
}

#[must_use]
pub fn paginate_search_results(
    root: &Path,
    filter: &FileSearchFilter,
    mut matches: Vec<FileSearchMatch>,
    hit_limit: bool,
    cancelled: bool,
    used_ripgrep: bool,
    error: Option<String>,
) -> FileSearchResultsPayload {
    let total_matches = u32::try_from(matches.len()).unwrap_or(u32::MAX);
    let effective_limit = if filter.limit == 0 {
        MAX_FILES_SEARCH_RESULTS
    } else {
        filter.limit.min(MAX_FILES_SEARCH_RESULTS)
    };
    let start = filter.offset.min(matches.len());
    let end = start.saturating_add(effective_limit).min(matches.len());
    let mut has_more = end < matches.len() || hit_limit;
    let page: Vec<FileSearchMatch> = matches.drain(start..end).collect();
    let mut payload = FileSearchResultsPayload {
        request_id: filter.request_id,
        root_dir: root.display().to_string(),
        matches: page,
        total_matches,
        offset: u32::try_from(start).unwrap_or(u32::MAX),
        has_more,
        truncated: hit_limit,
        done: true,
        cancelled,
        used_ripgrep,
        error,
    };
    if truncate_search_results_for_ipc(&mut payload) {
        has_more = true;
        payload.has_more = has_more;
    }
    payload
}

pub fn truncate_search_results_for_ipc(payload: &mut FileSearchResultsPayload) -> bool {
    let mut dropped = false;
    while !payload.matches.is_empty() {
        let probe = IpcEvent::new(
            0,
            IpcEventPayload::FilesSearchResults {
                results: payload.clone(),
            },
        );
        if encode_ndjson(&probe).is_ok_and(|frame| frame.len() <= SAFE_SEARCH_IPC_BYTES) {
            break;
        }
        let _ = payload.matches.pop();
        dropped = true;
    }
    if dropped {
        payload.truncated = true;
        payload.has_more = true;
    }
    dropped
}

#[derive(Debug, Deserialize)]
struct RgEvent {
    #[serde(rename = "type")]
    kind: String,
    data: Option<RgData>,
}

#[derive(Debug, Deserialize)]
struct RgData {
    path: Option<RgText>,
    lines: Option<RgText>,
    line_number: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct RgText {
    text: Option<String>,
}

#[must_use]
pub fn parse_rg_json_line(
    line: &str,
    root: &Path,
    filter: &FileSearchFilter,
    norm_exts: &[String],
) -> Option<FileSearchMatch> {
    let ev: RgEvent = serde_json::from_str(line).ok()?;
    if ev.kind != "match" {
        return None;
    }
    let data = ev.data?;
    let raw_path = data.path?.text?;
    let candidate = Path::new(&raw_path);
    let full_path = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        root.join(candidate)
    };
    let name = full_path.file_name()?.to_str()?;
    let is_hidden = name.starts_with('.');
    let meta = fs::symlink_metadata(&full_path).ok()?;
    if meta.is_dir() {
        return None;
    }
    let ext = file_ext_lower(&full_path);
    if !matches_search_metadata(&meta, &ext, is_hidden, filter, norm_exts) {
        return None;
    }
    let line_no = data.line_number.and_then(|v| u32::try_from(v).ok());
    let snippet = data.lines.and_then(|l| l.text).map(|s| trim_snippet(&s));
    Some(make_search_match(root, &full_path, &meta, line_no, snippet))
}

#[must_use]
pub fn literal_replace(input: &str, find: &str, replace: &str, case_sensitive: bool) -> String {
    if find.is_empty() {
        return input.to_owned();
    }
    if case_sensitive {
        return input.replace(find, replace);
    }
    let find_lower = find.to_lowercase();
    let input_lower = input.to_lowercase();
    if find_lower.is_empty() {
        return input.to_owned();
    }
    let mut out = String::with_capacity(input.len());
    let orig_chars: Vec<(usize, char)> = input.char_indices().collect();
    let lower_chars: Vec<(usize, char)> = input_lower.char_indices().collect();
    if orig_chars.len() != lower_chars.len() {
        return input.replace(find, replace);
    }
    let mut char_idx = 0usize;
    let find_char_len = find_lower.chars().count();
    while char_idx < lower_chars.len() {
        let lower_byte = lower_chars[char_idx].0;
        if input_lower[lower_byte..].starts_with(&find_lower) {
            out.push_str(replace);
            char_idx = char_idx.saturating_add(find_char_len);
        } else {
            out.push(orig_chars[char_idx].1);
            char_idx = char_idx.saturating_add(1);
        }
    }
    out
}

fn format_batch_new_name(
    old_name: &str,
    is_dir: bool,
    idx: usize,
    spec: &BatchRenameSpec,
) -> String {
    let (stem, ext) = split_stem_and_ext(old_name, is_dir);
    let replaced = literal_replace(stem, &spec.find, &spec.replace, spec.case_sensitive);
    let seq = if spec.pad_width > 0 {
        let num = spec
            .start_index
            .saturating_add(u32::try_from(idx).unwrap_or(0));
        let width = usize::try_from(spec.pad_width.min(8)).unwrap_or(1);
        format!("{num:0width$}")
    } else {
        String::new()
    };
    format!("{}{}{}{}{}", spec.prefix, replaced, spec.suffix, seq, ext)
}

#[must_use]
pub fn build_batch_rename_preview(
    dir: &Path,
    paths: &[String],
    spec: &BatchRenameSpec,
) -> FileBatchRenamePreviewPayload {
    let mut entries: Vec<FileBatchRenameEntry> = Vec::with_capacity(paths.len());
    let mut source_set: HashSet<String> = HashSet::new();
    let mut target_counts: HashMap<String, usize> = HashMap::new();

    for (idx, raw) in paths.iter().enumerate() {
        let src = PathBuf::from(raw);
        let old_name = src
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
            .to_owned();
        let is_dir =
            fs::symlink_metadata(&src).is_ok_and(|m| m.is_dir() && !m.file_type().is_symlink());
        let parent_ok = src.parent().is_some_and(|p| p == dir);
        if !parent_ok || old_name.is_empty() {
            entries.push(FileBatchRenameEntry {
                path: raw.clone(),
                old_name,
                new_name: String::new(),
                has_conflict: true,
                error: Some("invalid source path".to_owned()),
            });
            continue;
        }
        source_set.insert(old_name.clone());
        let new_name = format_batch_new_name(&old_name, is_dir, idx, spec);
        let err = validate_single_entry_name(&new_name)
            .err()
            .map(|e| e.to_string());
        if err.is_none() {
            *target_counts.entry(new_name.clone()).or_insert(0) += 1;
        }
        entries.push(FileBatchRenameEntry {
            path: raw.clone(),
            old_name,
            new_name,
            has_conflict: err.is_some(),
            error: err,
        });
    }

    let mut any_changed = false;
    let mut any_error = false;
    for entry in &mut entries {
        if entry.error.is_some() {
            any_error = true;
            continue;
        }
        if entry.new_name != entry.old_name {
            any_changed = true;
        }
        let dup = target_counts.get(&entry.new_name).copied().unwrap_or(0) > 1;
        let collides_existing = entry.new_name != entry.old_name
            && !source_set.contains(&entry.new_name)
            && fs::symlink_metadata(dir.join(&entry.new_name)).is_ok();
        if dup {
            entry.has_conflict = true;
            entry.error = Some("duplicate target name".to_owned());
            any_error = true;
        } else if collides_existing {
            entry.has_conflict = true;
            entry.error = Some("target already exists".to_owned());
            any_error = true;
        }
    }

    FileBatchRenamePreviewPayload {
        dir: dir.display().to_string(),
        entries,
        can_apply: any_changed && !any_error,
    }
}

pub fn execute_batch_rename_pairs(pairs: &[(PathBuf, PathBuf)]) -> Result<(), FilesError> {
    let changing: Vec<(PathBuf, PathBuf)> = pairs
        .iter()
        .filter(|(src, dst)| src != dst)
        .cloned()
        .collect();
    if changing.is_empty() {
        return Ok(());
    }
    let pid = std::process::id();
    let mut staged: Vec<(PathBuf, PathBuf, PathBuf)> = Vec::with_capacity(changing.len());

    for (idx, (src, dst)) in changing.iter().enumerate() {
        let Some(parent) = src.parent() else {
            rollback_staged(&staged);
            return Err(FilesError::InvalidPath(src.display().to_string()));
        };
        let tmp = parent.join(format!(".aether-rn-{pid}-{idx}.tmp"));
        if let Err(source) = fs::rename(src, &tmp) {
            rollback_staged(&staged);
            return Err(FilesError::Io {
                path: src.display().to_string(),
                source,
            });
        }
        staged.push((src.clone(), tmp, dst.clone()));
    }

    let mut committed: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(staged.len());
    for (idx, (src, tmp, dst)) in staged.iter().enumerate() {
        if let Err(source) = fs::rename(tmp, dst) {
            for (done_src, done_dst) in committed.iter().rev() {
                let _ = fs::rename(done_dst, done_src);
            }
            for (rem_src, rem_tmp, _) in &staged[idx..] {
                let _ = fs::rename(rem_tmp, rem_src);
            }
            return Err(FilesError::Io {
                path: dst.display().to_string(),
                source,
            });
        }
        committed.push((src.clone(), dst.clone()));
    }
    Ok(())
}

fn rollback_staged(staged: &[(PathBuf, PathBuf, PathBuf)]) {
    for (src, tmp, _) in staged.iter().rev() {
        let _ = fs::rename(tmp, src);
    }
}

#[must_use]
pub fn is_audio_extension(ext_lower: &str) -> bool {
    matches!(
        ext_lower,
        "mp3" | "flac" | "wav" | "ogg" | "opus" | "m4a" | "aac" | "wma" | "aiff"
    )
}

#[must_use]
pub fn is_video_extension(ext_lower: &str) -> bool {
    matches!(
        ext_lower,
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "flv" | "m4v" | "wmv" | "ogv"
    )
}

#[must_use]
pub fn detect_quicklook_language(path: &Path) -> Option<&'static str> {
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    match file_name.as_str() {
        "makefile" | "gnumakefile" => return Some("makefile"),
        "dockerfile" => return Some("dockerfile"),
        "cmakelists.txt" => return Some("cmake"),
        "justfile" => return Some("just"),
        ".env" => return Some("dotenv"),
        _ => {}
    }
    let ext = file_ext_lower(path);
    match ext.as_str() {
        "rs" => Some("rust"),
        "py" | "pyi" => Some("python"),
        "js" | "mjs" | "cjs" => Some("javascript"),
        "ts" | "mts" | "tsx" => Some("typescript"),
        "jsx" => Some("jsx"),
        "qml" => Some("qml"),
        "json" | "jsonc" => Some("json"),
        "toml" => Some("toml"),
        "yaml" | "yml" => Some("yaml"),
        "sh" | "bash" | "zsh" | "fish" => Some("shell"),
        "css" | "scss" | "sass" | "less" => Some("css"),
        "html" | "htm" => Some("html"),
        "xml" | "svg" => Some("xml"),
        "sql" => Some("sql"),
        "go" => Some("go"),
        "c" | "h" => Some("c"),
        "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => Some("cpp"),
        "tex" | "sty" | "cls" | "bib" => Some("latex"),
        "typ" => Some("typst"),
        "java" => Some("java"),
        "kt" | "kts" => Some("kotlin"),
        "nix" => Some("nix"),
        "lua" => Some("lua"),
        "zig" => Some("zig"),
        "cmake" => Some("cmake"),
        "env" => Some("dotenv"),
        "ini" | "conf" | "cfg" => Some("ini"),
        "md" | "markdown" | "mdx" => Some("markdown"),
        _ => None,
    }
}

#[must_use]
pub fn classify_quicklook_kind(path: &Path, is_dir: bool, is_binary: bool) -> QuickLookKind {
    if is_dir {
        return QuickLookKind::Directory;
    }
    let ext = file_ext_lower(path);
    if is_image_extension(&ext) {
        return QuickLookKind::Image;
    }
    if is_video_extension(&ext) {
        return QuickLookKind::Video;
    }
    if is_audio_extension(&ext) {
        return QuickLookKind::Audio;
    }
    if is_binary {
        return QuickLookKind::Binary;
    }
    if matches!(ext.as_str(), "md" | "markdown" | "mdx") {
        return QuickLookKind::Markdown;
    }
    if detect_quicklook_language(path).is_some() {
        return QuickLookKind::Code;
    }
    QuickLookKind::Text
}

#[derive(Debug, Deserialize)]
struct FfprobeOutput {
    format: Option<FfprobeFormat>,
    #[serde(default)]
    streams: Vec<FfprobeStream>,
}

#[derive(Debug, Deserialize)]
struct FfprobeFormat {
    duration: Option<String>,
    bit_rate: Option<String>,
}

#[derive(Debug, Deserialize)]
struct FfprobeStream {
    codec_type: Option<String>,
    codec_name: Option<String>,
    width: Option<u32>,
    height: Option<u32>,
    sample_rate: Option<String>,
    channels: Option<u16>,
    bit_rate: Option<String>,
}

#[must_use]
pub fn parse_ffprobe_json(raw: &str) -> Option<QuickLookMediaMeta> {
    let parsed: FfprobeOutput = serde_json::from_str(raw).ok()?;
    let primary = parsed
        .streams
        .iter()
        .find(|s| s.codec_type.as_deref() == Some("video"))
        .or_else(|| {
            parsed
                .streams
                .iter()
                .find(|s| s.codec_type.as_deref() == Some("audio"))
        })
        .or_else(|| parsed.streams.first());
    let duration_secs = parsed
        .format
        .as_ref()
        .and_then(|f| f.duration.as_deref())
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d >= 0.0)
        .map(|d| format!("{d:.0}").parse::<u64>().unwrap_or(0));
    let bitrate_bps = parsed
        .format
        .as_ref()
        .and_then(|f| f.bit_rate.as_deref())
        .or_else(|| primary.and_then(|s| s.bit_rate.as_deref()))
        .and_then(|s| s.parse::<u64>().ok());
    let bitrate_kbps = bitrate_bps.and_then(|bps| u32::try_from(bps / 1000).ok());
    let sample_rate_hz = parsed
        .streams
        .iter()
        .find(|s| s.codec_type.as_deref() == Some("audio"))
        .and_then(|s| s.sample_rate.as_deref())
        .and_then(|s| s.parse::<u32>().ok());
    let channels = parsed
        .streams
        .iter()
        .find(|s| s.codec_type.as_deref() == Some("audio"))
        .and_then(|s| s.channels);
    let meta = QuickLookMediaMeta {
        width: primary.and_then(|s| s.width),
        height: primary.and_then(|s| s.height),
        duration_secs,
        codec: primary.and_then(|s| s.codec_name.clone()),
        bitrate_kbps,
        sample_rate_hz,
        channels,
    };
    if meta == QuickLookMediaMeta::default() {
        None
    } else {
        Some(meta)
    }
}

fn is_safe_terminal_token(raw: &str) -> bool {
    if raw.is_empty() || raw.len() > 128 {
        return false;
    }
    raw.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
        && !Path::new(raw)
            .components()
            .any(|c| matches!(c, Component::ParentDir))
}

#[must_use]
pub fn resolve_terminal_candidate(
    env_terminal: Option<&str>,
    path_lookup: impl Fn(&str) -> Option<PathBuf>,
) -> Option<(String, PathBuf)> {
    if let Some(raw) = env_terminal.map(str::trim).filter(|s| !s.is_empty())
        && is_safe_terminal_token(raw)
    {
        let p = Path::new(raw);
        if p.is_absolute() && p.is_file() {
            let name = p
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("terminal")
                .to_owned();
            return Some((name, p.to_path_buf()));
        }
        if !raw.contains('/')
            && let Some(found) = path_lookup(raw)
        {
            return Some((raw.to_owned(), found));
        }
    }
    for name in TERMINAL_FALLBACK_ORDER {
        if let Some(found) = path_lookup(name) {
            return Some(((*name).to_owned(), found));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files_phase2::{FileUndoAction, FileUndoStack};
    use tempfile::tempdir;

    #[test]
    fn batch_rename_preview_handles_replace_padding_collisions_and_swaps()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempdir()?;
        let a = tmp.path().join("a.txt");
        let b = tmp.path().join("b.txt");
        let existing = tmp.path().join("pre_a_suf001.txt");
        fs::write(&a, b"A")?;
        fs::write(&b, b"B")?;
        fs::write(&existing, b"X")?;

        let spec = BatchRenameSpec {
            find: "a".to_owned(),
            replace: "x".to_owned(),
            prefix: "pre_".to_owned(),
            suffix: "_suf".to_owned(),
            start_index: 1,
            pad_width: 3,
            case_sensitive: false,
        };
        let preview = build_batch_rename_preview(
            tmp.path(),
            &[a.display().to_string(), b.display().to_string()],
            &spec,
        );
        assert!(preview.can_apply);
        assert_eq!(preview.entries[0].new_name, "pre_x_suf001.txt");
        assert_eq!(preview.entries[1].new_name, "pre_b_suf002.txt");

        let dup_spec = BatchRenameSpec {
            find: "a".to_owned(),
            replace: "b".to_owned(),
            ..BatchRenameSpec::default()
        };
        let dup_preview = build_batch_rename_preview(
            tmp.path(),
            &[a.display().to_string(), b.display().to_string()],
            &dup_spec,
        );
        assert!(!dup_preview.can_apply);
        assert!(dup_preview.entries.iter().all(|e| e.has_conflict));

        let trav_spec = BatchRenameSpec {
            prefix: "../".to_owned(),
            ..BatchRenameSpec::default()
        };
        let trav = build_batch_rename_preview(tmp.path(), &[a.display().to_string()], &trav_spec);
        assert!(!trav.can_apply);
        assert!(trav.entries[0].error.is_some());

        let collide_spec = BatchRenameSpec {
            prefix: "pre_".to_owned(),
            suffix: "_suf001".to_owned(),
            ..BatchRenameSpec::default()
        };
        let col = build_batch_rename_preview(tmp.path(), &[a.display().to_string()], &collide_spec);
        assert!(!col.can_apply);
        assert_eq!(
            col.entries[0].error.as_deref(),
            Some("target already exists")
        );
        Ok(())
    }

    #[test]
    fn circular_swap_and_undo_stack_batch_rename_roundtrip()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempdir()?;
        let a = tmp.path().join("a.txt");
        let b = tmp.path().join("b.txt");
        fs::write(&a, b"ALPHA")?;
        fs::write(&b, b"BETA")?;

        let pairs = vec![(a.clone(), b.clone()), (b.clone(), a.clone())];
        execute_batch_rename_pairs(&pairs)?;
        assert_eq!(fs::read(&a)?, b"BETA");
        assert_eq!(fs::read(&b)?, b"ALPHA");

        let mut stack = FileUndoStack::new();
        stack.record(FileUndoAction::BatchRename { pairs });
        assert_eq!(
            stack.state().undo_label.as_deref(),
            Some("batch rename (2)")
        );
        let undone = stack.pop_undo().ok_or("missing undo")?;
        if let FileUndoAction::BatchRename { pairs: rev_src } = undone {
            let rev: Vec<(PathBuf, PathBuf)> = rev_src.into_iter().map(|(s, d)| (d, s)).collect();
            execute_batch_rename_pairs(&rev)?;
            stack.push_redo(FileUndoAction::BatchRename { pairs: rev });
        }
        assert_eq!(fs::read(&a)?, b"ALPHA");
        assert_eq!(fs::read(&b)?, b"BETA");
        assert!(stack.state().can_redo);
        Ok(())
    }

    #[test]
    fn search_walk_filters_and_truncates_under_ipc_limit() -> Result<(), Box<dyn std::error::Error>>
    {
        let tmp = tempdir()?;
        fs::write(tmp.path().join("note.rs"), "fn needle_token() {}\n")?;
        fs::write(tmp.path().join("small.txt"), "needle_token")?;
        fs::write(tmp.path().join(".hidden.rs"), "needle_token")?;
        fs::write(tmp.path().join("bin.rs"), [0u8, 1, 2, 3, 4])?;

        let cancel = AtomicBool::new(false);
        let filter = FileSearchFilter {
            request_id: 7,
            query: "NEEDLE_TOKEN".to_owned(),
            content_mode: true,
            extensions: vec![".rs".to_owned()],
            min_bytes: Some(5),
            include_hidden: false,
            limit: 50,
            ..FileSearchFilter::default()
        };
        let res = search_files_walk(tmp.path(), &filter, &cancel);
        assert_eq!(res.matches.len(), 1);
        assert_eq!(res.matches[0].name, "note.rs");
        assert_eq!(res.matches[0].line_number, Some(1));

        let mut big = FileSearchResultsPayload {
            request_id: 9,
            root_dir: tmp.path().display().to_string(),
            matches: (0..400)
                .map(|i| FileSearchMatch {
                    path: format!("/tmp/very/long/path/item_{i}.rs"),
                    name: format!("item_{i}.rs"),
                    rel_path: format!("sub/item_{i}.rs"),
                    is_dir: false,
                    size_bytes: 123,
                    modified_unix: 100,
                    line_number: Some(i),
                    snippet: Some("x".repeat(160)),
                })
                .collect(),
            total_matches: 400,
            done: true,
            ..FileSearchResultsPayload::default()
        };
        assert!(truncate_search_results_for_ipc(&mut big));
        let frame = encode_ndjson(&IpcEvent::new(
            0,
            IpcEventPayload::FilesSearchResults { results: big },
        ))?;
        assert!(frame.len() <= SAFE_SEARCH_IPC_BYTES);
        Ok(())
    }

    #[test]
    fn quicklook_v2_and_ffprobe_and_terminal_helpers() {
        assert_eq!(detect_quicklook_language(Path::new("lib.rs")), Some("rust"));
        assert_eq!(
            classify_quicklook_kind(Path::new("README.md"), false, false),
            QuickLookKind::Markdown
        );
        assert_eq!(
            classify_quicklook_kind(Path::new("clip.webm"), false, true),
            QuickLookKind::Video
        );
        assert_eq!(
            classify_quicklook_kind(Path::new("song.flac"), false, true),
            QuickLookKind::Audio
        );
        let sample = r#"{"format":{"duration":"12.4","bit_rate":"192000"},"streams":[{"codec_type":"video","codec_name":"vp9","width":1920,"height":1080},{"codec_type":"audio","codec_name":"opus","sample_rate":"48000","channels":2}]}"#;
        let meta = parse_ffprobe_json(sample).unwrap_or_default();
        assert_eq!(meta.width, Some(1920));
        assert_eq!(meta.height, Some(1080));
        assert_eq!(meta.duration_secs, Some(12));
        assert_eq!(meta.codec.as_deref(), Some("vp9"));
        assert_eq!(meta.bitrate_kbps, Some(192));
        assert_eq!(meta.sample_rate_hz, Some(48000));
        assert_eq!(meta.channels, Some(2));

        let deduped = dedupe_watch_paths(&[
            PathBuf::from("/tmp"),
            PathBuf::from("/tmp"),
            PathBuf::from("/var"),
            PathBuf::from("/usr"),
        ]);
        assert_eq!(deduped.len(), 3);

        let term = resolve_terminal_candidate(Some("kitty;rm -rf /"), |name| {
            (name == "alacritty").then(|| PathBuf::from("/usr/bin/alacritty"))
        });
        assert_eq!(
            term,
            Some(("alacritty".to_owned(), PathBuf::from("/usr/bin/alacritty")))
        );
    }
}
