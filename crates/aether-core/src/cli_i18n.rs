use std::env;

use aether_protocol::UiLanguage;

pub const ALL_UI_LANGUAGES: [UiLanguage; 8] = [
    UiLanguage::En,
    UiLanguage::EsLatam,
    UiLanguage::EsSpain,
    UiLanguage::De,
    UiLanguage::Fr,
    UiLanguage::It,
    UiLanguage::Pt,
    UiLanguage::Qu,
];

fn is_posix_c_locale(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower == "c" || lower == "posix" || lower.starts_with("c.") || lower.starts_with("posix.")
}

fn parse_locale_tag(raw: &str) -> Option<UiLanguage> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let without_mod = trimmed.split('@').next().unwrap_or(trimmed);
    let without_enc = without_mod.split('.').next().unwrap_or(without_mod);
    let norm = without_enc.trim().to_ascii_lowercase().replace('-', "_");
    if norm.is_empty() {
        return None;
    }
    if norm == "c" || norm == "posix" {
        return Some(UiLanguage::En);
    }
    if norm == "es_es" || norm.starts_with("es_es_") {
        return Some(UiLanguage::EsSpain);
    }
    if norm == "es" || norm.starts_with("es_") {
        return Some(UiLanguage::EsLatam);
    }
    if norm == "de" || norm.starts_with("de_") {
        return Some(UiLanguage::De);
    }
    if norm == "fr" || norm.starts_with("fr_") {
        return Some(UiLanguage::Fr);
    }
    if norm == "it" || norm.starts_with("it_") {
        return Some(UiLanguage::It);
    }
    if norm == "pt" || norm.starts_with("pt_") {
        return Some(UiLanguage::Pt);
    }
    if norm == "qu" || norm.starts_with("qu_") || norm == "quz" || norm.starts_with("quz_") {
        return Some(UiLanguage::Qu);
    }
    Some(UiLanguage::En)
}

#[must_use]
pub fn resolve_cli_language(
    explicit_ui_lang: Option<UiLanguage>,
    lc_all: Option<&str>,
    lc_messages: Option<&str>,
    lang: Option<&str>,
) -> UiLanguage {
    if let Some(val) = lc_all
        && is_posix_c_locale(val)
    {
        return UiLanguage::En;
    }
    if let Some(explicit) = explicit_ui_lang {
        return explicit;
    }
    for candidate in [lc_all, lc_messages, lang].into_iter().flatten() {
        if let Some(parsed) = parse_locale_tag(candidate) {
            return parsed;
        }
    }
    UiLanguage::En
}

#[must_use]
pub fn current_env_cli_language(explicit_ui_lang: Option<UiLanguage>) -> UiLanguage {
    let lc_all = env::var("LC_ALL").ok();
    let lc_messages = env::var("LC_MESSAGES").ok();
    let lang = env::var("LANG").ok();
    resolve_cli_language(
        explicit_ui_lang,
        lc_all.as_deref(),
        lc_messages.as_deref(),
        lang.as_deref(),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CliMessage {
    ErrorPrefix,
    AppsLinked,
    AppsPending,
    AppsNotInstalled,
    AppsOptInTag,
    GamingNoProfiles,
    GamingStatusLabelActive,
    GamingStatusLabelApp,
    GamingStatusLabelLock,
    GamingStatusLabelSupported,
    GamingStatusLabelEscape,
    GamingStatusLabelRestore,
    GamingStatusLabelProfiles,
    MonitorLabelTopology,
    MonitorLabelMode,
    MonitorLabelMirrorSupported,
    MonitorLabelActiveProfile,
    MonitorLabelConnected,
    MonitorLabelProfiles,
    MonitorModeExtend,
    MonitorModeMirror,
    MonitorConnectedPrefix,
    MonitorProfilePrefix,
    DoctorOkPrefix,
    DoctorHintPrefix,
    ErrNoSecondaryMonitor,
    ErrNoConnectedMonitors,
    ErrMonitorBackendUnavailable,
    ErrPresentationMirrorUnsupported,
    ErrMonitorProfileNotFound,
    ErrAntiBlackoutRejected,
    ErrGameKeyboardLockUnsupported,
    ErrGamingProfileNotFound,
    ErrUnknownAppTarget,
    ErrNone,
    ErrNotAvailable,
    Yes,
    No,
    StreamerLabelMode,
    StreamerLabelMaskIps,
    StreamerLabelSilenceNotifs,
    StreamerLabelHideClipboard,
    StreamerLabelGuardSshDocker,
    StoreRemoved,
    StoreActiveProtected,
    StoreInvalidId,
    StoreNotInstalled,
    StoreDeleteFailed,
    StoreAlreadyInstalled,
    StoreInstalled,
    StoreOfflineUnavailable,
    PruneDryRunReady,
    PruneCompleted,
    PruneContradictoryFlags,
    PruneActiveUnknown,
    PruneGitProtected,
    PruneFailed,
    ScratchpadToggled,
    ScratchpadInvalidName,
    ScratchpadUnsupported,
    PipEnabled,
    PipDisabled,
    PipNoActiveWindow,
    PipInvalidPlacement,
    PipUnsupported,
    QualityStatusOk,
    QualityUpdated,
    QualityInvalidProfile,
    FontStatusOk,
    FontUnknown,
    FontChecksumUnavailable,
    FontInstalled,
    GlassStatusOk,
    GlassUpdated,
    GlassInvalidMode,
    DemoDryRunReady,
    DemoCompleted,
    DemoInterruptedRestored,
    DemoNoThemes,
    DemoRestoreFailed,
    MigrateDryRunReady,
    MigrateCompleted,
    MigrateUnsupportedLua,
    MigrateContradictoryFlags,
    MigrateUnsafePath,
    MigrateInvalidSource,
    IconsForgeDryRunReady,
    IconsForgeCompleted,
    IconsSpecListed,
    IconsUnsafeOutput,
    IconsThemeNotFound,
    SandboxStatusOk,
    SandboxDryRunReady,
    SandboxApplied,
    SandboxRolledBack,
    SandboxMissingDependency,
    SandboxInvalidInput,
    SyncStatusOk,
    SyncInitOk,
    SyncDryRunReady,
    SyncPushOk,
    SyncPullOk,
    SyncMissingDependency,
    SyncFailed,
}

pub const ALL_CLI_MESSAGES: [CliMessage; 104] = [
    CliMessage::ErrorPrefix,
    CliMessage::AppsLinked,
    CliMessage::AppsPending,
    CliMessage::AppsNotInstalled,
    CliMessage::AppsOptInTag,
    CliMessage::GamingNoProfiles,
    CliMessage::GamingStatusLabelActive,
    CliMessage::GamingStatusLabelApp,
    CliMessage::GamingStatusLabelLock,
    CliMessage::GamingStatusLabelSupported,
    CliMessage::GamingStatusLabelEscape,
    CliMessage::GamingStatusLabelRestore,
    CliMessage::GamingStatusLabelProfiles,
    CliMessage::MonitorLabelTopology,
    CliMessage::MonitorLabelMode,
    CliMessage::MonitorLabelMirrorSupported,
    CliMessage::MonitorLabelActiveProfile,
    CliMessage::MonitorLabelConnected,
    CliMessage::MonitorLabelProfiles,
    CliMessage::MonitorModeExtend,
    CliMessage::MonitorModeMirror,
    CliMessage::MonitorConnectedPrefix,
    CliMessage::MonitorProfilePrefix,
    CliMessage::DoctorOkPrefix,
    CliMessage::DoctorHintPrefix,
    CliMessage::ErrNoSecondaryMonitor,
    CliMessage::ErrNoConnectedMonitors,
    CliMessage::ErrMonitorBackendUnavailable,
    CliMessage::ErrPresentationMirrorUnsupported,
    CliMessage::ErrMonitorProfileNotFound,
    CliMessage::ErrAntiBlackoutRejected,
    CliMessage::ErrGameKeyboardLockUnsupported,
    CliMessage::ErrGamingProfileNotFound,
    CliMessage::ErrUnknownAppTarget,
    CliMessage::ErrNone,
    CliMessage::ErrNotAvailable,
    CliMessage::Yes,
    CliMessage::No,
    CliMessage::StreamerLabelMode,
    CliMessage::StreamerLabelMaskIps,
    CliMessage::StreamerLabelSilenceNotifs,
    CliMessage::StreamerLabelHideClipboard,
    CliMessage::StreamerLabelGuardSshDocker,
    CliMessage::StoreRemoved,
    CliMessage::StoreActiveProtected,
    CliMessage::StoreInvalidId,
    CliMessage::StoreNotInstalled,
    CliMessage::StoreDeleteFailed,
    CliMessage::StoreAlreadyInstalled,
    CliMessage::StoreInstalled,
    CliMessage::StoreOfflineUnavailable,
    CliMessage::PruneDryRunReady,
    CliMessage::PruneCompleted,
    CliMessage::PruneContradictoryFlags,
    CliMessage::PruneActiveUnknown,
    CliMessage::PruneGitProtected,
    CliMessage::PruneFailed,
    CliMessage::ScratchpadToggled,
    CliMessage::ScratchpadInvalidName,
    CliMessage::ScratchpadUnsupported,
    CliMessage::PipEnabled,
    CliMessage::PipDisabled,
    CliMessage::PipNoActiveWindow,
    CliMessage::PipInvalidPlacement,
    CliMessage::PipUnsupported,
    CliMessage::QualityStatusOk,
    CliMessage::QualityUpdated,
    CliMessage::QualityInvalidProfile,
    CliMessage::FontStatusOk,
    CliMessage::FontUnknown,
    CliMessage::FontChecksumUnavailable,
    CliMessage::FontInstalled,
    CliMessage::GlassStatusOk,
    CliMessage::GlassUpdated,
    CliMessage::GlassInvalidMode,
    CliMessage::DemoDryRunReady,
    CliMessage::DemoCompleted,
    CliMessage::DemoInterruptedRestored,
    CliMessage::DemoNoThemes,
    CliMessage::DemoRestoreFailed,
    CliMessage::MigrateDryRunReady,
    CliMessage::MigrateCompleted,
    CliMessage::MigrateUnsupportedLua,
    CliMessage::MigrateContradictoryFlags,
    CliMessage::MigrateUnsafePath,
    CliMessage::MigrateInvalidSource,
    CliMessage::IconsForgeDryRunReady,
    CliMessage::IconsForgeCompleted,
    CliMessage::IconsSpecListed,
    CliMessage::IconsUnsafeOutput,
    CliMessage::IconsThemeNotFound,
    CliMessage::SandboxStatusOk,
    CliMessage::SandboxDryRunReady,
    CliMessage::SandboxApplied,
    CliMessage::SandboxRolledBack,
    CliMessage::SandboxMissingDependency,
    CliMessage::SandboxInvalidInput,
    CliMessage::SyncStatusOk,
    CliMessage::SyncInitOk,
    CliMessage::SyncDryRunReady,
    CliMessage::SyncPushOk,
    CliMessage::SyncPullOk,
    CliMessage::SyncMissingDependency,
    CliMessage::SyncFailed,
];

const fn pick(lang: UiLanguage, table: [&'static str; 8]) -> &'static str {
    match lang {
        UiLanguage::En => table[0],
        UiLanguage::EsLatam => table[1],
        UiLanguage::EsSpain => table[2],
        UiLanguage::De => table[3],
        UiLanguage::Fr => table[4],
        UiLanguage::It => table[5],
        UiLanguage::Pt => table[6],
        UiLanguage::Qu => table[7],
    }
}

const fn table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::ErrorPrefix => [
            "aetherctl error",
            "error de aetherctl",
            "error de aetherctl",
            "aetherctl-Fehler",
            "erreur aetherctl",
            "errore aetherctl",
            "erro do aetherctl",
            "aetherctl pantay",
        ],
        CliMessage::AppsLinked => [
            "Linked",
            "Enlazado",
            "Enlazado",
            "Verknüpft",
            "Lié",
            "Collegato",
            "Vinculado",
            "T'inkisqa",
        ],
        CliMessage::AppsPending => [
            "Pending",
            "Pendiente",
            "Pendiente",
            "Ausstehend",
            "En attente",
            "In attesa",
            "Pendente",
            "Suyachkaq",
        ],
        CliMessage::AppsNotInstalled => [
            "Not installed",
            "No instalado",
            "No instalado",
            "Nicht installiert",
            "Non installé",
            "Non installato",
            "Não instalado",
            "Mana churasqa",
        ],
        CliMessage::AppsOptInTag => [
            "[opt-in]",
            "[opcional]",
            "[opcional]",
            "[Opt-in]",
            "[opt-in]",
            "[opzionale]",
            "[opcional]",
            "[akllasqa]",
        ],
        CliMessage::DoctorOkPrefix => ["ok", "ok", "ok", "ok", "ok", "ok", "ok", "allin"],
        CliMessage::DoctorHintPrefix => [
            "hint",
            "sugerencia",
            "consejo",
            "hinweis",
            "astuce",
            "suggerimento",
            "dica",
            "yuyaychay",
        ],
        CliMessage::ErrNone => [
            "none", "ninguno", "ninguno", "keiner", "aucun", "nessuno", "nenhum", "mana ima",
        ],
        CliMessage::ErrNotAvailable => [
            "n/a",
            "n/d",
            "n/d",
            "k. A.",
            "n/d",
            "n/d",
            "n/d",
            "manam kanchu",
        ],
        CliMessage::Yes => ["yes", "sí", "sí", "ja", "oui", "sì", "sim", "ari"],
        CliMessage::No => ["no", "no", "no", "nein", "non", "no", "nao", "mana"],
        other => streamer_table_for(other),
    }
}

const fn streamer_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::StreamerLabelMode => [
            "streamer_mode",
            "modo_streamer",
            "modo_streamer",
            "streamer_modus",
            "mode_streamer",
            "modalita_streamer",
            "modo_streamer",
            "streamer_nan",
        ],
        CliMessage::StreamerLabelMaskIps => [
            "mask_ips",
            "ocultar_ips",
            "ocultar_ips",
            "ips_maskieren",
            "masquer_ips",
            "maschera_ip",
            "ocultar_ips",
            "ip_pakay",
        ],
        CliMessage::StreamerLabelSilenceNotifs => [
            "silence_notifs",
            "silenciar_notifs",
            "silenciar_notifs",
            "benachrichtigungen_stumm",
            "couper_notifs",
            "silenzia_notifiche",
            "silenciar_notifs",
            "willakuy_chinyachiy",
        ],
        CliMessage::StreamerLabelHideClipboard => [
            "hide_clipboard",
            "ocultar_portapapeles",
            "ocultar_portapapeles",
            "zwischenablage_verbergen",
            "masquer_presse_papiers",
            "nascondi_appunti",
            "ocultar_area_transf",
            "qillqana_pakay",
        ],
        CliMessage::StreamerLabelGuardSshDocker => [
            "guard_ssh_docker",
            "proteger_ssh_docker",
            "proteger_ssh_docker",
            "ssh_docker_schutz",
            "protection_ssh_docker",
            "protezione_ssh_docker",
            "proteger_ssh_docker",
            "ssh_docker_harkay",
        ],
        other => store_table_for(other),
    }
}

const fn store_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::StoreRemoved => [
            "Theme removed",
            "Tema eliminado",
            "Tema eliminado",
            "Design entfernt",
            "Thème supprimé",
            "Tema rimosso",
            "Tema removido",
            "Tema qichusqa",
        ],
        CliMessage::StoreActiveProtected => [
            "Cannot delete the active theme",
            "No se puede eliminar el tema activo",
            "No se puede eliminar el tema activo",
            "Aktives Design kann nicht gelöscht werden",
            "Impossible de supprimer le thème actif",
            "Impossibile eliminare il tema attivo",
            "Não é possível remover o tema ativo",
            "Kawsachka temaqa manam qichuyta atikunchu",
        ],
        CliMessage::StoreInvalidId => [
            "Invalid or unsafe theme id",
            "ID de tema inválido o inseguro",
            "ID de tema no válido o inseguro",
            "Ungültige oder unsichere Design-ID",
            "Identifiant de thème invalide ou non sûr",
            "ID tema non valido o non sicuro",
            "ID de tema inválido ou inseguro",
            "Mana allin tema sutin",
        ],
        CliMessage::StoreNotInstalled => [
            "Theme is not installed",
            "El tema no está instalado",
            "El tema no está instalado",
            "Design ist nicht installiert",
            "Le thème n'est pas installé",
            "Il tema non è installato",
            "O tema não está instalado",
            "Temaqa manam churasqachu",
        ],
        CliMessage::StoreDeleteFailed => [
            "Failed to delete theme",
            "Error al eliminar el tema",
            "Error al eliminar el tema",
            "Design konnte nicht gelöscht werden",
            "Échec de la suppression du thème",
            "Impossibile rimuovere il tema",
            "Falha ao remover o tema",
            "Tema qichuyqa pantarqan",
        ],
        CliMessage::StoreAlreadyInstalled => [
            "Theme is already installed",
            "El tema ya está instalado",
            "El tema ya está instalado",
            "Design ist bereits installiert",
            "Le thème est déjà installé",
            "Il tema è già installato",
            "O tema já está instalado",
            "Temaqa ñam churasqa",
        ],
        CliMessage::StoreInstalled => [
            "Theme installed",
            "Tema instalado",
            "Tema instalado",
            "Design installiert",
            "Thème installé",
            "Tema installato",
            "Tema instalado",
            "Tema churasqa",
        ],
        CliMessage::StoreOfflineUnavailable => [
            "Remote bundle unavailable offline",
            "Paquete remoto no disponible sin conexión",
            "Paquete remoto no disponible sin conexión",
            "Entferntes Paket offline nicht verfügbar",
            "Paquet distant indisponible hors ligne",
            "Pacchetto remoto non disponibile offline",
            "Pacote remoto indisponível offline",
            "Hawa paquete mana internetpi kanchu",
        ],
        other => prune_table_for(other),
    }
}

const fn prune_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::PruneDryRunReady => [
            "Prune dry-run plan ready (no files deleted)",
            "Plan de purga simulada listo (sin borrar archivos)",
            "Plan de purga simulada listo (sin borrar archivos)",
            "Bereinigungs-Testlauf bereit (keine Dateien gelöscht)",
            "Plan de nettoyage simulé prêt (aucun fichier supprimé)",
            "Piano di pulizia simulato pronto (nessun file eliminato)",
            "Plano de limpeza simulado pronto (nenhum arquivo excluído)",
            "Pichay qhawariy wakichisqa (manam ima qillqapas qichusqachu)",
        ],
        CliMessage::PruneCompleted => [
            "Theme prune completed",
            "Purga de temas completada",
            "Purga de temas completada",
            "Design-Bereinigung abgeschlossen",
            "Nettoyage des thèmes terminé",
            "Pulizia dei temi completata",
            "Limpeza de temas concluída",
            "Temakuna pichayqa tukusqa",
        ],
        CliMessage::PruneContradictoryFlags => [
            "Cannot combine --dry-run and --apply",
            "No se puede combinar --dry-run y --apply",
            "No se puede combinar --dry-run y --apply",
            "--dry-run und --apply können nicht kombiniert werden",
            "Impossible de combiner --dry-run et --apply",
            "Impossibile combinare --dry-run e --apply",
            "Não é possível combinar --dry-run e --apply",
            "--dry-run chaynallataq --apply manam kuska churayta atikunchu",
        ],
        CliMessage::PruneActiveUnknown => [
            "Refusing prune: active theme is unknown or missing",
            "Purga rechazada: el tema activo es desconocido o no existe",
            "Purga rechazada: el tema activo es desconocido o no existe",
            "Bereinigung abgelehnt: aktives Design unbekannt oder fehlt",
            "Nettoyage refusé : le thème actif est inconnu ou introuvable",
            "Pulizia rifiutata: tema attivo sconosciuto o mancante",
            "Limpeza recusada: tema ativo desconhecido ou ausente",
            "Pichay harkasqa: kawsachka temaqa manam riqsisqachu",
        ],
        CliMessage::PruneGitProtected => [
            "Refusing theme deletion inside a Git repository checkout",
            "Eliminación de temas rechazada dentro de un repositorio Git",
            "Eliminación de temas rechazada dentro de un repositorio Git",
            "Löschen von Designs in einem Git-Repository abgelehnt",
            "Suppression de thème refusée dans un dépôt Git",
            "Rimozione del tema rifiutata in un repository Git",
            "Remoção de tema recusada dentro de um repositório Git",
            "Git waqaychanapi tema qichuyqa harkasqa",
        ],
        CliMessage::PruneFailed => [
            "Theme prune failed",
            "Error al purgar temas",
            "Error al purgar temas",
            "Design-Bereinigung fehlgeschlagen",
            "Échec du nettoyage des thèmes",
            "Pulizia dei temi non riuscita",
            "Falha ao limpar temas",
            "Temakuna pichayqa pantarqan",
        ],
        other => scratchpad_table_for(other),
    }
}

const fn scratchpad_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::ScratchpadToggled => [
            "Scratchpad toggled",
            "Scratchpad alternado",
            "Scratchpad alternado",
            "Scratchpad umgeschaltet",
            "Scratchpad basculé",
            "Scratchpad attivato/disattivato",
            "Scratchpad alternado",
            "Scratchpad tikrasqa",
        ],
        CliMessage::ScratchpadInvalidName => [
            "Invalid scratchpad name",
            "Nombre de scratchpad inválido",
            "Nombre de scratchpad no válido",
            "Ungültiger Scratchpad-Name",
            "Nom de scratchpad invalide",
            "Nome scratchpad non valido",
            "Nome de scratchpad inválido",
            "Mana allin scratchpad sutin",
        ],
        CliMessage::ScratchpadUnsupported => [
            "Scratchpads are unsupported on this compositor",
            "Scratchpads no soportados en este compositor",
            "Scratchpads no compatibles en este compositor",
            "Scratchpads werden auf diesem Compositor nicht unterstützt",
            "Les scratchpads ne sont pas pris en charge sur ce compositeur",
            "Gli scratchpad non sono supportati su questo compositor",
            "Scratchpads não são suportados neste compositor",
            "Kay compositorpiqa manam scratchpad kanchu",
        ],
        CliMessage::PipEnabled => [
            "Smart PiP active",
            "PiP inteligente activo",
            "PiP inteligente activo",
            "Smart-PiP aktiv",
            "PiP intelligent actif",
            "PiP intelligente attivo",
            "PiP inteligente ativo",
            "Yachaysapa PiP kawsachka",
        ],
        CliMessage::PipDisabled => [
            "Smart PiP inactive",
            "PiP inteligente inactivo",
            "PiP inteligente inactivo",
            "Smart-PiP inaktiv",
            "PiP intelligent inactif",
            "PiP intelligente inattivo",
            "PiP inteligente inativo",
            "Yachaysapa PiP wañusqa",
        ],
        CliMessage::PipNoActiveWindow => [
            "No active window for Smart PiP",
            "No hay ventana activa para PiP inteligente",
            "No hay ventana activa para PiP inteligente",
            "Kein aktives Fenster für Smart-PiP",
            "Aucune fenêtre active pour PiP intelligent",
            "Nessuna finestra attiva per PiP intelligente",
            "Nenhuma janela ativa para PiP inteligente",
            "Manam kawsachka ventana kanchu PiPpaq",
        ],
        CliMessage::PipInvalidPlacement => [
            "Invalid PiP corner (use bottom_right, top_right, bottom_left, top_left)",
            "Esquina PiP inválida (usa bottom_right, top_right, bottom_left, top_left)",
            "Esquina PiP no válida (usa bottom_right, top_right, bottom_left, top_left)",
            "Ungültige PiP-Ecke (bottom_right, top_right, bottom_left, top_left)",
            "Coin PiP invalide (bottom_right, top_right, bottom_left, top_left)",
            "Angolo PiP non valido (bottom_right, top_right, bottom_left, top_left)",
            "Canto PiP inválido (bottom_right, top_right, bottom_left, top_left)",
            "Mana allin PiP k'uchu (bottom_right, top_right, bottom_left, top_left)",
        ],
        CliMessage::PipUnsupported => [
            "Smart PiP is unsupported on this compositor",
            "PiP inteligente no soportado en este compositor",
            "PiP inteligente no compatible en este compositor",
            "Smart-PiP wird auf diesem Compositor nicht unterstützt",
            "PiP intelligent non pris en charge sur ce compositeur",
            "PiP intelligente non supportato su questo compositor",
            "PiP inteligente não é suportado neste compositor",
            "Kay compositorpiqa manam PiP kanchu",
        ],
        other => quality_table_for(other),
    }
}

const fn quality_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::QualityStatusOk => [
            "Asset quality profile",
            "Perfil de calidad de activos",
            "Perfil de calidad de activos",
            "Asset-Qualitätsprofil",
            "Profil de qualité des ressources",
            "Profilo qualità risorse",
            "Perfil de qualidade de ativos",
            "Rikchay allin kaynin",
        ],
        CliMessage::QualityUpdated => [
            "Asset quality profile updated",
            "Perfil de calidad de activos actualizado",
            "Perfil de calidad de activos actualizado",
            "Asset-Qualitätsprofil aktualisiert",
            "Profil de qualité des ressources mis à jour",
            "Profilo qualità risorse aggiornato",
            "Perfil de qualidade de ativos atualizado",
            "Rikchay allin kaynin musuqyachisqa",
        ],
        CliMessage::QualityInvalidProfile => [
            "Invalid asset quality profile (use lite or ultra)",
            "Perfil de calidad inválido (usa lite o ultra)",
            "Perfil de calidad no válido (usa lite o ultra)",
            "Ungültiges Qualitätsprofil (lite oder ultra verwenden)",
            "Profil de qualité invalide (utilisez lite ou ultra)",
            "Profilo qualità non valido (usa lite o ultra)",
            "Perfil de qualidade inválido (use lite ou ultra)",
            "Mana allin rikchay perfil (lite utaq ultra churay)",
        ],
        CliMessage::FontStatusOk => [
            "Font manager ready",
            "Gestor de tipografías listo",
            "Gestor de tipografías listo",
            "Schriftarten-Manager bereit",
            "Gestionnaire de polices prêt",
            "Gestore font pronto",
            "Gerenciador de fontes pronto",
            "Qillqa kamachiq wakichisqa",
        ],
        CliMessage::FontUnknown => [
            "Unknown curated font id",
            "ID de tipografía curada desconocido",
            "ID de tipografía curada desconocido",
            "Unbekannte kuratierte Schriftart-ID",
            "Identifiant de police inconnu",
            "ID font curato sconosciuto",
            "ID de fonte curada desconhecido",
            "Mana riqsisqa qillqa sutin",
        ],
        CliMessage::FontChecksumUnavailable => [
            "Verified font mirror/checksum unavailable offline",
            "Espejo o suma SHA-256 verificada no disponible sin conexión",
            "Espejo o suma SHA-256 verificada no disponible sin conexión",
            "Verifizierter Font-Spiegel/Prüfsumme offline nicht verfügbar",
            "Miroir/somme SHA-256 vérifiée indisponible hors ligne",
            "Mirror/checksum SHA-256 verificato non disponibile offline",
            "Espelho/checksum SHA-256 verificado indisponível offline",
            "Cheqaqchasqa qillqa uraykachina mana internetpi kanchu",
        ],
        CliMessage::FontInstalled => [
            "Font installed into user directory",
            "Tipografía instalada en el directorio de usuario",
            "Tipografía instalada en el directorio de usuario",
            "Schriftart im Benutzerverzeichnis installiert",
            "Police installée dans le dossier utilisateur",
            "Font installato nella directory utente",
            "Fonte instalada no diretório do usuário",
            "Qillqaqa churakusqa",
        ],
        other => glass_table_for(other),
    }
}

const fn glass_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::GlassStatusOk => [
            "Adaptive glassmorphism status",
            "Estado del glassmorphism adaptativo",
            "Estado del glassmorphism adaptativo",
            "Adaptiver Glassmorphismus-Status",
            "État du glassmorphisme adaptatif",
            "Stato del glassmorphism adattivo",
            "Status do glassmorphism adaptativo",
            "Tikrakuq qispina rikchay kaynin",
        ],
        CliMessage::GlassUpdated => [
            "Adaptive glassmorphism mode updated",
            "Modo de glassmorphism adaptativo actualizado",
            "Modo de glassmorphism adaptativo actualizado",
            "Adaptiver Glassmorphismus-Modus aktualisiert",
            "Mode de glassmorphisme adaptatif mis à jour",
            "Modalità glassmorphism adattivo aggiornata",
            "Modo de glassmorphism adaptativo atualizado",
            "Tikrakuq qispina ñan musuqyachisqa",
        ],
        CliMessage::GlassInvalidMode => [
            "Invalid glass mode (use auto, blur, or solid)",
            "Modo de cristal inválido (usa auto, blur o solid)",
            "Modo de cristal no válido (usa auto, blur o solid)",
            "Ungültiger Glasmodus (auto, blur oder solid verwenden)",
            "Mode verre invalide (utilisez auto, blur ou solid)",
            "Modalità vetro non valida (usa auto, blur o solid)",
            "Modo de vidro inválido (use auto, blur ou solid)",
            "Mana allin qispina ñan (auto, blur utaq solid churay)",
        ],
        other => demo_table_for(other),
    }
}

const fn demo_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::DemoDryRunReady => [
            "Showcase demo dry-run plan ready",
            "Plan de demostración (simulación) listo",
            "Plan de demostración (simulación) listo",
            "Showcase-Demo-Probelaufplan bereit",
            "Plan de démonstration (simulation) prêt",
            "Piano dimostrativo (simulazione) pronto",
            "Plano de demonstração (simulação) pronto",
            "Qhawachiy yachapay wakichisqa",
        ],
        CliMessage::DemoCompleted => [
            "Showcase demo completed and original state restored",
            "Demostración finalizada y estado original restaurado",
            "Demostración finalizada y estado original restaurado",
            "Showcase-Demo abgeschlossen und Ausgangszustand wiederhergestellt",
            "Démonstration terminée et état initial restauré",
            "Dimostrazione completata e stato originale ripristinato",
            "Demonstração concluída e estado original restaurado",
            "Qhawachiy tukusqa, ñawpaq kaynin kutichisqa",
        ],
        CliMessage::DemoInterruptedRestored => [
            "Showcase demo interrupted; original state restored",
            "Demostración interrumpida; estado original restaurado",
            "Demostración interrumpida; estado original restaurado",
            "Showcase-Demo unterbrochen; Ausgangszustand wiederhergestellt",
            "Démonstration interrompue ; état initial restauré",
            "Dimostrazione interrotta; stato originale ripristinato",
            "Demonstração interrompida; estado original restaurado",
            "Qhawachiy sayachisqa; ñawpaq kaynin kutichisqa",
        ],
        CliMessage::DemoNoThemes => [
            "No valid themes available for showcase demo",
            "No hay temas válidos disponibles para la demostración",
            "No hay temas válidos disponibles para la demostración",
            "Keine gültigen Themen für die Showcase-Demo verfügbar",
            "Aucun thème valide disponible pour la démonstration",
            "Nessun tema valido disponibile per la dimostrazione",
            "Nenhum tema válido disponível para a demonstração",
            "Manam allin qhawachiy temakuna kanchu",
        ],
        CliMessage::DemoRestoreFailed => [
            "Failed to restore original desktop state after demo",
            "No se pudo restaurar el estado original tras la demostración",
            "No se ha podido restaurar el estado original tras la demostración",
            "Ausgangszustand nach der Demo konnte nicht wiederhergestellt werden",
            "Impossible de restaurer l'état initial après la démonstration",
            "Impossibile ripristinare lo stato originale dopo la dimostrazione",
            "Falha ao restaurar o estado original após a demonstração",
            "Qhawachiy qhipaman ñawpaq kaynin mana kutichiy atisqachu",
        ],
        other => migrate_table_for(other),
    }
}

const fn migrate_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::MigrateDryRunReady => [
            "Migration dry-run plan ready (no files modified)",
            "Plan de migración (simulación) listo (sin modificar archivos)",
            "Plan de migración (simulación) listo (sin modificar archivos)",
            "Migrations-Probelauf bereit (keine Dateien geändert)",
            "Plan de migration (simulation) prêt (aucun fichier modifié)",
            "Piano di migrazione (simulazione) pronto (nessun file modificato)",
            "Plano de migração (simulação) pronto (nenhum arquivo alterado)",
            "Astakuy yachapay wakichisqa (mana ima qillqapas tikrasqachu)",
        ],
        CliMessage::MigrateCompleted => [
            "Dotfile migration applied with backup protection",
            "Migración de dotfiles aplicada con respaldo seguro",
            "Migración de dotfiles aplicada con copia de seguridad",
            "Dotfile-Migration mit Sicherung angewendet",
            "Migration des dotfiles appliquée avec sauvegarde",
            "Migrazione dotfiles applicata con backup",
            "Migração de dotfiles aplicada com backup seguro",
            "Dotfile astakuy ruwasqa waqaychaywan",
        ],
        CliMessage::MigrateUnsupportedLua => [
            "Hyprland Lua config detected; manual review required (file untouched)",
            "Configuración Hyprland Lua detectada; requiere revisión manual (sin cambios)",
            "Configuración Hyprland Lua detectada; requiere revisión manual (sin cambios)",
            "Hyprland-Lua-Konfiguration erkannt; manuelle Prüfung nötig (unverändert)",
            "Configuration Hyprland Lua détectée ; révision manuelle requise (intacte)",
            "Configurazione Hyprland Lua rilevata; revisione manuale richiesta (invariata)",
            "Configuração Hyprland Lua detectada; revisão manual necessária (inalterada)",
            "Hyprland Lua tarisqa; makiwan qhawayta munan (mana tikrasqachu)",
        ],
        CliMessage::MigrateContradictoryFlags => [
            "Cannot combine --dry-run and --apply",
            "No se pueden combinar --dry-run y --apply",
            "No se pueden combinar --dry-run y --apply",
            "--dry-run und --apply können nicht kombiniert werden",
            "Impossible de combiner --dry-run et --apply",
            "Impossibile combinare --dry-run e --apply",
            "Não é possível combinar --dry-run e --apply",
            "--dry-run wan --apply wanqa manam kuska churay atikunchu",
        ],
        CliMessage::MigrateUnsafePath => [
            "Migration refused due to unsafe path or symlink",
            "Migración rechazada por ruta insegura o enlace simbólico",
            "Migración rechazada por ruta no segura o enlace simbólico",
            "Migration wegen unsicherem Pfad oder Symlink abgelehnt",
            "Migration refusée : chemin non sûr ou lien symbolique",
            "Migrazione rifiutata: percorso non sicuro o symlink",
            "Migração recusada por caminho inseguro ou symlink",
            "Astakuy qarqusqa mana allin ñanrayku",
        ],
        CliMessage::MigrateInvalidSource => [
            "Invalid migration source (use hyprland, sway, or i3)",
            "Origen de migración inválido (usa hyprland, sway o i3)",
            "Origen de migración no válido (usa hyprland, sway o i3)",
            "Ungültige Migrationsquelle (hyprland, sway oder i3 verwenden)",
            "Source de migration invalide (utilisez hyprland, sway ou i3)",
            "Origine migrazione non valida (usa hyprland, sway o i3)",
            "Origem de migração inválida (use hyprland, sway ou i3)",
            "Mana allin astakuy qallariy (hyprland, sway utaq i3 churay)",
        ],
        other => icons_table_for(other),
    }
}

const fn icons_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::IconsForgeDryRunReady => [
            "Icon forge dry-run verified (no files written)",
            "Simulación de forja de íconos verificada (sin escribir archivos)",
            "Simulación de forja de iconos verificada (sin escribir archivos)",
            "Icon-Forge-Probelauf geprüft (keine Dateien geschrieben)",
            "Simulation de forge d'icônes vérifiée (aucun fichier écrit)",
            "Simulazione forgia icone verificata (nessun file scritto)",
            "Simulação da forja de ícones verificada (nenhum arquivo gravado)",
            "Rikchay forja yachapay cheqaqchasqa (mana qillqasqachu)",
        ],
        CliMessage::IconsForgeCompleted => [
            "Themed SVG icon pack forged successfully",
            "Paquete de íconos SVG temáticos generado correctamente",
            "Paquete de iconos SVG temáticos generado correctamente",
            "Thematisches SVG-Icon-Paket erfolgreich erstellt",
            "Pack d'icônes SVG thématiques généré avec succès",
            "Pacchetto icone SVG tematiche generato con successo",
            "Pacote de ícones SVG temáticos gerado com sucesso",
            "SVG rikchay q'ipi allinta rurasqa",
        ],
        CliMessage::IconsSpecListed => [
            "Icon forge specification listed",
            "Especificación de forja de íconos listada",
            "Especificación de forja de iconos listada",
            "Icon-Forge-Spezifikation aufgelistet",
            "Spécification de forge d'icônes listée",
            "Specifica forgia icone elencata",
            "Especificação da forja de ícones listada",
            "Rikchay forja yupay rikuchisqa",
        ],
        CliMessage::IconsUnsafeOutput => [
            "Icon forge refused unsafe, system, or Git checkout output path",
            "Forja rechazada: ruta de salida insegura, de sistema o dentro de Git",
            "Forja rechazada: ruta de salida no segura, de sistema o dentro de Git",
            "Icon-Forge abgelehnt: unsicherer, System- oder Git-Ausgabepfad",
            "Forge refusée : chemin de sortie non sûr, système ou dépôt Git",
            "Forgia rifiutata: percorso di output non sicuro, di sistema o Git",
            "Forja recusada: caminho de saída inseguro, do sistema ou Git",
            "Rikchay forja qarqusqa mana allin utaq Git ñanrayku",
        ],
        CliMessage::IconsThemeNotFound => [
            "Theme manifest not found for icon forge",
            "Manifiesto de tema no encontrado para la forja de íconos",
            "Manifiesto de tema no encontrado para la forja de iconos",
            "Theme-Manifest für Icon-Forge nicht gefunden",
            "Manifeste de thème introuvable pour la forge d'icônes",
            "Manifest del tema non trovato per la forgia icone",
            "Manifesto do tema não encontrado para a forja de ícones",
            "Tema qillqa manam rikchay forjapaq tarisqachu",
        ],
        other => sandbox_table_for(other),
    }
}

const fn sandbox_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::SandboxStatusOk => [
            "Flatpak/Snap theme integration status",
            "Estado de integración de temas Flatpak/Snap",
            "Estado de integración de temas Flatpak/Snap",
            "Flatpak/Snap-Theme-Integrationsstatus",
            "État de l'intégration des thèmes Flatpak/Snap",
            "Stato integrazione temi Flatpak/Snap",
            "Status da integração de temas Flatpak/Snap",
            "Flatpak/Snap tema t'inkiy kaynin",
        ],
        CliMessage::SandboxDryRunReady => [
            "Sandbox override dry-run plan ready (no files modified)",
            "Plan de overrides Flatpak/Snap (simulación) listo (sin cambios)",
            "Plan de overrides Flatpak/Snap (simulación) listo (sin cambios)",
            "Sandbox-Override-Probelauf bereit (keine Dateien geändert)",
            "Plan d'overrides Flatpak/Snap (simulation) prêt (aucun changement)",
            "Piano override sandbox (simulazione) pronto (nessun file modificato)",
            "Plano de overrides sandbox (simulação) pronto (nenhum arquivo alterado)",
            "Sandbox yachapay wakichisqa (mana qillqasqachu)",
        ],
        CliMessage::SandboxApplied => [
            "Flatpak read-only theme overrides applied with backup protection",
            "Overrides de solo lectura Flatpak aplicados con respaldo seguro",
            "Overrides de solo lectura Flatpak aplicados con copia de seguridad",
            "Schreibgeschützte Flatpak-Theme-Overrides mit Sicherung angewendet",
            "Overrides Flatpak en lecture seule appliqués avec sauvegarde",
            "Override Flatpak in sola lettura applicati con backup",
            "Overrides Flatpak somente leitura aplicados com backup",
            "Flatpak ñawirinallapaq overrides churasqa waqaychaywan",
        ],
        CliMessage::SandboxRolledBack => [
            "Aether Flatpak theme overrides reverted cleanly",
            "Overrides Flatpak de Aether revertidos limpiamente",
            "Overrides Flatpak de Aether revertidos limpiamente",
            "Aether Flatpak-Theme-Overrides sauber zurückgesetzt",
            "Overrides Flatpak d'Aether annulés proprement",
            "Override Flatpak di Aether ripristinati correttamente",
            "Overrides Flatpak do Aether revertidos com sucesso",
            "Aether Flatpak overrides allinta kutichisqa",
        ],
        CliMessage::SandboxMissingDependency => [
            "Required binary missing on host (flatpak/snap)",
            "Binario requerido no disponible en el equipo (flatpak/snap)",
            "Binario requerido no disponible en el equipo (flatpak/snap)",
            "Erforderliches Programm fehlt auf dem Host (flatpak/snap)",
            "Binaire requis absent sur l'hôte (flatpak/snap)",
            "Binario richiesto mancante sull'host (flatpak/snap)",
            "Binário necessário ausente no sistema (flatpak/snap)",
            "Munasqa programa manam kaypi kanchu (flatpak/snap)",
        ],
        CliMessage::SandboxInvalidInput => [
            "Invalid theme/cursor value or unsafe override path",
            "Valor de tema/cursor inválido o ruta de override insegura",
            "Valor de tema/cursor no válido o ruta de override no segura",
            "Ungültiger Theme-/Cursor-Wert oder unsicherer Override-Pfad",
            "Valeur de thème/curseur invalide ou chemin non sûr",
            "Valore tema/cursore non valido o percorso non sicuro",
            "Valor de tema/cursor inválido ou caminho inseguro",
            "Mana allin tema/cursor chani utaq mana allin ñan",
        ],
        other => sync_table_for(other),
    }
}

const fn sync_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::SyncStatusOk => [
            "AetherSync encrypted backup status",
            "Estado del respaldo cifrado AetherSync",
            "Estado de la copia cifrada AetherSync",
            "AetherSync verschlüsselter Backup-Status",
            "État de la sauvegarde chiffrée AetherSync",
            "Stato backup cifrato AetherSync",
            "Status do backup criptografado AetherSync",
            "AetherSync pakasqa waqaychay kaynin",
        ],
        CliMessage::SyncInitOk => [
            "AetherSync configuration initialized",
            "Configuración de AetherSync inicializada",
            "Configuración de AetherSync inicializada",
            "AetherSync-Konfiguration initialisiert",
            "Configuration AetherSync initialisée",
            "Configurazione AetherSync inizializzata",
            "Configuração do AetherSync inicializada",
            "AetherSync wakichiy qallarisqa",
        ],
        CliMessage::SyncDryRunReady => [
            "AetherSync dry-run plan ready (no remote or local changes)",
            "Plan de AetherSync (simulación) listo (sin cambios)",
            "Plan de AetherSync (simulación) listo (sin cambios)",
            "AetherSync-Probelaufplan bereit (keine Änderungen)",
            "Plan AetherSync (simulation) prêt (aucun changement)",
            "Piano AetherSync (simulazione) pronto (nessuna modifica)",
            "Plano AetherSync (simulação) pronto (sem alterações)",
            "AetherSync yachapay wakichisqa (mana tikrasqachu)",
        ],
        CliMessage::SyncPushOk => [
            "Encrypted dotfiles snapshot pushed successfully",
            "Respaldo cifrado de dotfiles enviado correctamente",
            "Copia cifrada de dotfiles enviada correctamente",
            "Verschlüsselter Dotfiles-Snapshot erfolgreich übertragen",
            "Instantané chiffré des dotfiles envoyé avec succès",
            "Snapshot cifrato dei dotfiles inviato con successo",
            "Snapshot criptografado de dotfiles enviado com sucesso",
            "Pakasqa dotfiles waqaychay allinta apachisqa",
        ],
        CliMessage::SyncPullOk => [
            "Encrypted dotfiles snapshot restored with backup protection",
            "Respaldo cifrado restaurado con copia de seguridad",
            "Copia cifrada restaurada con respaldo seguro",
            "Verschlüsselter Snapshot mit Sicherung wiederhergestellt",
            "Instantané chiffré restauré avec sauvegarde",
            "Snapshot cifrato ripristinato con backup",
            "Snapshot criptografado restaurado com backup",
            "Pakasqa dotfiles waqaychay kutichisqa",
        ],
        CliMessage::SyncMissingDependency => [
            "Encryption tool missing (age/git required; plaintext push refused)",
            "Falta herramienta de cifrado (se requiere age/git; envío en texto plano rechazado)",
            "Falta herramienta de cifrado (se requiere age/git; envío sin cifrar rechazado)",
            "Verschlüsselungswerkzeug fehlt (age/git erforderlich; Klartext abgelehnt)",
            "Outil de chiffrement manquant (age/git requis ; envoi en clair refusé)",
            "Strumento di cifratura mancante (age/git richiesti; invio in chiaro rifiutato)",
            "Ferramenta de criptografia ausente (age/git necessários; texto puro recusado)",
            "Pakaq programa manam kanchu (age/git munasqa; mana pakasqa qarqusqa)",
        ],
        CliMessage::SyncFailed => [
            "AetherSync operation failed",
            "Operación de AetherSync fallida",
            "Operación de AetherSync fallida",
            "AetherSync-Vorgang fehlgeschlagen",
            "Échec de l'opération AetherSync",
            "Operazione AetherSync non riuscita",
            "Falha na operação do AetherSync",
            "AetherSync ruway pantasqa",
        ],
        other => domain_table_for(other),
    }
}

const fn domain_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::GamingNoProfiles => [
            "No gaming profiles configured.",
            "No hay perfiles de juego configurados.",
            "No hay perfiles de juego guardados.",
            "Keine Gaming-Profile eingerichtet.",
            "Aucun profil de jeu configuré.",
            "Nessun profilo di gioco configurato.",
            "Nenhum perfil de jogo configurado.",
            "Manam pukllay ruwanakuna churasqachu.",
        ],
        CliMessage::GamingStatusLabelActive => [
            "active", "activo", "activo", "aktiv", "actif", "attivo", "ativo", "kawsaq",
        ],
        CliMessage::GamingStatusLabelApp => [
            "app_id",
            "id_juego",
            "id_juego",
            "spiel_id",
            "id_jeu",
            "id_gioco",
            "id_jogo",
            "pukllay_id",
        ],
        CliMessage::GamingStatusLabelLock => [
            "kbd_lock",
            "bloqueo_teclado",
            "bloqueo_teclado",
            "tastatursperre",
            "verrou_clavier",
            "blocco_tastiera",
            "bloqueio_teclado",
            "teclado_harkay",
        ],
        CliMessage::GamingStatusLabelSupported => [
            "supported",
            "soportado",
            "compatible",
            "unterstützt",
            "pris_en_charge",
            "supportato",
            "suportado",
            "yanapasqa",
        ],
        CliMessage::GamingStatusLabelEscape => [
            "escape",
            "escape",
            "escape",
            "escape",
            "echap",
            "escape",
            "escape",
            "lluqsinapaq",
        ],
        CliMessage::GamingStatusLabelRestore => [
            "last_restore",
            "ultima_restauracion",
            "ultima_restauracion",
            "letzte_wiederherstellung",
            "derniere_restauration",
            "ultimo_ripristino",
            "ultima_restauracao",
            "qhipa_kutichiy",
        ],
        CliMessage::GamingStatusLabelProfiles => [
            "profiles",
            "perfiles",
            "perfiles",
            "profile",
            "profils",
            "profili",
            "perfis",
            "ruwanakuna",
        ],
        other => monitor_and_error_table_for(other),
    }
}

const fn monitor_and_error_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::MonitorLabelTopology => [
            "topology",
            "topologia",
            "topologia",
            "topologie",
            "topologie",
            "topologia",
            "topologia",
            "tupu",
        ],
        CliMessage::MonitorLabelMode => [
            "mode", "modo", "modo", "modus", "mode", "modalita", "modo", "nan",
        ],
        CliMessage::MonitorLabelMirrorSupported => [
            "mirror_supported",
            "duplicado_soportado",
            "duplicado_compatible",
            "spiegeln_unterstuetzt",
            "miroir_pris_en_charge",
            "duplica_supportata",
            "espelhamento_suportado",
            "kikinchay_yanapasqa",
        ],
        CliMessage::MonitorLabelActiveProfile => [
            "active_profile",
            "perfil_activo",
            "perfil_activo",
            "aktives_profil",
            "profil_actif",
            "profilo_attivo",
            "perfil_ativo",
            "kawsaq_ruwana",
        ],
        CliMessage::MonitorLabelConnected => [
            "connected",
            "conectados",
            "conectados",
            "verbunden",
            "connectes",
            "connessi",
            "conectados",
            "tinkisqa",
        ],
        CliMessage::MonitorLabelProfiles => [
            "profiles",
            "perfiles",
            "perfiles",
            "profile",
            "profils",
            "profili",
            "perfis",
            "ruwanakuna",
        ],
        CliMessage::MonitorModeExtend => [
            "Extend",
            "Extender",
            "Extender",
            "Erweitern",
            "Étendre",
            "Estendi",
            "Estender",
            "Mastariy",
        ],
        CliMessage::MonitorModeMirror => [
            "Mirror",
            "Duplicar",
            "Duplicar",
            "Spiegeln",
            "Dupliquer",
            "Duplica",
            "Espelhar",
            "Kikinchay",
        ],
        CliMessage::MonitorConnectedPrefix => [
            "connected",
            "conectado",
            "conectado",
            "verbunden",
            "connecté",
            "connesso",
            "conectado",
            "t'inkisqa",
        ],
        CliMessage::MonitorProfilePrefix => [
            "profile", "perfil", "perfil", "profil", "profil", "profilo", "perfil", "ruwana",
        ],
        other => error_table_for(other),
    }
}

const fn error_table_for(msg: CliMessage) -> [&'static str; 8] {
    match msg {
        CliMessage::ErrNoSecondaryMonitor => [
            "no secondary monitor connected for mirror mode",
            "no hay una segunda pantalla conectada para duplicar",
            "no hay un segundo monitor conectado para duplicar",
            "kein zweiter Monitor für den Spiegelmodus verbunden",
            "aucun second écran connecté pour le mode dupliquer",
            "nessun secondo monitor collegato per la modalità duplica",
            "nenhum segundo monitor conectado para o modo espelhar",
            "manam iskay ñiqin qhawana kikinchaypaq t'inkisqachu",
        ],
        CliMessage::ErrNoConnectedMonitors => [
            "no connected monitors detected",
            "no se detectaron pantallas conectadas",
            "no se han detectado monitores conectados",
            "keine verbundenen Monitore erkannt",
            "aucun écran connecté détecté",
            "nessun monitor collegato rilevato",
            "nenhum monitor conectado detectado",
            "manam t'inkisqa qhawanakuna tarisqachu",
        ],
        CliMessage::ErrMonitorBackendUnavailable => [
            "no compositor backend attached",
            "no hay un compositor conectado",
            "no hay un compositor conectado",
            "kein Compositor-Backend verbunden",
            "aucun compositeur connecté",
            "nessun compositore collegato",
            "nenhum compositor conectado",
            "manam compositor t'inkisqachu",
        ],
        CliMessage::ErrPresentationMirrorUnsupported => [
            "presentation mirroring is not supported on this compositor",
            "este compositor no soporta duplicar pantalla en vivo",
            "este compositor no admite duplicar pantalla en directo",
            "Laufzeit-Spiegelung wird von diesem Compositor nicht unterstützt",
            "la mise en miroir à chaud n'est pas prise en charge par ce compositeur",
            "la duplicazione a caldo non è supportata da questo compositore",
            "espelhamento em tempo real não é suportado neste compositor",
            "kay compositorqa manam kunan pacha kikinchayta yanapanchu",
        ],
        CliMessage::ErrMonitorProfileNotFound => [
            "monitor profile not found",
            "perfil de monitor no encontrado",
            "perfil de monitor no encontrado",
            "Monitorprofil nicht gefunden",
            "profil d'écran introuvable",
            "profilo monitor non trovato",
            "perfil de monitor não encontrado",
            "qhawana ruwana manam tarisqachu",
        ],
        CliMessage::ErrAntiBlackoutRejected => [
            "refusing monitor layout that disables all connected displays",
            "se rechazó un perfil que apaga todas las pantallas conectadas",
            "se ha rechazado un perfil que desactiva todos los monitores conectados",
            "Layout abgelehnt, da alle verbundenen Monitore deaktiviert würden",
            "disposition refusée : tous les écrans connectés seraient éteints",
            "layout rifiutato: disattiverebbe tutti i monitor collegati",
            "layout recusado: desativaria todos os monitores conectados",
            "tukuy t'inkisqa qhawana wañuchiq tupuyqa manam chaskisqachu",
        ],
        CliMessage::ErrGameKeyboardLockUnsupported => [
            "game keyboard lock is not supported on this compositor",
            "el bloqueo de teclado en juego no está soportado aquí",
            "el bloqueo de teclado en juego no es compatible aquí",
            "Spiel-Tastatursperre wird von diesem Compositor nicht unterstützt",
            "le verrou clavier en jeu n'est pas pris en charge ici",
            "il blocco tastiera in gioco non è supportato qui",
            "o bloqueio de teclado em jogo não é suportado aqui",
            "pukllaypi teclado hark'ayqa manam kaypi yanapasqachu",
        ],
        CliMessage::ErrGamingProfileNotFound => [
            "gaming profile not found",
            "perfil de juego no encontrado",
            "perfil de juego no encontrado",
            "Gaming-Profil nicht gefunden",
            "profil de jeu introuvable",
            "profilo di gioco non trovato",
            "perfil de jogo não encontrado",
            "pukllay ruwana manam tarisqachu",
        ],
        CliMessage::ErrUnknownAppTarget => [
            "unknown app integration target",
            "objetivo de integración desconocido",
            "objetivo de integración desconocido",
            "unbekanntes App-Integrationsziel",
            "cible d'intégration d'application inconnue",
            "destinazione di integrazione sconosciuta",
            "alvo de integração de aplicativo desconhecido",
            "mana riqsisqa app t'inkina",
        ],
        _ => ["", "", "", "", "", "", "", ""],
    }
}

#[must_use]
pub const fn cli_text(lang: UiLanguage, msg: CliMessage) -> &'static str {
    pick(lang, table_for(msg))
}

#[must_use]
pub fn format_unknown_app_target(lang: UiLanguage, target: &str) -> String {
    format!(
        "{}: '{target}'",
        cli_text(lang, CliMessage::ErrUnknownAppTarget)
    )
}

#[must_use]
pub fn format_profile_not_found(lang: UiLanguage, key: &str, gaming: bool) -> String {
    let msg = if gaming {
        CliMessage::ErrGamingProfileNotFound
    } else {
        CliMessage::ErrMonitorProfileNotFound
    };
    format!("{}: '{key}'", cli_text(lang, msg))
}
