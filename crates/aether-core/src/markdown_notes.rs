use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};

use aether_protocol::{MarkdownNoteTask, MarkdownTaskItem};
use thiserror::Error;

use crate::storage::write_atomic;

pub const MAX_MARKDOWN_NOTES_BYTES: usize = 256 * 1024;
pub const MAX_MARKDOWN_TASK_TEXT_LEN: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MarkdownNotesError {
    #[error("markdown notes path must not be empty or contain control characters")]
    InvalidPath,
    #[error("markdown notes path must use a .md extension")]
    InvalidExtension,
    #[error("markdown notes path must not traverse parent directories")]
    PathTraversal,
    #[error("markdown notes path contains a disallowed symlink component: {0}")]
    SymlinkRejected(PathBuf),
    #[error("markdown notes path is outside allowed user directories: {0}")]
    OutsideAllowedRoots(PathBuf),
    #[error("markdown notes file exceeds {MAX_MARKDOWN_NOTES_BYTES} byte limit ({0} bytes)")]
    FileTooLarge(usize),
    #[error("markdown notes I/O error: {0}")]
    Io(String),
}

#[must_use]
pub fn default_allowed_notes_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for key in ["HOME", "XDG_DATA_HOME", "XDG_CONFIG_HOME", "XDG_STATE_HOME"] {
        if let Ok(val) = env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() {
                let candidate = PathBuf::from(trimmed);
                if candidate.is_absolute() && !roots.contains(&candidate) {
                    roots.push(candidate);
                }
            }
        }
    }
    roots
}

fn split_line_and_ending(segment: &str) -> (&str, &str) {
    if let Some(stripped) = segment.strip_suffix("\r\n") {
        (stripped, "\r\n")
    } else if let Some(stripped) = segment.strip_suffix('\n') {
        (stripped, "\n")
    } else {
        (segment, "")
    }
}

fn split_lines_preserving_endings(content: &str) -> Vec<&str> {
    if content.is_empty() {
        return Vec::new();
    }
    let mut lines = Vec::new();
    let mut start = 0usize;
    let bytes = content.as_bytes();
    let mut idx = 0usize;
    while idx < bytes.len() {
        if bytes[idx] == b'\n' {
            lines.push(&content[start..=idx]);
            start = idx + 1;
        }
        idx += 1;
    }
    if start < bytes.len() {
        lines.push(&content[start..]);
    }
    lines
}

struct ParsedTaskParts<'a> {
    indent: &'a str,
    marker: char,
    checked: bool,
    text: &'a str,
}

fn parse_task_line(line: &str) -> Option<ParsedTaskParts<'_>> {
    let indent_len = line
        .bytes()
        .take_while(|b| *b == b' ' || *b == b'\t')
        .count();
    let indent = line.get(..indent_len)?;
    let rest = line.get(indent_len..)?;
    let mut chars = rest.chars();
    let marker = chars.next()?;
    if marker != '-' && marker != '*' {
        return None;
    }
    let after_marker = chars.as_str();
    let after_space = after_marker.strip_prefix(' ')?;
    let (checked, text) = if let Some(t) = after_space.strip_prefix("[ ] ") {
        (false, t)
    } else if let Some(t) = after_space.strip_prefix("[x] ") {
        (true, t)
    } else {
        let t = after_space.strip_prefix("[X] ")?;
        (true, t)
    };
    Some(ParsedTaskParts {
        indent,
        marker,
        checked,
        text,
    })
}

fn code_fence_marker(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim_start_matches([' ', '\t']);
    let mut chars = trimmed.chars();
    let first = chars.next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let count = 1 + chars.take_while(|c| *c == first).count();
    if count >= 3 {
        Some((first, count))
    } else {
        None
    }
}

fn update_fence_state(line: &str, active: &mut Option<(char, usize)>) -> bool {
    if let Some((ch, len)) = code_fence_marker(line) {
        match *active {
            None => {
                *active = Some((ch, len));
                return true;
            }
            Some((open_ch, open_len)) if ch == open_ch && len >= open_len => {
                *active = None;
                return true;
            }
            Some(_) => return true,
        }
    }
    active.is_some()
}

fn indent_to_spaces(indent: &str) -> u8 {
    let total: usize = indent.bytes().map(|b| if b == b'\t' { 2 } else { 1 }).sum();
    u8::try_from(total).unwrap_or(u8::MAX)
}

#[must_use]
pub fn parse_markdown_tasks(content: &str) -> Vec<MarkdownNoteTask> {
    let mut active_fence = None;
    split_lines_preserving_endings(content)
        .into_iter()
        .enumerate()
        .filter_map(|(line_index, segment)| {
            let (line, _) = split_line_and_ending(segment);
            if update_fence_state(line, &mut active_fence) {
                return None;
            }
            let parts = parse_task_line(line)?;
            Some(MarkdownNoteTask {
                line_index,
                indent: parts.indent.to_owned(),
                text: parts.text.to_owned(),
                checked: parts.checked,
            })
        })
        .collect()
}

#[must_use]
pub fn parse_markdown_task_items(content: &str) -> Vec<MarkdownTaskItem> {
    parse_markdown_tasks(content)
        .into_iter()
        .map(|task| MarkdownTaskItem {
            line_index: task.line_index,
            indent_spaces: indent_to_spaces(&task.indent),
            checked: task.checked,
            text: task.text,
        })
        .collect()
}

#[must_use]
pub fn toggle_markdown_checkbox(content: &str, line_index: usize) -> Option<String> {
    let segments = split_lines_preserving_endings(content);
    let mut active_fence = None;
    for (idx, seg) in segments.iter().enumerate() {
        let (line, _) = split_line_and_ending(seg);
        let in_fence = update_fence_state(line, &mut active_fence);
        if idx == line_index && in_fence {
            return None;
        }
    }
    let target_segment = *segments.get(line_index)?;
    let (line, ending) = split_line_and_ending(target_segment);
    let parts = parse_task_line(line)?;
    let next_box = if parts.checked { "[ ]" } else { "[x]" };
    let replacement = format!(
        "{}{} {} {}{}",
        parts.indent, parts.marker, next_box, parts.text, ending
    );
    let mut out = String::with_capacity(content.len());
    for (idx, seg) in segments.into_iter().enumerate() {
        if idx == line_index {
            out.push_str(&replacement);
        } else {
            out.push_str(seg);
        }
    }
    Some(out)
}

#[must_use]
pub fn sanitize_markdown_task_text(raw: &str) -> String {
    raw.chars()
        .filter(|ch| !ch.is_control())
        .take(MAX_MARKDOWN_TASK_TEXT_LEN)
        .collect::<String>()
        .trim()
        .to_owned()
}

#[must_use]
pub fn detect_line_ending(content: &str) -> &'static str {
    if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

#[must_use]
pub fn append_markdown_task(content: &str, text: &str) -> String {
    let clean = sanitize_markdown_task_text(text);
    if clean.is_empty() {
        return content.to_owned();
    }
    let eol = detect_line_ending(content);
    if content.is_empty() {
        return format!("- [ ] {clean}{eol}");
    }
    let mut out = String::with_capacity(content.len() + clean.len() + 12);
    out.push_str(content);
    if !out.ends_with('\n') {
        out.push_str(eol);
    }
    out.push_str("- [ ] ");
    out.push_str(&clean);
    out.push_str(eol);
    out
}

pub fn append_markdown_task_checked(
    content: &str,
    text: &str,
) -> Result<String, MarkdownNotesError> {
    let clean = sanitize_markdown_task_text(text);
    if clean.is_empty() {
        return Err(MarkdownNotesError::InvalidPath);
    }
    let next = append_markdown_task(content, &clean);
    if next.len() > MAX_MARKDOWN_NOTES_BYTES {
        return Err(MarkdownNotesError::FileTooLarge(next.len()));
    }
    Ok(next)
}

fn expand_tilde(raw: &str, allowed_roots: &[PathBuf]) -> PathBuf {
    if let Some(rest) = raw.strip_prefix("~/")
        && let Some(home) = allowed_roots.first()
    {
        return home.join(rest);
    }
    PathBuf::from(raw)
}

fn check_no_symlinks_in_components(path: &Path) -> Result<(), MarkdownNotesError> {
    let mut cursor = PathBuf::new();
    for comp in path.components() {
        cursor.push(comp.as_os_str());
        if matches!(comp, Component::RootDir) {
            continue;
        }
        match fs::symlink_metadata(&cursor) {
            Ok(meta) => {
                if meta.file_type().is_symlink() {
                    return Err(MarkdownNotesError::SymlinkRejected(cursor));
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => break,
            Err(err) => return Err(MarkdownNotesError::Io(err.to_string())),
        }
    }
    Ok(())
}

pub fn validate_markdown_notes_path(
    raw: &str,
    allowed_roots: &[PathBuf],
) -> Result<PathBuf, MarkdownNotesError> {
    if raw.chars().any(char::is_control) {
        return Err(MarkdownNotesError::InvalidPath);
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(MarkdownNotesError::InvalidPath);
    }
    let expanded = expand_tilde(trimmed, allowed_roots);
    if !expanded.is_absolute() {
        return Err(MarkdownNotesError::InvalidPath);
    }
    if expanded
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return Err(MarkdownNotesError::PathTraversal);
    }
    let is_md = expanded
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"));
    if !is_md {
        return Err(MarkdownNotesError::InvalidExtension);
    }
    check_no_symlinks_in_components(&expanded)?;
    let under_allowed = allowed_roots.iter().any(|root| {
        if expanded.starts_with(root) {
            return true;
        }
        if let Ok(canon_root) = fs::canonicalize(root)
            && expanded.starts_with(&canon_root)
        {
            return true;
        }
        false
    });
    if !under_allowed {
        return Err(MarkdownNotesError::OutsideAllowedRoots(expanded));
    }
    Ok(expanded)
}

pub fn validate_markdown_note_path(
    candidate: &Path,
    allowed_root: &Path,
) -> Result<PathBuf, MarkdownNotesError> {
    let raw = candidate.to_str().ok_or(MarkdownNotesError::InvalidPath)?;
    validate_markdown_notes_path(raw, &[allowed_root.to_path_buf()])
}

pub fn read_markdown_notes_bounded(
    path: &Path,
    allowed_roots: &[PathBuf],
) -> Result<String, MarkdownNotesError> {
    let raw_str = path.to_str().ok_or(MarkdownNotesError::InvalidPath)?;
    let validated = validate_markdown_notes_path(raw_str, allowed_roots)?;
    let meta = fs::symlink_metadata(&validated).map_err(|err| {
        MarkdownNotesError::Io(format!("failed to stat {}: {err}", validated.display()))
    })?;
    if meta.file_type().is_symlink() {
        return Err(MarkdownNotesError::SymlinkRejected(validated));
    }
    let len = usize::try_from(meta.len()).unwrap_or(usize::MAX);
    if len > MAX_MARKDOWN_NOTES_BYTES {
        return Err(MarkdownNotesError::FileTooLarge(len));
    }
    let bytes = fs::read(&validated).map_err(|err| {
        MarkdownNotesError::Io(format!("failed to read {}: {err}", validated.display()))
    })?;
    if bytes.len() > MAX_MARKDOWN_NOTES_BYTES {
        return Err(MarkdownNotesError::FileTooLarge(bytes.len()));
    }
    String::from_utf8(bytes)
        .map_err(|err| MarkdownNotesError::Io(format!("invalid UTF-8 markdown: {err}")))
}

pub fn write_markdown_notes_atomic(
    path: &Path,
    content: &str,
    allowed_roots: &[PathBuf],
) -> Result<[u8; 32], MarkdownNotesError> {
    let raw_str = path.to_str().ok_or(MarkdownNotesError::InvalidPath)?;
    let validated = validate_markdown_notes_path(raw_str, allowed_roots)?;
    if content.len() > MAX_MARKDOWN_NOTES_BYTES {
        return Err(MarkdownNotesError::FileTooLarge(content.len()));
    }
    write_atomic(&validated, content.as_bytes())
        .map_err(|err| MarkdownNotesError::Io(err.to_string()))?;
    Ok(*blake3::hash(content.as_bytes()).as_bytes())
}

#[must_use]
pub fn blake3_markdown_hash(content: &str) -> [u8; 32] {
    *blake3::hash(content.as_bytes()).as_bytes()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn parses_mixed_tasks_preserving_indices_and_indentation() {
        let doc = "# Daily Notes\n\n- [ ] Buy milk\n  - [x] Nested done\n* [X] Starred done\nRegular text\n- Plain bullet\n";
        let tasks = parse_markdown_tasks(doc);
        assert_eq!(
            tasks,
            vec![
                MarkdownNoteTask {
                    line_index: 2,
                    indent: String::new(),
                    text: "Buy milk".to_owned(),
                    checked: false,
                },
                MarkdownNoteTask {
                    line_index: 3,
                    indent: "  ".to_owned(),
                    text: "Nested done".to_owned(),
                    checked: true,
                },
                MarkdownNoteTask {
                    line_index: 4,
                    indent: String::new(),
                    text: "Starred done".to_owned(),
                    checked: true,
                },
            ]
        );
    }

    #[test]
    fn toggles_checkbox_non_destructively_preserving_crlf_and_marker() {
        let doc = "# Header\r\n  * [ ] Task one\r\n- [X] Task two\r\nFooter line";
        let toggled_first = toggle_markdown_checkbox(doc, 1);
        assert_eq!(
            toggled_first.as_deref(),
            Some("# Header\r\n  * [x] Task one\r\n- [X] Task two\r\nFooter line")
        );
        let toggled_second = toggle_markdown_checkbox(doc, 2);
        assert_eq!(
            toggled_second.as_deref(),
            Some("# Header\r\n  * [ ] Task one\r\n- [ ] Task two\r\nFooter line")
        );
        assert_eq!(toggle_markdown_checkbox(doc, 0), None);
        assert_eq!(toggle_markdown_checkbox(doc, 99), None);
    }

    #[test]
    fn appends_task_preserving_crlf_and_lf() {
        assert_eq!(append_markdown_task("", "New item"), "- [ ] New item\n");
        assert_eq!(
            append_markdown_task("# Title\r\n- [x] Done", "Next"),
            "# Title\r\n- [x] Done\r\n- [ ] Next\r\n"
        );
        assert_eq!(
            append_markdown_task("# Title\n- [x] Done\n", "Next\nignored"),
            "# Title\n- [x] Done\n- [ ] Nextignored\n"
        );
    }

    #[test]
    fn rejects_symlinks_oversize_and_outside_roots() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("home");
        fs::create_dir_all(&root)?;
        let roots = vec![root.clone()];

        let real_md = root.join("notes.md");
        fs::write(&real_md, "- [ ] Real\n")?;
        let link_md = root.join("link.md");
        symlink(&real_md, &link_md)?;

        assert!(matches!(
            validate_markdown_notes_path(link_md.to_str().unwrap_or(""), &roots),
            Err(MarkdownNotesError::SymlinkRejected(_))
        ));

        let outside = tmp.path().join("outside.md");
        fs::write(&outside, "- [ ] Outside\n")?;
        assert!(matches!(
            validate_markdown_notes_path(outside.to_str().unwrap_or(""), &roots),
            Err(MarkdownNotesError::OutsideAllowedRoots(_))
        ));

        let wrong_ext = root.join("notes.txt");
        assert!(matches!(
            validate_markdown_notes_path(wrong_ext.to_str().unwrap_or(""), &roots),
            Err(MarkdownNotesError::InvalidExtension)
        ));

        let huge_md = root.join("huge.md");
        fs::write(&huge_md, vec![b'a'; MAX_MARKDOWN_NOTES_BYTES + 1])?;
        assert!(matches!(
            read_markdown_notes_bounded(&huge_md, &roots),
            Err(MarkdownNotesError::FileTooLarge(_))
        ));

        let hash = write_markdown_notes_atomic(&real_md, "- [x] Updated\n", &roots)?;
        assert_eq!(hash, blake3_markdown_hash("- [x] Updated\n"));
        assert_eq!(
            read_markdown_notes_bounded(&real_md, &roots)?,
            "- [x] Updated\n"
        );
        Ok(())
    }

    #[test]
    fn preserves_obsidian_frontmatter_and_wikilinks_on_toggle() {
        let doc = "---\ntitle: Daily\ntags: [aether, linux]\n---\n\n# Tasks\n- [ ] Review [[Architecture]]\n- [x] Ship [[Release Notes]]\n";
        let toggled = toggle_markdown_checkbox(doc, 6);
        assert_eq!(
            toggled.as_deref(),
            Some(
                "---\ntitle: Daily\ntags: [aether, linux]\n---\n\n# Tasks\n- [x] Review [[Architecture]]\n- [x] Ship [[Release Notes]]\n"
            )
        );
    }

    #[test]
    fn ignores_tasks_inside_fenced_code_blocks() {
        let doc = "# Notes\n- [ ] Real task\n```markdown\n- [ ] Inside backticks\n```\n~~~\n* [x] Inside tildes\n~~~\n- [ ] After fence\n";
        let items = parse_markdown_task_items(doc);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].line_index, 1);
        assert_eq!(items[0].text, "Real task");
        assert_eq!(items[1].line_index, 8);
        assert_eq!(items[1].text, "After fence");
        assert_eq!(toggle_markdown_checkbox(doc, 3), None);
        assert_eq!(toggle_markdown_checkbox(doc, 6), None);
        assert!(toggle_markdown_checkbox(doc, 1).is_some());
    }

    #[test]
    fn accepts_markdown_extension_rejects_traversal_and_empty_append()
    -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("vault");
        fs::create_dir_all(&root)?;
        let note = root.join("inbox.markdown");
        assert_eq!(validate_markdown_note_path(&note, &root)?, note);

        let traversal = root.join("../escape.md");
        assert!(matches!(
            validate_markdown_note_path(&traversal, &root),
            Err(MarkdownNotesError::PathTraversal)
        ));
        assert!(append_markdown_task_checked("# Title\n", "  \n\t\x07").is_err());
        let appended = append_markdown_task_checked("# Title\n", "Buy\nCoffee")?;
        assert_eq!(appended, "# Title\n- [ ] BuyCoffee\n");
        let nested = parse_markdown_task_items("  - [ ] Two spaces\n\t- [x] One tab\n");
        assert_eq!(nested[0].indent_spaces, 2);
        assert_eq!(nested[1].indent_spaces, 2);
        Ok(())
    }
}
