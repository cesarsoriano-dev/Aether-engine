use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use aether_core::{
    MarkdownNotesError, append_markdown_task_checked, blake3_markdown_hash,
    parse_markdown_task_items, read_markdown_notes_bounded, toggle_markdown_checkbox,
    validate_markdown_notes_path, write_markdown_notes_atomic,
};
use aether_protocol::QuickNotesMarkdownState;

#[derive(Default)]
struct SyncInner {
    active_path: Option<PathBuf>,
    last_written_hash: Option<[u8; 32]>,
    watcher_active: bool,
}

#[derive(Default)]
pub struct NotesSyncController {
    inner: Mutex<SyncInner>,
}

impl NotesSyncController {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_watcher_active(&self) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .watcher_active
    }

    pub fn active_path(&self) -> Option<PathBuf> {
        self.inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .active_path
            .clone()
    }

    pub fn record_write_hash(&self, hash: [u8; 32]) {
        self.inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .last_written_hash = Some(hash);
    }

    pub fn should_suppress_event(&self, incoming_hash: [u8; 32]) -> bool {
        self.inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .last_written_hash
            .is_some_and(|prev| prev == incoming_hash)
    }

    pub fn link_file(
        &self,
        raw_path: &str,
        allowed_roots: &[PathBuf],
    ) -> Result<QuickNotesMarkdownState, MarkdownNotesError> {
        let validated = validate_markdown_notes_path(raw_path, allowed_roots)?;
        let content = if validated.exists() {
            read_markdown_notes_bounded(&validated, allowed_roots)?
        } else {
            let _ = write_markdown_notes_atomic(&validated, "", allowed_roots)?;
            String::new()
        };
        let hash = blake3_markdown_hash(&content);
        {
            let mut guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
            guard.active_path = Some(validated.clone());
            guard.last_written_hash = Some(hash);
            guard.watcher_active = true;
        }
        Ok(build_state(Some(&validated), &content))
    }

    pub fn unlink(&self) -> QuickNotesMarkdownState {
        let mut guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        guard.active_path = None;
        guard.last_written_hash = None;
        guard.watcher_active = false;
        QuickNotesMarkdownState {
            external_path: None,
            synced: false,
            raw_markdown: String::new(),
            tasks: Vec::new(),
            last_error: None,
        }
    }

    pub fn toggle_task(
        &self,
        line_index: usize,
        allowed_roots: &[PathBuf],
    ) -> Result<QuickNotesMarkdownState, MarkdownNotesError> {
        let path = self.active_path().ok_or(MarkdownNotesError::InvalidPath)?;
        let current = read_markdown_notes_bounded(&path, allowed_roots)?;
        let next = toggle_markdown_checkbox(&current, line_index)
            .ok_or(MarkdownNotesError::InvalidPath)?;
        let next_hash = blake3_markdown_hash(&next);
        self.record_write_hash(next_hash);
        let _ = write_markdown_notes_atomic(&path, &next, allowed_roots)?;
        Ok(build_state(Some(&path), &next))
    }

    pub fn add_task(
        &self,
        text: &str,
        allowed_roots: &[PathBuf],
    ) -> Result<QuickNotesMarkdownState, MarkdownNotesError> {
        let path = self.active_path().ok_or(MarkdownNotesError::InvalidPath)?;
        let current = if path.exists() {
            read_markdown_notes_bounded(&path, allowed_roots)?
        } else {
            String::new()
        };
        let next = append_markdown_task_checked(&current, text)?;
        let next_hash = blake3_markdown_hash(&next);
        self.record_write_hash(next_hash);
        let _ = write_markdown_notes_atomic(&path, &next, allowed_roots)?;
        Ok(build_state(Some(&path), &next))
    }

    pub fn reload_on_external_event(
        &self,
        allowed_roots: &[PathBuf],
    ) -> Result<Option<QuickNotesMarkdownState>, MarkdownNotesError> {
        let Some(path) = self.active_path() else {
            return Ok(None);
        };
        let content = read_markdown_notes_bounded(&path, allowed_roots)?;
        let incoming_hash = blake3_markdown_hash(&content);
        if self.should_suppress_event(incoming_hash) {
            return Ok(None);
        }
        self.record_write_hash(incoming_hash);
        Ok(Some(build_state(Some(&path), &content)))
    }
}

fn build_state(path: Option<&Path>, content: &str) -> QuickNotesMarkdownState {
    QuickNotesMarkdownState {
        external_path: path.map(|p| p.to_string_lossy().into_owned()),
        synced: true,
        raw_markdown: content.to_owned(),
        tasks: parse_markdown_task_items(content),
        last_error: None,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use aether_core::MAX_MARKDOWN_NOTES_BYTES;

    use super::*;

    #[test]
    fn reloads_on_external_atomic_rename_save() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().to_path_buf();
        let note = root.join("daily.md");
        fs::write(&note, "- [ ] First\n")?;

        let ctrl = NotesSyncController::new();
        let initial = ctrl.link_file(&note.to_string_lossy(), std::slice::from_ref(&root))?;
        assert_eq!(initial.tasks.len(), 1);
        assert!(ctrl.is_watcher_active());

        let staging = root.join("daily.md.tmp");
        fs::write(&staging, "- [ ] First\n- [x] From editor\n")?;
        fs::rename(&staging, &note)?;

        let reloaded = ctrl
            .reload_on_external_event(&[root])?
            .ok_or("expected reload on external atomic rename")?;
        assert_eq!(reloaded.tasks.len(), 2);
        assert!(reloaded.tasks[1].checked);
        Ok(())
    }

    #[test]
    fn suppresses_self_write_reload_via_blake3_hash() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().to_path_buf();
        let note = root.join("todo.md");
        fs::write(&note, "- [ ] Alpha\n")?;

        let ctrl = NotesSyncController::new();
        let _ = ctrl.link_file(&note.to_string_lossy(), std::slice::from_ref(&root))?;
        let toggled = ctrl.toggle_task(0, std::slice::from_ref(&root))?;
        assert!(toggled.tasks[0].checked);

        let suppressed = ctrl.reload_on_external_event(&[root])?;
        assert!(suppressed.is_none());
        Ok(())
    }

    #[test]
    fn unlink_tears_down_watcher_and_clears_state() -> Result<(), Box<dyn std::error::Error>> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().to_path_buf();
        let note = root.join("inbox.md");
        fs::write(&note, "- [ ] Task\n")?;

        let ctrl = NotesSyncController::new();
        let _ = ctrl.link_file(&note.to_string_lossy(), std::slice::from_ref(&root))?;
        assert!(ctrl.is_watcher_active());

        let unlinked = ctrl.unlink();
        assert!(!ctrl.is_watcher_active());
        assert!(ctrl.active_path().is_none());
        assert!(unlinked.external_path.is_none());
        assert!(!unlinked.synced);
        assert!(ctrl.reload_on_external_event(&[root])?.is_none());
        Ok(())
    }

    #[test]
    fn rejects_oversize_markdown_file_on_link_and_reload() -> Result<(), Box<dyn std::error::Error>>
    {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().to_path_buf();
        let note = root.join("big.md");
        fs::write(&note, vec![b'x'; MAX_MARKDOWN_NOTES_BYTES + 1])?;

        let ctrl = NotesSyncController::new();
        let res = ctrl.link_file(&note.to_string_lossy(), &[root]);
        assert!(matches!(res, Err(MarkdownNotesError::FileTooLarge(_))));
        assert!(!ctrl.is_watcher_active());
        Ok(())
    }
}
