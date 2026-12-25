use aether_core::PipRestoreStore;

use super::DaemonState;

impl DaemonState {
    #[must_use]
    pub fn pip_store_clone(&self) -> PipRestoreStore {
        self.pip_store.clone()
    }

    pub fn set_pip_store(&mut self, store: PipRestoreStore) {
        self.pip_store = store;
    }

    #[must_use]
    pub fn active_accent_hex(&self) -> Option<String> {
        let id = self.active.active_theme.as_str();
        self.active
            .available_themes
            .iter()
            .find(|t| t.id.as_str() == id)
            .and_then(|t| t.primary_color.as_ref())
            .map(|c| c.as_str().trim_start_matches('#').to_owned())
    }
}
