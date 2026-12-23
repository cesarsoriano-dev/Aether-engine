use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fs::{self, File};
use std::io::Read;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use aether_protocol::{
    FileArchiveFormat, FileDuplicateGroup, FileDuplicatesPayload, FileGitEntryStatus,
    FileGitStatusPayload, FileTerminalCommandEntry, FileTransferSimulationPayload, IpcEvent,
    IpcEventPayload, encode_ndjson,
};

use crate::files::FilesError;

pub const MAX_SIMULATION_NODES: usize = 20_000;
pub const MAX_SIMULATION_COLLISIONS: usize = 50;
pub const MAX_DUPLICATE_SCAN_FILES: usize = 20_000;
pub const DUP_PARTIAL_HASH_BYTES: usize = 65_536;
pub const SAFE_FILES_P4_IPC_BYTES: usize = 58_000;
pub const MAX_TERMINAL_HISTORY: usize = 15;

#[must_use]
pub fn shell_quote_posix(raw: &str) -> String {
    if raw.is_empty() {
        return "''".to_owned();
    }
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('\'');
    for ch in raw.chars() {
        if ch == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(ch);
        }
    }
    out.push('\'');
    out
}

fn quote_path_list(paths: &[PathBuf]) -> String {
    paths
        .iter()
        .map(|p| shell_quote_posix(&p.to_string_lossy()))
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone)]
pub enum FileEquivalentOp {
    Copy {
        sources: Vec<PathBuf>,
        dest_dir: PathBuf,
    },
    Move {
        sources: Vec<PathBuf>,
        dest_dir: PathBuf,
    },
    Mkdir {
        path: PathBuf,
    },
    CreateFile {
        path: PathBuf,
    },
    Rename {
        from: PathBuf,
        to: PathBuf,
    },
    Trash {
        paths: Vec<PathBuf>,
    },
    DeletePermanent {
        paths: Vec<PathBuf>,
    },
    Chmod {
        path: PathBuf,
        mode_octal: String,
    },
    ArchiveCreate {
        format: FileArchiveFormat,
        output: PathBuf,
        sources: Vec<PathBuf>,
    },
    ArchiveExtract {
        archive: PathBuf,
        dest_dir: PathBuf,
    },
    BatchRename {
        pairs: Vec<(PathBuf, PathBuf)>,
    },
}

#[must_use]
pub fn format_equivalent_command(op: &FileEquivalentOp) -> String {
    match op {
        FileEquivalentOp::Copy { sources, dest_dir } => {
            format!(
                "cp -r -- {} {}",
                quote_path_list(sources),
                shell_quote_posix(&dest_dir.to_string_lossy())
            )
        }
        FileEquivalentOp::Move { sources, dest_dir } => {
            format!(
                "mv -- {} {}",
                quote_path_list(sources),
                shell_quote_posix(&dest_dir.to_string_lossy())
            )
        }
        FileEquivalentOp::Mkdir { path } => {
            format!("mkdir -p -- {}", shell_quote_posix(&path.to_string_lossy()))
        }
        FileEquivalentOp::CreateFile { path } => {
            format!("touch -- {}", shell_quote_posix(&path.to_string_lossy()))
        }
        FileEquivalentOp::Rename { from, to } => format!(
            "mv -- {} {}",
            shell_quote_posix(&from.to_string_lossy()),
            shell_quote_posix(&to.to_string_lossy())
        ),
        FileEquivalentOp::Trash { paths } => {
            format!("gio trash -- {}", quote_path_list(paths))
        }
        FileEquivalentOp::DeletePermanent { paths } => {
            format!("rm -rf -- {}", quote_path_list(paths))
        }
        FileEquivalentOp::Chmod { path, mode_octal } => format!(
            "chmod -- {} {}",
            shell_quote_posix(mode_octal),
            shell_quote_posix(&path.to_string_lossy())
        ),
        FileEquivalentOp::ArchiveCreate {
            format,
            output,
            sources,
        } => {
            let out_q = shell_quote_posix(&output.to_string_lossy());
            let srcs = quote_path_list(sources);
            match format {
                FileArchiveFormat::Zip => format!("zip -r -- {out_q} {srcs}"),
                FileArchiveFormat::TarGz => format!("tar -czf {out_q} -- {srcs}"),
                FileArchiveFormat::TarXz => format!("tar -cJf {out_q} -- {srcs}"),
                FileArchiveFormat::TarZst => format!("tar --zstd -cf {out_q} -- {srcs}"),
                FileArchiveFormat::SevenZ => format!("7z a -- {out_q} {srcs}"),
            }
        }
        FileEquivalentOp::ArchiveExtract { archive, dest_dir } => {
            let arch_q = shell_quote_posix(&archive.to_string_lossy());
            let dst_q = shell_quote_posix(&dest_dir.to_string_lossy());
            let lower = archive
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_ascii_lowercase();
            if lower.ends_with(".zip") {
                format!("unzip -- {arch_q} -d {dst_q}")
            } else if lower.ends_with(".7z") {
                format!("7z x -- {arch_q} -o{dst_q}")
            } else {
                format!("tar -xf {arch_q} -C {dst_q}")
            }
        }
        FileEquivalentOp::BatchRename { pairs } => pairs
            .iter()
            .take(8)
            .map(|(src, dst)| {
                format!(
                    "mv -- {} {}",
                    shell_quote_posix(&src.to_string_lossy()),
                    shell_quote_posix(&dst.to_string_lossy())
                )
            })
            .collect::<Vec<_>>()
            .join(" && "),
    }
}

#[derive(Debug, Default)]
pub struct FileTerminalHistory {
    entries: VecDeque<FileTerminalCommandEntry>,
}

impl FileTerminalHistory {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, label: impl Into<String>, command: String, timestamp_unix: u64) {
        if command.trim().is_empty() {
            return;
        }
        if self.entries.len() >= MAX_TERMINAL_HISTORY {
            let _ = self.entries.pop_front();
        }
        self.entries.push_back(FileTerminalCommandEntry {
            label: label.into(),
            command,
            timestamp_unix,
        });
    }

    #[must_use]
    pub fn snapshot(&self) -> Vec<FileTerminalCommandEntry> {
        self.entries.iter().rev().cloned().collect()
    }
}

struct SimAcc {
    file_count: u32,
    dir_count: u32,
    total_bytes: u64,
    visited: usize,
    truncated: bool,
}

fn walk_sim_entry(path: &Path, acc: &mut SimAcc) {
    if acc.visited >= MAX_SIMULATION_NODES {
        acc.truncated = true;
        return;
    }
    acc.visited = acc.visited.saturating_add(1);
    let Ok(meta) = fs::symlink_metadata(path) else {
        return;
    };
    if meta.is_dir() && !meta.file_type().is_symlink() {
        acc.dir_count = acc.dir_count.saturating_add(1);
        let Ok(iter) = fs::read_dir(path) else {
            return;
        };
        for item in iter.flatten() {
            if acc.visited >= MAX_SIMULATION_NODES {
                acc.truncated = true;
                return;
            }
            walk_sim_entry(&item.path(), acc);
        }
    } else {
        acc.file_count = acc.file_count.saturating_add(1);
        acc.total_bytes = acc.total_bytes.saturating_add(meta.len());
    }
}

#[must_use]
pub fn simulate_transfer_plan(
    sources: &[PathBuf],
    dest_dir: &Path,
    is_move: bool,
    free_bytes: Option<u64>,
) -> FileTransferSimulationPayload {
    let mut acc = SimAcc {
        file_count: 0,
        dir_count: 0,
        total_bytes: 0,
        visited: 0,
        truncated: false,
    };
    let mut collisions = Vec::new();
    let mut warnings = Vec::new();
    let dest_dev = fs::metadata(dest_dir).ok().map(|m| m.dev());
    let mut cross_fs_move = false;
    let mut self_descend = false;

    for src in sources {
        if let Ok(meta) = fs::symlink_metadata(src) {
            if is_move
                && let Some(d_dev) = dest_dev
                && meta.dev() != d_dev
            {
                cross_fs_move = true;
            }
            if meta.is_dir()
                && !meta.file_type().is_symlink()
                && (dest_dir == src || dest_dir.starts_with(src))
            {
                self_descend = true;
                warnings.push(format!(
                    "cannot transfer directory into itself: {}",
                    src.display()
                ));
            }
        }
        if let Some(name) = src.file_name().and_then(|n| n.to_str())
            && dest_dir.join(name).exists()
            && collisions.len() < MAX_SIMULATION_COLLISIONS
        {
            collisions.push(name.to_owned());
        }
        walk_sim_entry(src, &mut acc);
    }

    if cross_fs_move {
        warnings.push("cross-filesystem move will copy then remove source".to_owned());
    }
    let has_enough_space = if self_descend {
        false
    } else if is_move && !cross_fs_move {
        true
    } else {
        free_bytes.is_none_or(|free| free >= acc.total_bytes)
    };
    if !self_descend && !has_enough_space {
        warnings.push("insufficient free space at destination".to_owned());
    }
    let eq_op = if is_move {
        FileEquivalentOp::Move {
            sources: sources.to_vec(),
            dest_dir: dest_dir.to_path_buf(),
        }
    } else {
        FileEquivalentOp::Copy {
            sources: sources.to_vec(),
            dest_dir: dest_dir.to_path_buf(),
        }
    };
    FileTransferSimulationPayload {
        dest_dir: dest_dir.display().to_string(),
        is_move,
        file_count: acc.file_count,
        dir_count: acc.dir_count,
        total_bytes: acc.total_bytes,
        free_bytes,
        has_enough_space,
        collisions,
        warnings,
        truncated: acc.truncated,
        equivalent_command: format_equivalent_command(&eq_op),
    }
}

fn git_status_priority(code: &str) -> u8 {
    match code {
        "D" => 5,
        "R" => 4,
        "M" => 3,
        "A" => 2,
        "?" => 1,
        "!" => 0,
        _ => 0,
    }
}

fn normalize_porcelain_code(xy: &str) -> &'static str {
    if xy.contains('D') {
        "D"
    } else if xy.contains('R') || xy.contains('C') {
        "R"
    } else if xy.contains('A') {
        "A"
    } else {
        "M"
    }
}

fn parse_porcelain_entry_line(line: &str) -> Option<(&'static str, &str, bool)> {
    if let Some(rest) = line.strip_prefix("? ") {
        return Some(("?", rest.trim_end_matches('/'), true));
    }
    if let Some(rest) = line.strip_prefix("! ") {
        return Some(("!", rest.trim_end_matches('/'), false));
    }
    if line.starts_with("1 ") {
        let mut parts = line.splitn(9, ' ');
        let _ = parts.next()?;
        let xy = parts.next()?;
        for _ in 0..6 {
            let _ = parts.next()?;
        }
        let path = parts.next()?;
        return Some((normalize_porcelain_code(xy), path, false));
    }
    if line.starts_with("2 ") {
        let mut parts = line.splitn(10, ' ');
        let _ = parts.next()?;
        let xy = parts.next()?;
        for _ in 0..7 {
            let _ = parts.next()?;
        }
        let rest = parts.next()?;
        let new_path = rest.split('\t').next().unwrap_or(rest);
        return Some((normalize_porcelain_code(xy), new_path, false));
    }
    if line.starts_with("u ") {
        let mut parts = line.splitn(11, ' ');
        let _ = parts.next()?;
        for _ in 0..9 {
            let _ = parts.next()?;
        }
        let path = parts.next()?;
        return Some(("M", path, false));
    }
    None
}

#[must_use]
pub fn parse_git_status_for_dir(
    repo_root: &Path,
    target_dir: &Path,
    output: &str,
) -> FileGitStatusPayload {
    let mut branch = String::from("HEAD");
    let mut dirty_count: u32 = 0;
    let mut untracked_count: u32 = 0;
    let mut map: BTreeMap<String, &'static str> = BTreeMap::new();
    let rel_prefix = target_dir.strip_prefix(repo_root).ok();

    for line in output.lines() {
        if let Some(rest) = line.strip_prefix("# branch.head ") {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                branch = if trimmed == "(detached)" {
                    "detached".to_owned()
                } else {
                    trimmed.chars().take(64).collect()
                };
            }
            continue;
        }
        let Some((code, raw_path, is_untracked)) = parse_porcelain_entry_line(line) else {
            continue;
        };
        if is_untracked {
            untracked_count = untracked_count.saturating_add(1);
        } else if code != "!" {
            dirty_count = dirty_count.saturating_add(1);
        }
        let Some(prefix) = rel_prefix else {
            continue;
        };
        let abs_item = Path::new(raw_path);
        let Ok(sub_rel) = abs_item.strip_prefix(prefix) else {
            continue;
        };
        let Some(first_comp) = sub_rel.components().next() else {
            continue;
        };
        let child_name = first_comp.as_os_str().to_string_lossy().into_owned();
        if child_name.is_empty() {
            continue;
        }
        let replace = map
            .get(&child_name)
            .is_none_or(|prev| git_status_priority(code) > git_status_priority(prev));
        if replace {
            map.insert(child_name, code);
        }
    }

    let entries = map
        .into_iter()
        .map(|(name, code)| FileGitEntryStatus {
            name,
            code: code.to_owned(),
        })
        .collect();
    let mut payload = FileGitStatusPayload {
        dir: target_dir.display().to_string(),
        is_repo: true,
        branch,
        dirty_count,
        untracked_count,
        entries,
        truncated: false,
    };
    truncate_git_status_for_ipc(&mut payload);
    payload
}

pub fn truncate_git_status_for_ipc(payload: &mut FileGitStatusPayload) {
    while !payload.entries.is_empty() {
        let probe = IpcEvent::new(
            0,
            IpcEventPayload::FilesGitStatusReady {
                status: payload.clone(),
            },
        );
        if encode_ndjson(&probe).is_ok_and(|f| f.len() <= SAFE_FILES_P4_IPC_BYTES) {
            break;
        }
        let _ = payload.entries.pop();
        payload.truncated = true;
    }
}

pub fn compute_blake3_hex(path: &Path) -> Result<String, FilesError> {
    let mut file = File::open(path).map_err(|source| FilesError::Io {
        path: path.display().to_string(),
        source,
    })?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; DUP_PARTIAL_HASH_BYTES];
    loop {
        let n = file.read(&mut buf).map_err(|source| FilesError::Io {
            path: path.display().to_string(),
            source,
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

fn compute_partial_blake3_hex(path: &Path) -> Option<String> {
    let mut file = File::open(path).ok()?;
    let mut buf = vec![0u8; DUP_PARTIAL_HASH_BYTES];
    let n = file.read(&mut buf).ok()?;
    Some(blake3::hash(&buf[..n]).to_hex().to_string())
}

fn collect_size_buckets(
    dir: &Path,
    include_hidden: bool,
    min_bytes: u64,
    cancel_flag: &AtomicBool,
    buckets: &mut HashMap<u64, Vec<PathBuf>>,
    seen: &mut usize,
) -> (bool, bool) {
    if cancel_flag.load(Ordering::SeqCst) {
        return (true, false);
    }
    if *seen >= MAX_DUPLICATE_SCAN_FILES {
        return (false, true);
    }
    let Ok(iter) = fs::read_dir(dir) else {
        return (false, false);
    };
    let mut truncated = false;
    for item in iter.flatten() {
        if cancel_flag.load(Ordering::SeqCst) {
            return (true, truncated);
        }
        if *seen >= MAX_DUPLICATE_SCAN_FILES {
            return (false, true);
        }
        let name = item.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') && !include_hidden {
            continue;
        }
        let path = item.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            let (canc, sub_trunc) =
                collect_size_buckets(&path, include_hidden, min_bytes, cancel_flag, buckets, seen);
            truncated |= sub_trunc;
            if canc {
                return (true, truncated);
            }
        } else if meta.is_file() {
            *seen = seen.saturating_add(1);
            let len = meta.len();
            if len >= min_bytes {
                buckets.entry(len).or_default().push(path);
            }
        }
    }
    (false, truncated)
}

fn finalize_duplicates_payload(
    request_id: u64,
    root: &Path,
    mut groups: Vec<FileDuplicateGroup>,
    truncated: bool,
    cancelled: bool,
) -> FileDuplicatesPayload {
    groups.sort_by(|a, b| {
        let ra = a
            .size_bytes
            .saturating_mul(u64::try_from(a.paths.len().saturating_sub(1)).unwrap_or(0));
        let rb = b
            .size_bytes
            .saturating_mul(u64::try_from(b.paths.len().saturating_sub(1)).unwrap_or(0));
        rb.cmp(&ra).then_with(|| a.blake3.cmp(&b.blake3))
    });
    let recoverable_bytes = groups.iter().fold(0u64, |acc, g| {
        acc.saturating_add(
            g.size_bytes
                .saturating_mul(u64::try_from(g.paths.len().saturating_sub(1)).unwrap_or(0)),
        )
    });
    let mut payload = FileDuplicatesPayload {
        request_id,
        root_dir: root.display().to_string(),
        groups,
        recoverable_bytes,
        truncated,
        done: true,
        cancelled,
        error: None,
    };
    while !payload.groups.is_empty() {
        let probe = IpcEvent::new(
            0,
            IpcEventPayload::FilesDuplicatesFound {
                duplicates: payload.clone(),
            },
        );
        if encode_ndjson(&probe).is_ok_and(|f| f.len() <= SAFE_FILES_P4_IPC_BYTES) {
            break;
        }
        let _ = payload.groups.pop();
        payload.truncated = true;
    }
    payload
}

pub fn find_duplicates_blake3(
    request_id: u64,
    root: &Path,
    include_hidden: bool,
    min_bytes: u64,
    cancel_flag: &AtomicBool,
) -> FileDuplicatesPayload {
    let min_eff = min_bytes.max(1);
    let mut size_buckets: HashMap<u64, Vec<PathBuf>> = HashMap::new();
    let mut seen = 0usize;
    let (cancelled, truncated) = collect_size_buckets(
        root,
        include_hidden,
        min_eff,
        cancel_flag,
        &mut size_buckets,
        &mut seen,
    );
    if cancelled {
        return finalize_duplicates_payload(request_id, root, Vec::new(), truncated, true);
    }

    let mut groups = Vec::new();
    for (size_bytes, candidates) in size_buckets {
        if candidates.len() < 2 {
            continue;
        }
        let mut partial_map: HashMap<String, Vec<PathBuf>> = HashMap::new();
        for path in candidates {
            if cancel_flag.load(Ordering::SeqCst) {
                return finalize_duplicates_payload(request_id, root, groups, truncated, true);
            }
            if let Some(ph) = compute_partial_blake3_hex(&path) {
                partial_map.entry(ph).or_default().push(path);
            }
        }
        for (_, partial_group) in partial_map {
            if partial_group.len() < 2 {
                continue;
            }
            let mut full_map: HashMap<String, Vec<String>> = HashMap::new();
            for path in partial_group {
                if cancel_flag.load(Ordering::SeqCst) {
                    return finalize_duplicates_payload(request_id, root, groups, truncated, true);
                }
                if let Ok(fh) = compute_blake3_hex(&path) {
                    full_map
                        .entry(fh)
                        .or_default()
                        .push(path.display().to_string());
                }
            }
            for (blake3, mut paths) in full_map {
                if paths.len() >= 2 {
                    paths.sort();
                    groups.push(FileDuplicateGroup {
                        blake3,
                        size_bytes,
                        paths,
                    });
                }
            }
        }
    }
    finalize_duplicates_payload(request_id, root, groups, truncated, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn shell_quote_and_equivalent_commands_escape_safely() {
        assert_eq!(shell_quote_posix("plain"), "'plain'");
        assert_eq!(shell_quote_posix("a b"), "'a b'");
        assert_eq!(
            shell_quote_posix("it's $HOME `id`\nñ"),
            "'it'\\''s $HOME `id`\nñ'"
        );

        let copy_cmd = format_equivalent_command(&FileEquivalentOp::Copy {
            sources: vec![PathBuf::from("/tmp/my file's.txt")],
            dest_dir: PathBuf::from("/tmp/dest $dir"),
        });
        assert_eq!(
            copy_cmd,
            "cp -r -- '/tmp/my file'\\''s.txt' '/tmp/dest $dir'"
        );

        let chmod_cmd = format_equivalent_command(&FileEquivalentOp::Chmod {
            path: PathBuf::from("/tmp/a.sh"),
            mode_octal: "0755".to_owned(),
        });
        assert_eq!(chmod_cmd, "chmod -- '0755' '/tmp/a.sh'");

        let tar_cmd = format_equivalent_command(&FileEquivalentOp::ArchiveCreate {
            format: FileArchiveFormat::TarZst,
            output: PathBuf::from("/tmp/out.tar.zst"),
            sources: vec![PathBuf::from("/tmp/dir")],
        });
        assert_eq!(tar_cmd, "tar --zstd -cf '/tmp/out.tar.zst' -- '/tmp/dir'");

        let batch_cmd = format_equivalent_command(&FileEquivalentOp::BatchRename {
            pairs: vec![
                (PathBuf::from("/tmp/a"), PathBuf::from("/tmp/b")),
                (PathBuf::from("/tmp/c"), PathBuf::from("/tmp/d")),
            ],
        });
        assert_eq!(
            batch_cmd,
            "mv -- '/tmp/a' '/tmp/b' && mv -- '/tmp/c' '/tmp/d'"
        );
    }

    #[test]
    fn simulate_transfer_detects_collisions_space_and_self_descend()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempdir()?;
        let src_dir = tmp.path().join("src");
        let dst_dir = tmp.path().join("dst");
        fs::create_dir_all(&src_dir)?;
        fs::create_dir_all(&dst_dir)?;
        fs::write(src_dir.join("a.bin"), vec![1u8; 100])?;
        fs::write(dst_dir.join("src"), b"collision")?;

        let sim = simulate_transfer_plan(std::slice::from_ref(&src_dir), &dst_dir, false, Some(50));
        assert_eq!(sim.file_count, 1);
        assert_eq!(sim.dir_count, 1);
        assert_eq!(sim.total_bytes, 100);
        assert!(!sim.has_enough_space);
        assert_eq!(sim.collisions, vec!["src"]);

        let ok_sim =
            simulate_transfer_plan(std::slice::from_ref(&src_dir), &dst_dir, false, Some(1000));
        assert!(ok_sim.has_enough_space);

        let sub = src_dir.join("nested");
        fs::create_dir_all(&sub)?;
        let self_sim = simulate_transfer_plan(&[src_dir], &sub, false, Some(10_000));
        assert!(!self_sim.has_enough_space);
        assert!(self_sim.warnings.iter().any(|w| w.contains("into itself")));
        Ok(())
    }

    #[test]
    fn duplicates_pipeline_distinguishes_partial_collisions_and_truncates()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempdir()?;
        let mut head_a = vec![b'A'; DUP_PARTIAL_HASH_BYTES];
        head_a.extend_from_slice(b"TAIL_ONE");
        let mut head_b = vec![b'A'; DUP_PARTIAL_HASH_BYTES];
        head_b.extend_from_slice(b"TAIL_TWO");
        let uniq = vec![b'U'; 17];

        fs::write(tmp.path().join("dup1.bin"), &head_a)?;
        fs::write(tmp.path().join("dup2.bin"), &head_a)?;
        fs::write(tmp.path().join("diff_tail.bin"), &head_b)?;
        fs::write(tmp.path().join("unique.bin"), &uniq)?;
        fs::write(tmp.path().join("empty.bin"), b"")?;

        let cancel = AtomicBool::new(false);
        let res = find_duplicates_blake3(42, tmp.path(), false, 1, &cancel);
        assert_eq!(res.groups.len(), 1);
        assert_eq!(res.groups[0].paths.len(), 2);
        assert_eq!(
            res.recoverable_bytes,
            u64::try_from(head_a.len()).unwrap_or(0)
        );
        assert!(!res.cancelled);

        let cancelled_flag = AtomicBool::new(true);
        let cres = find_duplicates_blake3(43, tmp.path(), false, 1, &cancelled_flag);
        assert!(cres.cancelled);
        assert!(cres.groups.is_empty());

        let big_groups: Vec<FileDuplicateGroup> = (0..400)
            .map(|i| FileDuplicateGroup {
                blake3: format!("{i:064x}"),
                size_bytes: 1000,
                paths: vec![
                    format!("/tmp/very/long/duplicate/path/a_{i}.bin"),
                    format!("/tmp/very/long/duplicate/path/b_{i}.bin"),
                ],
            })
            .collect();
        let truncated = finalize_duplicates_payload(99, tmp.path(), big_groups, false, false);
        assert!(truncated.truncated);
        let frame = encode_ndjson(&IpcEvent::new(
            0,
            IpcEventPayload::FilesDuplicatesFound {
                duplicates: truncated,
            },
        ))?;
        assert!(frame.len() <= SAFE_FILES_P4_IPC_BYTES);
        Ok(())
    }

    #[test]
    fn git_status_parser_maps_direct_and_nested_entries() {
        let output = "\
# branch.head feat/test\n\
1 .M N... 100644 100644 100644 abc def src/lib.rs\n\
1 A. N... 000000 100644 100644 abc def src/sub/new.rs\n\
? src/sub/untracked.txt\n\
? root_new.md\n";
        let root = Path::new("/repo");
        let status = parse_git_status_for_dir(root, Path::new("/repo/src"), output);
        assert!(status.is_repo);
        assert_eq!(status.branch, "feat/test");
        assert_eq!(status.dirty_count, 2);
        assert_eq!(status.untracked_count, 2);
        let map: HashMap<String, String> = status
            .entries
            .into_iter()
            .map(|e| (e.name, e.code))
            .collect();
        assert_eq!(map.get("lib.rs").map(String::as_str), Some("M"));
        assert_eq!(map.get("sub").map(String::as_str), Some("A"));
        assert!(!map.contains_key("root_new.md"));
    }
}
